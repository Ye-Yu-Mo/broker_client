//! M15 wire contract tests for A-share resting mock scoped cancel/replace.
//!
//! Contract truth: a_server M20 `docs/mock-resting-scope-contract.md` §8, with
//! the measured M20 success response shapes (`CancelOrderResponse` /
//! `ReplaceOrderResponse`; no `mock` / `dry_run` / `mock_execution` fields).
//!
//! Wiremock/fixture only: no network, no real accounts, no real money.
//!
//! TDD: this file is written red before the implementation (TODO-M15 T1–T3).

#![cfg(feature = "client-a")]

use std::fmt::Debug;

use broker_client::client::a::{
    OrderState, OrderStatusSemantic, RestingMockScope, ScopedCancelRequest, ScopedReplaceRequest,
};
use broker_client::error::ErrorClass;
use broker_client::{AClient, ClientConfig, Error, Order, ReplaceRequest};
use serde_json::{Value, json};
use wiremock::matchers::{body_string, method, path};
use wiremock::{Mock, MockServer, ResponseTemplate};

const ACCOUNT: &str = "dca";
const ID: &str = "DCA-20270104-512690-1";
const SYMBOL: &str = "512690";
const PARENT: &str = "dca-20270104-512690";
const FILLED_AT: u64 = 1_798_419_600_000;
const CANCEL_PATH: &str = "/v1/orders/DCA-20270104-512690-1/cancel";
const REPLACE_PATH: &str = "/v1/orders/DCA-20270104-512690-1/replace";
const CANCEL_FULL_BODY: &str = r#"{"reason":"manual","scope":{"account":"dca","symbol":"512690","parent_id":"dca-20270104-512690"}}"#;
const CANCEL_MIN_BODY: &str = r#"{"scope":{"account":"dca"}}"#;
const REPLACE_PRICE_SYMBOL_BODY: &str =
    r#"{"new_price":1.001,"scope":{"account":"dca","symbol":"512690"}}"#;

fn client(server: &MockServer, mock_only: bool) -> AClient {
    // Leave retries enabled to exercise the POST single-send guarantee.
    AClient::new(ClientConfig::new(server.uri()).retry(2)).with_mock_only(mock_only)
}

fn account_scope() -> RestingMockScope {
    RestingMockScope::from_account(ACCOUNT)
}

fn symbol_scope() -> RestingMockScope {
    RestingMockScope::from_account(ACCOUNT).with_symbol(SYMBOL)
}

fn full_scope() -> RestingMockScope {
    RestingMockScope::from_account(ACCOUNT)
        .with_symbol(SYMBOL)
        .with_parent_id(PARENT)
}

fn one_fill() -> Value {
    json!([{"seq": 1, "price": 0.482, "quantity": 37.5, "filled_at_ms": FILLED_AT}])
}

fn cancelled_receipt() -> Value {
    json!({
        "client_order_id": ID,
        "status": "Cancelled",
        "message": "mock 驻留单已撤单",
        "reason": "manual",
        "contract_id": "C-20270104-1",
        "is_final": true,
        "status_semantic": "cancelled",
        "fills": one_fill(),
        "audit_trace": {"source": "a_server"},
    })
}

fn confirmed_cancel_receipt() -> Value {
    json!({
        "client_order_id": ID,
        "status": "Confirmed",
        "message": "mock 驻留单已全部成交",
        "reason": null,
        "contract_id": "C-20270104-1",
        "is_final": true,
        "status_semantic": "filled",
        "fills": one_fill(),
    })
}

fn replace_working_receipt() -> Value {
    json!({
        "client_order_id": ID,
        "status": "Working",
        "price": 1.001,
        "quantity": 100.0,
        "previous_price": 1.0,
        "previous_quantity": 100.0,
        "message": "mock 驻留改单已确认",
        "replace_status": "confirmed",
        "contract_id": "C-20270104-1",
        "is_final": false,
        "status_semantic": "working",
        "audit_trace": "replace-1",
    })
}

fn api_error(code: &str, message: &str, detail: Value) -> Value {
    json!({"code": code, "message": message, "detail": detail})
}

fn patch_field(body: &mut Value, field: &str, value: Option<Value>) {
    if let Some(value) = value {
        body[field] = value;
    } else {
        body.as_object_mut().unwrap().remove(field);
    }
}

fn invalid<T: Debug>(label: &str, result: broker_client::Result<T>) {
    assert!(
        matches!(result, Err(Error::InvalidRequest(_))),
        "{label}: expected InvalidRequest, got {result:?}"
    );
}

fn invalid_message<T: Debug>(result: broker_client::Result<T>) -> String {
    match result {
        Err(Error::InvalidRequest(message)) => message,
        other => panic!("expected InvalidRequest, got {other:?}"),
    }
}

async fn assert_request_count(server: &MockServer, expected: usize) {
    let requests = server.received_requests().await.unwrap();
    assert_eq!(requests.len(), expected, "recorded requests: {requests:?}");
}

// ---------------------------------------------------------------------------
// Serialization and local validation
// ---------------------------------------------------------------------------

#[test]
fn scoped_request_types_serialize_exactly() {
    fn assert_eq_impl<T: Eq>() {}
    assert_eq_impl::<RestingMockScope>();
    assert_eq_impl::<ScopedCancelRequest>();

    let account_only = account_scope();
    let with_symbol = symbol_scope();
    let with_parent = RestingMockScope::from_account(ACCOUNT).with_parent_id(PARENT);
    let full = full_scope();
    let account_only_copy = account_only.clone();
    assert_eq!(account_only_copy, account_only);
    assert_eq!(
        full,
        RestingMockScope {
            account: ACCOUNT.to_owned(),
            symbol: Some(SYMBOL.to_owned()),
            parent_id: Some(PARENT.to_owned()),
        }
    );
    for (scope, expected, label) in [
        (&account_only, r#"{"account":"dca"}"#, "account only"),
        (
            &with_symbol,
            r#"{"account":"dca","symbol":"512690"}"#,
            "symbol",
        ),
        (
            &with_parent,
            r#"{"account":"dca","parent_id":"dca-20270104-512690"}"#,
            "parent_id",
        ),
        (
            &full,
            r#"{"account":"dca","symbol":"512690","parent_id":"dca-20270104-512690"}"#,
            "full scope",
        ),
    ] {
        let encoded = serde_json::to_string(scope).expect("serialize scope");
        assert_eq!(encoded, expected, "{label}: exact scope bytes");
        assert!(!encoded.contains('\\'), "{label}: no escaping in {encoded}");
        assert!(
            !encoded.contains("null"),
            "{label}: None fields must be omitted in {encoded}"
        );
    }

    // reason is omitted when None; field order is reason -> scope.
    let cancel_min = ScopedCancelRequest::new(account_only.clone());
    let cancel_full = ScopedCancelRequest::new(full.clone()).with_reason("manual");
    let cancel_min_copy = cancel_min.clone();
    assert_eq!(cancel_min_copy, cancel_min);
    assert_eq!(
        serde_json::to_string(&cancel_min).unwrap(),
        r#"{"scope":{"account":"dca"}}"#
    );
    assert_eq!(
        serde_json::to_string(&cancel_full).unwrap(),
        CANCEL_FULL_BODY
    );

    // Scoped replace body order is new_price -> new_quantity -> scope with
    // None fields omitted; never carries action/order_no/dry_run.
    let price_only = ScopedReplaceRequest {
        new_price: Some(1.001),
        new_quantity: None,
        scope: symbol_scope(),
    };
    let quantity_only = ScopedReplaceRequest {
        new_price: None,
        new_quantity: Some(200),
        scope: account_scope(),
    };
    let both = ScopedReplaceRequest {
        new_price: Some(1.001),
        new_quantity: Some(150),
        scope: full.clone(),
    };
    let price_only_copy = price_only.clone();
    assert_eq!(price_only_copy, price_only);
    assert_eq!(
        serde_json::to_string(&price_only).unwrap(),
        REPLACE_PRICE_SYMBOL_BODY
    );
    assert_eq!(
        serde_json::to_string(&quantity_only).unwrap(),
        r#"{"new_quantity":200,"scope":{"account":"dca"}}"#
    );
    assert_eq!(
        serde_json::to_string(&both).unwrap(),
        r#"{"new_price":1.001,"new_quantity":150,"scope":{"account":"dca","symbol":"512690","parent_id":"dca-20270104-512690"}}"#
    );
}

#[test]
fn scope_validate_rejects_invalid_account_and_whitespace_fields() {
    let long = "a".repeat(33);
    let max = "a".repeat(32);
    RestingMockScope::from_account(ACCOUNT)
        .with_symbol(SYMBOL)
        .with_parent_id(PARENT)
        .validate()
        .expect("valid full scope");
    RestingMockScope::from_account(max.as_str())
        .validate()
        .expect("32-char account is valid");
    RestingMockScope::from_account(ACCOUNT)
        .with_symbol(SYMBOL)
        .validate()
        .expect("valid symbol scope");

    for account in [
        "", " \t", "default", " dca", "dca ", " dca ", "dca.prod", "bad name", "模拟", &long,
    ] {
        let result = RestingMockScope::from_account(account).validate();
        assert!(
            matches!(result, Err(Error::InvalidRequest(_))),
            "account {account:?}: expected InvalidRequest, got {result:?}"
        );
    }

    for value in ["", " ", "  ", "\t", " 512690", "512690 ", "\t512690"] {
        let symbol = RestingMockScope::from_account(ACCOUNT).with_symbol(value);
        let result = symbol.validate();
        assert!(
            matches!(result, Err(Error::InvalidRequest(_))),
            "symbol {value:?}: expected InvalidRequest, got {result:?}"
        );
        let parent = RestingMockScope::from_account(ACCOUNT).with_parent_id(value);
        let result = parent.validate();
        assert!(
            matches!(result, Err(Error::InvalidRequest(_))),
            "parent_id {value:?}: expected InvalidRequest, got {result:?}"
        );
    }
}

#[test]
fn scoped_replace_validate_matches_replace_request_rules_and_messages() {
    let scope = account_scope();
    for (new_price, new_quantity) in [
        (Some(1.001), None),
        (None, Some(200)),
        (Some(1.001), Some(200)),
    ] {
        ScopedReplaceRequest {
            new_price,
            new_quantity,
            scope: scope.clone(),
        }
        .validate()
        .expect("valid scoped replace");
    }

    let empty_message = invalid_message(ReplaceRequest::builder("ignored", false).validate());
    assert_eq!(
        invalid_message(
            ScopedReplaceRequest {
                new_price: None,
                new_quantity: None,
                scope: scope.clone(),
            }
            .validate()
        ),
        empty_message,
        "missing both new_price and new_quantity"
    );

    for price in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY, 0.0, -1.0] {
        let expected = invalid_message(ReplaceRequest::price("ignored", price, false).validate());
        assert_eq!(
            invalid_message(
                ScopedReplaceRequest {
                    new_price: Some(price),
                    new_quantity: None,
                    scope: scope.clone(),
                }
                .validate()
            ),
            expected,
            "new_price={price}"
        );
    }

    for quantity in [0, -1] {
        let expected =
            invalid_message(ReplaceRequest::quantity("ignored", quantity, false).validate());
        assert_eq!(
            invalid_message(
                ScopedReplaceRequest {
                    new_price: None,
                    new_quantity: Some(quantity),
                    scope: scope.clone(),
                }
                .validate()
            ),
            expected,
            "new_quantity={quantity}"
        );
    }
}

// ---------------------------------------------------------------------------
// Zero-HTTP local gates
// ---------------------------------------------------------------------------

#[tokio::test]
async fn scoped_cancel_rejects_invalid_inputs_with_zero_http() {
    let server = MockServer::start().await;
    let a = client(&server, true);
    let long = "a".repeat(33);

    invalid(
        "cancel unguarded",
        client(&server, false)
            .cancel_resting_mock_order(ACCOUNT, ID, &account_scope(), Some("manual"))
            .await,
    );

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
            a.cancel_resting_mock_order(account, ID, &account_scope(), Some("manual"))
                .await,
        );
    }

    for account in [
        "", " \t", "default", " dca", "dca ", " dca ", "dca.prod", "bad name", "模拟", &long,
    ] {
        let scope = RestingMockScope::from_account(account);
        invalid(
            account,
            a.cancel_resting_mock_order(ACCOUNT, ID, &scope, Some("manual"))
                .await,
        );
    }

    let mismatch = RestingMockScope::from_account("other");
    invalid(
        "scope account mismatch",
        a.cancel_resting_mock_order(ACCOUNT, ID, &mismatch, Some("manual"))
            .await,
    );

    for id in ["", " \t", ".", "..", " .. "] {
        invalid(
            id,
            a.cancel_resting_mock_order(ACCOUNT, id, &account_scope(), Some("manual"))
                .await,
        );
    }

    for value in ["", " ", "  ", "\t", " 512690", "512690 ", "\t512690"] {
        let symbol = RestingMockScope::from_account(ACCOUNT).with_symbol(value);
        invalid(
            value,
            a.cancel_resting_mock_order(ACCOUNT, ID, &symbol, Some("manual"))
                .await,
        );
        let parent = RestingMockScope::from_account(ACCOUNT).with_parent_id(value);
        invalid(
            value,
            a.cancel_resting_mock_order(ACCOUNT, ID, &parent, Some("manual"))
                .await,
        );
    }

    assert_request_count(&server, 0).await;
}

#[tokio::test]
async fn scoped_replace_rejects_invalid_inputs_with_zero_http() {
    let server = MockServer::start().await;
    let a = client(&server, true);
    let long = "a".repeat(33);
    let scope = symbol_scope();
    let valid_request = ReplaceRequest::price("ignored", 1.001, false);

    invalid(
        "replace unguarded",
        client(&server, false)
            .replace_resting_mock_order(ACCOUNT, ID, &valid_request, &scope)
            .await,
    );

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
            a.replace_resting_mock_order(account, ID, &valid_request, &scope)
                .await,
        );
    }

    for account in [
        "", " \t", "default", " dca", "dca ", " dca ", "dca.prod", "bad name", "模拟", &long,
    ] {
        let bad_scope = RestingMockScope::from_account(account).with_symbol(SYMBOL);
        invalid(
            account,
            a.replace_resting_mock_order(ACCOUNT, ID, &valid_request, &bad_scope)
                .await,
        );
    }

    let mismatch = RestingMockScope::from_account("other").with_symbol(SYMBOL);
    invalid(
        "scope account mismatch",
        a.replace_resting_mock_order(ACCOUNT, ID, &valid_request, &mismatch)
            .await,
    );

    for id in ["", " \t", ".", "..", " .. "] {
        invalid(
            id,
            a.replace_resting_mock_order(ACCOUNT, id, &valid_request, &scope)
                .await,
        );
    }

    for value in ["", " ", "  ", "\t", " 512690", "512690 ", "\t512690"] {
        let symbol = RestingMockScope::from_account(ACCOUNT).with_symbol(value);
        invalid(
            value,
            a.replace_resting_mock_order(ACCOUNT, ID, &valid_request, &symbol)
                .await,
        );
        let parent = RestingMockScope::from_account(ACCOUNT).with_parent_id(value);
        invalid(
            value,
            a.replace_resting_mock_order(ACCOUNT, ID, &valid_request, &parent)
                .await,
        );
    }

    for (label, request) in [
        ("no new fields", ReplaceRequest::builder("ignored", false)),
        (
            "nan new_price",
            ReplaceRequest::price("ignored", f64::NAN, false),
        ),
        (
            "infinite new_price",
            ReplaceRequest::price("ignored", f64::INFINITY, false),
        ),
        (
            "negative infinite new_price",
            ReplaceRequest::price("ignored", f64::NEG_INFINITY, false),
        ),
        (
            "zero new_price",
            ReplaceRequest::price("ignored", 0.0, false),
        ),
        (
            "negative new_price",
            ReplaceRequest::price("ignored", -1.0, false),
        ),
        (
            "zero new_quantity",
            ReplaceRequest::quantity("ignored", 0, false),
        ),
        (
            "negative new_quantity",
            ReplaceRequest::quantity("ignored", -1, false),
        ),
        (
            "dry_run new_price",
            ReplaceRequest::price("ignored", 1.001, true),
        ),
        (
            "dry_run new_quantity",
            ReplaceRequest::quantity("ignored", 200, true),
        ),
        (
            "dry_run builder",
            ReplaceRequest::builder("ignored", true).with_price(1.001),
        ),
        (
            "nan new_price with valid new_quantity",
            ReplaceRequest::quantity("ignored", 200, false).with_price(f64::NAN),
        ),
    ] {
        invalid(
            label,
            a.replace_resting_mock_order(ACCOUNT, ID, &request, &scope)
                .await,
        );
    }

    assert_request_count(&server, 0).await;
}

#[tokio::test]
async fn scoped_entries_enforce_gate_order_with_zero_http() {
    let server = MockServer::start().await;
    let guarded = client(&server, true);
    let unguarded = client(&server, false);
    let full = full_scope();

    // Gate 1: mock-only comes first, even when every later field is invalid.
    for (label, result) in [
        (
            "cancel",
            unguarded
                .cancel_resting_mock_order(
                    "bad name",
                    "..",
                    &RestingMockScope::from_account(""),
                    Some("manual"),
                )
                .await,
        ),
        (
            "replace",
            unguarded
                .replace_resting_mock_order(
                    "bad name",
                    "..",
                    &ReplaceRequest::builder("ignored", true),
                    &RestingMockScope::from_account(""),
                )
                .await,
        ),
    ] {
        let message = invalid_message(result);
        assert!(
            message.contains("mock-only"),
            "{label}: gate 1 must reject with a mock-only message, got {message:?}"
        );
    }

    // Gate 2: explicit account is validated before COID and scope.
    for (label, result) in [
        (
            "cancel",
            guarded
                .cancel_resting_mock_order(
                    "bad name",
                    "..",
                    &RestingMockScope::from_account(" dca "),
                    Some("manual"),
                )
                .await,
        ),
        (
            "replace",
            guarded
                .replace_resting_mock_order(
                    "bad name",
                    "..",
                    &ReplaceRequest::builder("ignored", true),
                    &RestingMockScope::from_account(" dca "),
                )
                .await,
        ),
    ] {
        let message = invalid_message(result);
        assert!(
            message.to_ascii_lowercase().contains("account"),
            "{label}: gate 2 must reject the account first, got {message:?}"
        );
    }

    // Gate 3: COID is validated before scope.
    for (label, result) in [
        (
            "cancel",
            guarded
                .cancel_resting_mock_order(
                    ACCOUNT,
                    "..",
                    &RestingMockScope::from_account(" dca "),
                    Some("manual"),
                )
                .await,
        ),
        (
            "replace",
            guarded
                .replace_resting_mock_order(
                    ACCOUNT,
                    "..",
                    &ReplaceRequest::builder("ignored", false),
                    &RestingMockScope::from_account(" dca "),
                )
                .await,
        ),
    ] {
        let message = invalid_message(result);
        assert!(
            message.contains("client_order_id"),
            "{label}: gate 3 must reject the COID first, got {message:?}"
        );
    }

    // Gate 4: scope validation runs before the account match and replace
    // validation; a scope syntax error must not surface as a replace error.
    let replace_empty_message =
        invalid_message(ReplaceRequest::builder("ignored", false).validate());
    invalid(
        "cancel invalid scope",
        guarded
            .cancel_resting_mock_order(
                ACCOUNT,
                ID,
                &RestingMockScope::from_account(" dca "),
                Some("manual"),
            )
            .await,
    );
    let message = invalid_message(
        guarded
            .replace_resting_mock_order(
                ACCOUNT,
                ID,
                &ReplaceRequest::builder("ignored", false),
                &RestingMockScope::from_account(" dca "),
            )
            .await,
    );
    assert_ne!(
        message, replace_empty_message,
        "gate 4: scope validation must precede replace validation"
    );

    // Gate 5: the account match runs before replace validation; a mismatched
    // scope must not be reported as a replace payload error.
    invalid(
        "cancel scope mismatch",
        guarded
            .cancel_resting_mock_order(
                ACCOUNT,
                ID,
                &RestingMockScope::from_account("other"),
                Some("manual"),
            )
            .await,
    );
    let message = invalid_message(
        guarded
            .replace_resting_mock_order(
                ACCOUNT,
                ID,
                &ReplaceRequest::builder("ignored", false),
                &RestingMockScope::from_account("other"),
            )
            .await,
    );
    assert_ne!(
        message, replace_empty_message,
        "gate 5: account match must precede replace validation"
    );

    // Sanity: the full scope is valid and reaches no HTTP only because the
    // explicit account fails in gate 2.
    let message = invalid_message(
        guarded
            .replace_resting_mock_order(
                "bad name",
                ID,
                &ReplaceRequest::builder("ignored", false),
                &full,
            )
            .await,
    );
    assert!(
        message.to_ascii_lowercase().contains("account"),
        "gate 2 must fire for a valid scope, got {message:?}"
    );

    assert_request_count(&server, 0).await;
}

#[tokio::test]
async fn generic_cancel_and_replace_still_reject_under_mock_only_with_zero_http() {
    let server = MockServer::start().await;
    let a = client(&server, true);
    invalid("generic cancel", a.cancel_order(ID, Some("manual")).await);
    invalid("generic cancel no reason", a.cancel_order(ID, None).await);
    invalid(
        "generic replace",
        a.replace_order(ID, &ReplaceRequest::price("ignored", 1.001, false))
            .await,
    );
    invalid(
        "generic replace dry_run",
        a.replace_order(ID, &ReplaceRequest::price("ignored", 1.001, true))
            .await,
    );
    assert_request_count(&server, 0).await;
}

// ---------------------------------------------------------------------------
// Success paths (single-hop exact POST)
// ---------------------------------------------------------------------------

#[tokio::test]
async fn scoped_cancel_sends_exact_body_and_decodes_terminal_receipts() {
    let server = MockServer::start().await;
    let a = client(&server, true);

    // Full scope + reason: exact field order and byte-exact body. Unknown
    // response fields stay in `Order.extra`; fills are preserved.
    Mock::given(method("POST"))
        .and(path(CANCEL_PATH))
        .and(body_string(CANCEL_FULL_BODY))
        .respond_with(ResponseTemplate::new(200).set_body_json(cancelled_receipt()))
        .expect(1)
        .mount(&server)
        .await;
    let order: Order = a
        .cancel_resting_mock_order(ACCOUNT, ID, &full_scope(), Some("manual"))
        .await
        .unwrap();
    assert_eq!(order.client_order_id.as_deref(), Some(ID));
    assert_eq!(order.status.as_deref(), Some("Cancelled"));
    assert_eq!(order.state(), Some(OrderState::Cancelled));
    assert_eq!(order.is_final, Some(true));
    assert!(order.is_final());
    assert_eq!(
        order.status_semantic_kind(),
        Some(OrderStatusSemantic::Cancelled)
    );
    assert_eq!(order.reason.as_deref(), Some("manual"));
    assert_eq!(order.extra["audit_trace"], json!({"source": "a_server"}));
    let fills = order.fills();
    assert_eq!(fills.len(), 1);
    assert_eq!(fills[0].seq, 1);
    assert_eq!(fills[0].price, 0.482);
    assert_eq!(fills[0].quantity, 37.5);
    assert_eq!(fills[0].filled_at_ms, FILLED_AT);
    let requests = server.received_requests().await.unwrap();
    assert_eq!(requests.len(), 1);
    assert_eq!(requests[0].method.as_str(), "POST");
    assert_eq!(requests[0].url.path(), CANCEL_PATH);
    assert_eq!(
        std::str::from_utf8(&requests[0].body).unwrap(),
        CANCEL_FULL_BODY
    );

    // Account-only scope with no reason; the server's terminal idempotent
    // replay returns Confirmed with fills preserved.
    server.reset().await;
    Mock::given(method("POST"))
        .and(path(CANCEL_PATH))
        .and(body_string(CANCEL_MIN_BODY))
        .respond_with(ResponseTemplate::new(200).set_body_json(confirmed_cancel_receipt()))
        .expect(1)
        .mount(&server)
        .await;
    let order: Order = a
        .cancel_resting_mock_order(ACCOUNT, ID, &account_scope(), None)
        .await
        .unwrap();
    assert_eq!(order.status.as_deref(), Some("Confirmed"));
    assert_eq!(order.state(), Some(OrderState::Filled));
    assert_eq!(order.is_final, Some(true));
    assert!(order.is_final());
    assert_eq!(
        order.status_semantic_kind(),
        Some(OrderStatusSemantic::Filled)
    );
    assert_eq!(order.fills().len(), 1);
    assert_request_count(&server, 1).await;

    // Surrounding whitespace on the explicit account is trimmed by the
    // existing account gate and must match an already-normalized scope account.
    server.reset().await;
    let mut receipt = cancelled_receipt();
    receipt.as_object_mut().unwrap().remove("fills");
    receipt["reason"] = Value::Null;
    Mock::given(method("POST"))
        .and(path(CANCEL_PATH))
        .and(body_string(CANCEL_MIN_BODY))
        .respond_with(ResponseTemplate::new(200).set_body_json(receipt))
        .expect(1)
        .mount(&server)
        .await;
    let order: Order = a
        .cancel_resting_mock_order(" dca ", ID, &account_scope(), None)
        .await
        .unwrap();
    assert_eq!(order.status.as_deref(), Some("Cancelled"));
    assert_eq!(order.is_final, Some(true));
    assert!(order.fills().is_empty());
    assert_request_count(&server, 1).await;
}

#[tokio::test]
async fn scoped_replace_sends_exact_bodies_and_decodes_receipts() {
    let server = MockServer::start().await;
    let a = client(&server, true);

    // Price-only replace: Working receipt, unknown fields stay in `extra`.
    Mock::given(method("POST"))
        .and(path(REPLACE_PATH))
        .and(body_string(REPLACE_PRICE_SYMBOL_BODY))
        .respond_with(ResponseTemplate::new(200).set_body_json(replace_working_receipt()))
        .expect(1)
        .mount(&server)
        .await;
    let request = ReplaceRequest::price("ignored-order-no", 1.001, false);
    let order: Order = a
        .replace_resting_mock_order(ACCOUNT, ID, &request, &symbol_scope())
        .await
        .unwrap();
    assert_eq!(order.client_order_id.as_deref(), Some(ID));
    assert_eq!(order.status.as_deref(), Some("Working"));
    assert_eq!(order.is_final, Some(false));
    assert!(!order.is_final());
    assert_eq!(
        order.status_semantic_kind(),
        Some(OrderStatusSemantic::Working)
    );
    assert_eq!(order.price, Some(1.001));
    assert_eq!(order.quantity, Some(100.0));
    assert_eq!(order.previous_price, Some(1.0));
    assert_eq!(order.previous_quantity, Some(100.0));
    assert_eq!(order.replace_status.as_deref(), Some("confirmed"));
    assert_eq!(order.extra["audit_trace"], "replace-1");
    assert!(order.fills().is_empty());
    let requests = server.received_requests().await.unwrap();
    assert_eq!(requests.len(), 1);
    assert_eq!(requests[0].method.as_str(), "POST");
    assert_eq!(requests[0].url.path(), REPLACE_PATH);
    assert_eq!(
        std::str::from_utf8(&requests[0].body).unwrap(),
        REPLACE_PRICE_SYMBOL_BODY
    );
    server.reset().await;

    // Quantity-only replace: PartiallyFilled keeps fills and updates quantity.
    let mut partial = replace_working_receipt();
    partial["status"] = json!("PartiallyFilled");
    partial["status_semantic"] = json!("partially_filled");
    partial["price"] = json!(1.001);
    partial["quantity"] = json!(200.0);
    partial["fills"] = one_fill();
    Mock::given(method("POST"))
        .and(path(REPLACE_PATH))
        .and(body_string(
            r#"{"new_quantity":200,"scope":{"account":"dca"}}"#,
        ))
        .respond_with(ResponseTemplate::new(200).set_body_json(partial))
        .expect(1)
        .mount(&server)
        .await;
    let request = ReplaceRequest::quantity("ignored-order-no", 200, false);
    let order: Order = a
        .replace_resting_mock_order(ACCOUNT, ID, &request, &account_scope())
        .await
        .unwrap();
    assert_eq!(order.status.as_deref(), Some("PartiallyFilled"));
    assert_eq!(order.state(), Some(OrderState::PartiallyFilled));
    assert_eq!(order.is_final, Some(false));
    assert_eq!(
        order.status_semantic_kind(),
        Some(OrderStatusSemantic::PartiallyFilled)
    );
    assert_eq!(order.price, Some(1.001));
    assert_eq!(order.quantity, Some(200.0));
    assert_eq!(order.replace_status.as_deref(), Some("confirmed"));
    let fills = order.fills();
    assert_eq!(fills.len(), 1);
    assert_eq!(fills[0].seq, 1);
    assert_request_count(&server, 1).await;
    server.reset().await;

    // Price + quantity with terminal Confirmed replay (idempotent 200).
    let mut confirmed = replace_working_receipt();
    confirmed["status"] = json!("Confirmed");
    confirmed["status_semantic"] = json!("filled");
    confirmed["is_final"] = json!(true);
    confirmed["quantity"] = json!(150.0);
    confirmed["fills"] = one_fill();
    Mock::given(method("POST"))
        .and(path(REPLACE_PATH))
        .and(body_string(
            r#"{"new_price":1.001,"new_quantity":150,"scope":{"account":"dca","symbol":"512690","parent_id":"dca-20270104-512690"}}"#,
        ))
        .respond_with(ResponseTemplate::new(200).set_body_json(confirmed))
        .expect(1)
        .mount(&server)
        .await;
    let request = ReplaceRequest::price("ignored-order-no", 1.001, false).with_quantity(150);
    let order: Order = a
        .replace_resting_mock_order(ACCOUNT, ID, &request, &full_scope())
        .await
        .unwrap();
    assert_eq!(order.status.as_deref(), Some("Confirmed"));
    assert_eq!(order.state(), Some(OrderState::Filled));
    assert_eq!(order.is_final, Some(true));
    assert_eq!(
        order.status_semantic_kind(),
        Some(OrderStatusSemantic::Filled)
    );
    assert_eq!(order.price, Some(1.001));
    assert_eq!(order.quantity, Some(150.0));
    assert_eq!(order.fills().len(), 1);
    assert_request_count(&server, 1).await;
    server.reset().await;

    // Terminal Cancelled replay is accepted for replace too.
    let mut cancelled = replace_working_receipt();
    cancelled["status"] = json!("Cancelled");
    cancelled["status_semantic"] = json!("cancelled");
    cancelled["is_final"] = json!(true);
    Mock::given(method("POST"))
        .and(path(REPLACE_PATH))
        .and(body_string(REPLACE_PRICE_SYMBOL_BODY))
        .respond_with(ResponseTemplate::new(200).set_body_json(cancelled))
        .expect(1)
        .mount(&server)
        .await;
    let request = ReplaceRequest::price("ignored-order-no", 1.001, false);
    let order: Order = a
        .replace_resting_mock_order(ACCOUNT, ID, &request, &symbol_scope())
        .await
        .unwrap();
    assert_eq!(order.status.as_deref(), Some("Cancelled"));
    assert_eq!(order.state(), Some(OrderState::Cancelled));
    assert_eq!(order.is_final, Some(true));
    assert_eq!(
        order.status_semantic_kind(),
        Some(OrderStatusSemantic::Cancelled)
    );
    assert_eq!(order.price, Some(1.001));
    assert_eq!(order.replace_status.as_deref(), Some("confirmed"));
    assert_request_count(&server, 1).await;
}

#[tokio::test]
async fn scoped_cancel_and_replace_encode_id_with_unreserved_literal() {
    let server = MockServer::start().await;
    let a = client(&server, true);
    let id = "DCA-1.x_y~z/a?b#c d";
    let encoded = "DCA-1.x_y~z%2Fa%3Fb%23c%20d";

    // `-`, `.`, `_`, `~` stay literal; `/`, `?`, `#`, space are percent-encoded.
    let cancel_path = format!("/v1/orders/{encoded}/cancel");
    let mut receipt = cancelled_receipt();
    receipt["client_order_id"] = json!(id);
    Mock::given(method("POST"))
        .and(path(cancel_path.as_str()))
        .and(body_string(CANCEL_MIN_BODY))
        .respond_with(ResponseTemplate::new(200).set_body_json(receipt))
        .expect(1)
        .mount(&server)
        .await;
    let order: Order = a
        .cancel_resting_mock_order(ACCOUNT, id, &account_scope(), None)
        .await
        .unwrap();
    assert_eq!(order.client_order_id.as_deref(), Some(id));
    let requests = server.received_requests().await.unwrap();
    assert_eq!(requests.len(), 1);
    assert_eq!(requests[0].method.as_str(), "POST");
    assert_eq!(requests[0].url.path(), cancel_path);
    assert!(
        requests[0]
            .url
            .path()
            .starts_with("/v1/orders/DCA-1.x_y~z%2Fa%3Fb%23c%20d/")
    );
    assert!(!requests[0].url.path().contains("%2D"));
    server.reset().await;

    let replace_path = format!("/v1/orders/{encoded}/replace");
    let mut receipt = replace_working_receipt();
    receipt["client_order_id"] = json!(id);
    Mock::given(method("POST"))
        .and(path(replace_path.as_str()))
        .and(body_string(
            r#"{"new_price":1.001,"scope":{"account":"dca"}}"#,
        ))
        .respond_with(ResponseTemplate::new(200).set_body_json(receipt))
        .expect(1)
        .mount(&server)
        .await;
    let request = ReplaceRequest::price("ignored-order-no", 1.001, false);
    let order: Order = a
        .replace_resting_mock_order(ACCOUNT, id, &request, &account_scope())
        .await
        .unwrap();
    assert_eq!(order.client_order_id.as_deref(), Some(id));
    let requests = server.received_requests().await.unwrap();
    assert_eq!(requests.len(), 1);
    assert_eq!(requests[0].method.as_str(), "POST");
    assert_eq!(requests[0].url.path(), replace_path);
    assert!(
        requests[0]
            .url
            .path()
            .starts_with("/v1/orders/DCA-1.x_y~z%2Fa%3Fb%23c%20d/")
    );
    assert!(!requests[0].url.path().contains("%2D"));
}

// ---------------------------------------------------------------------------
// Server error mapping (single POST, no retry, no redirect follow)
// ---------------------------------------------------------------------------

#[tokio::test]
async fn scoped_cancel_maps_server_errors_without_retry_or_redirect() {
    let server = MockServer::start().await;
    let a = client(&server, true);
    let scope = full_scope();

    for (status, code, message, detail, class) in [
        (
            400u16,
            "cancel_scope_invalid",
            "scope 格式非法",
            json!({}),
            ErrorClass::Validation,
        ),
        (
            404,
            "not_found",
            "订单不存在",
            json!({}),
            ErrorClass::NotFound,
        ),
        (
            409,
            "cancel_scope_mismatch",
            "scope 与目标订单不匹配",
            json!({}),
            ErrorClass::IdempotencyConflict,
        ),
        (
            400,
            "error",
            "bad request",
            json!({}),
            ErrorClass::Validation,
        ),
        (
            400,
            "risk_rejected",
            "order rejected by risk control",
            json!({"retryable": false}),
            ErrorClass::Validation,
        ),
        (
            400,
            "daily_cap_exceeded",
            "daily cap exceeded",
            json!({}),
            ErrorClass::Validation,
        ),
        (
            401,
            "unauthorized",
            "token expired",
            json!({}),
            ErrorClass::Authentication,
        ),
    ] {
        server.reset().await;
        Mock::given(method("POST"))
            .and(path(CANCEL_PATH))
            .and(body_string(CANCEL_FULL_BODY))
            .respond_with(ResponseTemplate::new(status).set_body_json(api_error(
                code,
                message,
                detail.clone(),
            )))
            .expect(1)
            .mount(&server)
            .await;
        let err = a
            .cancel_resting_mock_order(ACCOUNT, ID, &scope, Some("manual"))
            .await
            .expect_err(code);
        assert_eq!(
            err,
            Error::Api {
                code: code.to_owned(),
                message: message.to_owned(),
                detail: detail.clone(),
                status: Some(status),
            },
            "{status} {code}: server error envelope must be preserved"
        );
        assert_eq!(err.class(), class, "{status} {code}: class");
        assert_request_count(&server, 1).await;
    }

    // 403 non-JSON body surfaces as Error::Http, no retry.
    server.reset().await;
    Mock::given(method("POST"))
        .and(path(CANCEL_PATH))
        .respond_with(ResponseTemplate::new(403).set_body_string("forbidden"))
        .expect(1)
        .mount(&server)
        .await;
    let err = a
        .cancel_resting_mock_order(ACCOUNT, ID, &scope, Some("manual"))
        .await
        .unwrap_err();
    assert_eq!(
        err,
        Error::Http {
            status: 403,
            body: "forbidden".into(),
        }
    );
    assert_eq!(err.class(), ErrorClass::Permission);
    assert_request_count(&server, 1).await;

    // 503: POST is sent exactly once even though the client uses retry(2).
    server.reset().await;
    Mock::given(method("POST"))
        .and(path(CANCEL_PATH))
        .respond_with(ResponseTemplate::new(503).set_body_string("upstream unavailable"))
        .expect(1)
        .mount(&server)
        .await;
    let err = a
        .cancel_resting_mock_order(ACCOUNT, ID, &scope, Some("manual"))
        .await
        .unwrap_err();
    assert_eq!(
        err,
        Error::Http {
            status: 503,
            body: "upstream unavailable".into(),
        }
    );
    assert_eq!(err.class(), ErrorClass::ServerError);
    assert_request_count(&server, 1).await;

    // 302/307: surface the redirect status, never follow to the target path.
    let target = "/v1/orders/other/cancel";
    for status in [302u16, 307] {
        server.reset().await;
        Mock::given(method("POST"))
            .and(path(CANCEL_PATH))
            .respond_with(ResponseTemplate::new(status).insert_header("Location", target))
            .expect(1)
            .mount(&server)
            .await;
        let err = a
            .cancel_resting_mock_order(ACCOUNT, ID, &scope, Some("manual"))
            .await
            .expect_err("redirect must not be followed");
        assert!(
            matches!(err, Error::Http { status: code, .. } if code == status),
            "{status}: expected Error::Http({status}), got {err:?}"
        );
        let requests = server.received_requests().await.unwrap();
        assert_eq!(requests.len(), 1);
        assert_eq!(requests[0].method.as_str(), "POST");
        assert_eq!(requests[0].url.path(), CANCEL_PATH);
        assert!(
            requests.iter().all(|request| request.url.path() != target),
            "{status}: redirect target must never be requested"
        );
    }
}

#[tokio::test]
async fn scoped_replace_maps_server_errors_without_retry_or_redirect() {
    let server = MockServer::start().await;
    let a = client(&server, true);
    let scope = symbol_scope();
    let request = ReplaceRequest::price("ignored-order-no", 1.001, false);

    for (status, code, message, detail, class) in [
        (
            400u16,
            "replace_scope_invalid",
            "scope 格式非法",
            json!({}),
            ErrorClass::Validation,
        ),
        (
            404,
            "not_found",
            "订单不存在",
            json!({}),
            ErrorClass::NotFound,
        ),
        (
            409,
            "replace_scope_mismatch",
            "scope 与目标订单不匹配",
            json!({}),
            ErrorClass::IdempotencyConflict,
        ),
        (
            400,
            "error",
            "bad request",
            json!({}),
            ErrorClass::Validation,
        ),
        (
            400,
            "risk_rejected",
            "order rejected by risk control",
            json!({"retryable": false}),
            ErrorClass::Validation,
        ),
        (
            400,
            "daily_cap_exceeded",
            "daily cap exceeded",
            json!({}),
            ErrorClass::Validation,
        ),
        (
            400,
            "insufficient_cash",
            "insufficient cash",
            json!({}),
            ErrorClass::Validation,
        ),
        (
            400,
            "insufficient_position",
            "insufficient position",
            json!({}),
            ErrorClass::Validation,
        ),
        (
            401,
            "unauthorized",
            "token expired",
            json!({}),
            ErrorClass::Authentication,
        ),
    ] {
        server.reset().await;
        Mock::given(method("POST"))
            .and(path(REPLACE_PATH))
            .and(body_string(REPLACE_PRICE_SYMBOL_BODY))
            .respond_with(ResponseTemplate::new(status).set_body_json(api_error(
                code,
                message,
                detail.clone(),
            )))
            .expect(1)
            .mount(&server)
            .await;
        let err = a
            .replace_resting_mock_order(ACCOUNT, ID, &request, &scope)
            .await
            .expect_err(code);
        assert_eq!(
            err,
            Error::Api {
                code: code.to_owned(),
                message: message.to_owned(),
                detail: detail.clone(),
                status: Some(status),
            },
            "{status} {code}: server error envelope must be preserved"
        );
        assert_eq!(err.class(), class, "{status} {code}: class");
        assert_request_count(&server, 1).await;
    }

    // 403 non-JSON body surfaces as Error::Http, no retry.
    server.reset().await;
    Mock::given(method("POST"))
        .and(path(REPLACE_PATH))
        .respond_with(ResponseTemplate::new(403).set_body_string("forbidden"))
        .expect(1)
        .mount(&server)
        .await;
    let err = a
        .replace_resting_mock_order(ACCOUNT, ID, &request, &scope)
        .await
        .unwrap_err();
    assert_eq!(
        err,
        Error::Http {
            status: 403,
            body: "forbidden".into(),
        }
    );
    assert_eq!(err.class(), ErrorClass::Permission);
    assert_request_count(&server, 1).await;

    // 503: POST is sent exactly once even though the client uses retry(2).
    server.reset().await;
    Mock::given(method("POST"))
        .and(path(REPLACE_PATH))
        .respond_with(ResponseTemplate::new(503).set_body_string("upstream unavailable"))
        .expect(1)
        .mount(&server)
        .await;
    let err = a
        .replace_resting_mock_order(ACCOUNT, ID, &request, &scope)
        .await
        .unwrap_err();
    assert_eq!(
        err,
        Error::Http {
            status: 503,
            body: "upstream unavailable".into(),
        }
    );
    assert_eq!(err.class(), ErrorClass::ServerError);
    assert_request_count(&server, 1).await;

    // 302/307: surface the redirect status, never follow to the target path.
    let target = "/v1/orders/other/replace";
    for status in [302u16, 307] {
        server.reset().await;
        Mock::given(method("POST"))
            .and(path(REPLACE_PATH))
            .respond_with(ResponseTemplate::new(status).insert_header("Location", target))
            .expect(1)
            .mount(&server)
            .await;
        let err = a
            .replace_resting_mock_order(ACCOUNT, ID, &request, &scope)
            .await
            .expect_err("redirect must not be followed");
        assert!(
            matches!(err, Error::Http { status: code, .. } if code == status),
            "{status}: expected Error::Http({status}), got {err:?}"
        );
        let requests = server.received_requests().await.unwrap();
        assert_eq!(requests.len(), 1);
        assert_eq!(requests[0].method.as_str(), "POST");
        assert_eq!(requests[0].url.path(), REPLACE_PATH);
        assert!(
            requests.iter().all(|request| request.url.path() != target),
            "{status}: redirect target must never be requested"
        );
    }
}

// ---------------------------------------------------------------------------
// Fail-closed receipt validation
// ---------------------------------------------------------------------------

async fn expect_cancel_decode_error(
    server: &MockServer,
    a: &AClient,
    scope: &RestingMockScope,
    label: &str,
    response: Value,
) {
    server.reset().await;
    Mock::given(method("POST"))
        .and(path(CANCEL_PATH))
        .respond_with(ResponseTemplate::new(200).set_body_json(response))
        .mount(server)
        .await;
    let err = a
        .cancel_resting_mock_order(ACCOUNT, ID, scope, Some("manual"))
        .await
        .expect_err(label);
    assert!(
        matches!(err, Error::Decode { .. }),
        "{label}: expected Error::Decode, got {err:?}"
    );
    assert_request_count(server, 1).await;
}

#[tokio::test]
async fn scoped_cancel_rejects_malformed_or_non_terminal_receipts_fail_closed() {
    let server = MockServer::start().await;
    let a = client(&server, true);
    let scope = full_scope();

    for (field, value) in [
        ("client_order_id", None),
        ("client_order_id", Some(json!("different"))),
        ("status", None),
        ("status", Some(json!(null))),
        ("status", Some(json!("FutureStatus"))),
        ("status", Some(json!("Confirmed"))),
        ("status_semantic", None),
        ("status_semantic", Some(json!(null))),
        ("status_semantic", Some(json!(1))),
        ("status_semantic", Some(json!("mystery"))),
        ("status_semantic", Some(json!("working"))),
        ("status_semantic", Some(json!("filled"))),
        ("is_final", None),
        ("is_final", Some(json!(null))),
        ("is_final", Some(json!(false))),
        ("is_final", Some(json!("true"))),
        ("fills", Some(json!({"seq": 1}))),
        ("fills", Some(json!("fills"))),
        ("fills", Some(json!(null))),
        (
            "fills",
            Some(json!([{"seq": 1, "price": 0.482, "quantity": 37.5}])),
        ),
        (
            "fills",
            Some(json!([{"price": 0.482, "quantity": 37.5, "filled_at_ms": FILLED_AT}])),
        ),
        (
            "fills",
            Some(
                json!([{"seq": "1", "price": 0.482, "quantity": 37.5, "filled_at_ms": FILLED_AT}]),
            ),
        ),
        (
            "fills",
            Some(json!([{"seq": 0, "price": 0.482, "quantity": 37.5, "filled_at_ms": FILLED_AT}])),
        ),
        (
            "fills",
            Some(json!([{"seq": 2, "price": 0.482, "quantity": 37.5, "filled_at_ms": FILLED_AT}])),
        ),
        (
            "fills",
            Some(json!([
                {"seq": 1, "price": 0.482, "quantity": 37.5, "filled_at_ms": FILLED_AT},
                {"seq": 3, "price": 0.482, "quantity": 1.0, "filled_at_ms": FILLED_AT + 1}
            ])),
        ),
        (
            "fills",
            Some(json!([{"seq": 1, "price": 0.0, "quantity": 37.5, "filled_at_ms": FILLED_AT}])),
        ),
        (
            "fills",
            Some(json!([{"seq": 1, "price": -0.482, "quantity": 37.5, "filled_at_ms": FILLED_AT}])),
        ),
        (
            "fills",
            Some(json!([{"seq": 1, "price": 0.482, "quantity": 0.0, "filled_at_ms": FILLED_AT}])),
        ),
        (
            "fills",
            Some(json!([{"seq": 1, "price": 0.482, "quantity": -1.0, "filled_at_ms": FILLED_AT}])),
        ),
        (
            "fills",
            Some(
                json!([{"seq": 1, "price": "0.482", "quantity": 37.5, "filled_at_ms": FILLED_AT}]),
            ),
        ),
    ] {
        let mut response = cancelled_receipt();
        patch_field(&mut response, field, value.clone());
        expect_cancel_decode_error(
            &server,
            &a,
            &scope,
            &format!("cancel {field}={value:?}"),
            response,
        )
        .await;
    }

    // Cancel success is terminal-only: consistent Working / PartiallyFilled
    // receipts are still rejected.
    let mut working = cancelled_receipt();
    working["status"] = json!("Working");
    working["status_semantic"] = json!("working");
    working["is_final"] = json!(false);
    working.as_object_mut().unwrap().remove("fills");
    expect_cancel_decode_error(&server, &a, &scope, "cancel Working", working).await;

    let mut partial = cancelled_receipt();
    partial["status"] = json!("PartiallyFilled");
    partial["status_semantic"] = json!("partially_filled");
    partial["is_final"] = json!(false);
    partial["fills"] = one_fill();
    expect_cancel_decode_error(&server, &a, &scope, "cancel PartiallyFilled", partial).await;

    // An empty object defaults every Order field to None and must not decode.
    expect_cancel_decode_error(&server, &a, &scope, "cancel empty object", json!({})).await;

    // Malformed JSON is a Decode error carrying the raw body.
    server.reset().await;
    Mock::given(method("POST"))
        .and(path(CANCEL_PATH))
        .respond_with(ResponseTemplate::new(200).set_body_string("{broken"))
        .mount(&server)
        .await;
    let err = a
        .cancel_resting_mock_order(ACCOUNT, ID, &scope, Some("manual"))
        .await
        .unwrap_err();
    assert!(
        matches!(&err, Error::Decode { body, .. } if body.as_str() == "{broken"),
        "broken JSON: expected Decode with raw body, got {err:?}"
    );
    assert_request_count(&server, 1).await;
}

async fn expect_replace_decode_error(
    server: &MockServer,
    a: &AClient,
    scope: &RestingMockScope,
    request: &ReplaceRequest,
    label: &str,
    response: Value,
) {
    server.reset().await;
    Mock::given(method("POST"))
        .and(path(REPLACE_PATH))
        .respond_with(ResponseTemplate::new(200).set_body_json(response))
        .mount(server)
        .await;
    let err = a
        .replace_resting_mock_order(ACCOUNT, ID, request, scope)
        .await
        .expect_err(label);
    assert!(
        matches!(err, Error::Decode { .. }),
        "{label}: expected Error::Decode, got {err:?}"
    );
    assert_request_count(server, 1).await;
}

#[tokio::test]
async fn scoped_replace_rejects_malformed_or_mismatched_receipts_fail_closed() {
    let server = MockServer::start().await;
    let a = client(&server, true);
    let scope = symbol_scope();
    let request = ReplaceRequest::price("ignored-order-no", 1.001, false);

    for (field, value) in [
        ("client_order_id", None),
        ("client_order_id", Some(json!("different"))),
        ("status", None),
        ("status", Some(json!(null))),
        ("status", Some(json!("FutureStatus"))),
        ("status_semantic", None),
        ("status_semantic", Some(json!(null))),
        ("status_semantic", Some(json!(1))),
        ("status_semantic", Some(json!("mystery"))),
        ("status_semantic", Some(json!("cancelled"))),
        ("status_semantic", Some(json!("filled"))),
        ("status_semantic", Some(json!("partially_filled"))),
        ("is_final", None),
        ("is_final", Some(json!(null))),
        ("is_final", Some(json!(true))),
        ("is_final", Some(json!("false"))),
        ("fills", Some(json!({"seq": 1}))),
        ("fills", Some(json!("fills"))),
        ("fills", Some(json!(null))),
        (
            "fills",
            Some(json!([{"seq": 1, "price": 0.482, "quantity": 37.5}])),
        ),
        (
            "fills",
            Some(json!([{"price": 0.482, "quantity": 37.5, "filled_at_ms": FILLED_AT}])),
        ),
        (
            "fills",
            Some(json!([{"seq": 0, "price": 0.482, "quantity": 37.5, "filled_at_ms": FILLED_AT}])),
        ),
        (
            "fills",
            Some(json!([{"seq": 2, "price": 0.482, "quantity": 37.5, "filled_at_ms": FILLED_AT}])),
        ),
        (
            "fills",
            Some(json!([
                {"seq": 1, "price": 0.482, "quantity": 37.5, "filled_at_ms": FILLED_AT},
                {"seq": 3, "price": 0.482, "quantity": 1.0, "filled_at_ms": FILLED_AT + 1}
            ])),
        ),
        (
            "fills",
            Some(json!([{"seq": 1, "price": 0.0, "quantity": 37.5, "filled_at_ms": FILLED_AT}])),
        ),
        (
            "fills",
            Some(json!([{"seq": 1, "price": 0.482, "quantity": -1.0, "filled_at_ms": FILLED_AT}])),
        ),
        ("price", None),
        ("price", Some(json!(null))),
        ("price", Some(json!(0.0))),
        ("price", Some(json!(-1.0))),
        ("price", Some(json!(1.002))),
        ("price", Some(json!("1.001"))),
        ("quantity", None),
        ("quantity", Some(json!(null))),
        ("quantity", Some(json!(0.0))),
        ("quantity", Some(json!(-1.0))),
        ("quantity", Some(json!("100.0"))),
        ("replace_status", None),
        ("replace_status", Some(json!(null))),
        ("replace_status", Some(json!("failed"))),
        ("replace_status", Some(json!("requested"))),
        ("replace_status", Some(json!("Confirmed"))),
        ("replace_status", Some(json!(""))),
        ("replace_status", Some(json!(1))),
    ] {
        let mut response = replace_working_receipt();
        patch_field(&mut response, field, value.clone());
        expect_replace_decode_error(
            &server,
            &a,
            &scope,
            &request,
            &format!("replace {field}={value:?}"),
            response,
        )
        .await;
    }

    // Consistent status/semantic pairs that still contradict each other or the
    // finality flag must fail closed.
    let mut confirmed_bad_semantic = replace_working_receipt();
    confirmed_bad_semantic["status"] = json!("Confirmed");
    confirmed_bad_semantic["status_semantic"] = json!("cancelled");
    confirmed_bad_semantic["is_final"] = json!(true);
    expect_replace_decode_error(
        &server,
        &a,
        &scope,
        &request,
        "replace Confirmed with cancelled semantic",
        confirmed_bad_semantic,
    )
    .await;

    let mut confirmed_not_final = replace_working_receipt();
    confirmed_not_final["status"] = json!("Confirmed");
    confirmed_not_final["status_semantic"] = json!("filled");
    confirmed_not_final["is_final"] = json!(false);
    expect_replace_decode_error(
        &server,
        &a,
        &scope,
        &request,
        "replace Confirmed with is_final=false",
        confirmed_not_final,
    )
    .await;

    let mut confirmed_bad_semantic = replace_working_receipt();
    confirmed_bad_semantic["status"] = json!("Confirmed");
    confirmed_bad_semantic["status_semantic"] = json!("working");
    confirmed_bad_semantic["is_final"] = json!(true);
    expect_replace_decode_error(
        &server,
        &a,
        &scope,
        &request,
        "replace Confirmed with working semantic",
        confirmed_bad_semantic,
    )
    .await;

    // Partial fill receipt with a non-terminal status must still match the
    // requested price and keep a valid fill sequence.
    let mut partial_price_mismatch = replace_working_receipt();
    partial_price_mismatch["status"] = json!("PartiallyFilled");
    partial_price_mismatch["status_semantic"] = json!("partially_filled");
    partial_price_mismatch["fills"] = one_fill();
    partial_price_mismatch["price"] = json!(1.002);
    expect_replace_decode_error(
        &server,
        &a,
        &scope,
        &request,
        "replace PartiallyFilled with mismatched requested price",
        partial_price_mismatch,
    )
    .await;

    // Request-dependent checks: new_quantity must echo in the response quantity.
    let quantity_request = ReplaceRequest::quantity("ignored-order-no", 200, false);
    let mut quantity_mismatch = replace_working_receipt();
    quantity_mismatch["quantity"] = json!(199.0);
    expect_replace_decode_error(
        &server,
        &a,
        &scope,
        &quantity_request,
        "replace quantity request mismatch",
        quantity_mismatch,
    )
    .await;

    let both_request = ReplaceRequest::price("ignored-order-no", 1.001, false).with_quantity(150);
    let mut both_bad_quantity = replace_working_receipt();
    both_bad_quantity["quantity"] = json!(149.0);
    expect_replace_decode_error(
        &server,
        &a,
        &scope,
        &both_request,
        "replace price+quantity request quantity mismatch",
        both_bad_quantity,
    )
    .await;

    let mut both_bad_price = replace_working_receipt();
    both_bad_price["quantity"] = json!(150.0);
    both_bad_price["price"] = json!(1.002);
    expect_replace_decode_error(
        &server,
        &a,
        &scope,
        &both_request,
        "replace price+quantity request price mismatch",
        both_bad_price,
    )
    .await;

    expect_replace_decode_error(
        &server,
        &a,
        &scope,
        &request,
        "replace empty object",
        json!({}),
    )
    .await;
}
