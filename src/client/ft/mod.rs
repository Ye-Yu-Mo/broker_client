//! Client for the FT (非凸仿真盘) broker server (`stock_broker_ft_server`).
//!
//! The server contract lives in `docs/ft-client-contract.md` and the HTTP API
//! reference in `docs/ft-client-api.md`. Base URL defaults to loopback
//! `http://127.0.0.1:8789` and every request carries
//! `Authorization: Bearer <token>`.
//!
//! # Write gate
//!
//! [`FtClient`] starts read-only (`allow_writes=false`):
//! - [`FtClient::submit_order`] with `dry_run=true` is always allowed;
//!   `dry_run=false` requires [`FtClient::with_allow_writes`]`(true)`.
//! - [`FtClient::cancel_order`], [`FtClient::cancel_order_routed`],
//!   [`FtClient::replace_order`] and [`FtClient::replace_order_routed`] always
//!   require `allow_writes=true` (no dry-run exception).
//!
//! Gate rejections return [`Error::InvalidRequest`] without sending any HTTP
//! request. The server-side write gate remains the final authority.
//!
//! # Replace / routed cancel
//!
//! Replace and cancel are writes that are never retried automatically, never
//! degraded to `cancel` + `submit`, and never re-keyed on failure. Callers
//! supply a deterministic replacement key (`-r<n>`) and must inspect
//! `replayed` / `accepted` on the typed response.

pub mod types;

pub use types::*;

use async_trait::async_trait;
use percent_encoding::{AsciiSet, NON_ALPHANUMERIC, utf8_percent_encode};
use serde::Serialize;
use serde::de::DeserializeOwned;
use serde_json::{Map, Value};

use crate::config::{ClientConfig, encode_path_segment};
use crate::error::{Error, Result};
use crate::http::HttpClient;
use crate::types::{
    Account, CancelOrderRequest as UnifiedCancelOrderRequest, Health, OrderAction, OrderRequest,
    OrderStatus, Position,
};

/// Characters left unescaped in path-embedded query values.
const QUERY_VALUE: &AsciiSet = &NON_ALPHANUMERIC
    .remove(b'-')
    .remove(b'_')
    .remove(b'.')
    .remove(b'~');

const E8_SCALE: i64 = 100_000_000;

fn encode_query_value(value: &str) -> String {
    utf8_percent_encode(value, QUERY_VALUE).to_string()
}

/// Client for the FT (非凸仿真盘) server HTTP JSON v1 API.
///
/// The client is read-only by default (`allow_writes=false`). Prefer the
/// inherent typed methods (`health`, `accounts`, `account_for`, `positions_for`,
/// `list_orders`, `get_order`, `submit_order`, `cancel_order`) for production
/// callers: they preserve FT-specific fields such as `attempt`, `parent_id`,
/// `child_id`, `dry_run` and every `*_e8` integer. The unified
/// [`BrokerClient`](crate::client::BrokerClient) implementation is a thin
/// compatibility layer that maps into [`crate::types`] and cannot express all
/// FT fields.
#[derive(Debug, Clone)]
pub struct FtClient {
    http: HttpClient,
    allow_writes: bool,
    default_account: Option<String>,
}

impl FtClient {
    /// Creates a read-only client (`allow_writes=false`, no default account).
    pub fn new(config: ClientConfig) -> Self {
        Self {
            http: HttpClient::new(config),
            allow_writes: false,
            default_account: None,
        }
    }

    /// Enables or disables real writes (`submit_order` with `dry_run=false`,
    /// `submit_order_routed` with `dry_run=false`, `cancel_order`,
    /// `cancel_order_routed`, `replace_order` and `replace_order_routed`).
    /// Defaults to `false`.
    pub fn with_allow_writes(mut self, allow_writes: bool) -> Self {
        self.allow_writes = allow_writes;
        self
    }

    /// Sets the account label used when a method is called without an explicit
    /// account (intrinsic `account: None` and unified trait methods).
    pub fn with_default_account(mut self, account: impl Into<String>) -> Self {
        self.default_account = Some(account.into());
        self
    }

    /// Returns the current client configuration.
    pub fn config(&self) -> &ClientConfig {
        self.http.config()
    }

    /// Returns whether real writes are enabled.
    pub fn can_write(&self) -> bool {
        self.allow_writes
    }

    async fn get<T>(&self, path: &str) -> Result<T>
    where
        T: DeserializeOwned,
    {
        self.http.get_json(path).await.map_err(map_ft_error)
    }

    async fn get_query<T>(&self, path: &str, query: &[(&str, &str)]) -> Result<T>
    where
        T: DeserializeOwned,
    {
        self.http
            .get_json_with_query(path, query)
            .await
            .map_err(map_ft_error)
    }

    async fn post<T, B>(&self, path: &str, body: &B) -> Result<T>
    where
        T: DeserializeOwned,
        B: Serialize + ?Sized,
    {
        self.http.post_json(path, body).await.map_err(map_ft_error)
    }

    /// `GET /v1/health` — server health (read-only, no broker network call).
    pub async fn health(&self) -> Result<FtHealth> {
        self.get("/v1/health").await
    }

    /// `GET /v1/accounts` — configured account labels.
    pub async fn accounts(&self) -> Result<FtAccountsResponse> {
        self.get("/v1/accounts").await
    }

    /// `GET /v1/account?account=<label>` — account snapshot.
    pub async fn account_for(&self, account: &str) -> Result<AccountSnapshot> {
        self.get_query("/v1/account", &[("account", account)]).await
    }

    /// `GET /v1/positions?account=<label>` — position snapshots.
    ///
    /// Accepts the documented `{"positions": [...]}` object as well as a bare
    /// JSON array for compatibility.
    pub async fn positions_for(&self, account: &str) -> Result<Vec<PositionSnapshot>> {
        let value: Value = self
            .get_query("/v1/positions", &[("account", account)])
            .await?;
        if value.is_array() {
            serde_json::from_value(value.clone())
                .map_err(|error| Error::decode(value.to_string(), error))
        } else {
            let response: FtPositionsResponse = serde_json::from_value(value.clone())
                .map_err(|error| Error::decode(value.to_string(), error))?;
            Ok(response.positions)
        }
    }

    /// `GET /v1/orders?account=<label>[&start_date=&end_date=]` — order updates.
    pub async fn list_orders(&self, query: &FtOrderQuery) -> Result<Vec<OrderUpdate>> {
        let mut params: Vec<(&str, &str)> = vec![("account", query.account.as_str())];
        if let Some(start_date) = query.start_date.as_deref() {
            params.push(("start_date", start_date));
        }
        if let Some(end_date) = query.end_date.as_deref() {
            params.push(("end_date", end_date));
        }
        let response: FtOrdersResponse = self.get_query("/v1/orders", &params).await?;
        Ok(response.orders)
    }

    /// `GET /v1/orders/{client_order_id}?account=<label>` — single order query.
    pub async fn get_order(
        &self,
        account: &str,
        client_order_id: &str,
    ) -> Result<QueryOrderResponse> {
        let path = format!("/v1/orders/{}", encode_path_segment(client_order_id));
        self.get_query(&path, &[("account", account)]).await
    }

    /// `POST /v1/orders?account=<label>` — submit (or dry-run validate) a limit order.
    ///
    /// A real submission (`request.dry_run == false`) is rejected with
    /// [`Error::InvalidRequest`] and zero HTTP requests unless
    /// `allow_writes=true`. Dry-runs are always allowed.
    pub async fn submit_order(
        &self,
        account: Option<&str>,
        request: &SubmitOrderRequest,
    ) -> Result<SubmitOrderResponse> {
        if !request.dry_run && !self.allow_writes {
            return Err(Error::InvalidRequest(
                "FT write gate: allow_writes=false rejects submit_order with dry_run=false; \
                 use dry_run=true or enable writes"
                    .to_owned(),
            ));
        }
        let account = resolve_account(account, self.default_account.as_deref())?;
        let path = format!("/v1/orders?account={}", encode_query_value(account));
        self.post(&path, request).await
    }

    /// `POST /v1/orders?route_key=<route_key>` — submit routed by `route_key`.
    ///
    /// The server resolves `route_key` to a unique virtual subaccount, so this
    /// surface never sends an `account` parameter (even when a default account
    /// is configured). Leading/trailing whitespace in `route_key` is trimmed
    /// and the key is percent-encoded as a query value; an empty or blank key
    /// returns [`Error::InvalidRequest`] with zero HTTP requests.
    ///
    /// The write gate matches [`FtClient::submit_order`]: a real submission
    /// (`request.dry_run == false`) is rejected with [`Error::InvalidRequest`]
    /// and zero HTTP requests unless `allow_writes=true`. Dry-runs are always
    /// allowed.
    pub async fn submit_order_routed(
        &self,
        route_key: &str,
        request: &SubmitOrderRequest,
    ) -> Result<SubmitOrderResponse> {
        let route_key = route_key.trim();
        if route_key.is_empty() {
            return Err(Error::InvalidRequest(
                "FT route_key is required and must not be blank".to_owned(),
            ));
        }
        if !request.dry_run && !self.allow_writes {
            return Err(Error::InvalidRequest(
                "FT write gate: allow_writes=false rejects submit_order_routed with \
                 dry_run=false; use dry_run=true or enable writes"
                    .to_owned(),
            ));
        }
        let path = format!("/v1/orders?route_key={}", encode_query_value(route_key));
        self.post(&path, request).await
    }

    /// `POST /v1/orders/{client_order_id}/cancel?account=<label>` — cancel an order.
    ///
    /// Always requires `allow_writes=true`; otherwise returns
    /// [`Error::InvalidRequest`] with zero HTTP requests.
    pub async fn cancel_order(
        &self,
        account: Option<&str>,
        client_order_id: &str,
        request: &CancelOrderRequest,
    ) -> Result<CancelOrderResponse> {
        if !self.allow_writes {
            return Err(Error::InvalidRequest(
                "FT write gate: cancel_order requires allow_writes=true".to_owned(),
            ));
        }
        let account = resolve_account(account, self.default_account.as_deref())?;
        let path = format!(
            "/v1/orders/{}/cancel?account={}",
            encode_path_segment(client_order_id),
            encode_query_value(account)
        );
        self.post(&path, request).await
    }

    /// `POST /v1/orders/{client_order_id}/cancel?route_key=<route_key>` — cancel
    /// routed by `route_key`.
    ///
    /// Always requires `allow_writes=true`; otherwise returns
    /// [`Error::InvalidRequest`] with zero HTTP requests. `route_key` is
    /// trimmed and percent-encoded; a blank `route_key` or blank order id is
    /// rejected before any HTTP request. No `account` parameter is sent.
    pub async fn cancel_order_routed(
        &self,
        route_key: &str,
        client_order_id: &str,
        request: &CancelOrderRequest,
    ) -> Result<CancelOrderResponse> {
        if !self.allow_writes {
            return Err(Error::InvalidRequest(
                "FT write gate: cancel_order_routed requires allow_writes=true".to_owned(),
            ));
        }
        let route_key = route_key.trim();
        if route_key.is_empty() {
            return Err(Error::InvalidRequest(
                "FT route_key is required and must not be blank".to_owned(),
            ));
        }
        if client_order_id.trim().is_empty() {
            return Err(Error::InvalidRequest(
                "FT client_order_id is required and must not be blank".to_owned(),
            ));
        }
        let path = format!(
            "/v1/orders/{}/cancel?route_key={}",
            encode_path_segment(client_order_id),
            encode_query_value(route_key)
        );
        self.post(&path, request).await
    }

    /// `POST /v1/orders/{client_order_id}/replace?account=<label>` — replace
    /// an order with a new deterministic replacement key.
    ///
    /// Always requires `allow_writes=true`; otherwise returns
    /// [`Error::InvalidRequest`] with zero HTTP requests. Inputs are validated
    /// before any HTTP request (blank ids, new key equal to the original id,
    /// no positive price/quantity change, `attempt > 4`, missing account).
    /// The request is never retried, degraded to cancel+submit or re-keyed.
    pub async fn replace_order(
        &self,
        account: Option<&str>,
        client_order_id: &str,
        request: &ReplaceOrderRequest,
    ) -> Result<ReplaceOrderResponse> {
        if !self.allow_writes {
            return Err(Error::InvalidRequest(
                "FT write gate: replace_order requires allow_writes=true".to_owned(),
            ));
        }
        let account = resolve_account(account, self.default_account.as_deref())?;
        validate_replace_request(client_order_id, request)?;
        let path = format!(
            "/v1/orders/{}/replace?account={}",
            encode_path_segment(client_order_id),
            encode_query_value(account)
        );
        self.post(&path, request).await
    }

    /// `POST /v1/orders/{client_order_id}/replace?route_key=<route_key>` —
    /// replace an order routed by `route_key`.
    ///
    /// Always requires `allow_writes=true`; otherwise returns
    /// [`Error::InvalidRequest`] with zero HTTP requests. `route_key` is
    /// trimmed and percent-encoded; a blank `route_key` is rejected before any
    /// HTTP request and no `account` parameter is sent. See
    /// [`FtClient::replace_order`] for request validation and idempotency
    /// semantics.
    pub async fn replace_order_routed(
        &self,
        route_key: &str,
        client_order_id: &str,
        request: &ReplaceOrderRequest,
    ) -> Result<ReplaceOrderResponse> {
        if !self.allow_writes {
            return Err(Error::InvalidRequest(
                "FT write gate: replace_order_routed requires allow_writes=true".to_owned(),
            ));
        }
        let route_key = route_key.trim();
        if route_key.is_empty() {
            return Err(Error::InvalidRequest(
                "FT route_key is required and must not be blank".to_owned(),
            ));
        }
        validate_replace_request(client_order_id, request)?;
        let path = format!(
            "/v1/orders/{}/replace?route_key={}",
            encode_path_segment(client_order_id),
            encode_query_value(route_key)
        );
        self.post(&path, request).await
    }

    fn default_account_or_error(&self) -> Result<&str> {
        self.default_account
            .as_deref()
            .filter(|account| !account.is_empty())
            .ok_or_else(|| Error::InvalidRequest("default account is not set".to_owned()))
    }
}

impl Default for FtClient {
    fn default() -> Self {
        Self::new(ClientConfig::ft_default())
    }
}

fn resolve_account<'a>(explicit: Option<&'a str>, default: Option<&'a str>) -> Result<&'a str> {
    explicit
        .filter(|account| !account.is_empty())
        .or_else(|| default.filter(|account| !account.is_empty()))
        .ok_or_else(|| Error::InvalidRequest("account is required".to_owned()))
}

/// Fail-closed client-side validation for replace requests (zero HTTP).
fn validate_replace_request(original_id: &str, request: &ReplaceOrderRequest) -> Result<()> {
    let original = original_id.trim();
    if original.is_empty() {
        return Err(Error::InvalidRequest(
            "FT client_order_id is required and must not be blank".to_owned(),
        ));
    }
    let new_key = request.client_order_id.trim();
    if new_key.is_empty() {
        return Err(Error::InvalidRequest(
            "FT replace client_order_id (new key) is required and must not be blank".to_owned(),
        ));
    }
    if new_key == original {
        return Err(Error::InvalidRequest(
            "FT replace client_order_id must differ from the original order id".to_owned(),
        ));
    }
    if request.new_price_e8.is_some_and(|price| price <= 0) {
        return Err(Error::InvalidRequest(
            "FT replace new_price_e8 must be positive when present".to_owned(),
        ));
    }
    if request
        .new_quantity_e8
        .is_some_and(|quantity| quantity <= 0)
    {
        return Err(Error::InvalidRequest(
            "FT replace new_quantity_e8 must be positive when present".to_owned(),
        ));
    }
    if request.new_price_e8.is_none() && request.new_quantity_e8.is_none() {
        return Err(Error::InvalidRequest(
            "FT replace requires a positive new_price_e8 or new_quantity_e8".to_owned(),
        ));
    }
    if request.attempt.is_some_and(|attempt| attempt > 4) {
        return Err(Error::InvalidRequest(format!(
            "FT replace attempt must be within 0..=4, got {}",
            request.attempt.unwrap_or_default()
        )));
    }
    Ok(())
}

/// Envelope `{"error": {"code", "message", "detail"}}` documented in
/// `docs/ft-client-contract.md` §5.
#[derive(serde::Deserialize)]
struct FtErrorEnvelope {
    error: FtErrorEnvelopeBody,
}

#[derive(serde::Deserialize)]
struct FtErrorEnvelopeBody {
    code: String,
    message: String,
    #[serde(default)]
    detail: Value,
}

/// Maps FT's `{error:{code,message,detail}}` body to [`Error::Api`].
///
/// `HttpClient`/`crate::response::http_error` recognise TW and A envelopes but
/// not the FT wrapper, so any `Error::Http` from the shared HTTP layer is
/// re-parsed here; bodies that do not match stay [`Error::Http`].
fn map_ft_error(error: Error) -> Error {
    match error {
        Error::Http { status, body } => match serde_json::from_str::<FtErrorEnvelope>(&body) {
            Ok(envelope) => Error::Api {
                code: envelope.error.code,
                message: envelope.error.message,
                detail: envelope.error.detail,
                status: Some(status),
            },
            Err(_) => Error::Http { status, body },
        },
        other => other,
    }
}

fn e8_to_f64(value: i64) -> f64 {
    value as f64 / E8_SCALE as f64
}

fn parse_ft_symbol(input: &str) -> Result<FtSymbol> {
    let input = input.trim();
    if input.is_empty() {
        return Err(Error::InvalidRequest(
            "unified order request is missing symbol".to_owned(),
        ));
    }
    let (code_raw, suffix) = match input.split_once('.') {
        Some((code, suffix)) => (code, Some(suffix)),
        None => (input, None),
    };
    let code = code_raw.trim();
    if code.is_empty() || !code.bytes().all(|byte| byte.is_ascii_digit()) {
        return Err(Error::InvalidRequest(format!(
            "invalid FT symbol {input:?}: expected a numeric security code"
        )));
    }
    let market = match suffix {
        Some(suffix) => match suffix.trim().to_ascii_uppercase().as_str() {
            "XSHE" | "SZSE" | "SZ" => MARKET_CN_SZSE,
            "XSHG" | "SSE" | "SH" => MARKET_CN_SSE,
            other => {
                return Err(Error::InvalidRequest(format!(
                    "unsupported FT symbol market suffix {other:?} in {input:?}"
                )));
            }
        },
        None => match code.as_bytes()[0] {
            b'6' | b'5' | b'9' => MARKET_CN_SSE,
            b'0' | b'1' | b'2' | b'3' => MARKET_CN_SZSE,
            _ => {
                return Err(Error::InvalidRequest(format!(
                    "cannot infer FT market from symbol {input:?}"
                )));
            }
        },
    };
    Ok(FtSymbol {
        market: market.to_owned(),
        code: code.to_owned(),
    })
}

fn parse_ft_side(side: &str) -> Result<&'static str> {
    match side.trim().to_ascii_uppercase().as_str() {
        "BUY" | "B" => Ok(ORDER_SIDE_BUY),
        "SELL" | "S" => Ok(ORDER_SIDE_SELL),
        _ => Err(Error::InvalidRequest(format!(
            "invalid order side {side:?}: expected buy/B or sell/S"
        ))),
    }
}

fn price_to_e8(price: f64) -> Result<i64> {
    if !price.is_finite() || price <= 0.0 {
        return Err(Error::InvalidRequest(format!(
            "price must be a positive finite number, got {price}"
        )));
    }
    let text = format!("{price}");
    decimal_str_to_e8(&text).map_err(|reason| {
        Error::InvalidRequest(format!(
            "price {text} cannot be converted exactly to e8: {reason}"
        ))
    })
}

fn quantity_to_e8(quantity: i64) -> Result<i64> {
    if quantity <= 0 {
        return Err(Error::InvalidRequest(format!(
            "quantity must be positive, got {quantity}"
        )));
    }
    quantity
        .checked_mul(E8_SCALE)
        .ok_or_else(|| Error::InvalidRequest(format!("quantity {quantity} overflows e8")))
}

/// Converts an unsigned decimal string to e8 fixed-point without floats.
fn decimal_str_to_e8(text: &str) -> std::result::Result<i64, &'static str> {
    if text.starts_with('-') {
        return Err("negative values are not allowed");
    }
    if text.contains('e') || text.contains('E') {
        return Err("scientific notation is not exact");
    }
    let (integer_part, fraction_part) = match text.split_once('.') {
        Some((integer, fraction)) => (integer, fraction),
        None => (text, ""),
    };
    if integer_part.is_empty() || !integer_part.bytes().all(|byte| byte.is_ascii_digit()) {
        return Err("invalid integer part");
    }
    if !fraction_part.bytes().all(|byte| byte.is_ascii_digit()) {
        return Err("invalid fractional part");
    }
    if fraction_part.len() > 8 {
        return Err("more than 8 decimal places");
    }
    let integer: i64 = integer_part
        .parse()
        .map_err(|_| "integer part out of range")?;
    let mut fraction = 0_i64;
    for byte in fraction_part.bytes() {
        fraction = fraction * 10 + i64::from(byte - b'0');
    }
    let scale = 10_i64.pow(8 - fraction_part.len() as u32);
    integer
        .checked_mul(E8_SCALE)
        .and_then(|scaled| scaled.checked_add(fraction.checked_mul(scale)?))
        .ok_or("value out of range")
}

fn submit_response_to_unified(
    account: &str,
    dry_run: bool,
    response: SubmitOrderResponse,
) -> OrderStatus {
    let SubmitOrderResponse {
        client_order_id,
        result,
        replayed,
        ts_ms,
        extra,
    } = response;
    let mut merged = extra;
    merged.insert("replayed".to_owned(), Value::Bool(replayed));
    if let Some(ts_ms) = ts_ms {
        merged.insert("ts_ms".to_owned(), Value::from(ts_ms));
    }
    merged.insert("outcome".to_owned(), Value::String(result.outcome));
    merged.insert("code".to_owned(), Value::String(result.code));
    merged.insert("reason".to_owned(), Value::String(result.reason));
    merged.insert("retryable".to_owned(), Value::Bool(result.retryable));
    merged.insert("http_status".to_owned(), Value::from(result.http_status));
    if let Some(retry_after_ms) = result.retry_after_ms {
        merged.insert("retry_after_ms".to_owned(), Value::from(retry_after_ms));
    }
    if let Some(currency) = result.currency {
        merged.insert("currency".to_owned(), Value::String(currency));
    }
    for (key, value) in result.extra {
        merged.entry(key).or_insert(value);
    }
    OrderStatus {
        client_order_id: Some(client_order_id),
        status: Some(result.status),
        order_no: result.order_no,
        account: Some(account.to_owned()),
        filled_quantity: result.filled_quantity_e8.map(e8_to_f64),
        fill_price: result.fill_price_e8.map(e8_to_f64),
        message: Some(result.message),
        dry_run: Some(dry_run),
        extra: Value::Object(merged),
        ..Default::default()
    }
}

fn cancel_response_to_unified(account: &str, response: CancelOrderResponse) -> OrderStatus {
    let CancelOrderResponse {
        client_order_id,
        accepted,
        status,
        status_text,
        http_status,
        code,
        message,
        ts_ms,
        extra,
    } = response;
    let mut merged = extra;
    merged.insert("accepted".to_owned(), Value::Bool(accepted));
    if let Some(status_text) = status_text {
        merged.insert("status_text".to_owned(), Value::String(status_text));
    }
    if let Some(http_status) = http_status {
        merged.insert("http_status".to_owned(), Value::from(http_status));
    }
    if let Some(code) = code {
        merged.insert("code".to_owned(), Value::String(code));
    }
    if let Some(ts_ms) = ts_ms {
        merged.insert("ts_ms".to_owned(), Value::from(ts_ms));
    }
    OrderStatus {
        client_order_id: Some(client_order_id),
        status: Some(status),
        account: Some(account.to_owned()),
        message,
        extra: Value::Object(merged),
        ..Default::default()
    }
}

fn query_response_to_unified(response: QueryOrderResponse) -> OrderStatus {
    let QueryOrderResponse {
        client_order_id,
        status,
        status_text,
        filled_quantity_e8,
        filled_avg_price_e8,
        order_no,
        http_status,
        code,
        message,
        ts_ms,
        currency,
        quantity_e8: _,
        remaining_quantity_e8: _,
        extra,
    } = response;
    let mut merged = extra;
    if let Some(status_text) = status_text {
        merged.insert("status_text".to_owned(), Value::String(status_text));
    }
    if let Some(http_status) = http_status {
        merged.insert("http_status".to_owned(), Value::from(http_status));
    }
    if let Some(code) = code {
        merged.insert("code".to_owned(), Value::String(code));
    }
    if let Some(ts_ms) = ts_ms {
        merged.insert("ts_ms".to_owned(), Value::from(ts_ms));
    }
    if let Some(currency) = currency {
        merged.insert("currency".to_owned(), Value::String(currency));
    }
    OrderStatus {
        client_order_id: Some(client_order_id),
        status: Some(status),
        order_no,
        filled_quantity: filled_quantity_e8.map(e8_to_f64),
        fill_price: filled_avg_price_e8.map(e8_to_f64),
        message,
        extra: Value::Object(merged),
        ..Default::default()
    }
}

fn position_snapshot_to_unified(position: PositionSnapshot) -> Position {
    let PositionSnapshot {
        symbol,
        quantity_e8,
        available_e8,
        average_cost_e8,
        currency,
        extra,
    } = position;
    let FtSymbol { market, code } = symbol;
    let mut extra: Map<String, Value> = extra;
    extra.insert("market".to_owned(), Value::String(market));
    if let Some(currency) = currency {
        extra.insert("currency".to_owned(), Value::String(currency));
    }
    Position {
        symbol: Some(code),
        quantity: Some(e8_to_f64(quantity_e8)),
        available_quantity: Some(e8_to_f64(available_e8)),
        cost_price: average_cost_e8.map(e8_to_f64),
        extra: Value::Object(extra),
        ..Default::default()
    }
}

#[async_trait]
impl crate::client::broker::BrokerClient for FtClient {
    fn config(&self) -> &ClientConfig {
        FtClient::config(self)
    }

    async fn health(&self) -> Result<Health> {
        let health = FtClient::health(self).await?;
        let mut extra = health.extra;
        if let Some(service) = health.service {
            extra.insert("service".to_owned(), Value::String(service));
        }
        if let Some(simulation_only) = health.simulation_only {
            extra.insert("simulation_only".to_owned(), Value::Bool(simulation_only));
        }
        if let Some(read_only) = health.read_only {
            extra.insert("read_only".to_owned(), Value::Bool(read_only));
        }
        if let Some(trading_mode) = health.trading_mode {
            extra.insert("trading_mode".to_owned(), Value::String(trading_mode));
        }
        if let Some(halted) = health.halted {
            extra.insert("halted".to_owned(), Value::Bool(halted));
        }
        Ok(Health {
            status: Some(health.status),
            version: health.version,
            extra: Value::Object(extra),
            ..Default::default()
        })
    }

    async fn account(&self) -> Result<Account> {
        let account = self.default_account_or_error()?.to_owned();
        let snapshot = FtClient::account_for(self, &account).await?;
        let AccountSnapshot {
            cash_e8,
            positions: _,
            equity_e8,
            as_of_date,
            source,
            currency,
            extra,
        } = snapshot;
        let mut merged = extra;
        merged.insert("as_of_date".to_owned(), Value::from(as_of_date));
        if let Some(source) = source {
            merged.insert("source".to_owned(), Value::String(source));
        }
        Ok(Account {
            account: Some(account),
            currency,
            total_asset: equity_e8.map(e8_to_f64),
            cash: Some(e8_to_f64(cash_e8)),
            extra: Value::Object(merged),
            ..Default::default()
        })
    }

    async fn positions(&self) -> Result<Vec<Position>> {
        let account = self.default_account_or_error()?;
        let positions = FtClient::positions_for(self, account).await?;
        Ok(positions
            .into_iter()
            .map(position_snapshot_to_unified)
            .collect())
    }

    async fn submit_order(&self, request: &OrderRequest) -> Result<OrderStatus> {
        if request.action != OrderAction::New {
            return Err(Error::InvalidRequest(
                "FT unified submit_order only supports action=New".to_owned(),
            ));
        }
        if request.mock == Some(true) {
            return Err(Error::InvalidRequest(
                "FT unified submit_order does not support mock orders".to_owned(),
            ));
        }
        let account = self.default_account_or_error()?.to_owned();
        let symbol = parse_ft_symbol(request.symbol.as_deref().unwrap_or(&request.stk_code))?;
        let side = request.side.as_deref().ok_or_else(|| {
            Error::InvalidRequest("unified order request is missing side".to_owned())
        })?;
        let side = parse_ft_side(side)?;
        let price = request.price.ok_or_else(|| {
            Error::InvalidRequest("unified order request is missing price".to_owned())
        })?;
        let quantity = request.quantity.ok_or_else(|| {
            Error::InvalidRequest("unified order request is missing quantity".to_owned())
        })?;
        let dry_run = request.dry_run.unwrap_or(true);
        let ft_request = SubmitOrderRequest {
            client_order_id: request.client_order_id.clone(),
            symbol,
            side: side.to_owned(),
            price_e8: price_to_e8(price)?,
            quantity_e8: quantity_to_e8(quantity)?,
            order_type: ORDER_TYPE_LIMIT.to_owned(),
            attempt: 0,
            dry_run,
            parent_id: None,
            child_id: None,
            currency: CURRENCY_CNY.to_owned(),
        };
        let response = FtClient::submit_order(self, Some(&account), &ft_request).await?;
        Ok(submit_response_to_unified(&account, dry_run, response))
    }

    async fn cancel_order(&self, request: &UnifiedCancelOrderRequest) -> Result<OrderStatus> {
        let account = request
            .account
            .as_deref()
            .filter(|account| !account.is_empty())
            .or_else(|| {
                self.default_account
                    .as_deref()
                    .filter(|account| !account.is_empty())
            })
            .ok_or_else(|| Error::InvalidRequest("default account is not set".to_owned()))?
            .to_owned();
        let cancel_request = CancelOrderRequest {
            attempt: None,
            reason: request.reason.clone(),
        };
        let response = FtClient::cancel_order(
            self,
            Some(&account),
            &request.client_order_id,
            &cancel_request,
        )
        .await?;
        Ok(cancel_response_to_unified(&account, response))
    }

    async fn get_order(&self, client_order_id: &str) -> Result<OrderStatus> {
        let account = self.default_account_or_error()?.to_owned();
        let response = FtClient::get_order(self, &account, client_order_id).await?;
        Ok(query_response_to_unified(response))
    }

    #[cfg(feature = "ws")]
    async fn event_stream(
        &self,
    ) -> Result<std::pin::Pin<Box<dyn futures_util::Stream<Item = crate::types::BrokerEvent> + Send>>>
    {
        Err(Error::InvalidRequest(
            "FT event stream is not supported".to_owned(),
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decimal_conversion_is_exact_for_typical_prices() {
        assert_eq!(decimal_str_to_e8("3.305").unwrap(), 330_500_000);
        assert_eq!(decimal_str_to_e8("10").unwrap(), 1_000_000_000);
        assert_eq!(decimal_str_to_e8("0.01").unwrap(), 1_000_000);
        assert_eq!(
            decimal_str_to_e8("123456789.12345678").unwrap(),
            12_345_678_912_345_678
        );
        assert_eq!(price_to_e8(1050.0).unwrap(), 105_000_000_000);
        assert_eq!(price_to_e8(3.305).unwrap(), 330_500_000);
    }

    #[test]
    fn decimal_conversion_rejects_inexact_and_invalid_values() {
        for text in ["0.123456789", "-1", "1e3", "abc", "1.2.3"] {
            assert!(decimal_str_to_e8(text).is_err(), "{text} must be rejected");
        }
        assert!(price_to_e8(0.0).is_err());
        assert!(price_to_e8(-1.0).is_err());
        assert!(price_to_e8(f64::NAN).is_err());
        assert!(price_to_e8(f64::INFINITY).is_err());
        assert!(quantity_to_e8(0).is_err());
        assert!(quantity_to_e8(-5).is_err());
        assert_eq!(quantity_to_e8(100).unwrap(), 10_000_000_000);
    }

    #[test]
    fn symbol_parser_follows_server_prefix_and_suffix_rules() {
        assert_eq!(
            parse_ft_symbol("600000").unwrap(),
            FtSymbol {
                market: MARKET_CN_SSE.to_owned(),
                code: "600000".to_owned()
            }
        );
        assert_eq!(parse_ft_symbol("512100").unwrap().market, MARKET_CN_SSE);
        assert_eq!(parse_ft_symbol("900901").unwrap().market, MARKET_CN_SSE);
        assert_eq!(
            parse_ft_symbol("000001").unwrap(),
            FtSymbol {
                market: MARKET_CN_SZSE.to_owned(),
                code: "000001".to_owned()
            }
        );
        assert_eq!(parse_ft_symbol("300750").unwrap().market, MARKET_CN_SZSE);
        assert_eq!(
            parse_ft_symbol("000001.XSHE").unwrap(),
            FtSymbol {
                market: MARKET_CN_SZSE.to_owned(),
                code: "000001".to_owned()
            }
        );
        assert_eq!(
            parse_ft_symbol("600000.XSHG").unwrap().market,
            MARKET_CN_SSE
        );
        for bad in ["", "700000", "abc", "000001.XNYS"] {
            assert!(parse_ft_symbol(bad).is_err(), "{bad:?} must be rejected");
        }
    }

    #[test]
    fn side_parser_accepts_common_spellings_and_rejects_others() {
        assert_eq!(parse_ft_side("buy").unwrap(), ORDER_SIDE_BUY);
        assert_eq!(parse_ft_side("BUY").unwrap(), ORDER_SIDE_BUY);
        assert_eq!(parse_ft_side("B").unwrap(), ORDER_SIDE_BUY);
        assert_eq!(parse_ft_side("sell").unwrap(), ORDER_SIDE_SELL);
        assert_eq!(parse_ft_side("S").unwrap(), ORDER_SIDE_SELL);
        assert!(parse_ft_side("short").is_err());
    }

    #[test]
    fn error_envelope_maps_to_api_and_unknown_body_stays_http() {
        let mapped = map_ft_error(Error::Http {
            status: 401,
            body: r#"{"error":{"code":"auth_error","message":"bad token"}}"#.to_owned(),
        });
        assert!(matches!(
            mapped,
            Error::Api { code, message, detail, status }
                if code == "auth_error"
                    && message == "bad token"
                    && detail == Value::Null
                    && status == Some(401)
        ));

        let plain = map_ft_error(Error::Http {
            status: 500,
            body: "internal boom".to_owned(),
        });
        assert!(matches!(
            plain,
            Error::Http { status: 500, body } if body == "internal boom"
        ));
    }
}
