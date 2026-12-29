//! M14 A-share live typed follow-up contract tests:
//! `AClient::sync_order`, `fills[]`, `AClient::reconcile(day)` and
//! `Health.live_gate`.
//!
//! Contract basis: a_server M18 (`docs/live-20261228-contract.md` §1/§4/§6/§7
//! and `docs/api.md`). Wiremock/fixture only: no network, no real accounts,
//! no real credentials, no real money.
//!
//! TDD: this file is written red before the implementation (TODO-M14).

#![cfg(feature = "client-a")]

use std::time::Duration;

use broker_client::client::a::{OrderState, RestingMockFill};
use broker_client::error::ErrorClass;
use broker_client::{
    AClient, AHealth, ClientConfig, Error, LiveGateStatus, Order, OrderFill, OrderStatusSemantic,
    ReconcileDiffKind,
};
use serde_json::{Map, Value, json};
use wiremock::matchers::{body_json, header, method, path, query_param};
use wiremock::{Mock, MockServer, ResponseTemplate};

const COID: &str = "DCA-20261223-1";
const TOKEN: &str = "test-token";

// ---------------------------------------------------------------------------
// Shared helpers
// ---------------------------------------------------------------------------

fn client(server: &MockServer) -> AClient {
    AClient::new(ClientConfig::new(server.uri()).retry(0))
}

fn live_client(server: &MockServer) -> AClient {
    client(server)
        .with_live_writes(true)
        .with_live_approval("test-approval")
}

fn sync_path(id: &str) -> String {
    format!("/v1/orders/{id}/sync")
}

fn mutate(base: Value, edit: impl FnOnce(&mut Map<String, Value>)) -> Value {
    let mut map = base
        .as_object()
        .cloned()
        .expect("fixture must be an object");
    edit(&mut map);
    Value::Object(map)
}

fn invalid_request<T: std::fmt::Debug>(label: &str, result: broker_client::Result<T>) -> String {
    match result {
        Err(Error::InvalidRequest(message)) => message,
        other => panic!("{label}: expected InvalidRequest, got {other:?}"),
    }
}

fn assert_decode<T: std::fmt::Debug>(label: &str, result: broker_client::Result<T>) {
    match result {
        Err(Error::Decode { source, .. }) => {
            assert!(
                !source.is_empty(),
                "{label}: decode error source must be set"
            );
        }
        other => panic!("{label}: expected Decode, got {other:?}"),
    }
}

fn assert_live_gate_message(message: &str, label: &str) {
    let lower = message.to_ascii_lowercase();
    assert!(
        lower.contains("live write gate"),
        "{label}: message must name the live write gate, got {message:?}"
    );
    assert!(
        lower.contains("approval"),
        "{label}: message must name the approval id, got {message:?}"
    );
}

fn working_receipt(coid: &str) -> Value {
    json!({
        "client_order_id": coid,
        "contract_id": "586406",
        "status": "Filled",
        "status_semantic": "working",
        "is_final": false,
        "symbol": "512690",
        "mock": false,
        "filled_quantity": 0.0,
        "fill_price": null,
        "message": "working"
    })
}

fn partial_receipt(coid: &str) -> Value {
    json!({
        "client_order_id": coid,
        "contract_id": "586406",
        "status": "PartiallyFilled",
        "status_semantic": "partially_filled",
        "is_final": false,
        "symbol": "512690",
        "mock": false,
        "filled_quantity": 100.0,
        "fill_price": 1.2,
        "fills": [
            {"seq": 1, "price": 1.2, "quantity": 100.0, "filled_at_ms": 1767000001000_u64}
        ],
        "message": "partial"
    })
}

fn filled_receipt(coid: &str) -> Value {
    json!({
        "client_order_id": coid,
        "contract_id": "586406",
        "status": "Confirmed",
        "status_semantic": "filled",
        "is_final": true,
        "symbol": "512690",
        "mock": false,
        "filled_quantity": 300.0,
        "fill_price": 1.2333333333333334,
        "fills": [
            {"seq": 1, "price": 1.2, "quantity": 100.0, "filled_at_ms": 1767000001000_u64},
            {"seq": 2, "price": 1.25, "quantity": 200.0, "filled_at_ms": 1767000002000_u64}
        ],
        "message": "filled"
    })
}

async fn mount_sync(server: &MockServer, id: &str, response: Value) {
    Mock::given(method("POST"))
        .and(path(sync_path(id)))
        .respond_with(ResponseTemplate::new(200).set_body_json(response))
        .mount(server)
        .await;
}

async fn mount_sync_status(server: &MockServer, id: &str, status: u16, body: Value) {
    Mock::given(method("POST"))
        .and(path(sync_path(id)))
        .respond_with(ResponseTemplate::new(status).set_body_json(body))
        .mount(server)
        .await;
}

// ---------------------------------------------------------------------------
// T1 — OrderStatusSemantic / OrderFill / Order::status_semantic_kind
// ---------------------------------------------------------------------------

#[test]
fn order_status_semantic_parse_round_trip_and_finality() {
    let table = [
        (OrderStatusSemantic::Pending, "pending", false),
        (OrderStatusSemantic::Filling, "filling", false),
        (OrderStatusSemantic::Working, "working", false),
        (
            OrderStatusSemantic::PartiallyFilled,
            "partially_filled",
            false,
        ),
        (OrderStatusSemantic::Filled, "filled", true),
        (OrderStatusSemantic::Rejected, "rejected", true),
        (OrderStatusSemantic::Failed, "failed", true),
        (OrderStatusSemantic::Cancelled, "cancelled", true),
        (
            OrderStatusSemantic::NeedManualReview,
            "need_manual_review",
            false,
        ),
    ];
    for (semantic, raw, is_final) in table {
        assert_eq!(semantic.as_str(), raw);
        assert_eq!(OrderStatusSemantic::parse(raw), Some(semantic));
        assert_eq!(semantic.is_final(), is_final, "{raw} finality");
    }

    // Case-sensitive exact snake_case; unknown values are never guessed.
    for bad in [
        "",
        "PartiallyFilled",
        "partially-filled",
        "FILLED",
        "confirmed",
        "partially filled",
        "need-manual-review",
        "unknown",
    ] {
        assert_eq!(
            OrderStatusSemantic::parse(bad),
            None,
            "{bad:?} must not parse"
        );
    }
}

#[test]
fn order_fill_alias_reuses_resting_mock_fill() {
    let fill = OrderFill {
        seq: 1,
        price: 1.25,
        quantity: 200.0,
        filled_at_ms: 1767000000000,
    };
    let resting: RestingMockFill = fill.clone();
    assert_eq!(resting.seq, 1);
    assert_eq!(resting.price, 1.25);
    assert_eq!(resting.quantity, 200.0);
    assert_eq!(resting.filled_at_ms, 1767000000000);
}

#[test]
fn order_status_semantic_kind_reads_extra_without_moving_the_field() {
    let order: Order = serde_json::from_value(json!({
        "client_order_id": "C1",
        "status": "Confirmed",
        "is_final": true,
        "status_semantic": "filled",
        "fills": [{"seq": 1, "price": 1.2, "quantity": 100.0, "filled_at_ms": 1}]
    }))
    .unwrap();
    assert_eq!(
        order.status_semantic_kind(),
        Some(OrderStatusSemantic::Filled)
    );
    // Layout is unchanged: status_semantic and fills stay in extra.
    assert_eq!(order.extra["status_semantic"], "filled");
    assert_eq!(order.extra["fills"].as_array().unwrap().len(), 1);

    for bad in [
        json!({}),
        json!({"status_semantic": "unknown"}),
        json!({"status_semantic": 1}),
        json!({"status_semantic": null}),
        json!({"status_semantic": ["filled"]}),
    ] {
        let order: Order = serde_json::from_value(bad).unwrap();
        assert_eq!(order.status_semantic_kind(), None);
    }
}

// ---------------------------------------------------------------------------
// T1 — sync_order gates (zero HTTP)
// ---------------------------------------------------------------------------

#[tokio::test]
async fn sync_gate_truth_table_rejects_with_zero_http() {
    let server = MockServer::start().await;
    let base = || client(&server);
    let closed = [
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
    for (label, adapter) in closed {
        let err = adapter.sync_order(COID).await.unwrap_err();
        assert_live_gate_message(&invalid_request(label, Err::<Order, _>(err)), label);
    }

    // mock-only wins over the live write gate (even when the gate is open).
    for (label, adapter) in [
        (
            "mock_only_with_open_gate",
            base()
                .with_live_writes(true)
                .with_live_approval("test-approval")
                .with_mock_only(true),
        ),
        ("mock_only", base().with_mock_only(true)),
    ] {
        let err = adapter.sync_order(COID).await.unwrap_err();
        let message = invalid_request(label, Err::<Order, _>(err));
        assert!(
            message.contains("mock-only"),
            "{label}: expected mock-only rejection, got {message:?}"
        );
    }

    assert!(
        server.received_requests().await.unwrap().is_empty(),
        "rejected sync_order gates must not send any HTTP"
    );
}

#[tokio::test]
async fn sync_invalid_client_order_ids_rejected_with_zero_http() {
    let server = MockServer::start().await;
    let adapter = live_client(&server);
    for id in ["", "   ", "\t\n", ".", "..", " . ", " .. "] {
        let err = adapter.sync_order(id).await.unwrap_err();
        let message = invalid_request(id, Err::<Order, _>(err));
        assert!(
            message.to_ascii_lowercase().contains("client_order_id"),
            "{id:?}: rejection must name client_order_id, got {message:?}"
        );
    }
    assert!(
        server.received_requests().await.unwrap().is_empty(),
        "invalid COIDs must be rejected before any HTTP"
    );
}

// ---------------------------------------------------------------------------
// T1 — sync_order single-hop POST, auth/body/path, no redirects/retries
// ---------------------------------------------------------------------------

#[tokio::test]
async fn sync_allowed_sends_single_post_with_contract_and_auth() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path(sync_path(COID)))
        .and(header("content-type", "application/json"))
        .and(header("authorization", &format!("Bearer {TOKEN}")))
        .and(body_json(json!({})))
        .respond_with(ResponseTemplate::new(200).set_body_json(working_receipt(COID)))
        .expect(1)
        .mount(&server)
        .await;

    let adapter = AClient::new(ClientConfig::new(server.uri()).retry(0).token(TOKEN))
        .with_live_writes(true)
        .with_live_approval("test-approval");
    let order = adapter.sync_order(COID).await.expect("sync must succeed");

    let requests = server.received_requests().await.unwrap();
    assert_eq!(requests.len(), 1, "sync must send exactly one POST");
    assert_eq!(requests[0].method.as_str(), "POST");
    assert_eq!(requests[0].url.path(), sync_path(COID));
    assert_eq!(
        requests[0].url.path(),
        "/v1/orders/DCA-20261223-1/sync",
        "hyphens must stay literal in the path"
    );
    assert!(
        !requests[0].url.path().contains("%2D"),
        "path must not percent-encode hyphens"
    );
    assert_eq!(requests[0].body, b"{}");

    assert_eq!(order.client_order_id.as_deref(), Some(COID));
    assert_eq!(
        order.status_semantic_kind(),
        Some(OrderStatusSemantic::Working)
    );
    assert_eq!(order.is_final, Some(false));
    assert!(!order.is_final());
    assert!(!order.is_terminal());
    assert_eq!(order.state(), Some(OrderState::Working));
    assert_eq!(order.filled_quantity_value(), Some(0.0));
    assert_eq!(order.remaining_quantity(300.0), Some(300.0));
    assert_eq!(order.filled_delta(0.0), Some(0.0));
    assert_eq!(order.fill_price, None);
    assert!(order.fills().is_empty());
    assert!(!order.is_mock());
    // Extra payload passthrough remains intact.
    assert_eq!(order.extra["status_semantic"], "working");
    assert!(order.extra.get("fills").is_none());
}

#[tokio::test]
async fn sync_redirects_are_not_followed_and_not_retried() {
    for status in [302_u16, 307_u16] {
        let server = MockServer::start().await;
        Mock::given(method("POST"))
            .and(path(sync_path(COID)))
            .respond_with(
                ResponseTemplate::new(status).insert_header("Location", "/redirect-target"),
            )
            .expect(1)
            .mount(&server)
            .await;
        Mock::given(method("GET"))
            .and(path("/redirect-target"))
            .respond_with(ResponseTemplate::new(200).set_body_json(working_receipt(COID)))
            .mount(&server)
            .await;
        Mock::given(method("POST"))
            .and(path("/redirect-target"))
            .respond_with(ResponseTemplate::new(200).set_body_json(working_receipt(COID)))
            .mount(&server)
            .await;

        let adapter = live_client(&server);
        assert!(
            adapter.sync_order(COID).await.is_err(),
            "{status}: redirect must surface as an error"
        );
        let requests = server.received_requests().await.unwrap();
        assert_eq!(requests.len(), 1, "{status}: must not follow the redirect");
        assert_eq!(requests[0].url.path(), sync_path(COID));
    }
}

#[tokio::test]
async fn sync_5xx_errors_map_to_server_error_with_single_request() {
    for (status, body, code) in [
        (
            500_u16,
            json!({"code": "internal", "message": "boom", "detail": {}}),
            "internal",
        ),
        (502_u16, json!({"error": "execution failed"}), "error"),
        (
            503_u16,
            json!({"code": "unavailable", "message": "ths unavailable", "detail": {}}),
            "unavailable",
        ),
    ] {
        let server = MockServer::start().await;
        mount_sync_status(&server, COID, status, body).await;
        let adapter = AClient::new(ClientConfig::new(server.uri()).retry(3))
            .with_live_writes(true)
            .with_live_approval("test-approval");
        let err = adapter.sync_order(COID).await.unwrap_err();
        let class = err.class();
        match err {
            Error::Api {
                code: actual_code,
                status: actual_status,
                ..
            } => {
                assert_eq!(actual_code, code, "HTTP {status}: code");
                assert_eq!(actual_status, Some(status), "HTTP {status}: status");
            }
            other => panic!("HTTP {status}: expected Api error, got {other:?}"),
        }
        assert_eq!(class, ErrorClass::ServerError, "HTTP {status}");
        assert_eq!(
            server.received_requests().await.unwrap().len(),
            1,
            "HTTP {status}: sync writes are never retried"
        );
    }
}

#[tokio::test]
async fn sync_timeout_is_single_request_and_maps_to_timeout() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path(sync_path(COID)))
        .respond_with(
            ResponseTemplate::new(200)
                .set_body_json(working_receipt(COID))
                .set_delay(Duration::from_millis(800)),
        )
        .mount(&server)
        .await;

    let adapter = AClient::new(
        ClientConfig::new(server.uri())
            .retry(3)
            .timeout(Duration::from_millis(120)),
    )
    .with_live_writes(true)
    .with_live_approval("test-approval");
    let err = adapter.sync_order(COID).await.unwrap_err();
    assert!(
        matches!(err, Error::Timeout),
        "expected Timeout, got {err:?}"
    );
    assert_eq!(err.class(), ErrorClass::Timeout);
    assert_eq!(
        server.received_requests().await.unwrap().len(),
        1,
        "timeout must not trigger a sync retry"
    );
}

#[tokio::test]
async fn sync_transport_error_maps_to_transport() {
    // Binding then dropping a loopback listener yields a closed local port.
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    drop(listener);
    let adapter = AClient::new(
        ClientConfig::new(format!("http://127.0.0.1:{port}"))
            .retry(0)
            .timeout(Duration::from_millis(500)),
    )
    .with_live_writes(true)
    .with_live_approval("test-approval");
    let err = adapter.sync_order(COID).await.unwrap_err();
    assert!(
        matches!(err, Error::Transport(_)),
        "expected Transport, got {err:?}"
    );
    assert_eq!(err.class(), ErrorClass::Transport);
}

#[tokio::test]
async fn sync_error_statuses_preserve_api_code_status_and_class() {
    let cases = [
        (
            401_u16,
            json!({"error": "unauthorized"}),
            "error",
            ErrorClass::Authentication,
        ),
        (
            403_u16,
            json!({"code": "live_disabled", "message": "live trading disabled", "detail": {}}),
            "live_disabled",
            ErrorClass::Permission,
        ),
        (
            403_u16,
            json!({"code": "symbol_not_allowed", "message": "symbol not allowed", "detail": {}}),
            "symbol_not_allowed",
            ErrorClass::Permission,
        ),
        (
            403_u16,
            json!({"code": "market_closed", "message": "market closed", "detail": {}}),
            "market_closed",
            ErrorClass::Permission,
        ),
        (
            400_u16,
            json!({"error": "mock order must use POST /v1/mock/match"}),
            "error",
            ErrorClass::Validation,
        ),
        (
            400_u16,
            json!({"code": "invalid_request", "message": "bad request", "detail": {}}),
            "invalid_request",
            ErrorClass::Validation,
        ),
        (
            404_u16,
            json!({"code": "not_found", "message": "order not found", "detail": {}}),
            "not_found",
            ErrorClass::NotFound,
        ),
        (
            409_u16,
            json!({"code": "idempotency_conflict", "message": "conflict", "detail": {}}),
            "idempotency_conflict",
            ErrorClass::IdempotencyConflict,
        ),
    ];
    for (status, body, expected_code, expected_class) in cases {
        let server = MockServer::start().await;
        mount_sync_status(&server, COID, status, body).await;
        let err = live_client(&server).sync_order(COID).await.unwrap_err();
        let class = err.class();
        match err {
            Error::Api {
                code,
                status: actual_status,
                ..
            } => {
                assert_eq!(code, expected_code, "HTTP {status}: code");
                assert_eq!(actual_status, Some(status), "HTTP {status}: status");
            }
            other => panic!("HTTP {status}: expected Api error, got {other:?}"),
        }
        assert_eq!(class, expected_class, "HTTP {status}: class");
        assert_eq!(server.received_requests().await.unwrap().len(), 1);
    }
}

// ---------------------------------------------------------------------------
// T1 — sync_order typed receipts, idempotent re-sync, fail-closed validation
// ---------------------------------------------------------------------------

#[tokio::test]
async fn sync_accepts_all_nine_status_semantics_with_matching_is_final() {
    let server = MockServer::start().await;
    let cases = [
        (
            "pending",
            "Pending",
            OrderStatusSemantic::Pending,
            OrderState::Pending,
            false,
        ),
        (
            "filling",
            "Filling",
            OrderStatusSemantic::Filling,
            OrderState::Filling,
            false,
        ),
        (
            "working",
            "Filled",
            OrderStatusSemantic::Working,
            OrderState::Working,
            false,
        ),
        (
            "partially_filled",
            "PartiallyFilled",
            OrderStatusSemantic::PartiallyFilled,
            OrderState::PartiallyFilled,
            false,
        ),
        (
            "filled",
            "Confirmed",
            OrderStatusSemantic::Filled,
            OrderState::Filled,
            true,
        ),
        (
            "rejected",
            "Rejected",
            OrderStatusSemantic::Rejected,
            OrderState::Rejected,
            true,
        ),
        (
            "failed",
            "Failed",
            OrderStatusSemantic::Failed,
            OrderState::Failed,
            true,
        ),
        (
            "cancelled",
            "Cancelled",
            OrderStatusSemantic::Cancelled,
            OrderState::Cancelled,
            true,
        ),
        (
            "need_manual_review",
            "NeedManualReview",
            OrderStatusSemantic::NeedManualReview,
            OrderState::NeedManualReview,
            false,
        ),
    ];
    for (raw_semantic, wire_status, _, _, is_final) in cases {
        let coid = format!("C-{raw_semantic}");
        let mut receipt = json!({
            "client_order_id": coid,
            "status": wire_status,
            "status_semantic": raw_semantic,
            "is_final": is_final,
            "symbol": "512690",
            "mock": false,
            "filled_quantity": 0.0,
            "fill_price": null
        });
        if raw_semantic == "partially_filled" || raw_semantic == "filled" {
            receipt["filled_quantity"] = json!(100.0);
            receipt["fill_price"] = json!(1.2);
            receipt["fills"] = json!([
                {"seq": 1, "price": 1.2, "quantity": 100.0, "filled_at_ms": 1767000001000_u64}
            ]);
        }
        mount_sync(&server, &coid, receipt).await;
    }

    for (raw_semantic, _, semantic, expected_state, is_final) in cases {
        let coid = format!("C-{raw_semantic}");
        let order = live_client(&server)
            .sync_order(&coid)
            .await
            .unwrap_or_else(|err| panic!("{raw_semantic}: {err:?}"));
        assert_eq!(
            order.status_semantic_kind(),
            Some(semantic),
            "{raw_semantic}"
        );
        assert_eq!(order.is_final, Some(is_final), "{raw_semantic}");
        assert_eq!(order.is_final(), semantic.is_final(), "{raw_semantic}");
        assert_eq!(order.state(), Some(expected_state), "{raw_semantic}");
    }
}

#[tokio::test]
async fn sync_parses_partially_filled_receipt_with_single_fill() {
    let server = MockServer::start().await;
    mount_sync(&server, COID, partial_receipt(COID)).await;
    let order = live_client(&server).sync_order(COID).await.unwrap();

    assert_eq!(
        order.status_semantic_kind(),
        Some(OrderStatusSemantic::PartiallyFilled)
    );
    assert_eq!(order.is_final, Some(false));
    assert!(!order.is_final());
    assert_eq!(order.state(), Some(OrderState::PartiallyFilled));
    assert!(order.is_partially_filled());
    assert_eq!(order.filled_quantity_value(), Some(100.0));
    assert_eq!(order.fill_price, Some(1.2));
    assert_eq!(order.remaining_quantity(300.0), Some(200.0));
    assert_eq!(order.filled_delta(0.0), Some(100.0));

    let fills = order.fills();
    assert_eq!(
        fills,
        vec![OrderFill {
            seq: 1,
            price: 1.2,
            quantity: 100.0,
            filled_at_ms: 1767000001000,
        }]
    );
}

#[tokio::test]
async fn sync_parses_confirmed_filled_receipt_with_weighted_price_and_fills() {
    let server = MockServer::start().await;
    mount_sync(&server, COID, filled_receipt(COID)).await;
    let order = live_client(&server).sync_order(COID).await.unwrap();

    assert_eq!(
        order.status_semantic_kind(),
        Some(OrderStatusSemantic::Filled)
    );
    assert_eq!(order.is_final, Some(true));
    assert!(order.is_final());
    assert!(order.is_terminal());
    assert_eq!(order.state(), Some(OrderState::Filled));
    assert_eq!(order.filled_quantity_value(), Some(300.0));
    assert_eq!(order.remaining_quantity(300.0), Some(0.0));
    assert_eq!(order.filled_delta(100.0), Some(200.0));
    assert_eq!(order.fill_price, Some(1.2333333333333334));
    assert_eq!(
        order.fills(),
        vec![
            OrderFill {
                seq: 1,
                price: 1.2,
                quantity: 100.0,
                filled_at_ms: 1767000001000,
            },
            OrderFill {
                seq: 2,
                price: 1.25,
                quantity: 200.0,
                filled_at_ms: 1767000002000,
            },
        ]
    );
}

#[tokio::test]
async fn sync_live_filled_is_non_terminal_working_while_confirmed_is_terminal() {
    let server = MockServer::start().await;
    mount_sync(&server, COID, working_receipt(COID)).await;
    mount_sync(&server, "CONFIRMED-1", filled_receipt("CONFIRMED-1")).await;
    let adapter = live_client(&server);

    let live_filled = adapter.sync_order(COID).await.unwrap();
    assert_eq!(live_filled.status.as_deref(), Some("Filled"));
    assert_eq!(live_filled.state(), Some(OrderState::Working));
    assert_eq!(
        live_filled.status_semantic_kind(),
        Some(OrderStatusSemantic::Working)
    );
    assert!(!live_filled.is_final());

    let confirmed = adapter.sync_order("CONFIRMED-1").await.unwrap();
    assert_eq!(confirmed.status.as_deref(), Some("Confirmed"));
    assert_eq!(confirmed.state(), Some(OrderState::Filled));
    assert_eq!(
        confirmed.status_semantic_kind(),
        Some(OrderStatusSemantic::Filled)
    );
    assert!(confirmed.is_final());
}

#[tokio::test]
async fn sync_repeated_calls_are_idempotent_and_never_accumulate_fills() {
    let server = MockServer::start().await;
    mount_sync(&server, COID, filled_receipt(COID)).await;
    let adapter = live_client(&server);

    for pass in 0..2 {
        let order = adapter.sync_order(COID).await.unwrap();
        assert_eq!(order.fills().len(), 2, "pass {pass}: fill count");
        assert_eq!(order.filled_quantity_value(), Some(300.0), "pass {pass}");
        assert_eq!(order.fill_price, Some(1.2333333333333334), "pass {pass}");
    }
    assert_eq!(server.received_requests().await.unwrap().len(), 2);
}

#[tokio::test]
async fn sync_preserves_unknown_fields_in_extra() {
    let server = MockServer::start().await;
    let receipt = mutate(filled_receipt(COID), |map| {
        map.insert("route".to_owned(), json!("dca-a-512690-leg"));
        map.insert("future_field".to_owned(), json!({"nested": true}));
    });
    mount_sync(&server, COID, receipt).await;
    let order = live_client(&server).sync_order(COID).await.unwrap();
    assert_eq!(order.extra["route"], "dca-a-512690-leg");
    assert_eq!(order.extra["future_field"]["nested"], true);
    assert_eq!(order.extra["status_semantic"], "filled");
    assert_eq!(order.fills().len(), 2);
}

#[tokio::test]
async fn sync_accepts_quantity_and_price_within_contract_tolerance() {
    let server = MockServer::start().await;
    let receipt = mutate(filled_receipt(COID), |map| {
        // |300.0000005 - 300.0| = 5e-7 <= 1e-6 absolute tolerance.
        map.insert("filled_quantity".to_owned(), json!(300.0000005));
        // |1.2333333333 - 1.233334| ~ 6.7e-7 <= 1e-6 * max(1, 1.233334).
        map.insert("fill_price".to_owned(), json!(1.233334));
    });
    mount_sync(&server, COID, receipt).await;
    let order = live_client(&server).sync_order(COID).await.unwrap();
    assert_eq!(order.fills().len(), 2);
    assert_eq!(order.filled_quantity_value(), Some(300.0000005));
}

#[tokio::test]
async fn sync_rejects_receipts_that_violate_contract_with_decode() {
    let cases = [
        // Identity / status / scope
        (
            "coid_mismatch",
            mutate(filled_receipt(COID), |map| {
                map.insert("client_order_id".to_owned(), json!("OTHER-COID"));
            }),
        ),
        (
            "coid_missing",
            mutate(filled_receipt(COID), |map| {
                map.remove("client_order_id");
            }),
        ),
        (
            "is_final_missing",
            mutate(filled_receipt(COID), |map| {
                map.remove("is_final");
            }),
        ),
        (
            "is_final_contradicts_working",
            mutate(working_receipt(COID), |map| {
                map.insert("is_final".to_owned(), json!(true));
            }),
        ),
        (
            "is_final_contradicts_filled",
            mutate(filled_receipt(COID), |map| {
                map.insert("is_final".to_owned(), json!(false));
            }),
        ),
        (
            "status_semantic_missing",
            mutate(working_receipt(COID), |map| {
                map.remove("status_semantic");
            }),
        ),
        (
            "status_semantic_unknown",
            mutate(working_receipt(COID), |map| {
                map.insert("status_semantic".to_owned(), json!("unknown"));
            }),
        ),
        (
            "status_semantic_non_string",
            mutate(working_receipt(COID), |map| {
                map.insert("status_semantic".to_owned(), json!(1));
            }),
        ),
        (
            "mock_true",
            mutate(working_receipt(COID), |map| {
                map.insert("mock".to_owned(), json!(true));
            }),
        ),
        (
            "mock_missing",
            mutate(working_receipt(COID), |map| {
                map.remove("mock");
            }),
        ),
        (
            "dry_run_true",
            mutate(working_receipt(COID), |map| {
                map.insert("dry_run".to_owned(), json!(true));
            }),
        ),
        (
            "symbol_missing",
            mutate(working_receipt(COID), |map| {
                map.remove("symbol");
            }),
        ),
        (
            "symbol_blank",
            mutate(working_receipt(COID), |map| {
                map.insert("symbol".to_owned(), json!("   "));
            }),
        ),
        // fills[] shape
        (
            "fills_null",
            mutate(partial_receipt(COID), |map| {
                map.insert("fills".to_owned(), Value::Null);
            }),
        ),
        (
            "fills_not_array",
            mutate(partial_receipt(COID), |map| {
                map.insert("fills".to_owned(), json!("nope"));
            }),
        ),
        (
            "fills_object",
            mutate(partial_receipt(COID), |map| {
                map.insert("fills".to_owned(), json!({"seq": 1}));
            }),
        ),
        (
            "fill_item_not_object",
            mutate(partial_receipt(COID), |map| {
                map.insert("fills".to_owned(), json!([1]));
            }),
        ),
        (
            "fill_missing_filled_at_ms",
            mutate(partial_receipt(COID), |map| {
                map.insert(
                    "fills".to_owned(),
                    json!([{"seq": 1, "price": 1.2, "quantity": 100.0}]),
                );
            }),
        ),
        (
            "fill_missing_seq",
            mutate(partial_receipt(COID), |map| {
                map.insert(
                    "fills".to_owned(),
                    json!([{"price": 1.2, "quantity": 100.0, "filled_at_ms": 1}]),
                );
            }),
        ),
        (
            "fill_missing_price",
            mutate(partial_receipt(COID), |map| {
                map.insert(
                    "fills".to_owned(),
                    json!([{"seq": 1, "quantity": 100.0, "filled_at_ms": 1}]),
                );
            }),
        ),
        (
            "fill_missing_quantity",
            mutate(partial_receipt(COID), |map| {
                map.insert(
                    "fills".to_owned(),
                    json!([{"seq": 1, "price": 1.2, "filled_at_ms": 1}]),
                );
            }),
        ),
        (
            "fill_seq_wrong_type",
            mutate(partial_receipt(COID), |map| {
                map.insert(
                    "fills".to_owned(),
                    json!([{"seq": "1", "price": 1.2, "quantity": 100.0, "filled_at_ms": 1}]),
                );
            }),
        ),
        (
            "fill_price_wrong_type",
            mutate(partial_receipt(COID), |map| {
                map.insert(
                    "fills".to_owned(),
                    json!([{"seq": 1, "price": "1.2", "quantity": 100.0, "filled_at_ms": 1}]),
                );
            }),
        ),
        (
            "fill_quantity_null",
            mutate(partial_receipt(COID), |map| {
                map.insert(
                    "fills".to_owned(),
                    json!([{"seq": 1, "price": 1.2, "quantity": null, "filled_at_ms": 1}]),
                );
            }),
        ),
        (
            "fill_filled_at_wrong_type",
            mutate(partial_receipt(COID), |map| {
                map.insert(
                    "fills".to_owned(),
                    json!([{"seq": 1, "price": 1.2, "quantity": 100.0, "filled_at_ms": "1"}]),
                );
            }),
        ),
        (
            "fill_filled_at_negative",
            mutate(partial_receipt(COID), |map| {
                map.insert(
                    "fills".to_owned(),
                    json!([{"seq": 1, "price": 1.2, "quantity": 100.0, "filled_at_ms": -1}]),
                );
            }),
        ),
        (
            "fill_seq_zero",
            mutate(partial_receipt(COID), |map| {
                map.insert(
                    "fills".to_owned(),
                    json!([{"seq": 0, "price": 1.2, "quantity": 100.0, "filled_at_ms": 1}]),
                );
            }),
        ),
        (
            "fill_seq_duplicate",
            mutate(filled_receipt(COID), |map| {
                map.insert(
                    "fills".to_owned(),
                    json!([
                        {"seq": 1, "price": 1.2, "quantity": 100.0, "filled_at_ms": 1},
                        {"seq": 1, "price": 1.25, "quantity": 200.0, "filled_at_ms": 2}
                    ]),
                );
            }),
        ),
        (
            "fill_seq_out_of_order",
            mutate(filled_receipt(COID), |map| {
                map.insert(
                    "fills".to_owned(),
                    json!([
                        {"seq": 2, "price": 1.2, "quantity": 100.0, "filled_at_ms": 1},
                        {"seq": 1, "price": 1.25, "quantity": 200.0, "filled_at_ms": 2}
                    ]),
                );
            }),
        ),
        (
            "fill_price_zero",
            mutate(partial_receipt(COID), |map| {
                map.insert("fill_price".to_owned(), json!(0.0));
                map.insert(
                    "fills".to_owned(),
                    json!([{"seq": 1, "price": 0.0, "quantity": 100.0, "filled_at_ms": 1}]),
                );
            }),
        ),
        (
            "fill_price_negative",
            mutate(partial_receipt(COID), |map| {
                map.insert("fill_price".to_owned(), json!(-1.2));
                map.insert(
                    "fills".to_owned(),
                    json!([{"seq": 1, "price": -1.2, "quantity": 100.0, "filled_at_ms": 1}]),
                );
            }),
        ),
        (
            "fill_quantity_zero",
            mutate(partial_receipt(COID), |map| {
                map.insert("filled_quantity".to_owned(), json!(0.0));
                map.insert(
                    "fills".to_owned(),
                    json!([{"seq": 1, "price": 1.2, "quantity": 0.0, "filled_at_ms": 1}]),
                );
            }),
        ),
        (
            "fill_quantity_negative",
            mutate(partial_receipt(COID), |map| {
                map.insert("filled_quantity".to_owned(), json!(-100.0));
                map.insert(
                    "fills".to_owned(),
                    json!([{"seq": 1, "price": 1.2, "quantity": -100.0, "filled_at_ms": 1}]),
                );
            }),
        ),
        // filled_quantity vs fills
        (
            "filled_quantity_negative",
            mutate(partial_receipt(COID), |map| {
                map.insert("filled_quantity".to_owned(), json!(-1.0));
            }),
        ),
        (
            "filled_quantity_sum_mismatch",
            mutate(filled_receipt(COID), |map| {
                map.insert("filled_quantity".to_owned(), json!(350.0));
            }),
        ),
        (
            "filled_quantity_sum_mismatch_beyond_tolerance",
            mutate(filled_receipt(COID), |map| {
                map.insert("filled_quantity".to_owned(), json!(300.002));
            }),
        ),
        (
            "filled_quantity_missing_with_fills",
            mutate(partial_receipt(COID), |map| {
                map.remove("filled_quantity");
            }),
        ),
        (
            "empty_fills_positive_filled_quantity",
            mutate(working_receipt(COID), |map| {
                map.insert("filled_quantity".to_owned(), json!(100.0));
            }),
        ),
        // fill_price vs fills
        (
            "empty_fills_fill_price_present",
            mutate(working_receipt(COID), |map| {
                map.insert("fill_price".to_owned(), json!(1.2));
            }),
        ),
        (
            "filled_fill_price_missing",
            mutate(filled_receipt(COID), |map| {
                map.remove("fill_price");
            }),
        ),
        (
            "filled_fill_price_null",
            mutate(filled_receipt(COID), |map| {
                map.insert("fill_price".to_owned(), Value::Null);
            }),
        ),
        (
            "filled_fill_price_mismatch",
            mutate(filled_receipt(COID), |map| {
                map.insert("fill_price".to_owned(), json!(1.5));
            }),
        ),
        (
            "filled_fill_price_mismatch_beyond_tolerance",
            mutate(filled_receipt(COID), |map| {
                map.insert("fill_price".to_owned(), json!(1.234));
            }),
        ),
        (
            "filled_fill_price_zero",
            mutate(partial_receipt(COID), |map| {
                map.insert("fill_price".to_owned(), json!(0.0));
            }),
        ),
    ];

    for (label, receipt) in cases {
        let server = MockServer::start().await;
        mount_sync(&server, COID, receipt).await;
        let result = live_client(&server).sync_order(COID).await;
        assert_decode(label, result);
        assert_eq!(
            server.received_requests().await.unwrap().len(),
            1,
            "{label}: sync must not retry invalid receipts"
        );
    }
}

#[tokio::test]
async fn sync_malformed_json_response_is_decode() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path(sync_path(COID)))
        .respond_with(ResponseTemplate::new(200).set_body_string("not json"))
        .mount(&server)
        .await;
    assert_decode(
        "malformed_json",
        live_client(&server).sync_order(COID).await,
    );
}

// ---------------------------------------------------------------------------
// T2 — reconcile(day): strict calendar validation, read-only, fail-closed
// ---------------------------------------------------------------------------

async fn mount_reconcile(server: &MockServer, day: &str, response: Value) {
    Mock::given(method("GET"))
        .and(path("/v1/reconcile"))
        .and(query_param("day", day))
        .respond_with(ResponseTemplate::new(200).set_body_json(response))
        .mount(server)
        .await;
}

async fn mount_reconcile_status(server: &MockServer, day: &str, status: u16, body: Value) {
    Mock::given(method("GET"))
        .and(path("/v1/reconcile"))
        .and(query_param("day", day))
        .respond_with(ResponseTemplate::new(status).set_body_json(body))
        .mount(server)
        .await;
}

#[tokio::test]
async fn reconcile_valid_dates_send_single_get_with_exact_query() {
    for day in [
        "2024-02-29",
        "2000-02-29",
        "2026-12-29",
        "0001-01-01",
        "9999-12-31",
    ] {
        let server = MockServer::start().await;
        mount_reconcile(&server, day, json!({"day": day, "ok": true, "diffs": []})).await;
        let report = client(&server)
            .reconcile(day)
            .await
            .unwrap_or_else(|err| panic!("{day}: {err:?}"));
        assert_eq!(report.day.as_deref(), Some(day));
        assert!(report.is_ok(), "{day}");
        assert!(report.diffs().is_empty(), "{day}");

        let requests = server.received_requests().await.unwrap();
        assert_eq!(requests.len(), 1, "{day}: one GET");
        assert_eq!(requests[0].method.as_str(), "GET");
        assert_eq!(requests[0].url.path(), "/v1/reconcile");
        assert_eq!(
            requests[0].url.query(),
            Some(format!("day={day}").as_str()),
            "{day}: exact query"
        );
    }
}

#[tokio::test]
async fn reconcile_invalid_dates_rejected_with_zero_http() {
    let server = MockServer::start().await;
    let adapter = client(&server);
    for day in [
        "",
        " ",
        "2026-1-1",
        "20261231",
        "2026/12/31",
        "2026-13-01",
        "2026-00-01",
        "2026-02-30",
        "2025-02-29",
        "1900-02-29",
        "0000-01-01",
        " 2026-12-31",
        "2026-12-31 ",
        "2026-12-31T00:00:00",
        "2026-12-00",
        "2026-12-32",
        "2026-1a-01",
        "2026-12-31Z",
        "2026-12-31\n",
        "2026-12-3",
        "20260-12-31",
    ] {
        let err = adapter.reconcile(day).await.unwrap_err();
        let message = invalid_request(day, Err::<broker_client::ReconcileReport, _>(err));
        assert!(
            message.contains("invalid day"),
            "{day:?}: message must contain `invalid day`, got {message:?}"
        );
        assert!(
            message.contains("YYYY-MM-DD"),
            "{day:?}: message must contain `YYYY-MM-DD`, got {message:?}"
        );
    }
    assert!(
        server.received_requests().await.unwrap().is_empty(),
        "invalid days must be rejected with zero HTTP"
    );
}

#[tokio::test]
async fn reconcile_is_read_only_and_available_when_gate_closed_or_mock_only() {
    let server = MockServer::start().await;
    let day = "2026-12-29";
    mount_reconcile(&server, day, json!({"day": day, "ok": true, "diffs": []})).await;

    let closed = client(&server);
    let mock_only = client(&server).with_mock_only(true);
    assert!(closed.reconcile(day).await.is_ok());
    assert!(mock_only.reconcile(day).await.is_ok());

    let requests = server.received_requests().await.unwrap();
    assert_eq!(requests.len(), 2);
    assert!(
        requests
            .iter()
            .all(|request| request.method.as_str() == "GET"),
        "reconcile must only issue GET requests"
    );
}

#[tokio::test]
async fn reconcile_is_ok_fail_closed_truth_table() {
    let day = "2026-12-29";
    let cases = [
        (
            "ok_true_empty",
            json!({"day": day, "ok": true, "diffs": []}),
            Some(true),
            true,
            0,
        ),
        (
            "ok_false_empty",
            json!({"day": day, "ok": false, "diffs": []}),
            Some(false),
            false,
            0,
        ),
        (
            "ok_true_non_empty",
            json!({"day": day, "ok": true, "diffs": [
                {"kind": "position_quantity", "symbol": "512690", "local": 100.0, "account": 200.0}
            ]}),
            Some(true),
            false,
            1,
        ),
        (
            "ok_missing",
            json!({"day": day, "diffs": []}),
            None,
            false,
            0,
        ),
        (
            "ok_null",
            json!({"day": day, "ok": null, "diffs": []}),
            None,
            false,
            0,
        ),
        (
            "diffs_missing",
            json!({"day": day, "ok": true}),
            Some(true),
            false,
            0,
        ),
        (
            "diffs_null",
            json!({"day": day, "ok": true, "diffs": null}),
            Some(true),
            false,
            0,
        ),
    ];
    for (label, body, expected_ok, expected_is_ok, expected_diffs) in cases {
        let server = MockServer::start().await;
        mount_reconcile(&server, day, body).await;
        let report = client(&server)
            .reconcile(day)
            .await
            .unwrap_or_else(|err| panic!("{label}: {err:?}"));
        assert_eq!(report.ok, expected_ok, "{label}: ok");
        assert_eq!(report.is_ok(), expected_is_ok, "{label}: is_ok");
        assert_eq!(report.diffs().len(), expected_diffs, "{label}: diffs");
    }
}

#[tokio::test]
async fn reconcile_parses_typed_diffs_unknown_kind_and_extra() {
    let day = "2026-12-29";
    let server = MockServer::start().await;
    mount_reconcile(
        &server,
        day,
        json!({
            "day": day,
            "ok": false,
            "future_report_key": {"a": 1},
            "diffs": [
                {
                    "kind": "position_quantity",
                    "symbol": "512690",
                    "local": 100.0,
                    "account": 200.0,
                    "note": "position drift"
                },
                {
                    "kind": "cash_change",
                    "symbol": "512690",
                    "local": -123.45,
                    "account": -100.0
                },
                {
                    "kind": "turnover",
                    "symbol": "159707",
                    "local": 250.0,
                    "account": 0.0
                },
                {
                    "kind": "route_mismatch",
                    "symbol": "512690",
                    "local": 1.0,
                    "account": 2.0
                }
            ]
        }),
    )
    .await;
    let report = client(&server).reconcile(day).await.unwrap();
    assert_eq!(report.ok, Some(false));
    assert!(!report.is_ok());
    assert_eq!(report.extra["future_report_key"]["a"], 1);
    assert!(report.extra.get("diffs").is_none());

    let diffs = report.diffs();
    assert_eq!(diffs.len(), 4);
    assert_eq!(diffs[0].kind, "position_quantity");
    assert_eq!(
        ReconcileDiffKind::parse(&diffs[0].kind),
        Some(ReconcileDiffKind::PositionQuantity)
    );
    assert_eq!(diffs[0].symbol, "512690");
    assert_eq!(diffs[0].local, 100.0);
    assert_eq!(diffs[0].account, 200.0);
    assert_eq!(diffs[0].extra["note"], "position drift");

    assert_eq!(
        ReconcileDiffKind::parse(&diffs[1].kind),
        Some(ReconcileDiffKind::CashChange)
    );
    assert_eq!(
        ReconcileDiffKind::parse(&diffs[2].kind),
        Some(ReconcileDiffKind::Turnover)
    );
    // Unknown kinds are preserved verbatim, never dropped or renamed.
    assert_eq!(diffs[3].kind, "route_mismatch");
    assert_eq!(ReconcileDiffKind::parse(&diffs[3].kind), None);

    assert_eq!(
        ReconcileDiffKind::PositionQuantity.as_str(),
        "position_quantity"
    );
    assert_eq!(ReconcileDiffKind::CashChange.as_str(), "cash_change");
    assert_eq!(ReconcileDiffKind::Turnover.as_str(), "turnover");
    for bad in ["", "PositionQuantity", "position-quantity", "unknown"] {
        assert_eq!(ReconcileDiffKind::parse(bad), None, "{bad:?}");
    }
}

#[tokio::test]
async fn reconcile_response_violations_are_decode_errors() {
    let day = "2026-12-29";
    let cases = [
        (
            "day_mismatch",
            json!({"day": "2026-12-28", "ok": true, "diffs": []}),
        ),
        (
            "day_non_string",
            json!({"day": 20261229, "ok": true, "diffs": []}),
        ),
        ("ok_string", json!({"day": day, "ok": "true", "diffs": []})),
        ("ok_number", json!({"day": day, "ok": 1, "diffs": []})),
        ("ok_object", json!({"day": day, "ok": {}, "diffs": []})),
        ("diffs_object", json!({"day": day, "ok": true, "diffs": {}})),
        (
            "diffs_string",
            json!({"day": day, "ok": true, "diffs": "x"}),
        ),
        (
            "diff_missing_kind",
            json!({"day": day, "ok": false, "diffs": [
                {"symbol": "512690", "local": 1.0, "account": 2.0}
            ]}),
        ),
        (
            "diff_missing_symbol",
            json!({"day": day, "ok": false, "diffs": [
                {"kind": "turnover", "local": 1.0, "account": 2.0}
            ]}),
        ),
        (
            "diff_missing_local",
            json!({"day": day, "ok": false, "diffs": [
                {"kind": "turnover", "symbol": "512690", "account": 2.0}
            ]}),
        ),
        (
            "diff_missing_account",
            json!({"day": day, "ok": false, "diffs": [
                {"kind": "turnover", "symbol": "512690", "local": 1.0}
            ]}),
        ),
        (
            "diff_symbol_wrong_type",
            json!({"day": day, "ok": false, "diffs": [
                {"kind": "turnover", "symbol": 512690, "local": 1.0, "account": 2.0}
            ]}),
        ),
        (
            "diff_local_wrong_type",
            json!({"day": day, "ok": false, "diffs": [
                {"kind": "turnover", "symbol": "512690", "local": "1.0", "account": 2.0}
            ]}),
        ),
        (
            "diff_account_null",
            json!({"day": day, "ok": false, "diffs": [
                {"kind": "turnover", "symbol": "512690", "local": 1.0, "account": null}
            ]}),
        ),
    ];
    for (label, body) in cases {
        let server = MockServer::start().await;
        mount_reconcile(&server, day, body).await;
        assert_decode(label, client(&server).reconcile(day).await);
    }

    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/v1/reconcile"))
        .and(query_param("day", day))
        .respond_with(ResponseTemplate::new(200).set_body_string("not json"))
        .mount(&server)
        .await;
    assert_decode("malformed_json", client(&server).reconcile(day).await);

    // Huge/overflowing numbers must fail closed (either serde rejects the
    // number or the finite check rejects the decoded infinity).
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/v1/reconcile"))
        .and(query_param("day", day))
        .respond_with(ResponseTemplate::new(200).set_body_string(
            r#"{"day":"2026-12-29","ok":false,"diffs":[{"kind":"turnover","symbol":"512690","local":1e999,"account":2.0}]}"#,
        ))
        .mount(&server)
        .await;
    assert_decode(
        "diff_non_finite_local",
        client(&server).reconcile(day).await,
    );
}

#[tokio::test]
async fn reconcile_error_statuses_preserve_api_code_status_and_class() {
    let day = "2026-12-29";
    let cases = [
        (
            400_u16,
            json!({"code": "invalid_day", "message": "bad day", "detail": {}}),
            "invalid_day",
            ErrorClass::Validation,
        ),
        (
            401_u16,
            json!({"error": "unauthorized"}),
            "error",
            ErrorClass::Authentication,
        ),
        (
            409_u16,
            json!({"code": "screen_locked", "message": "screen locked", "detail": {}}),
            "screen_locked",
            // M12 status fallback; consumers distinguish by `code`.
            ErrorClass::IdempotencyConflict,
        ),
        (
            500_u16,
            json!({"code": "internal", "message": "boom", "detail": {}}),
            "internal",
            ErrorClass::ServerError,
        ),
        (
            503_u16,
            json!({"code": "account_read_empty", "message": "empty snapshot", "detail": {}}),
            "account_read_empty",
            ErrorClass::ServerError,
        ),
    ];
    for (status, body, expected_code, expected_class) in cases {
        let server = MockServer::start().await;
        mount_reconcile_status(&server, day, status, body).await;
        let err = client(&server).reconcile(day).await.unwrap_err();
        let class = err.class();
        match err {
            Error::Api {
                code,
                status: actual_status,
                message,
                ..
            } => {
                assert_eq!(code, expected_code, "HTTP {status}: code");
                assert_eq!(actual_status, Some(status), "HTTP {status}: status");
                assert!(!message.is_empty(), "HTTP {status}: message preserved");
            }
            other => panic!("HTTP {status}: expected Api error, got {other:?}"),
        }
        assert_eq!(class, expected_class, "HTTP {status}: class");
    }
}

// ---------------------------------------------------------------------------
// T3 — Health.live_gate additive typed
// ---------------------------------------------------------------------------

async fn mount_health(server: &MockServer, payload: Value) {
    Mock::given(method("GET"))
        .and(path("/v1/health"))
        .respond_with(ResponseTemplate::new(200).set_body_json(payload))
        .mount(server)
        .await;
}

#[tokio::test]
async fn health_parses_live_gate_fields_and_preserves_extra() {
    let server = MockServer::start().await;
    let payload = json!({
        "status": "ok",
        "live_enabled": false,
        "live_gate": {
            "live_enabled": false,
            "live_ready": false,
            "blocking_reasons": ["live_disabled", "symbol_whitelist_empty"],
            "future_key": "keep-me"
        },
        "unknown_top": 7
    });
    mount_health(&server, payload.clone()).await;
    let health = client(&server).health_info().await.unwrap();
    let gate = health.live_gate.expect("live_gate must be typed");
    assert_eq!(gate.live_enabled, Some(false));
    assert_eq!(gate.live_ready, Some(false));
    assert_eq!(
        gate.blocking_reasons,
        vec![
            "live_disabled".to_owned(),
            "symbol_whitelist_empty".to_owned()
        ]
    );
    assert!(!gate.is_ready());
    assert_eq!(gate.extra["future_key"], "keep-me");
    assert_eq!(health.live_enabled, Some(false));
    assert_eq!(health.extra["unknown_top"], 7);
    assert!(health.extra.get("live_gate").is_none());
}

#[tokio::test]
async fn health_live_gate_ready_is_true_only_when_live_ready_is_true() {
    let server = MockServer::start().await;
    mount_health(
        &server,
        json!({
            "status": "ok",
            "live_gate": {
                "live_enabled": true,
                "live_ready": true,
                "blocking_reasons": []
            }
        }),
    )
    .await;
    let health = client(&server).health_info().await.unwrap();
    let gate = health.live_gate.expect("live_gate");
    assert_eq!(gate.live_enabled, Some(true));
    assert_eq!(gate.live_ready, Some(true));
    assert!(gate.blocking_reasons.is_empty());
    assert!(gate.is_ready());

    let gate: LiveGateStatus = serde_json::from_value(json!({
        "live_enabled": true,
        "live_ready": true
    }))
    .unwrap();
    assert!(gate.blocking_reasons.is_empty());
    assert!(gate.is_ready());
}

#[tokio::test]
async fn health_legacy_payload_without_live_gate_decodes_to_none() {
    let server = MockServer::start().await;
    mount_health(
        &server,
        json!({
            "status": "ok",
            "ths_online": true,
            "live_enabled": true,
            "legacy_field": "kept"
        }),
    )
    .await;
    let health = client(&server).health_info().await.unwrap();
    assert_eq!(health.live_gate, None);
    assert_eq!(health.ths_online, Some(true));
    assert_eq!(health.live_enabled, Some(true));
    assert_eq!(health.extra["legacy_field"], "kept");

    let direct: AHealth = serde_json::from_value(json!({"status": "ok"})).unwrap();
    assert_eq!(direct.live_gate, None);
}

#[tokio::test]
async fn health_live_gate_missing_and_null_fields_stay_none_and_not_ready() {
    let cases = [
        ("empty_object", json!({"live_gate": {}}), None, None, 0),
        (
            "only_live_enabled_false",
            json!({"live_gate": {"live_enabled": false}}),
            Some(false),
            None,
            0,
        ),
        (
            "explicit_nulls",
            json!({"live_gate": {"live_enabled": null, "live_ready": null, "blocking_reasons": []}}),
            None,
            None,
            0,
        ),
        (
            "missing_reasons",
            json!({"live_gate": {"live_enabled": true, "live_ready": true}}),
            Some(true),
            Some(true),
            0,
        ),
    ];
    for (label, payload, expected_enabled, expected_ready, expected_reason_count) in cases {
        let server = MockServer::start().await;
        mount_health(&server, payload).await;
        let health = client(&server).health_info().await.unwrap();
        let gate = health
            .live_gate
            .unwrap_or_else(|| panic!("{label}: live_gate must be Some"));
        assert_eq!(gate.live_enabled, expected_enabled, "{label}");
        assert_eq!(gate.live_ready, expected_ready, "{label}");
        assert_eq!(
            gate.blocking_reasons.len(),
            expected_reason_count,
            "{label}"
        );
        assert_eq!(gate.is_ready(), expected_ready == Some(true), "{label}");
    }

    let server = MockServer::start().await;
    mount_health(&server, json!({"status": "ok", "live_gate": null})).await;
    let health = client(&server).health_info().await.unwrap();
    assert_eq!(health.live_gate, None);
}

#[tokio::test]
async fn health_live_gate_type_errors_are_decode_errors() {
    let cases = [
        ("live_gate_true", json!({"live_gate": true})),
        ("live_gate_array", json!({"live_gate": []})),
        ("live_gate_string", json!({"live_gate": "x"})),
        (
            "live_enabled_string",
            json!({"live_gate": {"live_enabled": "false"}}),
        ),
        ("live_ready_number", json!({"live_gate": {"live_ready": 1}})),
        (
            "reasons_string",
            json!({"live_gate": {"blocking_reasons": "live_disabled"}}),
        ),
        (
            "reasons_item_number",
            json!({"live_gate": {"blocking_reasons": [1]}}),
        ),
        (
            "reasons_null",
            json!({"live_gate": {"blocking_reasons": null}}),
        ),
    ];
    for (label, payload) in cases {
        let server = MockServer::start().await;
        mount_health(&server, payload).await;
        assert_decode(label, client(&server).health_info().await);
    }
}

#[tokio::test]
async fn health_raw_value_unchanged_and_health_live_has_no_live_gate() {
    let server = MockServer::start().await;
    let payload = json!({
        "status": "ok",
        "live_gate": {
            "live_enabled": false,
            "live_ready": false,
            "blocking_reasons": ["live_disabled"],
            "future_key": "raw-visible"
        }
    });
    mount_health(&server, payload.clone()).await;
    let raw = client(&server).health().await.unwrap();
    assert_eq!(raw, payload, "health() must return the raw JSON verbatim");
    assert_eq!(raw["live_gate"]["future_key"], "raw-visible");

    let live_server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/v1/health/live"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "status": "alive",
            "pid": 12345,
            "version": "0.1.0",
            "uptime_ms": 5,
            "timestamp_ms": 1
        })))
        .mount(&live_server)
        .await;
    let live = client(&live_server).health_live().await.unwrap();
    assert_eq!(live.status.as_deref(), Some("alive"));
    assert_eq!(live.pid, Some(12345));
    assert!(
        live.extra.get("live_gate").is_none(),
        "/v1/health/live must not carry live_gate"
    );
}
