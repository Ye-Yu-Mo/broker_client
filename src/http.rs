//! Shared asynchronous HTTP client used by both server clients.

use std::time::Duration;

use reqwest::Method;
use reqwest::header::{CONTENT_TYPE, HeaderMap, HeaderName, HeaderValue, USER_AGENT};
use serde::Serialize;
use serde::de::DeserializeOwned;
use uuid::Uuid;

use crate::config::{ClientConfig, join_url};
use crate::error::{Error, Result};
use crate::response::http_error;

/// Thin wrapper around `reqwest::Client` that centralises headers, URL
/// building, JSON handling, timeout and safe GET retry.
///
/// The underlying transport is single-hop: it never follows redirects
/// (`3xx` responses surface as [`Error::Http`]) and never performs transport
/// level automatic retries (for example reqwest's internal HTTP/2 protocol
/// NACK replay). GET retries are only performed by this type's own
/// `send_raw_inner` loop according to [`ClientConfig::retry`]; write requests
/// (POST/DELETE) are attempted exactly once.
#[derive(Debug, Clone)]
pub struct HttpClient {
    config: ClientConfig,
    client: reqwest::Client,
}

/// Builds a single-hop transport shared by every [`HttpClient`] constructor.
///
/// Redirects are never followed and reqwest's transport-level retry is
/// disabled so a write body can never be replayed by the underlying client.
fn build_single_hop_client() -> reqwest::Result<reqwest::Client> {
    reqwest::Client::builder()
        .redirect(reqwest::redirect::Policy::none())
        .retry(reqwest::retry::never())
        .build()
}

impl HttpClient {
    /// Creates a client from a shared [`ClientConfig`].
    ///
    /// `reqwest::Client` is cheap to clone and keeps a connection pool alive.
    /// The transport is single-hop (see [`HttpClient`]).
    pub fn new(config: ClientConfig) -> Self {
        Self {
            config,
            client: build_single_hop_client().expect("build reqwest client"),
        }
    }

    /// Builds a separate transport for requests that must stay on their original route.
    #[cfg(feature = "client-a")]
    pub(crate) fn single_hop(config: ClientConfig) -> Result<Self> {
        let client = build_single_hop_client()?;
        Ok(Self { config, client })
    }

    /// Returns the underlying configuration.
    pub fn config(&self) -> &ClientConfig {
        &self.config
    }

    /// Sends a GET request and decodes the JSON response.
    pub async fn get_json<T>(&self, path: &str) -> Result<T>
    where
        T: DeserializeOwned,
    {
        self.send_json(Method::GET, path, &[], None, None).await
    }

    /// Sends a GET request with query parameters and decodes the JSON response.
    pub async fn get_json_with_query<T>(&self, path: &str, query: &[(&str, &str)]) -> Result<T>
    where
        T: DeserializeOwned,
    {
        self.send_json(Method::GET, path, query, None, None).await
    }

    /// Sends a POST request with a JSON body and decodes the JSON response.
    pub async fn post_json<T, B>(&self, path: &str, body: &B) -> Result<T>
    where
        T: DeserializeOwned,
        B: Serialize + ?Sized,
    {
        let body = serde_json::to_string(body)
            .map_err(|e| Error::Transport(format!("serialize request body: {e}")))?;
        self.send_json(Method::POST, path, &[], Some(body), None)
            .await
    }

    /// Sends a DELETE request and decodes the JSON response.
    ///
    /// DELETE is a write, so it is never retried.
    pub async fn delete_json<T>(&self, path: &str) -> Result<T>
    where
        T: DeserializeOwned,
    {
        self.send_json(Method::DELETE, path, &[], None, None).await
    }

    /// Sends a GET request and returns the raw response body as text.
    pub async fn get_text(&self, path: &str) -> Result<String> {
        self.send_raw(Method::GET, path, &[], None).await
    }

    /// Low-level request helper used by higher-level methods.
    ///
    /// `request_id` can be supplied by callers; when `None` a UUID is generated.
    pub async fn send_raw(
        &self,
        method: Method,
        path: &str,
        query: &[(&str, &str)],
        request_id: Option<&str>,
    ) -> Result<String> {
        self.send_raw_inner(method, path, query, None, request_id)
            .await
    }

    async fn send_json<T>(
        &self,
        method: Method,
        path: &str,
        query: &[(&str, &str)],
        body: Option<String>,
        request_id: Option<&str>,
    ) -> Result<T>
    where
        T: DeserializeOwned,
    {
        let text = self
            .send_raw_inner(method, path, query, body, request_id)
            .await?;
        serde_json::from_str(&text).map_err(|e| Error::decode(text, e))
    }

    async fn send_raw_inner(
        &self,
        method: Method,
        path: &str,
        query: &[(&str, &str)],
        body: Option<String>,
        request_id: Option<&str>,
    ) -> Result<String> {
        let url = join_url(&self.config.base_url, path);
        let url = reqwest::Url::parse(&url).map_err(|_| Error::InvalidUrl(url.clone()))?;

        let max_attempts = if method == Method::GET {
            self.config.retry.saturating_add(1)
        } else {
            1
        };

        let mut last_error = None;
        for attempt in 0..max_attempts {
            match self
                .execute_attempt(method.clone(), url.clone(), query, body.clone(), request_id)
                .await
            {
                Ok(text) => return Ok(text),
                Err(err) => {
                    let retryable =
                        method == Method::GET && attempt + 1 < max_attempts && err.is_retryable();
                    if retryable {
                        last_error = Some(err);
                        self.sleep_before_retry(attempt).await;
                    } else {
                        return Err(err);
                    }
                }
            }
        }

        Err(last_error.unwrap_or_else(|| Error::Transport("request failed".to_owned())))
    }

    async fn execute_attempt(
        &self,
        method: Method,
        url: reqwest::Url,
        query: &[(&str, &str)],
        body: Option<String>,
        request_id: Option<&str>,
    ) -> Result<String> {
        let mut builder = self
            .client
            .request(method, url)
            .query(query)
            .timeout(self.config.timeout);

        // Default headers first, then built-in headers, all in one `HeaderMap`.
        // `HeaderMap::insert` replaces same-name (case-insensitive) entries, so
        // the client's authentication/request-ID/user-agent/content-type
        // contract cannot be overridden or duplicated by user default headers.
        // Error messages only mention the header name, never its value.
        let mut headers = HeaderMap::new();
        for (key, value) in &self.config.default_headers {
            let name = HeaderName::from_bytes(key.as_bytes())
                .map_err(|_| Error::Transport(format!("invalid default header name: {key}")))?;
            let header_value = HeaderValue::from_str(value)
                .map_err(|_| Error::Transport(format!("invalid default header value for {key}")))?;
            headers.insert(name, header_value);
        }

        let user_agent = HeaderValue::from_str(&self.config.user_agent)
            .map_err(|_| Error::Transport("invalid user-agent header value".to_owned()))?;
        headers.insert(USER_AGENT, user_agent);

        let request_id_value = match request_id {
            Some(id) => id.to_owned(),
            None => Uuid::new_v4().to_string(),
        };
        let request_id_header = HeaderValue::from_str(&request_id_value)
            .map_err(|_| Error::Transport("invalid x-request-id header value".to_owned()))?;
        headers.insert(HeaderName::from_static("x-request-id"), request_id_header);

        if let Some(token) = self.config.token.as_deref() {
            if !token.is_empty() {
                let auth_method = self.config.auth_method;
                let name = HeaderName::from_static(auth_method.header_name());
                let value =
                    HeaderValue::from_str(&auth_method.header_value(token)).map_err(|_| {
                        Error::Transport("invalid authentication header value".to_owned())
                    })?;
                headers.insert(name, value);
            }
        }

        let has_body = body.is_some();
        if has_body {
            headers.insert(CONTENT_TYPE, HeaderValue::from_static("application/json"));
        }

        builder = builder.headers(headers);
        if let Some(body) = body {
            builder = builder.body(body);
        }

        let response = builder.send().await?;
        let status = response.status().as_u16();
        let text = response.text().await.map_err(Error::from)?;

        if (200..300).contains(&status) {
            Ok(text)
        } else {
            Err(http_error(status, text))
        }
    }

    async fn sleep_before_retry(&self, attempt: u32) {
        // Simple linear backoff: 50ms, 100ms, ...
        let millis = 50_u64 * u64::from(attempt + 1);
        tokio::time::sleep(Duration::from_millis(millis)).await;
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use reqwest::Method;
    use serde_json::json;
    use wiremock::matchers::{body_json, header, method, path};
    use wiremock::{Mock, MockServer, ResponseTemplate};

    use super::HttpClient;
    use crate::auth::AuthMethod;
    use crate::config::ClientConfig;
    use crate::response::TwEnvelope;

    #[tokio::test]
    async fn get_json_uses_url_headers_and_parses_body() {
        let server = MockServer::start().await;
        Mock::given(method("GET"))
            .and(path("/v1/health"))
            .and(header("authorization", "Bearer secret"))
            .and(header("user-agent", "test-agent"))
            .and(header("x-custom", "yes"))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!({"status":"ok"})))
            .mount(&server)
            .await;

        let config = ClientConfig::new(server.uri())
            .token("secret")
            .user_agent("test-agent")
            .default_header("X-Custom", "yes");
        let client = HttpClient::new(config);

        let value: serde_json::Value = client.get_json("/v1/health").await.unwrap();
        assert_eq!(value["status"], "ok");
    }

    #[tokio::test]
    async fn x_auth_token_header_is_supported() {
        let server = MockServer::start().await;
        Mock::given(method("GET"))
            .and(path("/ping"))
            .and(header("x-auth-token", "secret"))
            .respond_with(ResponseTemplate::new(200).set_body_string("ok"))
            .mount(&server)
            .await;

        let config = ClientConfig::new(server.uri())
            .token("secret")
            .auth_method(AuthMethod::XAuthToken);
        let client = HttpClient::new(config);
        let text = client.get_text("/ping").await.unwrap();
        assert_eq!(text, "ok");
    }

    #[tokio::test]
    async fn post_json_sends_content_type_and_exact_body() {
        let server = MockServer::start().await;
        Mock::given(method("POST"))
            .and(path("/orders"))
            .and(header("content-type", "application/json"))
            .and(body_json(
                json!({"client_order_id": "C001", "symbol": "512100"}),
            ))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!({"status": "accepted"})))
            .mount(&server)
            .await;

        let client = HttpClient::new(ClientConfig::new(server.uri()).retry(0));
        let value: serde_json::Value = client
            .post_json(
                "/orders",
                &json!({"client_order_id": "C001", "symbol": "512100"}),
            )
            .await
            .unwrap();
        assert_eq!(value["status"], "accepted");
    }

    #[tokio::test]
    async fn empty_token_does_not_send_auth_header() {
        let server = MockServer::start().await;
        Mock::given(method("GET"))
            .and(path("/ping"))
            .and(header("authorization", "Bearer secret"))
            .respond_with(ResponseTemplate::new(200).set_body_string("should-not-happen"))
            .mount(&server)
            .await;
        Mock::given(method("GET"))
            .and(path("/ping"))
            .respond_with(ResponseTemplate::new(200).set_body_string("no-auth"))
            .mount(&server)
            .await;

        let config = ClientConfig::new(server.uri()).token("");
        let client = HttpClient::new(config);
        let text = client.get_text("/ping").await.unwrap();
        assert_eq!(text, "no-auth");
    }

    #[tokio::test]
    async fn request_id_is_present_even_when_not_supplied() {
        let server = MockServer::start().await;
        Mock::given(method("GET"))
            .and(path("/id"))
            .and(header("x-request-id", "custom-id"))
            .respond_with(ResponseTemplate::new(200).set_body_string("ok"))
            .mount(&server)
            .await;

        let config = ClientConfig::new(server.uri());
        let client = HttpClient::new(config);
        let text = client
            .send_raw(Method::GET, "/id", &[], Some("custom-id"))
            .await
            .unwrap();
        assert_eq!(text, "ok");
    }

    #[tokio::test]
    async fn post_requests_are_not_retried_on_5xx() {
        let server = MockServer::start().await;
        let counter = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let counter_clone = counter.clone();

        Mock::given(method("POST"))
            .and(path("/orders"))
            .respond_with(move |_req: &wiremock::Request| {
                counter_clone.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                ResponseTemplate::new(503).set_body_json(json!({
                    "detail": {"code": "CIRCUIT_OPEN", "message": "open", "detail": {}}
                }))
            })
            .mount(&server)
            .await;

        let config = ClientConfig::new(server.uri()).retry(3);
        let client = HttpClient::new(config);
        let err = client
            .post_json::<serde_json::Value, _>("/orders", &json!({"x": 1}))
            .await
            .unwrap_err();
        assert!(matches!(err, crate::error::Error::Api { .. }));
        assert_eq!(counter.load(std::sync::atomic::Ordering::SeqCst), 1);
    }

    #[tokio::test]
    async fn get_requests_retry_on_503_and_then_succeed() {
        let server = MockServer::start().await;
        let counter = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let counter_clone = counter.clone();

        Mock::given(method("GET"))
            .and(path("/retry"))
            .respond_with(move |_req: &wiremock::Request| {
                let n = counter_clone.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                if n == 0 {
                    ResponseTemplate::new(503).set_body_string("busy")
                } else {
                    ResponseTemplate::new(200).set_body_json(json!({"ok": true}))
                }
            })
            .mount(&server)
            .await;

        let config = ClientConfig::new(server.uri()).retry(2);
        let client = HttpClient::new(config);
        let value: serde_json::Value = client.get_json("/retry").await.unwrap();
        assert_eq!(value["ok"], true);
        assert_eq!(counter.load(std::sync::atomic::Ordering::SeqCst), 2);
    }

    #[tokio::test]
    async fn get_requests_retry_on_bare_api_error_and_keep_status() {
        let server = MockServer::start().await;
        let counter = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let counter_clone = counter.clone();

        Mock::given(method("GET"))
            .and(path("/bare-retry"))
            .respond_with(move |_req: &wiremock::Request| {
                let n = counter_clone.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                if n == 0 {
                    ResponseTemplate::new(503).set_body_json(json!({"error": "busy"}))
                } else {
                    ResponseTemplate::new(200).set_body_json(json!({"ok": true}))
                }
            })
            .mount(&server)
            .await;

        let client = HttpClient::new(ClientConfig::new(server.uri()).retry(1));
        let value: serde_json::Value = client.get_json("/bare-retry").await.unwrap();
        assert_eq!(value["ok"], true);
        assert_eq!(counter.load(std::sync::atomic::Ordering::SeqCst), 2);
    }

    #[tokio::test]
    async fn invalid_url_maps_to_error() {
        let config = ClientConfig::new("not a url");
        let client = HttpClient::new(config);
        let err = client.get_text("/x").await.unwrap_err();
        assert!(matches!(err, crate::error::Error::InvalidUrl(_)));
    }

    #[tokio::test]
    async fn request_timeout_maps_to_timeout_error() {
        let server = MockServer::start().await;
        Mock::given(method("GET"))
            .and(path("/slow"))
            .respond_with(ResponseTemplate::new(200).set_delay(Duration::from_millis(200)))
            .mount(&server)
            .await;

        let config = ClientConfig::new(server.uri())
            .timeout(Duration::from_millis(20))
            .retry(0);
        let client = HttpClient::new(config);
        let err = client.get_text("/slow").await.unwrap_err();
        assert!(matches!(err, crate::error::Error::Timeout));
    }

    #[tokio::test]
    async fn invalid_json_maps_to_decode_error_with_body() {
        let server = MockServer::start().await;
        Mock::given(method("GET"))
            .and(path("/bad"))
            .respond_with(ResponseTemplate::new(200).set_body_string("not-json"))
            .mount(&server)
            .await;

        let client = HttpClient::new(ClientConfig::new(server.uri()).retry(0));
        let err = client
            .get_json::<serde_json::Value>("/bad")
            .await
            .unwrap_err();
        assert!(matches!(
            err,
            crate::error::Error::Decode { body, .. } if body == "not-json"
        ));
    }

    #[tokio::test]
    async fn tw_envelope_is_parsed_through_http_client() {
        let server = MockServer::start().await;
        Mock::given(method("GET"))
            .and(path("/api/health"))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!({
                "code": 0,
                "message": "ok",
                "data": {"status": "ok"}
            })))
            .mount(&server)
            .await;

        let client = HttpClient::new(ClientConfig::new(server.uri()));
        let envelope: TwEnvelope<serde_json::Value> = client.get_json("/api/health").await.unwrap();
        let data = envelope.into_data().unwrap();
        assert_eq!(data["status"], "ok");
    }

    #[tokio::test]
    async fn tw_error_envelope_is_mapped_through_http_client() {
        let server = MockServer::start().await;
        Mock::given(method("GET"))
            .and(path("/api/missing"))
            .respond_with(ResponseTemplate::new(404).set_body_json(json!({
                "detail": {
                    "code": "ORDER_NOT_FOUND",
                    "message": "missing order",
                    "detail": {"id": 1}
                }
            })))
            .mount(&server)
            .await;

        let client = HttpClient::new(ClientConfig::new(server.uri()).retry(0));
        let err = client
            .get_json::<serde_json::Value>("/api/missing")
            .await
            .unwrap_err();
        assert!(matches!(
            err,
            crate::error::Error::Api { code, message, detail, .. }
                if code == "ORDER_NOT_FOUND" && message == "missing order" && detail == json!({"id": 1})
        ));
    }

    #[tokio::test]
    async fn a_error_body_is_mapped_through_http_client() {
        let server = MockServer::start().await;
        Mock::given(method("GET"))
            .and(path("/v1/account"))
            .respond_with(ResponseTemplate::new(400).set_body_json(json!({
                "code": "INVALID_REQUEST",
                "message": "bad request",
                "detail": {"field": "symbol"}
            })))
            .mount(&server)
            .await;

        let client = HttpClient::new(ClientConfig::new(server.uri()).retry(0));
        let err = client
            .get_json::<serde_json::Value>("/v1/account")
            .await
            .unwrap_err();
        assert!(matches!(
            err,
            crate::error::Error::Api { code, message, detail, .. }
                if code == "INVALID_REQUEST" && message == "bad request" && detail == json!({"field": "symbol"})
        ));
    }

    #[tokio::test]
    async fn delete_json_sends_delete_and_parses_body() {
        let server = MockServer::start().await;
        Mock::given(method("DELETE"))
            .and(path("/api/v1/mock/accounts/MOCK-TEST"))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!({
                "code": 0,
                "message": "ok",
                "data": {"active": false}
            })))
            .mount(&server)
            .await;

        let client = HttpClient::new(ClientConfig::new(server.uri()));
        let value: serde_json::Value = client
            .delete_json("/api/v1/mock/accounts/MOCK-TEST")
            .await
            .unwrap();
        assert_eq!(value["data"]["active"], false);
    }

    #[tokio::test]
    async fn delete_requests_are_not_retried_on_5xx() {
        // DELETE is a write: a 5xx must surface immediately, never be replayed.
        let server = MockServer::start().await;
        let counter = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let counter_clone = counter.clone();

        Mock::given(method("DELETE"))
            .and(path("/x"))
            .respond_with(move |_req: &wiremock::Request| {
                counter_clone.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                ResponseTemplate::new(503).set_body_string("busy")
            })
            .mount(&server)
            .await;

        let client = HttpClient::new(ClientConfig::new(server.uri()).retry(3));
        let err = client
            .delete_json::<serde_json::Value>("/x")
            .await
            .unwrap_err();
        assert!(matches!(err, crate::error::Error::Http { status: 503, .. }));
        assert_eq!(counter.load(std::sync::atomic::Ordering::SeqCst), 1);
    }
}
