//! Strongly-typed models for the TW server API.
//!
//! The TW API contains many nested, undocumented fields. Types in this module
//! use `#[serde(default)]` liberally and keep unknown fields in `extra` so a
//! server addition never breaks decoding.

use serde::{Deserialize, Deserializer, Serialize};
use serde_json::Value;

/// A request body for `POST /api/v1/session/login`.
#[derive(Clone, Default, PartialEq, Serialize)]
pub struct LoginRequest {
    /// Optional account; omitted means server-default account.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub account: Option<String>,
    /// Optional account password.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub password: Option<String>,
    /// Optional PFX certificate path.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pfx_path: Option<String>,
    /// Optional PFX certificate password.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pfx_pass: Option<String>,
}

impl std::fmt::Debug for LoginRequest {
    /// Hand-written so secrets are never printed: `password` and `pfx_pass`
    /// render as `Some("***")` (or `None`). Serialization is unaffected.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("LoginRequest")
            .field("account", &self.account)
            .field("password", &self.password.as_ref().map(|_| "***"))
            .field("pfx_path", &self.pfx_path)
            .field("pfx_pass", &self.pfx_pass.as_ref().map(|_| "***"))
            .finish()
    }
}

impl LoginRequest {
    /// Creates an empty login request (server defaults are used).
    pub fn empty() -> Self {
        Self::default()
    }

    /// Creates a login request with all optional fields.
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        account: impl Into<String>,
        password: impl Into<String>,
        pfx_path: impl Into<String>,
        pfx_pass: impl Into<String>,
    ) -> Self {
        Self {
            account: Some(account.into()),
            password: Some(password.into()),
            pfx_path: Some(pfx_path.into()),
            pfx_pass: Some(pfx_pass.into()),
        }
    }

    /// Sets the account.
    pub fn account(mut self, account: impl Into<String>) -> Self {
        self.account = Some(account.into());
        self
    }

    /// Sets the password.
    pub fn password(mut self, password: impl Into<String>) -> Self {
        self.password = Some(password.into());
        self
    }

    /// Sets the PFX certificate path.
    pub fn pfx_path(mut self, pfx_path: impl Into<String>) -> Self {
        self.pfx_path = Some(pfx_path.into());
        self
    }

    /// Sets the PFX certificate password.
    pub fn pfx_pass(mut self, pfx_pass: impl Into<String>) -> Self {
        self.pfx_pass = Some(pfx_pass.into());
        self
    }
}

/// Health check response from `GET /health`.
#[derive(Debug, Clone, Deserialize, PartialEq)]
pub struct Health {
    /// Overall status.
    #[serde(default)]
    pub status: String,
    /// Whether the broker adapter is ready.
    #[serde(default)]
    pub adapter_ready: bool,
    /// Whether the login session is active.
    #[serde(default)]
    pub login_status: bool,
    /// Event queue size.
    #[serde(default)]
    pub event_queue_size: u64,
    /// Whether auditing is enabled.
    #[serde(default)]
    pub audit_enabled: bool,
    /// Audit file path, if any.
    #[serde(default)]
    pub audit_file: Option<String>,
    /// Server version.
    #[serde(default)]
    pub version: String,
    /// Environment name.
    #[serde(default)]
    pub environment: String,
    /// Panic mode flag.
    #[serde(default)]
    pub panic: bool,
    /// Circuit breaker open flag.
    #[serde(default)]
    pub circuit_breaker_open: bool,
    /// Circuit breaker details.
    #[serde(default)]
    pub circuit_breaker: Option<Value>,
    /// Last failure details.
    #[serde(default)]
    pub last_failure: Option<Value>,
    /// Last recovery details.
    #[serde(default)]
    pub last_recovery: Option<Value>,
    /// Unknown response fields.
    #[serde(default, flatten, skip_serializing_if = "Value::is_null")]
    pub extra: Value,
}

/// One account inside the login response.
#[derive(Debug, Clone, Deserialize, PartialEq)]
pub struct LoginInfo {
    /// Broker account.
    #[serde(default)]
    pub account: String,
    /// Display name.
    #[serde(default)]
    pub name: String,
    /// Investor ID.
    #[serde(default)]
    pub investor_id: String,
    /// Unknown response fields.
    #[serde(default, flatten, skip_serializing_if = "Value::is_null")]
    pub extra: Value,
}

/// `login.login_list` wrapper.
#[derive(Debug, Clone, Deserialize, PartialEq)]
pub struct LoginList {
    /// List of login accounts.
    #[serde(default)]
    pub login_list: Vec<LoginInfo>,
    /// Unknown response fields.
    #[serde(default, flatten, skip_serializing_if = "Value::is_null")]
    pub extra: Value,
}

/// Data returned by `POST /api/v1/session/login`.
#[derive(Debug, Clone, Deserialize, PartialEq)]
pub struct LoginResponse {
    /// Nested login information.
    #[serde(default)]
    pub login: Option<LoginList>,
    /// Active account.
    #[serde(default)]
    pub account: Option<String>,
    /// Display name.
    #[serde(default)]
    pub name: Option<String>,
    /// Investor ID.
    #[serde(default)]
    pub investor_id: Option<String>,
    /// Unknown response fields.
    #[serde(default, flatten, skip_serializing_if = "Value::is_null")]
    pub extra: Value,
}

/// Session status returned by `GET /api/v1/session/status`.
#[derive(Debug, Clone, Deserialize, PartialEq)]
pub struct SessionStatus {
    /// Whether the session is currently logged in.
    #[serde(default)]
    pub logged_in: bool,
    /// Optional active account.
    #[serde(default)]
    pub account: Option<String>,
    /// Optional display name.
    #[serde(default)]
    pub name: Option<String>,
    /// Optional investor ID.
    #[serde(default)]
    pub investor_id: Option<String>,
    /// Optional raw status string.
    #[serde(default)]
    pub status: Option<String>,
    /// Unknown response fields.
    #[serde(default, flatten, skip_serializing_if = "Value::is_null")]
    pub extra: Value,
}

/// A stock position.
///
/// This is an alias of the unified [`crate::types::Position`] super-set.
pub use crate::types::Position;

/// Account bank balance.
#[derive(Debug, Clone, Deserialize, PartialEq)]
pub struct Balance {
    /// Account number.
    #[serde(default)]
    pub account: Option<String>,
    /// Currency.
    #[serde(default)]
    pub currency: Option<String>,
    /// Total bank balance.
    #[serde(default)]
    pub total_balance: Option<f64>,
    /// Available balance.
    #[serde(default)]
    pub available_balance: Option<f64>,
    /// Frozen/reserved balance.
    #[serde(default)]
    pub frozen: Option<f64>,
    /// Withdrawable balance.
    #[serde(default)]
    pub withdrawable: Option<f64>,
    /// Last update time.
    #[serde(default)]
    pub updated_at: Option<String>,
    /// Unknown response fields.
    #[serde(default, flatten, skip_serializing_if = "Value::is_null")]
    pub extra: Value,
}

/// Settlement amount.
#[derive(Debug, Clone, Deserialize, PartialEq)]
pub struct Settlement {
    /// Account number.
    #[serde(default)]
    pub account: Option<String>,
    /// Settlement/trade date.
    #[serde(default)]
    pub trade_date: Option<String>,
    /// Currency.
    #[serde(default)]
    pub currency: Option<String>,
    /// Settlement amount.
    #[serde(default)]
    pub amount: Option<f64>,
    /// Whether this is a receivable/payable amount.
    #[serde(default)]
    pub receive_pay: Option<String>,
    /// Unknown response fields.
    #[serde(default, flatten, skip_serializing_if = "Value::is_null")]
    pub extra: Value,
}

/// Unrealized P&L.
#[derive(Debug, Clone, Deserialize, PartialEq)]
pub struct PnlUnrealized {
    /// Account number.
    #[serde(default)]
    pub account: Option<String>,
    /// Stock code.
    #[serde(default)]
    pub stk_code: Option<String>,
    /// Quantity.
    #[serde(default)]
    pub quantity: Option<f64>,
    /// Cost price.
    #[serde(default)]
    pub cost_price: Option<f64>,
    /// Current price.
    #[serde(default)]
    pub current_price: Option<f64>,
    /// Unrealized P&L amount.
    #[serde(default)]
    pub pnl: Option<f64>,
    /// Unrealized P&L ratio.
    #[serde(default)]
    pub pnl_ratio: Option<f64>,
    /// Unknown response fields.
    #[serde(default, flatten, skip_serializing_if = "Value::is_null")]
    pub extra: Value,
}

/// Realized P&L.
#[derive(Debug, Clone, Deserialize, PartialEq)]
pub struct PnlRealized {
    /// Account number.
    #[serde(default)]
    pub account: Option<String>,
    /// Stock code.
    #[serde(default)]
    pub stk_code: Option<String>,
    /// Quantity realized.
    #[serde(default)]
    pub quantity: Option<f64>,
    /// Realized P&L amount.
    #[serde(default)]
    pub realized_pnl: Option<f64>,
    /// Trade date.
    #[serde(default)]
    pub trade_date: Option<String>,
    /// Unknown response fields.
    #[serde(default, flatten, skip_serializing_if = "Value::is_null")]
    pub extra: Value,
}

/// Reversal P&L.
#[derive(Debug, Clone, Deserialize, PartialEq)]
pub struct PnlReversal {
    /// Account number.
    #[serde(default)]
    pub account: Option<String>,
    /// Stock code.
    #[serde(default)]
    pub stk_code: Option<String>,
    /// Reversal gain/loss.
    #[serde(default)]
    pub re_gain_loss: Option<Value>,
    /// Reversal amount.
    #[serde(default)]
    pub amount: Option<f64>,
    /// Unknown response fields.
    #[serde(default, flatten, skip_serializing_if = "Value::is_null")]
    pub extra: Value,
}

/// A real-time report.
#[derive(Debug, Clone, Deserialize, PartialEq)]
pub struct RealReport {
    /// Account number.
    #[serde(default)]
    pub account: Option<String>,
    /// Broker order number.
    #[serde(default)]
    pub order_no: Option<String>,
    /// Trade date.
    #[serde(default)]
    pub trade_date: Option<String>,
    /// Stock code.
    #[serde(default)]
    pub stk_code: Option<String>,
    /// Side (`B`/`S`).
    #[serde(default)]
    pub side: Option<String>,
    /// Trade price.
    #[serde(default)]
    pub price: Option<f64>,
    /// Trade quantity.
    #[serde(default)]
    pub quantity: Option<f64>,
    /// Unknown response fields.
    #[serde(default, flatten, skip_serializing_if = "Value::is_null")]
    pub extra: Value,
}

/// A merged real-time report.
#[derive(Debug, Clone, Deserialize, PartialEq)]
pub struct RealReportMerge {
    /// Account number.
    #[serde(default)]
    pub account: Option<String>,
    /// Broker order number.
    #[serde(default)]
    pub order_no: Option<String>,
    /// Trade date.
    #[serde(default)]
    pub trade_date: Option<String>,
    /// Stock code.
    #[serde(default)]
    pub stk_code: Option<String>,
    /// Side (`B`/`S`).
    #[serde(default)]
    pub side: Option<String>,
    /// Trade price.
    #[serde(default)]
    pub price: Option<f64>,
    /// Trade quantity.
    #[serde(default)]
    pub quantity: Option<f64>,
    /// Unknown response fields.
    #[serde(default, flatten, skip_serializing_if = "Value::is_null")]
    pub extra: Value,
}

/// A combined order/trade report.
#[derive(Debug, Clone, Deserialize, PartialEq)]
pub struct OrderTradeReport {
    /// Account number.
    #[serde(default)]
    pub account: Option<String>,
    /// Client order ID.
    #[serde(default)]
    pub client_order_id: Option<String>,
    /// Broker order number.
    #[serde(default)]
    pub order_no: Option<String>,
    /// Trade date.
    #[serde(default)]
    pub trade_date: Option<String>,
    /// Stock code.
    #[serde(default)]
    pub stk_code: Option<String>,
    /// Side (`B`/`S`).
    #[serde(default)]
    pub side: Option<String>,
    /// Price.
    #[serde(default)]
    pub price: Option<f64>,
    /// Quantity.
    #[serde(default)]
    pub quantity: Option<f64>,
    /// Order status.
    #[serde(default)]
    pub status: Option<String>,
    /// Unknown response fields.
    #[serde(default, flatten, skip_serializing_if = "Value::is_null")]
    pub extra: Value,
}

/// Supported quote subscription type.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum QuoteType {
    /// `watchlist`
    Watchlist,
    /// `watchlist_all`
    WatchlistAll,
    /// `five_tick`
    FiveTick,
    /// `stock_tick`
    StockTick,
    /// `market_info`
    MarketInfo,
    /// `stock_info`
    StockInfo,
}

/// Source filter for `GET /api/v1/quotes/subscribed`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SubscribedSource {
    /// Local SQLite subscription list.
    Local,
    /// Broker-side actual subscription list.
    Broker,
    /// Both local and broker lists.
    Both,
}

/// Quote subscription request/list item.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct QuoteSubscription {
    /// Subscription type.
    #[serde(rename = "type")]
    pub r#type: QuoteType,
    /// Stock symbols.
    #[serde(default)]
    pub symbols: Vec<String>,
    /// Optional account.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub account: Option<String>,
    /// Optional market type.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub market_type: Option<String>,
    /// Optional index flag (mainly used by `watchlist`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub index_flag: Option<i64>,
}

impl QuoteSubscription {
    /// Creates a basic subscription.
    pub fn new(r#type: QuoteType, symbols: Vec<String>) -> Self {
        Self {
            r#type,
            symbols,
            account: None,
            market_type: None,
            index_flag: None,
        }
    }

    /// Sets the account.
    pub fn account(mut self, account: impl Into<String>) -> Self {
        self.account = Some(account.into());
        self
    }

    /// Sets the market type.
    pub fn market_type(mut self, market_type: impl Into<String>) -> Self {
        self.market_type = Some(market_type.into());
        self
    }

    /// Sets the index flag.
    pub fn index_flag(mut self, index_flag: i64) -> Self {
        self.index_flag = Some(index_flag);
        self
    }
}

/// A quote snapshot.
#[derive(Debug, Clone, Deserialize, PartialEq)]
pub struct QuoteSnapshot {
    /// Stock code.
    #[serde(default)]
    pub stk_code: Option<String>,
    /// Market type.
    #[serde(default)]
    pub market_type: Option<String>,
    /// Stock name.
    #[serde(default)]
    pub name: Option<String>,
    /// Open price.
    #[serde(default)]
    pub open: Option<f64>,
    /// High price.
    #[serde(default)]
    pub high: Option<f64>,
    /// Low price.
    #[serde(default)]
    pub low: Option<f64>,
    /// Close/previous close price.
    #[serde(default)]
    pub close: Option<f64>,
    /// Last traded price.
    #[serde(default)]
    pub last_price: Option<f64>,
    /// Best bid price.
    #[serde(default)]
    pub bid: Option<f64>,
    /// Best ask price.
    #[serde(default)]
    pub ask: Option<f64>,
    /// Total volume.
    #[serde(default)]
    pub volume: Option<f64>,
    /// Snapshot timestamp.
    #[serde(default)]
    pub timestamp: Option<String>,
    /// Unknown response fields.
    #[serde(default, flatten, skip_serializing_if = "Value::is_null")]
    pub extra: Value,
}

/// A single tick.
#[derive(Debug, Clone, Deserialize, PartialEq)]
pub struct Tick {
    /// Tick time.
    #[serde(default)]
    pub time: Option<String>,
    /// Tick price.
    #[serde(default)]
    pub price: Option<f64>,
    /// Tick volume.
    #[serde(default)]
    pub volume: Option<f64>,
    /// Tick amount.
    #[serde(default)]
    pub amount: Option<f64>,
    /// Tick side if provided.
    #[serde(default)]
    pub side: Option<String>,
    /// Unknown response fields.
    #[serde(default, flatten, skip_serializing_if = "Value::is_null")]
    pub extra: Value,
}

/// One price/volume row in a classify-price response.
#[derive(Debug, Clone, Deserialize, PartialEq)]
pub struct ClassifyPrice {
    /// Price level.
    #[serde(default)]
    pub price: Option<f64>,
    /// Volume at this price.
    #[serde(default)]
    pub volume: Option<f64>,
    /// Amount at this price.
    #[serde(default)]
    pub amount: Option<f64>,
    /// Unknown response fields.
    #[serde(default, flatten, skip_serializing_if = "Value::is_null")]
    pub extra: Value,
}

/// A K-line bar.
#[derive(Debug, Clone, Deserialize, PartialEq)]
pub struct Kline {
    /// Bar date/time.
    #[serde(default)]
    pub date: Option<String>,
    /// Open price.
    #[serde(default)]
    pub open: Option<f64>,
    /// High price.
    #[serde(default)]
    pub high: Option<f64>,
    /// Low price.
    #[serde(default)]
    pub low: Option<f64>,
    /// Close price.
    #[serde(default)]
    pub close: Option<f64>,
    /// Volume.
    #[serde(default)]
    pub volume: Option<f64>,
    /// Amount.
    #[serde(default)]
    pub amount: Option<f64>,
    /// Unknown response fields.
    #[serde(default, flatten, skip_serializing_if = "Value::is_null")]
    pub extra: Value,
}

/// Stock information.
#[derive(Debug, Clone, Deserialize, PartialEq)]
pub struct StockInfo {
    /// Stock code.
    #[serde(default)]
    pub stk_code: Option<String>,
    /// Market type.
    #[serde(default)]
    pub market_type: Option<String>,
    /// Stock name.
    #[serde(default)]
    pub name: Option<String>,
    /// Industry.
    #[serde(default)]
    pub industry: Option<String>,
    /// Sector.
    #[serde(default)]
    pub sector: Option<String>,
    /// Listing date.
    #[serde(default)]
    pub listing_date: Option<String>,
    /// Unknown response fields.
    #[serde(default, flatten, skip_serializing_if = "Value::is_null")]
    pub extra: Value,
}

/// TW domestic-stock order category for `POST /api/v1/orders/stock`.
///
/// Re-exported from the unified type model.
pub use crate::types::ApCode;

/// Order action for `POST /api/v1/orders/stock`.
///
/// Re-exported from the unified type model.
pub use crate::types::OrderAction;

/// A type-safe TW order request.
///
/// This is an alias of the unified [`crate::types::OrderRequest`] super-set;
/// the TW constructors remain available on that type.
pub use crate::types::OrderRequest;

/// Order status payload returned by order endpoints and pushed by WebSocket.
///
/// This is an alias of the unified [`crate::types::OrderStatus`] super-set.
pub use crate::types::OrderStatus;

/// Promotes mock execution fields from a TW order's nested `data` object.
///
/// The server's `order.updated` payload is a status envelope whose execution
/// details live under `data`: `{data: {mock, fill_price, filled_qty}}`. Keep
/// that raw object in `OrderStatus.data`, but expose the stable fields at the
/// unified status level as well. Top-level fields win for compatibility with
/// older/alternate server payloads.
pub(crate) fn promote_mock_execution_fields(status: &mut OrderStatus, raw: &Value) {
    let nested = raw.get("data").and_then(Value::as_object);
    let field = |name: &str| {
        raw.get(name)
            .or_else(|| nested.and_then(|data| data.get(name)))
    };

    if status.mock.is_none() {
        status.mock = field("mock").and_then(Value::as_bool);
    }
    if status.fill_price.is_none() {
        status.fill_price = field("fill_price").and_then(Value::as_f64);
    }
    if status.filled_quantity.is_none() {
        status.filled_quantity = field("filled_quantity")
            .or_else(|| field("filled_qty"))
            .and_then(Value::as_f64);
    }
}

/// Semantic TW order state derived from the wire `status` string (M12).
///
/// The TW server reports these nine statuses; [`TwOrderState::parse`] trims,
/// matches case-insensitively and returns `None` for unknown or empty values
/// (fail-closed: unknown states are never treated as final or partial).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TwOrderState {
    /// Order created locally, not yet submitted.
    Pending,
    /// Order submitted to the broker.
    Submitted,
    /// Broker accepted the order.
    Accepted,
    /// Partially filled and still working.
    PartiallyFilled,
    /// Fully filled (terminal).
    Filled,
    /// Cancelled (terminal).
    Cancelled,
    /// Rejected (terminal).
    Rejected,
    /// Failed (terminal).
    Failed,
    /// Needs a human to review the execution state.
    NeedManualReview,
}

impl TwOrderState {
    /// Parses a wire status string (trimmed, case-insensitive).
    ///
    /// Accepts `PENDING`, `SUBMITTED`, `ACCEPTED`, `PARTIALLY_FILLED`,
    /// `FILLED`, `CANCELLED`, `REJECTED`, `FAILED` and `NEED_MANUAL_REVIEW`.
    /// Unknown or blank strings return `None`.
    pub fn parse(raw: &str) -> Option<Self> {
        match raw.trim().to_ascii_uppercase().as_str() {
            "PENDING" => Some(TwOrderState::Pending),
            "SUBMITTED" => Some(TwOrderState::Submitted),
            "ACCEPTED" => Some(TwOrderState::Accepted),
            "PARTIALLY_FILLED" => Some(TwOrderState::PartiallyFilled),
            "FILLED" => Some(TwOrderState::Filled),
            "CANCELLED" => Some(TwOrderState::Cancelled),
            "REJECTED" => Some(TwOrderState::Rejected),
            "FAILED" => Some(TwOrderState::Failed),
            "NEED_MANUAL_REVIEW" => Some(TwOrderState::NeedManualReview),
            _ => None,
        }
    }

    /// Returns `true` only for terminal states (`Filled`, `Cancelled`,
    /// `Rejected`, `Failed`).
    pub fn is_final(&self) -> bool {
        matches!(
            self,
            TwOrderState::Filled
                | TwOrderState::Cancelled
                | TwOrderState::Rejected
                | TwOrderState::Failed
        )
    }

    /// Returns `true` only for [`TwOrderState::PartiallyFilled`].
    pub fn is_partially_filled(&self) -> bool {
        matches!(self, TwOrderState::PartiallyFilled)
    }

    /// Returns `true` while the order is still working (`Pending`,
    /// `Submitted`, `Accepted`, `PartiallyFilled`).
    pub fn is_working(&self) -> bool {
        matches!(
            self,
            TwOrderState::Pending
                | TwOrderState::Submitted
                | TwOrderState::Accepted
                | TwOrderState::PartiallyFilled
        )
    }
}

/// A full order record returned by order query endpoints.
#[derive(Debug, Clone, PartialEq)]
pub struct OrderRecord {
    /// Client order ID.
    pub client_order_id: Option<String>,
    /// Current order status.
    pub status: Option<String>,
    /// Broker order number.
    pub order_no: Option<String>,
    /// Trade date.
    pub trade_date: Option<String>,
    /// Account number.
    pub account: Option<String>,
    /// Stock code.
    pub stk_code: Option<String>,
    /// Side (`B`/`S`).
    pub side: Option<String>,
    /// Order price.
    pub price: Option<f64>,
    /// Order quantity.
    pub quantity: Option<f64>,
    /// Filled quantity.
    ///
    /// The TW server wire shape uses `filled_qty`; older payloads used
    /// `filled_quantity`. Both spellings deserialize into this public field,
    /// with an explicit `filled_quantity` winning when both are present.
    /// `remaining_qty` is intentionally left in `extra` and never used to
    /// fabricate a filled quantity.
    pub filled_quantity: Option<f64>,
    /// Created time.
    pub created_at: Option<String>,
    /// Updated time.
    pub updated_at: Option<String>,
    /// Unknown response fields.
    pub extra: Value,
}

/// Wire shadow for [`OrderRecord`] that reads both `filled_quantity` and
/// `filled_qty` before falling back, keeping other unknown fields in `extra`.
#[derive(Deserialize)]
struct OrderRecordWire {
    #[serde(default)]
    client_order_id: Option<String>,
    #[serde(default)]
    status: Option<String>,
    #[serde(default)]
    order_no: Option<String>,
    #[serde(default)]
    trade_date: Option<String>,
    #[serde(default)]
    account: Option<String>,
    #[serde(default)]
    stk_code: Option<String>,
    #[serde(default)]
    side: Option<String>,
    #[serde(default)]
    price: Option<f64>,
    #[serde(default)]
    quantity: Option<f64>,
    #[serde(default)]
    filled_quantity: Option<f64>,
    #[serde(default)]
    filled_qty: Option<f64>,
    #[serde(default)]
    created_at: Option<String>,
    #[serde(default)]
    updated_at: Option<String>,
    #[serde(default, flatten)]
    extra: Value,
}

impl<'de> Deserialize<'de> for OrderRecord {
    fn deserialize<D>(deserializer: D) -> std::result::Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        let wire = OrderRecordWire::deserialize(deserializer)?;
        Ok(Self {
            client_order_id: wire.client_order_id,
            status: wire.status,
            order_no: wire.order_no,
            trade_date: wire.trade_date,
            account: wire.account,
            stk_code: wire.stk_code,
            side: wire.side,
            price: wire.price,
            quantity: wire.quantity,
            filled_quantity: wire.filled_quantity.or(wire.filled_qty),
            created_at: wire.created_at,
            updated_at: wire.updated_at,
            extra: wire.extra,
        })
    }
}

impl OrderRecord {
    /// Parses the raw `status` into a typed [`TwOrderState`].
    ///
    /// Unknown or missing statuses return `None` (fail-closed).
    pub fn state(&self) -> Option<TwOrderState> {
        self.status.as_deref().and_then(TwOrderState::parse)
    }

    /// Returns `true` only when the parsed state is terminal.
    ///
    /// Unknown or missing statuses return `false`.
    pub fn is_final(&self) -> bool {
        self.state().is_some_and(|state| state.is_final())
    }

    /// Returns `true` only when the parsed state is
    /// [`TwOrderState::PartiallyFilled`].
    pub fn is_partially_filled(&self) -> bool {
        self.state()
            .is_some_and(|state| state.is_partially_filled())
    }

    /// Returns the filled quantity when it is a finite, non-negative number.
    ///
    /// Missing, NaN, infinite or negative values return `None`. The wire
    /// `remaining_qty` is never used to back-fill this value.
    pub fn filled_quantity_value(&self) -> Option<f64> {
        self.filled_quantity
            .filter(|filled| filled.is_finite() && *filled >= 0.0)
    }

    /// Returns the remaining quantity (`ordered - filled`).
    ///
    /// Returns `None` when `ordered` is not finite or not positive, when the
    /// filled quantity is missing/invalid, or when `filled > ordered`.
    pub fn remaining_quantity(&self, ordered: f64) -> Option<f64> {
        if !ordered.is_finite() || ordered <= 0.0 {
            return None;
        }
        let filled = self.filled_quantity_value()?;
        if filled > ordered {
            return None;
        }
        Some(ordered - filled)
    }

    /// Returns the filled-quantity increment since `previous`.
    ///
    /// Returns `None` when `previous` is not finite or negative, when the
    /// filled quantity is missing/invalid, or when the fill regressed.
    pub fn filled_delta(&self, previous: f64) -> Option<f64> {
        if !previous.is_finite() || previous < 0.0 {
            return None;
        }
        let filled = self.filled_quantity_value()?;
        if filled < previous {
            return None;
        }
        Some(filled - previous)
    }
}

/// An unresolved recovery item.
#[derive(Debug, Clone, Deserialize, PartialEq)]
pub struct RecoveryItem {
    /// Client order ID.
    #[serde(default)]
    pub client_order_id: Option<String>,
    /// Source table: `orders` or `stock_orders`.
    #[serde(default)]
    pub source: Option<String>,
    /// Broker order number.
    #[serde(default)]
    pub order_no: Option<String>,
    /// Trade date.
    #[serde(default)]
    pub trade_date: Option<String>,
    /// Order status.
    #[serde(default)]
    pub status: Option<String>,
    /// Account number.
    #[serde(default)]
    pub account: Option<String>,
    /// Stock code.
    #[serde(default)]
    pub stk_code: Option<String>,
    /// Created time.
    #[serde(default)]
    pub created_at: Option<String>,
    /// Unknown response fields.
    #[serde(default, flatten, skip_serializing_if = "Value::is_null")]
    pub extra: Value,
}

/// Request body for `POST /api/v1/recovery/{client_order_id}/resolve`.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct RecoveryResolveRequest {
    /// Final status to set.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub status: Option<String>,
    /// Broker order number.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub order_no: Option<String>,
    /// Trade date.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub trade_date: Option<String>,
    /// Source table: `orders` or `stock_orders`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source: Option<String>,
    /// Human note.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
}

impl RecoveryResolveRequest {
    /// Creates a new resolution request.
    pub fn new(status: impl Into<String>) -> Self {
        Self {
            status: Some(status.into()),
            ..Self::default()
        }
    }

    /// Sets the broker order number.
    pub fn order_no(mut self, order_no: impl Into<String>) -> Self {
        self.order_no = Some(order_no.into());
        self
    }

    /// Sets the trade date.
    pub fn trade_date(mut self, trade_date: impl Into<String>) -> Self {
        self.trade_date = Some(trade_date.into());
        self
    }

    /// Sets the source table.
    pub fn source(mut self, source: impl Into<String>) -> Self {
        self.source = Some(source.into());
        self
    }

    /// Sets a human note.
    pub fn note(mut self, note: impl Into<String>) -> Self {
        self.note = Some(note.into());
        self
    }
}

/// One initial position for a simulated account.
///
/// The request names the code `stk_code`; the response nests the same data
/// under a `stk_code` key inside a map, which is why the response side keeps
/// [`MockAccount::positions`] as raw JSON instead of reusing this type.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct MockPositionInit {
    /// Stock code.
    pub stk_code: String,
    /// Initial quantity.
    #[serde(default)]
    pub quantity: i64,
    /// Initial average cost, if any.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub avg_price: Option<f64>,
}

/// Request body for `POST /api/v1/mock/accounts/init`.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct MockAccountInitRequest {
    /// Simulated account name.
    ///
    /// Must match `^MOCK-[A-Za-z0-9][A-Za-z0-9_.-]*$`; the client rejects any
    /// other name locally before sending a request.
    pub account: String,
    /// Initial simulated cash.
    pub cash: f64,
    /// Initial simulated positions.
    #[serde(default)]
    pub positions: Vec<MockPositionInit>,
}

/// A server-maintained simulated TW account.
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct MockAccount {
    /// Account name.
    #[serde(default)]
    pub account: String,
    /// Simulated cash.
    #[serde(default)]
    pub cash: f64,
    /// `stk_code` -> position map, passed through verbatim so a server-side
    /// shape change can never break parsing.
    #[serde(default)]
    pub positions: Value,
    /// Whether the account still accepts new orders.
    #[serde(default)]
    pub active: bool,
    /// Creation time (ISO 8601).
    #[serde(default)]
    pub created_at: String,
    /// Last update time (ISO 8601).
    #[serde(default)]
    pub updated_at: String,
}

/// Returns whether `account` belongs to the server's `MOCK-` namespace.
///
/// Mirrors `stock_broker_tw_server`'s `_MOCK_ACCOUNT_RE` exactly
/// (`^MOCK-[A-Za-z0-9][A-Za-z0-9_.-]*$`), so a name that fails here can never
/// succeed on the server.
pub(crate) fn is_mock_account(account: &str) -> bool {
    let Some(rest) = account.strip_prefix("MOCK-") else {
        return false;
    };
    let mut chars = rest.chars();
    let Some(first) = chars.next() else {
        return false;
    };
    if !first.is_ascii_alphanumeric() {
        return false;
    }
    chars.all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '.' | '-'))
}

/// WebSocket event pushed by the TW server.
///
/// The event is dispatched by its `type` field. Unknown event types are kept
/// in [`TwEvent::Unknown`] so a future server addition never breaks parsing.
#[derive(Debug, Clone, PartialEq)]
#[allow(non_camel_case_types)]
#[allow(clippy::large_enum_variant)]
pub enum TwEvent {
    /// `welcome`
    Welcome {
        /// Optional welcome message.
        message: Option<String>,
    },
    /// `Login`
    Login(LoginResponse),
    /// `RR_RealReport`
    RR_RealReport(Value),
    /// `RR_RealReportMerge`
    RR_RealReportMerge(Value),
    /// `real_report`
    RealReport(RealReport),
    /// `real_report_merge`
    RealReportMerge(RealReportMerge),
    /// `order.updated`
    OrderUpdated(OrderStatus),
    /// `quote.updated`
    QuoteUpdated(Value),
    /// `heartbeat`
    Heartbeat(Value),
    /// `SubscribeWatchlist`
    SubscribeWatchlist(Value),
    /// `SubscribeWatchlistAll`
    SubscribeWatchlistAll(Value),
    /// `SubscribeFiveTickA`
    SubscribeFiveTickA(Value),
    /// `SubscribeStockTick`
    SubscribeStockTick(Value),
    /// `SubscribeMarketInformation`
    SubscribeMarketInformation(Value),
    /// `SubscribeStockInformation`
    SubscribeStockInformation(Value),
    /// Any other event type.
    Unknown {
        /// Original `type` string.
        type_name: String,
        /// Raw event data (or the full object when no `data` field exists).
        data: Value,
    },
}

impl<'de> serde::Deserialize<'de> for TwEvent {
    fn deserialize<D>(deserializer: D) -> std::result::Result<Self, D::Error>
    where
        D: serde::Deserializer<'de>,
    {
        let value = Value::deserialize(deserializer)?;
        let type_name = value
            .get("type")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_owned();
        let data = value.get("data").cloned().unwrap_or(value.clone());

        Ok(match type_name.as_str() {
            "welcome" => TwEvent::Welcome {
                message: data
                    .get("message")
                    .and_then(Value::as_str)
                    .map(str::to_owned),
            },
            "Login" => {
                TwEvent::Login(serde_json::from_value(data).map_err(serde::de::Error::custom)?)
            }
            "RR_RealReport" => TwEvent::RR_RealReport(data),
            "RR_RealReportMerge" => TwEvent::RR_RealReportMerge(data),
            "real_report" => {
                TwEvent::RealReport(serde_json::from_value(data).map_err(serde::de::Error::custom)?)
            }
            "real_report_merge" => TwEvent::RealReportMerge(
                serde_json::from_value(data).map_err(serde::de::Error::custom)?,
            ),
            "order.updated" => {
                let mut status: OrderStatus =
                    serde_json::from_value(data.clone()).map_err(serde::de::Error::custom)?;
                promote_mock_execution_fields(&mut status, &data);
                TwEvent::OrderUpdated(status)
            }
            "quote.updated" => TwEvent::QuoteUpdated(data),
            "heartbeat" => TwEvent::Heartbeat(data),
            "SubscribeWatchlist" => TwEvent::SubscribeWatchlist(data),
            "SubscribeWatchlistAll" => TwEvent::SubscribeWatchlistAll(data),
            "SubscribeFiveTickA" => TwEvent::SubscribeFiveTickA(data),
            "SubscribeStockTick" => TwEvent::SubscribeStockTick(data),
            "SubscribeMarketInformation" => TwEvent::SubscribeMarketInformation(data),
            "SubscribeStockInformation" => TwEvent::SubscribeStockInformation(data),
            _ => TwEvent::Unknown { type_name, data },
        })
    }
}

impl From<TwEvent> for crate::types::BrokerEvent {
    fn from(event: TwEvent) -> Self {
        use crate::types::BrokerEvent;

        match event {
            TwEvent::Welcome { message } => BrokerEvent::Welcome { message },
            TwEvent::Login(login) => BrokerEvent::Login {
                data: serde_json::json!({
                    "account": login.account,
                    "name": login.name,
                    "investor_id": login.investor_id,
                    "login": login.login.map(|login_list| serde_json::json!({
                        "login_list": login_list.login_list.into_iter().map(|info| serde_json::json!({
                            "account": info.account,
                            "name": info.name,
                            "investor_id": info.investor_id,
                        })).collect::<Vec<_>>(),
                    })),
                }),
                timestamp_ms: None,
            },
            TwEvent::RR_RealReport(data) => BrokerEvent::RealReport {
                data,
                timestamp_ms: None,
            },
            TwEvent::RR_RealReportMerge(data) => BrokerEvent::RealReportMerge {
                data,
                timestamp_ms: None,
            },
            TwEvent::RealReport(report) => BrokerEvent::RealReport {
                data: serde_json::json!({
                    "account": report.account,
                    "order_no": report.order_no,
                    "trade_date": report.trade_date,
                    "stk_code": report.stk_code,
                    "side": report.side,
                    "price": report.price,
                    "quantity": report.quantity,
                }),
                timestamp_ms: None,
            },
            TwEvent::RealReportMerge(report) => BrokerEvent::RealReportMerge {
                data: serde_json::json!({
                    "account": report.account,
                    "order_no": report.order_no,
                    "trade_date": report.trade_date,
                    "stk_code": report.stk_code,
                    "side": report.side,
                    "price": report.price,
                    "quantity": report.quantity,
                }),
                timestamp_ms: None,
            },
            TwEvent::OrderUpdated(order) => BrokerEvent::OrderUpdated {
                data: serde_json::to_value(&order).unwrap_or(serde_json::Value::Null),
                timestamp_ms: None,
            },
            TwEvent::QuoteUpdated(data) => BrokerEvent::QuoteUpdated {
                data,
                timestamp_ms: None,
            },
            TwEvent::Heartbeat(data) => BrokerEvent::Heartbeat {
                data,
                timestamp_ms: None,
            },
            TwEvent::SubscribeWatchlist(data)
            | TwEvent::SubscribeWatchlistAll(data)
            | TwEvent::SubscribeFiveTickA(data)
            | TwEvent::SubscribeStockTick(data)
            | TwEvent::SubscribeMarketInformation(data)
            | TwEvent::SubscribeStockInformation(data) => BrokerEvent::Subscribed {
                data,
                timestamp_ms: None,
            },
            TwEvent::Unknown { type_name, data } => BrokerEvent::Unknown {
                type_name,
                data,
                timestamp_ms: None,
            },
        }
    }
}

/// Three-state live gate plus a fail-closed [`TwLiveGateState::Blocked`].
///
/// Wire values from `GET /api/v1/subaccounts/{id}/readiness`:
/// - live subaccounts: `"closed"` / `"not_approved"` / `"open"`;
/// - sim subaccounts: JSON `false` (a boolean, never an enum string);
/// - any unknown string, other type or missing field fails closed to
///   `Blocked` and is never treated as open or ready.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum TwLiveGateState {
    /// Configured `live_gate=false`.
    Closed,
    /// Configured `live_gate=true` but the approval id is empty.
    NotApproved,
    /// `live_gate=true` and a non-empty approval id.
    Open,
    /// Fail-closed: sim accounts (`false`), unknown values or missing field.
    #[default]
    Blocked,
}

impl TwLiveGateState {
    /// Parses a raw JSON value; anything other than the three wire strings
    /// fails closed to `Blocked` (sim `false` is not an enum value).
    pub fn parse(value: &Value) -> Self {
        match value.as_str() {
            Some("closed") => Self::Closed,
            Some("not_approved") => Self::NotApproved,
            Some("open") => Self::Open,
            _ => Self::Blocked,
        }
    }

    /// Returns the lowercase wire spelling.
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Closed => "closed",
            Self::NotApproved => "not_approved",
            Self::Open => "open",
            Self::Blocked => "blocked",
        }
    }

    /// Returns `true` only for [`TwLiveGateState::Open`].
    pub fn is_open(&self) -> bool {
        matches!(self, Self::Open)
    }
}

fn deserialize_live_gate_state<'de, D>(
    deserializer: D,
) -> std::result::Result<TwLiveGateState, D::Error>
where
    D: Deserializer<'de>,
{
    Ok(TwLiveGateState::parse(&Value::deserialize(deserializer)?))
}

/// Known readiness reasons reported by tw_server.
///
/// Unknown reasons stay untouched in [`TwReadiness::reasons`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub enum TwReadinessReason {
    /// `CONFIG_MODE_NOT_600`
    #[serde(rename = "CONFIG_MODE_NOT_600")]
    ConfigModeNot600,
    /// `LIVE_GATE_CLOSED`
    #[serde(rename = "LIVE_GATE_CLOSED")]
    LiveGateClosed,
    /// `LIVE_GATE_NOT_APPROVED`
    #[serde(rename = "LIVE_GATE_NOT_APPROVED")]
    LiveGateNotApproved,
    /// `PHYSICAL_ENV_MISMATCH_SERVICE`
    #[serde(rename = "PHYSICAL_ENV_MISMATCH_SERVICE")]
    PhysicalEnvMismatchService,
}

impl TwReadinessReason {
    /// Parses a known reason; unknown values return `None`.
    pub fn parse(raw: &str) -> Option<Self> {
        match raw {
            "CONFIG_MODE_NOT_600" => Some(Self::ConfigModeNot600),
            "LIVE_GATE_CLOSED" => Some(Self::LiveGateClosed),
            "LIVE_GATE_NOT_APPROVED" => Some(Self::LiveGateNotApproved),
            "PHYSICAL_ENV_MISMATCH_SERVICE" => Some(Self::PhysicalEnvMismatchService),
            _ => None,
        }
    }

    /// Returns the exact wire spelling.
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::ConfigModeNot600 => "CONFIG_MODE_NOT_600",
            Self::LiveGateClosed => "LIVE_GATE_CLOSED",
            Self::LiveGateNotApproved => "LIVE_GATE_NOT_APPROVED",
            Self::PhysicalEnvMismatchService => "PHYSICAL_ENV_MISMATCH_SERVICE",
        }
    }
}

/// Nested `readiness` object of a TW subaccount.
///
/// `ready_for_real_orders` is read only from this object (never from a
/// top-level field); missing `config_mode_600` or `ready_for_real_orders`
/// means not ready.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct TwReadiness {
    /// Subaccount configuration is complete.
    #[serde(default)]
    pub configured: Option<bool>,
    /// Symbol mapping is unique.
    #[serde(default)]
    pub mapping_unique: Option<bool>,
    /// Server is configured for the required config mode 600.
    #[serde(default)]
    pub config_mode_600: Option<bool>,
    /// Physical environment matches the service environment.
    #[serde(default)]
    pub physical_env_matches_service: Option<bool>,
    /// Three-state live gate; unknown/missing/sim bool fails closed.
    #[serde(default, deserialize_with = "deserialize_live_gate_state")]
    pub live_gate: TwLiveGateState,
    /// Raw `ready_for_real_orders` flag (expected `false` today; `true` is an
    /// anomaly signal for the caller).
    #[serde(default)]
    pub ready_for_real_orders: Option<bool>,
    /// Raw reason strings, including unknown future values.
    #[serde(default)]
    pub reasons: Vec<String>,
    /// Unknown fields preserved verbatim.
    #[serde(default, flatten, skip_serializing_if = "Value::is_null")]
    pub extra: Value,
}

impl TwReadiness {
    /// Returns `true` only when `config_mode_600` is explicitly `true`.
    pub fn config_mode_600_ok(&self) -> bool {
        self.config_mode_600 == Some(true)
    }

    /// Returns `true` only when raw `ready_for_real_orders` is `true` **and**
    /// `config_mode_600` is `true`.
    pub fn ready_for_real_orders(&self) -> bool {
        self.ready_for_real_orders == Some(true) && self.config_mode_600_ok()
    }

    /// Returns `true` when raw `ready_for_real_orders` is `true` (anomaly
    /// signal; acting on it is up to the caller).
    pub fn ready_for_real_orders_anomaly(&self) -> bool {
        self.ready_for_real_orders == Some(true)
    }

    /// Returns the parsed three-state live gate.
    pub fn live_gate_state(&self) -> &TwLiveGateState {
        &self.live_gate
    }
}

/// Payload of `GET /api/v1/subaccounts/{id}/readiness`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TwSubaccountReadiness {
    /// Subaccount id echoed by the server.
    pub subaccount_id: String,
    /// Nested readiness block (required).
    pub readiness: TwReadiness,
    /// Top-level live gate, same value as `readiness.live_gate`; fails closed.
    #[serde(default, deserialize_with = "deserialize_live_gate_state")]
    pub live_gate: TwLiveGateState,
    /// Wire `live_orders_blocked`; missing fails closed to blocked.
    #[serde(default)]
    pub live_orders_blocked: Option<bool>,
    /// Unknown fields preserved verbatim.
    #[serde(default, flatten, skip_serializing_if = "Value::is_null")]
    pub extra: Value,
}

impl TwSubaccountReadiness {
    /// Returns wire `live_orders_blocked`; missing fails closed to `true`.
    pub fn live_orders_blocked_or_blocked(&self) -> bool {
        self.live_orders_blocked.unwrap_or(true)
    }

    /// Delegates to [`TwReadiness::ready_for_real_orders`].
    pub fn ready_for_real_orders(&self) -> bool {
        self.readiness.ready_for_real_orders()
    }

    /// Delegates to [`TwReadiness::ready_for_real_orders_anomaly`].
    pub fn ready_for_real_orders_anomaly(&self) -> bool {
        self.readiness.ready_for_real_orders_anomaly()
    }
}

/// Payload of `GET /api/v1/subaccounts`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct TwSubaccountList {
    /// Subaccount list items.
    #[serde(default)]
    pub subaccounts: Vec<TwSubaccount>,
    /// Unknown fields preserved verbatim.
    #[serde(default, flatten, skip_serializing_if = "Value::is_null")]
    pub extra: Value,
}

/// One subaccount list item returned by `GET /api/v1/subaccounts`.
///
/// The top-level `live_gate` here is a plain bool (distinct from the nested
/// [`TwReadiness::live_gate`] three-state enum).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct TwSubaccount {
    /// Subaccount id.
    #[serde(default)]
    pub id: String,
    /// Group id.
    #[serde(default)]
    pub group_id: String,
    /// Role (`sim` / `live`).
    #[serde(default)]
    pub role: String,
    /// Kind (`paper` / `live`).
    #[serde(default)]
    pub kind: String,
    /// Market.
    #[serde(default)]
    pub market: String,
    /// Symbols assigned to the subaccount.
    #[serde(default)]
    pub symbols: Vec<String>,
    /// Route keys assigned to the subaccount.
    #[serde(default)]
    pub route_keys: Vec<String>,
    /// Masked physical account (mask only).
    #[serde(default)]
    pub physical_account_masked: String,
    /// Physical environment.
    #[serde(default)]
    pub physical_env: String,
    /// Ledger name.
    #[serde(default)]
    pub ledger: String,
    /// Top-level live gate bool (separate from the readiness enum).
    #[serde(default)]
    pub live_gate: bool,
    /// Wire `live_orders_blocked`; missing fails closed to blocked.
    #[serde(default)]
    pub live_orders_blocked: Option<bool>,
    /// Subaccount enabled flag.
    #[serde(default)]
    pub enabled: bool,
    /// TWD allocation.
    #[serde(default)]
    pub allocation_twd: f64,
    /// Nested readiness block.
    #[serde(default)]
    pub readiness: TwReadiness,
    /// Unknown fields preserved verbatim.
    #[serde(default, flatten, skip_serializing_if = "Value::is_null")]
    pub extra: Value,
}

impl TwSubaccount {
    /// Returns wire `live_orders_blocked`; missing fails closed to `true`.
    pub fn is_live_orders_blocked(&self) -> bool {
        self.live_orders_blocked.unwrap_or(true)
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn login_response_parses_documented_example() {
        let value: LoginResponse = serde_json::from_value(json!({
            "login": {
                "login_list": [
                    {
                        "account": "S98875005091",
                        "name": "測試用戶",
                        "investor_id": "A123456789"
                    }
                ]
            },
            "account": "S98875005091",
            "name": "測試用戶",
            "investor_id": "A123456789"
        }))
        .unwrap();
        assert_eq!(value.account.as_deref(), Some("S98875005091"));
        assert_eq!(value.login.unwrap().login_list[0].name, "測試用戶");
    }

    #[test]
    fn position_parses_with_unknown_fields() {
        let pos: Position = serde_json::from_value(json!({
            "account": "S1",
            "stk_code": "2330",
            "quantity": 100,
            "future_field": {"x": 1}
        }))
        .unwrap();
        assert_eq!(pos.stk_code.as_deref(), Some("2330"));
        assert_eq!(pos.extra["future_field"]["x"], 1);
    }

    #[test]
    fn order_status_parses_websocket_payload() {
        let status: OrderStatus = serde_json::from_value(json!({
            "client_order_id": "C001",
            "status": "FILLED",
            "order_no": "H00001",
            "trade_date": "2026/08/28",
            "request": {},
            "data": {},
            "last_error": null
        }))
        .unwrap();
        assert_eq!(status.status.as_deref(), Some("FILLED"));
    }

    #[test]
    fn order_updated_promotes_nested_mock_execution_fields() {
        let event: TwEvent = serde_json::from_value(json!({
            "type": "order.updated",
            "data": {
                "client_order_id": "M1",
                "status": "FILLED",
                "data": {
                    "mock": true,
                    "fill_price": 101.0,
                    "filled_qty": 10,
                    "future_field": "preserved"
                }
            }
        }))
        .unwrap();

        match event {
            TwEvent::OrderUpdated(status) => {
                assert_eq!(status.mock, Some(true));
                assert_eq!(status.fill_price, Some(101.0));
                assert_eq!(status.filled_quantity, Some(10.0));
                assert_eq!(status.data.as_ref().unwrap()["filled_qty"], 10);
                assert_eq!(status.data.as_ref().unwrap()["future_field"], "preserved");
            }
            other => panic!("expected order update, got {other:?}"),
        }
    }

    #[test]
    fn order_updated_prefers_explicit_fields_and_accepts_filled_quantity_alias() {
        let event: TwEvent = serde_json::from_value(json!({
            "type": "order.updated",
            "data": {
                "client_order_id": "M2",
                "status": "FILLED",
                "mock": false,
                "fill_price": 99.0,
                "filled_quantity": 2.0,
                "data": {
                    "mock": true,
                    "fill_price": 101.0,
                    "filled_quantity": 10.0
                }
            }
        }))
        .unwrap();

        match event {
            TwEvent::OrderUpdated(status) => {
                assert_eq!(status.mock, Some(false));
                assert_eq!(status.fill_price, Some(99.0));
                assert_eq!(status.filled_quantity, Some(2.0));
            }
            other => panic!("expected order update, got {other:?}"),
        }
    }

    #[test]
    fn order_status_promotes_nested_mock_execution_fields() {
        let event: TwEvent = serde_json::from_value(json!({
            "type": "order.updated",
            "data": {
                "client_order_id": "M1",
                "status": "FILLED",
                "data": {
                    "mock": true,
                    "fill_price": 101.0,
                    "filled_qty": 10,
                    "future_field": "preserved"
                }
            }
        }))
        .unwrap();

        let TwEvent::OrderUpdated(status) = event else {
            panic!("expected order update");
        };
        assert_eq!(status.mock, Some(true));
        assert_eq!(status.fill_price, Some(101.0));
        assert_eq!(status.filled_quantity, Some(10.0));
        assert_eq!(status.data.as_ref().unwrap()["filled_qty"], 10);
        assert_eq!(status.data.as_ref().unwrap()["future_field"], "preserved");
    }

    #[test]
    fn order_status_prefers_explicit_fields_and_accepts_filled_quantity_alias() {
        let event: TwEvent = serde_json::from_value(json!({
            "type": "order.updated",
            "data": {
                "client_order_id": "M2",
                "status": "FILLED",
                "mock": false,
                "fill_price": 99.0,
                "filled_quantity": 2.0,
                "data": {
                    "mock": true,
                    "fill_price": 101.0,
                    "filled_qty": 10.0
                }
            }
        }))
        .unwrap();

        let TwEvent::OrderUpdated(status) = event else {
            panic!("expected order update");
        };
        assert_eq!(status.mock, Some(false));
        assert_eq!(status.fill_price, Some(99.0));
        assert_eq!(status.filled_quantity, Some(2.0));
    }

    #[test]
    fn replace_requests_are_mutually_exclusive() {
        let price = OrderRequest::replace_price("C1", "A", "H1", "2330", "B", 510.0);
        let qty = OrderRequest::replace_quantity("C2", "A", "H1", "2330", "B", 20);
        assert_eq!(price.action, OrderAction::Replace);
        assert!(price.new_price.is_some());
        assert!(price.new_quantity.is_none());
        assert!(qty.new_price.is_none());
        assert!(qty.new_quantity.is_some());
    }

    #[test]
    fn quote_subscription_serializes_documented_body() {
        let sub = QuoteSubscription {
            r#type: QuoteType::FiveTick,
            symbols: vec!["2330".to_owned(), "2885".to_owned()],
            account: Some("S98875005091".to_owned()),
            market_type: Some("TWSE".to_owned()),
            index_flag: Some(7),
        };
        let json = serde_json::to_value(&sub).unwrap();
        assert_eq!(json["type"], "five_tick");
        assert_eq!(json["symbols"][0], "2330");
        assert_eq!(json["index_flag"], 7);
    }

    #[test]
    fn recovery_resolve_request_serializes_optional_fields_only() {
        let req = RecoveryResolveRequest::new("FILLED")
            .order_no("H00001")
            .trade_date("2026/08/28")
            .source("stock_orders")
            .note("人工確認");
        let json = serde_json::to_value(req).unwrap();
        assert_eq!(json["status"], "FILLED");
        assert_eq!(json["source"], "stock_orders");
        assert!(json.get("order_no").is_some());
    }

    #[test]
    fn tw_event_parses_known_types() {
        let event: TwEvent = serde_json::from_value(json!({
            "type": "order.updated",
            "data": {"client_order_id": "C001", "status": "FILLED"}
        }))
        .unwrap();
        assert!(matches!(event, TwEvent::OrderUpdated(_)));

        let event: TwEvent = serde_json::from_value(json!({
            "type": "welcome",
            "message": "connected"
        }))
        .unwrap();
        assert!(matches!(event, TwEvent::Welcome { message: Some(m) } if m == "connected"));

        let event: TwEvent = serde_json::from_value(json!({
            "type": "quote.updated",
            "data": {"stk_code": "2330"}
        }))
        .unwrap();
        assert!(matches!(event, TwEvent::QuoteUpdated(_)));
    }

    #[test]
    fn tw_event_unknown_type_is_preserved() {
        let event: TwEvent = serde_json::from_value(json!({
            "type": "future.event",
            "data": {"hello": 1}
        }))
        .unwrap();
        assert!(matches!(
            event,
            TwEvent::Unknown { type_name, data } if type_name == "future.event" && data["hello"] == 1
        ));
    }

    #[test]
    fn tw_a_share_only_events_remain_unknown() {
        for type_name in ["mock.account_changed", "ws.lagged"] {
            let event: TwEvent = serde_json::from_value(json!({
                "type": type_name,
                "data": {"skipped": 3}
            }))
            .unwrap();
            match event {
                TwEvent::Unknown {
                    type_name: actual,
                    data,
                } => {
                    assert_eq!(actual, type_name);
                    assert_eq!(data["skipped"], 3);
                }
                other => panic!("TW must not invent A-only event support: {other:?}"),
            }
        }
    }

    #[test]
    fn tw_unknown_a_share_only_events_convert_to_unified_unknown() {
        let event: TwEvent = serde_json::from_value(json!({
            "type": "ws.lagged",
            "data": {"skipped": 3}
        }))
        .unwrap();
        assert!(matches!(
            crate::types::BrokerEvent::from(event),
            crate::types::BrokerEvent::Unknown { type_name, data, .. }
                if type_name == "ws.lagged" && data["skipped"] == 3
        ));
    }

    #[test]
    fn tw_event_converts_to_unified_broker_event() {
        let event: TwEvent = serde_json::from_value(json!({
            "type": "order.updated",
            "data": {"client_order_id": "C1", "status": "FILLED"}
        }))
        .unwrap();
        let unified: crate::types::BrokerEvent = event.into();
        assert!(matches!(
            unified,
            crate::types::BrokerEvent::OrderUpdated { .. }
        ));

        let unknown: TwEvent = serde_json::from_value(json!({
            "type": "future.event",
            "data": {"hello": 1}
        }))
        .unwrap();
        let unified: crate::types::BrokerEvent = unknown.into();
        match unified {
            crate::types::BrokerEvent::Unknown {
                type_name,
                data,
                timestamp_ms,
            } => {
                assert_eq!(type_name, "future.event");
                assert_eq!(data["hello"], 1);
                assert_eq!(timestamp_ms, None);
            }
            _ => panic!("expected unknown"),
        }
    }

    #[test]
    fn mock_account_init_request_serializes_server_shape() {
        let request = MockAccountInitRequest {
            account: "MOCK-TEST".to_owned(),
            cash: 100000.0,
            positions: vec![MockPositionInit {
                stk_code: "2330".to_owned(),
                quantity: 1000,
                avg_price: Some(99.5),
            }],
        };
        assert_eq!(
            serde_json::to_string(&request).unwrap(),
            r#"{"account":"MOCK-TEST","cash":100000.0,"positions":[{"stk_code":"2330","quantity":1000,"avg_price":99.5}]}"#
        );

        let bare = MockAccountInitRequest {
            account: "MOCK-TEST".to_owned(),
            cash: 0.0,
            positions: Vec::new(),
        };
        assert_eq!(
            serde_json::to_string(&bare).unwrap(),
            r#"{"account":"MOCK-TEST","cash":0.0,"positions":[]}"#
        );
    }

    #[test]
    fn mock_account_parses_server_shape() {
        let account: MockAccount = serde_json::from_value(json!({
            "account": "MOCK-TEST",
            "cash": 90000.0,
            "positions": {
                "2330": {"quantity": 1000, "avg_price": 99.5}
            },
            "active": true,
            "created_at": "2026-09-12T04:31:38.040000+00:00",
            "updated_at": "2026-09-12T05:00:00.000000+00:00"
        }))
        .unwrap();
        assert_eq!(account.account, "MOCK-TEST");
        assert_eq!(account.cash, 90000.0);
        assert!(account.active);
        assert_eq!(account.created_at, "2026-09-12T04:31:38.040000+00:00");
        // `positions` is a code -> position map and is passed through as-is so
        // a server-side shape change can never break parsing.
        assert_eq!(account.positions["2330"]["quantity"], 1000);
        assert_eq!(account.positions["2330"]["avg_price"], 99.5);
    }

    #[test]
    fn mock_account_tolerates_the_deactivate_fallback_payload() {
        // `deactivate_mock_account` falls back to `{account, active}` when the
        // row cannot be re-read; every other field must default rather than
        // fail the whole decode.
        let account: MockAccount = serde_json::from_value(json!({
            "account": "MOCK-TEST",
            "active": false
        }))
        .unwrap();
        assert_eq!(account.account, "MOCK-TEST");
        assert!(!account.active);
        assert_eq!(account.cash, 0.0);
        assert!(account.positions.is_null());
        assert_eq!(account.created_at, "");
        assert_eq!(account.updated_at, "");
    }

    #[test]
    fn mock_account_namespace_check_matches_the_server_regex() {
        for valid in ["MOCK-TEST", "MOCK-1", "MOCK-a.b_c-d", "MOCK-ABC123"] {
            assert!(is_mock_account(valid), "{valid} should be accepted");
        }

        for invalid in [
            "",
            "MOCK-",
            "MOCK",
            "mock-test",
            "MOCK- test",
            "MOCK--test",
            "S98875005091",
            "MOCK-test/../x",
        ] {
            assert!(!is_mock_account(invalid), "{invalid} should be rejected");
        }
    }

    #[test]
    fn order_record_real_wire_shape_keeps_nested_and_semantic_fields_in_extra() {
        // Shape returned by tw_server `GET /api/v1/orders/{client_order_id}`
        // after `attach_order_semantics`: top-level `filled_qty`/`remaining_qty`
        // and semantic flags, with the order details nested under request/data.
        let record: OrderRecord = serde_json::from_value(json!({
            "client_order_id": "TW-WIRE-1",
            "status": "PARTIALLY_FILLED",
            "order_no": "H00001",
            "trade_date": "2026/12/28",
            "account": "S1",
            "stk_code": "2330",
            "side": "B",
            "request": {"stk_code": "2330", "quantity": 5.0, "price": 100.0},
            "data": {"filled_qty": 2, "remaining_qty": 3, "avg_price": 99.5},
            "quantity": 5.0,
            "price": 100.0,
            "filled_qty": 2,
            "remaining_qty": 3,
            "cancel_qty": 0,
            "avg_price": 99.5,
            "is_final": false,
            "status_semantic": "partial",
            "can_cancel": true,
            "can_replace": true,
            "needs_manual_review": false
        }))
        .unwrap();
        assert_eq!(record.filled_quantity, Some(2.0));
        assert_eq!(record.filled_quantity_value(), Some(2.0));
        assert_eq!(record.remaining_quantity(5.0), Some(3.0));
        assert_eq!(record.filled_delta(1.0), Some(1.0));
        assert_eq!(record.state(), Some(TwOrderState::PartiallyFilled));
        assert_eq!(
            record.extra["request"]["quantity"],
            json!(5.0),
            "nested request must be preserved in extra"
        );
        assert_eq!(record.extra["data"]["remaining_qty"], json!(3));
        assert_eq!(record.extra["remaining_qty"], json!(3));
        assert_eq!(record.extra["is_final"], json!(false));
        assert_eq!(record.extra["status_semantic"], json!("partial"));
        assert_eq!(record.extra["can_cancel"], json!(true));
        assert_eq!(record.extra["can_replace"], json!(true));
        assert_eq!(record.extra["needs_manual_review"], json!(false));

        // Explicit `filled_quantity` wins when both spellings are present.
        let both: OrderRecord =
            serde_json::from_value(json!({"filled_quantity": 4.0, "filled_qty": 2})).unwrap();
        assert_eq!(both.filled_quantity, Some(4.0));
        // Unknown/missing status fails closed.
        assert_eq!(both.state(), None);
        assert!(!both.is_final());
        assert!(!both.is_partially_filled());
    }
}
