//! M8 acceptance tests: broker-a mock execution + read-only account views.
//!
//! Covers TODO-M8 T1–T5 with wiremock only (no real network, no credentials):
//! - `with_mock_only` write gate (fail-closed, zero HTTP on rejected writes)
//! - `submit_mock_order` validation + wire body + receipt parsing
//! - `find_order` 404→None and non-404 error propagation
//! - `list_orders_query` local-record query string (never `type=order|trade`)
//! - `Order::{is_mock, is_terminal, was_accepted}` helpers
//! - `live_account_view` / `mock_account_view` / `list_mock_accounts`
//! - default-client write bodies stay byte-identical

#![cfg(feature = "client-a")]

use std::time::Duration;

use broker_client::{
    AClient, AOrderRequest, BrokerAAccountKind, BrokerAAccountView, BrokerAMockAccountSummary,
    Cached, ClientConfig, Error, ListOrdersQuery, Order, PositionView, ReplaceRequest,
};
use serde_json::{Value, json};
use wiremock::matchers::{body_json, method, path, query_param, query_param_is_missing};
use wiremock::{Mock, MockServer, Request, ResponseTemplate};

fn client(server: &MockServer) -> AClient {
    AClient::new(ClientConfig::new(server.uri()).retry(0))
}

fn mock_only_client(server: &MockServer) -> AClient {
    client(server).with_mock_only(true)
}

fn query_pairs(request: &Request) -> Vec<(String, String)> {
    let mut pairs: Vec<(String, String)> = request
        .url
        .query()
        .map(|query| {
            query
                .split('&')
                .filter(|part| !part.is_empty())
                .map(|part| {
                    let (key, value) = part.split_once('=').unwrap_or((part, ""));
                    (key.to_owned(), value.to_owned())
                })
                .collect()
        })
        .unwrap_or_default();
    pairs.sort();
    pairs
}

fn order_from_json(value: Value) -> Order {
    serde_json::from_value(value).expect("Order fixture must deserialize")
}

fn health_ok() -> Value {
    json!({
        "status": "ok",
        "reason": "ok",
        "ths_online": true,
        "ax_permission": true,
        "live_enabled": true,
        "screen_locked": false,
        "panic": {"panicked": false, "reason": null, "source": null, "total_panics": 0},
        "timestamp_ms": 1787911033806_i64
    })
}

async fn mount_live_account_and_positions(server: &MockServer, account: Option<&str>) {
    let mut account_body = json!({
        "total_asset": 25000.0,
        "total_market_value": 15000.0,
        "cash_balance": 10000.0,
        "available": 9000.0,
        "raw": {"secret": "PHYSICAL-RAW-SECRET"}
    });
    if let Some(account) = account {
        account_body["account"] = json!(account);
    }
    Mock::given(method("GET"))
        .and(path("/v1/account"))
        .respond_with(ResponseTemplate::new(200).set_body_json(account_body))
        .mount(server)
        .await;
    Mock::given(method("GET"))
        .and(path("/v1/positions"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!([{
            "symbol": "512100",
            "name": "中证1000ETF",
            "total": 100,
            "available": 80,
            "cost": 3.0,
            "current_price": 3.3,
            "market_value": 330.0,
            "raw": {"secret": "POSITION-RAW-SECRET"}
        }])))
        .mount(server)
        .await;
}

async fn mount_live_ok(server: &MockServer, account: Option<&str>, health: Value) {
    mount_live_account_and_positions(server, account).await;
    Mock::given(method("GET"))
        .and(path("/v1/health"))
        .respond_with(ResponseTemplate::new(200).set_body_json(health))
        .mount(server)
        .await;
}

// ---------------------------------------------------------------------------
// T1 — with_mock_only write gate
// ---------------------------------------------------------------------------

#[tokio::test]
async fn mock_only_gate_rejects_non_mock_submit_with_zero_http() {
    let server = MockServer::start().await;
    let a = mock_only_client(&server);
    let request = AOrderRequest::new("C001", "512100", "buy", 3.305, 100, false);

    match a.submit_order(&request).await {
        Err(Error::InvalidRequest(_)) => {}
        Err(other) => panic!("expected InvalidRequest, got {other:?}"),
        Ok(order) => panic!("expected InvalidRequest, got order {order:?}"),
    }
    assert!(
        server.received_requests().await.unwrap().is_empty(),
        "mock-only submit_order must reject non-mock orders before any HTTP"
    );
}

#[tokio::test]
async fn mock_only_gate_rejects_dry_run_non_mock_submit_with_zero_http() {
    let server = MockServer::start().await;
    let a = mock_only_client(&server);
    let request = AOrderRequest::new("C002", "512100", "buy", 3.305, 100, true);

    match a.submit_order(&request).await {
        Err(Error::InvalidRequest(_)) => {}
        Err(other) => panic!("expected InvalidRequest, got {other:?}"),
        Ok(order) => panic!("expected InvalidRequest, got order {order:?}"),
    }
    assert!(server.received_requests().await.unwrap().is_empty());
}

#[tokio::test]
async fn mock_only_gate_rejects_cancel_and_replace_with_zero_http() {
    let server = MockServer::start().await;
    let a = mock_only_client(&server);

    match a.cancel_order("C001", Some("manual")).await {
        Err(Error::InvalidRequest(_)) => {}
        Err(other) => panic!("cancel: expected InvalidRequest, got {other:?}"),
        Ok(order) => panic!("cancel: expected InvalidRequest, got order {order:?}"),
    }
    let replace = ReplaceRequest::price("12345", 3.30, false);
    match a.replace_order("C001", &replace).await {
        Err(Error::InvalidRequest(_)) => {}
        Err(other) => panic!("replace: expected InvalidRequest, got {other:?}"),
        Ok(order) => panic!("replace: expected InvalidRequest, got order {order:?}"),
    }
    assert!(
        server.received_requests().await.unwrap().is_empty(),
        "mock-only cancel/replace must fail closed before any HTTP"
    );
}

#[tokio::test]
async fn mock_only_gate_allows_mock_submit() {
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
            "fill_price": 3.305
        })))
        .mount(&server)
        .await;

    let order = mock_only_client(&server)
        .submit_order(&AOrderRequest::mock("m1", "512100", "buy", 3.305, 100))
        .await
        .unwrap();
    assert_eq!(order.mock, Some(true));
    assert_eq!(order.status.as_deref(), Some("Filled"));
    assert_eq!(server.received_requests().await.unwrap().len(), 1);
}

#[tokio::test]
async fn with_mock_only_false_matches_default_client() {
    // The builder defaults to `false`; an explicit `false` must behave like the
    // historical client and send non-mock orders unchanged.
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
            "status": "Confirmed"
        })))
        .mount(&server)
        .await;

    let a = client(&server)
        .with_mock_only(false)
        .with_live_writes(true)
        .with_live_approval("test-approval");
    let order = a
        .submit_order(&AOrderRequest::new(
            "C001", "512100", "buy", 3.305, 100, false,
        ))
        .await
        .unwrap();
    assert_eq!(order.status.as_deref(), Some("Confirmed"));
}

// ---------------------------------------------------------------------------
// T2 — submit_mock_order
// ---------------------------------------------------------------------------

#[tokio::test]
async fn submit_mock_order_rejects_invalid_inputs_with_zero_http() {
    let server = MockServer::start().await;
    let a = client(&server);
    let too_long = "a".repeat(33);
    let cases: Vec<(&str, Option<&str>, AOrderRequest)> = vec![
        (
            "empty client_order_id",
            None,
            AOrderRequest::new("", "512100", "buy", 3.0, 100, false),
        ),
        (
            "whitespace client_order_id",
            None,
            AOrderRequest::new("   ", "512100", "buy", 3.0, 100, false),
        ),
        (
            "empty symbol",
            None,
            AOrderRequest::new("id-1", "", "buy", 3.0, 100, false),
        ),
        (
            "whitespace symbol",
            None,
            AOrderRequest::new("id-1", "   ", "buy", 3.0, 100, false),
        ),
        (
            "zero price",
            None,
            AOrderRequest::new("id-1", "512100", "buy", 0.0, 100, false),
        ),
        (
            "negative price",
            None,
            AOrderRequest::new("id-1", "512100", "buy", -1.0, 100, false),
        ),
        (
            "nan price",
            None,
            AOrderRequest::new("id-1", "512100", "buy", f64::NAN, 100, false),
        ),
        (
            "zero quantity",
            None,
            AOrderRequest::new("id-1", "512100", "buy", 3.0, 0, false),
        ),
        (
            "negative quantity",
            None,
            AOrderRequest::new("id-1", "512100", "buy", 3.0, -100, false),
        ),
        (
            "dry_run true",
            None,
            AOrderRequest {
                dry_run: true,
                ..AOrderRequest::mock("id-1", "512100", "buy", 3.0, 100)
            },
        ),
        (
            "invalid account space",
            Some("bad name"),
            AOrderRequest::mock("id-1", "512100", "buy", 3.0, 100),
        ),
        (
            "invalid account dot",
            Some("dca.1"),
            AOrderRequest::mock("id-1", "512100", "buy", 3.0, 100),
        ),
        (
            "invalid account too long",
            Some(too_long.as_str()),
            AOrderRequest::mock("id-1", "512100", "buy", 3.0, 100),
        ),
        (
            "invalid account unicode",
            Some("模拟"),
            AOrderRequest::mock("id-1", "512100", "buy", 3.0, 100),
        ),
    ];

    for (label, account, request) in cases {
        match a.submit_mock_order(account, &request).await {
            Err(Error::InvalidRequest(_)) => {}
            Err(other) => panic!("{label}: expected InvalidRequest, got {other:?}"),
            Ok(order) => panic!("{label}: expected InvalidRequest, got order {order:?}"),
        }
    }
    assert!(
        server.received_requests().await.unwrap().is_empty(),
        "invalid mock orders must never reach the server"
    );
}

#[tokio::test]
async fn submit_mock_order_forces_mock_flag_and_sends_account() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/v1/orders"))
        .and(body_json(json!({
            "client_order_id": "dca-1",
            "symbol": "512100",
            "side": "buy",
            "price": 3.305,
            "quantity": 100,
            "dry_run": false,
            "mock": true,
            "account": "dca"
        })))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "client_order_id": "dca-1",
            "symbol": "512100",
            "side": "buy",
            "price": 3.305,
            "quantity": 100.0,
            "dry_run": false,
            "mock": true,
            "account": "dca",
            "status": "Filled",
            "fill_price": 3.312,
            "filled_quantity": 100.0,
            "filled_at_ms": 1787910698040_u64,
            "message": "mock 全量成交"
        })))
        .mount(&server)
        .await;

    // The input request is neither mock nor targeting the right account; the
    // method must force `mock=true`/`dry_run=false` and set `account` itself.
    let request =
        AOrderRequest::new("dca-1", "512100", "buy", 3.305, 100, false).with_account("stale");
    let order = client(&server)
        .submit_mock_order(Some("dca"), &request)
        .await
        .unwrap();
    assert_eq!(order.client_order_id.as_deref(), Some("dca-1"));
    assert_eq!(order.mock, Some(true));
    assert_eq!(order.account.as_deref(), Some("dca"));
    assert_eq!(order.status.as_deref(), Some("Filled"));
    assert_eq!(order.fill_price, Some(3.312));
    assert_eq!(order.filled_quantity, Some(100.0));
    assert_eq!(server.received_requests().await.unwrap().len(), 1);
}

#[tokio::test]
async fn submit_mock_order_omits_account_for_default_and_empty_label() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/v1/orders"))
        .and(body_json(json!({
            "client_order_id": "dca-2",
            "symbol": "512100",
            "side": "buy",
            "price": 3.305,
            "quantity": 100,
            "dry_run": false,
            "mock": true
        })))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "client_order_id": "dca-2",
            "status": "Filled",
            "mock": true,
            "account": null
        })))
        .expect(2)
        .mount(&server)
        .await;

    let a = client(&server);
    let with_stale =
        AOrderRequest::mock("dca-2", "512100", "buy", 3.305, 100).with_account("stale");
    let first = a.submit_mock_order(None, &with_stale).await.unwrap();
    assert_eq!(first.mock, Some(true));
    assert_eq!(first.account, None);

    let second = a
        .submit_mock_order(
            Some(""),
            &AOrderRequest::new("dca-2", "512100", "buy", 3.305, 100, false),
        )
        .await
        .unwrap();
    assert_eq!(second.mock, Some(true));
    assert_eq!(server.received_requests().await.unwrap().len(), 2);
}

#[tokio::test]
async fn submit_mock_order_accepts_account_char_set_and_max_length() {
    let account = format!("dca_{}", "x".repeat(28));
    assert_eq!(account.len(), 32);
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/v1/orders"))
        .and(body_json(json!({
            "client_order_id": "dca-3",
            "symbol": "512100",
            "side": "buy",
            "price": 3.305,
            "quantity": 100,
            "dry_run": false,
            "mock": true,
            "account": account
        })))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "client_order_id": "dca-3",
            "status": "Filled",
            "mock": true,
            "account": account
        })))
        .mount(&server)
        .await;

    let order = client(&server)
        .submit_mock_order(
            Some(&account),
            &AOrderRequest::mock("dca-3", "512100", "buy", 3.305, 100),
        )
        .await
        .unwrap();
    assert_eq!(order.account.as_deref(), Some(account.as_str()));
}

#[tokio::test]
async fn submit_mock_order_parses_failure_receipt() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/v1/orders"))
        .and(body_json(json!({
            "client_order_id": "dca-fail",
            "symbol": "512100",
            "side": "buy",
            "price": 3.305,
            "quantity": 100,
            "dry_run": false,
            "mock": true,
            "account": "dca"
        })))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "client_order_id": "dca-fail",
            "status": "Failed",
            "mock": true,
            "account": "dca",
            "fill_price": null,
            "failure": {
                "code": "halted",
                "message": "停牌",
                "retryable": false,
                "retry_after_ms": 60000,
                "detail": {"reason": "halted"}
            }
        })))
        .mount(&server)
        .await;

    let order = client(&server)
        .submit_mock_order(
            Some("dca"),
            &AOrderRequest::mock("dca-fail", "512100", "buy", 3.305, 100),
        )
        .await
        .unwrap();
    assert_eq!(order.mock, Some(true));
    assert_eq!(order.account.as_deref(), Some("dca"));
    assert_eq!(order.status.as_deref(), Some("Failed"));
    assert_eq!(order.fill_price, None);
    let failure = order.failure.as_ref().expect("failure must be parsed");
    assert_eq!(failure.code.as_deref(), Some("halted"));
    assert_eq!(failure.message.as_deref(), Some("停牌"));
    assert_eq!(failure.retryable, Some(false));
    assert_eq!(failure.retry_after_ms, Some(60000));
    assert_eq!(failure.detail["reason"], json!("halted"));
}

// ---------------------------------------------------------------------------
// T3 — find_order, list_orders_query, Order helpers
// ---------------------------------------------------------------------------

#[tokio::test]
async fn find_order_returns_some_on_200() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/v1/orders/C001"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "client_order_id": "C001",
            "status": "Filled",
            "mock": true,
            "account": "dca",
            "fill_price": 3.312
        })))
        .mount(&server)
        .await;

    let found = client(&server).find_order("C001").await.unwrap();
    let order = found.expect("200 must yield Some(order)");
    assert_eq!(order.client_order_id.as_deref(), Some("C001"));
    assert_eq!(order.status.as_deref(), Some("Filled"));
    assert_eq!(order.mock, Some(true));
    assert_eq!(order.account.as_deref(), Some("dca"));
    assert_eq!(order.fill_price, Some(3.312));
    assert!(order.is_mock());
}

#[tokio::test]
async fn find_order_maps_404_to_none() {
    // The A server sends `{"error": "订单不存在: ..."}`; a bare 404 body must
    // be treated as "not found" as well.
    for json_body in [true, false] {
        let server = MockServer::start().await;
        let template = if json_body {
            ResponseTemplate::new(404).set_body_json(json!({"error": "订单不存在: C404"}))
        } else {
            ResponseTemplate::new(404).set_body_string("not found")
        };
        Mock::given(method("GET"))
            .and(path("/v1/orders/C404"))
            .respond_with(template)
            .mount(&server)
            .await;

        let found = client(&server).find_order("C404").await.unwrap();
        assert!(
            found.is_none(),
            "404 (json_body={json_body}) must map to Ok(None)"
        );
    }
}

#[tokio::test]
async fn find_order_propagates_non_404_api_errors() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/v1/orders/E500"))
        .respond_with(ResponseTemplate::new(500).set_body_json(json!({"error": "storage down"})))
        .mount(&server)
        .await;

    match client(&server).find_order("E500").await {
        Err(Error::Api {
            status, message, ..
        }) => {
            assert_eq!(status, Some(500));
            assert_eq!(message, "storage down");
        }
        Err(other) => panic!("expected Api 500, got {other:?}"),
        Ok(found) => panic!("500 must not become None: {found:?}"),
    }
}

#[tokio::test]
async fn find_order_propagates_transport_errors() {
    // Port 1 on loopback refuses connections immediately; an uncertain lookup
    // must surface as an error rather than "not found".
    let a = AClient::new(
        ClientConfig::new("http://127.0.0.1:1")
            .retry(0)
            .timeout(Duration::from_millis(500)),
    );
    match a.find_order("C001").await {
        Err(Error::Transport(_)) | Err(Error::Timeout) => {}
        Err(other) => panic!("expected Transport/Timeout, got {other:?}"),
        Ok(found) => panic!("transport failure must not become None: {found:?}"),
    }
}

async fn run_orders_query_case(
    query: ListOrdersQuery,
    expected_pairs: &[(&str, &str)],
    response: Value,
) -> Cached<Vec<Order>> {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/v1/orders"))
        .respond_with(ResponseTemplate::new(200).set_body_json(response))
        .mount(&server)
        .await;

    let result = client(&server)
        .list_orders_query(&query)
        .await
        .expect("list_orders_query must succeed");

    let requests = server.received_requests().await.unwrap();
    assert_eq!(requests.len(), 1);
    let request = &requests[0];
    assert_eq!(request.method.as_str(), "GET");
    assert_eq!(request.url.path(), "/v1/orders");
    let mut expected: Vec<(String, String)> = expected_pairs
        .iter()
        .map(|(key, value)| ((*key).to_owned(), (*value).to_owned()))
        .collect();
    expected.sort();
    let actual = query_pairs(request);
    assert_eq!(actual, expected, "unexpected query string");
    assert!(
        !actual.iter().any(|(key, _)| key == "type"),
        "local record queries must never send type=order|trade (THS live panel)"
    );
    result
}

#[tokio::test]
async fn list_orders_query_without_filters_requests_all_local_records_from_zero() {
    // The server only takes the local-record branch when status/start/end is
    // present, so a filter-less query must send `start=0`.
    let result = run_orders_query_case(
        ListOrdersQuery {
            status: None,
            start_ms: None,
            end_ms: None,
        },
        &[("start", "0")],
        json!([{
            "client_order_id": "O1",
            "status": "Filled",
            "mock": true,
            "account": "dca",
            "created_at_ms": 10_u64
        }]),
    )
    .await;
    assert_eq!(result.data.len(), 1);
    assert_eq!(result.data[0].client_order_id.as_deref(), Some("O1"));
    assert_eq!(result.data[0].mock, Some(true));
}

#[tokio::test]
async fn list_orders_query_sends_only_present_filters() {
    let result = run_orders_query_case(
        ListOrdersQuery {
            status: Some("Filled".to_owned()),
            start_ms: None,
            end_ms: None,
        },
        &[("status", "Filled")],
        json!([{"client_order_id": "O2", "status": "Filled"}]),
    )
    .await;
    assert_eq!(result.data[0].client_order_id.as_deref(), Some("O2"));

    let result = run_orders_query_case(
        ListOrdersQuery {
            status: None,
            start_ms: Some(1_700_000_000_000),
            end_ms: Some(1_700_000_100_000),
        },
        &[("start", "1700000000000"), ("end", "1700000100000")],
        json!([{"client_order_id": "O3"}]),
    )
    .await;
    assert_eq!(result.data.len(), 1);

    let result = run_orders_query_case(
        ListOrdersQuery {
            status: Some("Confirmed".to_owned()),
            start_ms: Some(1000),
            end_ms: Some(2000),
        },
        &[("status", "Confirmed"), ("start", "1000"), ("end", "2000")],
        json!([]),
    )
    .await;
    assert!(result.data.is_empty());
}

#[tokio::test]
async fn list_orders_query_passes_status_verbatim() {
    // The client must not validate status against a local enum: the server
    // parses it and falls back to "no status filter" on unknown values.
    let result = run_orders_query_case(
        ListOrdersQuery {
            status: Some("NotAStatus".to_owned()),
            start_ms: None,
            end_ms: None,
        },
        &[("status", "NotAStatus")],
        json!([{"client_order_id": "O4"}]),
    )
    .await;
    assert_eq!(result.data.len(), 1);
}

#[tokio::test]
async fn list_orders_query_parses_wrapped_cached_response() {
    let result = run_orders_query_case(
        ListOrdersQuery {
            status: None,
            start_ms: None,
            end_ms: None,
        },
        &[("start", "0")],
        json!({
            "data": [{"client_order_id": "W1"}],
            "from_cache": true,
            "cached_at": "2026-12-22T10:00:00Z"
        }),
    )
    .await;
    assert!(result.from_cache);
    assert_eq!(result.cached_at.as_deref(), Some("2026-12-22T10:00:00Z"));
    assert_eq!(result.data[0].client_order_id.as_deref(), Some("W1"));
}

#[tokio::test]
async fn list_orders_keeps_type_order_panel_query() {
    // Legacy `list_orders()` still reads the THS live panel query and must not
    // be routed through the local-record branch.
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/v1/orders"))
        .and(query_param("type", "order"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!([
            {"symbol": "512100", "status": "已成"}
        ])))
        .mount(&server)
        .await;

    let orders = client(&server).list_orders().await.unwrap();
    assert_eq!(orders.data[0].symbol.as_deref(), Some("512100"));
    let requests = server.received_requests().await.unwrap();
    assert_eq!(requests.len(), 1);
    assert_eq!(
        query_pairs(&requests[0]),
        vec![("type".to_owned(), "order".to_owned())]
    );
}

#[test]
fn order_is_mock_requires_explicit_true() {
    assert!(order_from_json(json!({"mock": true})).is_mock());
    assert!(!order_from_json(json!({"mock": false})).is_mock());
    assert!(!order_from_json(json!({})).is_mock());
    assert!(!order_from_json(json!({"mock": null})).is_mock());
}

#[test]
fn order_is_terminal_follows_order_state_semantics() {
    let cases = [
        ("Pending", false),
        ("Filling", false),
        // A server engine semantics: wire `Filled` is still working, wire
        // `Confirmed` is the filled/terminal state.
        ("Filled", false),
        ("Confirmed", true),
        ("Cancelled", true),
        ("Rejected", true),
        ("Failed", true),
        ("NeedManualReview", false),
        ("已成", true),
        ("已撤", true),
        ("已废", true),
        ("待撤", false),
        ("部分成交", false),
    ];
    for (status, expected) in cases {
        let order = order_from_json(json!({"status": status}));
        assert_eq!(order.is_terminal(), expected, "status {status:?}");
    }
    assert!(!order_from_json(json!({})).is_terminal());
    assert!(!order_from_json(json!({"status": "unknown-status"})).is_terminal());
}

#[test]
fn order_was_accepted_requires_status_and_not_rejected_or_failed() {
    let cases: [(Option<&str>, bool); 13] = [
        (None, false),
        (Some(""), false),
        (Some("   "), false),
        (Some("Pending"), true),
        (Some("Filling"), true),
        (Some("Filled"), true),
        (Some("Confirmed"), true),
        (Some("Cancelled"), true),
        (Some("已成"), true),
        (Some("已撤"), true),
        (Some("Rejected"), false),
        (Some("Failed"), false),
        (Some("failed"), false),
    ];
    for (status, expected) in cases {
        let value = match status {
            Some(status) => json!({"status": status}),
            None => json!({}),
        };
        let order = order_from_json(value);
        assert_eq!(order.was_accepted(), expected, "status {status:?}");
    }
}

// ---------------------------------------------------------------------------
// T4 — read-only account views
// ---------------------------------------------------------------------------

#[test]
fn broker_a_account_kind_serializes_lowercase_live_and_mock() {
    assert_eq!(
        serde_json::to_string(&BrokerAAccountKind::Live).unwrap(),
        "\"live\""
    );
    assert_eq!(
        serde_json::to_string(&BrokerAAccountKind::Mock).unwrap(),
        "\"mock\""
    );
    let live: BrokerAAccountKind = serde_json::from_str("\"live\"").unwrap();
    let mock: BrokerAAccountKind = serde_json::from_str("\"mock\"").unwrap();
    assert_eq!(live, BrokerAAccountKind::Live);
    assert_eq!(mock, BrokerAAccountKind::Mock);
}

#[tokio::test]
async fn live_account_view_aggregates_read_only_and_masks_account() {
    let server = MockServer::start().await;
    mount_live_ok(&server, Some("123456789012"), health_ok()).await;

    let view: BrokerAAccountView = client(&server).live_account_view().await.unwrap();
    assert_eq!(view.kind, BrokerAAccountKind::Live);
    assert_eq!(view.label, None);
    assert_eq!(view.masked_account_id.as_deref(), Some("********9012"));
    assert_eq!(view.cash, Some(10000.0));
    assert_eq!(view.equity, Some(25000.0));
    assert_eq!(view.positions.len(), 1);
    let position: &PositionView = &view.positions[0];
    assert_eq!(position.symbol.as_deref(), Some("512100"));
    assert_eq!(position.quantity, Some(100.0));
    assert_eq!(position.available, Some(80.0));
    assert_eq!(position.cost, Some(3.0));
    assert_eq!(position.last_price, Some(3.3));
    assert_eq!(position.market_value, Some(330.0));
    assert_eq!(view.halted, Some(false));
    assert_eq!(view.live_enabled, Some(true));
    assert_eq!(view.health_reason.as_deref(), Some("ok"));
    if let Some(as_of) = &view.as_of {
        assert!(!as_of.is_empty());
    }
    if let Some(updated_at_ms) = view.updated_at_ms {
        assert!(updated_at_ms > 0);
    }

    let debug = format!("{view:?}");
    assert!(
        !debug.contains("123456789012"),
        "raw live account must not leak: {debug}"
    );
    assert!(
        !debug.contains("PHYSICAL-RAW-SECRET"),
        "raw account panel payload must not leak: {debug}"
    );
    assert!(
        !debug.contains("POSITION-RAW-SECRET"),
        "raw position payload must not leak: {debug}"
    );
    assert!(debug.contains("********9012"));

    let requests = server.received_requests().await.unwrap();
    assert_eq!(
        requests.len(),
        3,
        "live view must issue only account + positions + health reads"
    );
    for request in &requests {
        assert_eq!(request.method.as_str(), "GET");
        assert!(
            matches!(
                request.url.path(),
                "/v1/account" | "/v1/positions" | "/v1/health"
            ),
            "unexpected path: {}",
            request.url.path()
        );
    }
    for expected_path in ["/v1/account", "/v1/positions", "/v1/health"] {
        assert!(
            requests.iter().any(|r| r.url.path() == expected_path),
            "missing GET {expected_path}"
        );
    }
}

#[tokio::test]
async fn live_account_view_masks_short_or_missing_account_without_leaking() {
    for raw in ["123456789", "12345", "1234", "123", ""] {
        let server = MockServer::start().await;
        mount_live_ok(&server, Some(raw), health_ok()).await;
        let view = client(&server).live_account_view().await.unwrap();
        if raw.len() > 4 {
            let expected = format!("{}{}", "*".repeat(raw.len() - 4), &raw[raw.len() - 4..]);
            assert_eq!(
                view.masked_account_id.as_deref(),
                Some(expected.as_str()),
                "raw {raw:?}"
            );
        } else {
            assert!(
                view.masked_account_id
                    .as_deref()
                    .is_none_or(|masked| masked.chars().all(|c| c == '*')),
                "short/empty account must be fully masked or None, raw {raw:?}: {view:?}"
            );
            if let Some(masked) = &view.masked_account_id {
                assert!(!masked.contains(raw) || raw.is_empty());
            }
        }
        let debug = format!("{view:?}");
        assert!(
            !debug.contains(raw) || raw.is_empty(),
            "raw account {raw:?} leaked: {debug}"
        );
    }

    // Missing `account` field → no masked id.
    let server = MockServer::start().await;
    mount_live_ok(&server, None, health_ok()).await;
    let view = client(&server).live_account_view().await.unwrap();
    assert_eq!(view.masked_account_id, None);
}

#[tokio::test]
async fn live_account_view_reports_panic_and_live_enabled_from_health() {
    let server = MockServer::start().await;
    mount_live_ok(
        &server,
        Some("123456789012"),
        json!({
            "status": "degraded",
            "reason": "panic_latched",
            "live_enabled": false,
            "panic": {"panicked": true, "reason": "manual", "source": "manual", "total_panics": 1}
        }),
    )
    .await;

    let view = client(&server).live_account_view().await.unwrap();
    assert_eq!(view.halted, Some(true));
    assert_eq!(view.live_enabled, Some(false));
    assert_eq!(view.health_reason.as_deref(), Some("panic_latched"));
}

#[tokio::test]
async fn live_account_view_degrades_health_fields_when_health_fails() {
    let server = MockServer::start().await;
    mount_live_account_and_positions(&server, Some("123456789012")).await;
    Mock::given(method("GET"))
        .and(path("/v1/health"))
        .respond_with(ResponseTemplate::new(500).set_body_json(json!({"error": "health down"})))
        .mount(&server)
        .await;

    let view = client(&server).live_account_view().await.unwrap();
    assert_eq!(view.kind, BrokerAAccountKind::Live);
    assert_eq!(view.cash, Some(10000.0));
    assert_eq!(view.positions.len(), 1);
    assert_eq!(view.halted, None);
    assert_eq!(view.live_enabled, None);
    assert_eq!(view.health_reason, None);
    assert!(
        server
            .received_requests()
            .await
            .unwrap()
            .iter()
            .any(|r| r.url.path() == "/v1/health"),
        "health must still have been attempted"
    );
}

#[tokio::test]
async fn live_account_view_fails_closed_when_account_or_positions_fail() {
    // /v1/account fails → Err, even though positions/health succeed.
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/v1/account"))
        .respond_with(ResponseTemplate::new(409).set_body_json(json!({
            "code": "error",
            "message": "screen_locked",
            "detail": {}
        })))
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .and(path("/v1/positions"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!([])))
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .and(path("/v1/health"))
        .respond_with(ResponseTemplate::new(200).set_body_json(health_ok()))
        .mount(&server)
        .await;
    assert!(
        client(&server).live_account_view().await.is_err(),
        "/v1/account failure must fail the whole view"
    );

    // /v1/positions fails → Err, even though account/health succeed.
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/v1/account"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "total_asset": 1000.0,
            "total_market_value": 0.0,
            "cash_balance": 1000.0
        })))
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .and(path("/v1/positions"))
        .respond_with(ResponseTemplate::new(409).set_body_json(json!({
            "code": "error",
            "message": "screen_locked",
            "detail": {}
        })))
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .and(path("/v1/health"))
        .respond_with(ResponseTemplate::new(200).set_body_json(health_ok()))
        .mount(&server)
        .await;
    assert!(
        client(&server).live_account_view().await.is_err(),
        "/v1/positions failure must fail the whole view"
    );
}

#[tokio::test]
async fn mock_account_view_injects_label_and_maps_mock_book() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/v1/mock/account"))
        .and(query_param("account", "dca"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "cash": 100000.0,
            "positions": [{
                "symbol": "518850",
                "quantity": 1000.0,
                "available_quantity": 900.0,
                "average_cost": 9.0
            }],
            "created_at_ms": 1787910698040_u64,
            "updated_at_ms": 1787910698041_u64
        })))
        .mount(&server)
        .await;

    let view = client(&server)
        .mock_account_view(Some("dca"))
        .await
        .unwrap();
    assert_eq!(view.kind, BrokerAAccountKind::Mock);
    assert_eq!(view.label.as_deref(), Some("dca"));
    assert_eq!(view.masked_account_id, None);
    assert_eq!(view.cash, Some(100000.0));
    // /v1/mock/account returns no price, so equity must not be fabricated.
    assert_eq!(view.equity, None);
    assert_eq!(view.updated_at_ms, Some(1787910698041));
    assert_eq!(view.positions.len(), 1);
    let position: &PositionView = &view.positions[0];
    assert_eq!(position.symbol.as_deref(), Some("518850"));
    assert_eq!(position.quantity, Some(1000.0));
    assert_eq!(position.available, Some(900.0));
    assert_eq!(position.cost, Some(9.0));
    assert_eq!(position.last_price, None);
    assert_eq!(position.market_value, None);
    assert_eq!(view.halted, None);
    assert_eq!(view.live_enabled, None);
    assert_eq!(view.health_reason, None);
    if let Some(as_of) = &view.as_of {
        assert!(!as_of.is_empty());
    }

    let requests = server.received_requests().await.unwrap();
    assert_eq!(requests.len(), 1, "mock view must be a single read");
    assert_eq!(requests[0].method.as_str(), "GET");
    assert_eq!(requests[0].url.path(), "/v1/mock/account");
    assert_eq!(
        query_pairs(&requests[0]),
        vec![("account".to_owned(), "dca".to_owned())]
    );
}

#[tokio::test]
async fn mock_account_view_defaults_to_unnamed_book_with_label_none() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/v1/mock/account"))
        .and(query_param_is_missing("account"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "cash": 1.0,
            "positions": [],
            "created_at_ms": 1_u64,
            "updated_at_ms": 2_u64
        })))
        .expect(2)
        .mount(&server)
        .await;

    let a = client(&server);
    let default = a.mock_account_view(None).await.unwrap();
    assert_eq!(default.kind, BrokerAAccountKind::Mock);
    assert_eq!(default.label, None);
    assert_eq!(default.cash, Some(1.0));

    let empty = a.mock_account_view(Some("")).await.unwrap();
    assert_eq!(empty.kind, BrokerAAccountKind::Mock);
    assert_eq!(empty.label, None);
    assert_eq!(server.received_requests().await.unwrap().len(), 2);
}

#[tokio::test]
async fn mock_account_view_rejects_invalid_label_without_http() {
    let server = MockServer::start().await;
    let a = client(&server);
    let too_long = "a".repeat(33);
    for label in ["bad name", "dca.1", too_long.as_str(), "模拟"] {
        match a.mock_account_view(Some(label)).await {
            Err(Error::InvalidRequest(_)) => {}
            Err(other) => panic!("label {label:?}: expected InvalidRequest, got {other:?}"),
            Ok(_) => panic!("label {label:?}: expected InvalidRequest, got Ok"),
        }
    }
    assert!(
        server.received_requests().await.unwrap().is_empty(),
        "invalid mock labels must never reach the server"
    );
}

#[tokio::test]
async fn mock_account_view_propagates_404_error() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/v1/mock/account"))
        .and(query_param("account", "missing"))
        .respond_with(
            ResponseTemplate::new(404).set_body_json(json!({"error": "mock 账户尚未初始化"})),
        )
        .mount(&server)
        .await;

    match client(&server).mock_account_view(Some("missing")).await {
        Err(Error::Api {
            status, message, ..
        }) => {
            assert_eq!(status, Some(404));
            assert_eq!(message, "mock 账户尚未初始化");
        }
        Err(other) => panic!("expected Api 404, got {other:?}"),
        Ok(_) => panic!("expected Api 404, got Ok"),
    }
}

#[tokio::test]
async fn list_mock_accounts_parses_bare_object_sorts_and_keeps_extra() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/v1/mock/accounts"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "accounts": [
                {"account": "zeta", "cash": 500.0, "positions_count": 0, "updated_at_ms": 20_u64},
                {
                    "account": "dca",
                    "cash": 100000.0,
                    "positions_count": 2,
                    "updated_at_ms": 10_u64,
                    "future_note": "keep-me"
                }
            ]
        })))
        .mount(&server)
        .await;

    let summaries: Vec<BrokerAMockAccountSummary> =
        client(&server).list_mock_accounts().await.unwrap();
    assert_eq!(summaries.len(), 2);
    assert_eq!(summaries[0].account.as_deref(), Some("dca"));
    assert_eq!(summaries[0].cash, Some(100000.0));
    assert_eq!(summaries[0].positions_count, Some(2));
    assert_eq!(summaries[0].updated_at_ms, Some(10));
    assert_eq!(
        summaries[0].extra.get("future_note"),
        Some(&json!("keep-me"))
    );
    assert_eq!(summaries[1].account.as_deref(), Some("zeta"));
    assert_eq!(summaries[1].cash, Some(500.0));
    assert_eq!(summaries[1].positions_count, Some(0));
    assert_eq!(summaries[1].updated_at_ms, Some(20));

    let requests = server.received_requests().await.unwrap();
    assert_eq!(requests.len(), 1);
    assert_eq!(requests[0].method.as_str(), "GET");
    assert_eq!(requests[0].url.path(), "/v1/mock/accounts");
}

#[tokio::test]
async fn list_mock_accounts_handles_empty_list() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/v1/mock/accounts"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({"accounts": []})))
        .mount(&server)
        .await;

    let summaries: Vec<BrokerAMockAccountSummary> =
        client(&server).list_mock_accounts().await.unwrap();
    assert!(summaries.is_empty());
}

#[tokio::test]
async fn list_mock_accounts_propagates_404_when_endpoint_is_missing() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/v1/mock/accounts"))
        .respond_with(ResponseTemplate::new(404).set_body_json(json!({"error": "not found"})))
        .mount(&server)
        .await;

    match client(&server).list_mock_accounts().await {
        Err(Error::Api { status, .. }) => assert_eq!(status, Some(404)),
        Err(other) => panic!("expected Api 404, got {other:?}"),
        Ok(_) => panic!("expected Api 404, got Ok"),
    }
}

// ---------------------------------------------------------------------------
// T5 — default client regression (byte-identical write bodies)
// ---------------------------------------------------------------------------

#[tokio::test]
async fn default_client_write_bodies_stay_byte_identical() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/v1/orders"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "client_order_id": "C001",
            "status": "Submitted",
            "dry_run": false
        })))
        .mount(&server)
        .await;
    Mock::given(method("POST"))
        .and(path("/v1/orders/C001/cancel"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "client_order_id": "C001",
            "status": "Cancelled"
        })))
        .mount(&server)
        .await;
    Mock::given(method("POST"))
        .and(path("/v1/orders/C002/cancel"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "client_order_id": "C002",
            "status": "Cancelled"
        })))
        .mount(&server)
        .await;

    let a = client(&server)
        .with_live_writes(true)
        .with_live_approval("test-approval");
    a.submit_order(&AOrderRequest::new(
        "C001", "512100", "buy", 3.305, 100, false,
    ))
    .await
    .unwrap();
    a.cancel_order("C001", Some("manual")).await.unwrap();
    a.cancel_order("C002", None).await.unwrap();

    let requests = server.received_requests().await.unwrap();
    assert_eq!(requests.len(), 3);
    assert_eq!(requests[0].url.path(), "/v1/orders");
    assert_eq!(
        String::from_utf8(requests[0].body.clone()).unwrap(),
        r#"{"client_order_id":"C001","symbol":"512100","side":"buy","price":3.305,"quantity":100,"dry_run":false}"#,
        "default submit_order(mock=false) body must stay byte-identical (no mock/account keys)"
    );
    assert_eq!(requests[1].url.path(), "/v1/orders/C001/cancel");
    assert_eq!(
        String::from_utf8(requests[1].body.clone()).unwrap(),
        r#"{"reason":"manual"}"#
    );
    assert_eq!(requests[2].url.path(), "/v1/orders/C002/cancel");
    assert_eq!(
        String::from_utf8(requests[2].body.clone()).unwrap(),
        r#"{}"#
    );
}
