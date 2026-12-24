#![cfg(feature = "client-ft")]
//! M11 / D188/D176 S1-C TDD red tests for `FtClient` typed lifecycle:
//! order states, partial fills, remaining/delta helpers, typed replace /
//! routed cancel, write gate and idempotency fail-closed behavior.
//!
//! Contract basis: `TODO-M11.md` §0/T1–T3, `PLAN.md` M11,
//! `docs/ft-client-contract.md` (client contract proposal for the parallel
//! `stock_broker_ft_server` replace/cancel_routed endpoints) and
//! `docs/ft-client-api.md`.
//!
//! All tests are local-only: a local wiremock server, synthetic fixtures,
//! no real credentials, no broker network and no real money.

use std::collections::VecDeque;
use std::sync::{Arc, Mutex};

use broker_client::client::ft::{
    BROKER_FT_SIM, CURRENCY_CNY, CancelOrderRequest, CancelOrderResponse, FtOrderState,
    MARKET_CN_SZSE, ORDER_SIDE_BUY, ORDER_STATUS_CANCELLED, ORDER_STATUS_FILLED,
    ORDER_STATUS_PARTIALLY_FILLED, ORDER_STATUS_REJECTED, ORDER_STATUS_SUBMITTED,
    ORDER_STATUS_UNSPECIFIED, ORDER_TYPE_LIMIT, OrderUpdate, QueryOrderResponse,
    ReplaceOrderRequest, ReplaceOrderResponse,
};
use broker_client::{ClientConfig, Error, FtClient, FtOrderQuery, FtSymbol, SubmitOrderRequest};
use serde_json::{Value, json};
use wiremock::matchers::{body_json, header, method, path, query_param};
use wiremock::{Mock, MockServer, Request, ResponseTemplate};

fn test_client(server: &MockServer) -> FtClient {
    FtClient::new(
        ClientConfig::ft_default()
            .base_url(server.uri())
            .token("ft-token")
            .retry(0),
    )
}

fn write_client(server: &MockServer) -> FtClient {
    test_client(server).with_allow_writes(true)
}

fn sample_submit_request() -> SubmitOrderRequest {
    SubmitOrderRequest {
        client_order_id: "C20261224-001".to_owned(),
        symbol: FtSymbol {
            market: MARKET_CN_SZSE.to_owned(),
            code: "000001".to_owned(),
        },
        side: ORDER_SIDE_BUY.to_owned(),
        price_e8: 1_050_000_000,
        quantity_e8: 10_000_000_000,
        order_type: ORDER_TYPE_LIMIT.to_owned(),
        attempt: 0,
        dry_run: true,
        parent_id: None,
        child_id: None,
        currency: CURRENCY_CNY.to_owned(),
    }
}

fn replace_request(new_key: &str) -> ReplaceOrderRequest {
    ReplaceOrderRequest {
        client_order_id: new_key.to_owned(),
        new_price_e8: Some(1_060_000_000),
        new_quantity_e8: None,
        attempt: Some(1),
        reason: Some("requote".to_owned()),
    }
}

fn order_update_json(id: &str, status: &str, filled_e8: i64, avg_e8: Option<i64>) -> Value {
    let mut value = json!({
        "client_order_id": id,
        "status": status,
        "filled_quantity_e8": filled_e8,
        "ts_ms": 1_765_950_000_000_i64,
    });
    if let Some(avg) = avg_e8 {
        value["filled_avg_price_e8"] = json!(avg);
    }
    value
}

fn query_json(id: &str, status: &str, filled_e8: Option<i64>, avg_e8: Option<i64>) -> Value {
    let mut value = json!({
        "client_order_id": id,
        "status": status,
        "ts_ms": 1_765_950_000_000_i64,
        "currency": CURRENCY_CNY,
    });
    if let Some(filled) = filled_e8 {
        value["filled_quantity_e8"] = json!(filled);
    }
    if let Some(avg) = avg_e8 {
        value["filled_avg_price_e8"] = json!(avg);
    }
    value
}

fn parse_order_update(value: Value) -> OrderUpdate {
    serde_json::from_value(value).expect("OrderUpdate fixture must deserialize")
}

fn parse_query(value: Value) -> QueryOrderResponse {
    serde_json::from_value(value).expect("QueryOrderResponse fixture must deserialize")
}

fn replace_response_json(client_order_id: &str, replaced_client_order_id: &str) -> Value {
    json!({
        "client_order_id": client_order_id,
        "replaced_client_order_id": replaced_client_order_id,
        "accepted": true,
        "replayed": false,
        "status": ORDER_STATUS_SUBMITTED,
        "status_text": "6111",
        "filled_quantity_e8": 0,
        "filled_avg_price_e8": null,
        "order_no": "12346",
        "http_status": 200,
        "code": "0",
        "message": "replaced",
        "ts_ms": 1_765_950_000_456_i64,
        "currency": CURRENCY_CNY,
        "future_replace_field": "kept"
    })
}

// ---------------------------------------------------------------------------
// T1 — `FtOrderState` parse / final / partial / working matrix
// ---------------------------------------------------------------------------

#[test]
fn ft_order_state_parse_accepts_case_and_whitespace_tolerant_codes() {
    let cases = [
        (ORDER_STATUS_SUBMITTED, FtOrderState::Submitted),
        (ORDER_STATUS_PARTIALLY_FILLED, FtOrderState::PartiallyFilled),
        (ORDER_STATUS_FILLED, FtOrderState::Filled),
        (ORDER_STATUS_CANCELLED, FtOrderState::Cancelled),
        (ORDER_STATUS_REJECTED, FtOrderState::Rejected),
        (ORDER_STATUS_UNSPECIFIED, FtOrderState::Unspecified),
        (
            "  ORDER_STATUS_PARTIALLY_FILLED  ",
            FtOrderState::PartiallyFilled,
        ),
        ("order_status_filled", FtOrderState::Filled),
        ("\tORDER_STATUS_SUBMITTED\n", FtOrderState::Submitted),
        ("Order_Status_Cancelled", FtOrderState::Cancelled),
        ("  order_status_rejected ", FtOrderState::Rejected),
        ("ORDER_STATUS_unspecified", FtOrderState::Unspecified),
    ];
    for (raw, expected) in cases {
        assert_eq!(
            FtOrderState::parse(raw),
            Some(expected),
            "parse({raw:?}) must resolve to {expected:?}"
        );
    }
}

#[test]
fn ft_order_state_parse_returns_none_for_empty_and_unknown_codes() {
    for raw in [
        "",
        "   ",
        "\t\n",
        "ORDER_STATUS_UNKNOWN",
        "ORDER_STATUS_",
        "UNKNOWN",
        "6113",
        "ORDER_STATUS_SUBMITTED_EXTRA",
    ] {
        assert_eq!(
            FtOrderState::parse(raw),
            None,
            "parse({raw:?}) must be None fail-closed"
        );
    }
}

#[test]
fn ft_order_state_predicates_matrix() {
    // (state, is_final, is_partially_filled, is_working)
    let cases = [
        (FtOrderState::Submitted, false, false, true),
        (FtOrderState::PartiallyFilled, false, true, true),
        (FtOrderState::Filled, true, false, false),
        (FtOrderState::Cancelled, true, false, false),
        (FtOrderState::Rejected, true, false, false),
        (FtOrderState::Unspecified, false, false, false),
    ];
    for (state, is_final, is_partially_filled, is_working) in cases {
        assert_eq!(state.is_final(), is_final, "{state:?}.is_final()");
        assert_eq!(
            state.is_partially_filled(),
            is_partially_filled,
            "{state:?}.is_partially_filled()"
        );
        assert_eq!(state.is_working(), is_working, "{state:?}.is_working()");
    }
}

// ---------------------------------------------------------------------------
// T1 — `OrderUpdate` typed helpers
// ---------------------------------------------------------------------------

#[test]
fn order_update_state_and_is_final_matrix() {
    // (status, state, is_final, is_partially_filled)
    let cases = [
        (
            ORDER_STATUS_SUBMITTED,
            Some(FtOrderState::Submitted),
            false,
            false,
        ),
        (
            ORDER_STATUS_PARTIALLY_FILLED,
            Some(FtOrderState::PartiallyFilled),
            false,
            true,
        ),
        (ORDER_STATUS_FILLED, Some(FtOrderState::Filled), true, false),
        (
            ORDER_STATUS_CANCELLED,
            Some(FtOrderState::Cancelled),
            true,
            false,
        ),
        (
            ORDER_STATUS_REJECTED,
            Some(FtOrderState::Rejected),
            true,
            false,
        ),
        (
            ORDER_STATUS_UNSPECIFIED,
            Some(FtOrderState::Unspecified),
            false,
            false,
        ),
        ("", None, false, false),
        ("   ", None, false, false),
        ("mystery-status", None, false, false),
        ("6113", None, false, false),
    ];
    for (status, state, is_final, is_partially_filled) in cases {
        let update = parse_order_update(order_update_json("C1", status, 0, None));
        assert_eq!(
            update.status, status,
            "raw status must stay verbatim for {status:?}"
        );
        assert_eq!(update.state(), state, "state for status {status:?}");
        assert_eq!(
            update.is_final(),
            is_final,
            "is_final fail-closed for status {status:?}"
        );
        assert_eq!(
            update.is_partially_filled(),
            is_partially_filled,
            "is_partially_filled for status {status:?}"
        );
    }
}

#[test]
fn order_update_filled_quantity_helper_uses_option_semantics() {
    let zero = parse_order_update(order_update_json("C1", ORDER_STATUS_SUBMITTED, 0, None));
    assert_eq!(zero.filled_quantity_e8(), Some(0));

    let partial = parse_order_update(order_update_json(
        "C2",
        ORDER_STATUS_PARTIALLY_FILLED,
        400,
        Some(1_050_000_000),
    ));
    assert_eq!(partial.filled_quantity_e8(), Some(400));

    let negative = parse_order_update(order_update_json(
        "C3",
        ORDER_STATUS_PARTIALLY_FILLED,
        -1,
        Some(1_050_000_000),
    ));
    assert_eq!(
        negative.filled_quantity_e8(),
        None,
        "negative filled quantity must fail closed"
    );
}

#[test]
fn order_update_remaining_quantity_rejects_invalid_inputs() {
    let partial = parse_order_update(order_update_json(
        "C1",
        ORDER_STATUS_PARTIALLY_FILLED,
        400,
        Some(1_050_000_000),
    ));
    assert_eq!(partial.remaining_quantity_e8(1_000), Some(600));
    assert_eq!(partial.remaining_quantity_e8(400), Some(0));
    assert_eq!(partial.remaining_quantity_e8(0), None);
    assert_eq!(partial.remaining_quantity_e8(-100), None);
    assert_eq!(partial.remaining_quantity_e8(399), None, "filled > ordered");

    let negative = parse_order_update(order_update_json(
        "C2",
        ORDER_STATUS_PARTIALLY_FILLED,
        -1,
        None,
    ));
    assert_eq!(negative.remaining_quantity_e8(1_000), None);
}

#[test]
fn order_update_filled_delta_is_monotonic_fail_closed() {
    let working = parse_order_update(order_update_json("C1", ORDER_STATUS_SUBMITTED, 0, None));
    assert_eq!(working.filled_delta_e8(0), Some(0));

    let partial = parse_order_update(order_update_json(
        "C1",
        ORDER_STATUS_PARTIALLY_FILLED,
        400,
        Some(1_050_000_000),
    ));
    assert_eq!(partial.filled_delta_e8(0), Some(400));
    assert_eq!(partial.filled_delta_e8(250), Some(150));
    assert_eq!(partial.filled_delta_e8(400), Some(0));
    assert_eq!(partial.filled_delta_e8(401), None, "filled regression");
    assert_eq!(partial.filled_delta_e8(-1), None, "negative previous");

    let negative = parse_order_update(order_update_json(
        "C2",
        ORDER_STATUS_PARTIALLY_FILLED,
        -5,
        None,
    ));
    assert_eq!(negative.filled_delta_e8(0), None);
}

#[test]
fn order_update_additive_fields_default_none_and_stay_typed() {
    let legacy = parse_order_update(order_update_json("C1", ORDER_STATUS_SUBMITTED, 0, None));
    assert_eq!(legacy.quantity_e8, None);
    assert_eq!(legacy.remaining_quantity_e8, None);
    assert!(legacy.extra.get("quantity_e8").is_none());
    assert!(legacy.extra.get("remaining_quantity_e8").is_none());
    let serialized = serde_json::to_value(&legacy).unwrap();
    assert!(serialized.get("quantity_e8").is_none());
    assert!(serialized.get("remaining_quantity_e8").is_none());

    let mut raw = order_update_json(
        "C2",
        ORDER_STATUS_PARTIALLY_FILLED,
        400,
        Some(1_050_000_000),
    );
    raw["quantity_e8"] = json!(1_000);
    raw["remaining_quantity_e8"] = json!(600);
    raw["future_field"] = json!("kept");
    let typed = parse_order_update(raw);
    assert_eq!(typed.quantity_e8, Some(1_000));
    assert_eq!(typed.remaining_quantity_e8, Some(600));
    assert!(typed.extra.get("quantity_e8").is_none());
    assert!(typed.extra.get("remaining_quantity_e8").is_none());
    assert_eq!(typed.extra["future_field"], "kept");
    let serialized = serde_json::to_value(&typed).unwrap();
    assert_eq!(serialized["quantity_e8"], 1_000);
    assert_eq!(serialized["remaining_quantity_e8"], 600);
    assert_eq!(serialized["future_field"], "kept");
}

// ---------------------------------------------------------------------------
// T1 — `QueryOrderResponse` typed helpers
// ---------------------------------------------------------------------------

#[test]
fn query_order_response_state_and_is_final_matrix() {
    let cases = [
        (
            ORDER_STATUS_SUBMITTED,
            Some(FtOrderState::Submitted),
            false,
            false,
        ),
        (
            ORDER_STATUS_PARTIALLY_FILLED,
            Some(FtOrderState::PartiallyFilled),
            false,
            true,
        ),
        (ORDER_STATUS_FILLED, Some(FtOrderState::Filled), true, false),
        (
            ORDER_STATUS_CANCELLED,
            Some(FtOrderState::Cancelled),
            true,
            false,
        ),
        (
            ORDER_STATUS_REJECTED,
            Some(FtOrderState::Rejected),
            true,
            false,
        ),
        (
            ORDER_STATUS_UNSPECIFIED,
            Some(FtOrderState::Unspecified),
            false,
            false,
        ),
        ("", None, false, false),
        ("   ", None, false, false),
        ("unknown-broker-status", None, false, false),
    ];
    for (status, state, is_final, is_partially_filled) in cases {
        let response = parse_query(query_json("C1", status, Some(0), None));
        assert_eq!(response.state(), state, "state for status {status:?}");
        assert_eq!(
            response.is_final(),
            is_final,
            "is_final fail-closed for status {status:?}"
        );
        assert_eq!(
            response.is_partially_filled(),
            is_partially_filled,
            "is_partially_filled for status {status:?}"
        );
    }
}

#[test]
fn query_order_response_filled_helpers_fail_closed() {
    let missing = parse_query(query_json("C1", ORDER_STATUS_SUBMITTED, None, None));
    assert_eq!(missing.filled_quantity_e8(), None);
    assert_eq!(missing.remaining_quantity_e8(1_000), None);
    assert_eq!(missing.filled_delta_e8(0), None);

    let negative = parse_query(query_json(
        "C2",
        ORDER_STATUS_PARTIALLY_FILLED,
        Some(-1),
        Some(1_050_000_000),
    ));
    assert_eq!(negative.filled_quantity_e8(), None);
    assert_eq!(negative.remaining_quantity_e8(1_000), None);
    assert_eq!(negative.filled_delta_e8(0), None);

    let partial = parse_query(query_json(
        "C3",
        ORDER_STATUS_PARTIALLY_FILLED,
        Some(400),
        Some(1_050_000_000),
    ));
    assert_eq!(partial.filled_quantity_e8(), Some(400));
    assert_eq!(partial.remaining_quantity_e8(1_000), Some(600));
    assert_eq!(partial.remaining_quantity_e8(400), Some(0));
    assert_eq!(partial.remaining_quantity_e8(0), None);
    assert_eq!(partial.remaining_quantity_e8(-1), None);
    assert_eq!(partial.remaining_quantity_e8(399), None, "filled > ordered");
    assert_eq!(partial.filled_delta_e8(0), Some(400));
    assert_eq!(partial.filled_delta_e8(250), Some(150));
    assert_eq!(partial.filled_delta_e8(400), Some(0));
    assert_eq!(partial.filled_delta_e8(401), None, "regression");
    assert_eq!(partial.filled_delta_e8(-1), None, "negative previous");
}

#[test]
fn query_order_response_additive_fields_default_none_and_stay_typed() {
    let legacy = parse_query(query_json("C1", ORDER_STATUS_SUBMITTED, Some(0), None));
    assert_eq!(legacy.quantity_e8, None);
    assert_eq!(legacy.remaining_quantity_e8, None);
    assert!(legacy.extra.get("quantity_e8").is_none());
    assert!(legacy.extra.get("remaining_quantity_e8").is_none());
    let serialized = serde_json::to_value(&legacy).unwrap();
    assert!(serialized.get("quantity_e8").is_none());
    assert!(serialized.get("remaining_quantity_e8").is_none());

    let mut raw = query_json(
        "C2",
        ORDER_STATUS_PARTIALLY_FILLED,
        Some(400),
        Some(1_050_000_000),
    );
    raw["quantity_e8"] = json!(1_000);
    raw["remaining_quantity_e8"] = json!(600);
    raw["future_field"] = json!("kept");
    let typed = parse_query(raw);
    assert_eq!(typed.quantity_e8, Some(1_000));
    assert_eq!(typed.remaining_quantity_e8, Some(600));
    assert!(typed.extra.get("quantity_e8").is_none());
    assert!(typed.extra.get("remaining_quantity_e8").is_none());
    assert_eq!(typed.extra["future_field"], "kept");
    let serialized = serde_json::to_value(&typed).unwrap();
    assert_eq!(serialized["quantity_e8"], 1_000);
    assert_eq!(serialized["remaining_quantity_e8"], 600);
}

// ---------------------------------------------------------------------------
// T2 — `ReplaceOrderRequest` / `ReplaceOrderResponse` serde models
// ---------------------------------------------------------------------------

#[test]
fn replace_order_request_defaults_and_serde() {
    let default = ReplaceOrderRequest::default();
    assert_eq!(default.client_order_id, "");
    assert_eq!(default.new_price_e8, None);
    assert_eq!(default.new_quantity_e8, None);
    assert_eq!(default.attempt, None);
    assert_eq!(default.reason, None);

    let full = ReplaceOrderRequest {
        client_order_id: "C20261224-001-r1".to_owned(),
        new_price_e8: Some(1_060_000_000),
        new_quantity_e8: Some(5_000_000_000),
        attempt: Some(1),
        reason: Some("requote".to_owned()),
    };
    let value = serde_json::to_value(&full).unwrap();
    assert_eq!(
        value,
        json!({
            "client_order_id": "C20261224-001-r1",
            "new_price_e8": 1_060_000_000_i64,
            "new_quantity_e8": 5_000_000_000_i64,
            "attempt": 1,
            "reason": "requote"
        })
    );
    let text = serde_json::to_string(&full).unwrap();
    assert!(!text.contains("schema_version"));
    assert!(!text.contains('.'));

    let minimal = ReplaceOrderRequest {
        client_order_id: "C20261224-001-r1".to_owned(),
        new_price_e8: Some(1_060_000_000),
        new_quantity_e8: None,
        attempt: None,
        reason: None,
    };
    assert_eq!(
        serde_json::to_value(&minimal).unwrap(),
        json!({
            "client_order_id": "C20261224-001-r1",
            "new_price_e8": 1_060_000_000_i64
        })
    );

    let decoded: ReplaceOrderRequest = serde_json::from_value(json!({
        "client_order_id": "C20261224-001-r1",
        "new_quantity_e8": 5_000_000_000_i64,
        "attempt": 2
    }))
    .unwrap();
    assert_eq!(decoded.client_order_id, "C20261224-001-r1");
    assert_eq!(decoded.new_price_e8, None);
    assert_eq!(decoded.new_quantity_e8, Some(5_000_000_000));
    assert_eq!(decoded.attempt, Some(2));
    assert_eq!(decoded.reason, None);
}

#[test]
fn replace_order_response_defaults_serde_and_extra() {
    let minimal: ReplaceOrderResponse = serde_json::from_value(json!({
        "client_order_id": "C20261224-001-r1",
        "accepted": true,
        "status": ORDER_STATUS_SUBMITTED
    }))
    .unwrap();
    assert_eq!(minimal.client_order_id, "C20261224-001-r1");
    assert_eq!(minimal.replaced_client_order_id, None);
    assert!(minimal.accepted);
    assert!(!minimal.replayed, "replayed defaults to false");
    assert_eq!(minimal.status, ORDER_STATUS_SUBMITTED);
    assert_eq!(minimal.status_text, None);
    assert_eq!(minimal.filled_quantity_e8, None);
    assert_eq!(minimal.filled_avg_price_e8, None);
    assert_eq!(minimal.order_no, None);
    assert_eq!(minimal.http_status, None);
    assert_eq!(minimal.code, None);
    assert_eq!(minimal.message, None);
    assert_eq!(minimal.ts_ms, None);
    assert_eq!(minimal.currency, None);
    assert!(minimal.extra.is_empty());

    let serialized = serde_json::to_value(&minimal).unwrap();
    assert_eq!(serialized["client_order_id"], "C20261224-001-r1");
    assert_eq!(serialized["accepted"], true);
    assert_eq!(serialized["replayed"], false);
    assert_eq!(serialized["status"], ORDER_STATUS_SUBMITTED);
    for absent in [
        "replaced_client_order_id",
        "status_text",
        "filled_quantity_e8",
        "filled_avg_price_e8",
        "order_no",
        "http_status",
        "code",
        "message",
        "ts_ms",
        "currency",
    ] {
        assert!(
            serialized.get(absent).is_none(),
            "None field {absent} must be omitted on serialize, got {serialized}"
        );
    }

    let full: ReplaceOrderResponse =
        serde_json::from_value(replace_response_json("C20261224-001-r1", "C20261224-001")).unwrap();
    assert_eq!(full.client_order_id, "C20261224-001-r1");
    assert_eq!(
        full.replaced_client_order_id.as_deref(),
        Some("C20261224-001")
    );
    assert!(full.accepted);
    assert!(!full.replayed);
    assert_eq!(full.status, ORDER_STATUS_SUBMITTED);
    assert_eq!(full.status_text.as_deref(), Some("6111"));
    assert_eq!(full.filled_quantity_e8, Some(0));
    assert_eq!(full.filled_avg_price_e8, None);
    assert_eq!(full.order_no.as_deref(), Some("12346"));
    assert_eq!(full.http_status, Some(200));
    assert_eq!(full.code.as_deref(), Some("0"));
    assert_eq!(full.message.as_deref(), Some("replaced"));
    assert_eq!(full.ts_ms, Some(1_765_950_000_456));
    assert_eq!(full.currency.as_deref(), Some(CURRENCY_CNY));
    assert_eq!(full.extra["future_replace_field"], "kept");
    assert!(full.extra.get("accepted").is_none());
    assert!(full.extra.get("replayed").is_none());
    assert!(full.extra.get("replaced_client_order_id").is_none());
}

// ---------------------------------------------------------------------------
// T2 — write gate fail-closed (existing + new write methods)
// ---------------------------------------------------------------------------

#[tokio::test]
async fn write_gate_blocks_all_ft_write_methods_with_zero_http() {
    let server = MockServer::start().await;
    let client = test_client(&server).with_default_account("sim-a");
    assert!(!client.can_write());

    let mut real_submit = sample_submit_request();
    real_submit.dry_run = false;
    let request = replace_request("C1-r1");
    let errors = [
        (
            "submit_order",
            client.submit_order(None, &real_submit).await.unwrap_err(),
        ),
        (
            "submit_order_routed",
            client
                .submit_order_routed("sim-a", &real_submit)
                .await
                .unwrap_err(),
        ),
        (
            "cancel_order",
            client
                .cancel_order(None, "C1", &CancelOrderRequest::default())
                .await
                .unwrap_err(),
        ),
        (
            "replace_order",
            client
                .replace_order(None, "C1", &request)
                .await
                .unwrap_err(),
        ),
        (
            "replace_order_routed",
            client
                .replace_order_routed("sim-a", "C1", &request)
                .await
                .unwrap_err(),
        ),
        (
            "cancel_order_routed",
            client
                .cancel_order_routed("sim-a", "C1", &CancelOrderRequest::default())
                .await
                .unwrap_err(),
        ),
    ];
    for (name, error) in errors {
        assert!(
            matches!(error, Error::InvalidRequest(_)),
            "{name} must be rejected by the allow_writes=false gate, got {error:?}"
        );
    }
    assert!(
        server.received_requests().await.unwrap().is_empty(),
        "write gate must reject before sending any HTTP request"
    );
}

// ---------------------------------------------------------------------------
// T2 — replace / cancel_routed wiremock positives
// ---------------------------------------------------------------------------

#[tokio::test]
async fn replace_order_posts_encoded_path_account_query_and_parses_response() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/v1/orders/C%2FR1/replace"))
        .and(header("authorization", "Bearer ft-token"))
        .and(body_json(json!({
            "client_order_id": "C/R1-r1",
            "new_price_e8": 1_060_000_000_i64,
            "new_quantity_e8": 5_000_000_000_i64,
            "attempt": 1,
            "reason": "requote"
        })))
        .respond_with(
            ResponseTemplate::new(200).set_body_json(replace_response_json("C/R1-r1", "C/R1")),
        )
        .mount(&server)
        .await;

    let client = write_client(&server);
    let request = ReplaceOrderRequest {
        client_order_id: "C/R1-r1".to_owned(),
        new_price_e8: Some(1_060_000_000),
        new_quantity_e8: Some(5_000_000_000),
        attempt: Some(1),
        reason: Some("requote".to_owned()),
    };
    let response = client
        .replace_order(Some("sim/a"), "C/R1", &request)
        .await
        .unwrap();
    assert_eq!(response.client_order_id, "C/R1-r1");
    assert_eq!(response.replaced_client_order_id.as_deref(), Some("C/R1"));
    assert!(response.accepted);
    assert!(!response.replayed);
    assert_eq!(response.status, ORDER_STATUS_SUBMITTED);
    assert_eq!(response.status_text.as_deref(), Some("6111"));
    assert_eq!(response.filled_quantity_e8, Some(0));
    assert_eq!(response.filled_avg_price_e8, None);
    assert_eq!(response.order_no.as_deref(), Some("12346"));
    assert_eq!(response.http_status, Some(200));
    assert_eq!(response.code.as_deref(), Some("0"));
    assert_eq!(response.message.as_deref(), Some("replaced"));
    assert_eq!(response.ts_ms, Some(1_765_950_000_456));
    assert_eq!(response.currency.as_deref(), Some(CURRENCY_CNY));
    assert_eq!(response.extra["future_replace_field"], "kept");

    let requests = server.received_requests().await.unwrap();
    assert_eq!(requests.len(), 1);
    assert_eq!(requests[0].method.as_str(), "POST");
    assert_eq!(requests[0].url.path(), "/v1/orders/C%2FR1/replace");
    assert_eq!(requests[0].url.query(), Some("account=sim%2Fa"));
}

#[tokio::test]
async fn replace_order_uses_default_account_and_requires_one() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/v1/orders/C1/replace"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "client_order_id": "C1-r1",
            "accepted": true,
            "status": ORDER_STATUS_SUBMITTED
        })))
        .mount(&server)
        .await;

    let no_default = write_client(&server);
    for account in [None, Some("")] {
        let error = no_default
            .replace_order(account, "C1", &replace_request("C1-r1"))
            .await
            .unwrap_err();
        assert!(
            matches!(error, Error::InvalidRequest(_)),
            "missing account {account:?} must be rejected, got {error:?}"
        );
    }
    assert!(server.received_requests().await.unwrap().is_empty());

    let with_default = write_client(&server).with_default_account("sim-a");
    let response = with_default
        .replace_order(None, "C1", &replace_request("C1-r1"))
        .await
        .unwrap();
    assert_eq!(response.client_order_id, "C1-r1");
    assert_eq!(response.replaced_client_order_id, None);
    assert!(response.accepted);
    assert!(!response.replayed);

    let requests = server.received_requests().await.unwrap();
    assert_eq!(requests.len(), 1);
    assert_eq!(requests[0].url.query(), Some("account=sim-a"));
}

#[tokio::test]
async fn replace_order_routed_posts_trimmed_encoded_route_key_without_account() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/v1/orders/C%2FR1/replace"))
        .and(header("authorization", "Bearer ft-token"))
        .and(body_json(json!({
            "client_order_id": "C/R1-r2",
            "new_quantity_e8": 2_000_000_000_i64
        })))
        .respond_with(
            ResponseTemplate::new(200).set_body_json(replace_response_json("C/R1-r2", "C/R1")),
        )
        .mount(&server)
        .await;

    let client = write_client(&server).with_default_account("sim-a");
    let request = ReplaceOrderRequest {
        client_order_id: "C/R1-r2".to_owned(),
        new_price_e8: None,
        new_quantity_e8: Some(2_000_000_000),
        attempt: None,
        reason: None,
    };
    let response = client
        .replace_order_routed("  sim/sub a+1  ", "C/R1", &request)
        .await
        .unwrap();
    assert_eq!(response.client_order_id, "C/R1-r2");
    assert!(response.accepted);

    let requests = server.received_requests().await.unwrap();
    assert_eq!(requests.len(), 1);
    assert_eq!(requests[0].method.as_str(), "POST");
    assert_eq!(requests[0].url.path(), "/v1/orders/C%2FR1/replace");
    assert_eq!(requests[0].url.query(), Some("route_key=sim%2Fsub%20a%2B1"));
    assert!(
        !requests[0]
            .url
            .query()
            .unwrap_or_default()
            .contains("account="),
        "routed replace must never send an account query parameter"
    );
    let body = String::from_utf8(requests[0].body.clone()).unwrap();
    assert!(
        !body.contains("account"),
        "routed replace body must not carry account: {body}"
    );
    assert!(!body.contains("schema_version"));
}

#[tokio::test]
async fn cancel_order_routed_posts_trimmed_encoded_route_key_without_account() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/v1/orders/C%2FR1/cancel"))
        .and(header("authorization", "Bearer ft-token"))
        .and(body_json(json!({"attempt": 2, "reason": "replace_sync"})))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "client_order_id": "C/R1",
            "accepted": true,
            "status": ORDER_STATUS_CANCELLED,
            "status_text": "6111",
            "http_status": 200,
            "code": "0",
            "message": "",
            "ts_ms": 1_765_950_000_456_i64,
            "future_cancel_field": "kept"
        })))
        .mount(&server)
        .await;

    let client = write_client(&server).with_default_account("sim-a");
    let request = CancelOrderRequest {
        attempt: Some(2),
        reason: Some("replace_sync".to_owned()),
    };
    let response: CancelOrderResponse = client
        .cancel_order_routed("  sim/sub a+1  ", "C/R1", &request)
        .await
        .unwrap();
    assert_eq!(response.client_order_id, "C/R1");
    assert!(response.accepted);
    assert_eq!(response.status, ORDER_STATUS_CANCELLED);
    assert_eq!(response.status_text.as_deref(), Some("6111"));
    assert_eq!(response.http_status, Some(200));
    assert_eq!(response.code.as_deref(), Some("0"));
    assert_eq!(response.message.as_deref(), Some(""));
    assert_eq!(response.ts_ms, Some(1_765_950_000_456));
    assert_eq!(response.extra["future_cancel_field"], "kept");

    let requests = server.received_requests().await.unwrap();
    assert_eq!(requests.len(), 1);
    assert_eq!(requests[0].method.as_str(), "POST");
    assert_eq!(requests[0].url.path(), "/v1/orders/C%2FR1/cancel");
    assert_eq!(requests[0].url.query(), Some("route_key=sim%2Fsub%20a%2B1"));
    assert!(
        !requests[0]
            .url
            .query()
            .unwrap_or_default()
            .contains("account="),
        "routed cancel must never send an account query parameter"
    );
}

#[tokio::test]
async fn replace_order_accepts_attempt_boundary_values_and_single_field_change() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/v1/orders/C1/replace"))
        .and(body_json(json!({
            "client_order_id": "C1-r1",
            "new_price_e8": 1_060_000_000_i64,
            "attempt": 4
        })))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "client_order_id": "C1-r1",
            "accepted": true,
            "status": ORDER_STATUS_SUBMITTED
        })))
        .mount(&server)
        .await;
    Mock::given(method("POST"))
        .and(path("/v1/orders/C1/replace"))
        .and(body_json(json!({
            "client_order_id": "C1-r2",
            "new_quantity_e8": 5_000_000_000_i64,
            "attempt": 0,
            "reason": "reduce"
        })))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "client_order_id": "C1-r2",
            "accepted": true,
            "status": ORDER_STATUS_SUBMITTED
        })))
        .mount(&server)
        .await;

    let client = write_client(&server).with_default_account("sim-a");
    let attempt_four = ReplaceOrderRequest {
        client_order_id: "C1-r1".to_owned(),
        new_price_e8: Some(1_060_000_000),
        new_quantity_e8: None,
        attempt: Some(4),
        reason: None,
    };
    let first = client
        .replace_order(None, "C1", &attempt_four)
        .await
        .unwrap();
    assert_eq!(first.client_order_id, "C1-r1");
    assert_eq!(first.replaced_client_order_id, None);
    assert!(first.accepted);
    assert!(!first.replayed);
    assert_eq!(first.status, ORDER_STATUS_SUBMITTED);
    assert_eq!(first.filled_quantity_e8, None);
    assert_eq!(first.http_status, None);

    let quantity_only = ReplaceOrderRequest {
        client_order_id: "C1-r2".to_owned(),
        new_price_e8: None,
        new_quantity_e8: Some(5_000_000_000),
        attempt: Some(0),
        reason: Some("reduce".to_owned()),
    };
    let second = client
        .replace_order_routed("sim-a", "C1", &quantity_only)
        .await
        .unwrap();
    assert_eq!(second.client_order_id, "C1-r2");

    let requests = server.received_requests().await.unwrap();
    assert_eq!(requests.len(), 2);
    assert_eq!(requests[0].url.query(), Some("account=sim-a"));
    assert_eq!(requests[1].url.query(), Some("route_key=sim-a"));
}

#[tokio::test]
async fn replace_order_parses_replayed_and_accepted_false_responses() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/v1/orders/C1/replace"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "client_order_id": "C1-r1",
            "replaced_client_order_id": "C1",
            "accepted": true,
            "replayed": true,
            "status": ORDER_STATUS_PARTIALLY_FILLED,
            "status_text": "6112",
            "filled_quantity_e8": 400,
            "filled_avg_price_e8": 1_050_000_000_i64,
            "order_no": "12346",
            "http_status": 200,
            "code": "0",
            "message": "replayed",
            "ts_ms": 1_765_950_000_999_i64,
            "currency": CURRENCY_CNY
        })))
        .mount(&server)
        .await;
    Mock::given(method("POST"))
        .and(path("/v1/orders/C2/replace"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "client_order_id": "C2-r1",
            "accepted": false,
            "status": ORDER_STATUS_FILLED,
            "status_text": "6113",
            "code": "order_terminal",
            "message": "order already terminal"
        })))
        .mount(&server)
        .await;

    let client = write_client(&server).with_default_account("sim-a");
    let replayed: ReplaceOrderResponse = client
        .replace_order_routed("sim-a", "C1", &replace_request("C1-r1"))
        .await
        .unwrap();
    assert!(replayed.replayed);
    assert!(replayed.accepted);
    assert_eq!(replayed.replaced_client_order_id.as_deref(), Some("C1"));
    assert_eq!(replayed.status, ORDER_STATUS_PARTIALLY_FILLED);
    assert_eq!(replayed.status_text.as_deref(), Some("6112"));
    assert_eq!(replayed.filled_quantity_e8, Some(400));
    assert_eq!(replayed.filled_avg_price_e8, Some(1_050_000_000));
    assert_eq!(replayed.order_no.as_deref(), Some("12346"));
    assert_eq!(replayed.http_status, Some(200));
    assert_eq!(replayed.code.as_deref(), Some("0"));
    assert_eq!(replayed.message.as_deref(), Some("replayed"));
    assert_eq!(replayed.ts_ms, Some(1_765_950_000_999));
    assert_eq!(replayed.currency.as_deref(), Some(CURRENCY_CNY));

    let refused: ReplaceOrderResponse = client
        .replace_order_routed("sim-a", "C2", &replace_request("C2-r1"))
        .await
        .unwrap();
    assert!(!refused.accepted);
    assert!(!refused.replayed);
    assert_eq!(refused.replaced_client_order_id, None);
    assert_eq!(refused.status, ORDER_STATUS_FILLED);
    assert_eq!(refused.status_text.as_deref(), Some("6113"));
    assert_eq!(refused.filled_quantity_e8, None);
    assert_eq!(refused.filled_avg_price_e8, None);
    assert_eq!(refused.order_no, None);
    assert_eq!(refused.http_status, None);
    assert_eq!(refused.code.as_deref(), Some("order_terminal"));
    assert_eq!(refused.message.as_deref(), Some("order already terminal"));
    assert_eq!(refused.ts_ms, None);
    assert_eq!(refused.currency, None);

    let requests = server.received_requests().await.unwrap();
    assert_eq!(requests.len(), 2);
    assert_eq!(requests[0].url.path(), "/v1/orders/C1/replace");
    assert_eq!(requests[1].url.path(), "/v1/orders/C2/replace");
}

#[tokio::test]
async fn cancel_order_routed_parses_accepted_false_replay() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/v1/orders/C1/cancel"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "client_order_id": "C1",
            "accepted": false,
            "status": ORDER_STATUS_CANCELLED,
            "status_text": "6111",
            "http_status": 200,
            "code": "terminal_replay",
            "message": "already cancelled"
        })))
        .mount(&server)
        .await;

    let client = write_client(&server).with_default_account("sim-a");
    let response = client
        .cancel_order_routed("sim-a", "C1", &CancelOrderRequest::default())
        .await
        .unwrap();
    assert!(!response.accepted);
    assert_eq!(response.status, ORDER_STATUS_CANCELLED);
    assert_eq!(response.status_text.as_deref(), Some("6111"));
    assert_eq!(response.http_status, Some(200));
    assert_eq!(response.code.as_deref(), Some("terminal_replay"));
    assert_eq!(response.message.as_deref(), Some("already cancelled"));
    assert_eq!(response.ts_ms, None);

    let requests = server.received_requests().await.unwrap();
    assert_eq!(requests.len(), 1);
    assert_eq!(requests[0].url.path(), "/v1/orders/C1/cancel");
    assert_eq!(requests[0].url.query(), Some("route_key=sim-a"));
    let body = String::from_utf8(requests[0].body.clone()).unwrap();
    assert_eq!(
        body, "{}",
        "CancelOrderRequest::default must serialize to an empty JSON object"
    );
}

// ---------------------------------------------------------------------------
// T2 — request validation fail-closed (zero HTTP)
// ---------------------------------------------------------------------------

#[tokio::test]
async fn replace_order_validates_inputs_before_http() {
    let server = MockServer::start().await;
    let client = write_client(&server).with_default_account("sim-a");

    for bad_new_key in ["", " ", "   \t\n  ", "C1"] {
        let request = ReplaceOrderRequest {
            client_order_id: bad_new_key.to_owned(),
            new_price_e8: Some(1_060_000_000),
            new_quantity_e8: None,
            attempt: Some(1),
            reason: None,
        };
        let error = client
            .replace_order(Some("sim-a"), "C1", &request)
            .await
            .unwrap_err();
        assert!(
            matches!(error, Error::InvalidRequest(_)),
            "bad replace key {bad_new_key:?} must be rejected, got {error:?}"
        );
        let error = client
            .replace_order_routed("sim-a", "C1", &request)
            .await
            .unwrap_err();
        assert!(
            matches!(error, Error::InvalidRequest(_)),
            "routed bad replace key {bad_new_key:?} must be rejected, got {error:?}"
        );
    }

    for bad_original in ["", " ", "   ", "\t\n"] {
        let request = replace_request("C1-r1");
        let error = client
            .replace_order(Some("sim-a"), bad_original, &request)
            .await
            .unwrap_err();
        assert!(
            matches!(error, Error::InvalidRequest(_)),
            "bad original id {bad_original:?} must be rejected, got {error:?}"
        );
        let error = client
            .replace_order_routed("sim-a", bad_original, &request)
            .await
            .unwrap_err();
        assert!(
            matches!(error, Error::InvalidRequest(_)),
            "routed bad original id {bad_original:?} must be rejected, got {error:?}"
        );
    }

    let invalid_requests = [
        ReplaceOrderRequest {
            client_order_id: "C1-r1".to_owned(),
            new_price_e8: None,
            new_quantity_e8: None,
            attempt: None,
            reason: None,
        },
        ReplaceOrderRequest {
            client_order_id: "C1-r1".to_owned(),
            new_price_e8: Some(0),
            new_quantity_e8: None,
            attempt: None,
            reason: None,
        },
        ReplaceOrderRequest {
            client_order_id: "C1-r1".to_owned(),
            new_price_e8: None,
            new_quantity_e8: Some(0),
            attempt: None,
            reason: None,
        },
        ReplaceOrderRequest {
            client_order_id: "C1-r1".to_owned(),
            new_price_e8: Some(-1),
            new_quantity_e8: Some(100),
            attempt: None,
            reason: None,
        },
        ReplaceOrderRequest {
            client_order_id: "C1-r1".to_owned(),
            new_price_e8: Some(100),
            new_quantity_e8: Some(-1),
            attempt: None,
            reason: None,
        },
        ReplaceOrderRequest {
            client_order_id: "C1-r1".to_owned(),
            new_price_e8: Some(0),
            new_quantity_e8: Some(0),
            attempt: None,
            reason: None,
        },
        ReplaceOrderRequest {
            client_order_id: "C1-r1".to_owned(),
            new_price_e8: Some(1_060_000_000),
            new_quantity_e8: None,
            attempt: Some(5),
            reason: None,
        },
        ReplaceOrderRequest {
            client_order_id: "C1-r1".to_owned(),
            new_price_e8: Some(1_060_000_000),
            new_quantity_e8: None,
            attempt: Some(1_000),
            reason: None,
        },
    ];
    for request in &invalid_requests {
        let error = client
            .replace_order(Some("sim-a"), "C1", request)
            .await
            .unwrap_err();
        assert!(
            matches!(error, Error::InvalidRequest(_)),
            "invalid replace request {:?} must be rejected, got {error:?}",
            serde_json::to_value(request).unwrap()
        );
        let error = client
            .replace_order_routed("sim-a", "C1", request)
            .await
            .unwrap_err();
        assert!(
            matches!(error, Error::InvalidRequest(_)),
            "routed invalid replace request {:?} must be rejected, got {error:?}",
            serde_json::to_value(request).unwrap()
        );
    }

    for blank_route_key in ["", " ", "   \t\n  "] {
        let error = client
            .replace_order_routed(blank_route_key, "C1", &replace_request("C1-r1"))
            .await
            .unwrap_err();
        assert!(
            matches!(error, Error::InvalidRequest(_)),
            "blank replace route_key {blank_route_key:?} must be rejected, got {error:?}"
        );
    }

    assert!(
        server.received_requests().await.unwrap().is_empty(),
        "invalid replace requests must be rejected before any HTTP request"
    );
}

#[tokio::test]
async fn cancel_order_routed_validates_blank_route_key_and_id_before_http() {
    let server = MockServer::start().await;
    let client = write_client(&server).with_default_account("sim-a");
    let request = CancelOrderRequest::default();

    for blank_route_key in ["", " ", "   \t\n  "] {
        let error = client
            .cancel_order_routed(blank_route_key, "C1", &request)
            .await
            .unwrap_err();
        assert!(
            matches!(error, Error::InvalidRequest(_)),
            "blank cancel route_key {blank_route_key:?} must be rejected, got {error:?}"
        );
    }
    for blank_id in ["", " ", "   \t\n  "] {
        let error = client
            .cancel_order_routed("sim-a", blank_id, &request)
            .await
            .unwrap_err();
        assert!(
            matches!(error, Error::InvalidRequest(_)),
            "blank cancel order id {blank_id:?} must be rejected, got {error:?}"
        );
    }
    assert!(
        server.received_requests().await.unwrap().is_empty(),
        "invalid cancel_order_routed requests must be rejected before any HTTP request"
    );
}

// ---------------------------------------------------------------------------
// T2 — error mapping, no auto retry, no auto degrade / key rotation
// ---------------------------------------------------------------------------

#[tokio::test]
async fn replace_order_routed_maps_api_errors_without_retry_or_degrade() {
    let cases: [(u16, &str, &str, Value); 4] = [
        (
            409,
            "idempotency_conflict",
            "replace payload differs",
            json!({"client_order_id": "C1-r1"}),
        ),
        (
            403,
            "write_not_approved",
            "write gate not approved",
            Value::Null,
        ),
        (
            422,
            "route_error",
            "route_key resolves to no unique virtual subaccount",
            json!({"route_key": "sim-missing"}),
        ),
        (
            422,
            "limit_exceeded",
            "virtual subaccount daily limit exceeded",
            json!({"limit": 100, "used": 100}),
        ),
    ];

    for (status, expected_code, expected_message, expected_detail) in cases {
        let server = MockServer::start().await;
        let mut error_body = json!({
            "code": expected_code,
            "message": expected_message
        });
        if !expected_detail.is_null() {
            error_body["detail"] = expected_detail.clone();
        }
        Mock::given(method("POST"))
            .and(path("/v1/orders/C1/replace"))
            .respond_with(ResponseTemplate::new(status).set_body_json(json!({"error": error_body})))
            .mount(&server)
            .await;

        let client = write_client(&server).with_default_account("sim-a");
        let error = client
            .replace_order_routed("sim-a", "C1", &replace_request("C1-r1"))
            .await
            .unwrap_err();
        assert!(
            matches!(
                error,
                Error::Api {
                    ref code,
                    ref message,
                    ref detail,
                    status: api_status,
                } if code == expected_code
                    && message == expected_message
                    && detail == &expected_detail
                    && api_status == Some(status)
            ),
            "expected Error::Api {{ code: {expected_code}, status: Some({status}) }}, got {error:?}"
        );
        let requests = server.received_requests().await.unwrap();
        assert_eq!(requests.len(), 1, "replace POST must not be retried");
        assert_eq!(requests[0].url.path(), "/v1/orders/C1/replace");
        assert_eq!(requests[0].url.query(), Some("route_key=sim-a"));
        let body: Value = serde_json::from_slice(&requests[0].body).unwrap();
        assert_eq!(body["client_order_id"], "C1-r1");
        for request in &requests {
            let path = request.url.path();
            assert_ne!(path, "/v1/orders", "must not degrade to submit");
            assert!(
                !path.ends_with("/cancel"),
                "must not degrade to cancel: {path}"
            );
        }
    }
}

#[tokio::test]
async fn cancel_order_routed_maps_api_errors_without_retry_or_degrade() {
    let cases: [(u16, &str, &str); 3] = [
        (409, "idempotency_conflict", "cancel payload differs"),
        (403, "write_not_approved", "write gate not approved"),
        (
            422,
            "route_error",
            "route_key resolves to no unique virtual subaccount",
        ),
    ];

    for (status, expected_code, expected_message) in cases {
        let server = MockServer::start().await;
        Mock::given(method("POST"))
            .and(path("/v1/orders/C1/cancel"))
            .respond_with(ResponseTemplate::new(status).set_body_json(json!({
                "error": {"code": expected_code, "message": expected_message}
            })))
            .mount(&server)
            .await;

        let client = write_client(&server).with_default_account("sim-a");
        let error = client
            .cancel_order_routed("sim-a", "C1", &CancelOrderRequest::default())
            .await
            .unwrap_err();
        assert!(
            matches!(
                error,
                Error::Api {
                    ref code,
                    ref message,
                    ref detail,
                    status: api_status,
                } if code == expected_code
                    && message == expected_message
                    && detail == &Value::Null
                    && api_status == Some(status)
            ),
            "expected Error::Api {{ code: {expected_code}, status: Some({status}) }}, got {error:?}"
        );
        let requests = server.received_requests().await.unwrap();
        assert_eq!(requests.len(), 1, "cancel POST must not be retried");
        assert_eq!(requests[0].url.path(), "/v1/orders/C1/cancel");
        assert_eq!(requests[0].url.query(), Some("route_key=sim-a"));
        for request in &requests {
            assert_ne!(request.url.path(), "/v1/orders");
        }
    }
}

#[tokio::test]
async fn replace_post_5xx_is_not_retried_even_with_retry_configured() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/v1/orders/C1/replace"))
        .respond_with(ResponseTemplate::new(503).set_body_string("upstream unavailable"))
        .mount(&server)
        .await;

    let client = FtClient::new(
        ClientConfig::ft_default()
            .base_url(server.uri())
            .token("ft-token")
            .retry(3),
    )
    .with_allow_writes(true)
    .with_default_account("sim-a");
    let error = client
        .replace_order_routed("sim-a", "C1", &replace_request("C1-r1"))
        .await
        .unwrap_err();
    assert!(
        matches!(
            error,
            Error::Http { status: 503, ref body } if body == "upstream unavailable"
        ),
        "expected Error::Http 503, got {error:?}"
    );
    let requests = server.received_requests().await.unwrap();
    assert_eq!(
        requests.len(),
        1,
        "POST replace must not be auto-retried on 5xx"
    );
    for request in &requests {
        assert_eq!(request.url.path(), "/v1/orders/C1/replace");
    }

    let json_server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/v1/orders/C1/replace"))
        .respond_with(ResponseTemplate::new(500).set_body_json(json!({
            "error": {"code": "internal_error", "message": "server boom"}
        })))
        .mount(&json_server)
        .await;
    let client = FtClient::new(
        ClientConfig::ft_default()
            .base_url(json_server.uri())
            .token("ft-token")
            .retry(3),
    )
    .with_allow_writes(true)
    .with_default_account("sim-a");
    let error = client
        .replace_order_routed("sim-a", "C1", &replace_request("C1-r1"))
        .await
        .unwrap_err();
    assert!(
        matches!(
            error,
            Error::Api {
                ref code,
                ref message,
                status: Some(500),
                ..
            } if code == "internal_error" && message == "server boom"
        ),
        "expected Error::Api internal_error status 500, got {error:?}"
    );
    let json_requests = json_server.received_requests().await.unwrap();
    assert_eq!(
        json_requests.len(),
        1,
        "POST replace must not be auto-retried on 5xx JSON errors"
    );
}

#[tokio::test]
async fn replace_post_transport_failure_is_not_retried_or_degraded() {
    let listener = std::net::TcpListener::bind("127.0.0.1:0").expect("bind ephemeral port");
    let address = listener.local_addr().expect("local address");
    drop(listener);

    let client = FtClient::new(
        ClientConfig::ft_default()
            .base_url(format!("http://{address}"))
            .token("ft-token")
            .retry(3),
    )
    .with_allow_writes(true)
    .with_default_account("sim-a");
    let error = client
        .replace_order_routed("sim-a", "C1", &replace_request("C1-r1"))
        .await
        .unwrap_err();
    assert!(
        matches!(error, Error::Transport(_)),
        "expected Error::Transport for a closed port, got {error:?}"
    );
}

// ---------------------------------------------------------------------------
// T3 — get_order / list_orders fixtures
// ---------------------------------------------------------------------------

#[tokio::test]
async fn get_order_fixture_tracks_partial_fill_increments_to_final() {
    let server = MockServer::start().await;
    let frames = Arc::new(Mutex::new(VecDeque::from([
        query_json("C20261224-001", ORDER_STATUS_SUBMITTED, Some(0), None),
        query_json(
            "C20261224-001",
            ORDER_STATUS_PARTIALLY_FILLED,
            Some(400),
            Some(1_050_000_000),
        ),
        query_json(
            "C20261224-001",
            ORDER_STATUS_PARTIALLY_FILLED,
            Some(700),
            Some(1_051_000_000),
        ),
        query_json(
            "C20261224-001",
            ORDER_STATUS_FILLED,
            Some(1_000),
            Some(1_052_000_000),
        ),
    ])));
    let responder = Arc::clone(&frames);
    Mock::given(method("GET"))
        .and(path("/v1/orders/C20261224%2D001"))
        .respond_with(move |_request: &Request| {
            let frame = responder
                .lock()
                .unwrap()
                .pop_front()
                .expect("get_order fixture sequence exhausted");
            ResponseTemplate::new(200).set_body_json(frame)
        })
        .mount(&server)
        .await;

    let client = test_client(&server);
    let ordered = 1_000_i64;
    let mut watermark = 0_i64;
    // (status, state, is_final, filled, avg_price, delta_from_watermark)
    let steps = [
        (
            ORDER_STATUS_SUBMITTED,
            Some(FtOrderState::Submitted),
            false,
            Some(0_i64),
            None,
            Some(0_i64),
        ),
        (
            ORDER_STATUS_PARTIALLY_FILLED,
            Some(FtOrderState::PartiallyFilled),
            false,
            Some(400),
            Some(1_050_000_000),
            Some(400),
        ),
        (
            ORDER_STATUS_PARTIALLY_FILLED,
            Some(FtOrderState::PartiallyFilled),
            false,
            Some(700),
            Some(1_051_000_000),
            Some(300),
        ),
        (
            ORDER_STATUS_FILLED,
            Some(FtOrderState::Filled),
            true,
            Some(1_000),
            Some(1_052_000_000),
            Some(300),
        ),
    ];
    for (status, state, is_final, filled, avg_price, delta) in steps {
        let order = client.get_order("sim-a", "C20261224-001").await.unwrap();
        assert_eq!(order.status, status);
        assert_eq!(order.state(), state);
        assert_eq!(order.is_final(), is_final);
        assert_eq!(
            order.is_partially_filled(),
            state == Some(FtOrderState::PartiallyFilled)
        );
        assert_eq!(order.filled_quantity_e8(), filled);
        assert_eq!(order.filled_avg_price_e8, avg_price);
        assert_eq!(order.filled_delta_e8(watermark), delta);
        assert_eq!(
            order.remaining_quantity_e8(ordered),
            filled.map(|filled| ordered - filled)
        );
        watermark = filled.expect("fixture always reports filled quantity");
    }

    let requests = server.received_requests().await.unwrap();
    assert_eq!(requests.len(), 4);
    for request in &requests {
        assert_eq!(request.method.as_str(), "GET");
        assert_eq!(request.url.path(), "/v1/orders/C20261224%2D001");
        assert_eq!(request.url.query(), Some("account=sim-a"));
    }
}

#[tokio::test]
async fn list_orders_fixture_partial_increments_and_typed_fields() {
    let server = MockServer::start().await;
    let mut first_partial = order_update_json(
        "C-PARTIAL",
        ORDER_STATUS_PARTIALLY_FILLED,
        400,
        Some(1_050_000_000),
    );
    first_partial["status_text"] = json!("6112");
    first_partial["quantity_e8"] = json!(1_000);
    first_partial["remaining_quantity_e8"] = json!(600);
    let second_partial = order_update_json(
        "C-PARTIAL",
        ORDER_STATUS_PARTIALLY_FILLED,
        700,
        Some(1_051_000_000),
    );
    let submitted = order_update_json("C-PARTIAL", ORDER_STATUS_SUBMITTED, 0, None);
    Mock::given(method("GET"))
        .and(path("/v1/orders"))
        .and(query_param("account", "sim-a"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "orders": [submitted, first_partial, second_partial],
            "future_orders_field": 1
        })))
        .mount(&server)
        .await;

    let client = test_client(&server);
    let orders = client
        .list_orders(&FtOrderQuery::new("sim-a"))
        .await
        .unwrap();
    assert_eq!(orders.len(), 3);

    let working = &orders[0];
    assert_eq!(working.state(), Some(FtOrderState::Submitted));
    assert!(!working.is_final());
    assert!(!working.is_partially_filled());
    assert_eq!(working.quantity_e8, None);
    assert_eq!(working.remaining_quantity_e8, None);
    assert!(working.extra.get("quantity_e8").is_none());
    assert!(working.extra.get("remaining_quantity_e8").is_none());
    assert_eq!(working.remaining_quantity_e8(1_000), Some(1_000));
    assert_eq!(working.filled_delta_e8(0), Some(0));

    let first = &orders[1];
    assert_eq!(first.state(), Some(FtOrderState::PartiallyFilled));
    assert!(!first.is_final());
    assert!(first.is_partially_filled());
    assert_eq!(first.status_text.as_deref(), Some("6112"));
    assert_eq!(first.filled_quantity_e8(), Some(400));
    assert_eq!(first.filled_avg_price_e8, Some(1_050_000_000));
    assert_eq!(first.quantity_e8, Some(1_000));
    assert_eq!(first.remaining_quantity_e8, Some(600));
    assert!(first.extra.get("quantity_e8").is_none());
    assert!(first.extra.get("remaining_quantity_e8").is_none());
    assert_eq!(first.remaining_quantity_e8(1_000), Some(600));
    assert_eq!(first.filled_delta_e8(0), Some(400));

    let second = &orders[2];
    assert_eq!(second.state(), Some(FtOrderState::PartiallyFilled));
    assert!(!second.is_final());
    assert!(second.is_partially_filled());
    assert_eq!(second.filled_quantity_e8(), Some(700));
    assert_eq!(second.filled_avg_price_e8, Some(1_051_000_000));
    assert_eq!(second.quantity_e8, None);
    assert_eq!(second.remaining_quantity_e8, None);
    assert_eq!(second.remaining_quantity_e8(1_000), Some(300));
    assert_eq!(second.filled_delta_e8(400), Some(300));
}

#[tokio::test]
async fn list_orders_fixture_terminal_working_unknown_and_unspecified_states() {
    let server = MockServer::start().await;
    let mut unknown = order_update_json("C-UNKNOWN", "mystery-broker-status", 0, None);
    unknown["status_text"] = json!("6113");
    Mock::given(method("GET"))
        .and(path("/v1/orders"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "orders": [
                order_update_json("C-SUBMITTED", ORDER_STATUS_SUBMITTED, 0, None),
                order_update_json(
                    "C-FILLED",
                    ORDER_STATUS_FILLED,
                    1_000,
                    Some(1_052_000_000)
                ),
                order_update_json(
                    "C-CANCELLED",
                    ORDER_STATUS_CANCELLED,
                    300,
                    Some(1_050_000_000)
                ),
                order_update_json("C-REJECTED", ORDER_STATUS_REJECTED, 0, None),
                order_update_json("C-UNSPECIFIED", ORDER_STATUS_UNSPECIFIED, 0, None),
                unknown,
                order_update_json("C-EMPTY", "", 0, None),
            ]
        })))
        .mount(&server)
        .await;

    let client = test_client(&server);
    let orders = client
        .list_orders(&FtOrderQuery::new("sim-a"))
        .await
        .unwrap();
    assert_eq!(orders.len(), 7);

    assert_eq!(orders[0].state(), Some(FtOrderState::Submitted));
    assert!(!orders[0].is_final());
    assert_eq!(orders[0].remaining_quantity_e8(1_000), Some(1_000));

    assert_eq!(orders[1].state(), Some(FtOrderState::Filled));
    assert!(orders[1].is_final());
    assert_eq!(orders[1].filled_delta_e8(700), Some(300));
    assert_eq!(orders[1].remaining_quantity_e8(1_000), Some(0));

    assert_eq!(orders[2].state(), Some(FtOrderState::Cancelled));
    assert!(orders[2].is_final());
    assert_eq!(orders[2].filled_quantity_e8(), Some(300));
    assert_eq!(orders[2].remaining_quantity_e8(1_000), Some(700));
    assert_eq!(orders[2].filled_delta_e8(0), Some(300));

    assert_eq!(orders[3].state(), Some(FtOrderState::Rejected));
    assert!(orders[3].is_final());
    assert!(!orders[3].is_partially_filled());
    assert_eq!(orders[3].remaining_quantity_e8(1_000), Some(1_000));
    assert_eq!(orders[3].filled_delta_e8(0), Some(0));

    assert_eq!(orders[4].state(), Some(FtOrderState::Unspecified));
    assert!(!orders[4].is_final());
    assert!(!orders[4].is_partially_filled());
    assert_eq!(orders[4].remaining_quantity_e8(1_000), Some(1_000));

    assert_eq!(orders[5].state(), None);
    assert!(!orders[5].is_final());
    assert!(!orders[5].is_partially_filled());
    assert_eq!(orders[5].status_text.as_deref(), Some("6113"));
    assert_eq!(orders[5].remaining_quantity_e8(1_000), Some(1_000));

    assert_eq!(orders[6].state(), None);
    assert!(!orders[6].is_final());
    assert!(!orders[6].is_partially_filled());
}

// ---------------------------------------------------------------------------
// T3 — S1-C consumer fixtures (mock leg, replace sync, fail-closed, parent)
// ---------------------------------------------------------------------------

#[tokio::test]
async fn s1c_consumer_partial_fill_watermark_progression() {
    let server = MockServer::start().await;
    let frames = Arc::new(Mutex::new(VecDeque::from([
        query_json("S1C-MOCK-1", ORDER_STATUS_SUBMITTED, Some(0), None),
        query_json(
            "S1C-MOCK-1",
            ORDER_STATUS_PARTIALLY_FILLED,
            Some(400),
            Some(1_050_000_000),
        ),
        query_json(
            "S1C-MOCK-1",
            ORDER_STATUS_PARTIALLY_FILLED,
            Some(700),
            Some(1_051_000_000),
        ),
        query_json(
            "S1C-MOCK-1",
            ORDER_STATUS_FILLED,
            Some(1_000),
            Some(1_052_000_000),
        ),
        query_json(
            "S1C-MOCK-1",
            ORDER_STATUS_FILLED,
            Some(1_000),
            Some(1_052_000_000),
        ),
    ])));
    let responder = Arc::clone(&frames);
    Mock::given(method("GET"))
        .and(path("/v1/orders/S1C%2DMOCK%2D1"))
        .respond_with(move |_request: &Request| {
            let frame = responder
                .lock()
                .unwrap()
                .pop_front()
                .expect("S1-C mock leg fixture sequence exhausted");
            ResponseTemplate::new(200).set_body_json(frame)
        })
        .mount(&server)
        .await;

    let client = test_client(&server);
    assert!(
        !client.can_write(),
        "S1-C consumer fixture must stay read-only"
    );
    let ordered = 1_000_i64;
    let mut watermark = 0_i64;
    let mut ledger_deltas: Vec<i64> = Vec::new();
    for step in 0..5 {
        let order = client.get_order("sim-a", "S1C-MOCK-1").await.unwrap();
        let filled = order
            .filled_quantity_e8()
            .expect("fixture always reports filled quantity");
        let remaining = order.remaining_quantity_e8(ordered);
        let delta = order.filled_delta_e8(watermark);
        match step {
            0 => {
                assert_eq!(order.state(), Some(FtOrderState::Submitted));
                assert!(!order.is_final());
                assert_eq!(filled, 0);
                assert_eq!(remaining, Some(1_000));
                assert_eq!(delta, Some(0));
            }
            1 => {
                assert_eq!(order.state(), Some(FtOrderState::PartiallyFilled));
                assert!(order.is_partially_filled());
                assert!(!order.is_final());
                assert_eq!(filled, 400);
                assert_eq!(order.filled_avg_price_e8, Some(1_050_000_000));
                assert_eq!(remaining, Some(600));
                assert_eq!(delta, Some(400));
            }
            2 => {
                assert_eq!(order.state(), Some(FtOrderState::PartiallyFilled));
                assert!(!order.is_final());
                assert_eq!(filled, 700);
                assert_eq!(order.filled_avg_price_e8, Some(1_051_000_000));
                assert_eq!(remaining, Some(300));
                assert_eq!(delta, Some(300));
            }
            3 => {
                assert_eq!(order.state(), Some(FtOrderState::Filled));
                assert!(order.is_final());
                assert_eq!(filled, 1_000);
                assert_eq!(order.filled_avg_price_e8, Some(1_052_000_000));
                assert_eq!(remaining, Some(0));
                assert_eq!(delta, Some(300));
            }
            4 => {
                assert_eq!(order.state(), Some(FtOrderState::Filled));
                assert!(order.is_final());
                assert_eq!(filled, 1_000);
                assert_eq!(order.filled_avg_price_e8, Some(1_052_000_000));
                assert_eq!(remaining, Some(0));
                assert_eq!(delta, Some(0), "duplicate final poll must not double count");
            }
            _ => unreachable!("loop covers steps 0..=4"),
        }
        if let Some(delta) = delta {
            if delta > 0 {
                ledger_deltas.push(delta);
                watermark = filled;
            }
        }
    }
    assert_eq!(ledger_deltas, vec![400, 300, 300]);
    assert_eq!(watermark, 1_000);

    let requests = server.received_requests().await.unwrap();
    assert_eq!(requests.len(), 5);
    for request in &requests {
        assert_eq!(request.method.as_str(), "GET");
        assert_eq!(request.url.path(), "/v1/orders/S1C%2DMOCK%2D1");
        assert_eq!(request.url.query(), Some("account=sim-a"));
    }
}

#[tokio::test]
async fn s1c_consumer_cancelled_after_partial_is_terminal_with_remaining() {
    let server = MockServer::start().await;
    let frames = Arc::new(Mutex::new(VecDeque::from([
        query_json(
            "S1C-MOCK-2",
            ORDER_STATUS_PARTIALLY_FILLED,
            Some(400),
            Some(1_050_000_000),
        ),
        query_json(
            "S1C-MOCK-2",
            ORDER_STATUS_CANCELLED,
            Some(400),
            Some(1_050_000_000),
        ),
    ])));
    let responder = Arc::clone(&frames);
    Mock::given(method("GET"))
        .and(path("/v1/orders/S1C%2DMOCK%2D2"))
        .respond_with(move |_request: &Request| {
            let frame = responder
                .lock()
                .unwrap()
                .pop_front()
                .expect("S1-C cancelled leg fixture sequence exhausted");
            ResponseTemplate::new(200).set_body_json(frame)
        })
        .mount(&server)
        .await;

    let client = test_client(&server);
    let ordered = 1_000_i64;
    let partial = client.get_order("sim-a", "S1C-MOCK-2").await.unwrap();
    assert_eq!(partial.state(), Some(FtOrderState::PartiallyFilled));
    assert!(!partial.is_final());
    assert!(partial.is_partially_filled());
    assert_eq!(partial.filled_quantity_e8(), Some(400));
    assert_eq!(partial.remaining_quantity_e8(ordered), Some(600));
    assert_eq!(partial.filled_delta_e8(0), Some(400));

    let cancelled = client.get_order("sim-a", "S1C-MOCK-2").await.unwrap();
    assert_eq!(cancelled.state(), Some(FtOrderState::Cancelled));
    assert!(cancelled.is_final());
    assert!(!cancelled.is_partially_filled());
    assert_eq!(cancelled.filled_quantity_e8(), Some(400));
    assert_eq!(cancelled.remaining_quantity_e8(ordered), Some(600));
    assert_eq!(
        cancelled.filled_delta_e8(400),
        Some(0),
        "cancel sync must not invent a new fill"
    );
    // Terminal: the consumer stops polling/resending; no write API was used.
    assert!(!client.can_write());
    let requests = server.received_requests().await.unwrap();
    assert_eq!(requests.len(), 2);
    for request in &requests {
        assert_eq!(request.method.as_str(), "GET");
    }
}

#[tokio::test]
async fn s1c_consumer_replace_sync_r_key_and_idempotent_replay_no_double_accounting() {
    let server = MockServer::start().await;
    let responses = Arc::new(Mutex::new(VecDeque::from([
        json!({
            "client_order_id": "S1C-MOCK-3-r1",
            "replaced_client_order_id": "S1C-MOCK-3",
            "accepted": true,
            "replayed": false,
            "status": ORDER_STATUS_SUBMITTED,
            "status_text": "6111",
            "filled_quantity_e8": 400,
            "filled_avg_price_e8": 1_050_000_000_i64,
            "order_no": "12347",
            "http_status": 200,
            "code": "0",
            "message": "replaced",
            "ts_ms": 1_765_950_000_700_i64,
            "currency": CURRENCY_CNY
        }),
        json!({
            "client_order_id": "S1C-MOCK-3-r1",
            "replaced_client_order_id": "S1C-MOCK-3",
            "accepted": true,
            "replayed": true,
            "status": ORDER_STATUS_SUBMITTED,
            "status_text": "6111",
            "filled_quantity_e8": 400,
            "filled_avg_price_e8": 1_050_000_000_i64,
            "order_no": "12347",
            "http_status": 200,
            "code": "0",
            "message": "replayed",
            "ts_ms": 1_765_950_000_900_i64,
            "currency": CURRENCY_CNY
        }),
    ])));
    let responder = Arc::clone(&responses);
    Mock::given(method("POST"))
        .and(path("/v1/orders/S1C%2DMOCK%2D3/replace"))
        .respond_with(move |_request: &Request| {
            let body = responder
                .lock()
                .unwrap()
                .pop_front()
                .expect("S1-C replace replay fixture sequence exhausted");
            ResponseTemplate::new(200).set_body_json(body)
        })
        .mount(&server)
        .await;

    let client = write_client(&server).with_default_account("sim-a");
    let request = ReplaceOrderRequest {
        client_order_id: "S1C-MOCK-3-r1".to_owned(),
        new_price_e8: Some(1_070_000_000),
        new_quantity_e8: None,
        attempt: Some(1),
        reason: Some("s1c_replace_sync".to_owned()),
    };
    let mut applied = 0_u32;
    for replay_expected in [false, true] {
        let response = client
            .replace_order_routed("sim-c", "S1C-MOCK-3", &request)
            .await
            .unwrap();
        assert_eq!(response.client_order_id, "S1C-MOCK-3-r1");
        assert_eq!(
            response.replaced_client_order_id.as_deref(),
            Some("S1C-MOCK-3")
        );
        assert!(response.accepted);
        assert_eq!(response.replayed, replay_expected);
        if !response.replayed && response.accepted {
            applied += 1;
        }
    }
    assert_eq!(
        applied, 1,
        "replayed=true must not be double-counted by the consumer"
    );

    let requests = server.received_requests().await.unwrap();
    assert_eq!(requests.len(), 2);
    for request in &requests {
        assert_eq!(request.method.as_str(), "POST");
        assert_eq!(request.url.path(), "/v1/orders/S1C%2DMOCK%2D3/replace");
        assert_eq!(request.url.query(), Some("route_key=sim-c"));
        let body: Value = serde_json::from_slice(&request.body).unwrap();
        assert_eq!(
            body["client_order_id"], "S1C-MOCK-3-r1",
            "replace sync must reuse the same deterministic -r1 key"
        );
        assert_eq!(body["new_price_e8"], 1_070_000_000_i64);
        assert_eq!(body["attempt"], 1);
    }
}

#[tokio::test]
async fn s1c_consumer_replace_conflict_does_not_rotate_key_or_degrade() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/v1/orders/S1C%2DMOCK%2D5/replace"))
        .respond_with(ResponseTemplate::new(409).set_body_json(json!({
            "error": {
                "code": "idempotency_conflict",
                "message": "payload differs for replace key",
                "detail": {"client_order_id": "S1C-MOCK-5-r1"}
            }
        })))
        .mount(&server)
        .await;

    let client = write_client(&server).with_default_account("sim-a");
    let request = ReplaceOrderRequest {
        client_order_id: "S1C-MOCK-5-r1".to_owned(),
        new_price_e8: Some(1_070_000_000),
        new_quantity_e8: None,
        attempt: Some(1),
        reason: Some("s1c_replace_sync".to_owned()),
    };
    let error = client
        .replace_order_routed("sim-c", "S1C-MOCK-5", &request)
        .await
        .unwrap_err();
    assert!(
        matches!(
            error,
            Error::Api {
                ref code,
                status: Some(409),
                ..
            } if code == "idempotency_conflict"
        ),
        "expected 409 idempotency_conflict, got {error:?}"
    );

    let requests = server.received_requests().await.unwrap();
    assert_eq!(
        requests.len(),
        1,
        "idempotency conflict must not retry with another key"
    );
    assert_eq!(requests[0].url.path(), "/v1/orders/S1C%2DMOCK%2D5/replace");
    assert_eq!(requests[0].url.query(), Some("route_key=sim-c"));
    let body: Value = serde_json::from_slice(&requests[0].body).unwrap();
    assert_eq!(
        body["client_order_id"], "S1C-MOCK-5-r1",
        "client must not rotate the replace key"
    );
    assert_eq!(body["attempt"], 1);
    for request in &requests {
        assert_ne!(request.url.path(), "/v1/orders");
        assert!(!request.url.path().ends_with("/cancel"));
    }
}

#[tokio::test]
async fn s1c_consumer_unknown_and_regressing_status_fail_closed() {
    let server = MockServer::start().await;
    let mut unspecified = query_json("S1C-MOCK-4", ORDER_STATUS_UNSPECIFIED, Some(0), None);
    unspecified["status_text"] = json!("6113");
    let mut unknown = query_json("S1C-MOCK-4", "BROKER_AMBIGUOUS", Some(350), None);
    unknown["status_text"] = json!("9999");
    let mut overfilled = query_json(
        "S1C-MOCK-4",
        ORDER_STATUS_PARTIALLY_FILLED,
        Some(1_200),
        Some(1_050_000_000),
    );
    overfilled["quantity_e8"] = json!(1_000);

    let frames = Arc::new(Mutex::new(VecDeque::from([
        query_json(
            "S1C-MOCK-4",
            ORDER_STATUS_PARTIALLY_FILLED,
            Some(400),
            Some(1_050_000_000),
        ),
        unspecified,
        unknown,
        overfilled,
    ])));
    let responder = Arc::clone(&frames);
    Mock::given(method("GET"))
        .and(path("/v1/orders/S1C%2DMOCK%2D4"))
        .respond_with(move |_request: &Request| {
            let frame = responder
                .lock()
                .unwrap()
                .pop_front()
                .expect("S1-C unknown status fixture sequence exhausted");
            ResponseTemplate::new(200).set_body_json(frame)
        })
        .mount(&server)
        .await;

    let client = test_client(&server);
    let first = client.get_order("sim-a", "S1C-MOCK-4").await.unwrap();
    assert_eq!(first.state(), Some(FtOrderState::PartiallyFilled));
    assert_eq!(first.filled_delta_e8(0), Some(400));
    let watermark = 400_i64;

    let unspecified = client.get_order("sim-a", "S1C-MOCK-4").await.unwrap();
    assert_eq!(unspecified.state(), Some(FtOrderState::Unspecified));
    assert!(
        !unspecified.is_final(),
        "UNSPECIFIED must fail closed as non-terminal"
    );
    assert!(!unspecified.is_partially_filled());
    assert_eq!(unspecified.status_text.as_deref(), Some("6113"));
    assert_eq!(
        unspecified.filled_delta_e8(watermark),
        None,
        "filled regression must fail closed instead of producing a negative delta"
    );

    let unknown = client.get_order("sim-a", "S1C-MOCK-4").await.unwrap();
    assert_eq!(unknown.state(), None);
    assert!(
        !unknown.is_final(),
        "unknown status must fail closed as non-terminal"
    );
    assert!(!unknown.is_partially_filled());
    assert_eq!(unknown.status_text.as_deref(), Some("9999"));
    assert_eq!(
        unknown.filled_delta_e8(watermark),
        None,
        "350 < watermark 400 must fail closed"
    );

    let overflow = client.get_order("sim-a", "S1C-MOCK-4").await.unwrap();
    assert_eq!(overflow.state(), Some(FtOrderState::PartiallyFilled));
    assert!(!overflow.is_final());
    assert_eq!(overflow.filled_quantity_e8(), Some(1_200));
    assert_eq!(
        overflow.remaining_quantity_e8(1_000),
        None,
        "filled > ordered must not fabricate a remaining quantity"
    );
    assert_eq!(overflow.remaining_quantity_e8(0), None);
    assert_eq!(overflow.remaining_quantity_e8(-10), None);
    assert_eq!(
        overflow.filled_delta_e8(1_300),
        None,
        "regression 1_200 < previous 1_300 must fail closed"
    );

    let requests = server.received_requests().await.unwrap();
    assert_eq!(requests.len(), 4);
    for request in &requests {
        assert_eq!(request.method.as_str(), "GET");
    }
}

#[tokio::test]
async fn s1c_parent_order_control_observation_is_read_only() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/v1/orders"))
        .and(query_param("account", "sim-c"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "orders": [
                {
                    "parent_id": "P-S1C-20261224-001",
                    "child_id": "CH-1",
                    "client_order_id": "S1C-CH-1",
                    "status": ORDER_STATUS_PARTIALLY_FILLED,
                    "status_text": "6112",
                    "filled_quantity_e8": 400,
                    "filled_avg_price_e8": 1_050_000_000_i64,
                    "quantity_e8": 1_000,
                    "remaining_quantity_e8": 600,
                    "source": BROKER_FT_SIM,
                    "ts_ms": 1_765_950_001_000_i64
                },
                {
                    "parent_id": "P-S1C-20261224-001",
                    "child_id": "CH-2",
                    "client_order_id": "S1C-CH-2",
                    "status": ORDER_STATUS_FILLED,
                    "filled_quantity_e8": 500,
                    "filled_avg_price_e8": 1_051_000_000_i64,
                    "quantity_e8": 500,
                    "remaining_quantity_e8": 0,
                    "source": BROKER_FT_SIM,
                    "ts_ms": 1_765_950_002_000_i64
                }
            ]
        })))
        .mount(&server)
        .await;

    let client = test_client(&server);
    assert!(
        !client.can_write(),
        "parent order observation must use a read-only client"
    );
    let orders = client
        .list_orders(&FtOrderQuery::new("sim-c"))
        .await
        .unwrap();
    assert_eq!(orders.len(), 2);
    let parent_id = "P-S1C-20261224-001";
    assert!(
        orders
            .iter()
            .all(|order| order.parent_id.as_deref() == Some(parent_id)),
        "parent linkage must stay verbatim for read-only parent observation"
    );
    assert_eq!(orders[0].child_id.as_deref(), Some("CH-1"));
    assert_eq!(orders[0].client_order_id, "S1C-CH-1");
    assert_eq!(orders[0].state(), Some(FtOrderState::PartiallyFilled));
    assert!(!orders[0].is_final());
    assert_eq!(orders[0].filled_quantity_e8(), Some(400));
    assert_eq!(orders[0].quantity_e8, Some(1_000));
    assert_eq!(orders[0].remaining_quantity_e8, Some(600));
    assert_eq!(orders[0].remaining_quantity_e8(1_000), Some(600));
    assert_eq!(orders[0].source.as_deref(), Some(BROKER_FT_SIM));

    assert_eq!(orders[1].child_id.as_deref(), Some("CH-2"));
    assert_eq!(orders[1].client_order_id, "S1C-CH-2");
    assert_eq!(orders[1].state(), Some(FtOrderState::Filled));
    assert!(orders[1].is_final());
    assert_eq!(orders[1].filled_quantity_e8(), Some(500));
    assert_eq!(orders[1].remaining_quantity_e8, Some(0));
    assert_eq!(orders[1].remaining_quantity_e8(500), Some(0));

    let requests = server.received_requests().await.unwrap();
    assert_eq!(requests.len(), 1);
    assert_eq!(requests[0].method.as_str(), "GET");
    assert_eq!(requests[0].url.path(), "/v1/orders");
    assert_eq!(requests[0].url.query(), Some("account=sim-c"));
    assert!(
        requests
            .iter()
            .all(|request| request.method.as_str() == "GET"),
        "parent order control observation must not issue any write request"
    );
}

// ---------------------------------------------------------------------------
// T3/T4 — dependency / version boundary golden
// ---------------------------------------------------------------------------

#[test]
fn crate_manifest_keeps_version_and_adds_no_dependencies() {
    let manifest = std::fs::read_to_string(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("Cargo.toml"),
    )
    .expect("Cargo.toml must be readable");
    assert!(
        manifest.contains("version = \"0.5.0\""),
        "M11 must not bump the crate version (still 0.5.0)"
    );
    assert!(
        !manifest.contains("trading_protocol"),
        "M11 must not add a trading_protocol dependency"
    );

    let allowed = [
        "tokio",
        "reqwest",
        "serde",
        "serde_json",
        "url",
        "percent-encoding",
        "tokio-tungstenite",
        "futures-util",
        "async-trait",
        "tracing",
        "thiserror",
        "uuid",
        "wiremock",
    ];
    let mut section = "";
    for line in manifest.lines() {
        let trimmed = line.trim();
        if trimmed.starts_with('[') && trimmed.ends_with(']') {
            section = trimmed;
            continue;
        }
        if section == "[dependencies]" || section == "[dev-dependencies]" {
            let name = trimmed.split('=').next().map(str::trim).unwrap_or("");
            if !name.is_empty() && !name.starts_with('#') {
                assert!(
                    allowed.contains(&name),
                    "unexpected dependency {name:?} in {section}"
                );
            }
        }
    }
}
