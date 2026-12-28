//! M12 (D206) live readiness acceptance tests: A/TW live write gate, typed
//! partial-fill helpers/state matrices, unified error classification, protocol
//! compatibility and drill endpoints.
//!
//! Wiremock/fixture only: no network, no real credentials, no real money.
//!
//! TDD: this file is written red before the implementation (TODO-M12 T1–T5).

#![cfg(all(feature = "client-a", feature = "client-tw"))]

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

use broker_client::client::a::OrderState;
use broker_client::client::tw::{OrderRecord as TwOrderRecord, TwOrderState};
use broker_client::error::ErrorClass;
use broker_client::{
    AClient, AOrderRequest, ClientConfig, Error, Order, OrderRequest, ReplaceRequest, TwClient,
};
use serde_json::{Value, json};
use wiremock::matchers::{body_json, method, path};
use wiremock::{Mock, MockServer, ResponseTemplate};

// ---------------------------------------------------------------------------
// Shared helpers
// ---------------------------------------------------------------------------

fn a_client(server: &MockServer) -> AClient {
    AClient::new(ClientConfig::new(server.uri()).retry(0))
}

fn a_live_client(server: &MockServer) -> AClient {
    a_client(server)
        .with_live_writes(true)
        .with_live_approval("test-approval")
}

fn tw_client(server: &MockServer) -> TwClient {
    TwClient::new(ClientConfig::new(server.uri()).retry(0))
}

fn tw_live_client(server: &MockServer) -> TwClient {
    tw_client(server)
        .with_live_writes(true)
        .with_live_approval("test-approval")
}

fn a_order(value: Value) -> Order {
    serde_json::from_value(value).expect("a::Order fixture must deserialize")
}

fn tw_record(value: Value) -> TwOrderRecord {
    serde_json::from_value(value).expect("tw::types::OrderRecord fixture must deserialize")
}

fn api_error(code: &str, status: Option<u16>) -> Error {
    Error::Api {
        code: code.to_owned(),
        message: "error".to_owned(),
        detail: json!({}),
        status,
    }
}

fn assert_live_gate_rejected(err: Error, label: &str) {
    match err {
        Error::InvalidRequest(message) => {
            let lower = message.to_ascii_lowercase();
            assert!(
                lower.contains("live write gate"),
                "{label}: rejection must name the live write gate, got {message:?}"
            );
            assert!(
                lower.contains("approval"),
                "{label}: rejection must name the missing approval id, got {message:?}"
            );
        }
        other => panic!("{label}: expected InvalidRequest, got {other:?}"),
    }
}

fn assert_mock_only_rejected(err: Error, label: &str) {
    match err {
        Error::InvalidRequest(message) => {
            let lower = message.to_ascii_lowercase();
            assert!(
                lower.contains("mock-only"),
                "{label}: expected the legacy mock-only rejection, got {message:?}"
            );
        }
        other => panic!("{label}: expected InvalidRequest, got {other:?}"),
    }
}

fn expected_retryable(class: &ErrorClass) -> bool {
    matches!(
        class,
        ErrorClass::Timeout
            | ErrorClass::Transport
            | ErrorClass::RateLimited
            | ErrorClass::ServerError
    )
}

fn expected_ambiguous(class: &ErrorClass) -> bool {
    matches!(
        class,
        ErrorClass::Timeout
            | ErrorClass::Transport
            | ErrorClass::Decode
            | ErrorClass::ServerError
            | ErrorClass::Unknown
    )
}

fn assert_class(err: &Error, expected: ErrorClass, label: &str) {
    assert_eq!(err.class(), expected, "{label}: class for {err:?}");
    assert_eq!(
        err.is_retryable(),
        expected_retryable(&expected),
        "{label}: is_retryable for {err:?}"
    );
    assert_eq!(
        err.is_ambiguous(),
        expected_ambiguous(&expected),
        "{label}: is_ambiguous for {err:?}"
    );
    assert_eq!(
        err.is_definite(),
        !expected_ambiguous(&expected),
        "{label}: is_definite for {err:?}"
    );
}

// ---------------------------------------------------------------------------
// T1 — A live write gate truth table
// ---------------------------------------------------------------------------

#[tokio::test]
async fn a_live_gate_defaults_closed_and_rejects_every_live_write_with_zero_http() {
    let server = MockServer::start().await;
    let base = || a_client(&server);
    let closed_clients = [
        ("default", base()),
        ("live_writes_only", base().with_live_writes(true)),
        ("approval_only", base().with_live_approval("test-approval")),
        (
            "live_writes_false_with_approval",
            base()
                .with_live_writes(false)
                .with_live_approval("test-approval"),
        ),
        (
            "blank_approval",
            base().with_live_writes(true).with_live_approval("   "),
        ),
        (
            "empty_approval",
            base().with_live_writes(true).with_live_approval(""),
        ),
    ];

    for (label, client) in closed_clients {
        assert!(
            !client.live_write_gate_open(),
            "{label}: the live write gate must stay closed"
        );

        let submit = AOrderRequest::new("C001", "512100", "buy", 3.305, 100, false);
        assert_live_gate_rejected(
            client.submit_order(&submit).await.unwrap_err(),
            &format!("{label} submit_order"),
        );
        assert_live_gate_rejected(
            client
                .cancel_order("C001", Some("manual"))
                .await
                .unwrap_err(),
            &format!("{label} cancel_order"),
        );
        assert_live_gate_rejected(
            client
                .replace_order("C001", &ReplaceRequest::price("H1", 3.3, false))
                .await
                .unwrap_err(),
            &format!("{label} replace_order"),
        );
        // A replace with dry_run=true has no gate exception.
        assert_live_gate_rejected(
            client
                .replace_order("C001", &ReplaceRequest::price("H1", 3.3, true))
                .await
                .unwrap_err(),
            &format!("{label} replace_order dry_run"),
        );
    }

    assert!(
        server.received_requests().await.unwrap().is_empty(),
        "closed live write gate must reject A write methods with zero HTTP"
    );
}

#[tokio::test]
async fn a_live_gate_opens_only_with_live_writes_and_non_blank_approval() {
    let server = MockServer::start().await;
    let base = || a_client(&server);

    assert!(
        base()
            .with_live_writes(true)
            .with_live_approval("test-approval")
            .live_write_gate_open()
    );
    assert!(
        base()
            .with_live_approval("  approved-id  ")
            .with_live_writes(true)
            .live_write_gate_open()
    );
    assert!(
        !base()
            .with_live_writes(true)
            .with_live_approval("test-approval")
            .with_live_writes(false)
            .live_write_gate_open()
    );
    assert!(
        !base()
            .with_live_writes(true)
            .with_live_approval("test-approval")
            .with_live_approval(" \t\n ")
            .live_write_gate_open()
    );
}

#[tokio::test]
async fn a_live_gate_open_allows_live_submit_cancel_replace_with_unchanged_bytes() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/v1/orders"))
        .and(body_json(json!({
            "client_order_id": "C001",
            "symbol": "512100",
            "side": "buy",
            "price": 3.305,
            "quantity": 100,
            "dry_run": false
        })))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "client_order_id": "C001",
            "status": "Submitted",
            "dry_run": false
        })))
        .mount(&server)
        .await;
    Mock::given(method("POST"))
        .and(path("/v1/orders/C002/cancel"))
        .and(body_json(json!({"reason": "manual"})))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "client_order_id": "C002",
            "status": "Cancelled",
            "message": "已撤",
            "reason": "manual",
            "contract_id": "H002",
            "is_final": true,
            "status_semantic": "cancelled"
        })))
        .mount(&server)
        .await;
    Mock::given(method("POST"))
        .and(path("/v1/orders/C003/replace"))
        .and(body_json(json!({
            "action": "replace",
            "order_no": "H1",
            "new_price": 3.3,
            "new_quantity": 200,
            "dry_run": false
        })))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "client_order_id": "C003",
            "status": "Filled",
            "price": 3.3,
            "quantity": 200.0,
            "previous_price": 3.25,
            "previous_quantity": 100.0,
            "replace_status": "confirmed",
            "message": "改单成功",
            "is_final": false
        })))
        .mount(&server)
        .await;

    let a = a_live_client(&server);
    assert!(a.live_write_gate_open());

    let submitted = a
        .submit_order(&AOrderRequest::new(
            "C001", "512100", "buy", 3.305, 100, false,
        ))
        .await
        .unwrap();
    assert_eq!(submitted.status.as_deref(), Some("Submitted"));

    let cancelled = a.cancel_order("C002", Some("manual")).await.unwrap();
    assert_eq!(cancelled.reason.as_deref(), Some("manual"));
    assert_eq!(cancelled.order_no.as_deref(), Some("H002"));
    assert_eq!(cancelled.state(), Some(OrderState::Cancelled));
    assert!(cancelled.is_final());

    let replaced = a
        .replace_order(
            "C003",
            &ReplaceRequest::builder("H1", false)
                .with_price(3.3)
                .with_quantity(200),
        )
        .await
        .unwrap();
    assert_eq!(replaced.replace_status.as_deref(), Some("confirmed"));
    assert_eq!(replaced.previous_price, Some(3.25));
    assert_eq!(replaced.previous_quantity, Some(100.0));
    assert_eq!(replaced.state(), Some(OrderState::Working));
    assert!(!replaced.is_final());

    let requests = server.received_requests().await.unwrap();
    assert_eq!(requests.len(), 3);
    assert_eq!(requests[0].url.path(), "/v1/orders");
    assert_eq!(
        String::from_utf8(requests[0].body.clone()).unwrap(),
        r#"{"client_order_id":"C001","symbol":"512100","side":"buy","price":3.305,"quantity":100,"dry_run":false}"#
    );
    assert_eq!(requests[1].url.path(), "/v1/orders/C002/cancel");
    assert_eq!(
        String::from_utf8(requests[1].body.clone()).unwrap(),
        r#"{"reason":"manual"}"#
    );
    assert_eq!(requests[2].url.path(), "/v1/orders/C003/replace");
    assert_eq!(
        String::from_utf8(requests[2].body.clone()).unwrap(),
        r#"{"action":"replace","order_no":"H1","new_price":3.3,"new_quantity":200,"dry_run":false}"#
    );
}

#[tokio::test]
async fn a_mock_dry_run_and_submit_mock_order_bypass_the_closed_live_gate() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/v1/orders"))
        .and(body_json(json!({
            "client_order_id": "m1",
            "symbol": "512100",
            "side": "buy",
            "price": 3.305,
            "quantity": 100,
            "dry_run": false,
            "mock": true
        })))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "client_order_id": "m1",
            "status": "Filled",
            "mock": true,
            "filled_quantity": 100.0
        })))
        .mount(&server)
        .await;
    Mock::given(method("POST"))
        .and(path("/v1/orders"))
        .and(body_json(json!({
            "client_order_id": "d1",
            "symbol": "512100",
            "side": "buy",
            "price": 3.305,
            "quantity": 100,
            "dry_run": true
        })))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "client_order_id": "d1",
            "status": "Submitted",
            "dry_run": true
        })))
        .mount(&server)
        .await;
    Mock::given(method("POST"))
        .and(path("/v1/orders"))
        .and(body_json(json!({
            "client_order_id": "s1",
            "symbol": "512100",
            "side": "buy",
            "price": 3.305,
            "quantity": 100,
            "dry_run": false,
            "mock": true,
            "account": "dca"
        })))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "client_order_id": "s1",
            "status": "Filled",
            "mock": true,
            "account": "dca",
            "filled_quantity": 100.0
        })))
        .mount(&server)
        .await;

    let a = a_client(&server);
    assert!(!a.live_write_gate_open());

    let mock_order = a
        .submit_order(&AOrderRequest::mock("m1", "512100", "buy", 3.305, 100))
        .await
        .unwrap();
    assert_eq!(mock_order.mock, Some(true));
    assert_eq!(mock_order.status.as_deref(), Some("Filled"));

    let dry_run = a
        .submit_order(&AOrderRequest::new("d1", "512100", "buy", 3.305, 100, true))
        .await
        .unwrap();
    assert_eq!(dry_run.dry_run, Some(true));

    let receipt = a
        .submit_mock_order(
            Some("dca"),
            &AOrderRequest::new("s1", "512100", "buy", 3.305, 100, false),
        )
        .await
        .unwrap();
    assert_eq!(receipt.mock, Some(true));
    assert_eq!(receipt.account.as_deref(), Some("dca"));

    assert_eq!(server.received_requests().await.unwrap().len(), 3);
}

#[tokio::test]
async fn a_resting_mock_order_still_bypasses_the_closed_live_gate() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/v1/orders"))
        .and(body_json(json!({
            "client_order_id": "dca-20261228-512690-q100",
            "symbol": "512690",
            "side": "buy",
            "price": 0.48,
            "quantity": 100,
            "dry_run": false,
            "mock": true,
            "account": "dca",
            "mock_execution": "resting",
            "parent_id": "dca-20261228-512690",
            "daily_max_quantity": 200
        })))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "client_order_id": "dca-20261228-512690-q100",
            "status": "Working",
            "quantity": 100.0,
            "filled_quantity": 0.0,
            "mock": true,
            "dry_run": false,
            "symbol": "512690",
            "mock_execution": "resting",
            "parent_id": "dca-20261228-512690",
            "is_final": false
        })))
        .expect(1)
        .mount(&server)
        .await;

    let a = a_client(&server).with_mock_only(true);
    assert!(!a.live_write_gate_open());
    let request = AOrderRequest::new(
        "dca-20261228-512690-q100",
        "512690",
        "buy",
        0.48,
        100,
        false,
    );
    let order = a
        .submit_resting_mock_order("dca", &request, "dca-20261228-512690", 200)
        .await
        .unwrap();
    assert_eq!(order.status.as_deref(), Some("Working"));
    assert_eq!(order.filled_quantity, Some(0.0));
}

#[tokio::test]
async fn a_mock_only_old_behavior_is_preserved_with_closed_and_open_live_gate() {
    let server = MockServer::start().await;
    let clients = [
        (
            "mock_only_closed_gate",
            a_client(&server).with_mock_only(true),
        ),
        (
            "mock_only_open_gate",
            a_live_client(&server).with_mock_only(true),
        ),
    ];

    for (label, client) in clients {
        let live = AOrderRequest::new("C001", "512100", "buy", 3.305, 100, false);
        assert_mock_only_rejected(
            client.submit_order(&live).await.unwrap_err(),
            &format!("{label} submit_order"),
        );
        let dry = AOrderRequest::new("C002", "512100", "buy", 3.305, 100, true);
        assert_mock_only_rejected(
            client.submit_order(&dry).await.unwrap_err(),
            &format!("{label} dry-run submit_order"),
        );
        assert_mock_only_rejected(
            client
                .cancel_order("C001", Some("manual"))
                .await
                .unwrap_err(),
            &format!("{label} cancel_order"),
        );
        assert_mock_only_rejected(
            client
                .replace_order("C001", &ReplaceRequest::price("H1", 3.3, false))
                .await
                .unwrap_err(),
            &format!("{label} replace_order"),
        );
    }
    assert!(
        server.received_requests().await.unwrap().is_empty(),
        "mock-only gate must short-circuit before any HTTP"
    );

    // The legacy mock-only client still allows mock submits with a closed
    // live gate.
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/v1/orders"))
        .and(body_json(json!({
            "client_order_id": "m1",
            "symbol": "512100",
            "side": "buy",
            "price": 3.305,
            "quantity": 100,
            "dry_run": false,
            "mock": true
        })))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "client_order_id": "m1",
            "status": "Filled",
            "mock": true
        })))
        .mount(&server)
        .await;
    let a = a_client(&server).with_mock_only(true);
    let order = a
        .submit_order(&AOrderRequest::mock("m1", "512100", "buy", 3.305, 100))
        .await
        .unwrap();
    assert_eq!(order.mock, Some(true));
    assert_eq!(server.received_requests().await.unwrap().len(), 1);
}

// ---------------------------------------------------------------------------
// T1 — TW live write gate truth table
// ---------------------------------------------------------------------------

#[tokio::test]
async fn tw_live_gate_defaults_closed_and_rejects_every_real_write_with_zero_http() {
    let server = MockServer::start().await;
    let base = || tw_client(&server);
    let closed_clients = [
        ("default", base()),
        ("live_writes_only", base().with_live_writes(true)),
        ("approval_only", base().with_live_approval("test-approval")),
        (
            "live_writes_false_with_approval",
            base()
                .with_live_writes(false)
                .with_live_approval("test-approval"),
        ),
        (
            "blank_approval",
            base().with_live_writes(true).with_live_approval("   "),
        ),
        (
            "empty_approval",
            base().with_live_writes(true).with_live_approval(""),
        ),
    ];

    for (label, client) in closed_clients {
        assert!(
            !client.live_write_gate_open(),
            "{label}: the live write gate must stay closed"
        );

        let new_order = OrderRequest::new("C001", "S1", "2330", "B", 500.0, 10, "ROD", "LIMIT");
        assert_live_gate_rejected(
            client.submit_stock_order(&new_order).await.unwrap_err(),
            &format!("{label} submit_stock_order"),
        );

        let mut explicit_false = new_order.clone();
        explicit_false.mock = Some(false);
        assert_live_gate_rejected(
            client
                .submit_stock_order(&explicit_false)
                .await
                .unwrap_err(),
            &format!("{label} submit_stock_order mock=false"),
        );

        assert_live_gate_rejected(
            client
                .cancel_order("C002", "S1", "H1", "2026/08/28", "2330", "B")
                .await
                .unwrap_err(),
            &format!("{label} cancel_order"),
        );
        assert_live_gate_rejected(
            client
                .replace_price("C003", "S1", "H1", "2330", "B", 510.0)
                .await
                .unwrap_err(),
            &format!("{label} replace_price"),
        );
        assert_live_gate_rejected(
            client
                .replace_quantity("C004", "S1", "H1", "2330", "B", 20)
                .await
                .unwrap_err(),
            &format!("{label} replace_quantity"),
        );
    }

    assert!(
        server.received_requests().await.unwrap().is_empty(),
        "closed live write gate must reject TW write methods with zero HTTP"
    );
}

#[tokio::test]
async fn tw_live_gate_opens_only_with_live_writes_and_non_blank_approval() {
    let server = MockServer::start().await;
    let base = || tw_client(&server);

    assert!(
        base()
            .with_live_writes(true)
            .with_live_approval("test-approval")
            .live_write_gate_open()
    );
    assert!(
        base()
            .with_live_approval("  approved-id  ")
            .with_live_writes(true)
            .live_write_gate_open()
    );
    assert!(
        !base()
            .with_live_writes(true)
            .with_live_approval("test-approval")
            .with_live_writes(false)
            .live_write_gate_open()
    );
    assert!(
        !base()
            .with_live_writes(true)
            .with_live_approval("test-approval")
            .with_live_approval(" \t\n ")
            .live_write_gate_open()
    );
}

#[tokio::test]
async fn tw_live_gate_open_allows_new_cancel_replace_price_and_quantity_with_unchanged_bytes() {
    let server = MockServer::start().await;
    for (body, status) in [
        (
            json!({
                "client_order_id": "C001",
                "action": "new",
                "account": "S98875005091",
                "stk_code": "2330",
                "side": "B",
                "price": 500.0,
                "quantity": 10,
                "time_in_force": "ROD",
                "price_flag": "LIMIT"
            }),
            "SUBMITTED",
        ),
        (
            json!({
                "client_order_id": "C002",
                "action": "cancel",
                "account": "S1",
                "order_no": "H00001",
                "trade_date": "2026/08/28",
                "stk_code": "2330",
                "side": "B"
            }),
            "CANCELLED",
        ),
        (
            json!({
                "client_order_id": "C003",
                "action": "replace",
                "account": "S1",
                "order_no": "H00001",
                "stk_code": "2330",
                "side": "B",
                "new_price": 510.0
            }),
            "ACCEPTED",
        ),
        (
            json!({
                "client_order_id": "C004",
                "action": "replace",
                "account": "S1",
                "order_no": "H00001",
                "stk_code": "2330",
                "side": "B",
                "new_quantity": 20
            }),
            "ACCEPTED",
        ),
    ] {
        Mock::given(method("POST"))
            .and(path("/api/v1/orders/stock"))
            .and(body_json(body))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!({
                "code": 0,
                "message": "ok",
                "data": {"client_order_id": "C001", "status": status}
            })))
            .mount(&server)
            .await;
    }

    let tw = tw_live_client(&server);
    assert!(tw.live_write_gate_open());

    let new_order = OrderRequest::new(
        "C001",
        "S98875005091",
        "2330",
        "B",
        500.0,
        10,
        "ROD",
        "LIMIT",
    );
    assert_eq!(
        tw.submit_stock_order(&new_order)
            .await
            .unwrap()
            .status
            .as_deref(),
        Some("SUBMITTED")
    );
    assert_eq!(
        tw.cancel_order("C002", "S1", "H00001", "2026/08/28", "2330", "B")
            .await
            .unwrap()
            .status
            .as_deref(),
        Some("CANCELLED")
    );
    assert_eq!(
        tw.replace_price("C003", "S1", "H00001", "2330", "B", 510.0)
            .await
            .unwrap()
            .status
            .as_deref(),
        Some("ACCEPTED")
    );
    assert_eq!(
        tw.replace_quantity("C004", "S1", "H00001", "2330", "B", 20)
            .await
            .unwrap()
            .status
            .as_deref(),
        Some("ACCEPTED")
    );

    let requests = server.received_requests().await.unwrap();
    assert_eq!(requests.len(), 4);
    for request in &requests {
        assert_eq!(request.url.path(), "/api/v1/orders/stock");
    }
    assert_eq!(
        String::from_utf8(requests[0].body.clone()).unwrap(),
        r#"{"client_order_id":"C001","action":"new","account":"S98875005091","stk_code":"2330","side":"B","price":500.0,"quantity":10,"time_in_force":"ROD","price_flag":"LIMIT"}"#
    );
    assert_eq!(
        String::from_utf8(requests[1].body.clone()).unwrap(),
        r#"{"client_order_id":"C002","action":"cancel","account":"S1","order_no":"H00001","trade_date":"2026/08/28","stk_code":"2330","side":"B"}"#
    );
    assert_eq!(
        String::from_utf8(requests[2].body.clone()).unwrap(),
        r#"{"client_order_id":"C003","action":"replace","account":"S1","order_no":"H00001","stk_code":"2330","side":"B","new_price":510.0}"#
    );
    assert_eq!(
        String::from_utf8(requests[3].body.clone()).unwrap(),
        r#"{"client_order_id":"C004","action":"replace","account":"S1","order_no":"H00001","stk_code":"2330","side":"B","new_quantity":20}"#
    );
}

#[tokio::test]
async fn tw_explicit_mock_false_is_gated_when_closed_and_sent_unchanged_when_open() {
    let server = MockServer::start().await;
    let mut request = OrderRequest::new("C-REAL", "S1", "2330", "B", 500.0, 10, "ROD", "LIMIT");
    request.mock = Some(false);

    let closed = tw_client(&server);
    assert_live_gate_rejected(
        closed.submit_stock_order(&request).await.unwrap_err(),
        "TW explicit mock=false with closed gate",
    );
    assert!(server.received_requests().await.unwrap().is_empty());

    Mock::given(method("POST"))
        .and(path("/api/v1/orders/stock"))
        .and(body_json(json!({
            "client_order_id": "C-REAL",
            "action": "new",
            "account": "S1",
            "stk_code": "2330",
            "side": "B",
            "price": 500.0,
            "quantity": 10,
            "time_in_force": "ROD",
            "price_flag": "LIMIT",
            "mock": false
        })))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "code": 0,
            "message": "ok",
            "data": {"client_order_id": "C-REAL", "status": "SUBMITTED"}
        })))
        .mount(&server)
        .await;
    let open = tw_live_client(&server);
    assert_eq!(
        open.submit_stock_order(&request)
            .await
            .unwrap()
            .status
            .as_deref(),
        Some("SUBMITTED")
    );
    assert_eq!(server.received_requests().await.unwrap().len(), 1);
}

#[tokio::test]
async fn tw_mock_writes_are_allowed_without_the_live_gate() {
    let server = MockServer::start().await;
    for (body, status) in [
        (
            json!({
                "client_order_id": "M-NEW",
                "action": "new",
                "account": "MOCK-TEST",
                "stk_code": "2330",
                "side": "B",
                "price": 100.0,
                "quantity": 10,
                "time_in_force": "ROD",
                "price_flag": "LIMIT",
                "mock": true
            }),
            "FILLED",
        ),
        (
            json!({
                "client_order_id": "M-CXL",
                "action": "cancel",
                "account": "MOCK-TEST",
                "order_no": "MOCK-1",
                "trade_date": "2026/12/28",
                "stk_code": "2330",
                "side": "B",
                "mock": true
            }),
            "CANCELLED",
        ),
        (
            json!({
                "client_order_id": "M-RP",
                "action": "replace",
                "account": "MOCK-TEST",
                "order_no": "MOCK-1",
                "stk_code": "2330",
                "side": "B",
                "new_price": 101.0,
                "mock": true
            }),
            "ACCEPTED",
        ),
    ] {
        Mock::given(method("POST"))
            .and(path("/api/v1/orders/stock"))
            .and(body_json(body))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!({
                "code": 0,
                "message": "ok",
                "data": {"client_order_id": "M-NEW", "status": status}
            })))
            .mount(&server)
            .await;
    }

    let tw = tw_client(&server);
    assert!(!tw.live_write_gate_open());

    let new_mock = OrderRequest::new("M-NEW", "MOCK-TEST", "2330", "B", 100.0, 10, "ROD", "LIMIT")
        .with_mock(true);
    let cancel_mock =
        OrderRequest::cancel("M-CXL", "MOCK-TEST", "MOCK-1", "2026/12/28", "2330", "B")
            .with_mock(true);
    let replace_mock =
        OrderRequest::replace_price("M-RP", "MOCK-TEST", "MOCK-1", "2330", "B", 101.0)
            .with_mock(true);

    assert_eq!(
        tw.submit_stock_order(&new_mock)
            .await
            .unwrap()
            .status
            .as_deref(),
        Some("FILLED")
    );
    assert_eq!(
        tw.submit_stock_order(&cancel_mock)
            .await
            .unwrap()
            .status
            .as_deref(),
        Some("CANCELLED")
    );
    assert_eq!(
        tw.submit_stock_order(&replace_mock)
            .await
            .unwrap()
            .status
            .as_deref(),
        Some("ACCEPTED")
    );
    assert_eq!(server.received_requests().await.unwrap().len(), 3);
}

#[tokio::test]
async fn tw_mock_account_management_endpoints_bypass_the_closed_live_gate() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/api/v1/mock/accounts/init"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "code": 0,
            "message": "ok",
            "data": {
                "account": "MOCK-TEST",
                "cash": 100000.0,
                "positions": {},
                "active": true,
                "created_at": "2026-12-28T00:00:00+00:00",
                "updated_at": "2026-12-28T00:00:00+00:00"
            }
        })))
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .and(path("/api/v1/mock/accounts/MOCK%2DTEST"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "code": 0,
            "message": "ok",
            "data": {
                "account": "MOCK-TEST",
                "cash": 100000.0,
                "positions": {},
                "active": true,
                "created_at": "2026-12-28T00:00:00+00:00",
                "updated_at": "2026-12-28T00:00:00+00:00"
            }
        })))
        .mount(&server)
        .await;
    Mock::given(method("DELETE"))
        .and(path("/api/v1/mock/accounts/MOCK%2DTEST"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "code": 0,
            "message": "ok",
            "data": {
                "account": "MOCK-TEST",
                "cash": 100000.0,
                "positions": {},
                "active": false,
                "created_at": "2026-12-28T00:00:00+00:00",
                "updated_at": "2026-12-28T00:00:00+00:00"
            }
        })))
        .mount(&server)
        .await;

    let tw = tw_client(&server);
    assert!(!tw.live_write_gate_open());

    let request = broker_client::TwMockAccountInitRequest {
        account: "MOCK-TEST".to_owned(),
        cash: 100000.0,
        positions: Vec::new(),
    };
    assert_eq!(
        tw.init_mock_account(&request).await.unwrap().account,
        "MOCK-TEST"
    );
    assert_eq!(
        tw.mock_account("MOCK-TEST").await.unwrap().account,
        "MOCK-TEST"
    );
    assert!(
        !tw.deactivate_mock_account("MOCK-TEST")
            .await
            .unwrap()
            .active
    );
    assert_eq!(server.received_requests().await.unwrap().len(), 3);
}

#[tokio::test]
async fn tw_mock_order_final_error_preserves_code_and_status() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/api/v1/orders/stock"))
        .respond_with(ResponseTemplate::new(409).set_body_json(json!({
            "detail": {
                "code": "MOCK_ORDER_FINAL",
                "message": "mock order is already final",
                "detail": {}
            }
        })))
        .mount(&server)
        .await;

    let tw = tw_client(&server);
    let cancel = OrderRequest::cancel("M-CXL", "MOCK-TEST", "MOCK-1", "2026/12/28", "2330", "B")
        .with_mock(true);
    match tw.submit_stock_order(&cancel).await.unwrap_err() {
        Error::Api {
            code,
            message,
            status,
            ..
        } => {
            assert_eq!(code, "MOCK_ORDER_FINAL");
            assert_eq!(status, Some(409));
            assert!(message.contains("final"));
        }
        other => panic!("expected Api error, got {other:?}"),
    }
    assert_eq!(server.received_requests().await.unwrap().len(), 1);
}

// ---------------------------------------------------------------------------
// T2 — A/TW partial fill helpers and state matrices
// ---------------------------------------------------------------------------

#[test]
fn a_order_partial_fill_helpers_fail_closed() {
    let missing = a_order(json!({"status": "部分成交"}));
    assert!(missing.is_partially_filled());
    assert_eq!(missing.filled_quantity_value(), None);
    assert_eq!(missing.remaining_quantity(100.0), None);
    assert_eq!(missing.filled_delta(0.0), None);

    let partial = a_order(json!({
        "status": "部分成交",
        "quantity": 100.0,
        "filled_quantity": 40.0
    }));
    assert_eq!(partial.filled_quantity_value(), Some(40.0));
    assert_eq!(partial.remaining_quantity(100.0), Some(60.0));
    assert_eq!(partial.remaining_quantity(40.0), Some(0.0));
    assert_eq!(partial.remaining_quantity(39.9), None, "filled > ordered");
    assert_eq!(partial.remaining_quantity(0.0), None);
    assert_eq!(partial.remaining_quantity(-1.0), None);
    assert_eq!(partial.remaining_quantity(f64::NAN), None);
    assert_eq!(partial.remaining_quantity(f64::INFINITY), None);
    assert_eq!(partial.remaining_quantity(f64::NEG_INFINITY), None);

    assert_eq!(partial.filled_delta(0.0), Some(40.0));
    assert_eq!(partial.filled_delta(20.0), Some(20.0));
    assert_eq!(partial.filled_delta(40.0), Some(0.0));
    assert_eq!(partial.filled_delta(41.0), None, "filled regression");
    assert_eq!(partial.filled_delta(-1.0), None, "negative previous");
    assert_eq!(partial.filled_delta(f64::NAN), None);
    assert_eq!(partial.filled_delta(f64::INFINITY), None);
    assert_eq!(partial.filled_delta(f64::NEG_INFINITY), None);

    let zero = a_order(json!({"status": "Working", "filled_quantity": 0.0}));
    assert_eq!(zero.filled_quantity_value(), Some(0.0));
    assert_eq!(zero.remaining_quantity(100.0), Some(100.0));
    assert_eq!(zero.filled_delta(0.0), Some(0.0));

    for bad in [-1.0, f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
        let mut order = a_order(json!({"status": "部分成交"}));
        order.filled_quantity = Some(bad);
        assert_eq!(order.filled_quantity_value(), None, "filled {bad}");
        assert_eq!(order.remaining_quantity(100.0), None, "filled {bad}");
        assert_eq!(order.filled_delta(0.0), None, "filled {bad}");
    }

    let negative = a_order(json!({"status": "部分成交", "filled_quantity": -1.0}));
    assert_eq!(negative.filled_quantity_value(), None);
    assert_eq!(negative.remaining_quantity(100.0), None);
    assert_eq!(negative.filled_delta(0.0), None);
}

#[test]
fn a_order_state_matrix_drives_partial_fill_and_finality() {
    // Live `Filled` is working (possibly partially filled): partial-ness is
    // derived from remaining/delta, never from the raw status.
    let live_working = a_order(json!({
        "status": "Filled",
        "mock": false,
        "quantity": 100.0,
        "filled_quantity": 40.0,
        "is_final": false
    }));
    assert_eq!(live_working.state(), Some(OrderState::Working));
    assert!(!live_working.is_final());
    assert!(!live_working.is_terminal());
    assert!(!live_working.is_partially_filled());
    assert!(live_working.was_accepted());
    assert_eq!(live_working.remaining_quantity(100.0), Some(60.0));
    assert_eq!(live_working.filled_delta(0.0), Some(40.0));

    let live_filled_no_mock = a_order(json!({"status": "Filled"}));
    assert_eq!(live_filled_no_mock.state(), Some(OrderState::Working));
    assert!(!live_filled_no_mock.is_final());
    assert!(!live_filled_no_mock.is_partially_filled());

    let confirmed = a_order(json!({"status": "Confirmed", "mock": false}));
    assert_eq!(confirmed.state(), Some(OrderState::Filled));
    assert!(confirmed.is_final());
    assert!(confirmed.is_terminal());
    assert!(!confirmed.is_partially_filled());

    let mock_filled = a_order(json!({
        "status": "Filled",
        "mock": true,
        "quantity": 100.0,
        "filled_quantity": 100.0
    }));
    assert_eq!(mock_filled.state(), Some(OrderState::Filled));
    assert!(mock_filled.is_final());
    assert!(!mock_filled.is_partially_filled());
    assert_eq!(mock_filled.remaining_quantity(100.0), Some(0.0));

    let panel_partial = a_order(json!({"status": "部分成交"}));
    assert_eq!(panel_partial.state(), Some(OrderState::PartiallyFilled));
    assert!(panel_partial.is_partially_filled());
    assert!(!panel_partial.is_final());

    let panel_partial_short = a_order(json!({"status": "部成"}));
    assert_eq!(
        panel_partial_short.state(),
        Some(OrderState::PartiallyFilled)
    );
    assert!(panel_partial_short.is_partially_filled());

    let resting_partial = a_order(json!({
        "status": "PartiallyFilled",
        "mock": true,
        "mock_execution": "resting"
    }));
    assert_eq!(resting_partial.state(), Some(OrderState::PartiallyFilled));
    assert!(resting_partial.is_partially_filled());
    assert!(!resting_partial.is_final());

    let panel_filled = a_order(json!({"status": "已成"}));
    assert_eq!(panel_filled.state(), Some(OrderState::Filled));
    assert!(panel_filled.is_final());
    assert!(!panel_filled.is_partially_filled());

    let panel_cancelled = a_order(json!({"status": "已撤"}));
    assert_eq!(panel_cancelled.state(), Some(OrderState::Cancelled));
    assert!(panel_cancelled.is_final());
    assert!(!panel_cancelled.is_partially_filled());

    let panel_pending_cancel = a_order(json!({"status": "待撤"}));
    assert_eq!(
        panel_pending_cancel.state(),
        Some(OrderState::PendingCancel)
    );
    assert!(!panel_pending_cancel.is_final());
    assert!(!panel_pending_cancel.is_partially_filled());

    let panel_void = a_order(json!({"status": "已废"}));
    assert_eq!(panel_void.state(), Some(OrderState::Void));
    assert!(panel_void.is_final());
    assert!(!panel_void.is_partially_filled());

    let panel_working = a_order(json!({"status": "已报"}));
    assert_eq!(panel_working.state(), Some(OrderState::Working));
    assert!(!panel_working.is_final());
    assert!(!panel_working.is_partially_filled());

    let manual = a_order(json!({"status": "NeedManualReview"}));
    assert_eq!(manual.state(), Some(OrderState::NeedManualReview));
    assert!(!manual.is_final());
    assert!(!manual.is_partially_filled());
    assert!(manual.was_accepted());

    let rejected = a_order(json!({"status": "Rejected"}));
    assert_eq!(rejected.state(), Some(OrderState::Rejected));
    assert!(rejected.is_final());
    assert!(!rejected.was_accepted());

    let failed = a_order(json!({"status": "Failed"}));
    assert_eq!(failed.state(), Some(OrderState::Failed));
    assert!(failed.is_final());
    assert!(!failed.was_accepted());

    for status in ["", "mystery"] {
        let unknown = a_order(json!({"status": status}));
        assert_eq!(unknown.state(), None, "status {status:?}");
        assert!(!unknown.is_final());
        assert!(!unknown.is_partially_filled());
        assert_eq!(unknown.was_accepted(), !status.is_empty());
    }
    let no_status = a_order(json!({}));
    assert_eq!(no_status.state(), None);
    assert!(!no_status.is_partially_filled());
    assert!(!no_status.is_final());
    assert!(!no_status.was_accepted());

    // Explicit server `is_final` keeps precedence without rewriting `state()`.
    let explicit_final = a_order(json!({
        "status": "Filled",
        "mock": false,
        "is_final": true
    }));
    assert_eq!(explicit_final.state(), Some(OrderState::Working));
    assert!(explicit_final.is_final());
    assert!(!explicit_final.is_partially_filled());

    let explicit_working = a_order(json!({
        "status": "Confirmed",
        "is_final": false
    }));
    assert_eq!(explicit_working.state(), Some(OrderState::Filled));
    assert!(!explicit_working.is_final());
    assert!(!explicit_working.is_partially_filled());
}

const TW_STATE_CASES: &[(&str, TwOrderState, bool, bool, bool)] = &[
    // (wire status, state, is_final, is_partially_filled, is_working)
    ("PENDING", TwOrderState::Pending, false, false, true),
    ("SUBMITTED", TwOrderState::Submitted, false, false, true),
    ("ACCEPTED", TwOrderState::Accepted, false, false, true),
    (
        "PARTIALLY_FILLED",
        TwOrderState::PartiallyFilled,
        false,
        true,
        true,
    ),
    ("FILLED", TwOrderState::Filled, true, false, false),
    ("CANCELLED", TwOrderState::Cancelled, true, false, false),
    ("REJECTED", TwOrderState::Rejected, true, false, false),
    ("FAILED", TwOrderState::Failed, true, false, false),
    (
        "NEED_MANUAL_REVIEW",
        TwOrderState::NeedManualReview,
        false,
        false,
        false,
    ),
];

#[test]
fn tw_order_state_parse_and_predicates_matrix() {
    for &(raw, expected, is_final, is_partial, is_working) in TW_STATE_CASES {
        let parsed =
            TwOrderState::parse(raw).unwrap_or_else(|| panic!("{raw} must parse as {expected:?}"));
        assert_eq!(parsed, expected);
        assert_eq!(parsed.is_final(), is_final, "{raw}.is_final()");
        assert_eq!(
            parsed.is_partially_filled(),
            is_partial,
            "{raw}.is_partially_filled()"
        );
        assert_eq!(parsed.is_working(), is_working, "{raw}.is_working()");

        let lower = format!("  {}  ", raw.to_ascii_lowercase());
        assert_eq!(TwOrderState::parse(&lower), Some(expected), "{lower:?}");
    }
    assert_eq!(
        TwOrderState::parse("  Partially_Filled  "),
        Some(TwOrderState::PartiallyFilled)
    );

    for raw in ["", "   ", "UNKNOWN", "OPEN", "HOLD", "PENDINGX"] {
        assert_eq!(TwOrderState::parse(raw), None, "raw {raw:?}");
    }
}

#[test]
fn tw_order_record_helpers_use_actual_wire_fields_and_fail_closed() {
    // Actual TW wire shape (server M10): top-level `filled_qty` / `remaining_qty`
    // alongside `status` and the additive semantic fields.
    let partial = tw_record(json!({
        "client_order_id": "TW-PARTIAL-1",
        "status": "PARTIALLY_FILLED",
        "order_no": "MOCK-1",
        "trade_date": "2026/12/28",
        "account": "MOCK-TEST",
        "stk_code": "2330",
        "side": "B",
        "price": 100.0,
        "quantity": 5.0,
        "filled_qty": 2,
        "remaining_qty": 3,
        "avg_price": 99.5,
        "is_final": false,
        "status_semantic": "partial"
    }));
    assert_eq!(partial.state(), Some(TwOrderState::PartiallyFilled));
    assert!(!partial.is_final());
    assert!(partial.is_partially_filled());
    assert_eq!(partial.filled_quantity_value(), Some(2.0));
    assert_eq!(partial.remaining_quantity(5.0), Some(3.0));
    assert_eq!(partial.filled_delta(1.0), Some(1.0));
    assert_eq!(partial.filled_delta(2.0), Some(0.0));
    assert_eq!(partial.filled_delta(3.0), None, "filled regression");
    assert_eq!(partial.filled_delta(-1.0), None, "negative previous");
    assert_eq!(partial.filled_delta(f64::NAN), None);
    assert_eq!(partial.filled_delta(f64::INFINITY), None);
    assert_eq!(partial.remaining_quantity(2.0), Some(0.0));
    assert_eq!(partial.remaining_quantity(1.9), None, "filled > ordered");
    assert_eq!(partial.remaining_quantity(0.0), None);
    assert_eq!(partial.remaining_quantity(-1.0), None);
    assert_eq!(partial.remaining_quantity(f64::NAN), None);
    assert_eq!(partial.remaining_quantity(f64::INFINITY), None);

    // Legacy `filled_quantity` spelling still works.
    let legacy = tw_record(json!({
        "status": "PARTIALLY_FILLED",
        "filled_quantity": 2.0
    }));
    assert_eq!(legacy.filled_quantity_value(), Some(2.0));
    assert_eq!(legacy.remaining_quantity(5.0), Some(3.0));

    // Accepted order with no fills.
    let accepted = tw_record(json!({
        "status": "ACCEPTED",
        "quantity": 5.0,
        "filled_qty": 0,
        "remaining_qty": 5
    }));
    assert_eq!(accepted.state(), Some(TwOrderState::Accepted));
    assert!(!accepted.is_final());
    assert!(!accepted.is_partially_filled());
    assert_eq!(accepted.filled_quantity_value(), Some(0.0));
    assert_eq!(accepted.remaining_quantity(5.0), Some(5.0));
    assert_eq!(accepted.filled_delta(0.0), Some(0.0));

    // Missing or invalid filled quantity fails closed even when the wire
    // reports `remaining_qty`: no fabricated filled/remaining/delta values.
    let missing_filled = tw_record(json!({
        "status": "PARTIALLY_FILLED",
        "quantity": 5.0,
        "remaining_qty": 3
    }));
    assert_eq!(missing_filled.state(), Some(TwOrderState::PartiallyFilled));
    assert!(missing_filled.is_partially_filled());
    assert_eq!(missing_filled.filled_quantity_value(), None);
    assert_eq!(missing_filled.remaining_quantity(5.0), None);
    assert_eq!(missing_filled.filled_delta(0.0), None);

    let negative = tw_record(json!({
        "status": "PARTIALLY_FILLED",
        "filled_qty": -1
    }));
    assert_eq!(negative.filled_quantity_value(), None);
    assert_eq!(negative.remaining_quantity(5.0), None);
    assert_eq!(negative.filled_delta(0.0), None);

    for bad in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
        let mut record = tw_record(json!({"status": "PARTIALLY_FILLED"}));
        record.filled_quantity = Some(bad);
        assert_eq!(record.filled_quantity_value(), None, "filled {bad}");
        assert_eq!(record.remaining_quantity(5.0), None, "filled {bad}");
        assert_eq!(record.filled_delta(0.0), None, "filled {bad}");
    }
}

#[test]
fn tw_order_record_state_matrix_fails_closed_on_unknown() {
    for &(status, expected, is_final, is_partial, _) in TW_STATE_CASES {
        let record = tw_record(json!({"status": status}));
        assert_eq!(record.state(), Some(expected), "status {status}");
        assert_eq!(record.is_final(), is_final, "status {status}.is_final()");
        assert_eq!(
            record.is_partially_filled(),
            is_partial,
            "status {status}.is_partially_filled()"
        );
    }

    for status in ["", "   ", "UNKNOWN", "OPEN", "HOLD"] {
        let record = tw_record(json!({"status": status}));
        assert_eq!(record.state(), None, "status {status:?}");
        assert!(!record.is_final(), "status {status:?}");
        assert!(!record.is_partially_filled(), "status {status:?}");
    }

    let missing = tw_record(json!({}));
    assert_eq!(missing.state(), None);
    assert!(!missing.is_final());
    assert!(!missing.is_partially_filled());
}

// ---------------------------------------------------------------------------
// T3 — unified error classification
// ---------------------------------------------------------------------------

#[test]
fn error_class_as_str_and_flags_match_all_thirteen_classes() {
    let cases = [
        (
            Error::InvalidRequest("bad".to_owned()),
            ErrorClass::Validation,
            "validation",
            false,
            false,
        ),
        (
            Error::Http {
                status: 401,
                body: String::new(),
            },
            ErrorClass::Authentication,
            "authentication",
            false,
            false,
        ),
        (
            Error::Http {
                status: 403,
                body: String::new(),
            },
            ErrorClass::Permission,
            "permission",
            false,
            false,
        ),
        (
            Error::Http {
                status: 404,
                body: String::new(),
            },
            ErrorClass::NotFound,
            "not_found",
            false,
            false,
        ),
        (
            Error::Http {
                status: 409,
                body: String::new(),
            },
            ErrorClass::IdempotencyConflict,
            "idempotency_conflict",
            false,
            false,
        ),
        (
            api_error("limit_exceeded", None),
            ErrorClass::LimitExceeded,
            "limit_exceeded",
            false,
            false,
        ),
        (
            Error::Http {
                status: 422,
                body: String::new(),
            },
            ErrorClass::RouteError,
            "route_error",
            false,
            false,
        ),
        (
            Error::Http {
                status: 429,
                body: String::new(),
            },
            ErrorClass::RateLimited,
            "rate_limited",
            true,
            false,
        ),
        (
            Error::Http {
                status: 503,
                body: String::new(),
            },
            ErrorClass::ServerError,
            "server_error",
            true,
            true,
        ),
        (Error::Timeout, ErrorClass::Timeout, "timeout", true, true),
        (
            Error::Transport("boom".to_owned()),
            ErrorClass::Transport,
            "transport",
            true,
            true,
        ),
        (
            Error::Decode {
                body: "raw".to_owned(),
                source: "bad".to_owned(),
            },
            ErrorClass::Decode,
            "decode",
            false,
            true,
        ),
        (
            Error::WebSocket("closed".to_owned()),
            ErrorClass::Unknown,
            "unknown",
            false,
            true,
        ),
    ];

    for (err, class, name, retryable, ambiguous) in cases {
        assert_eq!(err.class(), class, "class for {err:?}");
        assert_eq!(class.as_str(), name);
        assert_eq!(err.is_retryable(), retryable, "is_retryable for {err:?}");
        assert_eq!(err.is_ambiguous(), ambiguous, "is_ambiguous for {err:?}");
        assert_eq!(err.is_definite(), !ambiguous, "is_definite for {err:?}");
    }
}

#[test]
fn error_class_maps_every_variant_and_http_status() {
    assert_eq!(
        Error::InvalidRequest("bad".to_owned()).class(),
        ErrorClass::Validation
    );
    assert_eq!(Error::Timeout.class(), ErrorClass::Timeout);
    assert_eq!(
        Error::Transport("boom".to_owned()).class(),
        ErrorClass::Transport
    );
    assert_eq!(
        Error::Decode {
            body: "raw".to_owned(),
            source: "bad".to_owned()
        }
        .class(),
        ErrorClass::Decode
    );
    assert_eq!(
        Error::WebSocket("closed".to_owned()).class(),
        ErrorClass::Unknown
    );
    assert_eq!(
        Error::InvalidUrl("not a url".to_owned()).class(),
        ErrorClass::Unknown
    );

    let http_cases = [
        (400, ErrorClass::Validation),
        (401, ErrorClass::Authentication),
        (403, ErrorClass::Permission),
        (404, ErrorClass::NotFound),
        (409, ErrorClass::IdempotencyConflict),
        (422, ErrorClass::RouteError),
        (429, ErrorClass::RateLimited),
        (500, ErrorClass::ServerError),
        (502, ErrorClass::ServerError),
        (503, ErrorClass::ServerError),
        (599, ErrorClass::ServerError),
        (418, ErrorClass::Unknown),
        (302, ErrorClass::Unknown),
    ];
    for (status, expected) in http_cases {
        let err = Error::Http {
            status,
            body: String::new(),
        };
        assert_class(&err, expected, &format!("http {status}"));
    }
}

#[test]
fn error_class_maps_api_codes_before_falling_back_to_status() {
    let code_cases = [
        ("validation_error", ErrorClass::Validation),
        ("invalid_request", ErrorClass::Validation),
        ("auth_error", ErrorClass::Authentication),
        ("unauthorized", ErrorClass::Authentication),
        ("token_expire", ErrorClass::Authentication),
        ("write_not_approved", ErrorClass::Permission),
        ("forbidden", ErrorClass::Permission),
        ("not_found", ErrorClass::NotFound),
        ("idempotency_conflict", ErrorClass::IdempotencyConflict),
        ("limit_exceeded", ErrorClass::LimitExceeded),
        ("route_error", ErrorClass::RouteError),
        ("rate_limited", ErrorClass::RateLimited),
    ];
    for (code, expected) in code_cases {
        let no_status = api_error(code, None);
        assert_class(
            &no_status,
            expected,
            &format!("api code {code} (no status)"),
        );

        let conflicting_status = if expected == ErrorClass::Validation {
            500
        } else {
            400
        };
        let with_status = api_error(code, Some(conflicting_status));
        assert_class(
            &with_status,
            expected,
            &format!("api code {code} with status {conflicting_status}"),
        );
    }

    let fallback_cases = [
        ("error", Some(400), ErrorClass::Validation),
        ("error", Some(401), ErrorClass::Authentication),
        ("error", Some(403), ErrorClass::Permission),
        ("error", Some(404), ErrorClass::NotFound),
        ("error", Some(409), ErrorClass::IdempotencyConflict),
        ("error", Some(422), ErrorClass::RouteError),
        ("error", Some(429), ErrorClass::RateLimited),
        ("error", Some(500), ErrorClass::ServerError),
        ("error", Some(503), ErrorClass::ServerError),
        ("error", Some(418), ErrorClass::Unknown),
        ("error", None, ErrorClass::Unknown),
        ("ORDER_NOT_FOUND", Some(404), ErrorClass::NotFound),
        (
            "IDEMPOTENCY_CONFLICT",
            Some(409),
            ErrorClass::IdempotencyConflict,
        ),
        ("INVALID_REQUEST", Some(400), ErrorClass::Validation),
        ("RATE_LIMITED", Some(429), ErrorClass::RateLimited),
        (
            "REPLACE_BOTH_FIELDS_UNSUPPORTED",
            Some(400),
            ErrorClass::Validation,
        ),
    ];
    for (code, status, expected) in fallback_cases {
        let err = api_error(code, status);
        assert_class(
            &err,
            expected,
            &format!("api fallback code {code} status {status:?}"),
        );
    }
}

#[test]
fn existing_error_is_retryable_behavior_is_preserved_and_extended_by_class() {
    // Regression from the pre-M12 `src/error.rs` unit tests.
    assert!(Error::Timeout.is_retryable());
    assert!(Error::Transport("boom".to_owned()).is_retryable());
    for status in [429, 500, 503] {
        assert!(
            Error::Http {
                status,
                body: String::new()
            }
            .is_retryable(),
            "HTTP {status}"
        );
        assert!(
            api_error("error", Some(status)).is_retryable(),
            "API status {status}"
        );
    }
    assert!(
        !Error::Http {
            status: 401,
            body: String::new()
        }
        .is_retryable()
    );
    assert!(!api_error("error", Some(400)).is_retryable());
    assert!(!api_error("error", None).is_retryable());
    assert!(!api_error("X", None).is_retryable());
    assert!(
        !Error::Decode {
            body: String::new(),
            source: "x".to_owned()
        }
        .is_retryable()
    );
    assert!(!Error::InvalidRequest("bad".to_owned()).is_retryable());
    assert!(!Error::WebSocket("closed".to_owned()).is_retryable());
    assert!(!Error::InvalidUrl("bad".to_owned()).is_retryable());

    // M12 class-based semantics for recognized codes without HTTP status.
    assert!(api_error("rate_limited", None).is_retryable());
    assert!(!api_error("not_found", None).is_retryable());

    // Display text is unchanged.
    assert_eq!(Error::Timeout.to_string(), "request timed out");
    assert_eq!(
        Error::Http {
            status: 404,
            body: "not found".to_owned()
        }
        .to_string(),
        "http error 404: not found"
    );
    assert!(
        Error::InvalidRequest("bad".to_owned())
            .to_string()
            .contains("invalid request")
    );
    assert!(
        Error::WebSocket("closed".to_owned())
            .to_string()
            .contains("websocket")
    );
    assert!(
        Error::InvalidUrl("u".to_owned())
            .to_string()
            .contains("invalid url")
    );
}

#[tokio::test]
async fn a_wire_error_matrix_classifies_statuses_and_codes() {
    let server = MockServer::start().await;
    let cases = [
        (
            400,
            json!({"code": "error", "message": "bad request", "detail": {}}),
            ErrorClass::Validation,
        ),
        (
            401,
            json!({"code": "error", "message": "unauthorized", "detail": {}}),
            ErrorClass::Authentication,
        ),
        (
            403,
            json!({"code": "error", "message": "forbidden", "detail": {}}),
            ErrorClass::Permission,
        ),
        (
            404,
            json!({"code": "error", "message": "missing", "detail": {}}),
            ErrorClass::NotFound,
        ),
        (
            409,
            json!({"code": "error", "message": "conflict", "detail": {}}),
            ErrorClass::IdempotencyConflict,
        ),
        (
            422,
            json!({"code": "error", "message": "route", "detail": {}}),
            ErrorClass::RouteError,
        ),
        (
            429,
            json!({"code": "error", "message": "slow down", "detail": {}}),
            ErrorClass::RateLimited,
        ),
        (
            500,
            json!({"code": "error", "message": "boom", "detail": {}}),
            ErrorClass::ServerError,
        ),
        (
            502,
            json!({"code": "error", "message": "gateway", "detail": {}}),
            ErrorClass::ServerError,
        ),
        (
            503,
            json!({"code": "error", "message": "busy", "detail": {}}),
            ErrorClass::ServerError,
        ),
        (
            400,
            json!({"code": "write_not_approved", "message": "approval", "detail": {}}),
            ErrorClass::Permission,
        ),
        (
            400,
            json!({"code": "route_error", "message": "route", "detail": {}}),
            ErrorClass::RouteError,
        ),
        (
            400,
            json!({"code": "limit_exceeded", "message": "limit", "detail": {}}),
            ErrorClass::LimitExceeded,
        ),
        (
            400,
            json!({"code": "rate_limited", "message": "slow", "detail": {}}),
            ErrorClass::RateLimited,
        ),
        (
            400,
            json!({"code": "not_found", "message": "missing", "detail": {}}),
            ErrorClass::NotFound,
        ),
        (
            400,
            json!({"code": "idempotency_conflict", "message": "dup", "detail": {}}),
            ErrorClass::IdempotencyConflict,
        ),
        (
            400,
            json!({"code": "auth_error", "message": "auth", "detail": {}}),
            ErrorClass::Authentication,
        ),
        (
            400,
            json!({"code": "forbidden", "message": "denied", "detail": {}}),
            ErrorClass::Permission,
        ),
        (
            500,
            json!({"code": "validation_error", "message": "bad", "detail": {}}),
            ErrorClass::Validation,
        ),
    ];
    for (index, (status, body, expected)) in cases.into_iter().enumerate() {
        let id = format!("ERR-{index}");
        Mock::given(method("GET"))
            .and(path(format!("/v1/orders/{id}")))
            .respond_with(ResponseTemplate::new(status).set_body_json(body))
            .mount(&server)
            .await;
        let err = a_client(&server).get_order(&id).await.unwrap_err();
        assert!(
            matches!(&err, Error::Api { status: Some(actual), .. } if *actual == status),
            "case {index}: expected Api status {status}, got {err:?}"
        );
        assert_class(
            &err,
            expected,
            &format!("A wire case {index} status {status}"),
        );
    }

    for (status, expected) in [
        (400, ErrorClass::Validation),
        (502, ErrorClass::ServerError),
    ] {
        let id = format!("PLAIN-{status}");
        Mock::given(method("GET"))
            .and(path(format!("/v1/orders/{id}")))
            .respond_with(ResponseTemplate::new(status).set_body_string("plain text"))
            .mount(&server)
            .await;
        let err = a_client(&server).get_order(&id).await.unwrap_err();
        assert!(
            matches!(&err, Error::Http { status: actual, .. } if *actual == status),
            "plain {status}: expected Http error, got {err:?}"
        );
        assert_class(&err, expected, &format!("A wire plain status {status}"));
    }
}

#[tokio::test]
async fn tw_wire_error_matrix_classifies_statuses_and_codes() {
    let server = MockServer::start().await;
    let cases = [
        (
            400,
            json!({"detail": {"code": "INVALID_REQUEST", "message": "bad", "detail": {}}}),
            ErrorClass::Validation,
        ),
        (
            401,
            json!({"detail": {"code": "UNAUTHORIZED", "message": "auth", "detail": {}}}),
            ErrorClass::Authentication,
        ),
        (
            403,
            json!({"detail": {"code": "FORBIDDEN", "message": "denied", "detail": {}}}),
            ErrorClass::Permission,
        ),
        (
            404,
            json!({"detail": {"code": "ORDER_NOT_FOUND", "message": "missing", "detail": {}}}),
            ErrorClass::NotFound,
        ),
        (
            409,
            json!({"detail": {"code": "IDEMPOTENCY_CONFLICT", "message": "dup", "detail": {}}}),
            ErrorClass::IdempotencyConflict,
        ),
        (
            422,
            json!({"detail": {"code": "ROUTE_ERROR", "message": "route", "detail": {}}}),
            ErrorClass::RouteError,
        ),
        (
            429,
            json!({"detail": {"code": "RATE_LIMITED", "message": "slow", "detail": {}}}),
            ErrorClass::RateLimited,
        ),
        (
            500,
            json!({"detail": {"code": "QUERY_ERROR", "message": "boom", "detail": {}}}),
            ErrorClass::ServerError,
        ),
        (
            502,
            json!({"detail": {"code": "ORDER_REJECTED", "message": "rejected", "detail": {}}}),
            ErrorClass::ServerError,
        ),
        (
            503,
            json!({"detail": {"code": "CIRCUIT_OPEN", "message": "open", "detail": {}}}),
            ErrorClass::ServerError,
        ),
        (
            400,
            json!({"detail": {"code": "write_not_approved", "message": "approval", "detail": {}}}),
            ErrorClass::Permission,
        ),
        (
            400,
            json!({"detail": {"code": "route_error", "message": "route", "detail": {}}}),
            ErrorClass::RouteError,
        ),
        (
            422,
            json!({"detail": {"code": "limit_exceeded", "message": "limit", "detail": {}}}),
            ErrorClass::LimitExceeded,
        ),
        (
            400,
            json!({"detail": {"code": "rate_limited", "message": "slow", "detail": {}}}),
            ErrorClass::RateLimited,
        ),
        (
            500,
            json!({"detail": {"code": "validation_error", "message": "bad", "detail": {}}}),
            ErrorClass::Validation,
        ),
        (
            400,
            json!({"detail": {"code": "REPLACE_BOTH_FIELDS_UNSUPPORTED", "message": "both", "detail": {}}}),
            ErrorClass::Validation,
        ),
    ];
    for (index, (status, body, expected)) in cases.into_iter().enumerate() {
        let id = format!("TW-ERR-{index}");
        Mock::given(method("GET"))
            .and(path(format!("/api/v1/orders/{id}")))
            .respond_with(ResponseTemplate::new(status).set_body_json(body))
            .mount(&server)
            .await;
        let err = tw_client(&server).get_order(&id).await.unwrap_err();
        assert!(
            matches!(&err, Error::Api { status: Some(actual), .. } if *actual == status),
            "case {index}: expected Api status {status}, got {err:?}"
        );
        assert_class(
            &err,
            expected,
            &format!("TW wire case {index} status {status}"),
        );
    }

    for (status, expected) in [
        (400, ErrorClass::Validation),
        (503, ErrorClass::ServerError),
    ] {
        let id = format!("TW-PLAIN-{status}");
        Mock::given(method("GET"))
            .and(path(format!("/api/v1/orders/{id}")))
            .respond_with(ResponseTemplate::new(status).set_body_string("plain text"))
            .mount(&server)
            .await;
        let err = tw_client(&server).get_order(&id).await.unwrap_err();
        assert!(
            matches!(&err, Error::Http { status: actual, .. } if *actual == status),
            "plain {status}: expected Http error, got {err:?}"
        );
        assert_class(&err, expected, &format!("TW wire plain status {status}"));
    }
}

#[tokio::test]
async fn wire_timeout_transport_decode_and_invalid_request_classify_correctly() {
    // Timeout
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/v1/account"))
        .respond_with(
            ResponseTemplate::new(200)
                .set_delay(Duration::from_millis(200))
                .set_body_json(json!({"account": "A1"})),
        )
        .mount(&server)
        .await;
    let a = AClient::new(
        ClientConfig::new(server.uri())
            .timeout(Duration::from_millis(20))
            .retry(0),
    );
    let err = a.account().await.unwrap_err();
    assert!(matches!(&err, Error::Timeout), "got {err:?}");
    assert_class(&err, ErrorClass::Timeout, "wire timeout");

    // Decode
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/v1/account"))
        .respond_with(ResponseTemplate::new(200).set_body_string("not-json"))
        .mount(&server)
        .await;
    let err = a_client(&server).account().await.unwrap_err();
    assert!(matches!(&err, Error::Decode { .. }), "got {err:?}");
    assert_class(&err, ErrorClass::Decode, "wire decode");

    // Transport (connection refused on a closed ephemeral port)
    let listener = std::net::TcpListener::bind("127.0.0.1:0").expect("bind ephemeral port");
    let address = listener.local_addr().expect("local address");
    drop(listener);
    let a = AClient::new(
        ClientConfig::new(format!("http://{address}"))
            .timeout(Duration::from_millis(500))
            .retry(0),
    );
    let err = a.account().await.unwrap_err();
    assert!(matches!(&err, Error::Transport(_)), "got {err:?}");
    assert_class(&err, ErrorClass::Transport, "wire transport");

    // Client-side validation and WebSocket/URL errors
    let err = Error::InvalidRequest("bad".to_owned());
    assert_class(&err, ErrorClass::Validation, "invalid request");
    let err = Error::WebSocket("closed".to_owned());
    assert_class(&err, ErrorClass::Unknown, "websocket");
    let err = Error::InvalidUrl("not a url".to_owned());
    assert_class(&err, ErrorClass::Unknown, "invalid url");
}

#[tokio::test]
async fn write_posts_are_never_retried_while_get_retries_stay_bounded() {
    // A live submit POST with retry(3) on 503: exactly one request.
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/v1/orders"))
        .respond_with(ResponseTemplate::new(503).set_body_json(json!({
            "code": "error",
            "message": "busy",
            "detail": {}
        })))
        .mount(&server)
        .await;
    let a = AClient::new(ClientConfig::new(server.uri()).retry(3))
        .with_live_writes(true)
        .with_live_approval("test-approval");
    let err = a
        .submit_order(&AOrderRequest::new(
            "RETRY-A", "512100", "buy", 3.305, 100, false,
        ))
        .await
        .unwrap_err();
    assert_class(&err, ErrorClass::ServerError, "A submit 503");
    assert_eq!(
        server.received_requests().await.unwrap().len(),
        1,
        "A submit POST must never be auto-retried"
    );

    // TW replace POST with retry(3) on 503: exactly one request.
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/api/v1/orders/stock"))
        .respond_with(ResponseTemplate::new(503).set_body_json(json!({
            "detail": {
                "code": "CIRCUIT_OPEN",
                "message": "open",
                "detail": {}
            }
        })))
        .mount(&server)
        .await;
    let tw = TwClient::new(ClientConfig::new(server.uri()).retry(3))
        .with_live_writes(true)
        .with_live_approval("test-approval");
    let err = tw
        .replace_price("RETRY-T", "S1", "H1", "2330", "B", 510.0)
        .await
        .unwrap_err();
    assert_class(&err, ErrorClass::ServerError, "TW replace 503");
    assert_eq!(
        server.received_requests().await.unwrap().len(),
        1,
        "TW replace POST must never be auto-retried"
    );

    // Safe GETs still use the configured bounded retry.
    let server = MockServer::start().await;
    let counter = Arc::new(AtomicUsize::new(0));
    let counter_clone = counter.clone();
    Mock::given(method("GET"))
        .and(path("/v1/account"))
        .respond_with(move |_request: &wiremock::Request| {
            let hit = counter_clone.fetch_add(1, Ordering::SeqCst);
            if hit == 0 {
                ResponseTemplate::new(503).set_body_json(json!({
                    "code": "error",
                    "message": "busy",
                    "detail": {}
                }))
            } else {
                ResponseTemplate::new(200).set_body_json(json!({
                    "account": "A1",
                    "total_asset": 1.0
                }))
            }
        })
        .mount(&server)
        .await;
    let a = AClient::new(ClientConfig::new(server.uri()).retry(1));
    let account = a.account().await.unwrap();
    assert_eq!(account.data.account.as_deref(), Some("A1"));
    assert_eq!(counter.load(Ordering::SeqCst), 2);
}

#[cfg(feature = "client-ft")]
#[tokio::test]
async fn ft_wire_error_matrix_classifies_statuses_and_codes() {
    use broker_client::FtClient;

    let cases = [
        (
            400,
            json!({"error": {"code": "bad_request", "message": "bad", "detail": {}}}),
            ErrorClass::Validation,
        ),
        (
            401,
            json!({"error": {"code": "unauthorized", "message": "auth", "detail": {}}}),
            ErrorClass::Authentication,
        ),
        (
            403,
            json!({"error": {"code": "write_not_approved", "message": "approval", "detail": {}}}),
            ErrorClass::Permission,
        ),
        (
            404,
            json!({"error": {"code": "not_found", "message": "missing", "detail": {}}}),
            ErrorClass::NotFound,
        ),
        (
            409,
            json!({"error": {"code": "idempotency_conflict", "message": "dup", "detail": {}}}),
            ErrorClass::IdempotencyConflict,
        ),
        (
            422,
            json!({"error": {"code": "route_error", "message": "route", "detail": {}}}),
            ErrorClass::RouteError,
        ),
        (
            429,
            json!({"error": {"code": "rate_limited", "message": "slow", "detail": {}}}),
            ErrorClass::RateLimited,
        ),
        (
            500,
            json!({"error": {"code": "internal", "message": "boom", "detail": {}}}),
            ErrorClass::ServerError,
        ),
        (
            503,
            json!({"error": {"code": "unavailable", "message": "busy", "detail": {}}}),
            ErrorClass::ServerError,
        ),
        (
            400,
            json!({"error": {"code": "limit_exceeded", "message": "limit", "detail": {}}}),
            ErrorClass::LimitExceeded,
        ),
    ];
    for (status, body, expected) in cases {
        let server = MockServer::start().await;
        Mock::given(method("GET"))
            .and(path("/v1/health"))
            .respond_with(ResponseTemplate::new(status).set_body_json(body))
            .mount(&server)
            .await;
        let ft = FtClient::new(ClientConfig::new(server.uri()).retry(0));
        let err = ft.health().await.unwrap_err();
        assert!(
            matches!(&err, Error::Api { status: Some(actual), .. } if *actual == status),
            "FT status {status}: expected Api status, got {err:?}"
        );
        assert_class(&err, expected, &format!("FT wire status {status}"));
    }

    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/v1/health"))
        .respond_with(ResponseTemplate::new(503).set_body_string("plain text"))
        .mount(&server)
        .await;
    let ft = FtClient::new(ClientConfig::new(server.uri()).retry(0));
    let err = ft.health().await.unwrap_err();
    assert!(matches!(&err, Error::Http { status: 503, .. }));
    assert_class(&err, ErrorClass::ServerError, "FT plain 503");
}

// ---------------------------------------------------------------------------
// T4 — protocol compatibility and drill endpoints
// ---------------------------------------------------------------------------

#[tokio::test]
async fn a_replace_protocol_covers_new_key_and_mock_unsupported_error() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/v1/orders/DCA-1/replace"))
        .and(body_json(json!({
            "action": "replace",
            "order_no": "H1",
            "new_price": 3.3,
            "new_quantity": 200,
            "dry_run": false
        })))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "client_order_id": "DCA-1",
            "status": "Filled",
            "price": 3.3,
            "quantity": 200.0,
            "previous_price": 3.25,
            "previous_quantity": 100.0,
            "message": "改单成功（先撤后买/卖）：委托已提交",
            "replace_status": "confirmed",
            "contract_id": "H-NEW",
            "is_final": false,
            "status_semantic": "open",
            "fills": []
        })))
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .and(path("/v1/orders/DCA-1-replaced"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "client_order_id": "DCA-1-replaced",
            "status": "Filled",
            "mock": false,
            "is_final": false,
            "price": 3.3,
            "quantity": 200.0,
            "contract_id": "H-NEW",
            "message": "改单新委托已提交"
        })))
        .mount(&server)
        .await;

    let a = a_live_client(&server);
    let order = a
        .replace_order(
            "DCA-1",
            &ReplaceRequest::builder("H1", false)
                .with_price(3.3)
                .with_quantity(200),
        )
        .await
        .unwrap();
    assert_eq!(order.client_order_id.as_deref(), Some("DCA-1"));
    assert_eq!(order.status.as_deref(), Some("Filled"));
    assert_eq!(order.state(), Some(OrderState::Working));
    assert!(!order.is_final());
    assert_eq!(order.price, Some(3.3));
    assert_eq!(order.quantity, Some(200.0));
    assert_eq!(order.previous_price, Some(3.25));
    assert_eq!(order.previous_quantity, Some(100.0));
    assert_eq!(order.replace_status.as_deref(), Some("confirmed"));
    assert!(
        order
            .message
            .as_deref()
            .is_some_and(|message| message.contains("改单成功"))
    );
    assert_eq!(order.order_no.as_deref(), Some("H-NEW"));

    // The server re-submits under the deterministic `<id>-replaced` key; the
    // client can read that new record through the typed GET path.
    let replacement = a.get_order("DCA-1-replaced").await.unwrap().data;
    assert_eq!(
        replacement.client_order_id.as_deref(),
        Some("DCA-1-replaced")
    );
    assert_eq!(replacement.state(), Some(OrderState::Working));
    assert!(!replacement.is_final());
    assert_eq!(replacement.order_no.as_deref(), Some("H-NEW"));

    let requests = server.received_requests().await.unwrap();
    assert_eq!(requests.len(), 2);
    assert_eq!(requests[0].url.path(), "/v1/orders/DCA-1/replace");
    assert_eq!(
        String::from_utf8(requests[0].body.clone()).unwrap(),
        r#"{"action":"replace","order_no":"H1","new_price":3.3,"new_quantity":200,"dry_run":false}"#
    );
    assert_eq!(requests[1].url.path(), "/v1/orders/DCA-1-replaced");

    // Mock orders cannot be replaced by the A server (400).
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/v1/orders/M1/replace"))
        .respond_with(ResponseTemplate::new(400).set_body_json(json!({
            "code": "error",
            "message": "mock 订单不支持改单",
            "detail": {}
        })))
        .mount(&server)
        .await;
    let a = a_live_client(&server);
    let err = a
        .replace_order("M1", &ReplaceRequest::price("H1", 3.3, false))
        .await
        .unwrap_err();
    match &err {
        Error::Api {
            code,
            message,
            status,
            ..
        } => {
            assert_eq!(code, "error");
            assert_eq!(status, &Some(400));
            assert!(message.contains("mock 订单不支持改单"));
        }
        other => panic!("expected Api error, got {other:?}"),
    }
    assert_class(&err, ErrorClass::Validation, "A mock replace 400");
    assert_eq!(server.received_requests().await.unwrap().len(), 1);
}

#[tokio::test]
async fn tw_replace_both_fields_maps_to_validation_error() {
    let server = MockServer::start().await;
    let request = OrderRequest::replace_price("C005", "S1", "H1", "2330", "B", 510.0);
    let mut both_fields = request;
    both_fields.new_quantity = Some(20);
    Mock::given(method("POST"))
        .and(path("/api/v1/orders/stock"))
        .and(body_json(json!({
            "client_order_id": "C005",
            "action": "replace",
            "account": "S1",
            "order_no": "H1",
            "stk_code": "2330",
            "side": "B",
            "new_price": 510.0,
            "new_quantity": 20
        })))
        .respond_with(ResponseTemplate::new(400).set_body_json(json!({
            "detail": {
                "code": "REPLACE_BOTH_FIELDS_UNSUPPORTED",
                "message": "replace accepts only one of new_price or new_quantity",
                "detail": {}
            }
        })))
        .mount(&server)
        .await;

    let tw = tw_live_client(&server);
    let err = tw.submit_stock_order(&both_fields).await.unwrap_err();
    match &err {
        Error::Api {
            code,
            message,
            status,
            ..
        } => {
            assert_eq!(code, "REPLACE_BOTH_FIELDS_UNSUPPORTED");
            assert_eq!(status, &Some(400));
            assert!(message.contains("new_price"));
        }
        other => panic!("expected Api error, got {other:?}"),
    }
    assert_class(&err, ErrorClass::Validation, "TW both-field replace 400");
    assert_eq!(server.received_requests().await.unwrap().len(), 1);
}

#[tokio::test]
async fn a_drill_endpoints_panic_resume_health_and_health_live_work_with_closed_gate() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/v1/health/live"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "status": "alive",
            "pid": 4242,
            "version": "0.5.0",
            "started_at_ms": 1787910000000_u64,
            "uptime_ms": 1038040_u64,
            "config_generation": 7,
            "screen_locked": false,
            "last_deep_probe_ok_ms": null,
            "timestamp_ms": 1787911038040_u64,
            "future_field": 1
        })))
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .and(path("/v1/health"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "status": "ok",
            "reason": "ok",
            "reasons": ["ok"],
            "retryable": false,
            "recommended_action": "none",
            "ths_online": true,
            "ax_permission": true,
            "live_enabled": false,
            "screen_locked": false,
            "panic": {
                "panicked": false,
                "reason": null,
                "source": null,
                "total_panics": 0
            },
            "audit_writable": true,
            "config_generation": 7,
            "timestamp_ms": 1787911038040_i64
        })))
        .mount(&server)
        .await;
    Mock::given(method("POST"))
        .and(path("/v1/control/panic"))
        .and(body_json(json!({"reason": "演练测试"})))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "panic": true,
            "reason": "演练测试"
        })))
        .mount(&server)
        .await;
    Mock::given(method("POST"))
        .and(path("/v1/control/resume"))
        .and(body_json(json!({})))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({"panic": false})))
        .mount(&server)
        .await;

    let a = a_client(&server);
    assert!(!a.live_write_gate_open());

    let live = a.health_live().await.unwrap();
    assert_eq!(live.status.as_deref(), Some("alive"));
    assert_eq!(live.pid, Some(4242));
    assert_eq!(live.uptime_ms, Some(1038040));
    assert_eq!(live.config_generation, Some(7));
    assert_eq!(live.screen_locked, Some(false));
    assert_eq!(live.last_deep_probe_ok_ms, None);
    assert_eq!(live.extra["future_field"], 1);

    let health = a.health_info().await.unwrap();
    assert_eq!(health.status.as_deref(), Some("ok"));
    assert_eq!(health.reason.as_deref(), Some("ok"));
    assert_eq!(health.ths_online, Some(true));
    assert_eq!(health.live_enabled, Some(false));
    assert_eq!(
        health
            .panic
            .as_ref()
            .and_then(|panic| panic.get("panicked"))
            .and_then(Value::as_bool),
        Some(false)
    );

    let panicked = a.panic(Some("演练测试")).await.unwrap();
    assert_eq!(panicked["panic"], true);
    assert_eq!(panicked["reason"], "演练测试");
    let resumed = a.resume().await.unwrap();
    assert_eq!(resumed["panic"], false);
    assert_eq!(server.received_requests().await.unwrap().len(), 4);
}

#[tokio::test]
async fn tw_drill_endpoints_panic_resume_and_health_preflight_work_with_closed_gate() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/health"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "status": "ok",
            "adapter_ready": true,
            "login_status": true,
            "event_queue_size": 0,
            "audit_enabled": true,
            "version": "0.5.0",
            "environment": "UAT",
            "panic": false,
            "circuit_breaker_open": false
        })))
        .mount(&server)
        .await;
    Mock::given(method("POST"))
        .and(path("/api/v1/control/panic"))
        .and(body_json(json!({})))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "code": 0,
            "message": "ok"
        })))
        .mount(&server)
        .await;
    Mock::given(method("POST"))
        .and(path("/api/v1/control/resume"))
        .and(body_json(json!({})))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "code": 0,
            "message": "ok"
        })))
        .mount(&server)
        .await;

    let tw = tw_client(&server);
    assert!(!tw.live_write_gate_open());

    let raw = tw.health().await.unwrap();
    assert_eq!(raw["status"], "ok");
    let health = tw.health_info().await.unwrap();
    assert_eq!(health.status, "ok");
    assert!(health.adapter_ready);
    assert!(health.login_status);
    assert!(!health.panic);
    assert!(!health.circuit_breaker_open);

    tw.panic().await.unwrap();
    tw.resume().await.unwrap();
    assert_eq!(server.received_requests().await.unwrap().len(), 4);
}

#[tokio::test]
async fn drill_endpoint_errors_are_classified() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/v1/health/live"))
        .respond_with(ResponseTemplate::new(503).set_body_json(json!({
            "code": "error",
            "message": "unavailable",
            "detail": {}
        })))
        .mount(&server)
        .await;
    let err = a_client(&server).health_live().await.unwrap_err();
    assert!(matches!(
        &err,
        Error::Api {
            status: Some(503),
            ..
        }
    ));
    assert_class(&err, ErrorClass::ServerError, "A health_live 503");

    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/v1/control/panic"))
        .respond_with(ResponseTemplate::new(403).set_body_json(json!({
            "code": "write_not_approved",
            "message": "approval required",
            "detail": {}
        })))
        .mount(&server)
        .await;
    let err = a_client(&server).panic(None).await.unwrap_err();
    assert!(matches!(
        &err,
        Error::Api {
            status: Some(403),
            ..
        }
    ));
    assert_class(&err, ErrorClass::Permission, "A panic 403");

    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/api/v1/control/panic"))
        .respond_with(ResponseTemplate::new(403).set_body_json(json!({
            "detail": {
                "code": "FORBIDDEN",
                "message": "panic denied",
                "detail": {}
            }
        })))
        .mount(&server)
        .await;
    let err = tw_client(&server).panic().await.unwrap_err();
    assert!(matches!(
        &err,
        Error::Api {
            status: Some(403),
            ..
        }
    ));
    assert_class(&err, ErrorClass::Permission, "TW panic 403");

    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/health"))
        .respond_with(ResponseTemplate::new(503).set_body_json(json!({
            "detail": {
                "code": "CIRCUIT_OPEN",
                "message": "open",
                "detail": {}
            }
        })))
        .mount(&server)
        .await;
    let err = tw_client(&server).health_info().await.unwrap_err();
    assert!(matches!(
        &err,
        Error::Api {
            status: Some(503),
            ..
        }
    ));
    assert_class(&err, ErrorClass::ServerError, "TW health 503");
}
