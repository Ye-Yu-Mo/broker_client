//! Integration tests for the unified `BrokerClient` trait.

use broker_client::{
    AClient, BrokerClient, CancelOrderRequest, ClientConfig, MockAccountInitRequest,
    MockPositionInit, OrderAction, OrderRequest, TwClient,
};
use serde_json::json;
use wiremock::matchers::{body_json, method, path, query_param};
use wiremock::{Mock, MockServer, ResponseTemplate};

fn a_client(server: &MockServer) -> AClient {
    AClient::new(ClientConfig::new(server.uri()))
        .with_live_writes(true)
        .with_live_approval("test-approval")
}

fn tw_client(server: &MockServer) -> TwClient {
    TwClient::new(ClientConfig::new(server.uri()))
        .with_live_writes(true)
        .with_live_approval("test-approval")
}

fn unified_new_order() -> OrderRequest {
    OrderRequest {
        client_order_id: "C1".to_owned(),
        action: OrderAction::New,
        account: "S1".to_owned(),
        stk_code: "2330".to_owned(),
        symbol: Some("2330".to_owned()),
        side: Some("B".to_owned()),
        price: Some(500.0),
        quantity: Some(10),
        time_in_force: Some("ROD".to_owned()),
        price_flag: Some("LIMIT".to_owned()),
        ..Default::default()
    }
}

fn unified_cancel() -> CancelOrderRequest {
    CancelOrderRequest::tw("C1", "S1", "H1", "2026/08/28", "2330", "B")
}

async fn run_unified_flow(client: &dyn BrokerClient) {
    let health = client.health().await.unwrap();
    assert!(health.status.is_some());

    let account = client.account().await.unwrap();
    assert!(account.account.is_some());

    let positions = client.positions().await.unwrap();
    assert!(!positions.is_empty());
    assert!(positions[0].symbol.is_some() || positions[0].stk_code.is_some());

    let submitted = client.submit_order(&unified_new_order()).await.unwrap();
    assert_eq!(submitted.client_order_id.as_deref(), Some("C1"));

    let fetched = client.get_order("C1").await.unwrap();
    assert_eq!(fetched.client_order_id.as_deref(), Some("C1"));

    let cancelled = client.cancel_order(&unified_cancel()).await.unwrap();
    assert_eq!(cancelled.client_order_id.as_deref(), Some("C1"));
}

fn unified_mock_init() -> MockAccountInitRequest {
    MockAccountInitRequest {
        account: Some("MOCK-TEST".to_owned()),
        cash: 100_000.0,
        positions: vec![MockPositionInit {
            code: "2330".to_owned(),
            quantity: 10.0,
            available_quantity: Some(10.0),
            average_cost: Some(500.0),
        }],
        reset: Some(false),
    }
}

async fn run_unified_mock_flow(client: &dyn BrokerClient, order: OrderRequest) {
    let initialized = client
        .init_mock_account(&unified_mock_init())
        .await
        .unwrap();
    assert_eq!(initialized.cash, 100_000.0);
    assert_eq!(initialized.positions[0].code, "2330");
    assert_eq!(initialized.positions[0].quantity, 10.0);

    let queried = client.mock_account().await.unwrap();
    assert_eq!(queried.cash, 100_000.0);
    assert_eq!(queried.positions[0].average_cost, Some(500.0));

    let submitted = client.submit_order(&order).await.unwrap();
    assert_eq!(submitted.client_order_id.as_deref(), Some("M1"));
    assert_eq!(submitted.mock, Some(true));

    let fetched = client.get_order("M1").await.unwrap();
    assert_eq!(fetched.client_order_id.as_deref(), Some("M1"));
    assert_eq!(fetched.mock, Some(true));
}

#[tokio::test]
async fn a_client_implements_unified_trait_flow() {
    let server = MockServer::start().await;

    Mock::given(method("GET"))
        .and(path("/v1/health"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "status": "ok",
            "ths_online": true
        })))
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .and(path("/v1/account"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "account": "A1",
            "total_asset": 1000.0
        })))
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .and(path("/v1/positions"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!([{
            "symbol": "512100",
            "name": "沪深300ETF",
            "quantity": 100
        }])))
        .mount(&server)
        .await;
    Mock::given(method("POST"))
        .and(path("/v1/orders"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "client_order_id": "C1",
            "symbol": "2330",
            "status": "SUBMITTED"
        })))
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .and(path("/v1/orders/C1"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "client_order_id": "C1",
            "symbol": "2330",
            "status": "SUBMITTED"
        })))
        .mount(&server)
        .await;
    Mock::given(method("POST"))
        .and(path("/v1/orders/C1/cancel"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "client_order_id": "C1",
            "symbol": "2330",
            "status": "CANCELLED"
        })))
        .mount(&server)
        .await;

    let client: Box<dyn BrokerClient> = Box::new(a_client(&server));
    run_unified_flow(client.as_ref()).await;
}

#[tokio::test]
async fn tw_client_implements_unified_trait_flow() {
    let server = MockServer::start().await;

    Mock::given(method("GET"))
        .and(path("/health"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "status": "ok",
            "adapter_ready": true,
            "login_status": true,
            "event_queue_size": 0,
            "audit_enabled": true,
            "version": "1.0",
            "environment": "test",
            "panic": false,
            "circuit_breaker_open": false
        })))
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .and(path("/api/v1/account/balance"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "code": 0,
            "message": "ok",
            "data": {
                "account": "S1",
                "total_balance": 1000.0,
                "available_balance": 800.0
            }
        })))
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .and(path("/api/v1/positions"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "code": 0,
            "message": "ok",
            "data": [{"account": "S1", "stk_code": "2330", "quantity": 10}]
        })))
        .mount(&server)
        .await;
    Mock::given(method("POST"))
        .and(path("/api/v1/orders/stock"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "code": 0,
            "message": "ok",
            "data": {"client_order_id": "C1", "status": "SUBMITTED"}
        })))
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .and(path("/api/v1/orders/C1"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "code": 0,
            "message": "ok",
            "data": {
                "client_order_id": "C1",
                "stk_code": "2330",
                "status": "SUBMITTED"
            }
        })))
        .mount(&server)
        .await;
    // Both new order and cancel hit the same TW endpoint; the matcher above is
    // enough for both calls in this integration test.

    let client: Box<dyn BrokerClient> = Box::new(tw_client(&server));
    run_unified_flow(client.as_ref()).await;
}

#[tokio::test]
async fn a_client_runs_the_unified_mock_flow() {
    let server = MockServer::start().await;

    Mock::given(method("POST"))
        .and(path("/v1/mock/init_account"))
        .and(body_json(json!({
            "account": "MOCK-TEST",
            "cash": 100000.0,
            "positions": [{
                "symbol": "2330",
                "quantity": 10.0,
                "available_quantity": 10.0,
                "average_cost": 500.0
            }],
            "reset": false
        })))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "cash": 100000.0,
            "positions": [{
                "symbol": "2330",
                "quantity": 10.0,
                "available_quantity": 10.0,
                "average_cost": 500.0
            }],
            "created_at_ms": 1,
            "updated_at_ms": 1
        })))
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .and(path("/v1/mock/account"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "cash": 100000.0,
            "positions": [{
                "symbol": "2330",
                "quantity": 10.0,
                "available_quantity": 10.0,
                "average_cost": 500.0
            }],
            "created_at_ms": 1,
            "updated_at_ms": 2
        })))
        .mount(&server)
        .await;
    Mock::given(method("POST"))
        .and(path("/v1/orders"))
        .and(body_json(json!({
            "client_order_id": "M1",
            "symbol": "2330",
            "side": "buy",
            "price": 500.0,
            "quantity": 1,
            "dry_run": false,
            "mock": true
        })))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "client_order_id": "M1",
            "status": "Filled",
            "symbol": "2330",
            "mock": true,
            "filled_quantity": 1.0,
            "fill_price": 501.0,
            "filled_at_ms": 3
        })))
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .and(path("/v1/orders/M1"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "client_order_id": "M1",
            "status": "Filled",
            "symbol": "2330",
            "mock": true
        })))
        .mount(&server)
        .await;

    let client: Box<dyn BrokerClient> = Box::new(a_client(&server));
    let order = OrderRequest::a_new("M1", "2330", "buy", 500.0, 1, false).with_mock(true);
    run_unified_mock_flow(client.as_ref(), order).await;
}

#[tokio::test]
async fn tw_client_runs_the_unified_mock_flow() {
    let server = MockServer::start().await;

    Mock::given(method("POST"))
        .and(path("/api/v1/mock/accounts/init"))
        .and(body_json(json!({
            "account": "MOCK-TEST",
            "cash": 100000.0,
            "positions": [{
                "stk_code": "2330",
                "quantity": 10,
                "avg_price": 500.0
            }]
        })))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "code": 0,
            "message": "ok",
            "data": {
                "account": "MOCK-TEST",
                "cash": 100000.0,
                "positions": {"2330": {"quantity": 10, "avg_price": 500.0}},
                "active": true,
                "created_at": "2026-09-14T00:00:00+00:00",
                "updated_at": "2026-09-14T00:00:00+00:00"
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
                "positions": {"2330": {"quantity": 10, "avg_price": 500.0}},
                "active": true,
                "created_at": "2026-09-14T00:00:00+00:00",
                "updated_at": "2026-09-14T00:00:01+00:00"
            }
        })))
        .mount(&server)
        .await;
    Mock::given(method("POST"))
        .and(path("/api/v1/orders/stock"))
        .and(body_json(json!({
            "client_order_id": "M1",
            "action": "new",
            "account": "MOCK-TEST",
            "stk_code": "2330",
            "side": "B",
            "price": 500.0,
            "quantity": 1,
            "time_in_force": "ROD",
            "price_flag": "LIMIT",
            "mock": true
        })))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "code": 0,
            "message": "ok",
            "data": {"client_order_id": "M1", "status": "FILLED", "mock": true}
        })))
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .and(path("/api/v1/orders/M1"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "code": 0,
            "message": "ok",
            "data": {
                "client_order_id": "M1",
                "account": "MOCK-TEST",
                "stk_code": "2330",
                "status": "FILLED",
                "mock": true
            }
        })))
        .mount(&server)
        .await;

    let client: Box<dyn BrokerClient> = Box::new(tw_client(&server));
    let order =
        OrderRequest::new("M1", "MOCK-TEST", "2330", "B", 500.0, 1, "ROD", "LIMIT").with_mock(true);
    run_unified_mock_flow(client.as_ref(), order).await;
}

#[tokio::test]
async fn a_mock_init_without_account_omits_the_field() {
    let server = MockServer::start().await;

    // The strict `body_json` matcher fails on any extra key, so this asserts
    // that `account: None` keeps the 0.4.1 request body byte-for-byte.
    Mock::given(method("POST"))
        .and(path("/v1/mock/init_account"))
        .and(body_json(json!({
            "cash": 1000.0,
            "positions": [],
            "reset": false
        })))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "cash": 1000.0,
            "positions": [],
            "created_at_ms": 1,
            "updated_at_ms": 1
        })))
        .mount(&server)
        .await;

    let client: Box<dyn BrokerClient> = Box::new(a_client(&server));
    let request = MockAccountInitRequest {
        account: None,
        cash: 1000.0,
        positions: Vec::new(),
        reset: Some(false),
    };
    let initialized = client.init_mock_account(&request).await.unwrap();
    assert_eq!(initialized.cash, 1000.0);
}

#[tokio::test]
async fn a_trait_mock_account_for_reads_a_named_book() {
    let server = MockServer::start().await;

    Mock::given(method("GET"))
        .and(path("/v1/mock/account"))
        .and(query_param("account", "MOCK-TEST"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "cash": 5000.0,
            "positions": [],
            "created_at_ms": 1,
            "updated_at_ms": 2
        })))
        .mount(&server)
        .await;

    let client: Box<dyn BrokerClient> = Box::new(a_client(&server));
    let account = client.mock_account_for("MOCK-TEST").await.unwrap();
    assert_eq!(account.cash, 5000.0);
}

#[tokio::test]
async fn a_mock_order_account_reaches_the_unified_view() {
    let server = MockServer::start().await;

    for (matcher_method, matcher_path) in [("POST", "/v1/orders"), ("GET", "/v1/orders/M1")] {
        Mock::given(method(matcher_method))
            .and(path(matcher_path))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!({
                "client_order_id": "M1",
                "status": "Filled",
                "symbol": "2330",
                "mock": true,
                "account": "factor_maker",
                "filled_quantity": 1.0,
                "fill_price": 500.0
            })))
            .mount(&server)
            .await;
    }

    let client: Box<dyn BrokerClient> = Box::new(a_client(&server));
    let order = OrderRequest::a_new("M1", "2330", "buy", 500.0, 1, false).with_mock(true);

    let submitted = client.submit_order(&order).await.unwrap();
    assert_eq!(submitted.account.as_deref(), Some("factor_maker"));

    let fetched = client.get_order("M1").await.unwrap();
    assert_eq!(fetched.account.as_deref(), Some("factor_maker"));
}

#[tokio::test]
async fn tw_trait_mock_account_for_reads_a_named_book() {
    let server = MockServer::start().await;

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
                "created_at": "2026-09-14T00:00:00+00:00",
                "updated_at": "2026-09-14T00:00:01+00:00"
            }
        })))
        .mount(&server)
        .await;

    let client: Box<dyn BrokerClient> = Box::new(tw_client(&server));
    let account = client.mock_account_for("MOCK-TEST").await.unwrap();
    assert_eq!(account.account.as_deref(), Some("MOCK-TEST"));
    assert_eq!(account.cash, 100000.0);
}

#[tokio::test]
async fn a_account_maps_real_server_json_to_unified_fields() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/v1/account"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "total_asset": 12345.67,
            "total_market_value": 8000.0,
            "cash_balance": 4345.67,
            "withdrawable": 4000.0,
            "available": 4200.0,
            "frozen": 145.67,
            "total_pnl": 123.45,
            "day_pnl": -6.78,
            "raw": {"总资产": "12345.67"}
        })))
        .mount(&server)
        .await;

    let client: Box<dyn BrokerClient> = Box::new(a_client(&server));
    let account = client.account().await.unwrap();
    assert_eq!(account.total_asset, Some(12345.67));
    assert_eq!(account.market_value, Some(8000.0));
    assert_eq!(account.cash, Some(4345.67));
    assert_eq!(account.withdrawable, Some(4000.0));
    assert_eq!(account.available, Some(4200.0));
    assert_eq!(account.frozen, Some(145.67));
    assert_eq!(account.total_pnl, Some(123.45));
    assert_eq!(account.day_pnl, Some(-6.78));
}

#[tokio::test]
async fn a_positions_map_real_server_json_to_unified_fields() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/v1/positions"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!([{
            "symbol": "512100",
            "name": "沪深300ETF",
            "total": 1000.0,
            "available": 900.0,
            "cost": 3.25,
            "current_price": 3.30,
            "market_value": 3300.0,
            "today_qty": 100.0,
            "yesterday_qty": 900.0,
            "raw": ["证券代码", "512100"]
        }])))
        .mount(&server)
        .await;

    let client: Box<dyn BrokerClient> = Box::new(a_client(&server));
    let positions = client.positions().await.unwrap();
    assert_eq!(positions.len(), 1);
    let position = &positions[0];
    assert_eq!(position.quantity, Some(1000.0));
    assert_eq!(position.available_quantity, Some(900.0));
    assert_eq!(position.cost_price, Some(3.25));
    assert_eq!(position.last_price, Some(3.30));
    // `market_price` must fall back to the aliased `last_price`.
    assert_eq!(position.market_price, Some(3.30));
    assert_eq!(position.market_value, Some(3300.0));
}

#[tokio::test]
async fn a_order_record_maps_contract_id_and_keeps_times_in_extra() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/v1/orders/C1"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "client_order_id": "C1",
            "status": "Filled",
            "symbol": "600000",
            "side": "buy",
            "price": 10.0,
            "quantity": 100.0,
            "dry_run": false,
            "mock": true,
            "account": "factor_maker",
            "contract_id": "586406",
            "fill_price": 10.0,
            "filled_quantity": 100.0,
            "filled_at_ms": 1787910698040_u64,
            "created_at_ms": 1787910698040_u64,
            "updated_at_ms": 1787910698041_u64,
            "trading_day": "2026-12-10",
            "message": "委托已挂单，合同编号 586406"
        })))
        .mount(&server)
        .await;

    let client: Box<dyn BrokerClient> = Box::new(a_client(&server));
    let order = client.get_order("C1").await.unwrap();
    assert_eq!(order.order_no.as_deref(), Some("586406"));
    assert_eq!(order.account.as_deref(), Some("factor_maker"));
    assert_eq!(order.status.as_deref(), Some("Filled"));
    // The unified view stays lossless: typed A fields without a unified slot
    // are folded back into `extra`.
    assert_eq!(order.extra["created_at_ms"], 1787910698040_u64);
    assert_eq!(order.extra["updated_at_ms"], 1787910698041_u64);
    assert_eq!(order.extra["trading_day"], "2026-12-10");
}

#[tokio::test]
async fn a_pnl_maps_day_pnl_to_today_pnl() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/v1/pnl"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "day_pnl": -12.5,
            "total_pnl": 99.5
        })))
        .mount(&server)
        .await;

    let pnl = a_client(&server).pnl().await.unwrap();
    assert_eq!(pnl.data.today_pnl, Some(-12.5));
    assert_eq!(pnl.data.total_pnl, Some(99.5));
}

#[tokio::test]
async fn a_cached_response_exposes_stale() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/v1/positions"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "data": [],
            "from_cache": true,
            "stale": true,
            "cached_at": "2026-12-10T01:02:03Z"
        })))
        .mount(&server)
        .await;

    let cached = a_client(&server).positions().await.unwrap();
    assert!(cached.from_cache);
    assert_eq!(cached.stale, Some(true));
    assert!(cached.data.is_empty());
}

#[tokio::test]
async fn a_health_maps_m12_diagnostics_to_unified_fields() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/v1/health"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "status": "degraded",
            "reason": "ax_probe_timeout",
            "reasons": ["ax_probe_timeout", "ths_offline"],
            "retryable": true,
            "recommended_action": "inspect_ths_gui",
            "screen_locked": null,
            "probe_timeout": true,
            "probe": {"state": "timeout", "inflight_ms": 1000, "last_ok_ms": 1787910000000_i64},
            "ths_online": null,
            "ax_permission": null,
            "last_refresh_error": {"code": "account_read_timeout", "at_ms": 1787910500000_u64},
            "market_feed": {
                "ok": true,
                "reason": "ok",
                "since_ms": 1787910000000_u64,
                "last_checked_ms": 1787911000000_u64,
                "samples": 4
            },
            "live_enabled": true,
            "last_gui_ok_ms": 1787910698000_i64,
            "config_generation": 11,
            "gui_idle_ms": 300000,
            "snapshot_age_ms": 120000,
            "uptime_ms": 1038040
        })))
        .mount(&server)
        .await;

    let client: Box<dyn BrokerClient> = Box::new(a_client(&server));
    let health = client.health().await.unwrap();
    assert_eq!(health.reason.as_deref(), Some("ax_probe_timeout"));
    assert_eq!(health.reasons, ["ax_probe_timeout", "ths_offline"]);
    assert_eq!(health.retryable, Some(true));
    assert_eq!(
        health.recommended_action.as_deref(),
        Some("inspect_ths_gui")
    );
    assert_eq!(health.screen_locked, None);
    assert_eq!(health.probe_timeout, Some(true));
    assert_eq!(health.ths_online, None);
    assert_eq!(
        health.probe.as_ref().unwrap().state.as_deref(),
        Some("timeout")
    );
    assert_eq!(
        health.last_refresh_error.as_ref().unwrap().code.as_deref(),
        Some("account_read_timeout")
    );
    assert_eq!(health.market_feed.as_ref().unwrap().ok, Some(true));
    assert_eq!(health.live_enabled, Some(true));
    assert_eq!(health.last_gui_ok_ms, Some(1787910698000));
    assert_eq!(health.config_generation, Some(11));
    assert_eq!(health.gui_idle_ms, Some(300000));
    assert_eq!(health.snapshot_age_ms, Some(120000));
    assert_eq!(health.uptime_ms, Some(1038040));
}

#[tokio::test]
async fn a_order_failure_and_lifecycle_reach_the_unified_view() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/v1/orders/F1"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "client_order_id": "F1",
            "status": "Failed",
            "symbol": "600000",
            "failure": {
                "code": "ths_loading",
                "message": "盘口加载中",
                "retryable": true,
                "retry_after_ms": 30000,
                "detail": {"panel": "quote"}
            },
            "cancel_requested_at_ms": 1787910698000_u64,
            "cancel_status": "confirmed",
            "cancel_message": "已撤",
            "cancel_attempt_count": 2,
            "replace_status": "failed",
            "replace_attempt_count": 1,
            "previous_price": 10.0,
            "previous_quantity": 100.0
        })))
        .mount(&server)
        .await;

    let client: Box<dyn BrokerClient> = Box::new(a_client(&server));
    let order = client.get_order("F1").await.unwrap();

    let failure = order.failure.as_ref().expect("typed failure");
    assert_eq!(failure.code.as_deref(), Some("ths_loading"));
    assert_eq!(failure.retryable, Some(true));
    assert_eq!(failure.retry_after_ms, Some(30000));

    // Lifecycle fields have no unified slot; they must be folded back into
    // `extra` so the unified view stays lossless.
    assert_eq!(order.extra["cancel_requested_at_ms"], 1787910698000_u64);
    assert_eq!(order.extra["cancel_status"], "confirmed");
    assert_eq!(order.extra["cancel_message"], "已撤");
    assert_eq!(order.extra["cancel_attempt_count"], 2);
    assert_eq!(order.extra["replace_status"], "failed");
    assert_eq!(order.extra["replace_attempt_count"], 1);
    assert_eq!(order.extra["previous_price"], 10.0);
    assert_eq!(order.extra["previous_quantity"], 100.0);
    // `failure` is typed, not duplicated in the catch-all.
    assert!(order.extra.get("failure").is_none());
}

#[tokio::test]
async fn a_panel_orders_expose_semantic_state() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/v1/orders"))
        .and(query_param("type", "order"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!([
            {
                "contract_id": "1",
                "order_date": "20260826",
                "order_time": "09:00:00",
                "symbol": "600000",
                "status": "已成",
                "quantity": 100.0,
                "filled_price": 10.0
            },
            {
                "contract_id": "2",
                "order_date": "20260826",
                "order_time": "09:01:00",
                "symbol": "600000",
                "status": "已报",
                "quantity": 100.0
            }
        ])))
        .mount(&server)
        .await;

    use broker_client::client::a::OrderState;
    let orders = a_client(&server).list_orders().await.unwrap();
    assert_eq!(orders.data[0].order_no.as_deref(), Some("1"));
    assert_eq!(orders.data[0].state(), Some(OrderState::Filled));
    assert_eq!(orders.data[0].fill_price, Some(10.0));
    assert_eq!(orders.data[1].state(), Some(OrderState::Working));
}
