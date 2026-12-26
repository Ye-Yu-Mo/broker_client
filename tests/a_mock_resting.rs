//! M13 wire contract tests for broker-a M17 (3029b0f645435f56a1d584d6822b0df310ecc1ce).
#![cfg(feature = "client-a")]

use std::fmt::Debug;

use broker_client::client::a::OrderState;
use broker_client::{AClient, AOrderRequest, ClientConfig, Error, Order, ReplaceRequest};
use serde_json::{Value, json};
use wiremock::matchers::{body_json, method, path};
use wiremock::{Mock, MockServer, ResponseTemplate};

const ACCOUNT: &str = "dca";
const ID: &str = "dca20261228q100";
const ORDER_PATH: &str = "/v1/orders/dca20261228q100";
const SYMBOL: &str = "512690";
const PARENT: &str = "dca-20261228-512690";
const FILLED_AT: u64 = 1_798_419_600_000;

fn client(server: &MockServer, mock_only: bool) -> AClient {
    // Leave retries enabled to exercise the POST single-send guarantee.
    AClient::new(ClientConfig::new(server.uri()).retry(2)).with_mock_only(mock_only)
}

fn order_request() -> AOrderRequest {
    AOrderRequest::new(ID, SYMBOL, "buy", 0.48, 100, false).with_account("stale")
}

fn submit_body() -> Value {
    json!({
        "client_order_id": ID, "account": ACCOUNT, "symbol": SYMBOL, "side": "buy",
        "price": 0.48, "quantity": 100, "mock": true, "dry_run": false,
        "mock_execution": "resting", "parent_id": PARENT, "daily_max_quantity": 200
    })
}

// PlaceOrderResponse has no account field. It omits empty fills rather than
// sending null, and includes nullable execution details before the first fill.
fn working_receipt() -> Value {
    json!({
        "client_order_id": ID, "status": "Working", "status_semantic": "working",
        "symbol": SYMBOL, "side": "buy", "price": 0.48, "quantity": 100.0,
        "dry_run": false, "mock": true, "contract_id": null, "fill_price": null,
        "filled_quantity": 0.0, "filled_at_ms": null, "is_final": false,
        "mock_execution": "resting", "parent_id": PARENT,
        "request_ms": FILLED_AT - 1000, "message": "mock 驻留挂单已受理，等待撮合"
    })
}

// GET and match use OrderRecordView, which adds account and record metadata.
fn record() -> Value {
    let mut record = working_receipt();
    record["account"] = json!(ACCOUNT);
    record["created_at_ms"] = json!(FILLED_AT - 1000);
    record["updated_at_ms"] = json!(FILLED_AT - 1000);
    record["trading_day"] = json!("2026-12-28");
    record["daily_max_quantity"] = json!(200.0);
    record["cancel_attempt_count"] = json!(0);
    record["replace_attempt_count"] = json!(0);
    for field in [
        "cancel_requested_at_ms",
        "cancel_status",
        "cancel_message",
        "replace_requested_at_ms",
        "replace_status",
        "replace_message",
        "previous_price",
        "previous_quantity",
        "decision_ms",
        "quote_started_ms",
        "quote_captured_ms",
        "quote_age_ms",
        "submit_started_ms",
        "submit_done_ms",
        "fill_ms",
        "book_bid1",
        "book_ask1",
        "price_delta",
        "failure",
        "mock_atomic_commit",
    ] {
        record[field] = Value::Null;
    }
    record
}

fn partial(mut order: Value) -> Value {
    order["status"] = json!("PartiallyFilled");
    order["status_semantic"] = json!("partially_filled");
    order["filled_quantity"] = json!(37.5);
    order["fill_price"] = json!(0.48);
    order["filled_at_ms"] = json!(FILLED_AT);
    order["fills"] = json!([
        {"seq": 1, "price": 0.48, "quantity": 37.5, "filled_at_ms": FILLED_AT}
    ]);
    order
}

fn api_error(code: &str, message: &str, detail: Value) -> Value {
    json!({"code": code, "message": message, "detail": detail})
}

fn invalid<T: Debug>(label: &str, result: broker_client::Result<T>) {
    assert!(
        matches!(result, Err(Error::InvalidRequest(_))),
        "{label}: expected InvalidRequest, got {result:?}"
    );
}

async fn assert_request_count(server: &MockServer, expected: usize) {
    let requests = server.received_requests().await.unwrap();
    assert_eq!(requests.len(), expected, "recorded requests: {requests:?}");
}

#[tokio::test]
async fn resting_entries_require_mock_only_and_explicit_valid_account() {
    let server = MockServer::start().await;
    let unguarded = client(&server, false);
    invalid(
        "submit gate",
        unguarded
            .submit_resting_mock_order(ACCOUNT, &order_request(), PARENT, 200)
            .await,
    );
    invalid(
        "GET gate",
        unguarded.get_resting_mock_order(ACCOUNT, ID).await,
    );
    invalid(
        "match gate",
        unguarded
            .match_resting_mock_orders(ACCOUNT, SYMBOL, None)
            .await,
    );

    let guarded = client(&server, true);
    let long = "a".repeat(33);
    for account in [
        "",
        " \t",
        "default",
        " default ",
        "dca.prod",
        "bad name",
        "模拟",
        &long,
    ] {
        invalid(
            account,
            guarded
                .submit_resting_mock_order(account, &order_request(), PARENT, 200)
                .await,
        );
        invalid(account, guarded.get_resting_mock_order(account, ID).await);
        invalid(
            account,
            guarded
                .match_resting_mock_orders(account, SYMBOL, None)
                .await,
        );
    }
    assert_request_count(&server, 0).await;
}

#[tokio::test]
async fn invalid_order_keys_and_quantities_send_no_http() {
    let server = MockServer::start().await;
    let a = client(&server, true);
    for (parent, cap) in [
        ("", 200),
        (" \t", 200),
        (PARENT, 99),
        (PARENT, 0),
        (PARENT, -1),
    ] {
        invalid(
            parent,
            a.submit_resting_mock_order(ACCOUNT, &order_request(), parent, cap)
                .await,
        );
    }
    for (id, symbol, price, qty, dry_run) in [
        (" \t", SYMBOL, 0.48, 100, false),
        (ID, " \t", 0.48, 100, false),
        (ID, SYMBOL, 0.0, 100, false),
        (ID, SYMBOL, -0.48, 100, false),
        (ID, SYMBOL, f64::NAN, 100, false),
        (ID, SYMBOL, f64::INFINITY, 100, false),
        (ID, SYMBOL, 0.48, 0, false),
        (ID, SYMBOL, 0.48, -1, false),
        (ID, SYMBOL, 0.48, 100, true),
    ] {
        let order = AOrderRequest::new(id, symbol, "buy", price, qty, dry_run);
        invalid(
            "invalid submit",
            a.submit_resting_mock_order(ACCOUNT, &order, PARENT, 200)
                .await,
        );
    }
    for id in ["", " \t", ".", ".."] {
        invalid(id, a.get_resting_mock_order(ACCOUNT, id).await);
    }
    for symbol in ["", " \t"] {
        invalid(
            symbol,
            a.match_resting_mock_orders(ACCOUNT, symbol, None).await,
        );
    }
    for qty in [0.0, -1.0, f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
        invalid(
            "invalid match cap",
            a.match_resting_mock_orders(ACCOUNT, SYMBOL, Some(qty))
                .await,
        );
    }
    assert_request_count(&server, 0).await;
}

#[tokio::test]
async fn generic_writes_still_reject_under_mock_only_gate() {
    let server = MockServer::start().await;
    let a = client(&server, true);
    invalid("generic submit", a.submit_order(&order_request()).await);
    invalid("generic cancel", a.cancel_order(ID, Some("cleanup")).await);
    invalid(
        "generic replace",
        a.replace_order(ID, &ReplaceRequest::price("12345", 0.47, false))
            .await,
    );
    assert_request_count(&server, 0).await;
}

#[tokio::test]
async fn submit_accepts_real_m17_working_receipt_and_same_key_partial_replay() {
    let server = MockServer::start().await;
    let a = client(&server, true);
    for (response, state, filled) in [
        (working_receipt(), OrderState::Working, 0.0),
        (
            partial(working_receipt()),
            OrderState::PartiallyFilled,
            37.5,
        ),
    ] {
        Mock::given(method("POST"))
            .and(path("/v1/orders"))
            .and(body_json(submit_body()))
            .respond_with(ResponseTemplate::new(200).set_body_json(&response))
            .expect(1)
            .mount(&server)
            .await;
        let order: Order = a
            .submit_resting_mock_order(ACCOUNT, &order_request(), PARENT, 200)
            .await
            .unwrap();
        assert_eq!(order.account, None);
        assert_eq!(order.client_order_id.as_deref(), Some(ID));
        assert_eq!(order.status.as_deref(), response["status"].as_str());
        assert_eq!(order.state(), Some(state));
        assert!(!order.is_final());
        assert_eq!(order.filled_quantity, Some(filled));
        assert_eq!(order.extra["parent_id"], PARENT);
        assert_eq!(order.extra["mock_execution"], "resting");
        let fills = order.fills();
        if filled == 0.0 {
            assert!(fills.is_empty());
        } else {
            assert_eq!(fills.len(), 1);
            assert_eq!(fills[0].seq, 1);
            assert_eq!(fills[0].quantity, 37.5);
        }
        assert_request_count(&server, 1).await;
        server.reset().await;
    }
}

#[tokio::test]
async fn submit_rejects_incorrect_or_incomplete_receipt_scope() {
    let server = MockServer::start().await;
    let a = client(&server, true);
    for (field, value) in [
        ("mock", Some(json!(false))),
        ("mock", None),
        ("dry_run", Some(json!(true))),
        ("dry_run", None),
        ("mock_execution", Some(json!("immediate"))),
        ("mock_execution", None),
        ("client_order_id", Some(json!("different"))),
        ("symbol", Some(json!("159707"))),
        ("parent_id", Some(json!("other-parent"))),
        ("parent_id", None),
    ] {
        let mut response = working_receipt();
        patch_field(&mut response, field, value);
        Mock::given(method("POST"))
            .and(path("/v1/orders"))
            .and(body_json(submit_body()))
            .respond_with(ResponseTemplate::new(200).set_body_json(response))
            .mount(&server)
            .await;
        let result = a
            .submit_resting_mock_order(ACCOUNT, &order_request(), PARENT, 200)
            .await;
        assert!(
            result.is_err(),
            "accepted invalid submit receipt for {field}: {result:?}"
        );
        assert_request_count(&server, 1).await;
        server.reset().await;
    }
}

fn patch_field(body: &mut Value, field: &str, value: Option<Value>) {
    if let Some(value) = value {
        body[field] = value;
    } else {
        body.as_object_mut().unwrap().remove(field);
    }
}

#[tokio::test]
async fn typed_get_uses_one_encoded_segment_and_reads_working_and_cancelled() {
    let server = MockServer::start().await;
    let a = client(&server, true);
    let id = "dca/child?step#1";
    let mut working = record();
    working["client_order_id"] = json!(id);
    let mut cancelled = partial(working.clone());
    cancelled["status"] = json!("Cancelled");
    cancelled["status_semantic"] = json!("cancelled");
    cancelled["is_final"] = json!(true);

    for (response, state, is_final, filled_quantity, fills) in [
        (working, OrderState::Working, false, 0.0, 0),
        (cancelled, OrderState::Cancelled, true, 37.5, 1),
    ] {
        Mock::given(method("GET"))
            .and(path("/v1/orders/dca%2Fchild%3Fstep%231"))
            .respond_with(ResponseTemplate::new(200).set_body_json(response))
            .expect(1)
            .mount(&server)
            .await;
        let order = a.get_resting_mock_order(ACCOUNT, id).await.unwrap();
        assert_eq!(order.state(), state);
        assert_eq!(order.is_final(), is_final);
        assert_eq!(order.filled_quantity, filled_quantity);
        assert_eq!(order.fills.len(), fills);
        assert_eq!(order.parent_id.as_deref(), Some(PARENT));
        assert_request_count(&server, 1).await;
        server.reset().await;
    }
    // M17's shared cancel route has no atomic expected-account/resting guard.
    // A cancelled M17 order is observed via GET; generic cancel stays gated.
}

#[tokio::test]
async fn typed_get_rejects_orders_without_exact_scope_or_known_state() {
    let server = MockServer::start().await;
    let a = client(&server, true);
    for (field, value) in [
        ("client_order_id", Some(json!("different"))),
        ("client_order_id", None),
        ("account", Some(json!("other"))),
        ("account", None),
        ("mock", Some(json!(false))),
        ("mock", None),
        ("dry_run", Some(json!(true))),
        ("dry_run", None),
        ("mock_execution", Some(json!("immediate"))),
        ("mock_execution", None),
        ("status", Some(json!("FutureStatus"))),
        ("filled_quantity", Some(json!("37.5"))),
    ] {
        let mut response = record();
        patch_field(&mut response, field, value);
        Mock::given(method("GET"))
            .and(path(ORDER_PATH))
            .respond_with(ResponseTemplate::new(200).set_body_json(response))
            .mount(&server)
            .await;
        let result = a.get_resting_mock_order(ACCOUNT, ID).await;
        assert!(
            result.is_err(),
            "accepted invalid GET response for {field}: {result:?}"
        );
        assert_request_count(&server, 1).await;
        server.reset().await;
    }
}

#[tokio::test]
async fn typed_get_preserves_api_http_and_decode_errors() {
    let server = MockServer::start().await;
    let a = client(&server, true);
    let message = "订单不存在: dca20261228q100";
    for (response, expected) in [
        // The M17 handler emits the bare shape; v1_error_middleware wraps it on the wire.
        (
            ResponseTemplate::new(404).set_body_json(json!({"error": message})),
            Error::Api {
                code: "error".into(),
                message: message.into(),
                detail: json!({}),
                status: Some(404),
            },
        ),
        (
            ResponseTemplate::new(404).set_body_json(api_error("error", message, json!({}))),
            Error::Api {
                code: "error".into(),
                message: message.into(),
                detail: json!({}),
                status: Some(404),
            },
        ),
        (
            ResponseTemplate::new(403).set_body_string("forbidden"),
            Error::Http {
                status: 403,
                body: "forbidden".into(),
            },
        ),
    ] {
        Mock::given(method("GET"))
            .and(path(ORDER_PATH))
            .respond_with(response)
            .mount(&server)
            .await;
        assert_eq!(
            a.get_resting_mock_order(ACCOUNT, ID).await.unwrap_err(),
            expected
        );
        assert_request_count(&server, 1).await;
        server.reset().await;
    }
    Mock::given(method("GET"))
        .and(path(ORDER_PATH))
        .respond_with(ResponseTemplate::new(200).set_body_string("{broken"))
        .mount(&server)
        .await;
    assert!(
        matches!(a.get_resting_mock_order(ACCOUNT, ID).await, Err(Error::Decode { body, .. }) if body == "{broken")
    );
    assert_request_count(&server, 1).await;
}

#[tokio::test]
async fn typed_match_posts_scoped_pass_and_decodes_incremental_fills() {
    let server = MockServer::start().await;
    let a = client(&server, true);
    let first = partial(record());
    let mut second_order = first.clone();
    second_order["client_order_id"] = json!("dcanext");
    let mut confirmed = first.clone();
    confirmed["status"] = json!("Confirmed");
    confirmed["status_semantic"] = json!("filled");
    confirmed["is_final"] = json!(true);
    confirmed["filled_quantity"] = json!(100.0);
    confirmed["filled_at_ms"] = json!(FILLED_AT + 1000);
    confirmed["fills"].as_array_mut().unwrap().push(json!({
        "seq": 2, "price": 0.48, "quantity": 62.5, "filled_at_ms": FILLED_AT + 1000
    }));

    Mock::given(method("POST"))
        .and(path("/v1/mock/match"))
        .and(body_json(
            json!({"account": ACCOUNT, "symbol": SYMBOL, "max_fill_quantity": 37.5}),
        ))
        .respond_with(
            ResponseTemplate::new(200).set_body_json(json!({"orders": [first, second_order]})),
        )
        .expect(1)
        .mount(&server)
        .await;
    Mock::given(method("POST"))
        .and(path("/v1/mock/match"))
        .and(body_json(json!({"account": ACCOUNT, "symbol": SYMBOL})))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({"orders": [confirmed]})))
        .expect(1)
        .mount(&server)
        .await;

    let changed = a
        .match_resting_mock_orders(ACCOUNT, SYMBOL, Some(37.5))
        .await
        .unwrap();
    assert_eq!(changed.len(), 2);
    for order in changed {
        assert_eq!(order.state(), OrderState::PartiallyFilled);
        assert!(!order.is_final());
        assert_eq!(order.filled_quantity, 37.5);
        assert_eq!(order.fills.len(), 1);
    }
    let changed = a
        .match_resting_mock_orders(ACCOUNT, SYMBOL, None)
        .await
        .unwrap();
    assert_eq!(changed.len(), 1);
    let order = &changed[0];
    assert_eq!(order.state(), OrderState::Filled);
    assert!(order.is_final());
    assert_eq!(order.filled_quantity, 100.0);
    assert_eq!(order.parent_id.as_deref(), Some(PARENT));
    let fills: Vec<_> = order
        .fills
        .iter()
        .map(|fill| (fill.seq, fill.price, fill.quantity, fill.filled_at_ms))
        .collect();
    assert_eq!(
        fills,
        [
            (1, 0.48, 37.5, FILLED_AT),
            (2, 0.48, 62.5, FILLED_AT + 1000)
        ]
    );
    assert_request_count(&server, 2).await;
}

#[tokio::test]
async fn typed_match_accepts_empty_orders() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/v1/mock/match"))
        .and(body_json(json!({"account": ACCOUNT, "symbol": SYMBOL})))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({"orders": []})))
        .expect(1)
        .mount(&server)
        .await;
    assert!(
        client(&server, true)
            .match_resting_mock_orders(ACCOUNT, SYMBOL, None)
            .await
            .unwrap()
            .is_empty()
    );
    assert_request_count(&server, 1).await;
}

#[tokio::test]
async fn typed_match_fails_entire_pass_if_any_order_is_out_of_scope_or_malformed() {
    let server = MockServer::start().await;
    let a = client(&server, true);
    for (field, value) in [
        ("account", Some(json!("other"))),
        ("account", None),
        ("symbol", Some(json!("159707"))),
        ("symbol", None),
        ("mock", Some(json!(false))),
        ("dry_run", Some(json!(true))),
        ("mock_execution", Some(json!("immediate"))),
        ("mock_execution", None),
        ("client_order_id", None),
        ("filled_quantity", None),
        ("is_final", None),
        (
            "fills",
            Some(json!([{"seq": 1, "price": 0.48, "quantity": 37.5}])),
        ),
        (
            "fills",
            Some(json!([{"seq": "1", "price": 0.48, "quantity": 37.5, "filled_at_ms": FILLED_AT}])),
        ),
    ] {
        let valid = partial(record());
        let mut invalid = valid.clone();
        invalid["client_order_id"] = json!("dcanext");
        patch_field(&mut invalid, field, value);
        Mock::given(method("POST"))
            .and(path("/v1/mock/match"))
            .respond_with(
                ResponseTemplate::new(200).set_body_json(json!({"orders": [valid, invalid]})),
            )
            .mount(&server)
            .await;
        let result = a.match_resting_mock_orders(ACCOUNT, SYMBOL, None).await;
        assert!(
            result.is_err(),
            "accepted invalid match response for {field}: {result:?}"
        );
        assert_request_count(&server, 1).await;
        server.reset().await;
    }
    Mock::given(method("POST"))
        .and(path("/v1/mock/match"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({})))
        .mount(&server)
        .await;
    assert!(
        a.match_resting_mock_orders(ACCOUNT, SYMBOL, None)
            .await
            .is_err()
    );
    assert_request_count(&server, 1).await;
}

#[tokio::test]
async fn submit_and_match_preserve_server_errors_without_retries() {
    let server = MockServer::start().await;
    let a = client(&server, true);
    let detail = json!({"retryable": false, "retry_after_ms": 0});
    let message = format!("parent {PARENT} 当日累计 150 + 新单 100 超过上限 200");
    Mock::given(method("POST"))
        .and(path("/v1/orders"))
        .and(body_json(submit_body()))
        .respond_with(ResponseTemplate::new(400).set_body_json(api_error(
            "daily_cap_exceeded",
            &message,
            detail.clone(),
        )))
        .expect(1)
        .mount(&server)
        .await;
    Mock::given(method("POST"))
        .and(path("/v1/mock/match"))
        .respond_with(ResponseTemplate::new(503).set_body_string("upstream unavailable"))
        .expect(1)
        .mount(&server)
        .await;
    assert_eq!(
        a.submit_resting_mock_order(ACCOUNT, &order_request(), PARENT, 200)
            .await
            .unwrap_err(),
        Error::Api {
            code: "daily_cap_exceeded".into(),
            message,
            detail,
            status: Some(400)
        }
    );
    assert_eq!(
        a.match_resting_mock_orders(ACCOUNT, SYMBOL, None)
            .await
            .unwrap_err(),
        Error::Http {
            status: 503,
            body: "upstream unavailable".into()
        }
    );
    assert_request_count(&server, 2).await;
}

#[tokio::test]
async fn m13_requests_never_follow_redirects() {
    let server = MockServer::start().await;
    let a = client(&server, true);
    for (verb, source, target, status) in [
        ("POST", "/v1/orders", "/v1/orders/other/cancel", 307),
        ("POST", "/v1/mock/match", "/v1/orders", 308),
        ("GET", ORDER_PATH, "/v1/orders/other", 302),
    ] {
        Mock::given(method(verb))
            .and(path(source))
            .respond_with(ResponseTemplate::new(status).insert_header("Location", target))
            .expect(1)
            .mount(&server)
            .await;
    }
    assert!(
        a.submit_resting_mock_order(ACCOUNT, &order_request(), PARENT, 200)
            .await
            .is_err()
    );
    assert!(
        a.match_resting_mock_orders(ACCOUNT, SYMBOL, None)
            .await
            .is_err()
    );
    assert!(a.get_resting_mock_order(ACCOUNT, ID).await.is_err());
    assert_request_count(&server, 3).await;
}
