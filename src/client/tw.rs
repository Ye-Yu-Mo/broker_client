//! Taiwan stock-broker client.

use std::sync::{Arc, Mutex};

use serde::Serialize;
use serde::de::DeserializeOwned;
use serde_json::Value;

use crate::config::{ClientConfig, encode_path_segment};
use crate::error::{Error, Result};
use crate::http::HttpClient;
use crate::response::TwEnvelope;

pub mod types;

#[cfg(feature = "ws")]
pub mod ws;

pub use types::*;

fn live_write_gate_message(action: &str) -> String {
    format!(
        "live write gate is closed for {action}: live writes require \
         with_live_writes(true) and a non-empty approval id via with_live_approval"
    )
}

/// Percent-encodes a TW order path segment, keeping RFC 3986 unreserved
/// characters (`-`, `.`, `_`, `~`) literal so hyphenated client order ids
/// match the server routes.
fn encode_order_path_segment(value: &str) -> String {
    const UNRESERVED: &percent_encoding::AsciiSet = &percent_encoding::NON_ALPHANUMERIC
        .remove(b'-')
        .remove(b'.')
        .remove(b'_')
        .remove(b'~');
    percent_encoding::utf8_percent_encode(value, UNRESERVED).to_string()
}

/// Canonical TW order body with `order_no`/`trade_date` before `stk_code` so
/// cancel/replace bodies preserve the documented field order while new orders
/// stay byte-identical.
#[derive(Serialize)]
struct TwOrderBody<'a> {
    client_order_id: &'a str,
    action: crate::types::OrderAction,
    account: &'a str,
    #[serde(skip_serializing_if = "Option::is_none")]
    order_no: Option<&'a str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    trade_date: Option<&'a str>,
    stk_code: &'a str,
    #[serde(skip_serializing_if = "Option::is_none")]
    side: Option<&'a str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    price: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    quantity: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    time_in_force: Option<&'a str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    price_flag: Option<&'a str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    new_price: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    new_quantity: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    ap_code: Option<ApCode>,
    #[serde(skip_serializing_if = "Option::is_none")]
    mock: Option<bool>,
}

impl<'a> From<&'a OrderRequest> for TwOrderBody<'a> {
    fn from(request: &'a OrderRequest) -> Self {
        Self {
            client_order_id: &request.client_order_id,
            action: request.action,
            account: &request.account,
            order_no: request.order_no.as_deref(),
            trade_date: request.trade_date.as_deref(),
            stk_code: &request.stk_code,
            side: request.side.as_deref(),
            price: request.price,
            quantity: request.quantity,
            time_in_force: request.time_in_force.as_deref(),
            price_flag: request.price_flag.as_deref(),
            new_price: request.new_price,
            new_quantity: request.new_quantity,
            ap_code: request.ap_code,
            mock: request.mock,
        }
    }
}

/// Client for the stock-broker-tw-server.
///
/// The default base URL is `http://127.0.0.1:8000`.
#[derive(Debug, Clone)]
pub struct TwClient {
    http: HttpClient,
    subscriptions: Arc<Mutex<Vec<QuoteSubscription>>>,
    selected_mock_account: Arc<Mutex<Option<String>>>,
    live_writes: bool,
    live_approval: Option<String>,
}

impl TwClient {
    /// Creates a client with the default TW server configuration.
    pub fn new(config: ClientConfig) -> Self {
        Self {
            http: HttpClient::new(config),
            subscriptions: Arc::new(Mutex::new(Vec::new())),
            selected_mock_account: Arc::new(Mutex::new(None)),
            live_writes: false,
            live_approval: None,
        }
    }

    /// Opts in to live (real-account) writes (default `false`, M12 / D206).
    ///
    /// The live write gate only opens when this is `true` **and** a non-blank
    /// approval id was supplied via [`Self::with_live_approval`]. While the
    /// gate is closed, `submit_stock_order` (including `cancel_order`,
    /// `replace_price` and `replace_quantity`) rejects requests that do not
    /// set `mock == Some(true)` with [`crate::Error::InvalidRequest`] and zero
    /// HTTP. Mock account management endpoints are not gated.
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

    /// Calls `GET /health` and returns the parsed health JSON.
    pub async fn health(&self) -> Result<Value> {
        self.http.get_json("/health").await
    }

    /// Calls `GET /health` and returns a typed [`Health`] value.
    pub async fn health_info(&self) -> Result<Health> {
        self.http.get_json("/health").await
    }

    /// Calls `GET /metrics` and returns the raw Prometheus text.
    pub async fn metrics(&self) -> Result<String> {
        self.http.get_text("/metrics").await
    }

    async fn tw_get<T>(&self, path: &str, query: &[(&str, &str)]) -> Result<T>
    where
        T: DeserializeOwned,
    {
        let envelope: TwEnvelope<T> = self.http.get_json_with_query(path, query).await?;
        envelope.into_data()
    }

    async fn tw_post<T, B>(&self, path: &str, body: &B) -> Result<T>
    where
        T: DeserializeOwned,
        B: Serialize,
    {
        let envelope: TwEnvelope<T> = self.http.post_json(path, body).await?;
        envelope.into_data()
    }

    async fn tw_post_unit<B>(&self, path: &str, body: Option<&B>) -> Result<()>
    where
        B: Serialize,
    {
        let envelope: TwEnvelope<Value> = if let Some(body) = body {
            self.http.post_json(path, body).await?
        } else {
            self.http.post_json(path, &serde_json::json!({})).await?
        };
        envelope.into_unit()
    }

    // ------------------------------------------------------------------
    // Session
    // ------------------------------------------------------------------

    /// Logs in. Pass `None` to use the server-default account/credentials.
    pub async fn login(&self, request: Option<LoginRequest>) -> Result<LoginResponse> {
        let body = request.unwrap_or_default();
        self.tw_post("/api/v1/session/login", &body).await
    }

    /// Logs out.
    pub async fn logout(&self) -> Result<()> {
        self.tw_post_unit::<Value>("/api/v1/session/logout", None)
            .await
    }

    /// Queries the current session status.
    pub async fn session_status(&self) -> Result<SessionStatus> {
        self.tw_get("/api/v1/session/status", &[]).await
    }

    // ------------------------------------------------------------------
    // Account and queries
    // ------------------------------------------------------------------

    /// Returns positions. `account` is optional.
    pub async fn positions(&self, account: Option<&str>) -> Result<Vec<Position>> {
        let mut query = Vec::new();
        if let Some(account) = account {
            query.push(("account", account));
        }
        self.tw_get("/api/v1/positions", &query).await
    }

    /// Returns the account bank balance. `account` is optional.
    pub async fn balance(&self, account: Option<&str>) -> Result<Balance> {
        let mut query = Vec::new();
        if let Some(account) = account {
            query.push(("account", account));
        }
        self.tw_get("/api/v1/account/balance", &query).await
    }

    /// Returns settlement amounts. `account` is optional.
    pub async fn settlement(&self, account: Option<&str>) -> Result<Vec<Settlement>> {
        let mut query = Vec::new();
        if let Some(account) = account {
            query.push(("account", account));
        }
        self.tw_get("/api/v1/account/settlement", &query).await
    }

    /// Returns unrealized P&L. `account` is optional.
    pub async fn pnl_unrealized(&self, account: Option<&str>) -> Result<Vec<PnlUnrealized>> {
        self.pnl_unrealized_with(account, None, None).await
    }

    /// Returns unrealized P&L with optional account, market type and stock code filters.
    pub async fn pnl_unrealized_with(
        &self,
        account: Option<&str>,
        market_type: Option<&str>,
        stk_code: Option<&str>,
    ) -> Result<Vec<PnlUnrealized>> {
        let mut query = Vec::new();
        if let Some(account) = account {
            query.push(("account", account));
        }
        if let Some(market_type) = market_type {
            query.push(("market_type", market_type));
        }
        if let Some(stk_code) = stk_code {
            query.push(("stk_code", stk_code));
        }
        self.tw_get("/api/v1/pnl/unrealized", &query).await
    }

    /// Returns realized P&L. Supports optional `account`, `start_date`, and `end_date`.
    pub async fn pnl_realized(
        &self,
        account: Option<&str>,
        start_date: Option<&str>,
        end_date: Option<&str>,
    ) -> Result<Vec<PnlRealized>> {
        let mut query = Vec::new();
        if let Some(account) = account {
            query.push(("account", account));
        }
        if let Some(start_date) = start_date {
            query.push(("start_date", start_date));
        }
        if let Some(end_date) = end_date {
            query.push(("end_date", end_date));
        }
        self.tw_get("/api/v1/pnl/realized", &query).await
    }

    /// Returns reversal P&L. `account` is optional.
    pub async fn pnl_reversal(&self, account: Option<&str>) -> Result<Vec<PnlReversal>> {
        self.pnl_reversal_with(account, None).await
    }

    /// Returns reversal P&L with an optional account and `re_gain_loss` query value.
    pub async fn pnl_reversal_with(
        &self,
        account: Option<&str>,
        re_gain_loss: Option<&str>,
    ) -> Result<Vec<PnlReversal>> {
        let mut query = Vec::new();
        if let Some(account) = account {
            query.push(("account", account));
        }
        if let Some(re_gain_loss) = re_gain_loss {
            query.push(("re_gain_loss", re_gain_loss));
        }
        self.tw_get("/api/v1/pnl/reversal", &query).await
    }

    /// Returns real-time reports. `account` is optional.
    pub async fn reports_real(&self, account: Option<&str>) -> Result<Vec<RealReport>> {
        let mut query = Vec::new();
        if let Some(account) = account {
            query.push(("account", account));
        }
        self.tw_get("/api/v1/reports/real", &query).await
    }

    /// Returns merged real-time reports. `account` is optional.
    pub async fn reports_real_merge(&self, account: Option<&str>) -> Result<Vec<RealReportMerge>> {
        let mut query = Vec::new();
        if let Some(account) = account {
            query.push(("account", account));
        }
        self.tw_get("/api/v1/reports/real-merge", &query).await
    }

    /// Returns order/trade reports. `account` and `notshow_cancel` are optional.
    pub async fn reports_order_trade(
        &self,
        account: Option<&str>,
        notshow_cancel: Option<bool>,
    ) -> Result<Vec<OrderTradeReport>> {
        let mut query: Vec<(&str, String)> = Vec::new();
        if let Some(account) = account {
            query.push(("account", account.to_owned()));
        }
        if let Some(notshow_cancel) = notshow_cancel {
            query.push(("notshow_cancel", notshow_cancel.to_string()));
        }
        let query: Vec<(&str, &str)> = query.iter().map(|(k, v)| (*k, v.as_str())).collect();
        self.tw_get("/api/v1/reports/order-trade", &query).await
    }

    // ------------------------------------------------------------------
    // Quotes
    // ------------------------------------------------------------------

    /// Subscribes to quotes and remembers the subscription for WebSocket resubscribe.
    pub async fn subscribe_quotes(&self, request: &QuoteSubscription) -> Result<()> {
        self.subscribe_quotes_http(request).await?;
        let mut subscriptions = self
            .subscriptions
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        if !subscriptions.contains(request) {
            subscriptions.push(request.clone());
        }
        Ok(())
    }

    /// Calls the HTTP subscribe endpoint without mutating the remembered list.
    ///
    /// This is used by the WebSocket reconnect loop to restore subscriptions
    /// through the documented HTTP API.
    pub(crate) async fn subscribe_quotes_http(&self, request: &QuoteSubscription) -> Result<()> {
        self.tw_post_unit("/api/v1/quotes/subscribe", Some(request))
            .await
    }

    /// Unsubscribes from quotes and removes the remembered subscription.
    pub async fn unsubscribe_quotes(&self, request: &QuoteSubscription) -> Result<()> {
        self.tw_post_unit("/api/v1/quotes/unsubscribe", Some(request))
            .await?;
        let mut subscriptions = self
            .subscriptions
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        subscriptions.retain(|existing| existing != request);
        Ok(())
    }

    /// Returns currently subscribed quotes from the selected source.
    pub async fn subscribed_quotes(
        &self,
        source: SubscribedSource,
    ) -> Result<Vec<QuoteSubscription>> {
        let source = match source {
            SubscribedSource::Local => "local",
            SubscribedSource::Broker => "broker",
            SubscribedSource::Both => "both",
        };
        let query = [("source", source)];
        self.tw_get("/api/v1/quotes/subscribed", &query).await
    }

    /// Returns a quote snapshot.
    pub async fn quote_snapshot(
        &self,
        stk_code: &str,
        market_type: Option<&str>,
    ) -> Result<QuoteSnapshot> {
        let mut query = vec![("stk_code", stk_code)];
        if let Some(market_type) = market_type {
            query.push(("market_type", market_type));
        }
        self.tw_get("/api/v1/quotes/snapshot", &query).await
    }

    /// Returns intraday ticks.
    pub async fn quote_ticks(
        &self,
        stk_code: &str,
        market_type: Option<&str>,
        last_count: Option<u32>,
    ) -> Result<Vec<Tick>> {
        let mut query: Vec<(&str, String)> = vec![("stk_code", stk_code.to_owned())];
        if let Some(market_type) = market_type {
            query.push(("market_type", market_type.to_owned()));
        }
        if let Some(last_count) = last_count {
            query.push(("last_count", last_count.to_string()));
        }
        let query: Vec<(&str, &str)> = query.iter().map(|(k, v)| (*k, v.as_str())).collect();
        self.tw_get("/api/v1/quotes/ticks", &query).await
    }

    /// Returns classify-price rows.
    pub async fn quote_classify_price(
        &self,
        stk_code: &str,
        market_type: Option<&str>,
    ) -> Result<Vec<ClassifyPrice>> {
        let mut query = vec![("stk_code", stk_code)];
        if let Some(market_type) = market_type {
            query.push(("market_type", market_type));
        }
        self.tw_get("/api/v1/quotes/classify-price", &query).await
    }

    /// Returns K-line bars.
    pub async fn quote_kline(
        &self,
        stk_code: &str,
        start_date: Option<&str>,
        end_date: Option<&str>,
    ) -> Result<Vec<Kline>> {
        let mut query = vec![("stk_code", stk_code)];
        if let Some(start_date) = start_date {
            query.push(("start_date", start_date));
        }
        if let Some(end_date) = end_date {
            query.push(("end_date", end_date));
        }
        self.tw_get("/api/v1/quotes/kline", &query).await
    }

    /// Returns stock information.
    pub async fn stock_info(&self, stk_code: &str, market_type: Option<&str>) -> Result<StockInfo> {
        let mut query = vec![("stk_code", stk_code)];
        if let Some(market_type) = market_type {
            query.push(("market_type", market_type));
        }
        self.tw_get("/api/v1/stocks/info", &query).await
    }

    // ------------------------------------------------------------------
    // Trading
    // ------------------------------------------------------------------

    /// Sends any stock order request to the unified order endpoint.
    ///
    /// This is the low-level entry point; the convenience methods
    /// [`TwClient::cancel_order`], [`TwClient::replace_price`] and
    /// [`TwClient::replace_quantity`] build safe requests.
    ///
    /// Requests with `mock == Some(true)` are always allowed. Every other
    /// request (live or default real account) is rejected with
    /// [`crate::Error::InvalidRequest`] and zero HTTP unless the live write
    /// gate is open.
    pub async fn submit_stock_order(&self, request: &OrderRequest) -> Result<OrderStatus> {
        if request.mock != Some(true) && !self.live_write_gate_open() {
            return Err(Error::InvalidRequest(live_write_gate_message(
                "submit_stock_order",
            )));
        }
        let body = TwOrderBody::from(request);
        let mut status: OrderStatus = self.tw_post("/api/v1/orders/stock", &body).await?;
        if let Some(data) = status.data.clone() {
            // The submit endpoint returns a status object whose execution
            // details are nested under `data`, unlike the older flat status
            // shape. Reuse the same promotion path as WS and query responses.
            let raw = serde_json::json!({"data": data});
            crate::client::tw::types::promote_mock_execution_fields(&mut status, &raw);
        }
        Ok(status)
    }

    /// Cancels an order.
    #[allow(clippy::too_many_arguments)]
    pub async fn cancel_order(
        &self,
        client_order_id: &str,
        account: &str,
        order_no: &str,
        trade_date: &str,
        stk_code: &str,
        side: &str,
    ) -> Result<OrderStatus> {
        let request = OrderRequest::cancel(
            client_order_id,
            account,
            order_no,
            trade_date,
            stk_code,
            side,
        );
        self.submit_stock_order(&request).await
    }

    /// Replaces an order price.
    #[allow(clippy::too_many_arguments)]
    pub async fn replace_price(
        &self,
        client_order_id: &str,
        account: &str,
        order_no: &str,
        stk_code: &str,
        side: &str,
        new_price: f64,
    ) -> Result<OrderStatus> {
        let request = OrderRequest::replace_price(
            client_order_id,
            account,
            order_no,
            stk_code,
            side,
            new_price,
        );
        self.submit_stock_order(&request).await
    }

    /// Replaces an order quantity.
    #[allow(clippy::too_many_arguments)]
    pub async fn replace_quantity(
        &self,
        client_order_id: &str,
        account: &str,
        order_no: &str,
        stk_code: &str,
        side: &str,
        new_quantity: i64,
    ) -> Result<OrderStatus> {
        let request = OrderRequest::replace_quantity(
            client_order_id,
            account,
            order_no,
            stk_code,
            side,
            new_quantity,
        );
        self.submit_stock_order(&request).await
    }

    /// Lists orders, optionally filtered by account and status.
    pub async fn list_orders(
        &self,
        account: Option<&str>,
        status: Option<&str>,
    ) -> Result<Vec<OrderRecord>> {
        let mut query = Vec::new();
        if let Some(account) = account {
            query.push(("account", account));
        }
        if let Some(status) = status {
            query.push(("status", status));
        }
        self.tw_get("/api/v1/orders", &query).await
    }

    /// Gets one order by `client_order_id`.
    pub async fn get_order(&self, client_order_id: &str) -> Result<OrderRecord> {
        let path = format!(
            "/api/v1/orders/{}",
            encode_order_path_segment(client_order_id)
        );
        self.tw_get(&path, &[]).await
    }

    // ------------------------------------------------------------------
    // Risk control
    // ------------------------------------------------------------------

    /// Enables manual panic mode.
    pub async fn panic(&self) -> Result<()> {
        self.tw_post_unit::<Value>("/api/v1/control/panic", None)
            .await
    }

    /// Disables panic mode and resets the circuit breaker.
    pub async fn resume(&self) -> Result<()> {
        self.tw_post_unit::<Value>("/api/v1/control/resume", None)
            .await
    }

    // ------------------------------------------------------------------
    // Mock trading account
    // ------------------------------------------------------------------

    /// Calls `POST /api/v1/mock/accounts/init`.
    ///
    /// Simulated accounts live in the server's isolated `MOCK-` namespace and
    /// never reach 元大. An existing account with a different cash/position
    /// snapshot is refused with the documented `400` as [`crate::Error::Api`].
    pub async fn init_mock_account(&self, request: &MockAccountInitRequest) -> Result<MockAccount> {
        validate_mock_account(&request.account)?;
        let account = self.tw_post("/api/v1/mock/accounts/init", request).await?;
        *self
            .selected_mock_account
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner()) = Some(request.account.clone());
        Ok(account)
    }

    /// Calls `GET /api/v1/mock/accounts/{account}`.
    ///
    /// An account that was never initialized is reported as
    /// [`crate::Error::Api`] with code `MOCK_ACCOUNT_NOT_FOUND`.
    pub async fn mock_account(&self, account: &str) -> Result<MockAccount> {
        validate_mock_account(account)?;
        let path = mock_account_path(account);
        self.tw_get(&path, &[]).await
    }

    /// Calls `DELETE /api/v1/mock/accounts/{account}`.
    ///
    /// The account is deactivated rather than deleted: its ledger history is
    /// kept, but new orders are refused with `MOCK_ACCOUNT_INACTIVE`.
    pub async fn deactivate_mock_account(&self, account: &str) -> Result<MockAccount> {
        validate_mock_account(account)?;
        let path = mock_account_path(account);
        let envelope: TwEnvelope<MockAccount> = self.http.delete_json(&path).await?;
        envelope.into_data()
    }

    // ------------------------------------------------------------------
    // Recovery
    // ------------------------------------------------------------------

    /// Returns unresolved recovery items.
    pub async fn recovery_unresolved(&self) -> Result<Vec<RecoveryItem>> {
        self.tw_get("/api/v1/recovery/unresolved", &[]).await
    }

    /// Resolves a recovery item manually.
    pub async fn recovery_resolve(
        &self,
        client_order_id: &str,
        request: &RecoveryResolveRequest,
    ) -> Result<RecoveryItem> {
        let path = format!(
            "/api/v1/recovery/{}/resolve",
            encode_path_segment(client_order_id)
        );
        self.tw_post(&path, request).await
    }

    // ------------------------------------------------------------------
    // Subaccounts / readiness (read-only live gate surface)
    // ------------------------------------------------------------------

    /// Calls `GET /api/v1/subaccounts` and returns the typed subaccount list.
    ///
    /// Read-only: not gated by the live write gate (`with_live_writes`).
    pub async fn list_subaccounts(&self) -> Result<TwSubaccountList> {
        self.tw_get("/api/v1/subaccounts", &[]).await
    }

    /// Calls `GET /api/v1/subaccounts/{id}/readiness` and returns the typed
    /// readiness payload.
    ///
    /// Read-only: not gated by the live write gate (`with_live_writes`).
    /// Rejects an invalid subaccount id with [`crate::Error::InvalidRequest`]
    /// and zero HTTP.
    pub async fn subaccount_readiness(&self, subaccount_id: &str) -> Result<TwSubaccountReadiness> {
        validate_subaccount_id(subaccount_id)?;
        let path = format!(
            "/api/v1/subaccounts/{}/readiness",
            encode_order_path_segment(subaccount_id)
        );
        self.tw_get(&path, &[]).await
    }

    // ------------------------------------------------------------------
    // WebSocket (feature `ws`)
    // ------------------------------------------------------------------

    /// Connects a single WebSocket stream.
    #[cfg(feature = "ws")]
    pub async fn connect_ws(&self) -> Result<ws::TwWebSocket> {
        ws::connect(self).await
    }

    /// Returns an auto-reconnecting WebSocket event stream.
    #[cfg(feature = "ws")]
    pub async fn event_stream(&self) -> Result<ws::TwEventStream> {
        ws::event_stream(self.clone())
    }
}

impl Default for TwClient {
    fn default() -> Self {
        Self::new(ClientConfig::tw_default())
    }
}

fn unified_to_tw_request(
    request: &crate::types::OrderRequest,
) -> Result<crate::types::OrderRequest> {
    if request.side.is_none() {
        return Err(crate::Error::InvalidRequest(
            "unified order request is missing side".to_owned(),
        ));
    }

    let mut tw = request.clone();
    if tw.symbol.is_none() {
        tw.symbol = Some(tw.stk_code.clone());
    }
    Ok(tw)
}

fn mock_account_path(account: &str) -> String {
    format!("/api/v1/mock/accounts/{}", encode_path_segment(account))
}

/// Rejects a subaccount id that is blank, a dot path segment, or contains
/// anything outside ASCII `[A-Za-z0-9_-]`.
fn validate_subaccount_id(subaccount_id: &str) -> Result<()> {
    let valid = !subaccount_id.trim().is_empty()
        && subaccount_id != "."
        && subaccount_id != ".."
        && subaccount_id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-'));
    if valid {
        return Ok(());
    }
    Err(crate::Error::InvalidRequest(format!(
        "subaccount id {subaccount_id:?} must match ^[A-Za-z0-9_-]+$"
    )))
}

/// Rejects an account name the server's `MOCK-` namespace can never accept.
fn validate_mock_account(account: &str) -> Result<()> {
    if !types::is_mock_account(account) {
        return Err(crate::Error::InvalidRequest(format!(
            "mock account {account:?} must match ^MOCK-[A-Za-z0-9][A-Za-z0-9_.-]*$"
        )));
    }
    if !(6..=64).contains(&account.len()) {
        return Err(crate::Error::InvalidRequest(format!(
            "mock account {account:?} length must be between 6 and 64 characters"
        )));
    }
    Ok(())
}

// `i64::MAX` is not exactly representable as f64; it rounds to 2^63.
// Use the exact exclusive upper bound instead of `i64::MAX as f64`, which
// would accept that rounded value before a saturating float-to-int cast.
const I64_EXCLUSIVE_UPPER_BOUND_F64: f64 = 9_223_372_036_854_775_808.0;

fn unified_to_tw_mock_init(
    request: &crate::types::MockAccountInitRequest,
) -> Result<MockAccountInitRequest> {
    let account = request.account.as_deref().ok_or_else(|| {
        crate::Error::InvalidRequest("TW mock account init is missing account".to_owned())
    })?;
    validate_mock_account(account)?;
    if request.reset == Some(true) {
        return Err(crate::Error::InvalidRequest(
            "TW mock accounts do not support reset".to_owned(),
        ));
    }

    let positions = request
        .positions
        .iter()
        .map(|position| {
            if let Some(available) = position.available_quantity
                && (!available.is_finite()
                    || (available - position.quantity).abs() > f64::EPSILON)
            {
                return Err(crate::Error::InvalidRequest(format!(
                    "TW mock position {} cannot represent available_quantity different from quantity",
                    position.code
                )));
            }
            if !position.quantity.is_finite()
                || position.quantity < 0.0
                || position.quantity.fract() != 0.0
                || position.quantity >= I64_EXCLUSIVE_UPPER_BOUND_F64
            {
                return Err(crate::Error::InvalidRequest(format!(
                    "TW mock position {} quantity must be a non-negative integer",
                    position.code
                )));
            }
            Ok(MockPositionInit {
                stk_code: position.code.clone(),
                quantity: position.quantity as i64,
                avg_price: position.average_cost,
            })
        })
        .collect::<Result<Vec<_>>>()?;

    Ok(MockAccountInitRequest {
        account: account.to_owned(),
        cash: request.cash,
        positions,
    })
}

fn tw_mock_account_to_unified(account: MockAccount) -> Result<crate::types::MockAccount> {
    let positions = match &account.positions {
        Value::Null => Vec::new(),
        Value::Object(entries) => entries
            .iter()
            .map(|(code, value)| {
                let fields = value.as_object().ok_or_else(|| crate::Error::Decode {
                    body: value.to_string(),
                    source: format!("TW mock position {code} is not an object"),
                })?;
                let quantity = fields
                    .get("quantity")
                    .and_then(Value::as_f64)
                    .ok_or_else(|| crate::Error::Decode {
                        body: value.to_string(),
                        source: format!("TW mock position {code} is missing numeric quantity"),
                    })?;
                let average_cost = match fields.get("avg_price") {
                    None | Some(Value::Null) => None,
                    Some(value) => Some(value.as_f64().ok_or_else(|| crate::Error::Decode {
                        body: value.to_string(),
                        source: format!("TW mock position {code} has non-numeric avg_price"),
                    })?),
                };
                Ok(crate::types::MockPositionInit {
                    code: code.clone(),
                    quantity,
                    available_quantity: None,
                    average_cost,
                })
            })
            .collect::<Result<Vec<_>>>()?,
        value => {
            return Err(crate::Error::Decode {
                body: value.to_string(),
                source: "TW mock account positions is not an object".to_owned(),
            });
        }
    };

    Ok(crate::types::MockAccount {
        account: (!account.account.is_empty()).then_some(account.account),
        cash: account.cash,
        positions,
        active: Some(account.active),
        created_at: (!account.created_at.is_empty()).then_some(account.created_at),
        updated_at: (!account.updated_at.is_empty()).then_some(account.updated_at),
        created_at_ms: None,
        updated_at_ms: None,
    })
}

#[async_trait::async_trait]
impl crate::client::broker::BrokerClient for TwClient {
    fn config(&self) -> &ClientConfig {
        self.config()
    }

    async fn health(&self) -> Result<crate::types::Health> {
        let health = self.health_info().await?;
        Ok(crate::types::Health {
            status: Some(health.status),
            adapter_ready: Some(health.adapter_ready),
            login_status: Some(health.login_status),
            event_queue_size: Some(health.event_queue_size),
            audit_enabled: Some(health.audit_enabled),
            audit_file: health.audit_file,
            version: Some(health.version),
            environment: Some(health.environment),
            panic: Some(serde_json::Value::Bool(health.panic)),
            circuit_breaker_open: Some(health.circuit_breaker_open),
            circuit_breaker: health.circuit_breaker,
            last_failure: health.last_failure,
            last_recovery: health.last_recovery,
            extra: health.extra,
            ..Default::default()
        })
    }

    async fn account(&self) -> Result<crate::types::Account> {
        let balance = self.balance(None).await?;
        Ok(crate::types::Account {
            account: balance.account,
            currency: balance.currency,
            total_balance: balance.total_balance,
            available_balance: balance.available_balance,
            frozen: balance.frozen,
            withdrawable: balance.withdrawable,
            updated_at: balance.updated_at,
            extra: balance.extra,
            ..Default::default()
        })
    }

    async fn positions(&self) -> Result<Vec<crate::types::Position>> {
        self.positions(None).await
    }

    async fn mock_account(&self) -> Result<crate::types::MockAccount> {
        let account = self
            .selected_mock_account
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .clone()
            .ok_or_else(|| {
                crate::Error::InvalidRequest(
                    "TW mock account is not selected; initialize one first".to_owned(),
                )
            })?;
        let account = TwClient::mock_account(self, &account).await?;
        tw_mock_account_to_unified(account)
    }

    async fn mock_account_for(&self, account: &str) -> Result<crate::types::MockAccount> {
        let account = TwClient::mock_account(self, account).await?;
        tw_mock_account_to_unified(account)
    }

    async fn init_mock_account(
        &self,
        request: &crate::types::MockAccountInitRequest,
    ) -> Result<crate::types::MockAccount> {
        let request = unified_to_tw_mock_init(request)?;
        let account = TwClient::init_mock_account(self, &request).await?;
        tw_mock_account_to_unified(account)
    }

    async fn submit_order(
        &self,
        request: &crate::types::OrderRequest,
    ) -> Result<crate::types::OrderStatus> {
        let tw_request = unified_to_tw_request(request)?;
        self.submit_stock_order(&tw_request).await
    }

    async fn cancel_order(
        &self,
        request: &crate::types::CancelOrderRequest,
    ) -> Result<crate::types::OrderStatus> {
        let account = request.account.as_deref().ok_or_else(|| {
            crate::Error::InvalidRequest("TW cancel request is missing account".to_owned())
        })?;
        let order_no = request.order_no.as_deref().ok_or_else(|| {
            crate::Error::InvalidRequest("TW cancel request is missing order_no".to_owned())
        })?;
        let trade_date = request.trade_date.as_deref().ok_or_else(|| {
            crate::Error::InvalidRequest("TW cancel request is missing trade_date".to_owned())
        })?;
        let stk_code = request
            .stk_code
            .as_deref()
            .or(request.symbol.as_deref())
            .ok_or_else(|| {
                crate::Error::InvalidRequest(
                    "TW cancel request is missing stk_code/symbol".to_owned(),
                )
            })?;
        let side = request.side.as_deref().ok_or_else(|| {
            crate::Error::InvalidRequest("TW cancel request is missing side".to_owned())
        })?;
        let tw_request = crate::types::OrderRequest::cancel(
            &request.client_order_id,
            account,
            order_no,
            trade_date,
            stk_code,
            side,
        );
        self.submit_stock_order(&tw_request).await
    }

    async fn get_order(&self, client_order_id: &str) -> Result<crate::types::OrderStatus> {
        let record = self.get_order(client_order_id).await?;
        Ok(record.into())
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

impl From<OrderRecord> for crate::types::OrderStatus {
    fn from(record: OrderRecord) -> Self {
        let symbol = record.stk_code.clone();
        let extra = record.extra;
        let mut status = Self {
            client_order_id: record.client_order_id,
            status: record.status,
            order_no: record.order_no,
            trade_date: record.trade_date,
            account: record.account,
            stk_code: record.stk_code,
            symbol,
            side: record.side,
            price: record.price,
            quantity: record.quantity,
            filled_quantity: record.filled_quantity,
            created_at: record.created_at,
            updated_at: record.updated_at,
            mock: None,
            fill_price: None,
            extra,
            ..Default::default()
        };

        let raw = status.extra.clone();
        promote_mock_execution_fields(&mut status, &raw);
        if let Value::Object(fields) = &mut status.extra {
            fields.remove("mock");
        }
        status
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;
    use wiremock::matchers::{any, body_json, method, path, query_param};
    use wiremock::{Mock, MockServer, ResponseTemplate};

    use super::*;

    fn live_client(server: &MockServer) -> TwClient {
        TwClient::new(TwClient::default().config().clone().base_url(server.uri()))
            .with_live_writes(true)
            .with_live_approval("test-approval")
    }

    #[tokio::test]
    async fn default_base_url_matches_docs() {
        let client = TwClient::default();
        assert_eq!(client.config().base_url, "http://127.0.0.1:8000");
    }

    #[test]
    fn order_record_conversion_promotes_mock_out_of_extra() {
        let record: OrderRecord = serde_json::from_value(json!({
            "client_order_id": "M1",
            "status": "FILLED",
            "mock": true,
            "future_field": 1
        }))
        .unwrap();
        let status: crate::types::OrderStatus = record.into();
        assert_eq!(status.mock, Some(true));
        assert!(status.extra.get("mock").is_none());
        assert_eq!(status.extra["future_field"], 1);
    }

    #[test]
    fn order_record_conversion_promotes_nested_mock_execution_fields() {
        let record: OrderRecord = serde_json::from_value(json!({
            "client_order_id": "M2",
            "status": "FILLED",
            "data": {
                "mock": true,
                "fill_price": 101.0,
                "filled_qty": 10,
                "future_field": "preserved"
            }
        }))
        .unwrap();
        let status: crate::types::OrderStatus = record.into();
        assert_eq!(status.mock, Some(true));
        assert_eq!(status.fill_price, Some(101.0));
        assert_eq!(status.filled_quantity, Some(10.0));
        assert_eq!(status.extra["data"]["future_field"], "preserved");
        assert!(status.extra.get("mock").is_none());
    }

    #[tokio::test]
    async fn health_hits_health_path() {
        let server = MockServer::start().await;
        Mock::given(method("GET"))
            .and(path("/health"))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!({"status":"ok"})))
            .mount(&server)
            .await;

        let client = TwClient::new(TwClient::default().config().clone().base_url(server.uri()));
        let value = client.health().await.unwrap();
        assert_eq!(value["status"], "ok");
    }

    #[tokio::test]
    async fn health_info_parses_typed_health() {
        let server = MockServer::start().await;
        Mock::given(method("GET"))
            .and(path("/health"))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!({
                "status": "ok",
                "adapter_ready": true,
                "login_status": true,
                "panic": false
            })))
            .mount(&server)
            .await;

        let client = TwClient::new(TwClient::default().config().clone().base_url(server.uri()));
        let health = client.health_info().await.unwrap();
        assert_eq!(health.status, "ok");
        assert!(health.adapter_ready);
        assert!(health.login_status);
    }

    #[tokio::test]
    async fn metrics_returns_raw_text() {
        let server = MockServer::start().await;
        Mock::given(method("GET"))
            .and(path("/metrics"))
            .respond_with(ResponseTemplate::new(200).set_body_string("http_requests_total 1\n"))
            .mount(&server)
            .await;

        let client = TwClient::new(TwClient::default().config().clone().base_url(server.uri()));
        assert_eq!(client.metrics().await.unwrap(), "http_requests_total 1\n");
    }

    #[tokio::test]
    async fn login_sends_empty_body_by_default_and_parses_response() {
        let server = MockServer::start().await;
        Mock::given(method("POST"))
            .and(path("/api/v1/session/login"))
            .and(body_json(json!({})))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!({
                "code": 0,
                "message": "ok",
                "data": {
                    "login": {"login_list": []},
                    "account": "S98875005091",
                    "name": "測試",
                    "investor_id": "A123"
                }
            })))
            .mount(&server)
            .await;

        let client = TwClient::new(TwClient::default().config().clone().base_url(server.uri()));
        let resp = client.login(None).await.unwrap();
        assert_eq!(resp.account.as_deref(), Some("S98875005091"));
    }

    #[tokio::test]
    async fn positions_hits_path_with_account_query() {
        let server = MockServer::start().await;
        Mock::given(method("GET"))
            .and(path("/api/v1/positions"))
            .and(query_param("account", "S1"))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!({
                "code": 0,
                "message": "ok",
                "data": [{"account": "S1", "stk_code": "2330", "quantity": 10}]
            })))
            .mount(&server)
            .await;

        let client = TwClient::new(TwClient::default().config().clone().base_url(server.uri()));
        let positions = client.positions(Some("S1")).await.unwrap();
        assert_eq!(positions.len(), 1);
        assert_eq!(positions[0].stk_code.as_deref(), Some("2330"));
    }

    #[tokio::test]
    async fn submit_order_sends_documented_new_body() {
        let server = MockServer::start().await;
        Mock::given(method("POST"))
            .and(path("/api/v1/orders/stock"))
            .and(body_json(json!({
                "client_order_id": "C001",
                "action": "new",
                "account": "S98875005091",
                "stk_code": "2330",
                "side": "B",
                "price": 500.0,
                "quantity": 10,
                "time_in_force": "ROD",
                "price_flag": "LIMIT"
            })))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!({
                "code": 0,
                "message": "ok",
                "data": {"client_order_id": "C001", "status": "SUBMITTED"}
            })))
            .mount(&server)
            .await;

        let client = live_client(&server);
        let request = OrderRequest::new(
            "C001",
            "S98875005091",
            "2330",
            "B",
            500.0,
            10,
            "ROD",
            "LIMIT",
        );
        let status = client.submit_stock_order(&request).await.unwrap();
        assert_eq!(status.status.as_deref(), Some("SUBMITTED"));
    }

    #[tokio::test]
    async fn replace_price_does_not_include_new_quantity() {
        let server = MockServer::start().await;
        Mock::given(method("POST"))
            .and(path("/api/v1/orders/stock"))
            .and(body_json(json!({
                "client_order_id": "C003",
                "action": "replace",
                "account": "S98875005091",
                "order_no": "H00001",
                "stk_code": "2330",
                "side": "B",
                "new_price": 510.0
            })))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!({
                "code": 0,
                "message": "ok",
                "data": {"client_order_id": "C003", "status": "ACCEPTED"}
            })))
            .mount(&server)
            .await;

        let client = live_client(&server);
        let status = client
            .replace_price("C003", "S98875005091", "H00001", "2330", "B", 510.0)
            .await
            .unwrap();
        assert_eq!(status.status.as_deref(), Some("ACCEPTED"));
    }

    #[tokio::test]
    async fn api_error_envelope_is_mapped() {
        let server = MockServer::start().await;
        Mock::given(method("GET"))
            .and(path("/api/v1/orders/C001"))
            .respond_with(ResponseTemplate::new(404).set_body_json(json!({
                "detail": {
                    "code": "ORDER_NOT_FOUND",
                    "message": "missing",
                    "detail": {}
                }
            })))
            .mount(&server)
            .await;

        let client = TwClient::new(TwClient::default().config().clone().base_url(server.uri()));
        let err = client.get_order("C001").await.unwrap_err();
        assert!(matches!(err, crate::error::Error::Api { .. }));
    }

    #[tokio::test]
    async fn logout_panic_and_resume_accept_missing_data() {
        let server = MockServer::start().await;
        for (http_method, endpoint_path) in [
            ("POST", "/api/v1/session/logout"),
            ("POST", "/api/v1/control/panic"),
            ("POST", "/api/v1/control/resume"),
        ] {
            Mock::given(method(http_method))
                .and(path(endpoint_path))
                .respond_with(ResponseTemplate::new(200).set_body_json(json!({
                    "code": 0,
                    "message": "ok"
                })))
                .mount(&server)
                .await;
        }

        let client = TwClient::new(TwClient::default().config().clone().base_url(server.uri()));
        client.logout().await.unwrap();
        client.panic().await.unwrap();
        client.resume().await.unwrap();
    }

    #[tokio::test]
    async fn session_and_account_query_methods_hit_expected_paths() {
        let server = MockServer::start().await;
        Mock::given(method("GET"))
            .and(path("/api/v1/session/status"))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!({
                "code": 0, "message": "ok",
                "data": {"logged_in": true, "account": "S1"}
            })))
            .mount(&server)
            .await;
        Mock::given(method("GET"))
            .and(path("/api/v1/account/balance"))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!({
                "code": 0, "message": "ok",
                "data": {"account": "S1", "total_balance": 100.0}
            })))
            .mount(&server)
            .await;
        Mock::given(method("GET"))
            .and(path("/api/v1/account/settlement"))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!({
                "code": 0, "message": "ok",
                "data": [{"account": "S1", "amount": 50.0}]
            })))
            .mount(&server)
            .await;
        Mock::given(method("GET"))
            .and(path("/api/v1/pnl/unrealized"))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!({
                "code": 0, "message": "ok",
                "data": [{"stk_code": "2330", "pnl": 1.0}]
            })))
            .mount(&server)
            .await;
        Mock::given(method("GET"))
            .and(path("/api/v1/pnl/realized"))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!({
                "code": 0, "message": "ok",
                "data": [{"stk_code": "2330", "realized_pnl": 2.0}]
            })))
            .mount(&server)
            .await;
        Mock::given(method("GET"))
            .and(path("/api/v1/pnl/reversal"))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!({
                "code": 0, "message": "ok",
                "data": [{"stk_code": "2330", "amount": 3.0}]
            })))
            .mount(&server)
            .await;
        Mock::given(method("GET"))
            .and(path("/api/v1/reports/real"))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!({
                "code": 0, "message": "ok",
                "data": [{"order_no": "H1"}]
            })))
            .mount(&server)
            .await;
        Mock::given(method("GET"))
            .and(path("/api/v1/reports/real-merge"))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!({
                "code": 0, "message": "ok",
                "data": [{"order_no": "H1"}]
            })))
            .mount(&server)
            .await;
        Mock::given(method("GET"))
            .and(path("/api/v1/reports/order-trade"))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!({
                "code": 0, "message": "ok",
                "data": [{"order_no": "H1", "status": "FILLED"}]
            })))
            .mount(&server)
            .await;

        let client = TwClient::new(TwClient::default().config().clone().base_url(server.uri()));
        let session = client.session_status().await.unwrap();
        assert!(session.logged_in);
        assert_eq!(
            client.balance(None).await.unwrap().total_balance,
            Some(100.0)
        );
        assert_eq!(client.settlement(None).await.unwrap().len(), 1);
        assert_eq!(client.pnl_unrealized(None).await.unwrap().len(), 1);
        assert_eq!(
            client.pnl_realized(None, None, None).await.unwrap().len(),
            1
        );
        assert_eq!(client.pnl_reversal(None).await.unwrap().len(), 1);
        assert_eq!(client.reports_real(None).await.unwrap().len(), 1);
        assert_eq!(client.reports_real_merge(None).await.unwrap().len(), 1);
        assert_eq!(
            client.reports_order_trade(None, None).await.unwrap().len(),
            1
        );
    }

    #[tokio::test]
    async fn quote_subscribe_unsubscribe_and_queries_work() {
        let server = MockServer::start().await;
        let sub = QuoteSubscription {
            r#type: QuoteType::FiveTick,
            symbols: vec!["2330".to_owned()],
            account: Some("S1".to_owned()),
            market_type: Some("TWSE".to_owned()),
            index_flag: Some(7),
        };

        Mock::given(method("POST"))
            .and(path("/api/v1/quotes/subscribe"))
            .and(body_json(serde_json::to_value(&sub).unwrap()))
            .respond_with(
                ResponseTemplate::new(200).set_body_json(json!({"code": 0, "message": "ok"})),
            )
            .mount(&server)
            .await;
        Mock::given(method("POST"))
            .and(path("/api/v1/quotes/unsubscribe"))
            .respond_with(
                ResponseTemplate::new(200).set_body_json(json!({"code": 0, "message": "ok"})),
            )
            .mount(&server)
            .await;
        Mock::given(method("GET"))
            .and(path("/api/v1/quotes/subscribed"))
            .and(query_param("source", "both"))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!({
                "code": 0, "message": "ok",
                "data": [{"type": "five_tick", "symbols": ["2330"]}]
            })))
            .mount(&server)
            .await;
        Mock::given(method("GET"))
            .and(path("/api/v1/quotes/snapshot"))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!({
                "code": 0, "message": "ok",
                "data": {"stk_code": "2330", "last_price": 500.0}
            })))
            .mount(&server)
            .await;
        Mock::given(method("GET"))
            .and(path("/api/v1/quotes/ticks"))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!({
                "code": 0, "message": "ok",
                "data": [{"time": "09:00", "price": 500.0}]
            })))
            .mount(&server)
            .await;
        Mock::given(method("GET"))
            .and(path("/api/v1/quotes/classify-price"))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!({
                "code": 0, "message": "ok",
                "data": [{"price": 500.0, "volume": 10}]
            })))
            .mount(&server)
            .await;
        Mock::given(method("GET"))
            .and(path("/api/v1/quotes/kline"))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!({
                "code": 0, "message": "ok",
                "data": [{"date": "2026/01/01", "close": 500.0}]
            })))
            .mount(&server)
            .await;
        Mock::given(method("GET"))
            .and(path("/api/v1/stocks/info"))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!({
                "code": 0, "message": "ok",
                "data": {"stk_code": "2330", "name": "台積電"}
            })))
            .mount(&server)
            .await;

        let client = TwClient::new(TwClient::default().config().clone().base_url(server.uri()));
        client.subscribe_quotes(&sub).await.unwrap();
        client.unsubscribe_quotes(&sub).await.unwrap();
        assert_eq!(
            client
                .subscribed_quotes(SubscribedSource::Both)
                .await
                .unwrap()
                .len(),
            1
        );
        assert_eq!(
            client
                .quote_snapshot("2330", Some("TWSE"))
                .await
                .unwrap()
                .stk_code
                .as_deref(),
            Some("2330")
        );
        assert_eq!(
            client
                .quote_ticks("2330", Some("TWSE"), Some(20))
                .await
                .unwrap()
                .len(),
            1
        );
        assert_eq!(
            client
                .quote_classify_price("2330", Some("TWSE"))
                .await
                .unwrap()
                .len(),
            1
        );
        assert_eq!(
            client
                .quote_kline("2330", Some("2026/01/01"), Some("2026/01/31"))
                .await
                .unwrap()
                .len(),
            1
        );
        assert_eq!(
            client
                .stock_info("2330", Some("TWSE"))
                .await
                .unwrap()
                .name
                .as_deref(),
            Some("台積電")
        );
    }

    #[tokio::test]
    async fn cancel_replace_quantity_list_and_get_order_work() {
        let server = MockServer::start().await;
        Mock::given(method("POST"))
            .and(path("/api/v1/orders/stock"))
            .and(body_json(json!({
                "client_order_id": "C002",
                "action": "cancel",
                "account": "S1",
                "order_no": "H1",
                "trade_date": "2026/08/28",
                "stk_code": "2330",
                "side": "B"
            })))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!({
                "code": 0, "message": "ok",
                "data": {"client_order_id": "C002", "status": "CANCELLED"}
            })))
            .mount(&server)
            .await;
        Mock::given(method("POST"))
            .and(path("/api/v1/orders/stock"))
            .and(body_json(json!({
                "client_order_id": "C004",
                "action": "replace",
                "account": "S1",
                "order_no": "H1",
                "stk_code": "2330",
                "side": "B",
                "new_quantity": 20
            })))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!({
                "code": 0, "message": "ok",
                "data": {"client_order_id": "C004", "status": "ACCEPTED"}
            })))
            .mount(&server)
            .await;
        Mock::given(method("GET"))
            .and(path("/api/v1/orders"))
            .and(query_param("status", "ACCEPTED"))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!({
                "code": 0, "message": "ok",
                "data": [{"client_order_id": "C1", "status": "ACCEPTED"}]
            })))
            .mount(&server)
            .await;
        Mock::given(method("GET"))
            .and(path("/api/v1/orders/C1"))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!({
                "code": 0, "message": "ok",
                "data": {"client_order_id": "C1", "status": "ACCEPTED"}
            })))
            .mount(&server)
            .await;

        let client = live_client(&server);
        assert_eq!(
            client
                .cancel_order("C002", "S1", "H1", "2026/08/28", "2330", "B")
                .await
                .unwrap()
                .status
                .as_deref(),
            Some("CANCELLED")
        );
        assert_eq!(
            client
                .replace_quantity("C004", "S1", "H1", "2330", "B", 20)
                .await
                .unwrap()
                .status
                .as_deref(),
            Some("ACCEPTED")
        );
        assert_eq!(
            client
                .list_orders(None, Some("ACCEPTED"))
                .await
                .unwrap()
                .len(),
            1
        );
        assert_eq!(
            client
                .get_order("C1")
                .await
                .unwrap()
                .client_order_id
                .as_deref(),
            Some("C1")
        );
    }

    #[tokio::test]
    async fn get_order_url_encodes_special_client_order_id() {
        let server = MockServer::start().await;
        Mock::given(method("GET"))
            .and(path("/api/v1/orders/a%2Fb%3Fc"))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!({
                "code": 0,
                "message": "ok",
                "data": {"client_order_id": "a/b?c", "status": "FILLED"}
            })))
            .mount(&server)
            .await;

        let client = TwClient::new(TwClient::default().config().clone().base_url(server.uri()));
        let order = client.get_order("a/b?c").await.unwrap();
        assert_eq!(order.client_order_id.as_deref(), Some("a/b?c"));
    }

    #[tokio::test]
    async fn recovery_endpoints_work() {
        let server = MockServer::start().await;
        Mock::given(method("GET"))
            .and(path("/api/v1/recovery/unresolved"))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!({
                "code": 0, "message": "ok",
                "data": [{"client_order_id": "C1", "source": "stock_orders"}]
            })))
            .mount(&server)
            .await;
        Mock::given(method("POST"))
            .and(path("/api/v1/recovery/C1/resolve"))
            .and(body_json(json!({
                "status": "FILLED",
                "source": "stock_orders",
                "note": "ok"
            })))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!({
                "code": 0, "message": "ok",
                "data": {"client_order_id": "C1", "status": "FILLED"}
            })))
            .mount(&server)
            .await;

        let client = TwClient::new(TwClient::default().config().clone().base_url(server.uri()));
        assert_eq!(client.recovery_unresolved().await.unwrap().len(), 1);
        let req = RecoveryResolveRequest::new("FILLED")
            .source("stock_orders")
            .note("ok");
        let item = client.recovery_resolve("C1", &req).await.unwrap();
        assert_eq!(item.status.as_deref(), Some("FILLED"));
    }

    #[tokio::test]
    async fn nonzero_tw_code_with_http_200_maps_to_api_error() {
        let server = MockServer::start().await;
        Mock::given(method("GET"))
            .and(path("/api/v1/positions"))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!({
                "code": 123,
                "message": "bad",
                "data": null
            })))
            .mount(&server)
            .await;

        let client = TwClient::new(TwClient::default().config().clone().base_url(server.uri()));
        let err = client.positions(None).await.unwrap_err();
        assert!(matches!(err, crate::error::Error::Api { code, .. } if code == "123"));
    }

    #[tokio::test]
    async fn main_flow_login_positions_submit_get_cancel_logout() {
        let server = MockServer::start().await;

        Mock::given(method("POST"))
            .and(path("/api/v1/session/login"))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!({
                "code": 0,
                "message": "ok",
                "data": {
                    "login": {"login_list": []},
                    "account": "S1",
                    "name": "測試",
                    "investor_id": "A1"
                }
            })))
            .mount(&server)
            .await;
        Mock::given(method("GET"))
            .and(path("/api/v1/positions"))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!({
                "code": 0,
                "message": "ok",
                "data": [{"stk_code": "2330", "quantity": 10}]
            })))
            .mount(&server)
            .await;
        Mock::given(method("POST"))
            .and(path("/api/v1/orders/stock"))
            .and(body_json(json!({
                "client_order_id": "C001",
                "action": "new",
                "account": "S1",
                "stk_code": "2330",
                "side": "B",
                "price": 500.0,
                "quantity": 10,
                "time_in_force": "ROD",
                "price_flag": "LIMIT"
            })))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!({
                "code": 0,
                "message": "ok",
                "data": {"client_order_id": "C001", "status": "ACCEPTED"}
            })))
            .mount(&server)
            .await;
        Mock::given(method("GET"))
            .and(path("/api/v1/orders/C001"))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!({
                "code": 0,
                "message": "ok",
                "data": {"client_order_id": "C001", "status": "ACCEPTED"}
            })))
            .mount(&server)
            .await;
        Mock::given(method("POST"))
            .and(path("/api/v1/orders/stock"))
            .and(body_json(json!({
                "client_order_id": "C001",
                "action": "cancel",
                "account": "S1",
                "order_no": "H00001",
                "trade_date": "2026/08/28",
                "stk_code": "2330",
                "side": "B"
            })))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!({
                "code": 0,
                "message": "ok",
                "data": {"client_order_id": "C001", "status": "CANCELLED"}
            })))
            .mount(&server)
            .await;
        Mock::given(method("POST"))
            .and(path("/api/v1/session/logout"))
            .respond_with(
                ResponseTemplate::new(200).set_body_json(json!({"code": 0, "message": "ok"})),
            )
            .mount(&server)
            .await;

        let client = live_client(&server);
        let login = client.login(None).await.unwrap();
        assert_eq!(login.account.as_deref(), Some("S1"));
        assert_eq!(client.positions(None).await.unwrap().len(), 1);

        let order = OrderRequest::new("C001", "S1", "2330", "B", 500.0, 10, "ROD", "LIMIT");
        let submitted = client.submit_stock_order(&order).await.unwrap();
        assert_eq!(submitted.status.as_deref(), Some("ACCEPTED"));
        assert_eq!(
            client
                .get_order("C001")
                .await
                .unwrap()
                .client_order_id
                .as_deref(),
            Some("C001")
        );

        let cancelled = client
            .cancel_order("C001", "S1", "H00001", "2026/08/28", "2330", "B")
            .await
            .unwrap();
        assert_eq!(cancelled.status.as_deref(), Some("CANCELLED"));
        client.logout().await.unwrap();
    }

    #[tokio::test]
    async fn every_tw_http_method_maps_tw_error_envelope() {
        let server = MockServer::start().await;
        Mock::given(any())
            .respond_with(ResponseTemplate::new(404).set_body_json(json!({
                "detail": {
                    "code": "TW_ERROR",
                    "message": "boom",
                    "detail": {}
                }
            })))
            .mount(&server)
            .await;

        let client = live_client(&server);
        let sub = QuoteSubscription::new(QuoteType::FiveTick, vec!["2330".to_owned()]);
        let order = OrderRequest::new("C1", "S1", "2330", "B", 500.0, 10, "ROD", "LIMIT");

        assert!(client.login(None).await.is_err());
        assert!(client.logout().await.is_err());
        assert!(client.session_status().await.is_err());
        assert!(client.positions(None).await.is_err());
        assert!(client.balance(None).await.is_err());
        assert!(client.settlement(None).await.is_err());
        assert!(client.pnl_unrealized(None).await.is_err());
        assert!(client.pnl_realized(None, None, None).await.is_err());
        assert!(client.pnl_reversal(None).await.is_err());
        assert!(client.reports_real(None).await.is_err());
        assert!(client.reports_real_merge(None).await.is_err());
        assert!(client.reports_order_trade(None, None).await.is_err());
        assert!(client.subscribe_quotes(&sub).await.is_err());
        assert!(client.unsubscribe_quotes(&sub).await.is_err());
        assert!(
            client
                .subscribed_quotes(SubscribedSource::Both)
                .await
                .is_err()
        );
        assert!(client.quote_snapshot("2330", None).await.is_err());
        assert!(client.quote_ticks("2330", None, None).await.is_err());
        assert!(client.quote_classify_price("2330", None).await.is_err());
        assert!(client.quote_kline("2330", None, None).await.is_err());
        assert!(client.stock_info("2330", None).await.is_err());
        assert!(client.submit_stock_order(&order).await.is_err());
        assert!(
            client
                .cancel_order("C1", "S1", "H1", "2026/08/28", "2330", "B")
                .await
                .is_err()
        );
        assert!(
            client
                .replace_price("C1", "S1", "H1", "2330", "B", 510.0)
                .await
                .is_err()
        );
        assert!(
            client
                .replace_quantity("C1", "S1", "H1", "2330", "B", 20)
                .await
                .is_err()
        );
        assert!(client.list_orders(None, None).await.is_err());
        assert!(client.get_order("C1").await.is_err());
        assert!(client.panic().await.is_err());
        assert!(client.resume().await.is_err());
        assert!(client.recovery_unresolved().await.is_err());
        assert!(
            client
                .recovery_resolve("C1", &RecoveryResolveRequest::new("FILLED"))
                .await
                .is_err()
        );
    }

    #[tokio::test]
    async fn submit_stock_order_with_mock_sends_the_flag() {
        let server = MockServer::start().await;
        Mock::given(method("POST"))
            .and(path("/api/v1/orders/stock"))
            .and(body_json(json!({
                "client_order_id": "C001",
                "action": "new",
                "account": "MOCK-TEST",
                "stk_code": "2330",
                "side": "B",
                "price": 500.0,
                "quantity": 10,
                "time_in_force": "ROD",
                "price_flag": "LIMIT",
                "mock": true
            })))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!({
                "code": 0, "message": "ok",
                "data": {"client_order_id": "C001", "status": "FILLED"}
            })))
            .mount(&server)
            .await;

        let client = TwClient::new(TwClient::default().config().clone().base_url(server.uri()));
        let request =
            OrderRequest::new("C001", "MOCK-TEST", "2330", "B", 500.0, 10, "ROD", "LIMIT")
                .with_mock(true);
        let status = client.submit_stock_order(&request).await.unwrap();
        assert_eq!(status.status.as_deref(), Some("FILLED"));
    }

    #[tokio::test]
    async fn submit_stock_order_with_ap_code_sends_semantic_value() {
        let server = MockServer::start().await;
        Mock::given(method("POST"))
            .and(path("/api/v1/orders/stock"))
            .and(body_json(json!({
                "client_order_id": "C-ODD",
                "action": "new",
                "account": "S1",
                "stk_code": "2330",
                "side": "B",
                "price": 500.0,
                "quantity": 1,
                "time_in_force": "ROD",
                "price_flag": "LIMIT",
                "ap_code": "ODD_LOT"
            })))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!({
                "code": 0, "message": "ok",
                "data": {"client_order_id": "C-ODD", "status": "SUBMITTED"}
            })))
            .mount(&server)
            .await;

        let client = live_client(&server);
        let request = OrderRequest::new("C-ODD", "S1", "2330", "B", 500.0, 1, "ROD", "LIMIT")
            .with_ap_code(ApCode::OddLot);
        let status = client.submit_stock_order(&request).await.unwrap();
        assert_eq!(status.status.as_deref(), Some("SUBMITTED"));
    }

    #[tokio::test]
    async fn submit_stock_order_with_after_hours_ap_code_sends_semantic_value() {
        // The server keeps `AFTER_HOURS` as legacy SDK number 7
        // (`engine/state.py::_AP_CODE_VALUES`); the client always sends the
        // semantic string, so the whole enum has to be exercised, not just the
        // odd-lot member.
        let server = MockServer::start().await;
        Mock::given(method("POST"))
            .and(path("/api/v1/orders/stock"))
            .and(body_json(json!({
                "client_order_id": "C-AH",
                "action": "new",
                "account": "S1",
                "stk_code": "2330",
                "side": "S",
                "price": 500.0,
                "quantity": 1,
                "time_in_force": "ROD",
                "price_flag": "LIMIT",
                "ap_code": "AFTER_HOURS"
            })))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!({
                "code": 0, "message": "ok",
                "data": {"client_order_id": "C-AH", "status": "SUBMITTED"}
            })))
            .mount(&server)
            .await;

        let client = live_client(&server);
        let request = OrderRequest::new("C-AH", "S1", "2330", "S", 500.0, 1, "ROD", "LIMIT")
            .with_ap_code(ApCode::AfterHours);
        let status = client.submit_stock_order(&request).await.unwrap();
        assert_eq!(status.status.as_deref(), Some("SUBMITTED"));
    }

    #[tokio::test]
    async fn submit_stock_order_promotes_nested_mock_execution_fields() {
        let server = MockServer::start().await;
        Mock::given(method("POST"))
            .and(path("/api/v1/orders/stock"))
            .and(body_json(json!({
                "client_order_id": "M1",
                "action": "new",
                "account": "MOCK-TEST",
                "stk_code": "2330",
                "side": "B",
                "price": 100.0,
                "quantity": 10,
                "time_in_force": "ROD",
                "price_flag": "LIMIT",
                "mock": true
            })))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!({
                "code": 0,
                "message": "ok",
                "data": {
                    "client_order_id": "M1",
                    "status": "FILLED",
                    "data": {
                        "mock": true,
                        "fill_price": 101.0,
                        "filled_qty": 10
                    }
                }
            })))
            .mount(&server)
            .await;

        let client = TwClient::new(TwClient::default().config().clone().base_url(server.uri()));
        let request = OrderRequest::new("M1", "MOCK-TEST", "2330", "B", 100.0, 10, "ROD", "LIMIT")
            .with_mock(true);
        let status = client.submit_stock_order(&request).await.unwrap();
        assert_eq!(status.mock, Some(true));
        assert_eq!(status.fill_price, Some(101.0));
        assert_eq!(status.filled_quantity, Some(10.0));
    }

    #[tokio::test]
    async fn init_mock_account_posts_documented_body_and_parses_account() {
        let server = MockServer::start().await;
        Mock::given(method("POST"))
            .and(path("/api/v1/mock/accounts/init"))
            .and(body_json(json!({
                "account": "MOCK-TEST",
                "cash": 100000.0,
                "positions": [{"stk_code": "2330", "quantity": 1000, "avg_price": 99.5}]
            })))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!({
                "code": 0, "message": "ok",
                "data": {
                    "account": "MOCK-TEST",
                    "cash": 100000.0,
                    "positions": {"2330": {"quantity": 1000, "avg_price": 99.5}},
                    "active": true,
                    "created_at": "2026-09-12T04:31:38.040000+00:00",
                    "updated_at": "2026-09-12T04:31:38.040000+00:00"
                }
            })))
            .mount(&server)
            .await;

        let client = TwClient::new(TwClient::default().config().clone().base_url(server.uri()));
        let request = MockAccountInitRequest {
            account: "MOCK-TEST".to_owned(),
            cash: 100000.0,
            positions: vec![MockPositionInit {
                stk_code: "2330".to_owned(),
                quantity: 1000,
                avg_price: Some(99.5),
            }],
        };
        let account = client.init_mock_account(&request).await.unwrap();
        assert_eq!(account.account, "MOCK-TEST");
        assert_eq!(account.cash, 100000.0);
        assert!(account.active);
        assert_eq!(account.positions["2330"]["quantity"], 1000);
    }

    #[tokio::test]
    async fn mock_account_gets_the_encoded_path_and_parses() {
        let server = MockServer::start().await;
        Mock::given(method("GET"))
            .and(path("/api/v1/mock/accounts/MOCK%2DTEST"))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!({
                "code": 0, "message": "ok",
                "data": {
                    "account": "MOCK-TEST",
                    "cash": 90000.0,
                    "positions": {},
                    "active": true,
                    "created_at": "2026-09-12T04:31:38.040000+00:00",
                    "updated_at": "2026-09-12T05:00:00.000000+00:00"
                }
            })))
            .mount(&server)
            .await;

        let client = TwClient::new(TwClient::default().config().clone().base_url(server.uri()));
        let account = client.mock_account("MOCK-TEST").await.unwrap();
        assert_eq!(account.cash, 90000.0);

        // The account segment is percent-encoded like every other path
        // segment; `_`, `.` and `-` are all in the allowed namespace but are
        // still encoded.
        let server = MockServer::start().await;
        Mock::given(method("GET"))
            .and(path("/api/v1/mock/accounts/MOCK%2DA%2EB%5FC"))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!({
                "code": 0, "message": "ok",
                "data": {"account": "MOCK-A.B_C", "cash": 1.0, "active": true}
            })))
            .mount(&server)
            .await;
        let client = TwClient::new(TwClient::default().config().clone().base_url(server.uri()));
        assert_eq!(
            client.mock_account("MOCK-A.B_C").await.unwrap().account,
            "MOCK-A.B_C"
        );
    }

    #[tokio::test]
    async fn deactivate_mock_account_sends_delete_and_parses() {
        let server = MockServer::start().await;
        Mock::given(method("DELETE"))
            .and(path("/api/v1/mock/accounts/MOCK%2DTEST"))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!({
                "code": 0, "message": "ok",
                "data": {
                    "account": "MOCK-TEST",
                    "cash": 90000.0,
                    "positions": {},
                    "active": false,
                    "created_at": "2026-09-12T04:31:38.040000+00:00",
                    "updated_at": "2026-09-12T05:00:00.000000+00:00"
                }
            })))
            .mount(&server)
            .await;

        let client = TwClient::new(TwClient::default().config().clone().base_url(server.uri()));
        let account = client.deactivate_mock_account("MOCK-TEST").await.unwrap();
        assert!(!account.active);
        assert_eq!(account.account, "MOCK-TEST");
    }

    #[test]
    fn unified_mock_init_rejects_floating_point_i64_overflow_boundary() {
        let valid = crate::types::MockAccountInitRequest {
            account: Some("MOCK-TEST".to_owned()),
            cash: 1.0,
            positions: vec![crate::types::MockPositionInit {
                code: "2330".to_owned(),
                quantity: 2_f64.powi(62),
                available_quantity: None,
                average_cost: None,
            }],
            reset: None,
        };
        assert!(unified_to_tw_mock_init(&valid).is_ok());

        // `i64::MAX as f64` rounds to 2^63, so comparing against that cast
        // accepts a value which cannot be represented by an i64.
        let rounded_i64_max = i64::MAX as f64;
        assert_eq!(rounded_i64_max, 2_f64.powi(63));
        let overflow = crate::types::MockAccountInitRequest {
            account: Some("MOCK-TEST".to_owned()),
            cash: 1.0,
            positions: vec![crate::types::MockPositionInit {
                code: "2330".to_owned(),
                quantity: rounded_i64_max,
                available_quantity: None,
                average_cost: None,
            }],
            reset: None,
        };
        assert!(unified_to_tw_mock_init(&overflow).is_err());
    }

    #[test]
    fn mock_account_validator_matches_server_length_bounds() {
        assert!(validate_mock_account("MOCK-A").is_ok());
        let max = format!("MOCK-{}", "A".repeat(59));
        assert_eq!(max.len(), 64);
        assert!(validate_mock_account(&max).is_ok());

        let too_long = format!("MOCK-{}", "A".repeat(60));
        assert_eq!(too_long.len(), 65);
        assert!(validate_mock_account(&too_long).is_err());
        assert!(validate_mock_account("MOCK-").is_err());
    }

    #[tokio::test]
    async fn mock_account_methods_reject_a_non_mock_namespace_without_sending() {
        let server = MockServer::start().await;
        let client = TwClient::new(TwClient::default().config().clone().base_url(server.uri()));

        let request = MockAccountInitRequest {
            account: "S98875005091".to_owned(),
            cash: 1.0,
            positions: Vec::new(),
        };
        let errors = [
            client.init_mock_account(&request).await.unwrap_err(),
            client.mock_account("S98875005091").await.unwrap_err(),
            client
                .deactivate_mock_account("S98875005091")
                .await
                .unwrap_err(),
        ];
        for err in errors {
            match err {
                crate::Error::InvalidRequest(message) => {
                    assert!(message.contains("MOCK-"), "unexpected message: {message}");
                }
                other => panic!("expected InvalidRequest, got {other:?}"),
            }
        }
        assert!(
            server.received_requests().await.unwrap().is_empty(),
            "invalid names must never reach the server"
        );
    }

    #[tokio::test]
    async fn unified_mock_account_requires_a_successful_init_first() {
        use crate::client::broker::BrokerClient;

        let server = MockServer::start().await;
        let client = TwClient::new(TwClient::default().config().clone().base_url(server.uri()));
        match BrokerClient::mock_account(&client).await.unwrap_err() {
            crate::Error::InvalidRequest(message) => {
                assert_eq!(
                    message,
                    "TW mock account is not selected; initialize one first"
                );
            }
            other => panic!("expected InvalidRequest, got {other:?}"),
        }
        assert!(server.received_requests().await.unwrap().is_empty());
    }

    #[test]
    fn unified_mock_init_rejects_unrepresentable_tw_fields() {
        let missing_account = crate::types::MockAccountInitRequest {
            cash: 1.0,
            ..Default::default()
        };
        assert!(unified_to_tw_mock_init(&missing_account).is_err());

        let reset = crate::types::MockAccountInitRequest {
            account: Some("MOCK-TEST".to_owned()),
            cash: 1.0,
            reset: Some(true),
            ..Default::default()
        };
        assert!(unified_to_tw_mock_init(&reset).is_err());

        for (quantity, available) in [(1.5, None), (2.0, Some(1.0)), (2.0, Some(f64::NAN))] {
            let request = crate::types::MockAccountInitRequest {
                account: Some("MOCK-TEST".to_owned()),
                cash: 1.0,
                positions: vec![crate::types::MockPositionInit {
                    code: "2330".to_owned(),
                    quantity,
                    available_quantity: available,
                    average_cost: None,
                }],
                reset: None,
            };
            assert!(unified_to_tw_mock_init(&request).is_err());
        }
    }

    #[tokio::test]
    async fn mock_account_methods_map_tw_error_envelopes() {
        let server = MockServer::start().await;
        Mock::given(method("GET"))
            .and(path("/api/v1/mock/accounts/MOCK%2DTEST"))
            .respond_with(ResponseTemplate::new(404).set_body_json(json!({
                "detail": {
                    "code": "MOCK_ACCOUNT_NOT_FOUND",
                    "message": "mock account not found",
                    "detail": {"account": "MOCK-TEST"}
                }
            })))
            .mount(&server)
            .await;
        let client = TwClient::new(TwClient::default().config().clone().base_url(server.uri()));
        match client.mock_account("MOCK-TEST").await.unwrap_err() {
            crate::Error::Api { code, .. } => assert_eq!(code, "MOCK_ACCOUNT_NOT_FOUND"),
            other => panic!("expected Api error, got {other:?}"),
        }

        let server = MockServer::start().await;
        Mock::given(method("POST"))
            .and(path("/api/v1/mock/accounts/init"))
            .respond_with(ResponseTemplate::new(400).set_body_json(json!({
                "detail": {
                    "code": "INVALID_MOCK_VALUE",
                    "message": "cash must be finite and non-negative",
                    "detail": {}
                }
            })))
            .mount(&server)
            .await;
        let client = TwClient::new(TwClient::default().config().clone().base_url(server.uri()));
        let request = MockAccountInitRequest {
            account: "MOCK-TEST".to_owned(),
            cash: -1.0,
            positions: Vec::new(),
        };
        match client.init_mock_account(&request).await.unwrap_err() {
            crate::Error::Api { code, .. } => assert_eq!(code, "INVALID_MOCK_VALUE"),
            other => panic!("expected Api error, got {other:?}"),
        }

        let server = MockServer::start().await;
        Mock::given(method("DELETE"))
            .and(path("/api/v1/mock/accounts/MOCK%2DTEST"))
            .respond_with(ResponseTemplate::new(404).set_body_json(json!({
                "detail": {
                    "code": "MOCK_ACCOUNT_NOT_FOUND",
                    "message": "mock account not found: MOCK-TEST",
                    "detail": {}
                }
            })))
            .mount(&server)
            .await;
        let client = TwClient::new(TwClient::default().config().clone().base_url(server.uri()));
        match client
            .deactivate_mock_account("MOCK-TEST")
            .await
            .unwrap_err()
        {
            crate::Error::Api { code, .. } => assert_eq!(code, "MOCK_ACCOUNT_NOT_FOUND"),
            other => panic!("expected Api error, got {other:?}"),
        }
    }
}
