//! M26 acceptance tests (TODO-M26 §1 T1–T4 / §3 M26-A1..A6).
//!
//! Public-API integration tests covering:
//! - BC-15: `ClientConfig`, `HttpClient`, `AClient`, `TwClient`, `FtClient`
//!   and TW `LoginRequest` `Debug` output redacts secrets (`token`,
//!   `password`, `pfx_pass` → `Some("***")` / `None`).
//! - BC-16: `HttpClient` builds one `HeaderMap` where built-in headers
//!   (`user-agent`, `x-request-id`, auth header, body `content-type`) replace
//!   same-name (case-insensitive) `default_headers` values instead of
//!   appending duplicates; non-conflicting custom headers are preserved;
//!   invalid default header names/values return `Error::Transport` with zero
//!   HTTP and without echoing the value.
//!
//! Wiremock loopback only: no real network, no credentials, no real money.
//! TDD: written red before the implementation (TODO-M26).

use std::time::Duration;

use broker_client::http::HttpClient;
use broker_client::{AuthMethod, ClientConfig, Error};
use reqwest::Method;
use serde_json::{Value, json};
use wiremock::matchers::{method, path};
use wiremock::{Mock, MockServer, Request, ResponseTemplate};

fn header_values(request: &Request, name: &str) -> Vec<String> {
    request
        .headers
        .get_all(name)
        .iter()
        .map(|value| {
            value
                .to_str()
                .expect("header value must be ASCII")
                .to_owned()
        })
        .collect()
}

async fn mount_ok_get(server: &MockServer, route: &str) {
    Mock::given(method("GET"))
        .and(path(route))
        .respond_with(ResponseTemplate::new(200).set_body_string("ok"))
        .mount(server)
        .await;
}

async fn mount_ok_post_json(server: &MockServer, route: &str) {
    Mock::given(method("POST"))
        .and(path(route))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({"ok": true})))
        .mount(server)
        .await;
}

// ---------------------------------------------------------------------------
// M26-A1 — BC-15: ClientConfig Debug redaction
// ---------------------------------------------------------------------------

#[test]
fn a1_client_config_debug_redacts_token_and_keeps_other_fields_readable() {
    let config = ClientConfig::new("http://127.0.0.1:8787")
        .token("SECRET")
        .auth_method(AuthMethod::XAuthToken)
        .timeout(Duration::from_secs(7))
        .retry(1)
        .ws_max_reconnect_attempts(3)
        .ws_base_backoff_ms(250)
        .ws_base_url("ws://127.0.0.1:8788/ws")
        .user_agent("ua-field")
        .default_header("X-Custom", "yes");

    let debug = format!("{config:?}");

    assert!(
        !debug.contains("SECRET"),
        "ClientConfig Debug must not leak token plaintext: {debug}"
    );
    assert!(
        debug.contains("token: Some(\"***\")"),
        "ClientConfig Debug must render token as Some(\"***\"): {debug}"
    );
    assert!(debug.contains("ClientConfig"), "debug: {debug}");
    assert!(
        debug.contains("base_url: \"http://127.0.0.1:8787\""),
        "base_url must stay readable: {debug}"
    );
    assert!(
        debug.contains("auth_method: XAuthToken"),
        "auth_method must stay readable: {debug}"
    );
    assert!(
        debug.contains("timeout: 7s"),
        "timeout must stay readable: {debug}"
    );
    assert!(
        debug.contains("retry: 1"),
        "retry must stay readable: {debug}"
    );
    assert!(
        debug.contains("ws_max_reconnect_attempts: 3"),
        "ws_max_reconnect_attempts must stay readable: {debug}"
    );
    assert!(
        debug.contains("ws_base_backoff_ms: 250"),
        "ws_base_backoff_ms must stay readable: {debug}"
    );
    assert!(
        debug.contains("ws_base_url: Some(\"ws://127.0.0.1:8788/ws\")"),
        "ws_base_url must stay readable: {debug}"
    );
    assert!(
        debug.contains("user_agent: \"ua-field\""),
        "user_agent must stay readable: {debug}"
    );
    assert!(
        debug.contains("default_headers: {") && debug.contains("\"X-Custom\": \"yes\""),
        "default_headers must stay readable: {debug}"
    );

    // Public field type/semantics unchanged: token is still Option<String>,
    // Clone/PartialEq still compare the real value.
    assert_eq!(config.token.as_deref(), Some("SECRET"));
    assert_eq!(config.clone(), config);
    assert_ne!(config.clone().token("OTHER"), config);
}

#[test]
fn a1_client_config_debug_without_token_prints_none() {
    let debug = format!("{:?}", ClientConfig::new("http://x"));
    assert!(
        debug.contains("token: None"),
        "missing token must render as None: {debug}"
    );
    assert!(
        !debug.contains("Some(\"***\")"),
        "missing token must not render as Some(\"***\"): {debug}"
    );
}

#[test]
fn a1_client_config_debug_empty_token_prints_some_masked() {
    let config = ClientConfig::new("http://x").token("");
    let debug = format!("{config:?}");
    assert!(
        debug.contains("token: Some(\"***\")"),
        "empty token must render as Some(\"***\"): {debug}"
    );
    assert!(
        !debug.contains("token: Some(\"\")"),
        "empty token must not leak the empty plaintext form: {debug}"
    );
    assert_eq!(config.token.as_deref(), Some(""));
}

// ---------------------------------------------------------------------------
// M26-A2 — BC-15: nested client Debug redaction
// ---------------------------------------------------------------------------

#[test]
fn a2_http_client_debug_redacts_token() {
    let client = HttpClient::new(ClientConfig::new("http://127.0.0.1:8787").token("SECRET"));
    let debug = format!("{client:?}");
    assert!(
        !debug.contains("SECRET"),
        "HttpClient Debug must not leak token plaintext: {debug}"
    );
    assert!(
        debug.contains("Some(\"***\")"),
        "HttpClient Debug must show masked token: {debug}"
    );
}

#[cfg(feature = "client-a")]
#[test]
fn a2_a_client_debug_redacts_token() {
    let client =
        broker_client::AClient::new(ClientConfig::new("http://127.0.0.1:8787").token("SECRET"));
    let debug = format!("{client:?}");
    assert!(
        !debug.contains("SECRET"),
        "AClient Debug must not leak token plaintext: {debug}"
    );
    assert!(
        debug.contains("Some(\"***\")"),
        "AClient Debug must show masked token: {debug}"
    );
}

#[cfg(feature = "client-tw")]
#[test]
fn a2_tw_client_debug_redacts_token() {
    let client =
        broker_client::TwClient::new(ClientConfig::new("http://127.0.0.1:8000").token("SECRET"));
    let debug = format!("{client:?}");
    assert!(
        !debug.contains("SECRET"),
        "TwClient Debug must not leak token plaintext: {debug}"
    );
    assert!(
        debug.contains("Some(\"***\")"),
        "TwClient Debug must show masked token: {debug}"
    );
}

#[cfg(feature = "client-ft")]
#[test]
fn a2_ft_client_debug_redacts_token() {
    let client =
        broker_client::FtClient::new(ClientConfig::new("http://127.0.0.1:8789").token("SECRET"));
    let debug = format!("{client:?}");
    assert!(
        !debug.contains("SECRET"),
        "FtClient Debug must not leak token plaintext: {debug}"
    );
    assert!(
        debug.contains("Some(\"***\")"),
        "FtClient Debug must show masked token: {debug}"
    );
}

// ---------------------------------------------------------------------------
// M26-A3 — BC-15-sweep: TW LoginRequest Debug redaction
// ---------------------------------------------------------------------------

#[cfg(feature = "client-tw")]
#[test]
fn a3_login_request_debug_redacts_password_and_pfx_pass() {
    let request =
        broker_client::LoginRequest::new("acct-1", "PW-SECRET", "/tmp/cert.pfx", "PFX-SECRET");
    let debug = format!("{request:?}");

    assert!(
        !debug.contains("PW-SECRET"),
        "LoginRequest Debug must not leak password: {debug}"
    );
    assert!(
        !debug.contains("PFX-SECRET"),
        "LoginRequest Debug must not leak pfx_pass: {debug}"
    );
    assert!(
        debug.contains("password: Some(\"***\")"),
        "password must render as Some(\"***\"): {debug}"
    );
    assert!(
        debug.contains("pfx_pass: Some(\"***\")"),
        "pfx_pass must render as Some(\"***\"): {debug}"
    );
    assert!(
        debug.contains("acct-1"),
        "account must stay readable: {debug}"
    );
    assert!(
        debug.contains("/tmp/cert.pfx"),
        "pfx_path must stay readable: {debug}"
    );

    // Serialization must be unchanged: the wire body still carries real values.
    let value = serde_json::to_value(&request).expect("LoginRequest must serialize");
    assert_eq!(
        value,
        json!({
            "account": "acct-1",
            "password": "PW-SECRET",
            "pfx_path": "/tmp/cert.pfx",
            "pfx_pass": "PFX-SECRET"
        })
    );
}

#[cfg(feature = "client-tw")]
#[test]
fn a3_login_request_empty_debug_prints_none() {
    let debug = format!("{:?}", broker_client::LoginRequest::empty());
    assert!(
        debug.contains("password: None"),
        "empty login request must render password as None: {debug}"
    );
    assert!(
        debug.contains("pfx_pass: None"),
        "empty login request must render pfx_pass as None: {debug}"
    );
    assert!(
        !debug.contains("Some(\"***\")"),
        "empty login request must not render masked Some: {debug}"
    );
}

// ---------------------------------------------------------------------------
// M26-A4 — BC-16: auth header overrides same-name default headers
// ---------------------------------------------------------------------------

#[tokio::test]
async fn a4_bearer_precedence_over_authorization_case_variants() {
    for key in [
        "Authorization",
        "authorization",
        "AUTHORIZATION",
        "AuThOrIzAtIoN",
    ] {
        let server = MockServer::start().await;
        mount_ok_get(&server, "/v1/health").await;

        let config = ClientConfig::new(server.uri())
            .retry(0)
            .token("new")
            .default_header(key, "old");
        let client = HttpClient::new(config);

        let text = client
            .get_text("/v1/health")
            .await
            .expect("GET must succeed");
        assert_eq!(text, "ok");

        let requests = server.received_requests().await.unwrap();
        assert_eq!(requests.len(), 1, "case variant {key}: one HTTP request");
        let values = header_values(&requests[0], "authorization");
        assert_eq!(
            values,
            vec!["Bearer new".to_owned()],
            "case variant {key}: built-in Bearer auth must replace the default header (exactly one)"
        );
        assert!(
            header_values(&requests[0], "x-auth-token").is_empty(),
            "case variant {key}: Bearer must not send x-auth-token"
        );
    }
}

#[tokio::test]
async fn a4_x_auth_token_precedence_over_default_header() {
    for key in ["X-Auth-Token", "x-auth-token"] {
        let server = MockServer::start().await;
        mount_ok_get(&server, "/v1/health").await;

        let config = ClientConfig::new(server.uri())
            .retry(0)
            .auth_method(AuthMethod::XAuthToken)
            .token("new")
            .default_header(key, "old");
        let client = HttpClient::new(config);

        let text = client
            .get_text("/v1/health")
            .await
            .expect("GET must succeed");
        assert_eq!(text, "ok");

        let requests = server.received_requests().await.unwrap();
        assert_eq!(requests.len(), 1, "case variant {key}: one HTTP request");
        let values = header_values(&requests[0], "x-auth-token");
        assert_eq!(
            values,
            vec!["new".to_owned()],
            "case variant {key}: built-in XAuthToken must replace the default header (exactly one)"
        );
        assert!(
            header_values(&requests[0], "authorization").is_empty(),
            "case variant {key}: XAuthToken must not send authorization"
        );
    }
}

#[tokio::test]
async fn a4_no_token_leaves_user_auth_default_header_untouched() {
    // No built-in auth header is emitted when token is absent, so a user
    // default header with that name is sent once as configured.
    let server = MockServer::start().await;
    mount_ok_get(&server, "/v1/health").await;

    let config = ClientConfig::new(server.uri())
        .retry(0)
        .default_header("Authorization", "custom-token");
    let client = HttpClient::new(config);
    client.get_text("/v1/health").await.expect("GET ok");

    let requests = server.received_requests().await.unwrap();
    assert_eq!(requests.len(), 1);
    let values = header_values(&requests[0], "authorization");
    assert_eq!(values, vec!["custom-token".to_owned()]);
}

// ---------------------------------------------------------------------------
// M26-A5 — BC-16: other built-in headers and custom headers
// ---------------------------------------------------------------------------

#[tokio::test]
async fn a5_custom_default_header_is_preserved_once() {
    let server = MockServer::start().await;
    mount_ok_get(&server, "/v1/health").await;

    let config = ClientConfig::new(server.uri())
        .retry(0)
        .default_header("X-Custom", "yes");
    let client = HttpClient::new(config);
    client.get_text("/v1/health").await.expect("GET ok");

    let requests = server.received_requests().await.unwrap();
    assert_eq!(requests.len(), 1);
    let values = header_values(&requests[0], "x-custom");
    assert_eq!(
        values,
        vec!["yes".to_owned()],
        "non-conflicting custom header must be sent exactly once with its value"
    );
}

#[tokio::test]
async fn a5_explicit_request_id_overrides_default_header() {
    let server = MockServer::start().await;
    mount_ok_get(&server, "/v1/health").await;

    let config = ClientConfig::new(server.uri())
        .retry(0)
        .default_header("X-Request-Id", "old");
    let client = HttpClient::new(config);
    client
        .send_raw(Method::GET, "/v1/health", &[], Some("custom-id"))
        .await
        .expect("GET ok");

    let requests = server.received_requests().await.unwrap();
    assert_eq!(requests.len(), 1);
    let values = header_values(&requests[0], "x-request-id");
    assert_eq!(
        values,
        vec!["custom-id".to_owned()],
        "built-in x-request-id must replace the default header (exactly one)"
    );
}

#[tokio::test]
async fn a5_generated_request_id_overrides_default_header() {
    let server = MockServer::start().await;
    mount_ok_get(&server, "/v1/health").await;

    let config = ClientConfig::new(server.uri())
        .retry(0)
        .default_header("X-Request-Id", "old");
    let client = HttpClient::new(config);
    client.get_text("/v1/health").await.expect("GET ok");

    let requests = server.received_requests().await.unwrap();
    assert_eq!(requests.len(), 1);
    let values = header_values(&requests[0], "x-request-id");
    assert_eq!(
        values.len(),
        1,
        "built-in generated x-request-id must replace the default header"
    );
    assert!(
        !values[0].is_empty(),
        "generated x-request-id must be non-empty"
    );
    assert_ne!(values[0], "old", "user default x-request-id must not win");
}

#[tokio::test]
async fn a5_user_agent_override_wins_once() {
    let server = MockServer::start().await;
    mount_ok_get(&server, "/v1/health").await;

    let config = ClientConfig::new(server.uri())
        .retry(0)
        .user_agent("test-agent")
        .default_header("User-Agent", "old");
    let client = HttpClient::new(config);
    client.get_text("/v1/health").await.expect("GET ok");

    let requests = server.received_requests().await.unwrap();
    assert_eq!(requests.len(), 1);
    let values = header_values(&requests[0], "user-agent");
    assert_eq!(
        values,
        vec!["test-agent".to_owned()],
        "config.user_agent must replace the default User-Agent header (exactly one)"
    );
}

#[tokio::test]
async fn a5_json_body_content_type_overrides_default_header() {
    let server = MockServer::start().await;
    mount_ok_post_json(&server, "/v1/echo").await;

    let config = ClientConfig::new(server.uri())
        .retry(0)
        .default_header("Content-Type", "text/plain");
    let client = HttpClient::new(config);
    let response: Value = client
        .post_json("/v1/echo", &json!({"hello": "world"}))
        .await
        .expect("POST ok");
    assert_eq!(response["ok"], true);

    let requests = server.received_requests().await.unwrap();
    assert_eq!(requests.len(), 1);
    let values = header_values(&requests[0], "content-type");
    assert_eq!(
        values,
        vec!["application/json".to_owned()],
        "built-in JSON content-type must replace the default header (exactly one)"
    );
}

#[tokio::test]
async fn a5_get_without_body_has_no_builtin_content_type() {
    let server = MockServer::start().await;
    mount_ok_get(&server, "/v1/health").await;

    let config = ClientConfig::new(server.uri()).retry(0);
    let client = HttpClient::new(config);
    client.get_text("/v1/health").await.expect("GET ok");

    let requests = server.received_requests().await.unwrap();
    assert_eq!(requests.len(), 1);
    assert!(
        header_values(&requests[0], "content-type").is_empty(),
        "GET without body and without user content-type must not send content-type"
    );
    assert!(
        requests[0].body.is_empty(),
        "GET without body must have an empty body"
    );
}

#[tokio::test]
async fn a5_builtin_headers_each_appear_once_when_unconfigured() {
    let server = MockServer::start().await;
    mount_ok_get(&server, "/v1/health").await;

    let config = ClientConfig::new(server.uri())
        .retry(0)
        .token("t")
        .user_agent("ua-default");
    let client = HttpClient::new(config);
    client.get_text("/v1/health").await.expect("GET ok");

    let requests = server.received_requests().await.unwrap();
    assert_eq!(requests.len(), 1);
    let request = &requests[0];

    let authorization = header_values(request, "authorization");
    assert_eq!(authorization, vec!["Bearer t".to_owned()]);
    let request_id = header_values(request, "x-request-id");
    assert_eq!(request_id.len(), 1, "x-request-id must appear exactly once");
    assert!(!request_id[0].is_empty());
    let user_agent = header_values(request, "user-agent");
    assert_eq!(user_agent, vec!["ua-default".to_owned()]);
}

// ---------------------------------------------------------------------------
// M26-A6 — BC-16: invalid default headers fail closed with zero HTTP
// ---------------------------------------------------------------------------

#[tokio::test]
async fn a6_invalid_default_header_name_returns_transport_error_without_leaking_value() {
    let server = MockServer::start().await;
    mount_ok_get(&server, "/v1/health").await;

    let config = ClientConfig::new(server.uri())
        .retry(0)
        .default_header("bad header", "SECRETVAL");
    let client = HttpClient::new(config);

    match client.get_text("/v1/health").await {
        Err(Error::Transport(msg)) => {
            assert!(
                !msg.contains("SECRETVAL"),
                "transport error must not echo header value: {msg}"
            );
            assert!(
                msg.to_ascii_lowercase().contains("bad header"),
                "transport error should identify the offending header name: {msg}"
            );
        }
        Err(other) => panic!("expected Error::Transport for invalid header name, got {other:?}"),
        Ok(text) => panic!("expected Error::Transport, got Ok({text:?})"),
    }

    assert!(
        server.received_requests().await.unwrap().is_empty(),
        "invalid default header name must fail before any HTTP request"
    );
}

#[tokio::test]
async fn a6_invalid_default_header_value_returns_transport_error_without_leaking_value() {
    let server = MockServer::start().await;
    mount_ok_get(&server, "/v1/health").await;

    let config = ClientConfig::new(server.uri())
        .retry(0)
        .default_header("X-Bad", "SECRETVAL\nbad");
    let client = HttpClient::new(config);

    match client.get_text("/v1/health").await {
        Err(Error::Transport(msg)) => {
            assert!(
                !msg.contains("SECRETVAL"),
                "transport error must not echo header value: {msg}"
            );
            assert!(
                msg.to_ascii_lowercase().contains("x-bad"),
                "transport error should identify the offending header name: {msg}"
            );
        }
        Err(other) => panic!("expected Error::Transport for invalid header value, got {other:?}"),
        Ok(text) => panic!("expected Error::Transport, got Ok({text:?})"),
    }

    assert!(
        server.received_requests().await.unwrap().is_empty(),
        "invalid default header value must fail before any HTTP request"
    );
}
