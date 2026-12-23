//! M10 / M13-3 (broker_client side): A-share `Filled`/`Confirmed` typed
//! `is_final` status mapping + mock/live consumer regression fixtures.
//!
//! Contract basis (a_server `08a9c3a`, `docs/order-semantics-m13-3.md` §1/§5):
//! - local order responses add `is_final: bool` + `status_semantic`; the THS
//!   panel rows add `status_kind` + `is_final: bool`.
//! - In M10 only `is_final` is typed on `a::Order`; `status_semantic` /
//!   `status_kind` stay pass-through in `Order::extra` (documented).
//! - Legacy responses without `is_final` fall back to the status semantics.
//!
//! TDD: this file is written red before the implementation (TODO-M10 §T1–T3).

#![cfg(feature = "client-a")]

use broker_client::client::a::OrderState;
use broker_client::{AClient, AOrderRequest, BrokerClient, ClientConfig, Order, OrderStatus};
use serde_json::{Value, json};
use wiremock::matchers::{body_json, method, path};
use wiremock::{Mock, MockServer, ResponseTemplate};

fn client(server: &MockServer) -> AClient {
    AClient::new(ClientConfig::new(server.uri()).retry(0))
}

fn order_from_json(value: Value) -> Order {
    serde_json::from_value(value).expect("Order fixture must deserialize")
}

fn order_with(status: Option<&str>, mock: Option<bool>, is_final: Option<bool>) -> Order {
    let mut map = serde_json::Map::new();
    if let Some(status) = status {
        map.insert("status".to_owned(), json!(status));
    }
    if let Some(mock) = mock {
        map.insert("mock".to_owned(), json!(mock));
    }
    if let Some(is_final) = is_final {
        map.insert("is_final".to_owned(), json!(is_final));
    }
    order_from_json(Value::Object(map))
}

// ---------------------------------------------------------------------------
// T1 — `a::Order` additive `is_final` deserialization + serde negative cases
// ---------------------------------------------------------------------------

#[test]
fn a_order_deserializes_additive_is_final_and_keeps_extra_clean() {
    let yes = order_from_json(json!({
        "client_order_id": "C1",
        "status": "Filled",
        "mock": true,
        "is_final": true
    }));
    assert_eq!(yes.is_final, Some(true));
    assert!(
        yes.extra.get("is_final").is_none(),
        "is_final must be typed, not duplicated in extra"
    );

    let no = order_from_json(json!({
        "client_order_id": "C2",
        "status": "Filled",
        "mock": false,
        "is_final": false
    }));
    assert_eq!(no.is_final, Some(false));
    assert!(no.extra.get("is_final").is_none());

    // Old (0.5.0 and earlier) responses omit `is_final` entirely.
    let legacy = order_from_json(json!({
        "client_order_id": "C3",
        "status": "Filled",
        "mock": false,
        "future_field": 1
    }));
    assert_eq!(legacy.is_final, None);
    assert!(legacy.extra.get("is_final").is_none());
    assert_eq!(legacy.extra["future_field"], 1);
}

#[test]
fn a_order_passes_status_semantic_and_panel_status_kind_through_extra() {
    // M10 scope: only `is_final` is typed. `status_semantic` (local order
    // records) and `status_kind` (THS panel rows) remain pass-through in
    // `extra` until a later milestone types them.
    let record = order_from_json(json!({
        "client_order_id": "C1",
        "status": "Filled",
        "mock": true,
        "is_final": true,
        "status_semantic": "filled"
    }));
    assert_eq!(record.is_final, Some(true));
    assert_eq!(record.extra["status_semantic"], "filled");
    assert!(record.extra.get("is_final").is_none());

    let row = order_from_json(json!({
        "contract_id": "586406",
        "symbol": "600000",
        "status": "已成",
        "status_kind": "filled",
        "is_final": true
    }));
    assert_eq!(row.is_final, Some(true));
    assert_eq!(row.extra["status_kind"], "filled");
    assert!(row.extra.get("is_final").is_none());
}

#[test]
fn a_order_non_bool_is_final_follows_standard_serde_behavior() {
    // Documented serde behavior for `Option<bool>`:
    // - JSON null deserializes to `None` (same as an absent field);
    // - strings / numbers / objects are type errors, not silently coerced or
    //   stashed into `extra` (the flatten catch-all does not capture typed
    //   keys that fail typing).
    let explicit_null = order_from_json(json!({"status": "Filled", "is_final": null}));
    assert_eq!(explicit_null.is_final, None);

    for bad in [json!("true"), json!(1), json!(0), json!({}), json!([])] {
        let value = json!({"status": "Filled", "is_final": bad});
        let parsed: Result<Order, _> = serde_json::from_value(value);
        assert!(
            parsed.is_err(),
            "non-bool is_final {bad} must fail deserialization per standard serde"
        );
    }
}

// ---------------------------------------------------------------------------
// T1 — mapping matrix: English/Chinese status × mock × is_final
// ---------------------------------------------------------------------------

const ENGLISH_CASES: &[(&str, Option<OrderState>, bool)] = &[
    // (status, fallback state when not a mock, was_accepted)
    ("Pending", Some(OrderState::Pending), true),
    ("Filling", Some(OrderState::Filling), true),
    ("Filled", Some(OrderState::Working), true),
    ("FILLED", Some(OrderState::Working), true),
    ("Confirmed", Some(OrderState::Filled), true),
    ("Cancelled", Some(OrderState::Cancelled), true),
    ("Canceled", Some(OrderState::Cancelled), true),
    ("Rejected", Some(OrderState::Rejected), false),
    ("Failed", Some(OrderState::Failed), false),
    ("NeedManualReview", Some(OrderState::NeedManualReview), true),
    (
        "need_manual_review",
        Some(OrderState::NeedManualReview),
        true,
    ),
];

const CHINESE_CASES: &[(&str, Option<OrderState>, bool)] = &[
    ("已成", Some(OrderState::Filled), true),
    ("全部成交", Some(OrderState::Filled), true),
    ("完全成交", Some(OrderState::Filled), true),
    ("已撤", Some(OrderState::Cancelled), true),
    ("已废", Some(OrderState::Void), true),
    ("废单", Some(OrderState::Void), true),
    ("待撤", Some(OrderState::PendingCancel), true),
    ("部分成交", Some(OrderState::PartiallyFilled), true),
    ("部成", Some(OrderState::PartiallyFilled), true),
    ("未成", Some(OrderState::Working), true),
    ("未报", Some(OrderState::Working), true),
    ("待报", Some(OrderState::Working), true),
    ("已报", Some(OrderState::Working), true),
    ("已申报", Some(OrderState::Working), true),
    ("正常", Some(OrderState::Working), true),
];

fn is_terminal_state(state: Option<OrderState>) -> bool {
    matches!(
        state,
        Some(
            OrderState::Filled
                | OrderState::Cancelled
                | OrderState::Void
                | OrderState::Rejected
                | OrderState::Failed
        )
    )
}

fn assert_matrix_row(
    status: &str,
    mock: Option<bool>,
    is_final: Option<bool>,
    non_mock_state: Option<OrderState>,
    accepted: bool,
) {
    let order = order_with(Some(status), mock, is_final);
    let expected_state = if status.eq_ignore_ascii_case("filled") && mock == Some(true) {
        Some(OrderState::Filled)
    } else {
        non_mock_state
    };
    let fallback_final = is_terminal_state(expected_state);
    let expected_final = is_final.unwrap_or(fallback_final);

    assert_eq!(
        order.status.as_deref(),
        Some(status),
        "raw status must stay verbatim"
    );
    assert_eq!(
        order.state(),
        expected_state,
        "state for status={status:?} mock={mock:?} is_final={is_final:?}"
    );
    assert_eq!(
        order.is_final(),
        expected_final,
        "is_final() for status={status:?} mock={mock:?} is_final={is_final:?}"
    );
    assert_eq!(
        order.is_terminal(),
        expected_final,
        "is_terminal() for status={status:?} mock={mock:?} is_final={is_final:?}"
    );
    assert_eq!(
        order.is_terminal(),
        order.is_final(),
        "is_terminal() and is_final() must always agree"
    );
    assert_eq!(
        order.was_accepted(),
        accepted,
        "was_accepted() is unchanged for status={status:?} mock={mock:?} is_final={is_final:?}"
    );
}

#[test]
fn mapping_matrix_english_statuses_across_mock_and_is_final() {
    for &(status, state, accepted) in ENGLISH_CASES {
        for mock in [None, Some(false), Some(true)] {
            for is_final in [None, Some(true), Some(false)] {
                assert_matrix_row(status, mock, is_final, state, accepted);
            }
        }
    }
}

#[test]
fn mapping_matrix_chinese_panel_statuses_across_mock_and_is_final() {
    for &(status, state, accepted) in CHINESE_CASES {
        for mock in [None, Some(false), Some(true)] {
            for is_final in [None, Some(true), Some(false)] {
                assert_matrix_row(status, mock, is_final, state, accepted);
            }
        }
    }
}

#[test]
fn mock_filled_is_terminal_only_when_mock_is_explicitly_true() {
    let mock_true = order_with(Some("Filled"), Some(true), None);
    assert_eq!(mock_true.state(), Some(OrderState::Filled));
    assert!(mock_true.is_final());
    assert!(mock_true.is_terminal());
    assert!(mock_true.was_accepted());
    assert_eq!(mock_true.status.as_deref(), Some("Filled"));

    let mock_false = order_with(Some("Filled"), Some(false), None);
    assert_eq!(mock_false.state(), Some(OrderState::Working));
    assert!(!mock_false.is_final());
    assert!(!mock_false.is_terminal());

    let mock_absent = order_with(Some("Filled"), None, None);
    assert_eq!(mock_absent.state(), Some(OrderState::Working));
    assert!(!mock_absent.is_final());
    assert!(!mock_absent.is_terminal());
}

// ---------------------------------------------------------------------------
// T1 — negative cases: empty / missing / unknown status
// ---------------------------------------------------------------------------

#[test]
fn negative_empty_missing_and_unknown_statuses_are_non_final() {
    // (status, was_accepted): unknown non-empty strings are still accepted
    // because the server did record a status for them.
    let cases: [(Option<&str>, bool); 5] = [
        (None, false),
        (Some(""), false),
        (Some("   "), false),
        (Some("mystery-status"), true),
        (Some("Submitted"), true),
    ];
    for (status, accepted) in cases {
        for mock in [None, Some(false), Some(true)] {
            let fallback = order_with(status, mock, None);
            assert_eq!(fallback.state(), None, "status {status:?}");
            assert!(!fallback.is_final(), "status {status:?}");
            assert!(!fallback.is_terminal(), "status {status:?}");
            assert_eq!(fallback.was_accepted(), accepted, "status {status:?}");

            let explicit_true = order_with(status, mock, Some(true));
            assert_eq!(explicit_true.state(), None, "status {status:?}");
            assert!(explicit_true.is_final(), "status {status:?}");
            assert!(explicit_true.is_terminal(), "status {status:?}");
            assert_eq!(
                explicit_true.was_accepted(),
                accepted,
                "explicit is_final must not change was_accepted for status {status:?}"
            );
        }
    }
}

// ---------------------------------------------------------------------------
// T1 — explicit `is_final` takes precedence over status inference
// ---------------------------------------------------------------------------

#[test]
fn explicit_is_final_overrides_confirmed_filled_and_panel_text() {
    let cases = [
        // (status, mock, explicit is_final)
        ("Confirmed", None, false),
        ("Confirmed", Some(false), false),
        ("Filled", None, true),
        ("Filled", Some(false), true),
        ("Filled", Some(true), false),
        ("已成", None, false),
        ("已报", Some(false), true),
        ("Pending", None, true),
        ("NeedManualReview", Some(false), true),
        ("unknown-status", None, true),
    ];
    for (status, mock, explicit) in cases {
        let order = order_with(Some(status), mock, Some(explicit));
        assert_eq!(
            order.is_final,
            Some(explicit),
            "typed field for status {status:?}"
        );
        assert_eq!(
            order.is_final(),
            explicit,
            "is_final() for status {status:?} mock={mock:?}"
        );
        assert_eq!(
            order.is_terminal(),
            explicit,
            "is_terminal() for status {status:?} mock={mock:?}"
        );
        assert_eq!(
            order.is_terminal(),
            order.is_final(),
            "is_terminal/is_final agree for status {status:?}"
        );
        assert_eq!(
            order.status.as_deref(),
            Some(status),
            "raw status must not be rewritten"
        );
    }
}

#[test]
fn explicit_is_final_false_still_keeps_was_accepted_semantics() {
    // `was_accepted()` is unchanged: it only depends on status presence and
    // Rejected/Failed state.
    let confirmed = order_with(Some("Confirmed"), Some(false), Some(false));
    assert!(!confirmed.is_final());
    assert!(confirmed.was_accepted());

    let rejected = order_with(Some("Rejected"), Some(false), Some(true));
    assert!(rejected.is_final());
    assert!(!rejected.was_accepted());

    let failed = order_with(Some("Failed"), Some(true), Some(false));
    assert!(!failed.is_final());
    assert!(!failed.was_accepted());
}

// ---------------------------------------------------------------------------
// T1 — existing 0.5.0 golden regression (no is_final field on the wire)
// ---------------------------------------------------------------------------

#[test]
fn legacy_005_golden_semantics_are_preserved_without_is_final() {
    // Mirrors tests/a_mock_readonly.rs golden expectations; non-mock `Filled`
    // stays non-terminal and `Confirmed` stays terminal.
    let cases = [
        ("Pending", None, false, Some(OrderState::Pending)),
        ("Filling", None, false, Some(OrderState::Filling)),
        ("Filled", None, false, Some(OrderState::Working)),
        ("Filled", Some(false), false, Some(OrderState::Working)),
        ("Confirmed", None, true, Some(OrderState::Filled)),
        ("Cancelled", None, true, Some(OrderState::Cancelled)),
        ("Rejected", None, true, Some(OrderState::Rejected)),
        ("Failed", None, true, Some(OrderState::Failed)),
        (
            "NeedManualReview",
            None,
            false,
            Some(OrderState::NeedManualReview),
        ),
        ("已成", None, true, Some(OrderState::Filled)),
        ("已撤", None, true, Some(OrderState::Cancelled)),
        ("已废", None, true, Some(OrderState::Void)),
        ("待撤", None, false, Some(OrderState::PendingCancel)),
        ("部分成交", None, false, Some(OrderState::PartiallyFilled)),
    ];
    for (status, mock, terminal, state) in cases {
        let order = order_with(Some(status), mock, None);
        assert_eq!(order.is_final, None, "status {status:?}");
        assert_eq!(order.state(), state, "status {status:?}");
        assert_eq!(order.is_terminal(), terminal, "status {status:?}");
        assert_eq!(order.is_final(), terminal, "status {status:?}");
    }

    let missing = order_from_json(json!({}));
    assert_eq!(missing.is_final, None);
    assert_eq!(missing.state(), None);
    assert!(!missing.is_terminal());
    assert!(!missing.is_final());
    assert!(!missing.was_accepted());

    let unknown = order_from_json(json!({"status": "unknown-status"}));
    assert_eq!(unknown.state(), None);
    assert!(!unknown.is_terminal());
    assert!(!unknown.is_final());
}

// ---------------------------------------------------------------------------
// T2 — unified `OrderStatus` additive `is_final`
// ---------------------------------------------------------------------------

#[test]
fn unified_order_status_is_final_serde_outputs_some_and_omits_none() {
    let some_true = OrderStatus {
        is_final: Some(true),
        ..Default::default()
    };
    let json = serde_json::to_value(&some_true).unwrap();
    assert_eq!(json["is_final"], true);

    let some_false = OrderStatus {
        is_final: Some(false),
        ..Default::default()
    };
    let json = serde_json::to_value(&some_false).unwrap();
    assert_eq!(json["is_final"], false);

    // `None` must not emit `"is_final": null`; existing JSON goldens stay free
    // of the new key.
    let none = OrderStatus::default();
    let json = serde_json::to_value(&none).unwrap();
    assert!(
        json.get("is_final").is_none(),
        "None is_final must be omitted, got {json}"
    );
    let text = serde_json::to_string(&none).unwrap();
    assert!(!text.contains("is_final"), "got {text}");

    let legacy_json = OrderStatus {
        client_order_id: Some("C1".to_owned()),
        status: Some("SUBMITTED".to_owned()),
        ..Default::default()
    };
    let json = serde_json::to_value(&legacy_json).unwrap();
    assert!(json.get("is_final").is_none());
    assert_eq!(json["status"], "SUBMITTED");
}

#[test]
fn unified_order_status_deserializes_is_final_and_legacy_defaults_to_none() {
    let yes: OrderStatus = serde_json::from_value(json!({
        "client_order_id": "C1",
        "status": "Filled",
        "is_final": true
    }))
    .unwrap();
    assert_eq!(yes.is_final, Some(true));
    assert!(yes.extra.get("is_final").is_none());

    let no: OrderStatus = serde_json::from_value(json!({
        "client_order_id": "C2",
        "status": "Filled",
        "is_final": false
    }))
    .unwrap();
    assert_eq!(no.is_final, Some(false));
    assert!(no.extra.get("is_final").is_none());

    let legacy: OrderStatus =
        serde_json::from_value(json!({"client_order_id": "C3", "status": "Filled"})).unwrap();
    assert_eq!(legacy.is_final, None);

    let explicit_null: OrderStatus =
        serde_json::from_value(json!({"client_order_id": "C4", "is_final": null})).unwrap();
    assert_eq!(explicit_null.is_final, None);
}

#[test]
fn a_order_conversion_backfills_unified_is_final() {
    // Explicit typed value wins; otherwise the fallback `Order::is_final()`
    // value is written as a definite `Some(bool)`.
    let cases = [
        // (status, mock, typed is_final) -> expected unified is_final
        (Some("Filled"), None, None, false),
        (Some("Filled"), Some(false), None, false),
        (Some("Filled"), Some(true), None, true),
        (Some("Filled"), Some(false), Some(true), true),
        (Some("Filled"), Some(true), Some(false), false),
        (Some("Confirmed"), None, None, true),
        (Some("Confirmed"), Some(false), Some(false), false),
        (Some("已成"), None, None, true),
        (Some("已报"), None, None, false),
        (Some("Pending"), None, None, false),
        (Some("Cancelled"), None, None, true),
        (Some("Rejected"), None, None, true),
        (Some("Failed"), None, None, true),
        (Some("unknown-status"), None, None, false),
        (None, None, None, false),
    ];
    for (status, mock, typed, expected) in cases {
        let order = order_with(status, mock, typed);
        let unified: OrderStatus = order.into();
        assert_eq!(
            unified.is_final,
            Some(expected),
            "status={status:?} mock={mock:?} typed={typed:?}"
        );
        assert_eq!(
            unified.status.as_deref(),
            status,
            "unified status keeps the wire text verbatim"
        );
    }
}

#[test]
fn a_order_conversion_preserves_fields_and_folds_extra_without_is_final() {
    let order = order_from_json(json!({
        "client_order_id": "C1",
        "status": "Filled",
        "symbol": "600000",
        "name": "浦发银行",
        "side": "buy",
        "price": 10.0,
        "quantity": 100.0,
        "filled_quantity": 100.0,
        "fill_price": 10.0,
        "filled_at_ms": 1787910698040_u64,
        "mock": true,
        "account": "dca",
        "is_final": true,
        "status_semantic": "filled"
    }));
    let unified: OrderStatus = order.into();
    assert_eq!(unified.client_order_id.as_deref(), Some("C1"));
    assert_eq!(unified.status.as_deref(), Some("Filled"));
    assert_eq!(unified.symbol.as_deref(), Some("600000"));
    assert_eq!(unified.name.as_deref(), Some("浦发银行"));
    assert_eq!(unified.side.as_deref(), Some("buy"));
    assert_eq!(unified.price, Some(10.0));
    assert_eq!(unified.quantity, Some(100.0));
    assert_eq!(unified.filled_quantity, Some(100.0));
    assert_eq!(unified.fill_price, Some(10.0));
    assert_eq!(unified.mock, Some(true));
    assert_eq!(unified.account.as_deref(), Some("dca"));
    assert_eq!(unified.is_final, Some(true));
    // `is_final` is typed on the unified model; other new wire fields keep
    // flowing through `extra`.
    assert!(unified.extra.get("is_final").is_none());
    assert_eq!(unified.extra["filled_at_ms"], 1787910698040_u64);
    assert_eq!(unified.extra["status_semantic"], "filled");
}

#[test]
fn a_panel_row_with_status_kind_and_is_final_maps_through() {
    let row = order_from_json(json!({
        "contract_id": "586406",
        "order_date": "20260826",
        "order_time": "09:00:00",
        "symbol": "600000",
        "status": "已成",
        "filled_price": 10.0,
        "status_kind": "filled",
        "is_final": true
    }));
    assert_eq!(row.status.as_deref(), Some("已成"));
    assert_eq!(row.is_final, Some(true));
    assert!(row.is_final());
    assert!(row.is_terminal());
    assert_eq!(row.state(), Some(OrderState::Filled));
    assert_eq!(row.extra["status_kind"], "filled");
    assert!(row.extra.get("is_final").is_none());

    let unknown = order_from_json(json!({
        "symbol": "600000",
        "status": "",
        "status_kind": null,
        "is_final": false
    }));
    assert_eq!(unknown.is_final, Some(false));
    assert!(!unknown.is_final());
    assert!(!unknown.is_terminal());
    assert_eq!(unknown.state(), None);
    assert_eq!(unknown.extra.get("status_kind"), Some(&Value::Null));
    assert!(unknown.extra.get("is_final").is_none());
}

// ---------------------------------------------------------------------------
// T3 — consumer regression fixtures
// ---------------------------------------------------------------------------

#[tokio::test]
async fn ex_monitor_fixture_live_filled_is_in_flight_and_confirmed_is_terminal() {
    let server = MockServer::start().await;
    let fixtures = [
        (
            "EX-FILLED",
            json!({
                "client_order_id": "EX-FILLED",
                "status": "Filled",
                "mock": false,
                "is_final": false,
                "status_semantic": "working",
                "filled_quantity": 0.0
            }),
        ),
        (
            "EX-CONFIRMED",
            json!({
                "client_order_id": "EX-CONFIRMED",
                "status": "Confirmed",
                "mock": false,
                "is_final": true,
                "status_semantic": "filled",
                "filled_quantity": 100.0
            }),
        ),
        (
            "EX-LEGACY-FILLED",
            json!({
                "client_order_id": "EX-LEGACY-FILLED",
                "status": "Filled",
                "mock": false
            }),
        ),
        (
            "EX-LEGACY-CONFIRMED",
            json!({
                "client_order_id": "EX-LEGACY-CONFIRMED",
                "status": "Confirmed",
                "mock": false
            }),
        ),
    ];
    for (id, body) in fixtures {
        Mock::given(method("GET"))
            .and(path(format!("/v1/orders/{id}")))
            .respond_with(ResponseTemplate::new(200).set_body_json(body))
            .mount(&server)
            .await;
    }

    let a = client(&server);

    // Live `Filled` is in flight (reported/working), not done.
    let live_filled = a.find_order("EX-FILLED").await.unwrap().expect("found");
    assert_eq!(live_filled.is_final, Some(false));
    assert_eq!(live_filled.state(), Some(OrderState::Working));
    assert!(!live_filled.is_final());
    assert!(!live_filled.is_terminal());
    assert!(live_filled.was_accepted());
    assert_eq!(live_filled.extra["status_semantic"], "working");

    // `Confirmed` is the live terminal fill state.
    let confirmed = a.find_order("EX-CONFIRMED").await.unwrap().expect("found");
    assert_eq!(confirmed.is_final, Some(true));
    assert_eq!(confirmed.state(), Some(OrderState::Filled));
    assert!(confirmed.is_final());
    assert!(confirmed.is_terminal());
    assert!(confirmed.was_accepted());
    assert_eq!(confirmed.extra["status_semantic"], "filled");

    // Legacy a_server responses without the additive fields keep the same
    // conservative semantics via fallback.
    let legacy_filled = a
        .find_order("EX-LEGACY-FILLED")
        .await
        .unwrap()
        .expect("found");
    assert_eq!(legacy_filled.is_final, None);
    assert!(!legacy_filled.is_terminal());
    assert!(!legacy_filled.is_final());
    assert!(legacy_filled.was_accepted());

    let legacy_confirmed = a
        .find_order("EX-LEGACY-CONFIRMED")
        .await
        .unwrap()
        .expect("found");
    assert_eq!(legacy_confirmed.is_final, None);
    assert!(legacy_confirmed.is_terminal());
    assert!(legacy_confirmed.is_final());
    assert!(legacy_confirmed.was_accepted());
}

#[tokio::test]
async fn ex_monitor_unified_trait_reports_is_final_for_live_filled_and_confirmed() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/v1/orders/EX-U-FILLED"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "client_order_id": "EX-U-FILLED",
            "status": "Filled",
            "mock": false,
            "is_final": false,
            "status_semantic": "working"
        })))
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .and(path("/v1/orders/EX-U-CONFIRMED"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "client_order_id": "EX-U-CONFIRMED",
            "status": "Confirmed",
            "mock": false,
            "is_final": true,
            "status_semantic": "filled"
        })))
        .mount(&server)
        .await;

    let unified: Box<dyn BrokerClient> = Box::new(client(&server));

    let filled = unified.get_order("EX-U-FILLED").await.unwrap();
    assert_eq!(filled.status.as_deref(), Some("Filled"));
    assert_eq!(filled.is_final, Some(false));

    let confirmed = unified.get_order("EX-U-CONFIRMED").await.unwrap();
    assert_eq!(confirmed.status.as_deref(), Some("Confirmed"));
    assert_eq!(confirmed.is_final, Some(true));
}

#[tokio::test]
async fn ft_slicing_dca_mock_filled_is_terminal_so_it_is_not_resent() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/v1/orders"))
        .and(body_json(json!({
            "client_order_id": "fm-cn-dca-20261223-1",
            "symbol": "518850",
            "side": "buy",
            "price": 1.23,
            "quantity": 200,
            "dry_run": false,
            "mock": true,
            "account": "dca"
        })))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "client_order_id": "fm-cn-dca-20261223-1",
            "status": "Filled",
            "mock": true,
            "account": "dca",
            "symbol": "518850",
            "side": "buy",
            "price": 1.23,
            "quantity": 200.0,
            "fill_price": 1.23,
            "filled_quantity": 200.0,
            "filled_at_ms": 1787910698040_u64,
            "is_final": true,
            "status_semantic": "filled"
        })))
        .mount(&server)
        .await;

    let order = client(&server)
        .submit_mock_order(
            Some("dca"),
            &AOrderRequest::mock("fm-cn-dca-20261223-1", "518850", "buy", 1.23, 200),
        )
        .await
        .unwrap();

    assert_eq!(order.mock, Some(true));
    assert_eq!(
        order.status.as_deref(),
        Some("Filled"),
        "wire status is verbatim"
    );
    assert_eq!(order.is_final, Some(true));
    assert!(order.is_final());
    assert!(order.is_terminal());
    assert_eq!(order.state(), Some(OrderState::Filled));
    assert!(order.was_accepted());
    assert_eq!(order.extra["status_semantic"], "filled");
    // DCA consumer: a terminal mock fill is final and must not be resent.
    let wait_for_final = !order.is_terminal();
    assert!(!wait_for_final, "mock Filled is final; do not resend/poll");
}

#[tokio::test]
async fn ft_slicing_dca_legacy_mock_filled_without_is_final_is_still_terminal() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/v1/orders"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "client_order_id": "fm-cn-dca-legacy",
            "status": "Filled",
            "mock": true,
            "account": "dca",
            "fill_price": 1.23,
            "filled_quantity": 200.0
        })))
        .mount(&server)
        .await;

    let order = client(&server)
        .submit_mock_order(
            Some("dca"),
            &AOrderRequest::mock("fm-cn-dca-legacy", "518850", "buy", 1.23, 200),
        )
        .await
        .unwrap();
    assert_eq!(order.is_final, None);
    assert!(order.is_final());
    assert!(order.is_terminal());
    assert_eq!(order.state(), Some(OrderState::Filled));
    assert_eq!(order.status.as_deref(), Some("Filled"));
}

#[test]
fn console_readonly_json_exposes_is_final_and_omits_null() {
    let live_filled: OrderStatus = order_with(Some("Filled"), Some(false), None).into();
    let json = serde_json::to_value(&live_filled).unwrap();
    assert_eq!(json["status"], "Filled");
    assert_eq!(json["is_final"], false);
    assert_eq!(json["mock"], false);

    let mock_filled: OrderStatus = order_with(Some("Filled"), Some(true), None).into();
    let json = serde_json::to_value(&mock_filled).unwrap();
    assert_eq!(json["status"], "Filled");
    assert_eq!(json["is_final"], true);

    let explicit_true = OrderStatus {
        client_order_id: Some("C1".to_owned()),
        status: Some("Filled".to_owned()),
        is_final: Some(true),
        ..Default::default()
    };
    let json = serde_json::to_value(&explicit_true).unwrap();
    assert_eq!(json["status"], "Filled");
    assert_eq!(json["is_final"], true);

    // TW/Ft-style records without a filled value keep legacy JSON (no null).
    let legacy = OrderStatus {
        client_order_id: Some("T1".to_owned()),
        status: Some("SUBMITTED".to_owned()),
        ..Default::default()
    };
    let json = serde_json::to_value(&legacy).unwrap();
    assert_eq!(json["status"], "SUBMITTED");
    assert!(json.get("is_final").is_none());
    assert!(json.get("mock").is_none());
}

// ---------------------------------------------------------------------------
// T3/T4 — dependency boundary golden (no trading_protocol dependency added)
// ---------------------------------------------------------------------------

#[test]
fn crate_manifest_adds_no_trading_protocol_dependency() {
    let manifest = std::fs::read_to_string(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("Cargo.toml"),
    )
    .expect("Cargo.toml must be readable");
    assert!(
        !manifest.contains("trading_protocol"),
        "M10 is additive only and must not add a trading_protocol dependency"
    );
}
