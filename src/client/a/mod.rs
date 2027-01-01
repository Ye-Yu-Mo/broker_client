//! A-share (同花顺) server client.

use std::sync::OnceLock;

use serde::Deserialize;
use serde::Serialize;
use serde::de::DeserializeOwned;
use serde_json::Value;

use crate::config::ClientConfig;
use crate::error::{Error, Result};
use crate::http::HttpClient;

pub mod types;

#[cfg(feature = "ws")]
pub mod ws;

pub use types::*;

/// Percent-encodes a path segment for A-share order routes.
///
/// Same as `crate::config::encode_path_segment`, except RFC 3986 unreserved
/// characters (`-`, `.`, `_`, `~`) are kept literal. A-share client order ids
/// routinely contain hyphens (e.g. `DCA-20261223-1`), and encoding them as
/// `%2D` breaks path matching against the server routes.
fn encode_path_segment(value: &str) -> String {
    const UNRESERVED: &percent_encoding::AsciiSet = &percent_encoding::NON_ALPHANUMERIC
        .remove(b'-')
        .remove(b'.')
        .remove(b'_')
        .remove(b'~');
    percent_encoding::utf8_percent_encode(value, UNRESERVED).to_string()
}

fn validate_resting_order_id(id: &str) -> Result<()> {
    let trimmed = id.trim();
    if trimmed.is_empty() || matches!(trimmed, "." | "..") {
        return Err(Error::InvalidRequest(
            "invalid client_order_id path segment".to_owned(),
        ));
    }
    Ok(())
}

/// Validates the non-numeric identifiers of an [`OrderRequest`].
///
/// Shared by live/mock/dry-run submission and the mock-specific helpers so
/// every path rejects invalid order fields before any HTTP request is sent.
fn validate_order_identifiers(request: &OrderRequest) -> Result<()> {
    if request.client_order_id.trim().is_empty() {
        return Err(crate::Error::InvalidRequest(
            "client_order_id must not be empty".to_owned(),
        ));
    }
    if request.symbol.trim().is_empty() {
        return Err(crate::Error::InvalidRequest(
            "symbol must not be empty".to_owned(),
        ));
    }
    Ok(())
}

/// Validates the numeric fields of an [`OrderRequest`] (`price`, `quantity`).
fn validate_order_price_quantity(request: &OrderRequest) -> Result<()> {
    if !request.price.is_finite() || request.price <= 0.0 {
        return Err(crate::Error::InvalidRequest(
            "price must be a finite positive number".to_owned(),
        ));
    }
    if request.quantity <= 0 {
        return Err(crate::Error::InvalidRequest(
            "quantity must be positive".to_owned(),
        ));
    }
    Ok(())
}

fn validate_reconcile_day(day: &str) -> Result<()> {
    let invalid = || {
        Error::InvalidRequest(format!(
            "invalid day {day:?}: expected a real calendar date in YYYY-MM-DD"
        ))
    };
    let bytes = day.as_bytes();
    if bytes.len() != 10
        || bytes[4] != b'-'
        || bytes[7] != b'-'
        || !bytes[..4].iter().all(|byte| byte.is_ascii_digit())
        || !bytes[5..7].iter().all(|byte| byte.is_ascii_digit())
        || !bytes[8..].iter().all(|byte| byte.is_ascii_digit())
    {
        return Err(invalid());
    }
    let year = day[0..4].parse::<u32>().map_err(|_| invalid())?;
    let month = day[5..7].parse::<u32>().map_err(|_| invalid())?;
    let day_of_month = day[8..10].parse::<u32>().map_err(|_| invalid())?;
    if !(1..=9999).contains(&year) || !(1..=12).contains(&month) || day_of_month == 0 {
        return Err(invalid());
    }
    let leap = year % 4 == 0 && (year % 100 != 0 || year % 400 == 0);
    let days_in_month = match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 if leap => 29,
        2 => 28,
        _ => return Err(invalid()),
    };
    if day_of_month > days_in_month {
        return Err(invalid());
    }
    Ok(())
}

fn live_write_gate_message(action: &str) -> String {
    format!(
        "live write gate is closed for {action}: live writes require \
         with_live_writes(true) and a non-empty approval id via with_live_approval"
    )
}

/// Client for the A-share server.
///
/// The default base URL is `http://127.0.0.1:8787`.
#[derive(Debug, Clone)]
pub struct AClient {
    http: HttpClient,
    resting_http: OnceLock<Result<HttpClient>>,
    mock_only: bool,
    live_writes: bool,
    live_approval: Option<String>,
}

impl AClient {
    /// Creates a client from a shared configuration.
    pub fn new(config: ClientConfig) -> Self {
        Self {
            http: HttpClient::new(config),
            resting_http: OnceLock::new(),
            mock_only: false,
            live_writes: false,
            live_approval: None,
        }
    }

    /// Enables a fail-closed mock-only write gate (default `false`).
    ///
    /// When enabled, `submit_order` rejects any request that is not
    /// `mock == true` with [`crate::Error::InvalidRequest`] before any HTTP,
    /// and generic `cancel_order` / `replace_order` are always rejected.
    /// The mock-only rejection is evaluated before the live write gate.
    pub fn with_mock_only(mut self, enabled: bool) -> Self {
        self.mock_only = enabled;
        self
    }

    /// Returns whether the mock-only write gate is enabled.
    pub fn is_mock_only(&self) -> bool {
        self.mock_only
    }

    /// Opts in to live (real-account) writes (default `false`, M12 / D206).
    ///
    /// The live write gate only opens when this is `true` **and** a non-blank
    /// approval id was supplied via [`Self::with_live_approval`]. While the
    /// gate is closed, live `submit_order`, and every `cancel_order` /
    /// `replace_order`, return [`crate::Error::InvalidRequest`] with zero HTTP.
    /// Mock (`mock == true`), dry-run submits and [`Self::submit_mock_order`]
    /// are not gated.
    pub fn with_live_writes(mut self, enabled: bool) -> Self {
        self.live_writes = enabled;
        self
    }

    /// Supplies the operator approval id required to open the live write gate.
    ///
    /// Leading/trailing whitespace is ignored; an empty or blank id keeps the
    /// gate closed.
    pub fn with_live_approval(mut self, approval: impl Into<String>) -> Self {
        self.live_approval = Some(approval.into());
        self
    }

    /// Returns whether the live write gate is open
    /// (`live_writes == true` and a non-blank approval id is present).
    pub fn live_write_gate_open(&self) -> bool {
        self.live_writes
            && self
                .live_approval
                .as_deref()
                .is_some_and(|approval| !approval.trim().is_empty())
    }

    /// Returns a reference to the current configuration.
    pub fn config(&self) -> &ClientConfig {
        self.http.config()
    }

    async fn a_get<T>(&self, path: &str) -> Result<T>
    where
        T: DeserializeOwned,
    {
        self.http.get_json(path).await
    }

    async fn a_get_with_query<T>(&self, path: &str, query: &[(&str, &str)]) -> Result<T>
    where
        T: DeserializeOwned,
    {
        self.http.get_json_with_query(path, query).await
    }

    async fn a_post<T, B>(&self, path: &str, body: &B) -> Result<T>
    where
        T: DeserializeOwned,
        B: Serialize + ?Sized,
    {
        self.http.post_json(path, body).await
    }

    fn resting_http(&self) -> Result<&HttpClient> {
        self.resting_http
            .get_or_init(|| HttpClient::single_hop(self.config().clone()))
            .as_ref()
            .map_err(Clone::clone)
    }

    fn resting_account(&self, account: &str) -> Result<String> {
        if !self.mock_only {
            return Err(Error::InvalidRequest(
                "resting mock orders require a mock-only client".to_owned(),
            ));
        }
        validate_mock_account_label(account)?
            .filter(|name| name != "default")
            .ok_or_else(|| Error::InvalidRequest("a named mock account is required".to_owned()))
    }

    // ------------------------------------------------------------------
    // Read-only HTTP endpoints
    // ------------------------------------------------------------------

    /// Calls `GET /v1/account` and returns account funds with cache metadata.
    pub async fn account(&self) -> Result<Cached<AccountFunds>> {
        self.a_get("/v1/account").await
    }

    /// Calls `GET /v1/positions` and returns positions with cache metadata.
    pub async fn positions(&self) -> Result<Cached<Vec<Position>>> {
        self.a_get("/v1/positions").await
    }

    /// Calls `GET /v1/pnl` and returns P&L with cache metadata.
    pub async fn pnl(&self) -> Result<Cached<Pnl>> {
        self.a_get("/v1/pnl").await
    }

    /// Calls `GET /v1/account/transactions` and returns cash flows with cache
    /// metadata.
    pub async fn transactions(&self) -> Result<Cached<Vec<Transaction>>> {
        self.a_get("/v1/account/transactions").await
    }

    /// Calls `GET /v1/orders?type=order`.
    pub async fn list_orders(&self) -> Result<Cached<Vec<Order>>> {
        self.a_get_with_query("/v1/orders", &[("type", "order")])
            .await
    }

    /// Calls `GET /v1/orders?type=trade`.
    pub async fn list_trades(&self) -> Result<Cached<Vec<Trade>>> {
        self.a_get_with_query("/v1/orders", &[("type", "trade")])
            .await
    }

    /// Calls `GET /v1/orders?status=...`.
    pub async fn orders_by_status(&self, status: &str) -> Result<Cached<Vec<Order>>> {
        self.a_get_with_query("/v1/orders", &[("status", status)])
            .await
    }

    /// Calls `GET /v1/orders` for local order records with optional
    /// `status` / `start` / `end` filters (epoch ms).
    ///
    /// Never sends `type=order|trade`: that query reads the THS live panel,
    /// which does not contain mock orders. When every filter is `None`,
    /// `start=0` is sent so the server takes the local-record branch.
    pub async fn list_orders_query(&self, query: &ListOrdersQuery) -> Result<Cached<Vec<Order>>> {
        let status = query.status.as_deref();
        let start = query.start_ms.map(|value| value.to_string());
        let end = query.end_ms.map(|value| value.to_string());
        let start = if status.is_none() && start.is_none() && end.is_none() {
            Some("0".to_owned())
        } else {
            start
        };

        let mut params: Vec<(&str, &str)> = Vec::new();
        if let Some(status) = status {
            params.push(("status", status));
        }
        if let Some(start) = start.as_deref() {
            params.push(("start", start));
        }
        if let Some(end) = end.as_deref() {
            params.push(("end", end));
        }
        self.a_get_with_query("/v1/orders", &params).await
    }

    /// Calls `GET /v1/orders/{client_order_id}`.
    pub async fn get_order(&self, client_order_id: &str) -> Result<Cached<Order>> {
        let path = format!("/v1/orders/{}", encode_path_segment(client_order_id));
        self.a_get(&path).await
    }

    /// Looks up a local order record by `client_order_id`.
    ///
    /// Only a 404 response maps to `Ok(None)`. Transport, timeout, decode, and
    /// non-404 API errors are returned unchanged so an uncertain lookup is
    /// never mistaken for "not found" (and never triggers a duplicate resend).
    pub async fn find_order(&self, client_order_id: &str) -> Result<Option<Order>> {
        match self.get_order(client_order_id).await {
            Ok(cached) => Ok(Some(cached.data)),
            Err(crate::Error::Api {
                status: Some(404), ..
            })
            | Err(crate::Error::Http { status: 404, .. }) => Ok(None),
            Err(err) => Err(err),
        }
    }

    /// Calls `GET /v1/health` and returns the parsed health JSON.
    ///
    /// Kept from M1 for compatibility. Prefer [`Self::health_info`] when you
    /// want a typed result.
    pub async fn health(&self) -> Result<Value> {
        self.a_get("/v1/health").await
    }

    /// Calls `GET /v1/health` and returns a typed [`Health`] value.
    pub async fn health_info(&self) -> Result<Health> {
        self.a_get("/v1/health").await
    }

    /// Calls `GET /v1/health/live` and returns the liveness probe.
    ///
    /// The server answers in milliseconds without touching AX or reading the
    /// snapshot, so a successful call only proves the process is alive. A dead
    /// AX/GUI still returns `200`; read [`Self::health_info`] for the deep
    /// state.
    pub async fn health_live(&self) -> Result<HealthLive> {
        self.a_get("/v1/health/live").await
    }

    /// Calls `GET /v1/metrics` and returns the raw Prometheus text.
    pub async fn metrics(&self) -> Result<String> {
        self.http.get_text("/v1/metrics").await
    }

    /// Calls `GET /v1/reconcile?day=YYYY-MM-DD` and returns a typed,
    /// validated reconciliation report (M14, read-only).
    ///
    /// This endpoint is read-only and is **not** gated by the live write gate
    /// or `with_mock_only`. `day` must be an exact real Gregorian calendar date
    /// in `YYYY-MM-DD` form; invalid dates are rejected with
    /// [`crate::Error::InvalidRequest`] before any HTTP. Response validation is
    /// fail-closed: a mismatched `day` or non-finite diff value maps to
    /// [`crate::Error::Decode`].
    pub async fn reconcile(&self, day: &str) -> Result<ReconcileReport> {
        validate_reconcile_day(day)?;
        let report: ReconcileReport = self
            .a_get_with_query("/v1/reconcile", &[("day", day)])
            .await?;
        report.validate_reconcile_receipt(day)?;
        Ok(report)
    }

    // ------------------------------------------------------------------
    // Write endpoints
    // ------------------------------------------------------------------

    /// Calls `POST /v1/refresh`.
    pub async fn refresh(&self) -> Result<RefreshResponse> {
        self.a_post("/v1/refresh", &serde_json::json!({})).await
    }

    /// Calls `POST /v1/notify/test`.
    pub async fn notify_test(&self) -> Result<NotifyTestResponse> {
        self.a_post("/v1/notify/test", &serde_json::json!({})).await
    }

    /// Calls `POST /v1/orders`.
    ///
    /// `mock` and `dry_run` are mutually exclusive; the server rejects that
    /// combination with `400`, so it is rejected here without a round trip.
    /// When the client was built with [`Self::with_mock_only(true)`], any
    /// non-mock request is rejected with [`crate::Error::InvalidRequest`]
    /// before any HTTP request is sent. Live writes (`!mock && !dry_run`) also
    /// require the live write gate to be open (see [`Self::with_live_writes`]).
    ///
    /// Regardless of mode, `client_order_id` and `symbol` must be non-blank,
    /// `price` must be finite and positive, and `quantity` must be positive;
    /// invalid fields are rejected with [`crate::Error::InvalidRequest`] before
    /// any HTTP request is sent.
    pub async fn submit_order(&self, request: &OrderRequest) -> Result<Order> {
        if request.mock && request.dry_run {
            return Err(crate::Error::InvalidRequest(
                "mock 与 dry_run 不能同时启用".to_owned(),
            ));
        }
        if self.mock_only && !request.mock {
            return Err(crate::Error::InvalidRequest(
                "mock-only client rejects non-mock submit_order".to_owned(),
            ));
        }
        if !request.mock && !request.dry_run && !self.live_write_gate_open() {
            return Err(crate::Error::InvalidRequest(live_write_gate_message(
                "submit_order",
            )));
        }
        validate_order_identifiers(request)?;
        validate_order_price_quantity(request)?;
        self.a_post("/v1/orders", request).await
    }

    /// Submits a mock order (`mock = true`, `dry_run = false`) to
    /// `POST /v1/orders`.
    ///
    /// Validates `client_order_id` and `symbol` are non-empty (after trim),
    /// `price` is finite and positive, `quantity` is positive, `dry_run` is
    /// `false`, and the optional `account` label matches
    /// `[A-Za-z0-9_-]{1,32}` (an empty label means the default account and is
    /// omitted from the request). The input `request` is not trusted for
    /// `mock` / `dry_run` / `account`: those are always overwritten.
    pub async fn submit_mock_order(
        &self,
        account: Option<&str>,
        request: &OrderRequest,
    ) -> Result<Order> {
        let request = Self::validated_mock_request(account, request)?;
        self.a_post("/v1/orders", &request).await
    }

    /// Submits a resting order to a named simulated A-share account.
    ///
    /// The client must be mock-only. The parent key and daily cap are explicit
    /// so that later child orders share the server's quantity guard.
    pub async fn submit_resting_mock_order(
        &self,
        account: &str,
        request: &OrderRequest,
        parent_id: &str,
        daily_max_quantity: i64,
    ) -> Result<Order> {
        let account = self.resting_account(account)?;
        validate_resting_order_id(&request.client_order_id)?;
        let order = Self::validated_mock_request(Some(&account), request)?;
        let parent_id = parent_id.trim();
        if parent_id.is_empty() {
            return Err(Error::InvalidRequest(
                "parent_id must not be empty".to_owned(),
            ));
        }
        if daily_max_quantity < order.quantity {
            return Err(crate::Error::InvalidRequest(
                "daily_max_quantity must cover the order quantity".to_owned(),
            ));
        }
        #[derive(Serialize)]
        struct RestingRequest<'a> {
            #[serde(flatten)]
            order: OrderRequest,
            mock_execution: &'static str,
            parent_id: &'a str,
            daily_max_quantity: i64,
        }
        let body = RestingRequest {
            order,
            mock_execution: "resting",
            parent_id,
            daily_max_quantity,
        };
        let receipt: Order = self.resting_http()?.post_json("/v1/orders", &body).await?;
        receipt.validate_resting_scope(
            Some(&request.client_order_id),
            Some(&request.symbol),
            None,
        )?;
        if receipt
            .account
            .as_deref()
            .is_some_and(|actual| actual != account)
        {
            return Err(resting_receipt_error("unexpected account"));
        }
        if receipt.extra["parent_id"].as_str() != Some(parent_id) {
            return Err(resting_receipt_error("unexpected parent_id"));
        }
        receipt.resting_execution()?;
        Ok(receipt)
    }

    /// Reads a single M17 resting order and checks its explicit mock account.
    pub async fn get_resting_mock_order(
        &self,
        account: &str,
        client_order_id: &str,
    ) -> Result<RestingMockOrder> {
        let account = self.resting_account(account)?;
        validate_resting_order_id(client_order_id)?;
        let path = format!("/v1/orders/{}", encode_path_segment(client_order_id));
        let order: Order = self.resting_http()?.get_json(&path).await?;
        order.validate_resting_scope(Some(client_order_id), None, Some(&account))?;
        RestingMockOrder::from_record(order)
    }

    /// Runs one simulated matching pass scoped to a named account and symbol.
    ///
    /// The optional quantity cap applies to each eligible order in the pass.
    pub async fn match_resting_mock_orders(
        &self,
        account: &str,
        symbol: &str,
        max_fill_quantity: Option<f64>,
    ) -> Result<Vec<RestingMockOrder>> {
        let account = self.resting_account(account)?;
        let symbol = symbol.trim();
        if symbol.is_empty() {
            return Err(Error::InvalidRequest("symbol must not be empty".to_owned()));
        }
        if max_fill_quantity.is_some_and(|qty| !qty.is_finite() || qty <= 0.0) {
            return Err(Error::InvalidRequest(
                "max_fill_quantity must be a finite positive number".to_owned(),
            ));
        }

        #[derive(Serialize)]
        struct MatchRequest<'a> {
            account: &'a str,
            symbol: &'a str,
            #[serde(skip_serializing_if = "Option::is_none")]
            max_fill_quantity: Option<f64>,
        }
        #[derive(Deserialize)]
        struct MatchResponse {
            orders: Vec<Order>,
        }

        let body = MatchRequest {
            account: &account,
            symbol,
            max_fill_quantity,
        };
        let response: MatchResponse = self
            .resting_http()?
            .post_json("/v1/mock/match", &body)
            .await?;
        response
            .orders
            .into_iter()
            .map(|order| {
                order.validate_resting_scope(None, Some(symbol), Some(&account))?;
                RestingMockOrder::from_record(order)
            })
            .collect()
    }

    /// Cancels an M17 resting mock order with an explicit server-validated
    /// scope (M15, a_server M20).
    ///
    /// Gate order (all [`crate::Error::InvalidRequest`], zero HTTP):
    /// 1. `with_mock_only(true)` (`mock-only` message);
    /// 2. named `account` (trim-normalized, rejects blank / `default`);
    /// 3. `client_order_id` non-blank and not `.` / `..`;
    /// 4. `scope.validate()`;
    /// 5. `scope.account` must equal the normalized account.
    ///
    /// Sends exactly one single-hop `POST /v1/orders/{id}/cancel` with a
    /// [`ScopedCancelRequest`] body and validates the returned [`Order`]
    /// fail-closed (cancel accepts only terminal receipts). Server errors are
    /// returned unchanged; there is no retry, redirect follow, or scope-less
    /// fallback.
    pub async fn cancel_resting_mock_order(
        &self,
        account: &str,
        client_order_id: &str,
        scope: &RestingMockScope,
        reason: Option<&str>,
    ) -> Result<Order> {
        let account = self.resting_account(account)?;
        validate_resting_order_id(client_order_id)?;
        scope.validate()?;
        if scope.account != account {
            return Err(Error::InvalidRequest(
                "resting mock scope account does not match the explicit account".to_owned(),
            ));
        }
        let path = format!("/v1/orders/{}/cancel", encode_path_segment(client_order_id));
        let body = ScopedCancelRequest {
            reason: reason.map(str::to_owned),
            scope: scope.clone(),
        };
        let receipt: Order = self.resting_http()?.post_json(&path, &body).await?;
        receipt.validate_resting_cancel_receipt(client_order_id)?;
        Ok(receipt)
    }

    /// Replaces an M17 resting mock order with an explicit server-validated
    /// scope (M15, a_server M20).
    ///
    /// Gate order (all [`crate::Error::InvalidRequest`], zero HTTP):
    /// 1. `with_mock_only(true)` (`mock-only` message);
    /// 2. named `account` (trim-normalized, rejects blank / `default`);
    /// 3. `client_order_id` non-blank and not `.` / `..`;
    /// 4. `scope.validate()`;
    /// 5. `scope.account` must equal the normalized account;
    /// 6. `request.validate()`; `request.dry_run == true` is rejected (the
    ///    resting path does not support dry-run replaces).
    ///
    /// Sends exactly one single-hop `POST /v1/orders/{id}/replace` with a
    /// [`ScopedReplaceRequest`] body (`action` / `order_no` / `dry_run` are
    /// never sent) and validates the returned [`Order`] fail-closed (including
    /// that the receipt echoes the requested price / quantity). Server errors
    /// are returned unchanged; there is no retry, redirect follow, or
    /// scope-less fallback.
    pub async fn replace_resting_mock_order(
        &self,
        account: &str,
        client_order_id: &str,
        request: &ReplaceRequest,
        scope: &RestingMockScope,
    ) -> Result<Order> {
        let account = self.resting_account(account)?;
        validate_resting_order_id(client_order_id)?;
        scope.validate()?;
        if scope.account != account {
            return Err(Error::InvalidRequest(
                "resting mock scope account does not match the explicit account".to_owned(),
            ));
        }
        request.validate()?;
        if request.dry_run {
            return Err(Error::InvalidRequest(
                "replace_resting_mock_order does not allow dry_run=true".to_owned(),
            ));
        }
        let path = format!(
            "/v1/orders/{}/replace",
            encode_path_segment(client_order_id)
        );
        let body = ScopedReplaceRequest {
            new_price: request.new_price,
            new_quantity: request.new_quantity,
            scope: scope.clone(),
        };
        let receipt: Order = self.resting_http()?.post_json(&path, &body).await?;
        receipt.validate_resting_replace_receipt(client_order_id, request)?;
        Ok(receipt)
    }

    fn validated_mock_request(
        account: Option<&str>,
        request: &OrderRequest,
    ) -> Result<OrderRequest> {
        let account = match account {
            Some(raw) => validate_mock_account_label(raw)?,
            None => None,
        };
        validate_order_identifiers(request)?;
        if request.dry_run {
            return Err(crate::Error::InvalidRequest(
                "submit_mock_order does not allow dry_run=true".to_owned(),
            ));
        }
        validate_order_price_quantity(request)?;

        let mut request = request.clone();
        request.mock = true;
        request.dry_run = false;
        request.account = account;
        Ok(request)
    }

    /// Calls `POST /v1/orders/{client_order_id}/cancel`.
    ///
    /// `reason` is optional. A mock-only client rejects all cancels with
    /// [`crate::Error::InvalidRequest`] before any HTTP. Cancels always require
    /// the live write gate to be open.
    pub async fn cancel_order(&self, client_order_id: &str, reason: Option<&str>) -> Result<Order> {
        if self.mock_only {
            return Err(crate::Error::InvalidRequest(
                "mock-only client rejects cancel_order".to_owned(),
            ));
        }
        if !self.live_write_gate_open() {
            return Err(crate::Error::InvalidRequest(live_write_gate_message(
                "cancel_order",
            )));
        }
        let path = format!("/v1/orders/{}/cancel", encode_path_segment(client_order_id));
        let body = CancelRequest {
            reason: reason.map(str::to_owned),
        };
        self.a_post(&path, &body).await
    }

    /// Calls `POST /v1/orders/{client_order_id}/replace`.
    ///
    /// The request must set at least one of `new_price` / `new_quantity`.
    /// A mock-only client rejects all replaces with
    /// [`crate::Error::InvalidRequest`] before any HTTP. Replaces always
    /// require the live write gate to be open, including `dry_run` requests.
    pub async fn replace_order(
        &self,
        client_order_id: &str,
        request: &ReplaceRequest,
    ) -> Result<Order> {
        if self.mock_only {
            return Err(crate::Error::InvalidRequest(
                "mock-only client rejects replace_order".to_owned(),
            ));
        }
        if !self.live_write_gate_open() {
            return Err(crate::Error::InvalidRequest(live_write_gate_message(
                "replace_order",
            )));
        }
        request.validate()?;
        let path = format!(
            "/v1/orders/{}/replace",
            encode_path_segment(client_order_id)
        );
        self.a_post(&path, request).await
    }

    /// Calls `POST /v1/orders/{client_order_id}/sync` and returns the
    /// validated live order receipt (M14, a_server M18).
    ///
    /// Gate order (all zero HTTP, [`crate::Error::InvalidRequest`]):
    /// 1. `with_mock_only(true)` rejects with a `mock-only` message;
    /// 2. a closed live write gate rejects with a message naming
    ///    `live write gate` and `approval`;
    /// 3. `client_order_id` must be non-blank and not `.` / `..`.
    ///
    /// The request is a single-hop `POST` with body `{}`: redirects are never
    /// followed and 5xx/timeouts are never retried. The response is validated
    /// fail-closed (`client_order_id`, `status_semantic`, `is_final`, `mock`,
    /// `symbol`, `fills[]`, `filled_quantity`, `fill_price`); any violation
    /// maps to [`crate::Error::Decode`] and an unvalidated receipt is never
    /// returned. Repeated syncs only parse the server's cumulative values and
    /// never accumulate fills locally.
    pub async fn sync_order(&self, client_order_id: &str) -> Result<Order> {
        if self.mock_only {
            return Err(Error::InvalidRequest(
                "mock-only client rejects sync_order".to_owned(),
            ));
        }
        if !self.live_write_gate_open() {
            return Err(Error::InvalidRequest(live_write_gate_message("sync_order")));
        }
        validate_resting_order_id(client_order_id)?;
        let path = format!("/v1/orders/{}/sync", encode_path_segment(client_order_id));
        let receipt: Order = self
            .resting_http()?
            .post_json(&path, &serde_json::json!({}))
            .await?;
        receipt.validate_sync_receipt(client_order_id)?;
        Ok(receipt)
    }

    /// Calls `POST /v1/control/panic`.
    pub async fn panic(&self, reason: Option<&str>) -> Result<Value> {
        let body = PanicRequest {
            reason: reason.map(str::to_owned),
        };
        self.a_post("/v1/control/panic", &body).await
    }

    /// Calls `POST /v1/control/resume`.
    pub async fn resume(&self) -> Result<Value> {
        self.a_post("/v1/control/resume", &serde_json::json!({}))
            .await
    }

    // ------------------------------------------------------------------
    // Mock trading account
    // ------------------------------------------------------------------

    /// Calls `GET /v1/mock/account` and returns the server-side mock account.
    ///
    /// The mock account is isolated from the real 同花顺 account. An
    /// uninitialized account is reported as [`crate::Error::Api`].
    pub async fn mock_account(&self) -> Result<MockAccount> {
        self.a_get("/v1/mock/account").await
    }

    /// Calls `GET /v1/mock/account?account=<name>` for one named mock account.
    ///
    /// The A server keeps one mock book per account name; an empty or
    /// unset name means `default`. Account names are restricted to
    /// `[A-Za-z0-9_-]{1,32}` by the server, so they need no URL escaping.
    pub async fn mock_account_for(&self, account: &str) -> Result<MockAccount> {
        let account = account.trim();
        if account.is_empty() {
            return self.mock_account().await;
        }
        let valid = account.len() <= 32
            && account
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-');
        if !valid {
            return Err(crate::error::Error::InvalidRequest(format!(
                "invalid mock account name: {account:?}"
            )));
        }
        self.a_get(&format!("/v1/mock/account?account={account}"))
            .await
    }

    /// Calls `POST /v1/mock/init_account` and returns the stored mock account.
    ///
    /// Re-initializing an existing account requires `reset = true`; otherwise
    /// the server answers `409` as [`crate::Error::Api`].
    pub async fn init_mock_account(&self, request: &InitMockAccountRequest) -> Result<MockAccount> {
        self.a_post("/v1/mock/init_account", request).await
    }

    /// Calls `GET /v1/mock/accounts` and returns the server-side mock account
    /// summaries sorted by account name.
    ///
    /// Read-only enumeration (server M15 T2; not yet deployed on live servers —
    /// a missing endpoint surfaces as [`crate::Error::Api`] with status 404).
    pub async fn list_mock_accounts(&self) -> Result<Vec<BrokerAMockAccountSummary>> {
        let response: MockAccountsResponse = self.a_get("/v1/mock/accounts").await?;
        let mut accounts = response.accounts;
        accounts.sort_by(|a, b| {
            a.account
                .as_deref()
                .unwrap_or("")
                .cmp(b.account.as_deref().unwrap_or(""))
        });
        Ok(accounts)
    }

    // ------------------------------------------------------------------
    // Read-only account views (console; masked, no writes)
    // ------------------------------------------------------------------

    /// Reads the real account, positions, and health into one masked
    /// [`BrokerAAccountView`] (`kind = Live`).
    ///
    /// Issues only `GET /v1/account`, `GET /v1/positions`, and
    /// `GET /v1/health`. A failure of `/v1/account` or `/v1/positions` fails
    /// the whole view (fail-closed). A failed `/v1/health` still returns the
    /// account data with `halted` / `live_enabled` / `health_reason` = `None`.
    /// The raw account id is masked to its last four characters and raw panel
    /// payloads (`raw`) are never copied into the view.
    pub async fn live_account_view(&self) -> Result<BrokerAAccountView> {
        let account = self.account().await?;
        let positions = self.positions().await?;
        let health = self.health_info().await.ok();

        let as_of = account.cached_at.clone();
        let funds = account.data;
        let masked_account_id = funds.account.as_deref().and_then(mask_account_id);
        let position_views = positions.data.into_iter().map(position_view_from).collect();
        let halted = health
            .as_ref()
            .and_then(|health| health.panic.as_ref())
            .and_then(|panic| panic.get("panicked"))
            .and_then(Value::as_bool);
        let live_enabled = health.as_ref().and_then(|health| health.live_enabled);
        let health_reason = health.as_ref().and_then(|health| health.reason.clone());
        let updated_at_ms = health
            .as_ref()
            .and_then(|health| health.timestamp_ms)
            .and_then(|value| u64::try_from(value).ok());

        Ok(BrokerAAccountView {
            kind: BrokerAAccountKind::Live,
            label: None,
            masked_account_id,
            cash: funds.cash,
            equity: funds.total_asset,
            positions: position_views,
            updated_at_ms,
            as_of,
            halted,
            live_enabled,
            health_reason,
        })
    }

    /// Reads one server-side mock book into a masked [`BrokerAAccountView`]
    /// (`kind = Mock`).
    ///
    /// `label` is validated with the same `[A-Za-z0-9_-]{1,32}` rule as
    /// [`Self::mock_account_for`] before any HTTP; `None` or an empty label
    /// reads the default book and yields `label = None`. Only
    /// `GET /v1/mock/account` is called (single read, no writes). The server
    /// does not echo the account name, so the validated `label` is injected.
    /// `equity` stays `None` because the mock book carries no prices — it is
    /// never fabricated. A 404 propagates as [`crate::Error::Api`].
    pub async fn mock_account_view(&self, label: Option<&str>) -> Result<BrokerAAccountView> {
        let label = match label {
            Some(raw) => validate_mock_account_label(raw)?,
            None => None,
        };
        let account = match label.as_deref() {
            Some(name) => self.mock_account_for(name).await?,
            None => self.mock_account().await?,
        };
        let positions = account
            .positions
            .iter()
            .map(|position| PositionView {
                symbol: Some(position.symbol.clone()),
                name: None,
                quantity: Some(position.quantity),
                available: Some(position.available_quantity),
                cost: Some(position.average_cost),
                last_price: None,
                market_value: None,
            })
            .collect();

        Ok(BrokerAAccountView {
            kind: BrokerAAccountKind::Mock,
            label,
            masked_account_id: None,
            cash: Some(account.cash),
            equity: None,
            positions,
            updated_at_ms: Some(account.updated_at_ms),
            as_of: None,
            halted: None,
            live_enabled: None,
            health_reason: None,
        })
    }

    // ------------------------------------------------------------------
    // WebSocket (feature `ws`)
    // ------------------------------------------------------------------

    /// Connects a single WebSocket stream.
    #[cfg(feature = "ws")]
    pub async fn connect_ws(&self) -> Result<ws::AWebSocket> {
        ws::connect(self).await
    }

    /// Returns an auto-reconnecting WebSocket event stream.
    #[cfg(feature = "ws")]
    pub async fn event_stream(&self) -> Result<ws::AEventStream> {
        ws::event_stream(self.clone())
    }
}

impl Default for AClient {
    fn default() -> Self {
        Self::new(ClientConfig::a_default())
    }
}

/// Validates an optional mock account label (`[A-Za-z0-9_-]{1,32}`).
///
/// Returns `Ok(None)` for `None` or a blank label (default server account).
fn validate_mock_account_label(raw: &str) -> Result<Option<String>> {
    let label = raw.trim();
    if label.is_empty() {
        return Ok(None);
    }
    let valid = label.len() <= 32
        && label
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-');
    if !valid {
        return Err(crate::Error::InvalidRequest(format!(
            "invalid mock account name: {label:?}"
        )));
    }
    Ok(Some(label.to_owned()))
}

/// Masks an account id to its last four characters.
///
/// Empty ids return `None`; ids of four or fewer characters become all `*`.
/// The raw id is never retained.
fn mask_account_id(raw: &str) -> Option<String> {
    if raw.is_empty() {
        return None;
    }
    let chars: Vec<char> = raw.chars().collect();
    if chars.len() <= 4 {
        return Some("*".repeat(chars.len()));
    }
    let hidden = "*".repeat(chars.len() - 4);
    let visible: String = chars[chars.len() - 4..].iter().collect();
    Some(format!("{hidden}{visible}"))
}

/// Projects a live position onto the masked [`PositionView`], dropping `raw`.
fn position_view_from(position: Position) -> PositionView {
    PositionView {
        symbol: position.symbol,
        name: position.name,
        quantity: position.quantity,
        available: position.available_quantity,
        cost: position.cost_price,
        last_price: position.last_price,
        market_value: position.market_value,
    }
}

#[async_trait::async_trait]
impl crate::client::broker::BrokerClient for AClient {
    fn config(&self) -> &ClientConfig {
        self.config()
    }

    async fn health(&self) -> Result<crate::types::Health> {
        let health = self.health_info().await?;
        Ok(crate::types::Health {
            status: health.status,
            ths_online: health.ths_online,
            ax_permission: health.ax_permission,
            gui_queue: health.gui_queue,
            gui_busy: health.gui_busy,
            gui_queue_depth: health.gui_queue_depth,
            last_refresh_at_ms: health.last_refresh_at_ms,
            last_cancel_success: health.last_cancel_success,
            last_order_success: health.last_order_success,
            last_refresh: health.last_refresh,
            last_operation: health.last_operation,
            panic: health.panic,
            audit_writable: health.audit_writable,
            version: health.version,
            timestamp_ms: health.timestamp_ms,
            reason: health.reason,
            reasons: health.reasons,
            retryable: health.retryable,
            recommended_action: health.recommended_action,
            screen_locked: health.screen_locked,
            probe_timeout: health.probe_timeout,
            probe: health.probe,
            last_refresh_error: health.last_refresh_error,
            gui_idle_ms: health.gui_idle_ms,
            snapshot_age_ms: health.snapshot_age_ms,
            uptime_ms: health.uptime_ms,
            market_feed: health.market_feed,
            live_enabled: health.live_enabled,
            last_gui_ok_ms: health.last_gui_ok_ms,
            config_generation: health.config_generation,
            ..Default::default()
        })
    }

    async fn account(&self) -> Result<crate::types::Account> {
        let cached = self.account().await?;
        Ok(crate::types::Account {
            account: cached.data.account,
            currency: cached.data.currency,
            total_asset: cached.data.total_asset,
            available: cached.data.available,
            market_value: cached.data.market_value,
            frozen: cached.data.frozen,
            cash: cached.data.cash,
            withdrawable: cached.data.withdrawable,
            total_pnl: cached.data.total_pnl,
            day_pnl: cached.data.day_pnl,
            updated_at: cached.data.updated_at,
            from_cache: cached.from_cache,
            cached_at: cached.cached_at,
            extra: cached.data.extra,
            ..Default::default()
        })
    }

    async fn positions(&self) -> Result<Vec<crate::types::Position>> {
        let cached = self.positions().await?;
        Ok(cached.data.into_iter().map(Into::into).collect())
    }

    async fn mock_account(&self) -> Result<crate::types::MockAccount> {
        Ok(AClient::mock_account(self).await?.into())
    }

    async fn mock_account_for(&self, account: &str) -> Result<crate::types::MockAccount> {
        Ok(AClient::mock_account_for(self, account).await?.into())
    }

    async fn init_mock_account(
        &self,
        request: &crate::types::MockAccountInitRequest,
    ) -> Result<crate::types::MockAccount> {
        let request = InitMockAccountRequest {
            account: request.account.clone().unwrap_or_default(),
            cash: request.cash,
            positions: request
                .positions
                .iter()
                .map(|position| MockPosition {
                    symbol: position.code.clone(),
                    quantity: position.quantity,
                    available_quantity: position.available_quantity.unwrap_or(position.quantity),
                    average_cost: position.average_cost.unwrap_or_default(),
                })
                .collect(),
            reset: request.reset.unwrap_or(false),
        };
        Ok(AClient::init_mock_account(self, &request).await?.into())
    }

    async fn submit_order(
        &self,
        request: &crate::types::OrderRequest,
    ) -> Result<crate::types::OrderStatus> {
        let symbol = request.symbol.as_deref().unwrap_or(&request.stk_code);
        let side = request.side.as_deref().ok_or_else(|| {
            crate::Error::InvalidRequest("unified order request is missing side".to_owned())
        })?;
        let price = request.price.ok_or_else(|| {
            crate::Error::InvalidRequest("unified order request is missing price".to_owned())
        })?;
        let quantity = request.quantity.ok_or_else(|| {
            crate::Error::InvalidRequest("unified order request is missing quantity".to_owned())
        })?;
        let a_request = OrderRequest {
            client_order_id: request.client_order_id.clone(),
            symbol: symbol.to_owned(),
            side: side.to_owned(),
            price,
            quantity,
            dry_run: request.dry_run.unwrap_or(false),
            mock: request.mock.unwrap_or(false),
            account: (!request.account.is_empty()).then(|| request.account.clone()),
        };
        let order = self.submit_order(&a_request).await?;
        Ok(order.into())
    }

    async fn cancel_order(
        &self,
        request: &crate::types::CancelOrderRequest,
    ) -> Result<crate::types::OrderStatus> {
        let order = self
            .cancel_order(&request.client_order_id, request.reason.as_deref())
            .await?;
        Ok(order.into())
    }

    async fn get_order(&self, client_order_id: &str) -> Result<crate::types::OrderStatus> {
        let cached = self.get_order(client_order_id).await?;
        Ok(cached.data.into())
    }

    #[cfg(feature = "ws")]
    async fn event_stream(
        &self,
    ) -> Result<std::pin::Pin<Box<dyn futures_util::Stream<Item = crate::types::BrokerEvent> + Send>>>
    {
        use futures_util::StreamExt;

        let stream = self.event_stream().await?;
        Ok(Box::pin(stream.map(crate::types::BrokerEvent::from)))
    }
}

impl From<Position> for crate::types::Position {
    fn from(position: Position) -> Self {
        Self {
            account: position.account,
            symbol: position.symbol,
            stk_code: None,
            name: position.name,
            stock_name: None,
            market_type: None,
            quantity: position.quantity,
            available_quantity: position.available_quantity,
            cost_price: position.cost_price,
            last_price: position.last_price,
            // The A server does not return `market_price`; fall back to the
            // aliased `current_price` (`last_price`) so unified callers see it.
            market_price: position.market_price.or(position.last_price),
            market_value: position.market_value,
            today_qty: position.today_qty,
            yesterday_qty: position.yesterday_qty,
            pnl: position.pnl,
            pnl_ratio: position.pnl_ratio,
            updated_at: position.updated_at,
            extra: position.extra,
        }
    }
}

impl From<MockAccount> for crate::types::MockAccount {
    fn from(account: MockAccount) -> Self {
        Self {
            account: None,
            cash: account.cash,
            positions: account
                .positions
                .into_iter()
                .map(|position| crate::types::MockPositionInit {
                    code: position.symbol,
                    quantity: position.quantity,
                    available_quantity: Some(position.available_quantity),
                    average_cost: Some(position.average_cost),
                })
                .collect(),
            active: None,
            created_at: None,
            updated_at: None,
            created_at_ms: Some(account.created_at_ms),
            updated_at_ms: Some(account.updated_at_ms),
        }
    }
}

impl From<Order> for crate::types::OrderStatus {
    fn from(order: Order) -> Self {
        // M13-3: explicit wire `is_final` wins; otherwise write the definite
        // fallback value computed from status semantics (mock `Filled` final,
        // live `Filled` working, `Confirmed` final, Chinese panel unchanged).
        let is_final = order.is_final.or(Some(order.is_final()));
        // `#[serde(flatten)]` only captures fields the `Order` struct does not
        // declare, so execution details without unified fields are folded back
        // into `extra` to keep the unified view lossless.
        let mut extra = match order.extra {
            Value::Object(map) => Value::Object(map),
            _ => Value::Object(serde_json::Map::new()),
        };
        if let Some(filled_at_ms) = order.filled_at_ms {
            extra["filled_at_ms"] = Value::from(filled_at_ms);
        }
        // B6: these A fields are typed on `a::Order` but have no dedicated
        // unified slot. Fold them back so the unified view stays lossless.
        if let Some(created_at_ms) = order.created_at_ms {
            extra["created_at_ms"] = Value::from(created_at_ms);
        }
        if let Some(updated_at_ms) = order.updated_at_ms {
            extra["updated_at_ms"] = Value::from(updated_at_ms);
        }
        if let Some(trading_day) = order.trading_day {
            extra["trading_day"] = Value::from(trading_day);
        }
        if let Some(order_date) = order.order_date {
            extra["order_date"] = Value::from(order_date);
        }
        if let Some(order_time) = order.order_time {
            extra["order_time"] = Value::from(order_time);
        }
        // M3: cancel/replace lifecycle fields are typed on `a::Order` but have
        // no dedicated unified slot; fold them back so the unified view stays
        // lossless.
        if let Some(value) = order.cancel_requested_at_ms {
            extra["cancel_requested_at_ms"] = Value::from(value);
        }
        if let Some(value) = order.cancel_status {
            extra["cancel_status"] = Value::from(value);
        }
        if let Some(value) = order.cancel_message {
            extra["cancel_message"] = Value::from(value);
        }
        if let Some(value) = order.cancel_attempt_count {
            extra["cancel_attempt_count"] = Value::from(value);
        }
        if let Some(value) = order.replace_requested_at_ms {
            extra["replace_requested_at_ms"] = Value::from(value);
        }
        if let Some(value) = order.replace_status {
            extra["replace_status"] = Value::from(value);
        }
        if let Some(value) = order.replace_message {
            extra["replace_message"] = Value::from(value);
        }
        if let Some(value) = order.replace_attempt_count {
            extra["replace_attempt_count"] = Value::from(value);
        }
        if let Some(value) = order.previous_price {
            extra["previous_price"] = Value::from(value);
        }
        if let Some(value) = order.previous_quantity {
            extra["previous_quantity"] = Value::from(value);
        }
        if let Some(value) = order.reason {
            extra["reason"] = Value::from(value);
        }

        Self {
            client_order_id: order.client_order_id,
            status: order.status,
            order_no: order.order_no,
            account: order.account,
            symbol: order.symbol,
            stk_code: None,
            side: order.side,
            price: order.price,
            quantity: order.quantity,
            filled_quantity: order.filled_quantity,
            fill_price: order.fill_price,
            name: order.name,
            message: order.message,
            dry_run: order.dry_run,
            mock: order.mock,
            created_at: order.created_at,
            updated_at: order.updated_at,
            failure: order.failure,
            is_final,
            extra,
            ..Default::default()
        }
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;
    use wiremock::matchers::{body_json, method, path, query_param};
    use wiremock::{Mock, MockServer, ResponseTemplate};

    use super::*;

    fn client(server: &MockServer) -> AClient {
        AClient::new(AClient::default().config().clone().base_url(server.uri()))
    }

    fn live_client(server: &MockServer) -> AClient {
        client(server)
            .with_live_writes(true)
            .with_live_approval("test-approval")
    }

    #[tokio::test]
    async fn default_base_url_matches_docs() {
        let client = AClient::default();
        assert_eq!(client.config().base_url, "http://127.0.0.1:8787");
    }

    #[tokio::test]
    async fn health_hits_v1_health_path() {
        let server = MockServer::start().await;
        Mock::given(method("GET"))
            .and(path("/v1/health"))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!({"status": "ok"})))
            .mount(&server)
            .await;

        let value = client(&server).health().await.unwrap();
        assert_eq!(value["status"], "ok");
    }

    #[tokio::test]
    async fn health_info_parses_typed_health() {
        let server = MockServer::start().await;
        Mock::given(method("GET"))
            .and(path("/v1/health"))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!({
                "status": "ok",
                "ths_online": true,
                "ax_permission": true,
                "gui_busy": false,
                "gui_queue_depth": 0,
                "last_refresh_at_ms": 1787910698040_i64,
                "panic": {
                    "panicked": false,
                    "reason": null,
                    "source": null,
                    "total_panics": 0
                },
                "audit_writable": true,
                "timestamp_ms": 1787911033806_i64
            })))
            .mount(&server)
            .await;

        let health = client(&server).health_info().await.unwrap();
        assert_eq!(health.status.as_deref(), Some("ok"));
        assert_eq!(health.ths_online, Some(true));
        assert_eq!(health.gui_busy, Some(false));
        assert_eq!(health.gui_queue_depth, Some(0.0));
        assert_eq!(health.last_refresh_at_ms, Some(1787910698040));
        assert_eq!(health.timestamp_ms, Some(1787911033806));
        assert!(health.panic.is_some());
    }

    #[tokio::test]
    async fn health_live_hits_v1_health_live_and_parses_probe() {
        let server = MockServer::start().await;
        Mock::given(method("GET"))
            .and(path("/v1/health/live"))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!({
                "status": "alive",
                "pid": 4242,
                "version": "0.4.2",
                "started_at_ms": 1787910000000_u64,
                "uptime_ms": 1038040_u64,
                "config_generation": 7,
                "screen_locked": false,
                "last_deep_probe_ok_ms": null,
                "timestamp_ms": 1787911038040_u64,
                "future_field": 1
            })))
            .mount(&server)
            .await;

        let live = client(&server).health_live().await.unwrap();
        assert_eq!(live.status.as_deref(), Some("alive"));
        assert_eq!(live.pid, Some(4242));
        assert_eq!(live.uptime_ms, Some(1038040));
        assert_eq!(live.config_generation, Some(7));
        assert_eq!(live.screen_locked, Some(false));
        assert_eq!(live.last_deep_probe_ok_ms, None);
        assert_eq!(live.timestamp_ms, Some(1787911038040));
        assert_eq!(live.extra["future_field"], 1);
    }

    #[tokio::test]
    async fn health_live_maps_404_to_api_error() {
        let server = MockServer::start().await;
        Mock::given(method("GET"))
            .and(path("/v1/health/live"))
            .respond_with(ResponseTemplate::new(404).set_body_json(json!({
                "code": "error",
                "message": "not found",
                "detail": {}
            })))
            .mount(&server)
            .await;

        match client(&server).health_live().await.unwrap_err() {
            crate::error::Error::Api { code, message, .. } => {
                assert_eq!(code, "error");
                assert_eq!(message, "not found");
            }
            other => panic!("expected Api error, got {other:?}"),
        }
    }

    #[tokio::test]
    async fn health_info_parses_m12_diagnostics_over_the_wire() {
        let server = MockServer::start().await;
        Mock::given(method("GET"))
            .and(path("/v1/health"))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!({
                "status": "degraded",
                "reason": "screen_locked",
                "reasons": ["screen_locked"],
                "retryable": false,
                "recommended_action": "unlock_screen",
                "screen_locked": true,
                "probe_timeout": false,
                "probe": {"state": "skipped_screen_locked", "inflight_ms": null, "last_ok_ms": null},
                "ths_online": null,
                "ax_permission": null,
                "last_refresh_error": {"code": "screen_locked", "at_ms": 1787910500000_u64},
                "market_feed": {"ok": null, "reason": "unknown", "since_ms": null, "last_checked_ms": null, "samples": 0},
                "live_enabled": false,
                "config_generation": 3
            })))
            .mount(&server)
            .await;

        let health = client(&server).health_info().await.unwrap();
        assert_eq!(health.reason.as_deref(), Some("screen_locked"));
        assert_eq!(health.reasons, ["screen_locked"]);
        assert_eq!(health.retryable, Some(false));
        assert_eq!(health.recommended_action.as_deref(), Some("unlock_screen"));
        assert_eq!(health.screen_locked, Some(true));
        assert_eq!(
            health.probe.as_ref().unwrap().state.as_deref(),
            Some("skipped_screen_locked")
        );
        assert_eq!(
            health.last_refresh_error.as_ref().unwrap().code.as_deref(),
            Some("screen_locked")
        );
        assert_eq!(
            health.market_feed.as_ref().unwrap().reason.as_deref(),
            Some("unknown")
        );
        assert_eq!(health.live_enabled, Some(false));
        assert_eq!(health.config_generation, Some(3));
        assert!(health.extra.get("reason").is_none());
    }

    #[tokio::test]
    async fn get_order_parses_failure_and_lifecycle_fields() {
        let server = MockServer::start().await;
        Mock::given(method("GET"))
            .and(path("/v1/orders/F1"))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!({
                "client_order_id": "F1",
                "status": "Failed",
                "failure": {
                    "code": "halted",
                    "message": "停牌",
                    "retryable": false,
                    "retry_after_ms": 0,
                    "detail": {"reason": "halted"}
                },
                "cancel_requested_at_ms": 1787910698000_u64,
                "cancel_status": "failed",
                "cancel_attempt_count": 1,
                "previous_price": 10.0
            })))
            .mount(&server)
            .await;

        let cached = client(&server).get_order("F1").await.unwrap();
        let failure = cached.data.failure.as_ref().unwrap();
        assert_eq!(failure.code.as_deref(), Some("halted"));
        assert_eq!(failure.retryable, Some(false));
        assert_eq!(cached.data.cancel_status.as_deref(), Some("failed"));
        assert_eq!(cached.data.cancel_attempt_count, Some(1));
        assert_eq!(cached.data.previous_price, Some(10.0));
        assert!(cached.data.extra.get("failure").is_none());
    }

    #[tokio::test]
    async fn cancel_order_parses_reason_from_response() {
        let server = MockServer::start().await;
        Mock::given(method("POST"))
            .and(path("/v1/orders/C001/cancel"))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!({
                "client_order_id": "C001",
                "status": "Cancelled",
                "reason": "manual"
            })))
            .mount(&server)
            .await;

        let order = live_client(&server)
            .cancel_order("C001", Some("manual"))
            .await
            .unwrap();
        assert_eq!(order.reason.as_deref(), Some("manual"));
    }

    #[tokio::test]
    async fn metrics_returns_raw_text() {
        let server = MockServer::start().await;
        Mock::given(method("GET"))
            .and(path("/v1/metrics"))
            .respond_with(ResponseTemplate::new(200).set_body_string("http_requests_total 1\n"))
            .mount(&server)
            .await;

        assert_eq!(
            client(&server).metrics().await.unwrap(),
            "http_requests_total 1\n"
        );
    }

    #[tokio::test]
    async fn account_returns_cached_account_funds() {
        let server = MockServer::start().await;
        Mock::given(method("GET"))
            .and(path("/v1/account"))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!({
                "account": "A1",
                "total_asset": 1000.0,
                "from_cache": true,
                "cached_at": "2026-08-28T10:00:00Z"
            })))
            .mount(&server)
            .await;

        let result = client(&server).account().await.unwrap();
        assert!(result.from_cache);
        assert_eq!(result.cached_at.as_deref(), Some("2026-08-28T10:00:00Z"));
        assert_eq!(result.data.total_asset, Some(1000.0));
    }

    #[tokio::test]
    async fn positions_pnl_and_transactions_hit_expected_paths() {
        let server = MockServer::start().await;
        Mock::given(method("GET"))
            .and(path("/v1/positions"))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!([
                {"symbol": "512100", "quantity": 100}
            ])))
            .mount(&server)
            .await;
        Mock::given(method("GET"))
            .and(path("/v1/pnl"))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!({
                "total_pnl": 12.3
            })))
            .mount(&server)
            .await;
        Mock::given(method("GET"))
            .and(path("/v1/account/transactions"))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!([
                {"transaction_id": "T1", "amount": 1.0}
            ])))
            .mount(&server)
            .await;

        let a = client(&server);
        let positions = a.positions().await.unwrap();
        assert_eq!(positions.data[0].symbol.as_deref(), Some("512100"));

        let pnl = a.pnl().await.unwrap();
        assert_eq!(pnl.data.total_pnl, Some(12.3));

        let transactions = a.transactions().await.unwrap();
        assert_eq!(transactions.data[0].transaction_id.as_deref(), Some("T1"));
    }

    #[tokio::test]
    async fn order_list_endpoints_use_documented_queries() {
        let server = MockServer::start().await;
        for (endpoint_path, query, body) in [
            (
                "/v1/orders",
                query_param("type", "order"),
                json!([{"client_order_id": "O1"}]),
            ),
            (
                "/v1/orders",
                query_param("type", "trade"),
                json!([{"trade_id": "T1"}]),
            ),
            (
                "/v1/orders",
                query_param("status", "Confirmed"),
                json!([{"status": "Confirmed"}]),
            ),
        ] {
            Mock::given(method("GET"))
                .and(path(endpoint_path))
                .and(query)
                .respond_with(ResponseTemplate::new(200).set_body_json(body))
                .mount(&server)
                .await;
        }

        let a = client(&server);
        let orders = a.list_orders().await.unwrap();
        assert_eq!(orders.data[0].client_order_id.as_deref(), Some("O1"));

        let trades = a.list_trades().await.unwrap();
        assert_eq!(trades.data[0].trade_id.as_deref(), Some("T1"));

        let confirmed = a.orders_by_status("Confirmed").await.unwrap();
        assert_eq!(confirmed.data[0].status.as_deref(), Some("Confirmed"));
    }

    #[tokio::test]
    async fn get_order_hits_client_order_id_path() {
        let server = MockServer::start().await;
        Mock::given(method("GET"))
            .and(path("/v1/orders/C001"))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!({
                "client_order_id": "C001",
                "status": "FILLED"
            })))
            .mount(&server)
            .await;

        let order = client(&server).get_order("C001").await.unwrap();
        assert_eq!(order.data.client_order_id.as_deref(), Some("C001"));
    }

    #[tokio::test]
    async fn get_order_url_encodes_special_client_order_id() {
        let server = MockServer::start().await;
        Mock::given(method("GET"))
            .and(path("/v1/orders/a%2Fb%3Fc"))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!({
                "client_order_id": "a/b?c",
                "status": "FILLED"
            })))
            .mount(&server)
            .await;

        let order = client(&server).get_order("a/b?c").await.unwrap();
        assert_eq!(order.data.client_order_id.as_deref(), Some("a/b?c"));
    }

    #[tokio::test]
    async fn refresh_posts_v1_refresh() {
        let server = MockServer::start().await;
        Mock::given(method("POST"))
            .and(path("/v1/refresh"))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!({
                "status": "ok",
                "message": "refreshed"
            })))
            .mount(&server)
            .await;

        let result = client(&server).refresh().await.unwrap();
        assert_eq!(result.status.as_deref(), Some("ok"));
    }

    #[tokio::test]
    async fn notify_test_posts_v1_notify_test() {
        let server = MockServer::start().await;
        Mock::given(method("POST"))
            .and(path("/v1/notify/test"))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!({
                "ok": true,
                "title": "自动熔断",
                "message": "测试报警"
            })))
            .mount(&server)
            .await;

        let result = client(&server).notify_test().await.unwrap();
        assert!(result.ok);
        assert_eq!(result.title.as_deref(), Some("自动熔断"));
        assert_eq!(result.message.as_deref(), Some("测试报警"));
    }

    #[tokio::test]
    async fn submit_order_sends_documented_body_for_dry_run_and_real() {
        let server = MockServer::start().await;
        for (dry_run, expected) in [(false, false), (true, true)] {
            Mock::given(method("POST"))
                .and(path("/v1/orders"))
                .and(body_json(json!({
                    "client_order_id": "C001",
                    "symbol": "512100",
                    "side": "buy",
                    "price": 3.305,
                    "quantity": 100,
                    "dry_run": dry_run
                })))
                .respond_with(ResponseTemplate::new(200).set_body_json(json!({
                    "client_order_id": "C001",
                    "status": "SUBMITTED",
                    "dry_run": dry_run
                })))
                .mount(&server)
                .await;
            let request = OrderRequest::new("C001", "512100", "buy", 3.305, 100, dry_run);
            let order = live_client(&server).submit_order(&request).await.unwrap();
            assert_eq!(order.status.as_deref(), Some("SUBMITTED"));
            assert_eq!(order.dry_run, Some(expected));
        }
    }

    #[tokio::test]
    async fn cancel_order_sends_optional_reason() {
        let server = MockServer::start().await;
        Mock::given(method("POST"))
            .and(path("/v1/orders/C001/cancel"))
            .and(body_json(json!({"reason": "manual"})))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!({"status": "CANCELLED"})))
            .mount(&server)
            .await;
        Mock::given(method("POST"))
            .and(path("/v1/orders/C002/cancel"))
            .and(body_json(json!({})))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!({"status": "CANCELLED"})))
            .mount(&server)
            .await;

        let a = live_client(&server);
        let with_reason = a.cancel_order("C001", Some("manual")).await.unwrap();
        assert_eq!(with_reason.status.as_deref(), Some("CANCELLED"));
        let without_reason = a.cancel_order("C002", None).await.unwrap();
        assert_eq!(without_reason.status.as_deref(), Some("CANCELLED"));
    }

    #[tokio::test]
    async fn replace_order_sends_documented_body_and_validates() {
        let server = MockServer::start().await;
        Mock::given(method("POST"))
            .and(path("/v1/orders/C001/replace"))
            .and(body_json(json!({
                "action": "replace",
                "order_no": "12345",
                "new_price": 3.30,
                "new_quantity": 200,
                "dry_run": false
            })))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!({
                "status": "REPLACED"
            })))
            .mount(&server)
            .await;

        let request = ReplaceRequest::builder("12345", false)
            .with_price(3.30)
            .with_quantity(200);
        let result = live_client(&server)
            .replace_order("C001", &request)
            .await
            .unwrap();
        assert_eq!(result.status.as_deref(), Some("REPLACED"));

        let invalid = ReplaceRequest::builder("12345", false);
        assert!(
            live_client(&server)
                .replace_order("C001", &invalid)
                .await
                .is_err()
        );
    }

    #[tokio::test]
    async fn panic_and_resume_hit_control_paths() {
        let server = MockServer::start().await;
        Mock::given(method("POST"))
            .and(path("/v1/control/panic"))
            .and(body_json(json!({"reason": "发现异常"})))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!({"panic": true})))
            .mount(&server)
            .await;
        Mock::given(method("POST"))
            .and(path("/v1/control/resume"))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!({"panic": false})))
            .mount(&server)
            .await;

        let a = client(&server);
        let panic = a.panic(Some("发现异常")).await.unwrap();
        assert_eq!(panic["panic"], true);
        let resume = a.resume().await.unwrap();
        assert_eq!(resume["panic"], false);
    }

    #[tokio::test]
    async fn every_a_http_endpoint_maps_a_error_body() {
        let server = MockServer::start().await;
        // All documented HTTP endpoints. The shared HTTP layer maps the
        // `{code,message,detail}` body for every one of them.
        for (method_name, endpoint_path) in [
            ("GET", "/v1/account"),
            ("GET", "/v1/positions"),
            ("GET", "/v1/orders"),
            ("GET", "/v1/orders/C001"),
            ("GET", "/v1/pnl"),
            ("GET", "/v1/account/transactions"),
            ("GET", "/v1/health"),
            ("GET", "/v1/health/live"),
            ("GET", "/v1/metrics"),
            ("POST", "/v1/refresh"),
            ("POST", "/v1/notify/test"),
            ("POST", "/v1/orders"),
            ("POST", "/v1/orders/C001/cancel"),
            ("POST", "/v1/orders/C001/replace"),
            ("POST", "/v1/control/panic"),
            ("POST", "/v1/control/resume"),
        ] {
            Mock::given(method(method_name))
                .and(path(endpoint_path))
                .respond_with(ResponseTemplate::new(400).set_body_json(json!({
                    "code": "error",
                    "message": "bad request",
                    "detail": {"field": "x"}
                })))
                .mount(&server)
                .await;
        }

        let a = live_client(&server);
        assert!(a.account().await.is_err());
        assert!(a.positions().await.is_err());
        assert!(a.list_orders().await.is_err());
        assert!(a.list_trades().await.is_err());
        assert!(a.orders_by_status("Confirmed").await.is_err());
        assert!(a.get_order("C001").await.is_err());
        assert!(a.pnl().await.is_err());
        assert!(a.transactions().await.is_err());
        assert!(a.health().await.is_err());
        assert!(a.health_info().await.is_err());
        assert!(a.health_live().await.is_err());
        assert!(a.metrics().await.is_err());
        assert!(a.refresh().await.is_err());
        assert!(a.notify_test().await.is_err());
        assert!(
            a.submit_order(&OrderRequest::new("C", "S", "buy", 1.0, 1, false))
                .await
                .is_err()
        );
        assert!(a.cancel_order("C001", None).await.is_err());
        assert!(
            a.replace_order("C001", &ReplaceRequest::price("H1", 3.3, false))
                .await
                .is_err()
        );
        assert!(a.panic(None).await.is_err());
        assert!(a.resume().await.is_err());
    }

    #[tokio::test]
    async fn submit_order_rejects_mock_with_dry_run_before_sending() {
        let server = MockServer::start().await;
        let request = OrderRequest {
            dry_run: true,
            ..OrderRequest::mock("c1", "512100", "buy", 3.305, 100)
        };

        let err = client(&server).submit_order(&request).await.unwrap_err();
        match err {
            crate::error::Error::InvalidRequest(message) => {
                assert_eq!(message, "mock 与 dry_run 不能同时启用");
            }
            other => panic!("expected InvalidRequest, got {other:?}"),
        }
        assert!(
            server.received_requests().await.unwrap().is_empty(),
            "conflicting request must never reach the server"
        );
    }

    #[tokio::test]
    async fn submit_order_sends_mock_flag_and_parses_fill_receipt() {
        let server = MockServer::start().await;
        Mock::given(method("POST"))
            .and(path("/v1/orders"))
            .and(body_json(json!({
                "client_order_id": "c1",
                "symbol": "512100",
                "side": "buy",
                "price": 3.305,
                "quantity": 100,
                "dry_run": false,
                "mock": true
            })))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!({
                "client_order_id": "c1",
                "status": "Filled",
                "symbol": "512100",
                "side": "buy",
                "price": 3.305,
                "quantity": 100.0,
                "dry_run": false,
                "mock": true,
                "contract_id": "MOCK-1787910698040-c1",
                "fill_price": 3.312,
                "filled_quantity": 100.0,
                "filled_at_ms": 1787910698040_u64,
                "message": "mock 全量成交"
            })))
            .mount(&server)
            .await;

        let order = client(&server)
            .submit_order(&OrderRequest::mock("c1", "512100", "buy", 3.305, 100))
            .await
            .unwrap();
        assert_eq!(order.status.as_deref(), Some("Filled"));
        assert_eq!(order.mock, Some(true));
        assert_eq!(order.fill_price, Some(3.312));
        assert_eq!(order.filled_quantity, Some(100.0));
        assert_eq!(order.filled_at_ms, Some(1787910698040));
    }

    #[tokio::test]
    async fn resting_mock_submit_sends_account_parent_and_cap() {
        let server = MockServer::start().await;
        Mock::given(method("POST"))
            .and(path("/v1/orders"))
            .and(body_json(json!({
                "client_order_id": "dca-20261228-512690-q100",
                "symbol": "512690",
                "side": "buy",
                "price": 0.48,
                "quantity": 100,
                "dry_run": false,
                "mock": true,
                "account": "dca",
                "mock_execution": "resting",
                "parent_id": "dca-20261228-512690",
                "daily_max_quantity": 200
            })))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!({
                "client_order_id": "dca-20261228-512690-q100",
                "status": "Working",
                "quantity": 100.0,
                "filled_quantity": 0.0,
                "mock": true,
                "dry_run": false,
                "symbol": "512690",
                "mock_execution": "resting",
                "parent_id": "dca-20261228-512690",
                "is_final": false
            })))
            .expect(1)
            .mount(&server)
            .await;
        let request = OrderRequest::new(
            "dca-20261228-512690-q100",
            "512690",
            "buy",
            0.48,
            100,
            false,
        );
        let order = client(&server)
            .with_mock_only(true)
            .submit_resting_mock_order("dca", &request, "dca-20261228-512690", 200)
            .await
            .unwrap();
        assert_eq!(order.status.as_deref(), Some("Working"));
        assert_eq!(order.filled_quantity, Some(0.0));
    }

    #[tokio::test]
    async fn resting_mock_submit_refuses_unscoped_requests_before_http() {
        let server = MockServer::start().await;
        let request = OrderRequest::mock("dca-q100", "159707", "buy", 1.0, 100);
        let adapter = client(&server);
        assert!(matches!(
            adapter
                .submit_resting_mock_order("dca", &request, "dca-parent", 200)
                .await,
            Err(crate::Error::InvalidRequest(_))
        ));
        let adapter = adapter.with_mock_only(true);
        for (account, parent, limit) in [
            ("", "dca-parent", 200),
            ("dca", "", 200),
            ("dca", "dca-parent", 99),
        ] {
            assert!(matches!(
                adapter
                    .submit_resting_mock_order(account, &request, parent, limit)
                    .await,
                Err(crate::Error::InvalidRequest(_))
            ));
        }
        assert!(server.received_requests().await.unwrap().is_empty());
    }

    #[tokio::test]
    async fn resting_mock_submit_rejects_dot_segments_before_http() {
        let server = MockServer::start().await;
        let adapter = client(&server).with_mock_only(true);
        for id in [".", ".."] {
            let request = OrderRequest::mock(id, "159707", "buy", 1.0, 100);
            assert!(matches!(
                adapter
                    .submit_resting_mock_order("dca", &request, "dca-parent", 200)
                    .await,
                Err(Error::InvalidRequest(_))
            ));
        }
        assert!(server.received_requests().await.unwrap().is_empty());
    }

    #[tokio::test]
    async fn submit_mock_order_without_initialized_account_maps_to_api_error() {
        // A `mock=true` order cannot fill without a server-side mock account;
        // the engine answers `OrderError::Rejected("mock 账户尚未初始化")` as
        // HTTP 400. `/v1` rewrites the bare `{"error": ...}` body into the
        // `{code,message,detail}` envelope, and both shapes must surface as an
        // `Api` error instead of an opaque transport failure — the caller has
        // to be able to tell "mock 账户没初始化" apart from "网络炸了".
        for body in [
            json!({
                "code": "error",
                "message": "mock 账户尚未初始化",
                "detail": {}
            }),
            json!({"error": "mock 账户尚未初始化"}),
        ] {
            let server = MockServer::start().await;
            Mock::given(method("POST"))
                .and(path("/v1/orders"))
                .and(body_json(json!({
                    "client_order_id": "c1",
                    "symbol": "512100",
                    "side": "buy",
                    "price": 3.305,
                    "quantity": 100,
                    "dry_run": false,
                    "mock": true
                })))
                .respond_with(ResponseTemplate::new(400).set_body_json(body.clone()))
                .mount(&server)
                .await;

            match client(&server)
                .submit_order(&OrderRequest::mock("c1", "512100", "buy", 3.305, 100))
                .await
                .unwrap_err()
            {
                crate::error::Error::Api { code, message, .. } => {
                    assert_eq!(code, "error", "for body {body}");
                    assert_eq!(message, "mock 账户尚未初始化", "for body {body}");
                }
                other => panic!("expected Api error for {body}, got {other:?}"),
            }
        }
    }

    #[tokio::test]
    async fn mock_account_get_hits_path_and_parses_typed_fields() {
        let server = MockServer::start().await;
        Mock::given(method("GET"))
            .and(path("/v1/mock/account"))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!({
                "cash": 100000.0,
                "positions": [{
                    "symbol": "518850",
                    "quantity": 1000.0,
                    "available_quantity": 900.0,
                    "average_cost": 9.0
                }],
                "created_at_ms": 1787910698040_u64,
                "updated_at_ms": 1787910698041_u64
            })))
            .mount(&server)
            .await;

        let account = client(&server).mock_account().await.unwrap();
        assert_eq!(account.cash, 100000.0);
        assert_eq!(account.positions[0].symbol, "518850");
        assert_eq!(account.positions[0].available_quantity, 900.0);
        assert_eq!(account.created_at_ms, 1787910698040);
    }

    #[tokio::test]
    async fn mock_account_for_selects_a_named_book() {
        let server = MockServer::start().await;
        Mock::given(method("GET"))
            .and(path("/v1/mock/account"))
            .and(query_param("account", "ex_t"))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!({
                "cash": 100000.0,
                "positions": [],
                "created_at_ms": 1_u64,
                "updated_at_ms": 1_u64
            })))
            .mount(&server)
            .await;

        let account = client(&server).mock_account_for("ex_t").await.unwrap();
        assert_eq!(account.cash, 100000.0);
        // An empty name degrades to the default book, not to a 404.
        Mock::given(method("GET"))
            .and(path("/v1/mock/account"))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!({
                "cash": 1.0,
                "positions": [],
                "created_at_ms": 1_u64,
                "updated_at_ms": 1_u64
            })))
            .mount(&server)
            .await;
        assert_eq!(
            client(&server).mock_account_for("  ").await.unwrap().cash,
            1.0
        );
        // Names the server would reject never reach the wire.
        assert!(client(&server).mock_account_for("ex t").await.is_err());
    }

    #[tokio::test]
    async fn mock_account_maps_both_error_body_shapes_to_api_error() {
        // `/v1` rewrites `{"error": msg}` into the `{code,message,detail}`
        // envelope (stock_broker_a_server `v1_error_middleware`). Both shapes
        // must surface as an `Api` error rather than an opaque `Http` one.
        for body in [
            json!({
                "code": "error",
                "message": "mock 账户尚未初始化",
                "detail": {}
            }),
            json!({"error": "mock 账户尚未初始化"}),
        ] {
            let server = MockServer::start().await;
            Mock::given(method("GET"))
                .and(path("/v1/mock/account"))
                .respond_with(ResponseTemplate::new(404).set_body_json(body.clone()))
                .mount(&server)
                .await;

            match client(&server).mock_account().await.unwrap_err() {
                crate::error::Error::Api { message, .. } => {
                    assert_eq!(message, "mock 账户尚未初始化", "for body {body}");
                }
                other => panic!("expected Api error for {body}, got {other:?}"),
            }
        }
    }

    #[tokio::test]
    async fn init_mock_account_posts_documented_body_and_parses_account() {
        let server = MockServer::start().await;
        Mock::given(method("POST"))
            .and(path("/v1/mock/init_account"))
            .and(body_json(json!({
                "cash": 100000.0,
                "positions": [{
                    "symbol": "518850",
                    "quantity": 1000.0,
                    "available_quantity": 1000.0,
                    "average_cost": 9.0
                }],
                "reset": false
            })))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!({
                "cash": 100000.0,
                "positions": [{
                    "symbol": "518850",
                    "quantity": 1000.0,
                    "available_quantity": 1000.0,
                    "average_cost": 9.0
                }],
                "created_at_ms": 1787910698040_u64,
                "updated_at_ms": 1787910698040_u64
            })))
            .mount(&server)
            .await;

        let request = InitMockAccountRequest {
            account: String::new(),
            cash: 100000.0,
            positions: vec![MockPosition {
                symbol: "518850".to_owned(),
                quantity: 1000.0,
                available_quantity: 1000.0,
                average_cost: 9.0,
            }],
            reset: false,
        };
        let account = client(&server).init_mock_account(&request).await.unwrap();
        assert_eq!(account.cash, 100000.0);
        assert_eq!(account.positions[0].available_quantity, 1000.0);
    }

    #[tokio::test]
    async fn init_mock_account_maps_conflict_to_api_error() {
        let server = MockServer::start().await;
        Mock::given(method("POST"))
            .and(path("/v1/mock/init_account"))
            .respond_with(ResponseTemplate::new(409).set_body_json(json!({
                "code": "error",
                "message": "mock 账户已初始化；如需覆盖请设置 reset=true",
                "detail": {}
            })))
            .mount(&server)
            .await;

        let request = InitMockAccountRequest {
            cash: 100000.0,
            ..Default::default()
        };
        match client(&server)
            .init_mock_account(&request)
            .await
            .unwrap_err()
        {
            crate::error::Error::Api { code, message, .. } => {
                assert_eq!(code, "error");
                assert!(message.contains("reset=true"));
            }
            other => panic!("expected Api error, got {other:?}"),
        }
    }

    #[tokio::test]
    async fn init_mock_account_maps_bad_request_to_api_error() {
        let server = MockServer::start().await;
        Mock::given(method("POST"))
            .and(path("/v1/mock/init_account"))
            .respond_with(ResponseTemplate::new(400).set_body_json(json!({
                "code": "error",
                "message": "mock 初始资金必须是有限非负数",
                "detail": {}
            })))
            .mount(&server)
            .await;

        let request = InitMockAccountRequest {
            cash: -1.0,
            ..Default::default()
        };
        match client(&server)
            .init_mock_account(&request)
            .await
            .unwrap_err()
        {
            crate::error::Error::Api { message, .. } => {
                assert_eq!(message, "mock 初始资金必须是有限非负数");
            }
            other => panic!("expected Api error, got {other:?}"),
        }
    }
}
