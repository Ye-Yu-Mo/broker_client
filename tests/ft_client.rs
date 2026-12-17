#![cfg(feature = "client-ft")]
//! Wiremock integration tests for `FtClient` (`client-ft` feature).
//!
//! All tests are local-only: they never connect to the real FT server or any
//! broker network endpoint.

use broker_client::client::ft::{
    BROKER_FT_SIM, CURRENCY_CNY, MARKET_CN_SSE, MARKET_CN_SZSE, ORDER_SIDE_BUY, ORDER_SIDE_SELL,
    ORDER_STATUS_REJECTED, ORDER_STATUS_SUBMITTED, ORDER_TYPE_LIMIT, SUBMIT_OUTCOME_UNSPECIFIED,
};
use broker_client::{
    BrokerClient, CancelOrderRequest as UnifiedCancelOrderRequest, ClientConfig, Error, FtClient,
    FtOrderQuery, OrderRequest, SubmitOrderRequest,
};
use serde_json::{Value, json};
use wiremock::matchers::{body_json, header, method, path, query_param};
use wiremock::{Mock, MockServer, ResponseTemplate};

fn test_client(server: &MockServer) -> FtClient {
    FtClient::new(
        ClientConfig::ft_default()
            .base_url(server.uri())
            .token("ft-token"),
    )
}

fn sample_submit_request() -> SubmitOrderRequest {
    SubmitOrderRequest {
        client_order_id: "C20261217-001".to_owned(),
        symbol: broker_client::FtSymbol {
            market: MARKET_CN_SZSE.to_owned(),
            code: "000001".to_owned(),
        },
        side: ORDER_SIDE_BUY.to_owned(),
        price_e8: 1_050_000_000,
        quantity_e8: 10_000_000_000,
        order_type: ORDER_TYPE_LIMIT.to_owned(),
        attempt: 0,
        dry_run: true,
        parent_id: Some("P1".to_owned()),
        child_id: Some("C1".to_owned()),
        currency: CURRENCY_CNY.to_owned(),
    }
}

fn sample_submit_response(client_order_id: &str) -> Value {
    json!({
        "client_order_id": client_order_id,
        "replayed": false,
        "result": {
            "outcome": SUBMIT_OUTCOME_UNSPECIFIED,
            "status": "dry_run",
            "code": "0",
            "reason": "dry_run",
            "retryable": false,
            "http_status": 0,
            "message": "dry_run validated",
            "currency": CURRENCY_CNY
        },
        "ts_ms": 1765950000123_i64
    })
}

#[tokio::test]
async fn health_reads_contract_example_and_sends_bearer_token() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/v1/health"))
        .and(header("authorization", "Bearer ft-token"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "status": "ok",
            "service": "stock_broker_ft_server",
            "version": "0.4.0",
            "simulation_only": true,
            "read_only": true,
            "trading_mode": "dry_run",
            "halted": false,
            "future_field": 1
        })))
        .mount(&server)
        .await;

    let client = test_client(&server);
    let health = client.health().await.unwrap();
    assert_eq!(health.status, "ok");
    assert_eq!(health.service.as_deref(), Some("stock_broker_ft_server"));
    assert_eq!(health.version.as_deref(), Some("0.4.0"));
    assert_eq!(health.simulation_only, Some(true));
    assert_eq!(health.read_only, Some(true));
    assert_eq!(health.trading_mode.as_deref(), Some("dry_run"));
    assert_eq!(health.halted, Some(false));
    assert_eq!(health.extra["future_field"], 1);
    assert_eq!(server.received_requests().await.unwrap().len(), 1);
}

#[tokio::test]
async fn accounts_and_account_snapshot_use_expected_paths_and_query_encoding() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/v1/accounts"))
        .and(header("authorization", "Bearer ft-token"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "accounts": [{
                "account": "sim-a",
                "enabled": true,
                "masked_account_id": "****1234",
                "future_account_field": "kept"
            }],
            "future_top_field": true
        })))
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .and(path("/v1/account"))
        .and(query_param("account", "sim/a"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "cash_e8": 1234567890000_i64,
            "equity_e8": 1300000000000_i64,
            "as_of_date": 20261217,
            "source": "ACCOUNT_SOURCE_BROKER_MOCK",
            "currency": CURRENCY_CNY,
            "positions": [{
                "symbol": {"market": MARKET_CN_SZSE, "code": "000001"},
                "quantity_e8": 10000000000_i64,
                "available_e8": 10000000000_i64,
                "average_cost_e8": 1050000000_i64,
                "currency": CURRENCY_CNY
            }],
            "unknown_snapshot_field": 7
        })))
        .mount(&server)
        .await;

    let client = test_client(&server);
    let accounts = client.accounts().await.unwrap();
    assert_eq!(accounts.accounts.len(), 1);
    let account = &accounts.accounts[0];
    assert_eq!(account.account, "sim-a");
    assert_eq!(account.enabled, Some(true));
    assert_eq!(account.masked_account_id.as_deref(), Some("****1234"));
    assert_eq!(account.extra["future_account_field"], "kept");
    assert_eq!(accounts.extra["future_top_field"], true);

    let snapshot = client.account_for("sim/a").await.unwrap();
    assert_eq!(snapshot.cash_e8, 1_234_567_890_000);
    assert_eq!(snapshot.equity_e8, Some(1_300_000_000_000));
    assert_eq!(snapshot.as_of_date, 20261217);
    assert_eq!(
        snapshot.source.as_deref(),
        Some("ACCOUNT_SOURCE_BROKER_MOCK")
    );
    assert_eq!(snapshot.currency.as_deref(), Some(CURRENCY_CNY));
    assert_eq!(snapshot.positions.len(), 1);
    assert_eq!(snapshot.positions[0].symbol.market, MARKET_CN_SZSE);
    assert_eq!(snapshot.positions[0].symbol.code, "000001");
    assert_eq!(snapshot.positions[0].quantity_e8, 10_000_000_000);
    assert_eq!(snapshot.positions[0].available_e8, 10_000_000_000);
    assert_eq!(snapshot.positions[0].average_cost_e8, Some(1_050_000_000));
    assert_eq!(snapshot.extra["unknown_snapshot_field"], 7);
}

#[tokio::test]
async fn positions_for_parses_object_shape_and_bare_array() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/v1/positions"))
        .and(query_param("account", "sim-a"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "positions": [{
                "symbol": {"market": MARKET_CN_SSE, "code": "600000"},
                "quantity_e8": 5000000000_i64,
                "available_e8": 2000000000_i64,
                "average_cost_e8": 1000000000_i64,
                "currency": CURRENCY_CNY,
                "future_position_field": "kept"
            }]
        })))
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .and(path("/v1/positions"))
        .and(query_param("account", "sim-array"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!([{
            "symbol": {"market": MARKET_CN_SZSE, "code": "000001"},
            "quantity_e8": 100,
            "available_e8": 0
        }])))
        .mount(&server)
        .await;

    let client = test_client(&server);
    let positions = client.positions_for("sim-a").await.unwrap();
    assert_eq!(positions.len(), 1);
    assert_eq!(positions[0].symbol.code, "600000");
    assert_eq!(positions[0].quantity_e8, 5_000_000_000);
    assert_eq!(positions[0].available_e8, 2_000_000_000);
    assert_eq!(positions[0].average_cost_e8, Some(1_000_000_000));
    assert_eq!(positions[0].extra["future_position_field"], "kept");

    let array_positions = client.positions_for("sim-array").await.unwrap();
    assert_eq!(array_positions.len(), 1);
    assert_eq!(array_positions[0].symbol.market, MARKET_CN_SZSE);
    assert_eq!(array_positions[0].available_e8, 0);
}

#[tokio::test]
async fn list_orders_passes_date_window_and_parses_order_updates() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/v1/orders"))
        .and(query_param("account", "sim-a"))
        .and(query_param("start_date", "20261217"))
        .and(query_param("end_date", "20261217"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "orders": [{
                "parent_id": "P1",
                "child_id": "C1",
                "client_order_id": "C20261217-001",
                "status": ORDER_STATUS_REJECTED,
                "status_text": "6113",
                "filled_quantity_e8": 0,
                "filled_avg_price_e8": null,
                "fees": {"total_e8": 0, "currency": CURRENCY_CNY},
                "source": BROKER_FT_SIM,
                "ts_ms": 1765950014000_i64,
                "order_no": "12345",
                "message": "价格上涨买入涨停",
                "error": {
                    "code": "6113",
                    "message": "价格上涨买入涨停",
                    "error_class": "ERROR_CLASS_DEFINITE",
                    "retryable": false,
                    "ts_ms": 1765950014000_i64
                },
                "currency": CURRENCY_CNY,
                "future_order_field": "kept"
            }],
            "future_orders_field": 1
        })))
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .and(path("/v1/orders"))
        .and(query_param("account", "sim-b"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({"orders": []})))
        .mount(&server)
        .await;

    let client = test_client(&server);
    let query = FtOrderQuery::new("sim-a")
        .start_date("20261217")
        .end_date("20261217");
    let orders = client.list_orders(&query).await.unwrap();
    assert_eq!(orders.len(), 1);
    let order = &orders[0];
    assert_eq!(order.parent_id.as_deref(), Some("P1"));
    assert_eq!(order.child_id.as_deref(), Some("C1"));
    assert_eq!(order.client_order_id, "C20261217-001");
    assert_eq!(order.status, ORDER_STATUS_REJECTED);
    assert_eq!(order.status_text.as_deref(), Some("6113"));
    assert_eq!(order.filled_quantity_e8, 0);
    assert_eq!(order.filled_avg_price_e8, None);
    assert_eq!(order.fees.as_ref().unwrap().total_e8, Some(0));
    assert_eq!(order.source.as_deref(), Some(BROKER_FT_SIM));
    assert_eq!(order.ts_ms, 1_765_950_014_000);
    assert_eq!(order.error.as_ref().unwrap().code, "6113");
    assert_eq!(order.extra["future_order_field"], "kept");

    // Without a date window only `account` is sent.
    let no_window = client
        .list_orders(&FtOrderQuery::new("sim-b"))
        .await
        .unwrap();
    assert!(no_window.is_empty());
    let requests = server.received_requests().await.unwrap();
    let last_query = requests.last().unwrap().url.query().unwrap_or_default();
    assert_eq!(last_query, "account=sim-b");
}

#[tokio::test]
async fn get_order_url_encodes_client_order_id_and_sends_account() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/v1/orders/C%2F1"))
        .and(query_param("account", "sim-a"))
        .and(header("authorization", "Bearer ft-token"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "client_order_id": "C/1",
            "status": ORDER_STATUS_SUBMITTED,
            "status_text": "6109",
            "filled_quantity_e8": 0,
            "filled_avg_price_e8": null,
            "order_no": "12345",
            "http_status": 200,
            "code": "0",
            "message": "",
            "ts_ms": 1765950000000_i64,
            "currency": CURRENCY_CNY
        })))
        .mount(&server)
        .await;

    let client = test_client(&server);
    let order = client.get_order("sim-a", "C/1").await.unwrap();
    assert_eq!(order.client_order_id, "C/1");
    assert_eq!(order.status, ORDER_STATUS_SUBMITTED);
    assert_eq!(order.status_text.as_deref(), Some("6109"));
    assert_eq!(order.filled_quantity_e8, Some(0));
    assert_eq!(order.filled_avg_price_e8, None);
    assert_eq!(order.order_no.as_deref(), Some("12345"));
    assert_eq!(order.http_status, Some(200));
    assert_eq!(order.code.as_deref(), Some("0"));
    assert_eq!(order.ts_ms, Some(1_765_950_000_000));
    assert_eq!(order.currency.as_deref(), Some(CURRENCY_CNY));
}

#[tokio::test]
async fn submit_real_write_is_blocked_without_any_request() {
    let server = MockServer::start().await;
    let client = test_client(&server).with_default_account("sim-a");
    assert!(!client.can_write());

    let mut request = sample_submit_request();
    request.dry_run = false;
    let error = client.submit_order(None, &request).await.unwrap_err();
    assert!(
        matches!(error, Error::InvalidRequest(_)),
        "expected InvalidRequest write gate error, got {error:?}"
    );
    assert!(
        server.received_requests().await.unwrap().is_empty(),
        "write gate must reject before sending any HTTP request"
    );
}

#[tokio::test]
async fn submit_dry_run_is_allowed_and_matches_contract_body() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/v1/orders"))
        .and(query_param("account", "sim-a"))
        .and(header("authorization", "Bearer ft-token"))
        .and(body_json(json!({
            "client_order_id": "C20261217-001",
            "symbol": {"market": "MARKET_CN_SZSE", "code": "000001"},
            "side": "ORDER_SIDE_BUY",
            "price_e8": 1050000000_i64,
            "quantity_e8": 10000000000_i64,
            "order_type": "ORDER_TYPE_LIMIT",
            "attempt": 0,
            "dry_run": true,
            "parent_id": "P1",
            "child_id": "C1",
            "currency": "CURRENCY_CNY"
        })))
        .respond_with(
            ResponseTemplate::new(200).set_body_json(sample_submit_response("C20261217-001")),
        )
        .mount(&server)
        .await;

    let client = test_client(&server);
    let response = client
        .submit_order(Some("sim-a"), &sample_submit_request())
        .await
        .unwrap();
    assert_eq!(response.client_order_id, "C20261217-001");
    assert!(!response.replayed);
    assert_eq!(response.result.outcome, SUBMIT_OUTCOME_UNSPECIFIED);
    assert_eq!(response.result.status, "dry_run");
    assert_eq!(response.result.code, "0");
    assert_eq!(response.result.reason, "dry_run");
    assert!(!response.result.retryable);
    assert_eq!(response.result.http_status, 0);
    assert_eq!(response.result.message, "dry_run validated");
    assert_eq!(response.ts_ms, Some(1_765_950_000_123));

    let requests = server.received_requests().await.unwrap();
    assert_eq!(requests.len(), 1);
    let body = String::from_utf8(requests[0].body.clone()).unwrap();
    assert!(!body.contains("schema_version"));
    assert!(!body.contains('.'));
    assert!(!body.contains("mock"));
}

#[tokio::test]
async fn submit_limit_dry_run_constructor_uses_default_account_and_omits_optional_ids() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/v1/orders"))
        .and(query_param("account", "sim-a"))
        .and(body_json(json!({
            "client_order_id": "C2",
            "symbol": {"market": "MARKET_CN_SSE", "code": "600000"},
            "side": "ORDER_SIDE_SELL",
            "price_e8": 1000000000_i64,
            "quantity_e8": 500000000_i64,
            "order_type": "ORDER_TYPE_LIMIT",
            "attempt": 0,
            "dry_run": true,
            "currency": "CURRENCY_CNY"
        })))
        .respond_with(ResponseTemplate::new(200).set_body_json(sample_submit_response("C2")))
        .mount(&server)
        .await;

    let client = test_client(&server).with_default_account("sim-a");
    let request = SubmitOrderRequest::limit_dry_run(
        "C2",
        broker_client::FtSymbol {
            market: MARKET_CN_SSE.to_owned(),
            code: "600000".to_owned(),
        },
        ORDER_SIDE_SELL,
        1_000_000_000,
        500_000_000,
    );
    let response = client.submit_order(None, &request).await.unwrap();
    assert_eq!(response.client_order_id, "C2");
    assert!(!response.replayed);
}

#[tokio::test]
async fn submit_with_allow_writes_posts_real_order_and_parses_response() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/v1/orders"))
        .and(query_param("account", "sim-a"))
        .and(body_json(json!({
            "client_order_id": "C20261217-001",
            "symbol": {"market": "MARKET_CN_SZSE", "code": "000001"},
            "side": "ORDER_SIDE_BUY",
            "price_e8": 1050000000_i64,
            "quantity_e8": 10000000000_i64,
            "order_type": "ORDER_TYPE_LIMIT",
            "attempt": 0,
            "dry_run": false,
            "parent_id": "P1",
            "child_id": "C1",
            "currency": "CURRENCY_CNY"
        })))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "client_order_id": "C20261217-001",
            "replayed": false,
            "result": {
                "outcome": "SUBMIT_OUTCOME_ACCEPTED",
                "status": ORDER_STATUS_SUBMITTED,
                "code": "0",
                "reason": "accepted",
                "retryable": true,
                "retry_after_ms": 100,
                "http_status": 200,
                "fill_price_e8": 1050000000_i64,
                "filled_quantity_e8": 10000000000_i64,
                "order_no": "12345",
                "message": "accepted",
                "currency": CURRENCY_CNY,
                "future_result_field": "kept"
            },
            "ts_ms": 1765950000456_i64
        })))
        .mount(&server)
        .await;

    let client = test_client(&server)
        .with_allow_writes(true)
        .with_default_account("sim-a");
    assert!(client.can_write());
    let mut request = sample_submit_request();
    request.dry_run = false;
    let response = client.submit_order(None, &request).await.unwrap();
    assert_eq!(response.client_order_id, "C20261217-001");
    assert!(!response.replayed);
    assert_eq!(response.result.outcome, "SUBMIT_OUTCOME_ACCEPTED");
    assert_eq!(response.result.status, ORDER_STATUS_SUBMITTED);
    assert_eq!(response.result.code, "0");
    assert_eq!(response.result.reason, "accepted");
    assert!(response.result.retryable);
    assert_eq!(response.result.retry_after_ms, Some(100));
    assert_eq!(response.result.http_status, 200);
    assert_eq!(response.result.fill_price_e8, Some(1_050_000_000));
    assert_eq!(response.result.filled_quantity_e8, Some(10_000_000_000));
    assert_eq!(response.result.order_no.as_deref(), Some("12345"));
    assert_eq!(response.result.message, "accepted");
    assert_eq!(response.result.extra["future_result_field"], "kept");
    assert_eq!(response.ts_ms, Some(1_765_950_000_456));
}

#[tokio::test]
async fn cancel_is_gated_unless_writes_are_enabled() {
    let server = MockServer::start().await;
    let client = test_client(&server).with_default_account("sim-a");
    let error = client
        .cancel_order(
            None,
            "C1",
            &broker_client::client::ft::CancelOrderRequest::default(),
        )
        .await
        .unwrap_err();
    assert!(
        matches!(error, Error::InvalidRequest(_)),
        "expected InvalidRequest cancel gate error, got {error:?}"
    );
    assert!(
        server.received_requests().await.unwrap().is_empty(),
        "cancel gate must reject before sending any HTTP request"
    );

    let error = client
        .with_allow_writes(true)
        .with_default_account("sim-a")
        .cancel_order(
            None,
            "C1",
            &broker_client::client::ft::CancelOrderRequest::default(),
        )
        .await
        .unwrap_err();
    // No mock is mounted, so the request reaches the server and fails as HTTP.
    assert!(
        matches!(error, Error::Http { status: 404, .. }),
        "expected request to reach wiremock once gate is open, got {error:?}"
    );
}

#[tokio::test]
async fn cancel_with_allow_writes_posts_request_and_parses_response() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/v1/orders/C1/cancel"))
        .and(query_param("account", "sim-a"))
        .and(body_json(json!({"attempt": 0, "reason": "user"})))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "client_order_id": "C1",
            "accepted": true,
            "status": ORDER_STATUS_SUBMITTED,
            "status_text": "6111",
            "http_status": 200,
            "code": "0",
            "message": "",
            "ts_ms": 1765950000456_i64
        })))
        .mount(&server)
        .await;

    let client = test_client(&server)
        .with_allow_writes(true)
        .with_default_account("sim-a");
    let request = broker_client::client::ft::CancelOrderRequest {
        attempt: Some(0),
        reason: Some("user".to_owned()),
    };
    let response = client.cancel_order(None, "C1", &request).await.unwrap();
    assert_eq!(response.client_order_id, "C1");
    assert!(response.accepted);
    assert_eq!(response.status, ORDER_STATUS_SUBMITTED);
    assert_eq!(response.status_text.as_deref(), Some("6111"));
    assert_eq!(response.http_status, Some(200));
    assert_eq!(response.code.as_deref(), Some("0"));
    assert_eq!(response.message.as_deref(), Some(""));
    assert_eq!(response.ts_ms, Some(1_765_950_000_456));
}

#[tokio::test]
async fn error_bodies_map_to_api_errors_and_non_json_stays_http() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/v1/health"))
        .respond_with(ResponseTemplate::new(401).set_body_json(json!({
            "error": {"code": "auth_error", "message": "bad token"}
        })))
        .mount(&server)
        .await;
    let client = FtClient::new(ClientConfig::new(server.uri()).token("ft-token").retry(0));
    let error = client.health().await.unwrap_err();
    assert!(
        matches!(
            error,
            Error::Api {
                ref code,
                ref message,
                ref detail,
                status,
            } if code == "auth_error"
                && message == "bad token"
                && detail == &Value::Null
                && status == Some(401)
        ),
        "expected Error::Api auth_error, got {error:?}"
    );

    let conflict_server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/v1/orders"))
        .and(query_param("account", "sim-a"))
        .respond_with(ResponseTemplate::new(409).set_body_json(json!({
            "error": {
                "code": "idempotency_conflict",
                "message": "payload differs",
                "detail": {"attempt": 0}
            }
        })))
        .mount(&conflict_server)
        .await;
    let client = test_client(&conflict_server)
        .with_allow_writes(true)
        .with_default_account("sim-a");
    let mut request = sample_submit_request();
    request.dry_run = false;
    let error = client.submit_order(None, &request).await.unwrap_err();
    assert!(
        matches!(
            error,
            Error::Api {
                ref code,
                ref message,
                ref detail,
                status,
            } if code == "idempotency_conflict"
                && message == "payload differs"
                && detail == &json!({"attempt": 0})
                && status == Some(409)
        ),
        "expected Error::Api idempotency_conflict, got {error:?}"
    );

    let broken_server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/v1/health"))
        .respond_with(ResponseTemplate::new(500).set_body_string("internal boom"))
        .mount(&broken_server)
        .await;
    let client = FtClient::new(
        ClientConfig::new(broken_server.uri())
            .token("ft-token")
            .retry(0),
    );
    let error = client.health().await.unwrap_err();
    assert!(
        matches!(
            error,
            Error::Http { status: 500, ref body } if body == "internal boom"
        ),
        "expected Error::Http for non-JSON 500, got {error:?}"
    );
}

#[tokio::test]
async fn unified_trait_object_reads_and_rejects_unapproved_writes() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/v1/health"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "status": "ok",
            "service": "stock_broker_ft_server",
            "version": "0.4.0",
            "simulation_only": true,
            "read_only": true,
            "trading_mode": "dry_run",
            "halted": false
        })))
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .and(path("/v1/account"))
        .and(query_param("account", "sim-a"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "cash_e8": 1000000000000_i64,
            "equity_e8": 1300000000000_i64,
            "as_of_date": 20261217,
            "source": "ACCOUNT_SOURCE_BROKER_MOCK",
            "currency": CURRENCY_CNY,
            "positions": []
        })))
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .and(path("/v1/positions"))
        .and(query_param("account", "sim-a"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "positions": [{
                "symbol": {"market": MARKET_CN_SZSE, "code": "000001"},
                "quantity_e8": 10000000000_i64,
                "available_e8": 10000000000_i64,
                "average_cost_e8": 1050000000_i64,
                "currency": CURRENCY_CNY
            }]
        })))
        .mount(&server)
        .await;

    let client: Box<dyn BrokerClient> =
        Box::new(test_client(&server).with_default_account("sim-a"));

    let health = client.health().await.unwrap();
    assert_eq!(health.status.as_deref(), Some("ok"));
    assert_eq!(health.version.as_deref(), Some("0.4.0"));
    assert_eq!(health.extra["simulation_only"], true);

    let account = client.account().await.unwrap();
    assert_eq!(account.account.as_deref(), Some("sim-a"));
    assert_eq!(account.currency.as_deref(), Some(CURRENCY_CNY));
    assert_eq!(account.cash, Some(10_000.0));
    assert_eq!(account.total_asset, Some(13_000.0));
    assert_eq!(account.extra["as_of_date"], 20261217);
    assert_eq!(account.extra["source"], "ACCOUNT_SOURCE_BROKER_MOCK");

    let positions = client.positions().await.unwrap();
    assert_eq!(positions.len(), 1);
    assert_eq!(positions[0].symbol.as_deref(), Some("000001"));
    assert_eq!(positions[0].quantity, Some(100.0));
    assert_eq!(positions[0].available_quantity, Some(100.0));
    assert_eq!(positions[0].cost_price, Some(10.5));
    assert_eq!(positions[0].extra["market"], MARKET_CN_SZSE);

    let requests_before = server.received_requests().await.unwrap().len();
    let order = OrderRequest {
        client_order_id: "U1".to_owned(),
        stk_code: "000001".to_owned(),
        symbol: Some("000001".to_owned()),
        side: Some("buy".to_owned()),
        price: Some(10.5),
        quantity: Some(100),
        dry_run: Some(false),
        ..Default::default()
    };
    let error = client.submit_order(&order).await.unwrap_err();
    assert!(
        matches!(error, Error::InvalidRequest(_)),
        "expected unified submit write gate error, got {error:?}"
    );
    assert_eq!(
        server.received_requests().await.unwrap().len(),
        requests_before,
        "unapproved unified write must not reach the server"
    );
}

#[tokio::test]
async fn unified_trait_requires_default_account_and_maps_dry_run_submit() {
    let server = MockServer::start().await;
    let client: Box<dyn BrokerClient> = Box::new(test_client(&server));
    for error in [
        client.account().await.unwrap_err(),
        client.positions().await.unwrap_err(),
    ] {
        assert!(
            matches!(error, Error::InvalidRequest(ref message) if message == "default account is not set"),
            "expected default account error, got {error:?}"
        );
    }
    assert!(server.received_requests().await.unwrap().is_empty());

    let submit_server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/v1/orders"))
        .and(query_param("account", "sim-a"))
        .and(body_json(json!({
            "client_order_id": "U1",
            "symbol": {"market": MARKET_CN_SZSE, "code": "000001"},
            "side": ORDER_SIDE_BUY,
            "price_e8": 1050000000_i64,
            "quantity_e8": 10000000000_i64,
            "order_type": "ORDER_TYPE_LIMIT",
            "attempt": 0,
            "dry_run": true,
            "currency": CURRENCY_CNY
        })))
        .respond_with(ResponseTemplate::new(200).set_body_json(sample_submit_response("U1")))
        .mount(&submit_server)
        .await;
    let client: Box<dyn BrokerClient> =
        Box::new(test_client(&submit_server).with_default_account("sim-a"));
    let order = OrderRequest {
        client_order_id: "U1".to_owned(),
        stk_code: "000001".to_owned(),
        symbol: Some("000001".to_owned()),
        side: Some("buy".to_owned()),
        price: Some(10.5),
        quantity: Some(100),
        ..Default::default()
    };
    let status = client.submit_order(&order).await.unwrap();
    assert_eq!(status.client_order_id.as_deref(), Some("U1"));
    assert_eq!(status.status.as_deref(), Some("dry_run"));
    assert_eq!(status.account.as_deref(), Some("sim-a"));
    assert_eq!(status.dry_run, Some(true));
    assert_eq!(status.message.as_deref(), Some("dry_run validated"));
    assert_eq!(status.extra["replayed"], false);
    assert_eq!(status.extra["outcome"], SUBMIT_OUTCOME_UNSPECIFIED);
}

#[tokio::test]
async fn unified_trait_get_order_and_cancel_map_responses() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/v1/orders/C1"))
        .and(query_param("account", "sim-a"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "client_order_id": "C1",
            "status": ORDER_STATUS_SUBMITTED,
            "status_text": "6109",
            "filled_quantity_e8": 0,
            "filled_avg_price_e8": null,
            "order_no": "12345",
            "http_status": 200,
            "code": "0",
            "message": "",
            "ts_ms": 1765950000000_i64,
            "currency": CURRENCY_CNY
        })))
        .mount(&server)
        .await;
    Mock::given(method("POST"))
        .and(path("/v1/orders/C1/cancel"))
        .and(query_param("account", "sim-a"))
        .and(body_json(json!({"reason": "user"})))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "client_order_id": "C1",
            "accepted": true,
            "status": ORDER_STATUS_SUBMITTED,
            "status_text": "6111",
            "http_status": 200,
            "code": "0",
            "message": "",
            "ts_ms": 1765950000456_i64
        })))
        .mount(&server)
        .await;

    let reader: Box<dyn BrokerClient> =
        Box::new(test_client(&server).with_default_account("sim-a"));
    let order = reader.get_order("C1").await.unwrap();
    assert_eq!(order.client_order_id.as_deref(), Some("C1"));
    assert_eq!(order.status.as_deref(), Some(ORDER_STATUS_SUBMITTED));
    assert_eq!(order.order_no.as_deref(), Some("12345"));
    assert_eq!(order.filled_quantity, Some(0.0));
    assert_eq!(order.fill_price, None);
    assert_eq!(order.extra["status_text"], "6109");

    let error = reader
        .cancel_order(&UnifiedCancelOrderRequest::new("C1").reason("user"))
        .await
        .unwrap_err();
    assert!(matches!(error, Error::InvalidRequest(_)));

    let writer: Box<dyn BrokerClient> = Box::new(
        test_client(&server)
            .with_allow_writes(true)
            .with_default_account("sim-a"),
    );
    let cancelled = writer
        .cancel_order(&UnifiedCancelOrderRequest::new("C1").reason("user"))
        .await
        .unwrap();
    assert_eq!(cancelled.client_order_id.as_deref(), Some("C1"));
    assert_eq!(cancelled.status.as_deref(), Some(ORDER_STATUS_SUBMITTED));
    assert_eq!(cancelled.account.as_deref(), Some("sim-a"));
    assert_eq!(cancelled.extra["accepted"], true);
}
