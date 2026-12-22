#![cfg(feature = "client-ft")]
//! Wiremock contract tests for `FtClient::submit_order_routed` (M7 T2).
//!
//! Covers the `route_key` submit surface and idempotent replay / error mapping:
//! - `POST /v1/orders?route_key=<percent-encoded trimmed key>` (never `account`);
//! - empty/blank `route_key` and the read-only write gate reject with
//!   `Error::InvalidRequest` and zero HTTP;
//! - `dry_run=true` works on a default read-only client; `with_allow_writes(true)`
//!   is required for `dry_run=false`;
//! - `replayed: true` responses decode into `SubmitOrderResponse`;
//! - the existing `submit_order(account, ..)` request path/query/body bytes are
//!   unchanged (regression);
//! - 422 `route_error`, 422 `limit_exceeded`, 409 `idempotency_conflict` and
//!   403 `write_not_approved` map to `Error::Api`; non-JSON non-2xx stays
//!   `Error::Http`.
//!
//! All tests are local-only: they use a local wiremock server and never touch
//! the real FT server or any broker network endpoint.

use broker_client::client::ft::{
    CURRENCY_CNY, MARKET_CN_SZSE, ORDER_SIDE_BUY, ORDER_STATUS_SUBMITTED, ORDER_TYPE_LIMIT,
    SUBMIT_OUTCOME_UNSPECIFIED,
};
use broker_client::{
    ClientConfig, Error, FtClient, FtSymbol, SubmitOrderRequest, SubmitOrderResponse,
};
use serde_json::{Value, json};
use wiremock::matchers::{body_json, header, method, path};
use wiremock::{Mock, MockServer, ResponseTemplate};

fn test_client(server: &MockServer) -> FtClient {
    FtClient::new(
        ClientConfig::ft_default()
            .base_url(server.uri())
            .token("ft-token")
            .retry(0),
    )
}

fn sample_submit_request() -> SubmitOrderRequest {
    SubmitOrderRequest {
        client_order_id: "C20261217-001".to_owned(),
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
        parent_id: Some("P1".to_owned()),
        child_id: Some("C1".to_owned()),
        currency: CURRENCY_CNY.to_owned(),
    }
}

fn expected_submit_body(dry_run: bool) -> Value {
    json!({
        "client_order_id": "C20261217-001",
        "symbol": {"market": MARKET_CN_SZSE, "code": "000001"},
        "side": ORDER_SIDE_BUY,
        "price_e8": 1_050_000_000_i64,
        "quantity_e8": 10_000_000_000_i64,
        "order_type": ORDER_TYPE_LIMIT,
        "attempt": 0,
        "dry_run": dry_run,
        "parent_id": "P1",
        "child_id": "C1",
        "currency": CURRENCY_CNY
    })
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
async fn submit_order_routed_posts_trimmed_percent_encoded_route_key_without_account() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/v1/orders"))
        .and(header("authorization", "Bearer ft-token"))
        .and(body_json(expected_submit_body(true)))
        .respond_with(
            ResponseTemplate::new(200).set_body_json(sample_submit_response("C20261217-001")),
        )
        .mount(&server)
        .await;

    // Even with a default account configured and writes enabled, the routed
    // surface must only send `route_key` and never `account`.
    let client = test_client(&server)
        .with_default_account("sim-a")
        .with_allow_writes(true);
    let response = client
        .submit_order_routed("  sim/sub a+1  ", &sample_submit_request())
        .await
        .unwrap();

    assert_eq!(response.client_order_id, "C20261217-001");
    assert!(!response.replayed);
    assert_eq!(response.result.outcome, SUBMIT_OUTCOME_UNSPECIFIED);
    assert_eq!(response.result.status, "dry_run");
    assert_eq!(response.result.message, "dry_run validated");
    assert_eq!(response.ts_ms, Some(1_765_950_000_123));

    let requests = server.received_requests().await.unwrap();
    assert_eq!(requests.len(), 1);
    let request = &requests[0];
    assert_eq!(request.url.path(), "/v1/orders");
    // Trimmed key "sim/sub a+1" percent-encoded per RFC 3986 query value.
    assert_eq!(
        request.url.query(),
        Some("route_key=sim%2Fsub%20a%2B1"),
        "routed submit must send trimmed percent-encoded route_key and no account"
    );
    assert!(
        !request.url.query().unwrap_or_default().contains("account="),
        "routed submit must not send an account query parameter"
    );
    let body = String::from_utf8(request.body.clone()).unwrap();
    assert!(
        !body.contains("account"),
        "routed submit body must not carry account: {body}"
    );
    let body_json: Value = serde_json::from_str(&body).unwrap();
    assert_eq!(body_json, expected_submit_body(true));
    let body_keys: Vec<&str> = body_json
        .as_object()
        .unwrap()
        .keys()
        .map(String::as_str)
        .collect();
    for expected in [
        "client_order_id",
        "symbol",
        "side",
        "price_e8",
        "quantity_e8",
        "order_type",
        "attempt",
        "dry_run",
        "parent_id",
        "child_id",
        "currency",
    ] {
        assert!(
            body_keys.contains(&expected),
            "body must contain {expected}"
        );
    }
    assert_eq!(
        body_keys.len(),
        11,
        "no unexpected body fields: {body_keys:?}"
    );
    assert!(!body.contains("schema_version"));
    assert!(!body.contains("mock"));
}

#[tokio::test]
async fn submit_order_routed_dry_run_is_allowed_on_default_readonly_client() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/v1/orders"))
        .and(body_json(expected_submit_body(true)))
        .respond_with(
            ResponseTemplate::new(200).set_body_json(sample_submit_response("C20261217-001")),
        )
        .mount(&server)
        .await;

    let client = test_client(&server);
    assert!(!client.can_write());
    let response = client
        .submit_order_routed("sim-a", &sample_submit_request())
        .await
        .unwrap();
    assert_eq!(response.client_order_id, "C20261217-001");

    let requests = server.received_requests().await.unwrap();
    assert_eq!(requests.len(), 1);
    assert_eq!(requests[0].url.query(), Some("route_key=sim-a"));
}

#[tokio::test]
async fn submit_order_routed_rejects_blank_route_key_before_http() {
    let server = MockServer::start().await;
    let client = test_client(&server)
        .with_allow_writes(true)
        .with_default_account("sim-a");
    let mut real_request = sample_submit_request();
    real_request.dry_run = false;

    for blank in ["", " ", "   \t\n  "] {
        let error = client
            .submit_order_routed(blank, &sample_submit_request())
            .await
            .unwrap_err();
        assert!(
            matches!(error, Error::InvalidRequest(_)),
            "blank route_key {blank:?} must be Error::InvalidRequest, got {error:?}"
        );
        let error = client
            .submit_order_routed(blank, &real_request)
            .await
            .unwrap_err();
        assert!(
            matches!(error, Error::InvalidRequest(_)),
            "blank route_key {blank:?} with dry_run=false must be Error::InvalidRequest, got {error:?}"
        );
    }
    assert!(
        server.received_requests().await.unwrap().is_empty(),
        "blank route_key must be rejected before sending any HTTP request"
    );
}

#[tokio::test]
async fn submit_order_routed_write_gate_rejects_real_write_without_http() {
    let server = MockServer::start().await;
    let client = test_client(&server).with_default_account("sim-a");
    assert!(!client.can_write());

    let mut request = sample_submit_request();
    request.dry_run = false;
    let error = client
        .submit_order_routed("sim-a", &request)
        .await
        .unwrap_err();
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
async fn submit_order_routed_with_allow_writes_sends_real_order() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/v1/orders"))
        .and(header("authorization", "Bearer ft-token"))
        .and(body_json(expected_submit_body(false)))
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
                "fill_price_e8": 1_050_000_000_i64,
                "filled_quantity_e8": 10_000_000_000_i64,
                "order_no": "12345",
                "message": "accepted",
                "currency": CURRENCY_CNY
            },
            "ts_ms": 1765950000456_i64
        })))
        .mount(&server)
        .await;

    let client = test_client(&server)
        .with_allow_writes(true)
        .with_default_account("sim-a");
    let mut request = sample_submit_request();
    request.dry_run = false;
    let response = client.submit_order_routed("sim-a", &request).await.unwrap();
    assert_eq!(response.client_order_id, "C20261217-001");
    assert_eq!(response.result.outcome, "SUBMIT_OUTCOME_ACCEPTED");
    assert_eq!(response.result.status, ORDER_STATUS_SUBMITTED);
    assert_eq!(response.result.order_no.as_deref(), Some("12345"));
    assert_eq!(response.result.fill_price_e8, Some(1_050_000_000));
    assert_eq!(response.result.filled_quantity_e8, Some(10_000_000_000));

    let requests = server.received_requests().await.unwrap();
    assert_eq!(requests.len(), 1);
    assert_eq!(requests[0].url.path(), "/v1/orders");
    assert_eq!(requests[0].url.query(), Some("route_key=sim-a"));
    let body: Value = serde_json::from_slice(&requests[0].body).unwrap();
    assert_eq!(body, expected_submit_body(false));
}

#[tokio::test]
async fn submit_order_routed_parses_replayed_response() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/v1/orders"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "client_order_id": "C20261217-001",
            "replayed": true,
            "result": {
                "outcome": "SUBMIT_OUTCOME_ACCEPTED",
                "status": ORDER_STATUS_SUBMITTED,
                "code": "0",
                "reason": "idempotent_replay",
                "retryable": false,
                "http_status": 200,
                "order_no": "12345",
                "message": "replayed",
                "currency": CURRENCY_CNY,
                "future_result_field": "kept"
            },
            "ts_ms": 1765950000999_i64,
            "future_top_field": true
        })))
        .mount(&server)
        .await;

    let client = test_client(&server);
    let response: SubmitOrderResponse = client
        .submit_order_routed("sim-a", &sample_submit_request())
        .await
        .unwrap();
    assert_eq!(response.client_order_id, "C20261217-001");
    assert!(response.replayed);
    assert_eq!(response.result.outcome, "SUBMIT_OUTCOME_ACCEPTED");
    assert_eq!(response.result.status, ORDER_STATUS_SUBMITTED);
    assert_eq!(response.result.code, "0");
    assert_eq!(response.result.reason, "idempotent_replay");
    assert!(!response.result.retryable);
    assert_eq!(response.result.http_status, 200);
    assert_eq!(response.result.order_no.as_deref(), Some("12345"));
    assert_eq!(response.result.message, "replayed");
    assert_eq!(response.result.extra["future_result_field"], "kept");
    assert_eq!(response.ts_ms, Some(1_765_950_000_999));
    assert_eq!(response.extra["future_top_field"], true);

    let requests = server.received_requests().await.unwrap();
    assert_eq!(requests.len(), 1);
    assert_eq!(requests[0].url.query(), Some("route_key=sim-a"));
}

#[tokio::test]
async fn submit_order_account_path_request_is_byte_identical() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/v1/orders"))
        .and(header("authorization", "Bearer ft-token"))
        .and(body_json(expected_submit_body(true)))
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

    let requests = server.received_requests().await.unwrap();
    assert_eq!(requests.len(), 1);
    let request = &requests[0];
    assert_eq!(request.url.path(), "/v1/orders");
    assert_eq!(
        request.url.query(),
        Some("account=sim-a"),
        "existing account submit path must be unchanged"
    );
    // Byte-for-byte body serialization of SubmitOrderRequest (field order and
    // omitted optional fields unchanged from 0.4.2).
    let expected_body = concat!(
        r#"{"client_order_id":"C20261217-001","#,
        r#""symbol":{"market":"MARKET_CN_SZSE","code":"000001"},"#,
        r#""side":"ORDER_SIDE_BUY","#,
        r#""price_e8":1050000000,"#,
        r#""quantity_e8":10000000000,"#,
        r#""order_type":"ORDER_TYPE_LIMIT","#,
        r#""attempt":0,"#,
        r#""dry_run":true,"#,
        r#""parent_id":"P1","#,
        r#""child_id":"C1","#,
        r#""currency":"CURRENCY_CNY"}"#
    );
    let actual_body = String::from_utf8(request.body.clone()).unwrap();
    assert_eq!(
        actual_body, expected_body,
        "existing submit_order request body bytes must not change"
    );
}

#[tokio::test]
async fn submit_order_routed_maps_api_error_envelopes() {
    let cases: [(u16, &str, &str, Value); 4] = [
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
        (
            409,
            "idempotency_conflict",
            "payload differs",
            json!({"attempt": 0}),
        ),
        (
            403,
            "write_not_approved",
            "write gate not approved",
            Value::Null,
        ),
    ];

    for (status, expected_code, expected_message, expected_detail) in cases {
        let server = MockServer::start().await;
        let mut error_body = json!({"code": expected_code, "message": expected_message});
        if !expected_detail.is_null() {
            error_body["detail"] = expected_detail.clone();
        }
        Mock::given(method("POST"))
            .and(path("/v1/orders"))
            .respond_with(ResponseTemplate::new(status).set_body_json(json!({"error": error_body})))
            .mount(&server)
            .await;

        let client = test_client(&server).with_allow_writes(true);
        let error = client
            .submit_order_routed("sim-a", &sample_submit_request())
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
        assert_eq!(requests.len(), 1, "POST must not be retried");
        assert_eq!(requests[0].url.query(), Some("route_key=sim-a"));
    }
}

#[tokio::test]
async fn submit_order_routed_non_json_error_stays_http() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/v1/orders"))
        .respond_with(ResponseTemplate::new(502).set_body_string("upstream boom"))
        .mount(&server)
        .await;

    let client = test_client(&server).with_allow_writes(true);
    let error = client
        .submit_order_routed("sim-a", &sample_submit_request())
        .await
        .unwrap_err();
    assert!(
        matches!(
            error,
            Error::Http { status: 502, ref body } if body == "upstream boom"
        ),
        "expected Error::Http for non-JSON 502, got {error:?}"
    );
}
