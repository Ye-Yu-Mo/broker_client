//! M21 P1 fixes: acceptance tests (TODO-M21 T1–T7).
//!
//! Public-API integration tests covering:
//! - BC-1: `cached_at` accepts a_server epoch-ms JSON numbers (normalized to
//!   decimal strings) and legacy strings on `Cached<T>` and `QueryCacheHit`.
//! - BC-2: WebSocket connect timeout and handshake-hang event stream (`ws`
//!   feature); the keepalive/idle unit tests live in `src/client/{a,tw}/ws_test.rs`.
//! - BC-5: shared `HttpClient` sends a write POST exactly once.
//! - BC-6: writes and reads never follow redirects.
//! - BC-7: live `submit_order` / `ReplaceRequest::validate` reject invalid
//!   fields with zero HTTP.
//!
//! Wiremock / loopback sockets only: no real network, no credentials, no real
//! money. TDD: written red before the implementation (TODO-M21).

#![cfg(all(feature = "client-a", feature = "client-tw"))]

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

use broker_client::http::HttpClient;
use broker_client::{
    AClient, AEvent, AOrderRequest, APosition, AccountFunds, BrokerClient, BrokerEvent, Cached,
    ClientConfig, Error, Order, ReplaceRequest,
};
use serde_json::{Value, json};
use tokio::net::TcpListener;
use wiremock::matchers::{method, path};
use wiremock::{Mock, MockServer, ResponseTemplate};

const NUMERIC_CACHED_AT: u64 = 1_766_400_000_000;

fn live_a_client(server: &MockServer) -> AClient {
    AClient::new(ClientConfig::new(server.uri()).retry(0))
        .with_live_writes(true)
        .with_live_approval("test-approval")
}

// ---------------------------------------------------------------------------
// T1 — BC-1: numeric cached_at compatibility
// ---------------------------------------------------------------------------

#[test]
fn t1_account_flat_numeric_cached_at_is_normalized() {
    let account: Cached<AccountFunds> = serde_json::from_value(json!({
        "account": "A1",
        "total_asset": 100000.0,
        "cash_balance": 5000.0,
        "total_market_value": 95000.0,
        "from_cache": true,
        "cached_at": NUMERIC_CACHED_AT
    }))
    .expect("a_server flat account downgrade sample must deserialize");

    assert!(account.from_cache);
    assert_eq!(account.stale, None);
    assert_eq!(account.cached_at.as_deref(), Some("1766400000000"));
    assert_eq!(account.data.account.as_deref(), Some("A1"));
    assert_eq!(account.data.total_asset, Some(100000.0));
    assert_eq!(account.data.cash, Some(5000.0));
    assert_eq!(account.data.market_value, Some(95000.0));
}

#[test]
fn t1_account_null_cached_at_is_none() {
    let null_sample: Cached<AccountFunds> = serde_json::from_value(json!({
        "account": "A1",
        "total_asset": 100000.0,
        "from_cache": true,
        "cached_at": null
    }))
    .expect("null cached_at sample must deserialize");
    assert!(null_sample.from_cache);
    assert_eq!(null_sample.cached_at, None);

    let missing_sample: Cached<AccountFunds> = serde_json::from_value(json!({
        "account": "A1",
        "total_asset": 100000.0
    }))
    .expect("missing cached_at sample must deserialize");
    assert!(!missing_sample.from_cache);
    assert_eq!(missing_sample.cached_at, None);
}

#[test]
fn t1_non_integer_numeric_cached_at_is_none() {
    let float_sample: Cached<AccountFunds> = serde_json::from_value(json!({
        "account": "A1",
        "from_cache": true,
        "cached_at": 1.5
    }))
    .expect("float cached_at sample must deserialize");
    assert_eq!(float_sample.cached_at, None);

    let bool_sample: Cached<AccountFunds> = serde_json::from_value(json!({
        "account": "A1",
        "from_cache": true,
        "cached_at": true
    }))
    .expect("bool cached_at sample must deserialize");
    assert_eq!(bool_sample.cached_at, None);
}

#[test]
fn t1_positions_wrapped_numeric_cached_at_and_stale_false() {
    let positions: Cached<Vec<APosition>> = serde_json::from_value(json!({
        "data": [{
            "symbol": "512100",
            "total": 100.0,
            "available": 100.0,
            "cost": 3.3,
            "current_price": 3.4
        }],
        "from_cache": true,
        "stale": false,
        "cached_at": NUMERIC_CACHED_AT
    }))
    .expect("a_server wrapped positions downgrade sample must deserialize");

    assert!(positions.from_cache);
    assert_eq!(positions.stale, Some(false));
    assert_eq!(positions.cached_at.as_deref(), Some("1766400000000"));
    assert_eq!(positions.data.len(), 1);
    let position = &positions.data[0];
    assert_eq!(position.symbol.as_deref(), Some("512100"));
    assert_eq!(position.quantity, Some(100.0));
    assert_eq!(position.available_quantity, Some(100.0));
    assert_eq!(position.cost_price, Some(3.3));
    assert_eq!(position.last_price, Some(3.4));
}

#[test]
fn t1_orders_wrapped_numeric_cached_at_and_stale_true() {
    let orders: Cached<Vec<Order>> = serde_json::from_value(json!({
        "data": [{"client_order_id": "C1", "status": "Working"}],
        "from_cache": true,
        "stale": true,
        "cached_at": NUMERIC_CACHED_AT
    }))
    .expect("a_server wrapped orders downgrade sample must deserialize");

    assert!(orders.from_cache);
    assert_eq!(orders.stale, Some(true));
    assert_eq!(orders.cached_at.as_deref(), Some("1766400000000"));
    assert_eq!(orders.data.len(), 1);
    assert_eq!(orders.data[0].client_order_id.as_deref(), Some("C1"));
    assert_eq!(orders.data[0].status.as_deref(), Some("Working"));
}

#[test]
fn t1_legacy_string_cached_at_is_preserved() {
    let decimal: Cached<AccountFunds> = serde_json::from_value(json!({
        "account": "A1",
        "from_cache": true,
        "cached_at": "1766400000000"
    }))
    .expect("decimal-string cached_at sample must deserialize");
    assert_eq!(decimal.cached_at.as_deref(), Some("1766400000000"));

    let iso: Cached<AccountFunds> = serde_json::from_value(json!({
        "account": "A1",
        "from_cache": true,
        "cached_at": "2026-08-28T10:00:00Z"
    }))
    .expect("ISO-8601 cached_at sample must deserialize");
    assert_eq!(iso.cached_at.as_deref(), Some("2026-08-28T10:00:00Z"));
}

#[test]
fn t1_query_cache_hit_event_accepts_numeric_cached_at_and_converts() {
    let event: AEvent = serde_json::from_str(
        r#"{"type":"query.cache_hit","timestamp_ms":1766400000123,"data":{"path":"/v1/account","request_id":null,"cached_at":1766400000000,"reason":"live_query_failed"}}"#,
    )
    .expect("a_server query.cache_hit sample must deserialize");

    let AEvent::QueryCacheHit {
        data,
        from_cache,
        cached_at,
        timestamp_ms,
    } = event.clone()
    else {
        panic!("expected AEvent::QueryCacheHit, got {event:?}");
    };
    assert!(!from_cache);
    assert_eq!(cached_at.as_deref(), Some("1766400000000"));
    assert_eq!(timestamp_ms, Some(1766400000123));
    assert_eq!(data["path"], json!("/v1/account"));
    assert_eq!(data["request_id"], Value::Null);
    // Raw wire payload stays untouched: the event value keeps the JSON number.
    assert_eq!(data["cached_at"], json!(NUMERIC_CACHED_AT));
    assert_eq!(data["reason"], json!("live_query_failed"));

    let broker: BrokerEvent = event.into();
    match broker {
        BrokerEvent::QueryCacheHit {
            data,
            from_cache,
            cached_at,
            timestamp_ms,
        } => {
            assert!(!from_cache);
            assert_eq!(cached_at.as_deref(), Some("1766400000000"));
            assert_eq!(timestamp_ms, Some(1766400000123));
            assert_eq!(data["path"], json!("/v1/account"));
            assert_eq!(data["request_id"], Value::Null);
            assert_eq!(data["cached_at"], json!(NUMERIC_CACHED_AT));
            assert_eq!(data["reason"], json!("live_query_failed"));
        }
        other => panic!("expected BrokerEvent::QueryCacheHit, got {other:?}"),
    }
}

#[test]
fn t1_query_cache_hit_event_accepts_legacy_string_cached_at() {
    let event: AEvent = serde_json::from_str(
        r#"{"type":"query.cache_hit","timestamp_ms":1766400000123,"data":{"path":"/v1/positions","from_cache":true,"cached_at":"2026-08-28T10:00:00Z"}}"#,
    )
    .expect("legacy query.cache_hit string sample must deserialize");

    match event {
        AEvent::QueryCacheHit {
            from_cache,
            cached_at,
            timestamp_ms,
            ..
        } => {
            assert!(from_cache);
            assert_eq!(cached_at.as_deref(), Some("2026-08-28T10:00:00Z"));
            assert_eq!(timestamp_ms, Some(1766400000123));
        }
        other => panic!("expected AEvent::QueryCacheHit, got {other:?}"),
    }
}

#[tokio::test]
async fn t1_wiremock_live_account_view_and_unified_account_expose_numeric_cached_at() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/v1/account"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "account": "A1",
            "total_asset": 100000.0,
            "cash_balance": 5000.0,
            "total_market_value": 95000.0,
            "from_cache": true,
            "cached_at": NUMERIC_CACHED_AT
        })))
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .and(path("/v1/positions"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "data": [{
                "symbol": "512100",
                "total": 100.0,
                "available": 100.0,
                "cost": 3.3,
                "current_price": 3.4
            }],
            "from_cache": true,
            "stale": false,
            "cached_at": NUMERIC_CACHED_AT
        })))
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .and(path("/v1/health"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({"status": "ok"})))
        .mount(&server)
        .await;

    let client = AClient::new(ClientConfig::new(server.uri()).retry(0));

    let view = client
        .live_account_view()
        .await
        .expect("live_account_view must succeed");
    assert_eq!(view.as_of.as_deref(), Some("1766400000000"));
    assert_eq!(view.positions.len(), 1);
    assert_eq!(view.positions[0].symbol.as_deref(), Some("512100"));

    let unified = BrokerClient::account(&client)
        .await
        .expect("unified account must succeed");
    assert!(unified.from_cache);
    assert_eq!(unified.cached_at.as_deref(), Some("1766400000000"));
    assert_eq!(unified.account.as_deref(), Some("A1"));
    assert_eq!(unified.total_asset, Some(100000.0));
    assert_eq!(unified.cash, Some(5000.0));
}

// ---------------------------------------------------------------------------
// T5 — BC-5: single-attempt write POST (regression guard; not a red driver)
// ---------------------------------------------------------------------------

#[tokio::test]
async fn post_is_sent_once_when_server_closes_without_response() {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let connections = Arc::new(AtomicUsize::new(0));
    let counter = connections.clone();

    let server = tokio::spawn(async move {
        loop {
            let (stream, _) = listener.accept().await.unwrap();
            counter.fetch_add(1, Ordering::SeqCst);
            // Read the request headers, then close without any response.
            let _ = tokio::time::timeout(Duration::from_millis(200), stream.readable()).await;
            let mut buf = [0_u8; 1024];
            let _ = stream.try_read(&mut buf);
            drop(stream);
        }
    });

    let client = HttpClient::new(ClientConfig::new(format!("http://{addr}")).retry(3));
    let err = client
        .post_json::<Value, _>("/v1/orders", &json!({"x": 1}))
        .await
        .expect_err("POST must fail when the server closes without responding");
    assert!(
        matches!(err, Error::Transport(_)),
        "expected transport error, got {err:?}"
    );

    // Give any (forbidden) retry a chance to arrive before counting.
    tokio::time::sleep(Duration::from_millis(150)).await;
    let total = connections.load(Ordering::SeqCst);
    server.abort();
    assert_eq!(
        total, 1,
        "a write POST must be sent exactly once (single connection/request)"
    );
}

// ---------------------------------------------------------------------------
// T6 — BC-6: writes and GETs never follow redirects
// ---------------------------------------------------------------------------

#[tokio::test]
async fn a_live_writes_never_follow_redirects() {
    const TARGET: &str = "/redirect-target";

    for status in [307_u16, 308_u16] {
        let server = MockServer::start().await;
        for source in [
            "/v1/orders",
            "/v1/orders/C1/cancel",
            "/v1/orders/C1/replace",
        ] {
            Mock::given(method("POST"))
                .and(path(source))
                .respond_with(ResponseTemplate::new(status).insert_header("Location", TARGET))
                .mount(&server)
                .await;
        }
        let order_body = json!({"client_order_id": "C000", "status": "SUBMITTED"});
        Mock::given(method("POST"))
            .and(path(TARGET))
            .respond_with(ResponseTemplate::new(200).set_body_json(order_body.clone()))
            .mount(&server)
            .await;
        Mock::given(method("GET"))
            .and(path(TARGET))
            .respond_with(ResponseTemplate::new(200).set_body_json(order_body))
            .mount(&server)
            .await;

        let client = AClient::new(ClientConfig::new(server.uri()).retry(0).token("t"))
            .with_live_writes(true)
            .with_live_approval("test-approval");

        let submit = AOrderRequest::new("C1", "512100", "buy", 3.3, 100, false);
        let err = client
            .submit_order(&submit)
            .await
            .expect_err("submit_order must surface the redirect status");
        assert!(
            matches!(err, Error::Http { status: code, .. } if code == status),
            "{status}: submit_order expected Error::Http({status}), got {err:?}"
        );

        let err = client
            .cancel_order("C1", Some("x"))
            .await
            .expect_err("cancel_order must surface the redirect status");
        assert!(
            matches!(err, Error::Http { status: code, .. } if code == status),
            "{status}: cancel_order expected Error::Http({status}), got {err:?}"
        );

        let replace = ReplaceRequest::price("H1", 3.3, false);
        let err = client
            .replace_order("C1", &replace)
            .await
            .expect_err("replace_order must surface the redirect status");
        assert!(
            matches!(err, Error::Http { status: code, .. } if code == status),
            "{status}: replace_order expected Error::Http({status}), got {err:?}"
        );

        let requests = server.received_requests().await.expect("recorded requests");
        let count = |target: &str| {
            requests
                .iter()
                .filter(|request| request.url.path() == target)
                .count()
        };
        assert_eq!(count("/v1/orders"), 1, "{status}: POST /v1/orders count");
        assert_eq!(count("/v1/orders/C1/cancel"), 1, "{status}: cancel count");
        assert_eq!(count("/v1/orders/C1/replace"), 1, "{status}: replace count");
        assert_eq!(
            count(TARGET),
            0,
            "{status}: redirect target must never be requested"
        );
    }
}

#[tokio::test]
async fn http_client_get_does_not_follow_redirects() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/x"))
        .respond_with(ResponseTemplate::new(302).insert_header("Location", "/target"))
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .and(path("/target"))
        .respond_with(ResponseTemplate::new(200).set_body_string("followed"))
        .mount(&server)
        .await;

    let client = HttpClient::new(ClientConfig::new(server.uri()).retry(0));
    let err = client
        .get_text("/x")
        .await
        .expect_err("GET must surface the redirect status");

    assert!(
        matches!(err, Error::Http { status: 302, .. }),
        "expected Error::Http {{ status: 302 }}, got {err:?}"
    );

    let requests = server.received_requests().await.expect("recorded requests");
    let target_count = requests
        .iter()
        .filter(|request| request.url.path() == "/target")
        .count();
    assert_eq!(target_count, 0, "redirect target must never be requested");
    assert_eq!(
        requests
            .iter()
            .filter(|request| request.url.path() == "/x")
            .count(),
        1
    );
}

// ---------------------------------------------------------------------------
// T7 — BC-7: live write validation with zero HTTP
// ---------------------------------------------------------------------------

#[tokio::test]
async fn live_submit_order_rejects_invalid_fields_with_zero_http() {
    let server = MockServer::start().await;
    let client = live_a_client(&server);

    let cases = [
        (
            "empty client_order_id",
            AOrderRequest::new("", "512100", "buy", 3.3, 100, false),
        ),
        (
            "blank client_order_id",
            AOrderRequest::new("   ", "512100", "buy", 3.3, 100, false),
        ),
        (
            "empty symbol",
            AOrderRequest::new("C1", "", "buy", 3.3, 100, false),
        ),
        (
            "blank symbol",
            AOrderRequest::new("C1", " \t ", "buy", 3.3, 100, false),
        ),
        (
            "zero price",
            AOrderRequest::new("C1", "512100", "buy", 0.0, 100, false),
        ),
        (
            "negative price",
            AOrderRequest::new("C1", "512100", "buy", -1.0, 100, false),
        ),
        (
            "NaN price",
            AOrderRequest::new("C1", "512100", "buy", f64::NAN, 100, false),
        ),
        (
            "infinite price",
            AOrderRequest::new("C1", "512100", "buy", f64::INFINITY, 100, false),
        ),
        (
            "zero quantity",
            AOrderRequest::new("C1", "512100", "buy", 3.3, 0, false),
        ),
        (
            "negative quantity",
            AOrderRequest::new("C1", "512100", "buy", 3.3, -100, false),
        ),
    ];

    for (label, request) in &cases {
        let result = client.submit_order(request).await;
        match result {
            Err(Error::InvalidRequest(_)) => {}
            other => panic!("{label}: expected Error::InvalidRequest, got {other:?}"),
        }
        assert!(
            server
                .received_requests()
                .await
                .expect("recorded requests")
                .is_empty(),
            "{label}: invalid submit_order must not send HTTP"
        );
    }
}

#[test]
fn replace_request_validate_rejects_non_finite_or_positive_violations() {
    let invalid = [
        ("NaN price", ReplaceRequest::price("H1", f64::NAN, false)),
        (
            "infinite price",
            ReplaceRequest::price("H1", f64::INFINITY, false),
        ),
        (
            "negative infinite price",
            ReplaceRequest::price("H1", f64::NEG_INFINITY, false),
        ),
        ("zero price", ReplaceRequest::price("H1", 0.0, false)),
        ("negative price", ReplaceRequest::price("H1", -1.0, false)),
        ("zero quantity", ReplaceRequest::quantity("H1", 0, false)),
        (
            "negative quantity",
            ReplaceRequest::quantity("H1", -5, false),
        ),
        (
            "valid price with invalid quantity",
            ReplaceRequest::price("H1", 3.3, false).with_quantity(0),
        ),
    ];
    for (label, request) in &invalid {
        match request.validate() {
            Err(Error::InvalidRequest(_)) => {}
            other => panic!("{label}: expected Error::InvalidRequest, got {other:?}"),
        }
    }

    assert!(
        ReplaceRequest::price("H1", 3.3, false).validate().is_ok(),
        "valid price replace must pass validation"
    );
    assert!(
        ReplaceRequest::quantity("H1", 200, false)
            .validate()
            .is_ok(),
        "valid quantity replace must pass validation"
    );
    assert!(
        ReplaceRequest::price("H1", 3.3, false)
            .with_quantity(200)
            .validate()
            .is_ok(),
        "valid price+quantity replace must pass validation"
    );
    assert!(
        matches!(
            ReplaceRequest::builder("H1", false).validate(),
            Err(Error::InvalidRequest(_))
        ),
        "replace with neither field must still be rejected"
    );
}

#[tokio::test]
async fn live_replace_order_rejects_invalid_price_with_zero_http() {
    let server = MockServer::start().await;
    let client = live_a_client(&server);

    let cases = [
        ("NaN price", ReplaceRequest::price("H1", f64::NAN, false)),
        (
            "negative quantity",
            ReplaceRequest::quantity("H1", -5, false),
        ),
    ];
    for (label, request) in &cases {
        let result = client.replace_order("C1", request).await;
        match result {
            Err(Error::InvalidRequest(_)) => {}
            other => panic!("{label}: expected Error::InvalidRequest, got {other:?}"),
        }
        assert!(
            server
                .received_requests()
                .await
                .expect("recorded requests")
                .is_empty(),
            "{label}: invalid replace_order must not send HTTP"
        );
    }
}

// ---------------------------------------------------------------------------
// T2/T3 — BC-2: WebSocket connect timeout and handshake-hang event stream
// ---------------------------------------------------------------------------

#[cfg(feature = "ws")]
mod ws {
    use std::time::Duration;

    use broker_client::{AClient, AEvent, ClientConfig, Error, TwClient, TwEvent};
    use futures_util::StreamExt;
    use tokio::net::TcpListener;

    type ServerHandle = tokio::task::JoinHandle<()>;

    /// Accepts TCP connections and holds them open without sending a single
    /// byte (simulates a half-open tunnel / server that never answers the
    /// WebSocket handshake).
    async fn spawn_handshake_hanging_server() -> (std::net::SocketAddr, ServerHandle) {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let handle = tokio::spawn(async move {
            let mut held = Vec::new();
            loop {
                let (stream, _) = listener.accept().await.unwrap();
                held.push(stream);
            }
        });
        (addr, handle)
    }

    fn assert_unknown(
        event: &AEvent,
        expected_type: &str,
        expected_data: Option<&str>,
        label: &str,
    ) {
        match event {
            AEvent::Unknown {
                type_name, data, ..
            } => {
                assert_eq!(type_name, expected_type, "{label}: unexpected type_name");
                if let Some(expected) = expected_data {
                    assert_eq!(
                        data.as_str(),
                        Some(expected),
                        "{label}: unexpected unknown data"
                    );
                }
            }
            other => panic!("{label}: expected Unknown({expected_type}), got {other:?}"),
        }
    }

    async fn collect_a_events(
        mut events: broker_client::client::a::ws::AEventStream,
    ) -> Vec<AEvent> {
        let mut collected = Vec::new();
        loop {
            match tokio::time::timeout(Duration::from_secs(2), events.next()).await {
                Ok(Some(event)) => collected.push(event),
                Ok(None) => break,
                Err(_) => panic!("A event_stream hung; collected so far: {collected:?}"),
            }
        }
        collected
    }

    fn assert_tw_stream_shape(events: &[TwEvent]) {
        assert!(
            events.len() >= 2,
            "expected at least two events, got {events:?}"
        );
        match &events[0] {
            TwEvent::Unknown { type_name, data } => {
                assert_eq!(type_name, "_connect_error");
                assert_eq!(data.as_str(), Some("request timed out"));
            }
            other => panic!("expected _connect_error first, got {other:?}"),
        }
        let (last, rest) = events.split_last().unwrap();
        match last {
            TwEvent::Unknown { type_name, .. } => assert_eq!(type_name, "_stream_terminated"),
            other => panic!("expected _stream_terminated last, got {other:?}"),
        }
        for event in rest {
            match event {
                TwEvent::Unknown { type_name, data } => {
                    assert_eq!(type_name, "_connect_error");
                    assert_eq!(data.as_str(), Some("request timed out"));
                }
                other => panic!("expected only _connect_error before termination, got {other:?}"),
            }
        }
    }

    #[tokio::test]
    async fn a_connect_ws_times_out_when_server_never_answers_handshake() {
        let (addr, server) = spawn_handshake_hanging_server().await;
        let client = AClient::new(
            ClientConfig::new(format!("http://{addr}")).timeout(Duration::from_millis(80)),
        );

        let outcome = tokio::time::timeout(Duration::from_secs(2), client.connect_ws())
            .await
            .expect("AClient::connect_ws must time out instead of hanging forever");
        server.abort();
        match outcome {
            Err(Error::Timeout) => {}
            other => panic!("expected Err(Error::Timeout), got {other:?}"),
        }
    }

    #[tokio::test]
    async fn a_event_stream_emits_connect_error_and_terminates_when_handshake_hangs() {
        let (addr, server) = spawn_handshake_hanging_server().await;
        let client = AClient::new(
            ClientConfig::new(format!("http://{addr}"))
                .timeout(Duration::from_millis(80))
                .ws_max_reconnect_attempts(1)
                .ws_base_backoff_ms(1),
        );

        let events = client.event_stream().await.unwrap();
        let collected = collect_a_events(events).await;
        server.abort();

        assert!(!collected.is_empty(), "event_stream must emit events");
        assert_unknown(
            &collected[0],
            "_connect_error",
            Some("request timed out"),
            "first event",
        );
        let (last, rest) = collected.split_last().unwrap();
        assert_unknown(last, "_stream_terminated", None, "last event");
        for event in rest {
            assert_unknown(
                event,
                "_connect_error",
                Some("request timed out"),
                "pre-termination event",
            );
        }
    }

    #[tokio::test]
    async fn tw_connect_ws_times_out_when_server_never_answers_handshake() {
        let (addr, server) = spawn_handshake_hanging_server().await;
        let client = TwClient::new(
            ClientConfig::new(format!("http://{addr}")).timeout(Duration::from_millis(80)),
        );

        let outcome = tokio::time::timeout(Duration::from_secs(2), client.connect_ws())
            .await
            .expect("TwClient::connect_ws must time out instead of hanging forever");
        server.abort();
        match outcome {
            Err(Error::Timeout) => {}
            other => panic!("expected Err(Error::Timeout), got {other:?}"),
        }
    }

    #[tokio::test]
    async fn tw_event_stream_emits_connect_error_and_terminates_when_handshake_hangs() {
        let (addr, server) = spawn_handshake_hanging_server().await;
        let client = TwClient::new(
            ClientConfig::new(format!("http://{addr}"))
                .timeout(Duration::from_millis(80))
                .ws_max_reconnect_attempts(1)
                .ws_base_backoff_ms(1),
        );

        let mut events = client.event_stream().await.unwrap();
        let mut collected = Vec::new();
        loop {
            match tokio::time::timeout(Duration::from_secs(2), events.next()).await {
                Ok(Some(event)) => collected.push(event),
                Ok(None) => break,
                Err(_) => panic!("TW event_stream hung; collected so far: {collected:?}"),
            }
        }
        server.abort();

        assert_tw_stream_shape(&collected);
    }
}
