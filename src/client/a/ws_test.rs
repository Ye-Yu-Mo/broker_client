//! M21 unit tests for the A-share WebSocket transport (BC-2 / BC-3).
//!
//! Mounted by `ws.rs` as `#[cfg(test)] #[path = "ws_test.rs"] mod ws_test;`.
//! These tests need private access to `run_event_loop_with_timings` and use
//! `tokio_tungstenite::accept_hdr_async` to capture the handshake headers.

use std::collections::BTreeMap;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

use futures_util::{SinkExt, StreamExt};
use serde_json::json;
use tokio::net::TcpListener;
use tokio::sync::{mpsc, oneshot};
use tokio_tungstenite::tungstenite::Message;
use tokio_tungstenite::tungstenite::handshake::server::{Request, Response};
use tokio_tungstenite::{accept_async, accept_hdr_async};

use super::*;
use crate::auth::AuthMethod;
use crate::client::a::AClient;
use crate::client::a::AEvent;
use crate::config::ClientConfig;

type CapturedHeaders = BTreeMap<String, String>;

/// Opens a loopback WebSocket server that captures the client handshake
/// headers, then connects a single client WebSocket and returns the headers.
async fn capture_ws_headers(build_config: impl FnOnce(String) -> ClientConfig) -> CapturedHeaders {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let (tx, rx) = oneshot::channel::<CapturedHeaders>();

    let server = tokio::spawn(async move {
        let (stream, _) = listener.accept().await.unwrap();
        let mut ws = accept_hdr_async(stream, |request: &Request, response: Response| {
            let headers = request
                .headers()
                .iter()
                .filter_map(|(name, value)| {
                    value
                        .to_str()
                        .ok()
                        .map(|value| (name.as_str().to_ascii_lowercase(), value.to_owned()))
                })
                .collect::<CapturedHeaders>();
            let _ = tx.send(headers);
            Ok(response)
        })
        .await
        .expect("server handshake must succeed");
        let _ = tokio::time::timeout(Duration::from_millis(500), ws.next()).await;
    });

    let client = AClient::new(build_config(format!("http://{addr}")));
    let ws = client
        .connect_ws()
        .await
        .expect("client WebSocket handshake must succeed");
    let headers = tokio::time::timeout(Duration::from_secs(2), rx)
        .await
        .expect("timed out waiting for captured handshake headers")
        .expect("header capture channel closed");
    drop(ws);
    server.abort();
    headers
}

// ---------------------------------------------------------------------------
// T4 — BC-3: WS authentication header follows ClientConfig.auth_method
// ---------------------------------------------------------------------------

#[tokio::test]
async fn x_auth_token_config_sends_x_auth_token_header_on_ws() {
    let headers = capture_ws_headers(|uri| {
        ClientConfig::new(uri)
            .token("tok")
            .auth_method(AuthMethod::XAuthToken)
    })
    .await;

    assert_eq!(
        headers.get("x-auth-token").map(String::as_str),
        Some("tok"),
        "XAuthToken config must send x-auth-token: {headers:?}"
    );
    assert!(
        !headers.contains_key("authorization"),
        "XAuthToken config must not send authorization: {headers:?}"
    );
}

#[tokio::test]
async fn default_bearer_config_sends_authorization_header_on_ws() {
    let headers = capture_ws_headers(|uri| ClientConfig::new(uri).token("tok")).await;

    assert_eq!(
        headers.get("authorization").map(String::as_str),
        Some("Bearer tok"),
        "default Bearer config must send authorization: {headers:?}"
    );
    assert!(
        !headers.contains_key("x-auth-token"),
        "default Bearer config must not send x-auth-token: {headers:?}"
    );
}

// ---------------------------------------------------------------------------
// T2 — BC-2: A-side text ping keepalive, pong filtering, read-idle timeout
// ---------------------------------------------------------------------------

#[tokio::test]
async fn pong_replies_keep_connection_alive_and_are_not_forwarded() {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let ping_count = Arc::new(AtomicUsize::new(0));
    let server_pings = Arc::clone(&ping_count);

    let server = tokio::spawn(async move {
        let (stream, _) = listener.accept().await.unwrap();
        let mut ws = accept_async(stream).await.unwrap();
        let mut pongs_sent = 0_usize;
        while let Some(message) = ws.next().await {
            match message {
                Ok(Message::Text(text)) if text.as_str() == "ping" => {
                    pongs_sent += 1;
                    server_pings.fetch_add(1, Ordering::SeqCst);
                    ws.send(Message::Text("pong".to_owned().into()))
                        .await
                        .unwrap();
                    if pongs_sent == 6 {
                        ws.send(Message::Text(
                            json!({"type": "order.updated", "data": {"seq": 1}})
                                .to_string()
                                .into(),
                        ))
                        .await
                        .unwrap();
                    }
                }
                _ => {}
            }
        }
    });

    let client = AClient::new(ClientConfig::new(format!("http://{addr}")));
    let (tx, mut rx) = mpsc::channel(64);
    let loop_task = tokio::spawn(run_event_loop_with_timings(
        client,
        tx,
        Duration::from_millis(20),
        Duration::from_millis(80),
    ));

    let first = tokio::time::timeout(Duration::from_secs(2), rx.recv())
        .await
        .expect("timed out waiting for order.updated")
        .expect("event channel closed");
    match &first {
        AEvent::OrderUpdated { data, .. } => assert_eq!(data["seq"], 1),
        other => panic!("expected OrderUpdated first (no _malformed/_idle_timeout), got {other:?}"),
    }

    // No error/idle/timeout event may follow while the connection is healthy.
    let trailing = tokio::time::timeout(Duration::from_millis(150), rx.recv()).await;
    assert!(
        trailing.is_err(),
        "unexpected extra event forwarded: {trailing:?}"
    );

    let pings = ping_count.load(Ordering::SeqCst);
    assert!(
        pings >= 2,
        "expected the client to send at least 2 text pings, got {pings}"
    );

    loop_task.abort();
    server.abort();
}

#[tokio::test]
async fn idle_timeout_emits_event_and_reconnects() {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();

    let server = tokio::spawn(async move {
        // First connection: complete the handshake, then never send a frame
        // (and never answer client pings).
        let (first_stream, _) = listener.accept().await.unwrap();
        let _first_ws = accept_async(first_stream).await.unwrap();

        // Second connection (after the client reconnects): push one event.
        let (second_stream, _) = listener.accept().await.unwrap();
        let mut second_ws = accept_async(second_stream).await.unwrap();
        second_ws
            .send(Message::Text(
                json!({"type": "order.updated", "data": {"seq": 2}})
                    .to_string()
                    .into(),
            ))
            .await
            .unwrap();
        tokio::time::sleep(Duration::from_millis(300)).await;
    });

    let client = AClient::new(
        ClientConfig::new(format!("http://{addr}"))
            .ws_max_reconnect_attempts(5)
            .ws_base_backoff_ms(1),
    );
    let (tx, mut rx) = mpsc::channel(64);
    let loop_task = tokio::spawn(run_event_loop_with_timings(
        client,
        tx,
        Duration::from_millis(20),
        Duration::from_millis(80),
    ));

    let first = tokio::time::timeout(Duration::from_secs(2), rx.recv())
        .await
        .expect("timed out waiting for _idle_timeout")
        .expect("event channel closed");
    match &first {
        AEvent::Unknown {
            type_name,
            data,
            timestamp_ms,
        } => {
            assert_eq!(type_name, "_idle_timeout");
            assert!(timestamp_ms.is_none());
            let message = data.as_str().unwrap_or_default();
            assert!(
                message.contains("no WebSocket frame received"),
                "unexpected idle timeout data: {data:?}"
            );
        }
        other => panic!("expected _idle_timeout first, got {other:?}"),
    }

    let second = tokio::time::timeout(Duration::from_secs(2), rx.recv())
        .await
        .expect("timed out waiting for reconnect event")
        .expect("event channel closed");
    match &second {
        AEvent::OrderUpdated { data, .. } => assert_eq!(data["seq"], 2),
        other => panic!("expected OrderUpdated after reconnect, got {other:?}"),
    }

    loop_task.abort();
    server.abort();
}
