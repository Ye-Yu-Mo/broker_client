//! A-share (同花顺) server client.

use serde::Serialize;
use serde::de::DeserializeOwned;
use serde_json::Value;

use crate::config::{ClientConfig, encode_path_segment};
use crate::error::Result;
use crate::http::HttpClient;

pub mod types;

#[cfg(feature = "ws")]
pub mod ws;

pub use types::*;

/// Client for the A-share server.
///
/// The default base URL is `http://127.0.0.1:8787`.
#[derive(Debug, Clone)]
pub struct AClient {
    http: HttpClient,
}

impl AClient {
    /// Creates a client from a shared configuration.
    pub fn new(config: ClientConfig) -> Self {
        Self {
            http: HttpClient::new(config),
        }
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

    /// Calls `GET /v1/orders/{client_order_id}`.
    pub async fn get_order(&self, client_order_id: &str) -> Result<Cached<Order>> {
        let path = format!("/v1/orders/{}", encode_path_segment(client_order_id));
        self.a_get(&path).await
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
    pub async fn submit_order(&self, request: &OrderRequest) -> Result<Order> {
        if request.mock && request.dry_run {
            return Err(crate::Error::InvalidRequest(
                "mock 与 dry_run 不能同时启用".to_owned(),
            ));
        }
        self.a_post("/v1/orders", request).await
    }

    /// Calls `POST /v1/orders/{client_order_id}/cancel`.
    ///
    /// `reason` is optional.
    pub async fn cancel_order(&self, client_order_id: &str, reason: Option<&str>) -> Result<Order> {
        let path = format!("/v1/orders/{}/cancel", encode_path_segment(client_order_id));
        let body = CancelRequest {
            reason: reason.map(str::to_owned),
        };
        self.a_post(&path, &body).await
    }

    /// Calls `POST /v1/orders/{client_order_id}/replace`.
    ///
    /// The request must set at least one of `new_price` / `new_quantity`.
    pub async fn replace_order(
        &self,
        client_order_id: &str,
        request: &ReplaceRequest,
    ) -> Result<Order> {
        request.validate()?;
        let path = format!(
            "/v1/orders/{}/replace",
            encode_path_segment(client_order_id)
        );
        self.a_post(&path, request).await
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

        let order = client(&server)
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
            let order = client(&server).submit_order(&request).await.unwrap();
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

        let a = client(&server);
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
        let result = client(&server)
            .replace_order("C001", &request)
            .await
            .unwrap();
        assert_eq!(result.status.as_deref(), Some("REPLACED"));

        let invalid = ReplaceRequest::builder("12345", false);
        assert!(
            client(&server)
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

        let a = client(&server);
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
