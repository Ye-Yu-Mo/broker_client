//! M17 (T4) TwClient read-only live gate / readiness typed coverage.
//!
//! Contract basis: `stock_broker_tw_server` M8
//! (`GET /api/v1/subaccounts`, `GET /api/v1/subaccounts/{id}/readiness`;
//! `docs/api.md` §12.2) and TODO-M17 §0/§1 (110 定稿).
//! Wiremock/fixture only: no network, no real accounts, no credentials.
//!
//! TDD: written red before the implementation (TODO-M17 T3).

#![cfg(feature = "client-tw")]

use broker_client::{
    ClientConfig, Error, OrderRequest, TwClient, TwLiveGateState, TwReadiness, TwReadinessReason,
    TwSubaccount, TwSubaccountList, TwSubaccountReadiness,
};
use serde_json::{Value, json};
use wiremock::matchers::{header, method, path};
use wiremock::{Mock, MockServer, ResponseTemplate};

const LIVE_ID: &str = "tw-live-01";

// ---------------------------------------------------------------------------
// Shared helpers
// ---------------------------------------------------------------------------

fn tw_client(server: &MockServer) -> TwClient {
    TwClient::new(ClientConfig::new(server.uri()).retry(0))
}

fn tw_client_with_token(server: &MockServer, token: &str) -> TwClient {
    TwClient::new(ClientConfig::new(server.uri()).retry(0).token(token))
}

fn tw_live_client(server: &MockServer) -> TwClient {
    tw_client(server)
        .with_live_writes(true)
        .with_live_approval("test-approval")
}

fn expect_ok<T>(result: broker_client::Result<T>, label: &str) -> T {
    match result {
        Ok(value) => value,
        Err(err) => panic!("{label}: expected Ok, got {err:?}"),
    }
}

fn expect_err<T>(result: broker_client::Result<T>, label: &str) -> Error {
    match result {
        Ok(_) => panic!("{label}: expected Err, got Ok"),
        Err(err) => err,
    }
}

fn without(mut value: Value, key: &str) -> Value {
    if let Value::Object(map) = &mut value {
        let _ = map.remove(key);
    }
    value
}

fn readiness_wire(
    live_gate: Value,
    config_mode_600: bool,
    ready_for_real_orders: bool,
    reasons: &[&str],
) -> Value {
    json!({
        "configured": true,
        "mapping_unique": true,
        "config_mode_600": config_mode_600,
        "physical_env_matches_service": true,
        "live_gate": live_gate,
        "ready_for_real_orders": ready_for_real_orders,
        "reasons": reasons,
    })
}

fn readiness_data(
    subaccount_id: &str,
    readiness: Value,
    top_live_gate: Value,
    live_orders_blocked: Option<bool>,
) -> Value {
    let mut data = json!({
        "subaccount_id": subaccount_id,
        "readiness": readiness,
        "live_gate": top_live_gate,
    });
    if let Some(blocked) = live_orders_blocked {
        data["live_orders_blocked"] = json!(blocked);
    }
    data
}

fn readiness_envelope(data: Value) -> Value {
    json!({"code": 0, "message": "ok", "data": data})
}

fn subaccount_item_wire(id: &str, live_gate: bool, readiness: Value) -> Value {
    let mut item = json!({
        "id": id,
        "group_id": "grp-tw",
        "role": "live",
        "kind": "live",
        "market": "TW",
        "symbols": ["2330"],
        "route_keys": [id],
        "physical_account_masked": "S****5091",
        "physical_env": "prod",
        "ledger": "tw-live",
        "live_gate": live_gate,
        "enabled": true,
        "allocation_twd": 100.0,
        "readiness": readiness,
    });
    item["live_orders_blocked"] = json!(false);
    item
}

fn list_envelope_with_items(items: Vec<Value>) -> Value {
    json!({
        "code": 0,
        "message": "ok",
        "data": {"subaccounts": items}
    })
}

fn list_envelope() -> Value {
    json!({
        "code": 0,
        "message": "ok",
        "data": {
            "subaccounts": [
                {
                    "id": "tw-live-01",
                    "group_id": "grp-live",
                    "role": "live",
                    "kind": "live",
                    "market": "TW",
                    "symbols": ["2330", "2317"],
                    "route_keys": ["tw-live-01", "tw-live-alt"],
                    "physical_account_masked": "S****5091",
                    "physical_env": "prod",
                    "ledger": "tw-live",
                    "live_gate": true,
                    "live_orders_blocked": false,
                    "enabled": true,
                    "allocation_twd": 1000000.5,
                    "readiness": {
                        "configured": true,
                        "mapping_unique": true,
                        "config_mode_600": true,
                        "physical_env_matches_service": true,
                        "live_gate": "open",
                        "ready_for_real_orders": false,
                        "reasons": [],
                        "future_readiness_key": {"level": 1}
                    },
                    "future_subaccount_key": "keep-live"
                },
                {
                    "id": "tw-sim-01",
                    "group_id": "grp-sim",
                    "role": "sim",
                    "kind": "paper",
                    "market": "TW",
                    "symbols": [],
                    "route_keys": ["tw-sim-01"],
                    "physical_account_masked": "****0000",
                    "physical_env": "sim",
                    "ledger": "tw-sim",
                    "live_gate": false,
                    "live_orders_blocked": false,
                    "enabled": true,
                    "allocation_twd": 0.0,
                    "readiness": {
                        "configured": false,
                        "mapping_unique": false,
                        "config_mode_600": true,
                        "physical_env_matches_service": false,
                        "live_gate": false,
                        "ready_for_real_orders": false,
                        "reasons": ["FUTURE_REASON"]
                    }
                }
            ],
            "future_list_key": 42
        }
    })
}

async fn mount_readiness(server: &MockServer, id: &str, body: Value, status: u16) {
    Mock::given(method("GET"))
        .and(path(format!("/api/v1/subaccounts/{id}/readiness")))
        .respond_with(ResponseTemplate::new(status).set_body_json(body))
        .mount(server)
        .await;
}

async fn mount_readiness_raw(server: &MockServer, id: &str, status: u16, body: &str) {
    Mock::given(method("GET"))
        .and(path(format!("/api/v1/subaccounts/{id}/readiness")))
        .respond_with(ResponseTemplate::new(status).set_body_string(body))
        .mount(server)
        .await;
}

async fn fetch_readiness(body: Value) -> TwSubaccountReadiness {
    let server = MockServer::start().await;
    mount_readiness(&server, LIVE_ID, body, 200).await;
    let result = tw_client(&server).subaccount_readiness(LIVE_ID).await;
    let requests = server.received_requests().await.expect("recorded requests");
    assert_eq!(requests.len(), 1, "readiness must send exactly one GET");
    assert_eq!(requests[0].method.as_str(), "GET");
    assert_eq!(
        requests[0].url.path(),
        format!("/api/v1/subaccounts/{LIVE_ID}/readiness")
    );
    assert_eq!(requests[0].url.query(), None);
    expect_ok(result, "subaccount_readiness")
}

async fn fetch_readiness_err(body: Value, status: u16) -> Error {
    let server = MockServer::start().await;
    mount_readiness(&server, LIVE_ID, body, status).await;
    let result = tw_client(&server).subaccount_readiness(LIVE_ID).await;
    let requests = server.received_requests().await.expect("recorded requests");
    assert_eq!(requests.len(), 1);
    assert_eq!(requests[0].method.as_str(), "GET");
    expect_err(result, "subaccount_readiness error")
}

async fn fetch_readiness_raw_err(status: u16, body: &str) -> Error {
    let server = MockServer::start().await;
    mount_readiness_raw(&server, LIVE_ID, status, body).await;
    let result = tw_client(&server).subaccount_readiness(LIVE_ID).await;
    let requests = server.received_requests().await.expect("recorded requests");
    assert_eq!(requests.len(), 1);
    expect_err(result, "subaccount_readiness raw error")
}

fn assert_readiness_not_ready(readiness: &TwReadiness, label: &str) {
    assert!(
        !readiness.ready_for_real_orders(),
        "{label}: typed ready_for_real_orders must be false"
    );
    assert!(
        !readiness.ready_for_real_orders_anomaly(),
        "{label}: anomaly must be false"
    );
}

fn item_live_gate_bool(item: &TwSubaccount) -> bool {
    // Compile-time guard: the list-item `live_gate` is a plain bool, not the
    // three-state readiness enum.
    item.live_gate
}

// ---------------------------------------------------------------------------
// Enum parsing matrices
// ---------------------------------------------------------------------------

#[test]
fn live_gate_state_parse_covers_three_states_and_fail_closed_inputs() {
    let cases = [
        (json!("closed"), TwLiveGateState::Closed, "closed", false),
        (
            json!("not_approved"),
            TwLiveGateState::NotApproved,
            "not_approved",
            false,
        ),
        (json!("open"), TwLiveGateState::Open, "open", true),
        (json!("weird"), TwLiveGateState::Blocked, "blocked", false),
        (json!("OPEN"), TwLiveGateState::Blocked, "blocked", false),
        (json!(""), TwLiveGateState::Blocked, "blocked", false),
        (json!("false"), TwLiveGateState::Blocked, "blocked", false),
        (json!(false), TwLiveGateState::Blocked, "blocked", false),
        (json!(true), TwLiveGateState::Blocked, "blocked", false),
        (Value::Null, TwLiveGateState::Blocked, "blocked", false),
        (json!(0), TwLiveGateState::Blocked, "blocked", false),
        (json!(1), TwLiveGateState::Blocked, "blocked", false),
        (json!([]), TwLiveGateState::Blocked, "blocked", false),
        (json!({}), TwLiveGateState::Blocked, "blocked", false),
        (
            json!({"open": true}),
            TwLiveGateState::Blocked,
            "blocked",
            false,
        ),
    ];
    for (wire, expected, label, open) in &cases {
        let state = TwLiveGateState::parse(wire);
        assert_eq!(&state, expected, "wire {wire}");
        assert_eq!(state.as_str(), *label, "wire {wire}");
        assert_eq!(state.is_open(), *open, "wire {wire}");
        assert_eq!(state.is_open(), *expected == TwLiveGateState::Open);
    }
}

#[test]
fn readiness_reason_parses_four_enums_and_rejects_unknown() {
    let cases = [
        ("CONFIG_MODE_NOT_600", TwReadinessReason::ConfigModeNot600),
        ("LIVE_GATE_CLOSED", TwReadinessReason::LiveGateClosed),
        (
            "LIVE_GATE_NOT_APPROVED",
            TwReadinessReason::LiveGateNotApproved,
        ),
        (
            "PHYSICAL_ENV_MISMATCH_SERVICE",
            TwReadinessReason::PhysicalEnvMismatchService,
        ),
    ];
    for (wire, expected) in &cases {
        let parsed = TwReadinessReason::parse(wire)
            .unwrap_or_else(|| panic!("{wire} must parse to a known reason"));
        assert_eq!(&parsed, expected, "{wire}");
        assert_eq!(parsed.as_str(), *wire, "{wire}");
    }
    for unknown in [
        "FUTURE_REASON",
        "",
        "config_mode_not_600",
        "OPEN",
        "CONFIG_MODE_600",
    ] {
        assert_eq!(
            TwReadinessReason::parse(unknown),
            None,
            "{unknown} must stay unknown"
        );
    }
}

// ---------------------------------------------------------------------------
// list_subaccounts
// ---------------------------------------------------------------------------

#[tokio::test]
async fn list_subaccounts_parses_envelope_and_sends_bearer() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/api/v1/subaccounts"))
        .and(header("authorization", "Bearer tw-secret"))
        .respond_with(ResponseTemplate::new(200).set_body_json(list_envelope()))
        .mount(&server)
        .await;

    let client = tw_client_with_token(&server, "tw-secret");
    assert!(!client.live_write_gate_open());

    let list: TwSubaccountList = expect_ok(client.list_subaccounts().await, "list_subaccounts");
    let requests = server.received_requests().await.expect("recorded requests");
    assert_eq!(requests.len(), 1);
    assert_eq!(requests[0].method.as_str(), "GET");
    assert_eq!(requests[0].url.path(), "/api/v1/subaccounts");
    assert_eq!(requests[0].url.query(), None);

    assert_eq!(list.extra["future_list_key"], json!(42));
    assert_eq!(list.subaccounts.len(), 2);

    let live = &list.subaccounts[0];
    assert_eq!(live.id, "tw-live-01");
    assert_eq!(live.group_id, "grp-live");
    assert_eq!(live.role, "live");
    assert_eq!(live.kind, "live");
    assert_eq!(live.market, "TW");
    assert_eq!(live.symbols, ["2330", "2317"]);
    assert_eq!(live.route_keys, ["tw-live-01", "tw-live-alt"]);
    assert_eq!(live.physical_account_masked, "S****5091");
    assert!(live.physical_account_masked.contains("****"));
    assert_eq!(live.physical_env, "prod");
    assert_eq!(live.ledger, "tw-live");
    assert!(item_live_gate_bool(live));
    assert_eq!(live.live_orders_blocked, Some(false));
    assert!(!live.is_live_orders_blocked());
    assert!(live.enabled);
    assert_eq!(live.allocation_twd, 1000000.5);
    assert_eq!(live.readiness.configured, Some(true));
    assert_eq!(live.readiness.mapping_unique, Some(true));
    assert_eq!(live.readiness.config_mode_600, Some(true));
    assert_eq!(live.readiness.physical_env_matches_service, Some(true));
    assert_eq!(live.readiness.live_gate, TwLiveGateState::Open);
    assert_eq!(live.readiness.live_gate_state(), &TwLiveGateState::Open);
    assert!(live.readiness.live_gate.is_open());
    assert!(live.readiness.config_mode_600_ok());
    assert_readiness_not_ready(&live.readiness, "list live item");
    assert_eq!(live.readiness.ready_for_real_orders, Some(false));
    assert!(live.readiness.reasons.is_empty());
    assert_eq!(
        live.readiness.extra["future_readiness_key"]["level"],
        json!(1)
    );
    assert_eq!(live.extra["future_subaccount_key"], json!("keep-live"));

    let sim = &list.subaccounts[1];
    assert_eq!(sim.id, "tw-sim-01");
    assert_eq!(sim.group_id, "grp-sim");
    assert_eq!(sim.role, "sim");
    assert_eq!(sim.kind, "paper");
    assert_eq!(sim.market, "TW");
    assert!(sim.symbols.is_empty());
    assert_eq!(sim.route_keys, ["tw-sim-01"]);
    assert_eq!(sim.physical_account_masked, "****0000");
    assert_eq!(sim.physical_env, "sim");
    assert_eq!(sim.ledger, "tw-sim");
    assert!(!item_live_gate_bool(sim));
    assert_eq!(sim.live_orders_blocked, Some(false));
    assert!(!sim.is_live_orders_blocked());
    assert!(sim.enabled);
    assert_eq!(sim.allocation_twd, 0.0);
    assert_eq!(sim.readiness.configured, Some(false));
    assert_eq!(sim.readiness.mapping_unique, Some(false));
    assert_eq!(sim.readiness.config_mode_600, Some(true));
    assert_eq!(sim.readiness.physical_env_matches_service, Some(false));
    assert_eq!(sim.readiness.live_gate, TwLiveGateState::Blocked);
    assert!(!sim.readiness.live_gate.is_open());
    assert!(sim.readiness.config_mode_600_ok());
    assert_readiness_not_ready(&sim.readiness, "list sim item");
    assert_eq!(sim.readiness.reasons, ["FUTURE_REASON"]);
    assert_eq!(
        TwReadinessReason::parse(sim.readiness.reasons[0].as_str()),
        None
    );
}

#[tokio::test]
async fn list_subaccounts_maps_401_nonzero_envelope_and_http_errors() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/api/v1/subaccounts"))
        .respond_with(ResponseTemplate::new(401).set_body_json(json!({
            "detail": {
                "code": "UNAUTHORIZED",
                "message": "missing token",
                "detail": {}
            }
        })))
        .mount(&server)
        .await;
    let err = expect_err(tw_client(&server).list_subaccounts().await, "list 401");
    match &err {
        Error::Api { code, status, .. } => {
            assert_eq!(code, "UNAUTHORIZED");
            assert_eq!(*status, Some(401));
        }
        other => panic!("list 401: expected Error::Api, got {other:?}"),
    }

    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/api/v1/subaccounts"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "code": 403,
            "message": "FORBIDDEN",
            "data": null
        })))
        .mount(&server)
        .await;
    let err = expect_err(
        tw_client(&server).list_subaccounts().await,
        "list nonzero code",
    );
    match &err {
        Error::Api {
            code,
            message,
            detail,
            status,
        } => {
            assert_eq!(code, "403");
            assert_eq!(message, "FORBIDDEN");
            assert_eq!(detail, &Value::Null);
            assert_eq!(*status, None);
        }
        other => panic!("list nonzero code: expected Error::Api, got {other:?}"),
    }

    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/api/v1/subaccounts"))
        .respond_with(ResponseTemplate::new(500).set_body_string("boom"))
        .mount(&server)
        .await;
    let err = expect_err(tw_client(&server).list_subaccounts().await, "list 500");
    match err {
        Error::Http { status, body } => {
            assert_eq!(status, 500);
            assert_eq!(body, "boom");
        }
        other => panic!("list 500: expected Error::Http, got {other:?}"),
    }
}

#[tokio::test]
async fn list_subaccounts_missing_live_orders_blocked_fails_closed() {
    let server = MockServer::start().await;
    let item = without(
        subaccount_item_wire(
            "tw-live-01",
            true,
            readiness_wire(json!("open"), true, false, &[]),
        ),
        "live_orders_blocked",
    );
    Mock::given(method("GET"))
        .and(path("/api/v1/subaccounts"))
        .respond_with(
            ResponseTemplate::new(200).set_body_json(list_envelope_with_items(vec![item])),
        )
        .mount(&server)
        .await;

    let list = expect_ok(tw_client(&server).list_subaccounts().await, "list");
    let item = &list.subaccounts[0];
    assert_eq!(item.live_orders_blocked, None);
    assert!(
        item.is_live_orders_blocked(),
        "missing live_orders_blocked must fail closed to blocked"
    );
}

#[tokio::test]
async fn list_subaccounts_top_level_ready_for_real_orders_is_ignored() {
    let server = MockServer::start().await;
    let mut item = subaccount_item_wire(
        "tw-live-01",
        true,
        readiness_wire(json!("open"), true, false, &["LIVE_GATE_CLOSED"]),
    );
    item["ready_for_real_orders"] = json!(true);
    Mock::given(method("GET"))
        .and(path("/api/v1/subaccounts"))
        .respond_with(
            ResponseTemplate::new(200).set_body_json(list_envelope_with_items(vec![item])),
        )
        .mount(&server)
        .await;

    let list = expect_ok(tw_client(&server).list_subaccounts().await, "list");
    let item = &list.subaccounts[0];
    assert_eq!(item.readiness.ready_for_real_orders, Some(false));
    assert!(
        !item.readiness.ready_for_real_orders(),
        "top-level ready_for_real_orders must never be read"
    );
    assert!(
        !item.readiness.ready_for_real_orders_anomaly(),
        "top-level ready_for_real_orders must not raise the readiness anomaly"
    );
    assert_eq!(item.extra["ready_for_real_orders"], json!(true));
}

// ---------------------------------------------------------------------------
// subaccount_readiness — three states
// ---------------------------------------------------------------------------

#[tokio::test]
async fn subaccount_readiness_closed_reports_blocked_and_reason() {
    let decoded = fetch_readiness(readiness_envelope(readiness_data(
        LIVE_ID,
        readiness_wire(json!("closed"), true, false, &["LIVE_GATE_CLOSED"]),
        json!("closed"),
        Some(true),
    )))
    .await;

    assert_eq!(decoded.subaccount_id, LIVE_ID);
    assert_eq!(decoded.live_gate, TwLiveGateState::Closed);
    assert_eq!(decoded.readiness.live_gate, TwLiveGateState::Closed);
    assert_eq!(
        decoded.readiness.live_gate_state(),
        &TwLiveGateState::Closed
    );
    assert!(!decoded.live_gate.is_open());
    assert!(!decoded.readiness.live_gate_state().is_open());
    assert_eq!(decoded.live_orders_blocked, Some(true));
    assert!(decoded.live_orders_blocked_or_blocked());
    assert_readiness_not_ready(&decoded.readiness, "closed");
    assert_eq!(decoded.readiness.configured, Some(true));
    assert_eq!(decoded.readiness.mapping_unique, Some(true));
    assert_eq!(decoded.readiness.config_mode_600, Some(true));
    assert_eq!(decoded.readiness.physical_env_matches_service, Some(true));
    assert!(decoded.readiness.config_mode_600_ok());
    assert_eq!(decoded.readiness.ready_for_real_orders, Some(false));
    assert_eq!(decoded.readiness.reasons, ["LIVE_GATE_CLOSED"]);
    assert_eq!(
        TwReadinessReason::parse(decoded.readiness.reasons[0].as_str()),
        Some(TwReadinessReason::LiveGateClosed)
    );
}

#[tokio::test]
async fn subaccount_readiness_not_approved_preserves_reasons_and_unknown_reason() {
    let reasons = [
        "CONFIG_MODE_NOT_600",
        "LIVE_GATE_CLOSED",
        "LIVE_GATE_NOT_APPROVED",
        "PHYSICAL_ENV_MISMATCH_SERVICE",
        "FUTURE_REASON",
    ];
    let decoded = fetch_readiness(readiness_envelope(readiness_data(
        LIVE_ID,
        readiness_wire(json!("not_approved"), false, false, &reasons),
        json!("not_approved"),
        Some(true),
    )))
    .await;

    assert_eq!(decoded.live_gate, TwLiveGateState::NotApproved);
    assert_eq!(decoded.readiness.live_gate, TwLiveGateState::NotApproved);
    assert!(!decoded.live_gate.is_open());
    assert_eq!(decoded.live_orders_blocked, Some(true));
    assert!(decoded.live_orders_blocked_or_blocked());
    assert_eq!(decoded.readiness.config_mode_600, Some(false));
    assert!(!decoded.readiness.config_mode_600_ok());
    assert_readiness_not_ready(&decoded.readiness, "not_approved");

    let expected: Vec<String> = reasons.iter().map(|r| String::from(*r)).collect();
    assert_eq!(decoded.readiness.reasons, expected);
    let parsed: Vec<Option<TwReadinessReason>> = decoded
        .readiness
        .reasons
        .iter()
        .map(|r| TwReadinessReason::parse(r.as_str()))
        .collect();
    assert_eq!(
        parsed,
        [
            Some(TwReadinessReason::ConfigModeNot600),
            Some(TwReadinessReason::LiveGateClosed),
            Some(TwReadinessReason::LiveGateNotApproved),
            Some(TwReadinessReason::PhysicalEnvMismatchService),
            None,
        ]
    );
}

#[tokio::test]
async fn subaccount_readiness_open_is_open_but_not_ready_for_real_orders() {
    let decoded = fetch_readiness(readiness_envelope(readiness_data(
        LIVE_ID,
        readiness_wire(json!("open"), true, false, &[]),
        json!("open"),
        Some(false),
    )))
    .await;

    assert_eq!(decoded.live_gate, TwLiveGateState::Open);
    assert_eq!(decoded.readiness.live_gate_state(), &TwLiveGateState::Open);
    assert!(decoded.live_gate.is_open());
    assert_eq!(decoded.live_orders_blocked, Some(false));
    assert!(!decoded.live_orders_blocked_or_blocked());
    assert!(decoded.readiness.config_mode_600_ok());
    assert_eq!(decoded.readiness.ready_for_real_orders, Some(false));
    assert_readiness_not_ready(&decoded.readiness, "open");
    assert!(decoded.readiness.reasons.is_empty());
}

#[tokio::test]
async fn live_orders_blocked_is_taken_from_wire_without_rederivation() {
    let open_but_blocked = fetch_readiness(readiness_envelope(readiness_data(
        LIVE_ID,
        readiness_wire(json!("open"), true, false, &[]),
        json!("open"),
        Some(true),
    )))
    .await;
    assert_eq!(open_but_blocked.live_gate, TwLiveGateState::Open);
    assert_eq!(open_but_blocked.live_orders_blocked, Some(true));
    assert!(
        open_but_blocked.live_orders_blocked_or_blocked(),
        "wire live_orders_blocked=true must be honored even when live_gate is open"
    );

    let closed_but_unblocked = fetch_readiness(readiness_envelope(readiness_data(
        LIVE_ID,
        readiness_wire(json!("closed"), true, false, &["LIVE_GATE_CLOSED"]),
        json!("closed"),
        Some(false),
    )))
    .await;
    assert_eq!(closed_but_unblocked.live_gate, TwLiveGateState::Closed);
    assert_eq!(closed_but_unblocked.live_orders_blocked, Some(false));
    assert!(
        !closed_but_unblocked.live_orders_blocked_or_blocked(),
        "wire live_orders_blocked=false must be honored without re-derivation"
    );
}

#[tokio::test]
async fn missing_live_orders_blocked_fails_closed_to_blocked() {
    let decoded = fetch_readiness(readiness_envelope(readiness_data(
        LIVE_ID,
        readiness_wire(json!("open"), true, false, &[]),
        json!("open"),
        None,
    )))
    .await;
    assert_eq!(decoded.live_orders_blocked, None);
    assert!(
        decoded.live_orders_blocked_or_blocked(),
        "missing live_orders_blocked must fail closed to blocked"
    );
}

// ---------------------------------------------------------------------------
// config_mode_600 / ready_for_real_orders / anomaly
// ---------------------------------------------------------------------------

#[tokio::test]
async fn open_with_config_mode_600_false_is_not_ready_and_flags_config_mode_alarm() {
    let decoded = fetch_readiness(readiness_envelope(readiness_data(
        LIVE_ID,
        readiness_wire(
            json!("open"),
            false,
            false,
            &["CONFIG_MODE_NOT_600", "FUTURE_REASON"],
        ),
        json!("open"),
        Some(false),
    )))
    .await;

    assert_eq!(decoded.live_gate, TwLiveGateState::Open);
    assert_eq!(decoded.readiness.config_mode_600, Some(false));
    assert!(
        !decoded.readiness.config_mode_600_ok(),
        "config_mode_600=false is the config-mode alarm signal"
    );
    assert!(!decoded.ready_for_real_orders());
    assert!(!decoded.ready_for_real_orders_anomaly());
    assert_eq!(
        decoded.readiness.reasons,
        ["CONFIG_MODE_NOT_600", "FUTURE_REASON"]
    );
    assert_eq!(
        TwReadinessReason::parse(decoded.readiness.reasons[0].as_str()),
        Some(TwReadinessReason::ConfigModeNot600)
    );
}

#[tokio::test]
async fn ready_for_real_orders_true_raises_anomaly_and_requires_config_mode_600() {
    let ready_with_mode_600 = fetch_readiness(readiness_envelope(readiness_data(
        LIVE_ID,
        readiness_wire(json!("open"), true, true, &[]),
        json!("open"),
        Some(false),
    )))
    .await;
    assert_eq!(
        ready_with_mode_600.readiness.ready_for_real_orders,
        Some(true)
    );
    assert!(
        ready_with_mode_600.ready_for_real_orders_anomaly(),
        "raw ready_for_real_orders=true must raise the anomaly signal"
    );
    assert!(ready_with_mode_600.ready_for_real_orders());

    let ready_without_mode_600 = fetch_readiness(readiness_envelope(readiness_data(
        LIVE_ID,
        readiness_wire(json!("open"), false, true, &["CONFIG_MODE_NOT_600"]),
        json!("open"),
        Some(false),
    )))
    .await;
    assert!(
        ready_without_mode_600.ready_for_real_orders_anomaly(),
        "raw ready_for_real_orders=true must still raise the anomaly signal"
    );
    assert!(
        !ready_without_mode_600.ready_for_real_orders(),
        "ready_for_real_orders=false when config_mode_600 is not true"
    );

    let not_ready = fetch_readiness(readiness_envelope(readiness_data(
        LIVE_ID,
        readiness_wire(json!("open"), true, false, &[]),
        json!("open"),
        Some(false),
    )))
    .await;
    assert!(!not_ready.ready_for_real_orders_anomaly());
    assert!(!not_ready.ready_for_real_orders());
}

#[tokio::test]
async fn reasons_missing_config_mode_not_600_does_not_change_typed_judgment() {
    let without_reason = fetch_readiness(readiness_envelope(readiness_data(
        LIVE_ID,
        readiness_wire(json!("open"), false, true, &[]),
        json!("open"),
        Some(false),
    )))
    .await;
    let with_reason = fetch_readiness(readiness_envelope(readiness_data(
        LIVE_ID,
        readiness_wire(json!("open"), false, true, &["CONFIG_MODE_NOT_600"]),
        json!("open"),
        Some(false),
    )))
    .await;

    for (label, decoded) in [
        ("reasons without CONFIG_MODE_NOT_600", &without_reason),
        ("reasons with CONFIG_MODE_NOT_600", &with_reason),
    ] {
        assert!(
            !decoded.readiness.config_mode_600_ok(),
            "{label}: config_mode_600=false must stay not ready"
        );
        assert!(
            !decoded.ready_for_real_orders(),
            "{label}: config_mode_600=false must gate typed ready"
        );
        assert!(
            decoded.ready_for_real_orders_anomaly(),
            "{label}: raw ready_for_real_orders=true stays an anomaly"
        );
    }
}

#[tokio::test]
async fn missing_config_mode_600_is_not_ready() {
    let ready_missing_mode = fetch_readiness(readiness_envelope(readiness_data(
        LIVE_ID,
        without(
            readiness_wire(json!("open"), false, true, &[]),
            "config_mode_600",
        ),
        json!("open"),
        Some(false),
    )))
    .await;
    assert_eq!(ready_missing_mode.readiness.config_mode_600, None);
    assert!(!ready_missing_mode.readiness.config_mode_600_ok());
    assert!(ready_missing_mode.ready_for_real_orders_anomaly());
    assert!(!ready_missing_mode.ready_for_real_orders());

    let not_ready_missing_mode = fetch_readiness(readiness_envelope(readiness_data(
        LIVE_ID,
        without(
            readiness_wire(json!("open"), false, false, &[]),
            "config_mode_600",
        ),
        json!("open"),
        Some(false),
    )))
    .await;
    assert_eq!(not_ready_missing_mode.readiness.config_mode_600, None);
    assert!(!not_ready_missing_mode.readiness.config_mode_600_ok());
    assert!(!not_ready_missing_mode.ready_for_real_orders_anomaly());
    assert!(!not_ready_missing_mode.ready_for_real_orders());
}

#[tokio::test]
async fn missing_ready_for_real_orders_is_not_ready() {
    let decoded = fetch_readiness(readiness_envelope(readiness_data(
        LIVE_ID,
        without(
            readiness_wire(json!("open"), true, true, &[]),
            "ready_for_real_orders",
        ),
        json!("open"),
        Some(false),
    )))
    .await;

    // The readiness payload top-level (and readiness block) lacks
    // ready_for_real_orders: decode stays Ok and typed readiness is false.
    assert_eq!(decoded.readiness.ready_for_real_orders, None);
    assert!(!decoded.ready_for_real_orders());
    assert!(!decoded.ready_for_real_orders_anomaly());
}

#[tokio::test]
async fn top_level_ready_for_real_orders_is_never_read_by_readiness_endpoint() {
    let mut data = readiness_data(
        LIVE_ID,
        readiness_wire(json!("open"), true, false, &[]),
        json!("open"),
        Some(false),
    );
    data["ready_for_real_orders"] = json!(true);
    data["future_data_key"] = json!({"nested": true});
    let decoded = fetch_readiness(readiness_envelope(data)).await;

    assert_eq!(decoded.readiness.ready_for_real_orders, Some(false));
    assert!(
        !decoded.ready_for_real_orders(),
        "top-level ready_for_real_orders must be ignored (typed ready=false)"
    );
    assert!(
        !decoded.ready_for_real_orders_anomaly(),
        "top-level ready_for_real_orders must not raise the anomaly"
    );
    assert_eq!(decoded.extra["ready_for_real_orders"], json!(true));
    assert_eq!(decoded.extra["future_data_key"]["nested"], json!(true));

    let mut missing_inner = readiness_data(
        LIVE_ID,
        without(
            readiness_wire(json!("open"), true, false, &[]),
            "ready_for_real_orders",
        ),
        json!("open"),
        Some(false),
    );
    missing_inner["ready_for_real_orders"] = json!(true);
    let decoded = fetch_readiness(readiness_envelope(missing_inner)).await;
    assert_eq!(decoded.readiness.ready_for_real_orders, None);
    assert!(!decoded.ready_for_real_orders());
    assert!(!decoded.ready_for_real_orders_anomaly());
    assert_eq!(decoded.extra["ready_for_real_orders"], json!(true));
}

// ---------------------------------------------------------------------------
// fail-closed live_gate matrix
// ---------------------------------------------------------------------------

#[tokio::test]
async fn unknown_missing_null_number_or_true_live_gate_fails_closed_to_blocked() {
    let cases: [(&str, Option<Value>); 8] = [
        ("unknown string", Some(json!("weird"))),
        ("uppercase open", Some(json!("OPEN"))),
        ("string false", Some(json!("false"))),
        ("null", Some(Value::Null)),
        ("number", Some(json!(1))),
        ("bool true", Some(json!(true))),
        ("sim bool false", Some(json!(false))),
        ("missing", None),
    ];
    for (label, gate) in &cases {
        let readiness = match gate {
            Some(value) => readiness_wire(value.clone(), true, false, &[]),
            None => without(readiness_wire(Value::Null, true, false, &[]), "live_gate"),
        };
        let mut data = readiness_data(
            LIVE_ID,
            readiness,
            gate.clone().unwrap_or(Value::Null),
            Some(true),
        );
        if gate.is_none() {
            data = without(data, "live_gate");
        }
        let decoded = fetch_readiness(readiness_envelope(data)).await;
        assert_eq!(
            decoded.live_gate,
            TwLiveGateState::Blocked,
            "{label}: top-level live_gate must fail closed to Blocked"
        );
        assert_eq!(
            decoded.readiness.live_gate,
            TwLiveGateState::Blocked,
            "{label}: readiness live_gate must fail closed to Blocked"
        );
        assert!(!decoded.live_gate.is_open(), "{label}");
        assert!(!decoded.readiness.live_gate_state().is_open(), "{label}");
        assert!(
            !decoded.ready_for_real_orders(),
            "{label}: fail-closed subaccount must never be ready"
        );
        assert!(!decoded.ready_for_real_orders_anomaly(), "{label}");
    }
}

#[tokio::test]
async fn sim_bool_false_live_gate_is_blocked_and_wire_live_orders_blocked_is_honored() {
    let decoded = fetch_readiness(readiness_envelope(readiness_data(
        LIVE_ID,
        readiness_wire(json!(false), true, false, &[]),
        json!(false),
        Some(false),
    )))
    .await;

    assert_eq!(decoded.live_gate, TwLiveGateState::Blocked);
    assert_eq!(decoded.readiness.live_gate, TwLiveGateState::Blocked);
    assert!(
        !decoded.live_gate.is_open(),
        "sim bool false must never be parsed as a three-state value"
    );
    assert!(!decoded.readiness.live_gate_state().is_open());
    assert!(!decoded.ready_for_real_orders());
    assert!(!decoded.ready_for_real_orders_anomaly());
    assert_eq!(decoded.live_orders_blocked, Some(false));
    assert!(!decoded.live_orders_blocked_or_blocked());
}

// ---------------------------------------------------------------------------
// Error mapping and invalid inputs
// ---------------------------------------------------------------------------

#[tokio::test]
async fn missing_readiness_or_subaccount_id_is_decode_error() {
    let missing_readiness = readiness_envelope(json!({
        "subaccount_id": LIVE_ID,
        "live_gate": "open",
        "live_orders_blocked": false
    }));
    let err = fetch_readiness_err(missing_readiness, 200).await;
    assert!(
        matches!(err, Error::Decode { .. }),
        "missing readiness: expected Decode, got {err:?}"
    );

    let missing_id = readiness_envelope(json!({
        "readiness": readiness_wire(json!("open"), true, false, &[]),
        "live_gate": "open",
        "live_orders_blocked": false
    }));
    let err = fetch_readiness_err(missing_id, 200).await;
    assert!(
        matches!(err, Error::Decode { .. }),
        "missing subaccount_id: expected Decode, got {err:?}"
    );

    let null_readiness = readiness_envelope(json!({
        "subaccount_id": LIVE_ID,
        "readiness": null,
        "live_gate": "open",
        "live_orders_blocked": false
    }));
    let err = fetch_readiness_err(null_readiness, 200).await;
    assert!(
        matches!(err, Error::Decode { .. }),
        "null readiness: expected Decode, got {err:?}"
    );

    let missing_data = json!({"code": 0, "message": "ok", "data": null});
    let err = fetch_readiness_err(missing_data, 200).await;
    assert!(
        matches!(err, Error::Decode { .. }),
        "missing data: expected Decode, got {err:?}"
    );
}

#[tokio::test]
async fn not_found_404_preserves_api_code_and_status() {
    let err = fetch_readiness_err(
        json!({
            "detail": {
                "code": "SUBACCOUNT_NOT_FOUND",
                "message": "subaccount not found",
                "detail": {}
            }
        }),
        404,
    )
    .await;
    match err {
        Error::Api {
            code,
            message,
            status,
            ..
        } => {
            assert_eq!(code, "SUBACCOUNT_NOT_FOUND");
            assert_eq!(message, "subaccount not found");
            assert_eq!(status, Some(404));
        }
        other => panic!("404: expected Error::Api, got {other:?}"),
    }
}

#[tokio::test]
async fn unauthorized_server_error_and_non_json_map_to_errors() {
    let err = fetch_readiness_raw_err(401, "unauthorized").await;
    match err {
        Error::Http { status, body } => {
            assert_eq!(status, 401);
            assert_eq!(body, "unauthorized");
        }
        other => panic!("401 plain: expected Error::Http, got {other:?}"),
    }

    let err = fetch_readiness_err(
        json!({
            "detail": {
                "code": "UNAUTHORIZED",
                "message": "missing token",
                "detail": {}
            }
        }),
        401,
    )
    .await;
    match err {
        Error::Api { code, status, .. } => {
            assert_eq!(code, "UNAUTHORIZED");
            assert_eq!(status, Some(401));
        }
        other => panic!("401 envelope: expected Error::Api, got {other:?}"),
    }

    let err = fetch_readiness_raw_err(500, "boom").await;
    match err {
        Error::Http { status, body } => {
            assert_eq!(status, 500);
            assert_eq!(body, "boom");
        }
        other => panic!("500 plain: expected Error::Http, got {other:?}"),
    }

    let err = fetch_readiness_err(
        json!({
            "detail": {
                "code": "QUERY_ERROR",
                "message": "boom",
                "detail": {}
            }
        }),
        500,
    )
    .await;
    match err {
        Error::Api { code, status, .. } => {
            assert_eq!(code, "QUERY_ERROR");
            assert_eq!(status, Some(500));
        }
        other => panic!("500 envelope: expected Error::Api, got {other:?}"),
    }

    let err = fetch_readiness_raw_err(200, "not json").await;
    assert!(
        matches!(err, Error::Decode { .. }),
        "non-JSON 200: expected Decode, got {err:?}"
    );
}

#[tokio::test]
async fn invalid_subaccount_ids_are_rejected_with_zero_http() {
    let server = MockServer::start().await;
    let client = tw_client(&server);
    let invalid = [
        "",
        "   ",
        ".",
        "..",
        "a/b",
        "a b",
        "a?b",
        "a#b",
        "id.with.dot",
        "id%2Fslash",
        "a\\b",
        "中文",
    ];
    for id in invalid {
        let err = expect_err(
            client.subaccount_readiness(id).await,
            &format!("invalid id {id:?}"),
        );
        match err {
            Error::InvalidRequest(message) => {
                assert!(
                    !message.trim().is_empty(),
                    "invalid id {id:?}: rejection message must not be empty"
                );
            }
            other => panic!("invalid id {id:?}: expected InvalidRequest, got {other:?}"),
        }
    }
    assert!(
        server
            .received_requests()
            .await
            .expect("recorded requests")
            .is_empty(),
        "invalid subaccount ids must not send any HTTP request"
    );
}

#[tokio::test]
async fn valid_subaccount_ids_use_literal_hyphen_path_and_no_query() {
    let server = MockServer::start().await;
    let ids = ["tw-live-01", "acct_01", "Account123"];
    for id in ids {
        mount_readiness(
            &server,
            id,
            readiness_envelope(readiness_data(
                id,
                readiness_wire(json!("open"), true, false, &[]),
                json!("open"),
                Some(false),
            )),
            200,
        )
        .await;
    }

    let client = tw_client(&server);
    for id in ids {
        let decoded = expect_ok(client.subaccount_readiness(id).await, id);
        assert_eq!(decoded.subaccount_id, id);
    }

    let requests = server.received_requests().await.expect("recorded requests");
    assert_eq!(requests.len(), 3);
    let paths: Vec<&str> = requests.iter().map(|request| request.url.path()).collect();
    assert_eq!(
        paths,
        [
            "/api/v1/subaccounts/tw-live-01/readiness",
            "/api/v1/subaccounts/acct_01/readiness",
            "/api/v1/subaccounts/Account123/readiness",
        ]
    );
    for request in &requests {
        assert_eq!(request.method.as_str(), "GET");
        assert_eq!(request.url.query(), None);
    }
}

#[tokio::test]
async fn default_closed_live_gate_client_can_call_readonly_methods_with_no_write_requests() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/api/v1/subaccounts"))
        .respond_with(ResponseTemplate::new(200).set_body_json(list_envelope()))
        .mount(&server)
        .await;
    mount_readiness(
        &server,
        LIVE_ID,
        readiness_envelope(readiness_data(
            LIVE_ID,
            readiness_wire(json!("open"), true, false, &[]),
            json!("open"),
            Some(false),
        )),
        200,
    )
    .await;

    let client = tw_client(&server);
    assert!(!client.live_write_gate_open());

    let list = expect_ok(client.list_subaccounts().await, "list_subaccounts");
    assert_eq!(list.subaccounts.len(), 2);
    let decoded = expect_ok(
        client.subaccount_readiness(LIVE_ID).await,
        "subaccount_readiness",
    );
    assert_eq!(decoded.subaccount_id, LIVE_ID);
    assert_eq!(decoded.live_gate, TwLiveGateState::Open);

    let requests = server.received_requests().await.expect("recorded requests");
    assert_eq!(requests.len(), 2);
    for request in &requests {
        assert_eq!(
            request.method.as_str(),
            "GET",
            "read-only readiness surface must only issue GET requests"
        );
        assert!(
            !request.url.path().contains("/orders"),
            "read-only readiness surface must not touch order endpoints: {}",
            request.url.path()
        );
    }
}

// ---------------------------------------------------------------------------
// Request body byte-for-byte regression (no route_key / subaccount_id)
// ---------------------------------------------------------------------------

#[tokio::test]
async fn submit_stock_order_request_body_is_byte_identical_without_route_key_or_subaccount_id() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/api/v1/orders/stock"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "code": 0,
            "message": "ok",
            "data": {"client_order_id": "C-MOCK", "status": "SUBMITTED"}
        })))
        .mount(&server)
        .await;

    let closed = tw_client(&server);
    assert!(!closed.live_write_gate_open());
    let mock_order = OrderRequest::new(
        "C-MOCK",
        "MOCK-TEST",
        "2330",
        "B",
        100.0,
        10,
        "ROD",
        "LIMIT",
    )
    .with_mock(true);
    assert_eq!(
        expect_ok(closed.submit_stock_order(&mock_order).await, "mock submit")
            .status
            .as_deref(),
        Some("SUBMITTED")
    );

    let open = tw_live_client(&server);
    assert!(open.live_write_gate_open());
    let live_order = OrderRequest::new(
        "C-LIVE",
        "S98875005091",
        "2330",
        "B",
        500.0,
        10,
        "ROD",
        "LIMIT",
    );
    assert_eq!(
        expect_ok(open.submit_stock_order(&live_order).await, "live submit")
            .status
            .as_deref(),
        Some("SUBMITTED")
    );

    let requests = server.received_requests().await.expect("recorded requests");
    assert_eq!(requests.len(), 2);
    for request in &requests {
        assert_eq!(request.method.as_str(), "POST");
        assert_eq!(request.url.path(), "/api/v1/orders/stock");
    }
    assert_eq!(
        String::from_utf8(requests[0].body.clone()).expect("utf8 body"),
        r#"{"client_order_id":"C-MOCK","action":"new","account":"MOCK-TEST","stk_code":"2330","side":"B","price":100.0,"quantity":10,"time_in_force":"ROD","price_flag":"LIMIT","mock":true}"#
    );
    assert_eq!(
        String::from_utf8(requests[1].body.clone()).expect("utf8 body"),
        r#"{"client_order_id":"C-LIVE","action":"new","account":"S98875005091","stk_code":"2330","side":"B","price":500.0,"quantity":10,"time_in_force":"ROD","price_flag":"LIMIT"}"#
    );
    for request in &requests {
        let body = String::from_utf8(request.body.clone()).expect("utf8 body");
        assert!(
            !body.contains("route_key"),
            "order body must not add route_key: {body}"
        );
        assert!(
            !body.contains("subaccount_id"),
            "order body must not add subaccount_id: {body}"
        );
    }
}
