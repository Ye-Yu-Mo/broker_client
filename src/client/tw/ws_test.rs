//! M21 unit tests for the TW WebSocket transport (BC-2 / BC-3).
//!
//! Mounted by `ws.rs` as `#[cfg(test)] #[path = "ws_test.rs"] mod ws_test;`.
//! These tests need private access to `run_event_loop_with_timings` and use
//! `tokio_tungstenite::accept_hdr_async` to capture the handshake headers.

use std::collections::BTreeMap;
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
use crate::client::tw::TwClient;
use crate::client::tw::TwEvent;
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

    let client = TwClient::new(build_config(format!("http://{addr}")));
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
// T3 — BC-2: TW read-idle timeout, heartbeat frames reset the idle timer
// ---------------------------------------------------------------------------

#[tokio::test]
async fn heartbeat_frames_reset_idle_timeout() {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();

    let server = tokio::spawn(async move {
        let (stream, _) = listener.accept().await.unwrap();
        let mut ws = accept_async(stream).await.unwrap();
        ws.send(Message::Text(
            json!({"type": "welcome", "message": "connected"})
                .to_string()
                .into(),
        ))
        .await
        .unwrap();
        for _ in 0..3 {
            tokio::time::sleep(Duration::from_millis(30)).await;
            ws.send(Message::Text(
                json!({"type": "heartbeat", "message": "pong"})
                    .to_string()
                    .into(),
            ))
            .await
            .unwrap();
        }
        ws.send(Message::Text(
            json!({
                "type": "order.updated",
                "data": {"client_order_id": "C1", "status": "FILLED", "seq": 7}
            })
            .to_string()
            .into(),
        ))
        .await
        .unwrap();
        tokio::time::sleep(Duration::from_millis(300)).await;
    });

    let client = TwClient::new(ClientConfig::new(format!("http://{addr}")));
    let (tx, mut rx) = mpsc::channel(64);
    let loop_task = tokio::spawn(run_event_loop_with_timings(
        client,
        tx,
        Duration::from_millis(80),
    ));

    let mut received = Vec::new();
    loop {
        let event = tokio::time::timeout(Duration::from_secs(2), rx.recv())
            .await
            .expect("timed out waiting for order.updated")
            .expect("event channel closed");
        let is_target = matches!(&event, TwEvent::OrderUpdated(status) if status.extra["seq"] == 7);
        received.push(event);
        if is_target {
            break;
        }
    }

    for event in &received {
        if let TwEvent::Unknown { type_name, .. } = event {
            assert_ne!(
                type_name, "_idle_timeout",
                "heartbeats must reset the idle timeout: {received:?}"
            );
        }
    }
    assert!(matches!(
        received.last(),
        Some(TwEvent::OrderUpdated(status)) if status.extra["seq"] == 7
    ));
    assert_eq!(
        received
            .iter()
            .filter(|event| matches!(event, TwEvent::Heartbeat(_)))
            .count(),
        3,
        "all heartbeat frames must be forwarded: {received:?}"
    );

    loop_task.abort();
    server.abort();
}

#[tokio::test]
async fn idle_timeout_emits_event_and_reconnects() {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();

    let server = tokio::spawn(async move {
        // First connection: complete the handshake, then never send a frame.
        let (first_stream, _) = listener.accept().await.unwrap();
        let _first_ws = accept_async(first_stream).await.unwrap();

        // Second connection (after the client reconnects): push one event.
        let (second_stream, _) = listener.accept().await.unwrap();
        let mut second_ws = accept_async(second_stream).await.unwrap();
        second_ws
            .send(Message::Text(
                json!({
                    "type": "order.updated",
                    "data": {"client_order_id": "C1", "status": "FILLED", "seq": 8}
                })
                .to_string()
                .into(),
            ))
            .await
            .unwrap();
        tokio::time::sleep(Duration::from_millis(300)).await;
    });

    let client = TwClient::new(
        ClientConfig::new(format!("http://{addr}"))
            .ws_max_reconnect_attempts(5)
            .ws_base_backoff_ms(1),
    );
    let (tx, mut rx) = mpsc::channel(64);
    let loop_task = tokio::spawn(run_event_loop_with_timings(
        client,
        tx,
        Duration::from_millis(80),
    ));

    let first = tokio::time::timeout(Duration::from_secs(2), rx.recv())
        .await
        .expect("timed out waiting for _idle_timeout")
        .expect("event channel closed");
    match &first {
        TwEvent::Unknown { type_name, data } => {
            assert_eq!(type_name, "_idle_timeout");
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
        TwEvent::OrderUpdated(status) => assert_eq!(status.extra["seq"], 8),
        other => panic!("expected OrderUpdated after reconnect, got {other:?}"),
    }

    loop_task.abort();
    server.abort();
}
