//! Strongly-typed models for the A-share (同花顺) server API.
//!
//! The A server documents fewer example payloads than the TW server. All
//! response models therefore use `#[serde(default)]` and keep unknown fields
//! in `extra` so server additions do not break parsing.

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::types::{HealthProbe, MarketFeedHealth, OrderFailure, RefreshError};

/// A query response that may have been served from a local cache snapshot.
///
/// The A server can downgrade a failed read to the most recent local snapshot
/// and mark the response with `from_cache` and `cached_at`. This type preserves
/// those markers; callers can inspect `from_cache` to decide how fresh the data
/// is.
#[derive(Debug, Clone, PartialEq)]
pub struct Cached<T> {
    /// The actual response payload (account, positions, orders, etc.).
    pub data: T,
    /// `true` when this response was served from a local cache snapshot.
    pub from_cache: bool,
    /// `true` when the server explicitly marked the cached snapshot as stale.
    /// `None` means the response did not carry the marker (bare responses).
    pub stale: Option<bool>,
    /// When the cache snapshot was taken, if the server sent it.
    ///
    /// The A server sends an epoch-millisecond JSON number; the client
    /// normalizes it to its decimal string form. String values (legacy
    /// decimal/ISO-8601 formats) are preserved verbatim; any other shape
    /// (null, float, bool, object, array) becomes `None`.
    pub cached_at: Option<String>,
}

/// Normalizes a `cached_at` JSON value to the string contract.
///
/// Numbers are converted to their decimal string representation (integers
/// only); strings are preserved verbatim; everything else becomes `None`.
fn parse_cached_at(value: Option<&Value>) -> Option<String> {
    match value? {
        Value::String(text) => Some(text.clone()),
        Value::Number(number) => number
            .as_u64()
            .map(|v| v.to_string())
            .or_else(|| number.as_i64().map(|v| v.to_string())),
        _ => None,
    }
}

impl<T> Cached<T> {
    /// Maps the payload while preserving cache metadata.
    pub fn map<U>(self, f: impl FnOnce(T) -> U) -> Cached<U> {
        Cached {
            data: f(self.data),
            from_cache: self.from_cache,
            stale: self.stale,
            cached_at: self.cached_at,
        }
    }
}

impl<'de, T> Deserialize<'de> for Cached<T>
where
    T: Deserialize<'de>,
{
    fn deserialize<D>(deserializer: D) -> std::result::Result<Self, D::Error>
    where
        D: serde::Deserializer<'de>,
    {
        let mut value = Value::deserialize(deserializer)?;
        let from_cache = value
            .get("from_cache")
            .and_then(Value::as_bool)
            .unwrap_or(false);
        let stale = value.get("stale").and_then(Value::as_bool);
        let cached_at = parse_cached_at(value.get("cached_at"));

        // Support both a bare response (`{ ...fields... }`) and a wrapped
        // response (`{ "data": {...}, "from_cache": true }` or
        // `{ "data": {...}, "cached_at": ... }` without `from_cache`).
        if value.get("data").is_some()
            && (value.get("from_cache").is_some() || value.get("cached_at").is_some())
        {
            let data_value = value
                .get("data")
                .cloned()
                .unwrap_or_else(|| Value::Object(Default::default()));
            let data = T::deserialize(data_value).map_err(serde::de::Error::custom)?;
            return Ok(Cached {
                data,
                from_cache,
                stale,
                cached_at,
            });
        }

        if let Value::Object(map) = &mut value {
            map.remove("from_cache");
            map.remove("stale");
            map.remove("cached_at");
        }
        let data = T::deserialize(value).map_err(serde::de::Error::custom)?;
        Ok(Cached {
            data,
            from_cache,
            stale,
            cached_at,
        })
    }
}

/// Funds / account summary returned by `GET /v1/account`.
#[derive(Debug, Clone, Deserialize, PartialEq)]
pub struct AccountFunds {
    /// Account identifier, if present.
    #[serde(default)]
    pub account: Option<String>,
    /// Total assets.
    #[serde(default)]
    pub total_asset: Option<f64>,
    /// Available cash.
    #[serde(default)]
    pub available: Option<f64>,
    /// Current market value of positions (`total_market_value` on the wire).
    #[serde(default, alias = "total_market_value")]
    pub market_value: Option<f64>,
    /// Frozen or reserved amount.
    #[serde(default)]
    pub frozen: Option<f64>,
    /// Cash balance (`cash_balance` on the wire).
    #[serde(default, alias = "cash_balance")]
    pub cash: Option<f64>,
    /// Withdrawable cash.
    #[serde(default)]
    pub withdrawable: Option<f64>,
    /// Cumulative realized profit/loss.
    #[serde(default)]
    pub total_pnl: Option<f64>,
    /// Profit/loss for the current trading day.
    #[serde(default)]
    pub day_pnl: Option<f64>,
    /// Currency.
    #[serde(default)]
    pub currency: Option<String>,
    /// Last update time.
    #[serde(default)]
    pub updated_at: Option<String>,
    /// Unknown response fields.
    #[serde(default, flatten, skip_serializing_if = "Value::is_null")]
    pub extra: Value,
}

/// A stock position returned by `GET /v1/positions`.
#[derive(Debug, Clone, Deserialize, PartialEq)]
pub struct Position {
    /// Account that owns the position.
    #[serde(default)]
    pub account: Option<String>,
    /// Stock symbol/code, e.g. `512100`.
    #[serde(default)]
    pub symbol: Option<String>,
    /// Stock name.
    #[serde(default)]
    pub name: Option<String>,
    /// Total quantity (`total` on the wire).
    #[serde(default, alias = "total")]
    pub quantity: Option<f64>,
    /// Tradable quantity (`available` on the wire).
    #[serde(default, alias = "available")]
    pub available_quantity: Option<f64>,
    /// Cost price (`cost` on the wire).
    #[serde(default, alias = "cost")]
    pub cost_price: Option<f64>,
    /// Last price (`current_price` on the wire).
    #[serde(default, alias = "current_price")]
    pub last_price: Option<f64>,
    /// Market price. The A server does not send this key; unified callers fall
    /// back to [`Self::last_price`] instead of adding an alias here.
    #[serde(default)]
    pub market_price: Option<f64>,
    /// Market value.
    #[serde(default)]
    pub market_value: Option<f64>,
    /// Today's position (今仓): bought today and not yet T+1 tradable.
    #[serde(default)]
    pub today_qty: Option<f64>,
    /// Yesterday's position (昨仓): base position from previous trading days.
    #[serde(default)]
    pub yesterday_qty: Option<f64>,
    /// Profit/loss amount.
    #[serde(default)]
    pub pnl: Option<f64>,
    /// Profit/loss ratio.
    #[serde(default)]
    pub pnl_ratio: Option<f64>,
    /// Last update time.
    #[serde(default)]
    pub updated_at: Option<String>,
    /// Unknown response fields.
    #[serde(default, flatten, skip_serializing_if = "Value::is_null")]
    pub extra: Value,
}

/// An order record returned by the order list/detail endpoints.
#[derive(Debug, Clone, Deserialize, PartialEq)]
pub struct Order {
    /// Client-generated idempotency key.
    #[serde(default)]
    pub client_order_id: Option<String>,
    /// Broker order number (`contract_id` on the wire).
    #[serde(default, alias = "contract_id")]
    pub order_no: Option<String>,
    /// Stock symbol/code.
    #[serde(default)]
    pub symbol: Option<String>,
    /// Stock name.
    #[serde(default)]
    pub name: Option<String>,
    /// Side, e.g. `buy` or `sell`.
    #[serde(default)]
    pub side: Option<String>,
    /// Order price.
    #[serde(default)]
    pub price: Option<f64>,
    /// Order quantity.
    #[serde(default)]
    pub quantity: Option<f64>,
    /// Filled quantity.
    #[serde(default)]
    pub filled_quantity: Option<f64>,
    /// Whether this record was filled by the GUI-backed mock path.
    #[serde(default)]
    pub mock: Option<bool>,
    /// The server-side mock account this order settled against; `None` for
    /// real or dry-run orders and for servers that predate named accounts.
    #[serde(default)]
    pub account: Option<String>,
    /// Simulated or broker-reported execution price (`filled_price` on the
    /// panel, `fill_price` on local order records).
    #[serde(default, alias = "filled_price")]
    pub fill_price: Option<f64>,
    /// Execution time of the fill (epoch ms).
    #[serde(default)]
    pub filled_at_ms: Option<u64>,
    /// Order status/message text (panel status is the raw Chinese text; local
    /// records use the server's English enum).
    #[serde(default)]
    pub status: Option<String>,
    /// Server-authoritative finality flag (M13-3 additive).
    ///
    /// Local order record responses and THS panel rows from a_server M16 carry
    /// `is_final: bool`; older servers omit it (`None`). When present it takes
    /// precedence over status-string inference (including Chinese panel text),
    /// so a live `Filled` (working) and a mock `Filled` (terminal) are never
    /// conflated. See [`Order::is_final`].
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub is_final: Option<bool>,
    /// Server-provided message, if any.
    #[serde(default)]
    pub message: Option<String>,
    /// Whether this was a dry-run submission.
    #[serde(default)]
    pub dry_run: Option<bool>,
    /// Creation time as a human-readable string (no longer sent by the server;
    /// kept for compatibility).
    #[serde(default)]
    pub created_at: Option<String>,
    /// Last update time as a human-readable string (no longer sent by the
    /// server; kept for compatibility).
    #[serde(default)]
    pub updated_at: Option<String>,
    /// Creation time (epoch ms) from local order records.
    #[serde(default)]
    pub created_at_ms: Option<u64>,
    /// Last update time (epoch ms) from local order records.
    #[serde(default)]
    pub updated_at_ms: Option<u64>,
    /// Explicit local trading-day key (`YYYY-MM-DD`).
    #[serde(default)]
    pub trading_day: Option<String>,
    /// Panel order date (for example `20260826`).
    #[serde(default)]
    pub order_date: Option<String>,
    /// Panel order time (for example `09:00:00`).
    #[serde(default)]
    pub order_time: Option<String>,
    /// Machine-readable failure classification for rejected/failed orders.
    #[serde(default)]
    pub failure: Option<OrderFailure>,
    /// Epoch ms when the last cancel was requested.
    #[serde(default)]
    pub cancel_requested_at_ms: Option<u64>,
    /// Cancel lifecycle state: `requested` / `confirmed` / `failed` /
    /// `need_manual_review`.
    #[serde(default)]
    pub cancel_status: Option<String>,
    /// Cancel lifecycle message.
    #[serde(default)]
    pub cancel_message: Option<String>,
    /// Number of cancel attempts so far.
    #[serde(default)]
    pub cancel_attempt_count: Option<u32>,
    /// Epoch ms when the last replace was requested.
    #[serde(default)]
    pub replace_requested_at_ms: Option<u64>,
    /// Replace lifecycle state: `requested` / `confirmed` / `failed` /
    /// `need_manual_review`.
    #[serde(default)]
    pub replace_status: Option<String>,
    /// Replace lifecycle message.
    #[serde(default)]
    pub replace_message: Option<String>,
    /// Number of replace attempts so far.
    #[serde(default)]
    pub replace_attempt_count: Option<u32>,
    /// Original price before the last successful replace.
    #[serde(default)]
    pub previous_price: Option<f64>,
    /// Original quantity before the last successful replace.
    #[serde(default)]
    pub previous_quantity: Option<f64>,
    /// Cancel reason echoed by `POST /v1/orders/{id}/cancel`.
    #[serde(default)]
    pub reason: Option<String>,
    /// Unknown response fields.
    #[serde(default, flatten, skip_serializing_if = "Value::is_null")]
    pub extra: Value,
}

/// Semantic order state, independent of the wire representation.
///
/// The A server reports two different status vocabularies: local order records
/// use an English enum, while the THS order panel sends raw Chinese text. The
/// server's engine names are counter-intuitive: `Confirmed` means *filled* and
/// `Filled` means *working* on the live path (submitted, possibly partially
/// filled). On the mock path (`mock: true`) the server fills immediately, so
/// wire `Filled` is the filled terminal state instead.
///
/// `Order::state` maps both vocabularies onto this enum; unknown or empty
/// status strings return `None`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OrderState {
    /// Submitted locally, not yet sent to the broker.
    Pending,
    /// The broker is accepting the order.
    Filling,
    /// Working: submitted, unfilled or partially filled (server `Filled` when
    /// not a mock order).
    Working,
    /// Partially filled, still open (panel `部分成交`/`部成`).
    PartiallyFilled,
    /// Fully filled (server `Confirmed`, mock `Filled`, panel `已成`).
    Filled,
    /// Cancellation requested, not yet confirmed (panel `待撤`).
    PendingCancel,
    /// Cancelled.
    Cancelled,
    /// Voided / invalid order (panel `已废`/`废单`).
    Void,
    /// Rejected by the broker or risk checks.
    Rejected,
    /// Failed.
    Failed,
    /// Needs a human to review the execution state.
    NeedManualReview,
}

/// A fill recorded by the M17 resting mock matching engine.
#[derive(Debug, Clone, Deserialize, PartialEq)]
pub struct RestingMockFill {
    /// One-based sequence number within the order.
    pub seq: u64,
    /// Execution price.
    pub price: f64,
    /// Quantity executed in this fill.
    pub quantity: f64,
    /// Execution time in epoch milliseconds.
    pub filled_at_ms: u64,
}

/// Typed live-order fill entry (M14, a_server M18 `fills[]`).
///
/// Alias of [`RestingMockFill`]; the wire shape
/// `{seq, price, quantity, filled_at_ms}` is identical.
pub type OrderFill = RestingMockFill;

/// Machine-readable order status semantics sent by a_server M16+ as
/// `status_semantic` (M14).
///
/// Exact snake_case on the wire; unknown values never decode.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OrderStatusSemantic {
    /// Submitted locally, not yet sent to the broker.
    Pending,
    /// The broker is accepting the order.
    Filling,
    /// Working: submitted, unfilled or partially filled.
    Working,
    /// Partially filled, still open.
    PartiallyFilled,
    /// Fully filled (terminal).
    Filled,
    /// Rejected by the broker or risk checks (terminal).
    Rejected,
    /// Failed (terminal).
    Failed,
    /// Cancelled (terminal).
    Cancelled,
    /// Needs a human to review the execution state.
    NeedManualReview,
}

impl OrderStatusSemantic {
    /// Parses the exact snake_case wire value. Case-sensitive; unknown
    /// values return `None`.
    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "pending" => Some(Self::Pending),
            "filling" => Some(Self::Filling),
            "working" => Some(Self::Working),
            "partially_filled" => Some(Self::PartiallyFilled),
            "filled" => Some(Self::Filled),
            "rejected" => Some(Self::Rejected),
            "failed" => Some(Self::Failed),
            "cancelled" => Some(Self::Cancelled),
            "need_manual_review" => Some(Self::NeedManualReview),
            _ => None,
        }
    }

    /// Returns the snake_case wire value.
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Pending => "pending",
            Self::Filling => "filling",
            Self::Working => "working",
            Self::PartiallyFilled => "partially_filled",
            Self::Filled => "filled",
            Self::Rejected => "rejected",
            Self::Failed => "failed",
            Self::Cancelled => "cancelled",
            Self::NeedManualReview => "need_manual_review",
        }
    }

    /// Returns `true` only for the terminal semantics (`filled`, `rejected`,
    /// `failed`, `cancelled`).
    pub fn is_final(&self) -> bool {
        matches!(
            self,
            Self::Filled | Self::Rejected | Self::Failed | Self::Cancelled
        )
    }
}

pub(crate) fn sync_receipt_error(source: &str) -> crate::Error {
    crate::Error::Decode {
        body: String::new(),
        source: format!("invalid sync receipt: {source}"),
    }
}

/// A scope-checked M17 resting mock order returned by GET or match.
#[derive(Debug, Clone, PartialEq)]
pub struct RestingMockOrder {
    /// Client-generated order key.
    pub client_order_id: String,
    /// Explicit simulated account reported by M17.
    pub account: String,
    /// Stock symbol.
    pub symbol: String,
    /// Parent key if the order was submitted with one.
    pub parent_id: Option<String>,
    /// Cumulative filled quantity, including every matching pass.
    pub filled_quantity: f64,
    /// Fills in sequence order.
    pub fills: Vec<RestingMockFill>,
    state: OrderState,
    is_final: bool,
}

pub(crate) struct RestingMockExecution {
    state: OrderState,
    is_final: bool,
    filled_quantity: f64,
    fills: Vec<RestingMockFill>,
}

impl RestingMockOrder {
    /// Returns the typed order state. M17 `Confirmed` maps to `Filled`.
    pub fn state(&self) -> OrderState {
        self.state
    }

    /// Returns the server's terminal-state flag.
    pub fn is_final(&self) -> bool {
        self.is_final
    }

    pub(crate) fn from_record(order: Order) -> crate::Result<Self> {
        let execution = order.resting_execution()?;
        let parent_id = match order.extra.get("parent_id") {
            None | Some(Value::Null) => None,
            Some(Value::String(parent)) if !parent.trim().is_empty() => Some(parent.clone()),
            _ => return Err(resting_receipt_error("invalid parent_id")),
        };
        let (Some(client_order_id), Some(account), Some(symbol)) =
            (order.client_order_id, order.account, order.symbol)
        else {
            return Err(resting_receipt_error("missing order scope"));
        };
        Ok(Self {
            client_order_id,
            account,
            symbol,
            parent_id,
            filled_quantity: execution.filled_quantity,
            fills: execution.fills,
            state: execution.state,
            is_final: execution.is_final,
        })
    }
}

pub(crate) fn resting_receipt_error(source: &str) -> crate::Error {
    crate::Error::Decode {
        body: String::new(),
        source: format!("invalid resting mock receipt: {source}"),
    }
}

impl Order {
    pub(crate) fn validate_resting_scope(
        &self,
        expected_id: Option<&str>,
        expected_symbol: Option<&str>,
        expected_account: Option<&str>,
    ) -> crate::Result<()> {
        if self.mock != Some(true)
            || self.dry_run != Some(false)
            || self.extra["mock_execution"].as_str() != Some("resting")
        {
            return Err(resting_receipt_error("expected a resting mock order"));
        }
        if !matches!(self.client_order_id.as_deref(), Some(id) if
            !id.trim().is_empty() && expected_id.is_none_or(|expected| expected == id))
            || !matches!(self.symbol.as_deref(), Some(symbol) if
                !symbol.trim().is_empty() && expected_symbol.is_none_or(|expected| expected == symbol))
            || expected_account.is_some_and(|expected| self.account.as_deref() != Some(expected))
        {
            return Err(resting_receipt_error("unexpected order scope"));
        }
        Ok(())
    }

    pub(crate) fn resting_execution(&self) -> crate::Result<RestingMockExecution> {
        // M17 uses this absolute tolerance for matching and replacement.
        const QTY_EPS: f64 = 1e-9;

        let (state, is_final) = match self.status.as_deref() {
            Some("Working") => (OrderState::Working, false),
            Some("PartiallyFilled") => (OrderState::PartiallyFilled, false),
            Some("Confirmed") => (OrderState::Filled, true),
            Some("Cancelled") => (OrderState::Cancelled, true),
            _ => return Err(resting_receipt_error("unknown resting order status")),
        };
        if self.is_final != Some(is_final) {
            return Err(resting_receipt_error("missing or inconsistent is_final"));
        }
        let Some(filled_quantity) = self
            .filled_quantity
            .filter(|qty| qty.is_finite() && *qty >= 0.0)
        else {
            return Err(resting_receipt_error("invalid filled_quantity"));
        };
        let Some(quantity) = self.quantity.filter(|qty| qty.is_finite() && *qty > 0.0) else {
            return Err(resting_receipt_error("invalid quantity"));
        };
        let fills = self.decode_fills()?;
        if (filled_quantity == 0.0) != fills.is_empty()
            || fills.iter().enumerate().any(|(index, fill)| {
                fill.seq != index as u64 + 1
                    || !fill.price.is_finite()
                    || fill.price <= 0.0
                    || !fill.quantity.is_finite()
                    || fill.quantity <= 0.0
            })
        {
            return Err(resting_receipt_error("invalid fill history"));
        }
        let total: f64 = fills.iter().map(|fill| fill.quantity).sum();
        // Allow rounding from decimal JSON and binary summation at large quantities.
        let fill_tolerance = QTY_EPS.max(4.0 * f64::EPSILON * total.max(filled_quantity));
        if !total.is_finite() || (total - filled_quantity).abs() > fill_tolerance {
            return Err(resting_receipt_error(
                "fill history disagrees with filled_quantity",
            ));
        }
        let consistent = match state {
            OrderState::Working => filled_quantity == 0.0,
            // M17 can replace a partially filled order down to the filled
            // quantity and retain its existing status.
            OrderState::PartiallyFilled => filled_quantity > 0.0,
            OrderState::Filled => filled_quantity > 0.0 && filled_quantity + QTY_EPS >= quantity,
            OrderState::Cancelled => true,
            _ => false,
        };
        if !consistent || filled_quantity > quantity + QTY_EPS {
            return Err(resting_receipt_error("state and order quantities disagree"));
        }
        Ok(RestingMockExecution {
            state,
            is_final,
            filled_quantity,
            fills,
        })
    }

    fn decode_fills(&self) -> crate::Result<Vec<RestingMockFill>> {
        match self.extra.get("fills") {
            None => Ok(Vec::new()),
            Some(value) => {
                Vec::deserialize(value).map_err(|_| resting_receipt_error("malformed fills"))
            }
        }
    }

    /// Validates the shared M15 scoped cancel/replace receipt fields.
    ///
    /// M20 success responses do not carry `mock` / `dry_run` /
    /// `mock_execution` / `symbol` / `account` / `parent_id`; only the fields
    /// actually returned are checked. Returns the expected terminal flag.
    fn validate_resting_scoped_receipt_common(
        &self,
        requested_client_order_id: &str,
    ) -> crate::Result<bool> {
        if self.client_order_id.as_deref() != Some(requested_client_order_id) {
            return Err(resting_receipt_error("client_order_id mismatch"));
        }
        let (expected_semantic, is_final) = match self.status.as_deref() {
            Some("Working") => ("working", false),
            Some("PartiallyFilled") => ("partially_filled", false),
            Some("Confirmed") => ("filled", true),
            Some("Cancelled") => ("cancelled", true),
            _ => return Err(resting_receipt_error("unknown resting order status")),
        };
        if self.extra.get("status_semantic").and_then(Value::as_str) != Some(expected_semantic) {
            return Err(resting_receipt_error(
                "missing or inconsistent status_semantic",
            ));
        }
        if self.is_final != Some(is_final) {
            return Err(resting_receipt_error("missing or inconsistent is_final"));
        }
        match self.extra.get("fills") {
            None => {}
            Some(raw) => {
                let items = raw
                    .as_array()
                    .ok_or_else(|| resting_receipt_error("fills must be an array"))?;
                for (index, item) in items.iter().enumerate() {
                    let fill: RestingMockFill = serde_json::from_value(item.clone())
                        .map_err(|_| resting_receipt_error("malformed fills"))?;
                    if fill.seq != index as u64 + 1 {
                        return Err(resting_receipt_error("fill seq must be contiguous from 1"));
                    }
                    if !fill.price.is_finite() || fill.price <= 0.0 {
                        return Err(resting_receipt_error(
                            "fill price must be finite and positive",
                        ));
                    }
                    if !fill.quantity.is_finite() || fill.quantity <= 0.0 {
                        return Err(resting_receipt_error(
                            "fill quantity must be finite and positive",
                        ));
                    }
                }
            }
        }
        Ok(is_final)
    }

    /// Validates an M20 scoped resting mock cancel receipt (fail-closed).
    ///
    /// The cancel path only accepts terminal statuses (`Cancelled` /
    /// `Confirmed`); any violation maps to [`crate::Error::Decode`].
    pub(crate) fn validate_resting_cancel_receipt(
        &self,
        requested_client_order_id: &str,
    ) -> crate::Result<()> {
        let is_final = self.validate_resting_scoped_receipt_common(requested_client_order_id)?;
        if !is_final {
            return Err(resting_receipt_error(
                "cancel receipt must be in a terminal state",
            ));
        }
        Ok(())
    }

    /// Validates an M20 scoped resting mock replace receipt (fail-closed).
    ///
    /// In addition to the shared fields, the receipt must carry a positive
    /// `price` / `quantity` echoing the requested values and
    /// `replace_status == "confirmed"`.
    pub(crate) fn validate_resting_replace_receipt(
        &self,
        requested_client_order_id: &str,
        request: &ReplaceRequest,
    ) -> crate::Result<()> {
        self.validate_resting_scoped_receipt_common(requested_client_order_id)?;
        let price = self
            .price
            .filter(|price| price.is_finite() && *price > 0.0)
            .ok_or_else(|| resting_receipt_error("invalid price"))?;
        let quantity = self
            .quantity
            .filter(|quantity| quantity.is_finite() && *quantity > 0.0)
            .ok_or_else(|| resting_receipt_error("invalid quantity"))?;
        if self.replace_status.as_deref() != Some("confirmed") {
            return Err(resting_receipt_error("replace_status must be confirmed"));
        }
        if let Some(new_price) = request.new_price {
            if price != new_price {
                return Err(resting_receipt_error("price does not match request"));
            }
        }
        if let Some(new_quantity) = request.new_quantity {
            if quantity != new_quantity as f64 {
                return Err(resting_receipt_error("quantity does not match request"));
            }
        }
        Ok(())
    }

    /// Returns typed M17 fill entries from the legacy order's extra fields.
    ///
    /// Missing or malformed fill histories return an empty vector. The
    /// dedicated resting endpoints validate the history before returning.
    pub fn fills(&self) -> Vec<RestingMockFill> {
        self.decode_fills().unwrap_or_default()
    }

    /// Returns the typed M14 `status_semantic` value from `extra`.
    ///
    /// Missing, non-string or unknown values return `None` (never guessed).
    /// The raw `status_semantic` stays in [`Self::extra`].
    pub fn status_semantic_kind(&self) -> Option<OrderStatusSemantic> {
        self.extra
            .get("status_semantic")
            .and_then(Value::as_str)
            .and_then(OrderStatusSemantic::parse)
    }

    /// Validates an a_server M18 `POST /v1/orders/{id}/sync` receipt.
    ///
    /// Fail-closed: any missing, malformed or contradictory field returns
    /// [`crate::Error::Decode`]; an unvalidated receipt is never returned.
    pub(crate) fn validate_sync_receipt(
        &self,
        requested_client_order_id: &str,
    ) -> crate::Result<()> {
        if requested_client_order_id.is_empty()
            || self.client_order_id.as_deref() != Some(requested_client_order_id)
        {
            return Err(sync_receipt_error("client_order_id mismatch"));
        }
        if self.mock != Some(false) {
            return Err(sync_receipt_error("expected a real (mock=false) order"));
        }
        if self.dry_run == Some(true) {
            return Err(sync_receipt_error("dry_run order in sync receipt"));
        }
        if !matches!(self.symbol.as_deref(), Some(symbol) if !symbol.trim().is_empty()) {
            return Err(sync_receipt_error("missing or blank symbol"));
        }
        let semantic = self
            .extra
            .get("status_semantic")
            .and_then(Value::as_str)
            .and_then(OrderStatusSemantic::parse)
            .ok_or_else(|| sync_receipt_error("missing or unknown status_semantic"))?;
        let Some(is_final) = self.is_final else {
            return Err(sync_receipt_error("missing is_final"));
        };
        if is_final != semantic.is_final() {
            return Err(sync_receipt_error(
                "is_final disagrees with status_semantic",
            ));
        }

        let fills = self.decode_sync_fills()?;
        let total_quantity: f64 = fills.iter().map(|fill| fill.quantity).sum();
        if !total_quantity.is_finite() {
            return Err(sync_receipt_error("invalid fill quantities"));
        }
        match self.filled_quantity {
            None => {
                if !fills.is_empty() {
                    return Err(sync_receipt_error(
                        "missing filled_quantity for non-empty fills",
                    ));
                }
            }
            Some(quantity) => {
                if !quantity.is_finite() || quantity < 0.0 {
                    return Err(sync_receipt_error("invalid filled_quantity"));
                }
                if fills.is_empty() {
                    if quantity != 0.0 {
                        return Err(sync_receipt_error(
                            "filled_quantity must be zero when fills is empty",
                        ));
                    }
                } else {
                    let tolerance = 1e-6_f64.max(1e-9 * total_quantity.abs().max(quantity.abs()));
                    if (quantity - total_quantity).abs() > tolerance {
                        return Err(sync_receipt_error("fills disagree with filled_quantity"));
                    }
                }
            }
        }

        match (fills.is_empty(), self.fill_price) {
            (true, None) => {}
            (true, Some(_)) => {
                return Err(sync_receipt_error(
                    "fill_price must be absent when fills is empty",
                ));
            }
            (false, None) => {
                return Err(sync_receipt_error("missing fill_price for non-empty fills"));
            }
            (false, Some(price)) => {
                if !price.is_finite() || price <= 0.0 {
                    return Err(sync_receipt_error("invalid fill_price"));
                }
                if total_quantity <= 0.0 {
                    return Err(sync_receipt_error("invalid fill quantities"));
                }
                let weighted = fills
                    .iter()
                    .map(|fill| fill.price * fill.quantity)
                    .sum::<f64>()
                    / total_quantity;
                let tolerance = 1e-6 * price.abs().max(1.0);
                if !weighted.is_finite() || (weighted - price).abs() > tolerance {
                    return Err(sync_receipt_error(
                        "fill_price disagrees with weighted fill average",
                    ));
                }
            }
        }
        self.sync_evidence()?;
        Ok(())
    }

    /// Returns the typed a_server M27/M29 `evidence` object from the legacy
    /// order's `extra` field (a strict read-only view; `extra` is untouched).
    ///
    /// Missing or `null` evidence returns `Ok(None)` (old payloads without
    /// `evidence` stay valid). Anything else must decode strictly as
    /// [`SyncEvidence`]; a malformed shape returns [`crate::Error::Decode`]
    /// (fail-closed).
    pub fn sync_evidence(&self) -> crate::Result<Option<SyncEvidence>> {
        match self.extra.get("evidence") {
            None | Some(Value::Null) => Ok(None),
            Some(value) => serde_json::from_value(value.clone())
                .map(Some)
                .map_err(|_| sync_receipt_error("malformed evidence")),
        }
    }

    /// Returns the typed `recovery_candidates` from `extra["evidence"]`.
    ///
    /// Missing/`null` evidence yields an empty vector; malformed evidence
    /// returns [`crate::Error::Decode`] (fail-closed).
    pub fn recovery_candidates(&self) -> crate::Result<Vec<RecoveryCandidate>> {
        Ok(self
            .sync_evidence()?
            .map(|evidence| evidence.recovery_candidates)
            .unwrap_or_default())
    }

    fn decode_sync_fills(&self) -> crate::Result<Vec<OrderFill>> {
        let Some(raw) = self.extra.get("fills") else {
            return Ok(Vec::new());
        };
        let items = raw
            .as_array()
            .ok_or_else(|| sync_receipt_error("fills must be an array"))?;
        let mut fills = Vec::with_capacity(items.len());
        let mut previous_seq = 0_u64;
        for item in items {
            let fill: OrderFill = serde_json::from_value(item.clone())
                .map_err(|_| sync_receipt_error("malformed fills"))?;
            if fill.seq <= previous_seq {
                return Err(sync_receipt_error(
                    "fill seq must be positive, unique and strictly increasing",
                ));
            }
            if !fill.price.is_finite() || fill.price <= 0.0 {
                return Err(sync_receipt_error("fill price must be finite and positive"));
            }
            if !fill.quantity.is_finite() || fill.quantity <= 0.0 {
                return Err(sync_receipt_error(
                    "fill quantity must be finite and positive",
                ));
            }
            previous_seq = fill.seq;
            fills.push(fill);
        }
        Ok(fills)
    }

    /// Returns `true` only when the server explicitly marked this record as a
    /// mock order (`mock == Some(true)`).
    ///
    /// Real and dry-run responses carry `mock = false` or omit the field, so
    /// `None` and `Some(false)` both return `false`.
    pub fn is_mock(&self) -> bool {
        self.mock == Some(true)
    }

    /// Returns `true` when the semantic state is explicitly
    /// [`OrderState::PartiallyFilled`] (panel `部分成交`/`部成`, or resting mock
    /// `PartiallyFilled`).
    ///
    /// Live wire `Filled` maps to [`OrderState::Working`] because it means
    /// "accepted / in flight" and may already be partially filled; use
    /// [`Self::remaining_quantity`] / [`Self::filled_delta`] against the
    /// ordered quantity to detect live partial fills rather than relying on the
    /// raw status. Unknown or missing statuses return `false` (fail-closed).
    pub fn is_partially_filled(&self) -> bool {
        self.state() == Some(OrderState::PartiallyFilled)
    }

    /// Returns the filled quantity when it is a finite, non-negative number.
    ///
    /// Missing, NaN, infinite or negative values return `None` so callers never
    /// compute remaining quantities or deltas from invalid wire data.
    pub fn filled_quantity_value(&self) -> Option<f64> {
        self.filled_quantity
            .filter(|filled| filled.is_finite() && *filled >= 0.0)
    }

    /// Returns the remaining quantity (`ordered - filled`).
    ///
    /// Returns `None` when `ordered` is not finite or not positive, when the
    /// filled quantity is missing/invalid, or when `filled > ordered`. No
    /// remaining quantity is fabricated from an unparseable record.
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
    /// filled quantity is missing/invalid, or when the fill regressed
    /// (`filled < previous`). No delta is fabricated.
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

    /// Returns `true` when the order has reached a terminal state, i.e. it
    /// will not change automatically any more (M13-3).
    ///
    /// If the server sent the additive `is_final` flag it wins and is returned
    /// verbatim, regardless of the raw `status` text (including Chinese panel
    /// text). Otherwise this falls back to the status semantics:
    ///
    /// - terminal: [`OrderState::Filled`] (wire `Confirmed`, mock `Filled`,
    ///   panel `已成`), [`OrderState::Cancelled`], [`OrderState::Void`],
    ///   [`OrderState::Rejected`], [`OrderState::Failed`];
    /// - non-terminal: `Pending`, `Filling`, `Working` (live wire `Filled`),
    ///   `PartiallyFilled`, `PendingCancel`, `NeedManualReview`;
    /// - unknown, missing, or empty statuses return `false`.
    ///
    /// [`Order::is_terminal`] and [`Order::is_final`] always agree.
    pub fn is_terminal(&self) -> bool {
        self.is_final()
    }

    /// Returns `true` when the order is final (terminal, M13-3).
    ///
    /// The explicit server-provided `is_final` field takes precedence when
    /// present (`Some(true)` / `Some(false)`), even over `Confirmed`, live
    /// `Filled`, or Chinese panel text. When the field is absent (older server
    /// responses), the same status-semantics fallback as [`Self::is_terminal`]
    /// applies, with one M13-3 refinement: wire `Filled` is terminal for mock
    /// orders (`mock == Some(true)`) and non-terminal (`Working`) otherwise.
    /// The raw `status` string is never rewritten.
    pub fn is_final(&self) -> bool {
        if let Some(value) = self.is_final {
            return value;
        }
        matches!(
            self.state(),
            Some(
                OrderState::Filled
                    | OrderState::Cancelled
                    | OrderState::Void
                    | OrderState::Rejected
                    | OrderState::Failed
            )
        )
    }

    /// Returns `true` when the server accepted the order: a non-empty `status`
    /// is present and the semantic state is neither [`OrderState::Rejected`]
    /// nor [`OrderState::Failed`].
    ///
    /// This is the acceptance check used before deciding whether an idempotent
    /// retry may resend a submission: an accepted record (including one that
    /// was later filled or cancelled) must never be resubmitted, while missing
    /// status (no record yet) or a rejected/failed record is not accepted.
    /// Unknown non-empty status strings are treated as accepted because the
    /// server did record a status for them.
    pub fn was_accepted(&self) -> bool {
        let has_status = self
            .status
            .as_deref()
            .is_some_and(|status| !status.trim().is_empty());
        if !has_status {
            return false;
        }
        !matches!(
            self.state(),
            Some(OrderState::Rejected | OrderState::Failed)
        )
    }

    /// Classifies the raw `status` text into a semantic state.
    ///
    /// Accepts both the English enum used by local order records (case- and
    /// underscore-insensitive) and the raw Chinese panel text. Unknown or empty
    /// values return `None`; the `status` field itself is never rewritten.
    pub fn state(&self) -> Option<OrderState> {
        let raw = self.status.as_deref()?.trim();
        if self.is_mock() && self.extra["mock_execution"].as_str() == Some("resting") {
            match raw {
                "Working" => return Some(OrderState::Working),
                "PartiallyFilled" => return Some(OrderState::PartiallyFilled),
                _ => {}
            }
        }
        if raw.is_empty() {
            return None;
        }

        // Chinese panel text. Check the more specific markers first: `待撤`
        // contains no other marker, but `已废` must win over `已撤`.
        if raw.contains("待撤") {
            return Some(OrderState::PendingCancel);
        }
        if raw.contains("已废") || raw.contains("废单") {
            return Some(OrderState::Void);
        }
        if raw.contains("已撤") {
            return Some(OrderState::Cancelled);
        }
        if raw.contains("已成") || raw.contains("全部成交") || raw.contains("完全成交") {
            return Some(OrderState::Filled);
        }
        if raw.contains("部分成交") || raw.contains("部成") {
            return Some(OrderState::PartiallyFilled);
        }
        if raw.contains("未成")
            || raw.contains("未报")
            || raw.contains("待报")
            || raw.contains("已报")
            || raw.contains("已申报")
            || raw.contains("正常")
        {
            return Some(OrderState::Working);
        }

        // English enum strings. Normalize case and snake_case separators.
        let normalized = raw.to_ascii_lowercase().replace('_', "");
        match normalized.as_str() {
            "pending" => Some(OrderState::Pending),
            "filling" => Some(OrderState::Filling),
            // M14: a_server M18 sync maps panel `部分成交` to the English
            // `PartiallyFilled` status. Additive mapping; existing strings keep
            // their M10/M13 semantics below.
            "partiallyfilled" => Some(OrderState::PartiallyFilled),
            // Server semantics: live/dry-run `Filled` = reported/working;
            // mock `Filled` = immediate full fill (terminal); `Confirmed` is
            // the live filled state.
            "filled" if self.is_mock() => Some(OrderState::Filled),
            "filled" => Some(OrderState::Working),
            "confirmed" => Some(OrderState::Filled),
            "cancelled" | "canceled" => Some(OrderState::Cancelled),
            "rejected" => Some(OrderState::Rejected),
            "failed" => Some(OrderState::Failed),
            "needmanualreview" => Some(OrderState::NeedManualReview),
            _ => None,
        }
    }
}

/// A trade/fill record returned by `GET /v1/orders?type=trade`.
#[derive(Debug, Clone, Deserialize, PartialEq)]
pub struct Trade {
    /// Trade identifier.
    #[serde(default)]
    pub trade_id: Option<String>,
    /// Client order ID.
    #[serde(default)]
    pub client_order_id: Option<String>,
    /// Broker order number (`contract_id` on the wire).
    #[serde(default, alias = "contract_id")]
    pub order_no: Option<String>,
    /// Stock symbol/code.
    #[serde(default)]
    pub symbol: Option<String>,
    /// Stock name.
    #[serde(default)]
    pub name: Option<String>,
    /// Side, e.g. `buy` or `sell`.
    #[serde(default)]
    pub side: Option<String>,
    /// Fill price.
    #[serde(default)]
    pub price: Option<f64>,
    /// Fill quantity.
    #[serde(default)]
    pub quantity: Option<f64>,
    /// Fill amount.
    #[serde(default)]
    pub amount: Option<f64>,
    /// Trade date (for example `20260826`).
    #[serde(default)]
    pub trade_date: Option<String>,
    /// Trade time.
    #[serde(default)]
    pub trade_time: Option<String>,
    /// Panel trade type.
    #[serde(default)]
    pub trade_type: Option<String>,
    /// Unknown response fields.
    #[serde(default, flatten, skip_serializing_if = "Value::is_null")]
    pub extra: Value,
}

/// Profit and loss summary returned by `GET /v1/pnl`.
#[derive(Debug, Clone, Deserialize, PartialEq)]
pub struct Pnl {
    /// Total P&L.
    #[serde(default)]
    pub total_pnl: Option<f64>,
    /// Today's P&L (`day_pnl` on the wire).
    #[serde(default, alias = "day_pnl")]
    pub today_pnl: Option<f64>,
    /// Realized P&L.
    #[serde(default)]
    pub realized_pnl: Option<f64>,
    /// Unrealized P&L.
    #[serde(default)]
    pub unrealized_pnl: Option<f64>,
    /// Total assets, if included.
    #[serde(default)]
    pub total_asset: Option<f64>,
    /// Last update time.
    #[serde(default)]
    pub updated_at: Option<String>,
    /// Unknown response fields.
    #[serde(default, flatten, skip_serializing_if = "Value::is_null")]
    pub extra: Value,
}

/// A cash transaction / statement row returned by `GET /v1/account/transactions`.
#[derive(Debug, Clone, Deserialize, PartialEq)]
pub struct Transaction {
    /// Transaction identifier.
    ///
    /// Kept for source compatibility: the A server does not send this key, so
    /// it is always `None`.
    #[serde(default)]
    pub transaction_id: Option<String>,
    /// Transaction type / operation, e.g. `买入`, `卖出`, `deposit`.
    ///
    /// The server sends this as `operation`; the alias keeps the historical
    /// field name readable from both spellings.
    #[serde(default, alias = "operation")]
    pub transaction_type: Option<String>,
    /// Related symbol, when applicable.
    #[serde(default)]
    pub symbol: Option<String>,
    /// Stock name, if sent.
    #[serde(default)]
    pub name: Option<String>,
    /// Transaction date (for example `20260826`).
    #[serde(default)]
    pub date: Option<String>,
    /// Transaction time (for example `09:00:00`).
    #[serde(default)]
    pub time: Option<String>,
    /// Quantity, if sent.
    #[serde(default)]
    pub quantity: Option<f64>,
    /// Price, if sent.
    #[serde(default)]
    pub price: Option<f64>,
    /// Transaction amount.
    #[serde(default)]
    pub amount: Option<f64>,
    /// Balance after the transaction.
    #[serde(default)]
    pub balance: Option<f64>,
    /// Free-form remark.
    ///
    /// Kept for source compatibility: the A server does not send this key, so
    /// it is always `None`.
    #[serde(default)]
    pub remark: Option<String>,
    /// Transaction time.
    ///
    /// Kept for source compatibility: the A server sends `date` / `time`
    /// instead, so this field is always `None`.
    #[serde(default)]
    pub created_at: Option<String>,
    /// Unknown response fields.
    #[serde(default, flatten, skip_serializing_if = "Value::is_null")]
    pub extra: Value,
}

/// Liveness probe returned by `GET /v1/health/live`.
///
/// The server answers in milliseconds without touching AX or reading the
/// snapshot, so this only proves the process is alive. A dead AX/GUI still
/// returns `200` here; read [`Health`] for the deep state.
///
/// Every field is optional: older servers may omit later additions.
#[derive(Debug, Clone, Deserialize, PartialEq)]
pub struct HealthLive {
    /// Always `alive`.
    #[serde(default)]
    pub status: Option<String>,
    /// Server process id.
    #[serde(default)]
    pub pid: Option<u32>,
    /// Server version.
    #[serde(default)]
    pub version: Option<String>,
    /// Process start time (epoch ms).
    #[serde(default)]
    pub started_at_ms: Option<u64>,
    /// Process uptime in milliseconds.
    #[serde(default)]
    pub uptime_ms: Option<u64>,
    /// Configuration generation counter.
    #[serde(default)]
    pub config_generation: Option<u64>,
    /// Whether the screen is locked.
    #[serde(default)]
    pub screen_locked: Option<bool>,
    /// Epoch milliseconds of the last successful deep `/v1/health` probe.
    #[serde(default)]
    pub last_deep_probe_ok_ms: Option<u64>,
    /// Response timestamp (epoch ms).
    #[serde(default)]
    pub timestamp_ms: Option<u64>,
    /// Unknown response fields.
    #[serde(default, flatten, skip_serializing_if = "Value::is_null")]
    pub extra: Value,
}

/// M18 additive live readiness block from `/health` / `/v1/health`.
///
/// Every field is optional: missing or `null` values stay `None` and are
/// never defaulted to `false`/`true`. Unknown keys are preserved in
/// [`Self::extra`] without being promoted to typed fields.
#[derive(Debug, Clone, Deserialize, PartialEq)]
pub struct LiveGateStatus {
    /// Whether live trading is enabled on the server.
    #[serde(default)]
    pub live_enabled: Option<bool>,
    /// Whether every server-side live prerequisite is satisfied.
    #[serde(default)]
    pub live_ready: Option<bool>,
    /// Blocking reason keys (never credential values).
    #[serde(default)]
    pub blocking_reasons: Vec<String>,
    /// Unknown response fields.
    #[serde(default, flatten, skip_serializing_if = "Value::is_null")]
    pub extra: Value,
}

impl LiveGateStatus {
    /// Returns `true` only when the server explicitly reported
    /// `live_ready == true`.
    pub fn is_ready(&self) -> bool {
        self.live_ready == Some(true)
    }
}

/// Structured health state returned by `GET /v1/health`.
#[derive(Debug, Clone, Deserialize, PartialEq)]
pub struct Health {
    /// Overall status.
    #[serde(default)]
    pub status: Option<String>,
    /// Whether the 同花顺 (THS) adapter is online.
    #[serde(default)]
    pub ths_online: Option<bool>,
    /// Whether the AX permission is available.
    #[serde(default)]
    pub ax_permission: Option<bool>,
    /// GUI queue size/depth.
    #[serde(default)]
    pub gui_queue: Option<f64>,
    /// Whether the GUI is busy.
    #[serde(default)]
    pub gui_busy: Option<bool>,
    /// Current GUI queue depth.
    #[serde(default)]
    pub gui_queue_depth: Option<f64>,
    /// Last refresh timestamp in milliseconds, when provided.
    #[serde(default)]
    pub last_refresh_at_ms: Option<i64>,
    /// Whether the last cancel operation succeeded.
    #[serde(default)]
    pub last_cancel_success: Option<bool>,
    /// Whether the last order operation succeeded.
    #[serde(default)]
    pub last_order_success: Option<bool>,
    /// Last refresh time.
    #[serde(default)]
    pub last_refresh: Option<String>,
    /// Last operation description.
    #[serde(default)]
    pub last_operation: Option<String>,
    /// Panic/circuit-breaker state. The live server returns an object, so this
    /// is kept as raw JSON to remain forward-compatible.
    #[serde(default)]
    pub panic: Option<Value>,
    /// Whether audit writing is available.
    #[serde(default)]
    pub audit_writable: Option<bool>,
    /// Server version, if present.
    #[serde(default)]
    pub version: Option<String>,
    /// Health response timestamp, if present.
    #[serde(default)]
    pub timestamp_ms: Option<i64>,
    /// Single highest-priority reason (M12 layered diagnostics).
    ///
    /// `ok` / `screen_locked` / `panic_latched` / `ax_probe_timeout` /
    /// `ax_permission_denied` / `ths_offline` / `audit_unwritable` /
    /// `no_snapshot` / `degraded_other`.
    ///
    /// Read this before [`Self::ths_online`] / [`Self::ax_permission`]: on
    /// `ax_probe_timeout` both booleans are `None`, and treating `None` as
    /// `false` misreports a timeout as a permission problem.
    #[serde(default)]
    pub reason: Option<String>,
    /// Every reason that matched in this round, in priority order.
    #[serde(default)]
    pub reasons: Vec<String>,
    /// Whether the caller may retry later.
    #[serde(default)]
    pub retryable: Option<bool>,
    /// Suggested action (`none` / `unlock_screen` / `resume_panic` /
    /// `inspect_ths_gui` / `grant_accessibility` / `start_ths` /
    /// `check_audit_path` / `wait_startup` / `check_service`).
    #[serde(default)]
    pub recommended_action: Option<String>,
    /// Whether the screen is locked; `None` when the probe is unavailable.
    #[serde(default)]
    pub screen_locked: Option<bool>,
    /// Whether the AX probe hit its hard timeout.
    #[serde(default)]
    pub probe_timeout: Option<bool>,
    /// AX probe diagnostics.
    #[serde(default)]
    pub probe: Option<HealthProbe>,
    /// Most recent refresh failure; cleared by the next successful refresh.
    #[serde(default)]
    pub last_refresh_error: Option<RefreshError>,
    /// Milliseconds since the last successful GUI operation.
    #[serde(default)]
    pub gui_idle_ms: Option<u64>,
    /// Age of the current account snapshot in milliseconds.
    #[serde(default)]
    pub snapshot_age_ms: Option<u64>,
    /// Process uptime in milliseconds.
    #[serde(default)]
    pub uptime_ms: Option<u64>,
    /// M7 market-feed health (does not affect `status`).
    #[serde(default)]
    pub market_feed: Option<MarketFeedHealth>,
    /// Whether live trading is enabled on the server.
    #[serde(default)]
    pub live_enabled: Option<bool>,
    /// Epoch milliseconds of the last successful GUI operation.
    #[serde(default)]
    pub last_gui_ok_ms: Option<i64>,
    /// Configuration generation counter.
    #[serde(default)]
    pub config_generation: Option<u64>,
    /// M18 additive live readiness details; `None` for older payloads.
    #[serde(default)]
    pub live_gate: Option<LiveGateStatus>,
    /// Unknown response fields.
    #[serde(default, flatten, skip_serializing_if = "Value::is_null")]
    pub extra: Value,
}

/// One local-vs-account difference from `GET /v1/reconcile?day=YYYY-MM-DD`.
#[derive(Debug, Clone, Deserialize, PartialEq)]
pub struct ReconcileDiff {
    /// Difference kind; known values are described by [`ReconcileDiffKind`].
    /// Unknown kinds are preserved verbatim.
    pub kind: String,
    /// Stock symbol.
    pub symbol: String,
    /// Local order/fill aggregate.
    pub local: f64,
    /// Account snapshot aggregate.
    pub account: f64,
    /// Unknown response fields.
    #[serde(default, flatten, skip_serializing_if = "Value::is_null")]
    pub extra: Value,
}

/// Known `kind` values emitted by `GET /v1/reconcile`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReconcileDiffKind {
    /// Local net filled quantity vs snapshot position total.
    PositionQuantity,
    /// Local sell minus buy amount vs snapshot transaction sum.
    CashChange,
    /// Local absolute turnover vs snapshot absolute transaction sum.
    Turnover,
    /// Broker-side activity (transactions/trades) with no local record
    /// (a_server M27 additive).
    BrokerActivityUnrecorded,
    /// Local fill with no matching broker trade (a_server M27 additive).
    LocalFillUnmatched,
    /// Account panel data was unavailable for coverage (a_server M27
    /// additive; fail-closed).
    AccountCoverageMissing,
    /// Account snapshot is older than the freshness threshold (a_server M27
    /// additive; fail-closed).
    SnapshotStale,
}

impl ReconcileDiffKind {
    /// Parses the exact snake_case wire value; unknown kinds return `None`.
    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "position_quantity" => Some(Self::PositionQuantity),
            "cash_change" => Some(Self::CashChange),
            "turnover" => Some(Self::Turnover),
            "broker_activity_unrecorded" => Some(Self::BrokerActivityUnrecorded),
            "local_fill_unmatched" => Some(Self::LocalFillUnmatched),
            "account_coverage_missing" => Some(Self::AccountCoverageMissing),
            "snapshot_stale" => Some(Self::SnapshotStale),
            _ => None,
        }
    }

    /// Returns the snake_case wire value.
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::PositionQuantity => "position_quantity",
            Self::CashChange => "cash_change",
            Self::Turnover => "turnover",
            Self::BrokerActivityUnrecorded => "broker_activity_unrecorded",
            Self::LocalFillUnmatched => "local_fill_unmatched",
            Self::AccountCoverageMissing => "account_coverage_missing",
            Self::SnapshotStale => "snapshot_stale",
        }
    }
}

/// Default maximum account snapshot age (ms) accepted by
/// [`ReconcileReport::verified`] / [`ReconcileReport::is_authoritative_ok`].
///
/// Single source of truth matching the a_server
/// `query.reconcile_max_snapshot_age_ms` default (`300_000` ms = 5 minutes).
/// Callers that configure a different threshold use
/// [`ReconcileReport::verified_with_max_snapshot_age_ms`].
pub const DEFAULT_RECONCILE_MAX_SNAPSHOT_AGE_MS: u64 = 300_000;

/// Typed `evidence` object of `GET /v1/reconcile` (a_server M27 additive).
///
/// Every field is optional so partial/older evidence decodes, but
/// [`ReconcileReport::verified`] is fail-closed: any missing or `false`
/// availability flag, missing/zero capture time, negative or missing age, or
/// age above the threshold keeps `verified == false`. Unknown keys are kept
/// verbatim in [`Self::extra`].
#[derive(Debug, Clone, Deserialize, PartialEq, Serialize)]
pub struct ReconcileEvidence {
    /// Epoch ms when the account snapshot was captured (`0`/missing never
    /// verifies).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub snapshot_captured_at_ms: Option<u64>,
    /// Age of the account snapshot in ms. Negative values parse (not a
    /// decode error) and never verify.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub snapshot_age_ms: Option<i64>,
    /// Whether the positions panel was available for reconciliation.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub positions_available: Option<bool>,
    /// Whether the orders panel was available for reconciliation.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub orders_available: Option<bool>,
    /// Whether the trades panel was available for reconciliation.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub trades_available: Option<bool>,
    /// Number of account transactions read for the day.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub transactions_day_count: Option<u64>,
    /// Number of account trades read for the day.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub trades_day_count: Option<u64>,
    /// Whether today's position quantity panel was available.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub positions_today_qty_available: Option<bool>,
    /// Sources used by the server (`transactions` / `trades` /
    /// `positions.today_qty`); unknown values are preserved verbatim and do
    /// not invalidate.
    #[serde(default)]
    pub sources_used: Vec<String>,
    /// Unknown evidence fields.
    #[serde(default, flatten, skip_serializing_if = "Value::is_null")]
    pub extra: Value,
}

/// Read-only reconciliation report from `GET /v1/reconcile?day=YYYY-MM-DD`.
#[derive(Debug, Clone, Deserialize, PartialEq)]
pub struct ReconcileReport {
    /// Echoed day (`YYYY-MM-DD`), when present.
    #[serde(default)]
    pub day: Option<String>,
    /// Server verdict; missing/`null` stays `None` (never treated as true).
    #[serde(default)]
    pub ok: Option<bool>,
    /// Differences; missing/`null` stays `None` (fail-closed).
    #[serde(default)]
    pub diffs: Option<Vec<ReconcileDiff>>,
    /// Typed reconciliation evidence (a_server M27 additive). Missing/`null`
    /// → `None`; old M18 payloads have no `evidence`.
    #[serde(default)]
    pub evidence: Option<ReconcileEvidence>,
    /// Unknown response fields.
    #[serde(default, flatten, skip_serializing_if = "Value::is_null")]
    pub extra: Value,
}

pub(crate) fn reconcile_receipt_error(source: &str) -> crate::Error {
    crate::Error::Decode {
        body: String::new(),
        source: format!("invalid reconcile receipt: {source}"),
    }
}

impl ReconcileReport {
    /// Returns the diffs, or an empty slice when `diffs` is missing/`null`.
    pub fn diffs(&self) -> &[ReconcileDiff] {
        self.diffs.as_deref().unwrap_or(&[])
    }

    /// Fail-closed reconciliation verdict: `true` only when the server
    /// explicitly reported `ok == true` **and** sent an empty `diffs` array.
    pub fn is_ok(&self) -> bool {
        self.ok == Some(true) && self.diffs.as_ref().is_some_and(Vec::is_empty)
    }

    /// Client-derived verification verdict using the default snapshot
    /// freshness threshold [`DEFAULT_RECONCILE_MAX_SNAPSHOT_AGE_MS`].
    ///
    /// Not a wire field. Stricter than [`Self::is_ok`]: requires `ok == true`,
    /// an explicit empty `diffs` array, typed `evidence` with all four
    /// availability flags `true`, a positive `snapshot_captured_at_ms`, and a
    /// non-negative `snapshot_age_ms` within the threshold. Anything missing
    /// or mismatched is `false` (fail-closed).
    pub fn verified(&self) -> bool {
        self.verified_with_max_snapshot_age_ms(DEFAULT_RECONCILE_MAX_SNAPSHOT_AGE_MS)
    }

    /// Same as [`Self::verified`] with a caller-supplied maximum snapshot age
    /// in milliseconds (mirrors a_server `query.reconcile_max_snapshot_age_ms`).
    pub fn verified_with_max_snapshot_age_ms(&self, max_snapshot_age_ms: u64) -> bool {
        let Some(evidence) = self.evidence.as_ref() else {
            return false;
        };
        self.is_ok()
            && evidence.positions_available == Some(true)
            && evidence.orders_available == Some(true)
            && evidence.trades_available == Some(true)
            && evidence.positions_today_qty_available == Some(true)
            && evidence
                .snapshot_captured_at_ms
                .is_some_and(|captured| captured > 0)
            && evidence
                .snapshot_age_ms
                .is_some_and(|age| age >= 0 && (age as u64) <= max_snapshot_age_ms)
    }

    /// Authoritative gate: `true` only when [`Self::verified`] is `true`
    /// (default threshold). Callers that fail closed on reconciliation should
    /// use this instead of the legacy [`Self::is_ok`], which ignores
    /// evidence freshness/coverage.
    pub fn is_authoritative_ok(&self) -> bool {
        self.verified()
    }

    /// Same as [`Self::is_authoritative_ok`] with a caller-supplied maximum
    /// snapshot age in milliseconds.
    pub fn is_authoritative_ok_with_max_snapshot_age_ms(&self, max_snapshot_age_ms: u64) -> bool {
        self.verified_with_max_snapshot_age_ms(max_snapshot_age_ms)
    }

    pub(crate) fn validate_reconcile_receipt(&self, requested_day: &str) -> crate::Result<()> {
        if let Some(day) = self.day.as_deref() {
            if day != requested_day {
                return Err(reconcile_receipt_error("day does not match request"));
            }
        }
        if let Some(diffs) = &self.diffs {
            for diff in diffs {
                if !diff.local.is_finite() || !diff.account.is_finite() {
                    return Err(reconcile_receipt_error("non-finite diff value"));
                }
            }
        }
        Ok(())
    }
}

/// Typed `evidence` object of `POST /v1/orders/{id}/sync` (a_server M27/M29
/// additive). The raw JSON stays in [`Order::extra`]; this type is a strict
/// read-only view over `extra["evidence"]`.
#[derive(Debug, Clone, Deserialize, PartialEq, Serialize)]
pub struct SyncEvidence {
    /// Recovery candidates for a manual-review (NMR) order; `[]` when none.
    /// Missing → empty; explicit `null` or wrong type → decode error.
    #[serde(default)]
    pub recovery_candidates: Vec<RecoveryCandidate>,
    /// Unknown evidence fields.
    #[serde(default, flatten, skip_serializing_if = "Value::is_null")]
    pub extra: Value,
}

/// One recovery candidate from a `sync_order` receipt `evidence`
/// (a_server M29 §3 shape).
#[derive(Debug, Clone, Deserialize, PartialEq, Serialize)]
pub struct RecoveryCandidate {
    /// Broker contract id (required).
    pub contract_id: String,
    /// Candidate price, when known.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub price: Option<f64>,
    /// Candidate quantity, when known.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub quantity: Option<f64>,
    /// Broker trade id (required).
    pub trade_id: String,
    /// Broker trade date `YYYY-MM-DD` (required).
    pub trade_date: String,
    /// Broker trade time `HH:MM:SS` (required).
    pub trade_time: String,
    /// Unknown candidate fields.
    #[serde(default, flatten, skip_serializing_if = "Value::is_null")]
    pub extra: Value,
}

/// Request body for `POST /v1/orders`.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct OrderRequest {
    /// Client-generated idempotency key.
    pub client_order_id: String,
    /// Stock symbol/code.
    pub symbol: String,
    /// Order side: `buy` or `sell`.
    pub side: String,
    /// Limit price.
    pub price: f64,
    /// Order quantity.
    pub quantity: i64,
    /// `true` only fills the form and does not click confirm.
    pub dry_run: bool,
    /// `true` reads the GUI bid/ask and simulates a full fill without
    /// submitting an order. Mutually exclusive with [`Self::dry_run`].
    ///
    /// Omitted from the request body when `false`: the server defaults it to
    /// `false`, so leaving it out keeps existing bodies byte-identical.
    #[serde(default, skip_serializing_if = "is_false")]
    pub mock: bool,
    /// mock 专用：落在服务端哪个模拟账户上。`None` = 服务端默认账户
    /// （旧客户端不带这个字段，行为不变）。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub account: Option<String>,
}

impl OrderRequest {
    /// Creates a new order request.
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        client_order_id: impl Into<String>,
        symbol: impl Into<String>,
        side: impl Into<String>,
        price: f64,
        quantity: i64,
        dry_run: bool,
    ) -> Self {
        Self {
            client_order_id: client_order_id.into(),
            symbol: symbol.into(),
            side: side.into(),
            price,
            quantity,
            dry_run,
            mock: false,
            account: None,
        }
    }

    /// Route a mock order to a specific server-side mock account.
    pub fn with_account(mut self, account: impl Into<String>) -> Self {
        self.account = Some(account.into());
        self
    }

    /// Creates a mock order request.
    ///
    /// The server reads the live GUI bid/ask and simulates a full fill at the
    /// opposite side's price. No real order is submitted, and a mock fill is
    /// settled against the server-side mock account rather than the real one.
    pub fn mock(
        client_order_id: impl Into<String>,
        symbol: impl Into<String>,
        side: impl Into<String>,
        price: f64,
        quantity: i64,
    ) -> Self {
        Self {
            mock: true,
            ..Self::new(client_order_id, symbol, side, price, quantity, false)
        }
    }
}

/// `skip_serializing_if` helper for `bool` flags the server defaults to `false`.
fn is_false(value: &bool) -> bool {
    !*value
}

/// Request body for `POST /v1/orders/{client_order_id}/cancel`.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct CancelRequest {
    /// Optional cancellation reason.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reason: Option<String>,
}

impl CancelRequest {
    /// Creates an empty cancel request.
    pub fn new() -> Self {
        Self::default()
    }

    /// Creates a cancel request with a reason.
    pub fn with_reason(reason: impl Into<String>) -> Self {
        Self {
            reason: Some(reason.into()),
        }
    }
}

/// Request body for `POST /v1/orders/{client_order_id}/replace`.
///
/// The server requires at least one of `new_price` / `new_quantity`. The
/// builder methods make it easy to construct valid requests. Use
/// [`ReplaceRequest::validate`] before sending if you build a request with
/// neither field.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ReplaceRequest {
    /// Must be `"replace"` per the documented API.
    pub action: String,
    /// Broker order number to replace.
    pub order_no: String,
    /// New price. At least one of this and `new_quantity` must be set.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub new_price: Option<f64>,
    /// New quantity. At least one of this and `new_price` must be set.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub new_quantity: Option<i64>,
    /// `true` only validates the request; no cancel/replace is performed.
    pub dry_run: bool,
}

impl ReplaceRequest {
    /// Creates a price-only replace request.
    pub fn price(order_no: impl Into<String>, new_price: f64, dry_run: bool) -> Self {
        Self {
            action: "replace".to_owned(),
            order_no: order_no.into(),
            new_price: Some(new_price),
            new_quantity: None,
            dry_run,
        }
    }

    /// Creates a quantity-only replace request.
    pub fn quantity(order_no: impl Into<String>, new_quantity: i64, dry_run: bool) -> Self {
        Self {
            action: "replace".to_owned(),
            order_no: order_no.into(),
            new_price: None,
            new_quantity: Some(new_quantity),
            dry_run,
        }
    }

    /// Creates a replace request with neither field set (for incremental
    /// builder use).
    pub fn builder(order_no: impl Into<String>, dry_run: bool) -> Self {
        Self {
            action: "replace".to_owned(),
            order_no: order_no.into(),
            new_price: None,
            new_quantity: None,
            dry_run,
        }
    }

    /// Sets the new price.
    pub fn with_price(mut self, new_price: f64) -> Self {
        self.new_price = Some(new_price);
        self
    }

    /// Sets the new quantity.
    pub fn with_quantity(mut self, new_quantity: i64) -> Self {
        self.new_quantity = Some(new_quantity);
        self
    }

    /// Returns `true` when at least one of `new_price` / `new_quantity` is set.
    pub fn is_valid(&self) -> bool {
        self.new_price.is_some() || self.new_quantity.is_some()
    }

    /// Validates the replace request before it is sent.
    ///
    /// At least one of `new_price` / `new_quantity` must be set. When present,
    /// `new_price` must be finite and positive and `new_quantity` must be
    /// positive; invalid values are rejected with [`crate::Error::InvalidRequest`]
    /// before any HTTP request is made.
    pub fn validate(&self) -> crate::Result<()> {
        if !self.is_valid() {
            return Err(crate::Error::InvalidRequest(
                "replace request must set new_price and/or new_quantity".to_owned(),
            ));
        }
        if let Some(new_price) = self.new_price {
            if !new_price.is_finite() || new_price <= 0.0 {
                return Err(crate::Error::InvalidRequest(
                    "new_price must be a finite positive number".to_owned(),
                ));
            }
        }
        if let Some(new_quantity) = self.new_quantity {
            if new_quantity <= 0 {
                return Err(crate::Error::InvalidRequest(
                    "new_quantity must be positive".to_owned(),
                ));
            }
        }
        Ok(())
    }
}

/// Typed scope for scoped cancel/replace of an M17 resting mock order.
///
/// Serialized in fixed field order `account -> symbol -> parent_id` with
/// absent optional fields omitted. The server compares the submitted values
/// verbatim against the stored order inside the same order lock.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct RestingMockScope {
    /// Named simulated account the resting order belongs to.
    pub account: String,
    /// Optional stock symbol the order must match.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub symbol: Option<String>,
    /// Optional parent key the order must match.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub parent_id: Option<String>,
}

impl RestingMockScope {
    /// Creates an account-only scope.
    pub fn from_account(account: impl Into<String>) -> Self {
        Self {
            account: account.into(),
            symbol: None,
            parent_id: None,
        }
    }

    /// Adds the expected `symbol` to the scope.
    pub fn with_symbol(mut self, symbol: impl Into<String>) -> Self {
        self.symbol = Some(symbol.into());
        self
    }

    /// Adds the expected `parent_id` to the scope.
    pub fn with_parent_id(mut self, parent_id: impl Into<String>) -> Self {
        self.parent_id = Some(parent_id.into());
        self
    }

    /// Validates the scope before it is sent (zero HTTP).
    ///
    /// `account` must already be a normalized named mock account:
    /// `[A-Za-z0-9_-]{1,32}`, not the reserved `default`, and identical to its
    /// trimmed form (the server compares the raw value). Optional `symbol` and
    /// `parent_id` must be non-blank and free of leading/trailing whitespace.
    pub fn validate(&self) -> crate::Result<()> {
        let account = &self.account;
        let valid_account = !account.is_empty()
            && account.trim() == account
            && account.len() <= 32
            && account
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
            && account != "default";
        if !valid_account {
            return Err(crate::Error::InvalidRequest(format!(
                "invalid resting mock scope account: {account:?}"
            )));
        }
        for (label, value) in [
            ("symbol", self.symbol.as_deref()),
            ("parent_id", self.parent_id.as_deref()),
        ] {
            if let Some(value) = value {
                if value.trim().is_empty() || value.trim() != value {
                    return Err(crate::Error::InvalidRequest(format!(
                        "invalid resting mock scope {label}: {value:?}"
                    )));
                }
            }
        }
        Ok(())
    }
}

/// Request body for scoped `POST /v1/orders/{client_order_id}/cancel`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ScopedCancelRequest {
    /// Optional cancellation reason; omitted when `None`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reason: Option<String>,
    /// Scope the server validates atomically with the cancel.
    pub scope: RestingMockScope,
}

impl ScopedCancelRequest {
    /// Creates a scoped cancel request without a reason.
    pub fn new(scope: RestingMockScope) -> Self {
        Self {
            reason: None,
            scope,
        }
    }

    /// Sets the optional cancellation reason.
    pub fn with_reason(mut self, reason: impl Into<String>) -> Self {
        self.reason = Some(reason.into());
        self
    }
}

/// Request body for scoped `POST /v1/orders/{client_order_id}/replace`.
///
/// Only `new_price`, `new_quantity` and `scope` are serialized; never
/// `action` / `order_no` / `dry_run`.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ScopedReplaceRequest {
    /// New price; at least one of this and `new_quantity` must be set.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub new_price: Option<f64>,
    /// New quantity; at least one of this and `new_price` must be set.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub new_quantity: Option<i64>,
    /// Scope the server validates atomically with the replace.
    pub scope: RestingMockScope,
}

impl ScopedReplaceRequest {
    /// Validates the scoped replace payload (zero HTTP).
    ///
    /// Same rules and messages as [`ReplaceRequest::validate`].
    pub fn validate(&self) -> crate::Result<()> {
        if self.new_price.is_none() && self.new_quantity.is_none() {
            return Err(crate::Error::InvalidRequest(
                "replace request must set new_price and/or new_quantity".to_owned(),
            ));
        }
        if let Some(new_price) = self.new_price {
            if !new_price.is_finite() || new_price <= 0.0 {
                return Err(crate::Error::InvalidRequest(
                    "new_price must be a finite positive number".to_owned(),
                ));
            }
        }
        if let Some(new_quantity) = self.new_quantity {
            if new_quantity <= 0 {
                return Err(crate::Error::InvalidRequest(
                    "new_quantity must be positive".to_owned(),
                ));
            }
        }
        Ok(())
    }
}

/// Response for `POST /v1/refresh`.
#[derive(Debug, Clone, Deserialize, PartialEq)]
pub struct RefreshResponse {
    /// Refresh status.
    #[serde(default)]
    pub status: Option<String>,
    /// Server message.
    #[serde(default)]
    pub message: Option<String>,
    /// When the refresh was completed.
    #[serde(default)]
    pub refreshed_at: Option<String>,
    /// Unknown response fields.
    #[serde(default, flatten, skip_serializing_if = "Value::is_null")]
    pub extra: Value,
}

/// Response for `POST /v1/notify/test`.
#[derive(Debug, Clone, Deserialize, PartialEq)]
pub struct NotifyTestResponse {
    /// Whether the test notification was sent successfully.
    #[serde(default)]
    pub ok: bool,
    /// Notification title.
    #[serde(default)]
    pub title: Option<String>,
    /// Notification message body.
    #[serde(default)]
    pub message: Option<String>,
    /// Unknown response fields.
    #[serde(default, flatten, skip_serializing_if = "Value::is_null")]
    pub extra: Value,
}

/// Request body for `POST /v1/control/panic`.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct PanicRequest {
    /// Optional panic reason.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reason: Option<String>,
}

impl PanicRequest {
    /// Creates a panic request without a reason.
    pub fn new() -> Self {
        Self::default()
    }

    /// Creates a panic request with a reason.
    pub fn with_reason(reason: impl Into<String>) -> Self {
        Self {
            reason: Some(reason.into()),
        }
    }
}

/// One simulated position held by the A-share mock account.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MockPosition {
    /// Stock symbol/code.
    pub symbol: String,
    /// Total simulated quantity.
    pub quantity: f64,
    /// Simulated quantity available to sell.
    pub available_quantity: f64,
    /// Simulated average cost.
    #[serde(default)]
    pub average_cost: f64,
}

/// The single persistent mock account kept by the A server.
///
/// It is fully isolated from the real 同花顺 account and is only touched by
/// `mock=true` orders and the `/v1/mock/*` endpoints.
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct MockAccount {
    /// Simulated available cash.
    pub cash: f64,
    /// Simulated positions.
    #[serde(default)]
    pub positions: Vec<MockPosition>,
    /// Creation time (epoch ms).
    pub created_at_ms: u64,
    /// Last update time (epoch ms).
    pub updated_at_ms: u64,
}

/// Request body for `POST /v1/mock/init_account`.
///
/// The server keeps one mock account per account name (`default` when the
/// field is empty). Re-initializing an existing account requires
/// [`Self::reset`]; otherwise the server answers `409`.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct InitMockAccountRequest {
    /// Account name; empty means the server's default account.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub account: String,
    /// Initial simulated cash.
    pub cash: f64,
    /// Initial simulated positions.
    #[serde(default)]
    pub positions: Vec<MockPosition>,
    /// `true` overwrites an already initialized account.
    #[serde(default)]
    pub reset: bool,
}

/// Filter for [`crate::AClient::list_orders_query`].
///
/// All fields are optional. When every field is `None`, the client sends
/// `start=0` so the server takes its local-record branch (the server only
/// serves local records when at least one of `status`/`start`/`end` is
/// present). The client never sends `type=order|trade` here: those query the
/// THS live panel, which does not contain mock orders.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ListOrdersQuery {
    /// Status filter passed verbatim to the server (the server falls back to
    /// "no status filter" for unknown values).
    pub status: Option<String>,
    /// Inclusive lower bound on creation time (epoch milliseconds) → `start`.
    pub start_ms: Option<u64>,
    /// Inclusive upper bound on creation time (epoch milliseconds) → `end`.
    pub end_ms: Option<u64>,
}

/// Whether a read-only account view describes the real broker account or a
/// server-side mock account.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum BrokerAAccountKind {
    /// Real 同花顺 account (`GET /v1/account` + `/v1/positions` + `/v1/health`).
    Live,
    /// Isolated server-side mock account (`GET /v1/mock/account`).
    Mock,
}

/// Masked position row for [`BrokerAAccountView`].
///
/// No raw panel payload or credentials are carried; every field is optional so
/// missing wire values stay `None` instead of being fabricated.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct PositionView {
    /// Stock symbol/code.
    pub symbol: Option<String>,
    /// Stock name.
    pub name: Option<String>,
    /// Total held quantity.
    pub quantity: Option<f64>,
    /// Tradable/available quantity.
    pub available: Option<f64>,
    /// Average cost price.
    pub cost: Option<f64>,
    /// Last/current price when the source provides one.
    pub last_price: Option<f64>,
    /// Market value when the source provides one.
    pub market_value: Option<f64>,
}

/// Read-only, masked account snapshot for console display.
///
/// `kind` explicitly marks live vs mock because the A server does not add a
/// mode field to its responses. The raw account/panel payloads (`raw`,
/// tokens, cookies) are never copied in; the live account id is masked to its
/// last four characters. The mock account endpoint does not echo the account
/// name, so the client injects the requested `label`.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct BrokerAAccountView {
    /// Explicit live/mock marker.
    pub kind: BrokerAAccountKind,
    /// Requested mock account label (mock views only; `None` for live or the
    /// default unnamed mock book).
    pub label: Option<String>,
    /// Live account id masked to its last four characters; `None` for mock
    /// views or when the server omitted the account id.
    pub masked_account_id: Option<String>,
    /// Available cash.
    pub cash: Option<f64>,
    /// Total equity; `None` when it cannot be computed (for example a mock
    /// book with no prices) — never fabricated.
    pub equity: Option<f64>,
    /// Positions with raw payloads stripped.
    pub positions: Vec<PositionView>,
    /// Last update time (epoch milliseconds), when known.
    pub updated_at_ms: Option<u64>,
    /// Snapshot timestamp/cache marker, when the server provided one.
    pub as_of: Option<String>,
    /// Whether the server is halted (panic circuit breaker); live views only.
    pub halted: Option<bool>,
    /// Whether live trading is enabled on the server; live views only.
    pub live_enabled: Option<bool>,
    /// Server health `reason`; live views only. Used to distinguish e.g.
    /// `ax_probe_timeout` from `ths_offline`.
    pub health_reason: Option<String>,
}

/// One row of `GET /v1/mock/accounts` (server M15 T2 enumeration endpoint).
///
/// Unknown fields are preserved in [`Self::extra`].
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct BrokerAMockAccountSummary {
    /// Mock account name.
    #[serde(default)]
    pub account: Option<String>,
    /// Simulated cash.
    #[serde(default)]
    pub cash: Option<f64>,
    /// Number of simulated positions held.
    #[serde(default)]
    pub positions_count: Option<u32>,
    /// Last update time (epoch milliseconds).
    #[serde(default)]
    pub updated_at_ms: Option<u64>,
    /// Unknown response fields.
    #[serde(default, flatten)]
    pub extra: Value,
}

/// Response wrapper for `GET /v1/mock/accounts`.
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub(crate) struct MockAccountsResponse {
    #[serde(default)]
    pub accounts: Vec<BrokerAMockAccountSummary>,
}

/// WebSocket events pushed by the A-share server.
///
/// Every known variant keeps the raw `data` JSON and the optional
/// `timestamp_ms` so callers never lose server-side details.
#[derive(Debug, Clone, PartialEq)]
pub enum AEvent {
    /// `order.updated`
    OrderUpdated {
        /// Raw event payload.
        data: Value,
        /// Server timestamp in milliseconds.
        timestamp_ms: Option<i64>,
    },
    /// `position.changed`
    PositionChanged {
        /// Raw event payload.
        data: Value,
        /// Server timestamp in milliseconds.
        timestamp_ms: Option<i64>,
    },
    /// `account.changed`
    AccountChanged {
        /// Raw event payload.
        data: Value,
        /// Server timestamp in milliseconds.
        timestamp_ms: Option<i64>,
    },
    /// `account.balance_changed`
    AccountBalanceChanged {
        /// Raw event payload.
        data: Value,
        /// Server timestamp in milliseconds.
        timestamp_ms: Option<i64>,
    },
    /// `query.cache_hit`
    QueryCacheHit {
        /// Raw event payload (includes `from_cache` / `cached_at` when sent).
        data: Value,
        /// `true` when the query was served from cache.
        from_cache: bool,
        /// Cache snapshot time, if present.
        ///
        /// The A server sends an epoch-millisecond JSON number; the client
        /// normalizes it to its decimal string form. String values are
        /// preserved verbatim; any other shape becomes `None`. The raw event
        /// payload in `data` keeps the original wire value.
        cached_at: Option<String>,
        /// Server timestamp in milliseconds.
        timestamp_ms: Option<i64>,
    },
    /// `replace.updated`
    ReplaceUpdated {
        /// Raw event payload.
        data: Value,
        /// Server timestamp in milliseconds.
        timestamp_ms: Option<i64>,
    },
    /// `order.no_mapping`
    OrderNoMapping {
        /// Raw event payload.
        data: Value,
        /// Server timestamp in milliseconds.
        timestamp_ms: Option<i64>,
    },
    /// `order.manual_review`
    OrderManualReview {
        /// Raw event payload.
        data: Value,
        /// Server timestamp in milliseconds.
        timestamp_ms: Option<i64>,
    },
    /// `risk.panic`
    RiskPanic {
        /// Raw event payload.
        data: Value,
        /// Server timestamp in milliseconds.
        timestamp_ms: Option<i64>,
    },
    /// `health.changed`
    HealthChanged {
        /// Raw event payload.
        data: Value,
        /// Server timestamp in milliseconds.
        timestamp_ms: Option<i64>,
    },
    /// `mock.account_changed`
    MockAccountChanged {
        /// Raw event payload containing the updated mock account.
        data: Value,
        /// Server timestamp in milliseconds.
        timestamp_ms: Option<i64>,
    },
    /// `ws.lagged`
    WsLagged {
        /// Raw event payload, including the number of skipped events.
        data: Value,
        /// Server timestamp in milliseconds.
        timestamp_ms: Option<i64>,
    },
    /// Any other event type.
    Unknown {
        /// Original `type` string.
        type_name: String,
        /// Raw event data.
        data: Value,
        /// Server timestamp in milliseconds.
        timestamp_ms: Option<i64>,
    },
}

impl<'de> Deserialize<'de> for AEvent {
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
        let timestamp_ms = value.get("timestamp_ms").and_then(Value::as_i64);
        let data = value.get("data").cloned().unwrap_or(value.clone());

        let timestamp = timestamp_ms;
        Ok(match type_name.as_str() {
            "order.updated" => AEvent::OrderUpdated {
                data,
                timestamp_ms: timestamp,
            },
            "position.changed" => AEvent::PositionChanged {
                data,
                timestamp_ms: timestamp,
            },
            "account.changed" => AEvent::AccountChanged {
                data,
                timestamp_ms: timestamp,
            },
            "account.balance_changed" => AEvent::AccountBalanceChanged {
                data,
                timestamp_ms: timestamp,
            },
            "query.cache_hit" => AEvent::QueryCacheHit {
                from_cache: data
                    .get("from_cache")
                    .and_then(Value::as_bool)
                    .unwrap_or(false),
                cached_at: parse_cached_at(data.get("cached_at")),
                data,
                timestamp_ms: timestamp,
            },
            "replace.updated" => AEvent::ReplaceUpdated {
                data,
                timestamp_ms: timestamp,
            },
            "order.no_mapping" => AEvent::OrderNoMapping {
                data,
                timestamp_ms: timestamp,
            },
            "order.manual_review" => AEvent::OrderManualReview {
                data,
                timestamp_ms: timestamp,
            },
            "risk.panic" => AEvent::RiskPanic {
                data,
                timestamp_ms: timestamp,
            },
            "health.changed" => AEvent::HealthChanged {
                data,
                timestamp_ms: timestamp,
            },
            "mock.account_changed" => AEvent::MockAccountChanged {
                data,
                timestamp_ms: timestamp,
            },
            "ws.lagged" => AEvent::WsLagged {
                data,
                timestamp_ms: timestamp,
            },
            _ => AEvent::Unknown {
                type_name,
                data,
                timestamp_ms: timestamp,
            },
        })
    }
}

impl From<AEvent> for crate::types::BrokerEvent {
    fn from(event: AEvent) -> Self {
        use crate::types::BrokerEvent;

        match event {
            AEvent::OrderUpdated { data, timestamp_ms } => {
                BrokerEvent::OrderUpdated { data, timestamp_ms }
            }
            AEvent::PositionChanged { data, timestamp_ms } => {
                BrokerEvent::PositionChanged { data, timestamp_ms }
            }
            AEvent::AccountChanged { data, timestamp_ms } => {
                BrokerEvent::AccountChanged { data, timestamp_ms }
            }
            AEvent::AccountBalanceChanged { data, timestamp_ms } => {
                BrokerEvent::AccountBalanceChanged { data, timestamp_ms }
            }
            AEvent::QueryCacheHit {
                data,
                from_cache,
                cached_at,
                timestamp_ms,
            } => BrokerEvent::QueryCacheHit {
                data,
                from_cache,
                cached_at,
                timestamp_ms,
            },
            AEvent::ReplaceUpdated { data, timestamp_ms } => {
                BrokerEvent::ReplaceUpdated { data, timestamp_ms }
            }
            AEvent::OrderNoMapping { data, timestamp_ms } => {
                BrokerEvent::OrderNoMapping { data, timestamp_ms }
            }
            AEvent::OrderManualReview { data, timestamp_ms } => {
                BrokerEvent::OrderManualReview { data, timestamp_ms }
            }
            AEvent::RiskPanic { data, timestamp_ms } => {
                BrokerEvent::RiskPanic { data, timestamp_ms }
            }
            AEvent::HealthChanged { data, timestamp_ms } => {
                BrokerEvent::HealthChanged { data, timestamp_ms }
            }
            AEvent::MockAccountChanged { data, timestamp_ms } => {
                BrokerEvent::MockAccountChanged { data, timestamp_ms }
            }
            AEvent::WsLagged { data, timestamp_ms } => BrokerEvent::WsLagged { data, timestamp_ms },
            AEvent::Unknown {
                type_name,
                data,
                timestamp_ms,
            } => BrokerEvent::Unknown {
                type_name,
                data,
                timestamp_ms,
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn resting_execution_validates_fill_totals_and_state() {
        let mut receipt = json!({
            "status": "PartiallyFilled",
            "is_final": false,
            "quantity": 0.3,
            "filled_quantity": 0.3,
            "fills": [
                {"seq": 1, "price": 0.5, "quantity": 0.1, "filled_at_ms": 1000},
                {"seq": 2, "price": 0.5, "quantity": 0.2, "filled_at_ms": 2000}
            ]
        });
        let is_valid = |value: &Value| {
            Order::deserialize(value)
                .unwrap()
                .resting_execution()
                .is_ok()
        };
        // M17 can reduce a partially filled order to its cumulative fill.
        assert!(is_valid(&receipt));
        receipt["status"] = json!("Confirmed");
        receipt["is_final"] = json!(true);
        receipt["quantity"] = json!(0.3000000005);
        assert!(is_valid(&receipt));
        receipt["quantity"] = json!(0.4);
        assert!(!is_valid(&receipt));
        receipt["status"] = json!("Working");
        receipt["is_final"] = json!(false);
        assert!(!is_valid(&receipt));
        receipt["status"] = json!("PartiallyFilled");
        receipt["filled_quantity"] = json!(0.2);
        assert!(!is_valid(&receipt));
    }

    #[test]
    fn account_funds_parses_with_unknown_fields() {
        let value: AccountFunds = serde_json::from_value(json!({
            "account": "A1",
            "total_asset": 12345.67,
            "available": 1000.0,
            "future_field": {"x": 1}
        }))
        .unwrap();
        assert_eq!(value.account.as_deref(), Some("A1"));
        assert_eq!(value.total_asset, Some(12345.67));
        assert_eq!(value.extra["future_field"]["x"], 1);
    }

    #[test]
    fn position_order_trade_pnl_transaction_health_parse() {
        let position: Position = serde_json::from_value(json!({
            "symbol": "512100",
            "quantity": 100,
            "today_qty": 200.0,
            "yesterday_qty": 900.0,
            "extra_field": 1
        }))
        .unwrap();
        assert_eq!(position.symbol.as_deref(), Some("512100"));
        assert_eq!(position.today_qty, Some(200.0));
        assert_eq!(position.yesterday_qty, Some(900.0));
        assert_eq!(position.extra["extra_field"], 1);

        let order: Order = serde_json::from_value(json!({
            "client_order_id": "C1",
            "status": "Confirmed",
            "price": 3.305
        }))
        .unwrap();
        assert_eq!(order.status.as_deref(), Some("Confirmed"));

        let trade: Trade = serde_json::from_value(json!({
            "trade_id": "T1",
            "symbol": "512100",
            "quantity": 100
        }))
        .unwrap();
        assert_eq!(trade.trade_id.as_deref(), Some("T1"));

        let pnl: Pnl = serde_json::from_value(json!({
            "total_pnl": 10.5,
            "today_pnl": 2.5
        }))
        .unwrap();
        assert_eq!(pnl.total_pnl, Some(10.5));

        let tx: Transaction = serde_json::from_value(json!({
            "transaction_id": "X1",
            "amount": -100.0
        }))
        .unwrap();
        assert_eq!(tx.amount, Some(-100.0));

        let health: Health = serde_json::from_value(json!({
            "status": "ok",
            "ths_online": true,
            "ax_permission": true,
            "gui_queue": 0,
            "audit_writable": true
        }))
        .unwrap();
        assert_eq!(health.status.as_deref(), Some("ok"));
        assert_eq!(health.ths_online, Some(true));
    }

    #[test]
    fn cached_parses_direct_and_wrapped_responses() {
        let direct: Cached<AccountFunds> = serde_json::from_value(json!({
            "account": "A1",
            "total_asset": 1.0,
            "from_cache": true,
            "cached_at": "2026-08-28T10:00:00Z"
        }))
        .unwrap();
        assert!(direct.from_cache);
        assert_eq!(direct.cached_at.as_deref(), Some("2026-08-28T10:00:00Z"));
        assert_eq!(direct.data.account.as_deref(), Some("A1"));

        let wrapped: Cached<AccountFunds> = serde_json::from_value(json!({
            "data": {"account": "A2"},
            "from_cache": false
        }))
        .unwrap();
        assert!(!wrapped.from_cache);
        assert_eq!(wrapped.data.account.as_deref(), Some("A2"));

        let wrapped_cached_at: Cached<AccountFunds> = serde_json::from_value(json!({
            "data": {"account": "A3"},
            "cached_at": "2026-08-28T10:00:00Z"
        }))
        .unwrap();
        assert!(!wrapped_cached_at.from_cache);
        assert_eq!(
            wrapped_cached_at.cached_at.as_deref(),
            Some("2026-08-28T10:00:00Z")
        );
        assert_eq!(wrapped_cached_at.data.account.as_deref(), Some("A3"));
    }

    #[test]
    fn cached_defaults_from_cache_to_false() {
        let value: Cached<AccountFunds> = serde_json::from_value(json!({"account": "A1"})).unwrap();
        assert!(!value.from_cache);
        assert_eq!(value.cached_at, None);
    }

    #[test]
    fn cached_empty_list_parses() {
        let value: Cached<Vec<Position>> = serde_json::from_value(json!([])).unwrap();
        assert!(value.data.is_empty());
        assert!(!value.from_cache);
        assert_eq!(value.cached_at, None);
    }

    #[test]
    fn order_request_serializes_dry_run_differences() {
        let real = OrderRequest::new("C1", "512100", "buy", 3.305, 100, false);
        let dry = OrderRequest::new("C2", "512100", "buy", 3.305, 100, true);
        let real_json = serde_json::to_value(&real).unwrap();
        let dry_json = serde_json::to_value(&dry).unwrap();
        assert_eq!(real_json["dry_run"], false);
        assert_eq!(dry_json["dry_run"], true);
        assert_eq!(real_json["client_order_id"], "C1");
        assert_eq!(real_json["symbol"], "512100");
        assert_eq!(real_json["side"], "buy");
        assert_eq!(real_json["price"], 3.305);
        assert_eq!(real_json["quantity"], 100);
    }

    #[test]
    fn replace_request_requires_at_least_one_field() {
        let req = ReplaceRequest::price("H1", 3.3, true);
        assert!(req.is_valid());
        assert!(req.validate().is_ok());
        assert_eq!(serde_json::to_value(&req).unwrap()["new_price"], 3.3);

        let qty = ReplaceRequest::quantity("H1", 200, false);
        assert!(qty.is_valid());
        assert_eq!(serde_json::to_value(&qty).unwrap()["new_quantity"], 200);

        let empty = ReplaceRequest::builder("H1", false);
        assert!(!empty.is_valid());
        assert!(empty.validate().is_err());

        let both = ReplaceRequest::builder("H1", false)
            .with_price(3.3)
            .with_quantity(200);
        assert!(both.is_valid());
    }

    #[test]
    fn cancel_and_panic_requests_serialize_optional_fields() {
        let cancel = CancelRequest::with_reason("manual");
        let json = serde_json::to_value(cancel).unwrap();
        assert_eq!(json["reason"], "manual");

        let empty_cancel = CancelRequest::new();
        let json = serde_json::to_value(empty_cancel).unwrap();
        assert!(json.get("reason").is_none());

        let panic = PanicRequest::with_reason("发现异常");
        let json = serde_json::to_value(panic).unwrap();
        assert_eq!(json["reason"], "发现异常");

        let empty_panic = PanicRequest::new();
        let json = serde_json::to_value(empty_panic).unwrap();
        assert!(json.get("reason").is_none());
    }

    #[test]
    fn a_event_parses_all_documented_types() {
        let cases = [
            ("order.updated", "OrderUpdated"),
            ("position.changed", "PositionChanged"),
            ("account.changed", "AccountChanged"),
            ("account.balance_changed", "AccountBalanceChanged"),
            ("query.cache_hit", "QueryCacheHit"),
            ("replace.updated", "ReplaceUpdated"),
            ("order.no_mapping", "OrderNoMapping"),
            ("order.manual_review", "OrderManualReview"),
            ("risk.panic", "RiskPanic"),
            ("health.changed", "HealthChanged"),
            ("mock.account_changed", "MockAccountChanged"),
            ("ws.lagged", "WsLagged"),
        ];

        for (type_name, variant) in cases {
            let event: AEvent = serde_json::from_value(json!({
                "type": type_name,
                "timestamp_ms": 1730000000000_i64,
                "data": {"value": 1}
            }))
            .unwrap();
            let name = match &event {
                AEvent::OrderUpdated { .. } => "OrderUpdated",
                AEvent::PositionChanged { .. } => "PositionChanged",
                AEvent::AccountChanged { .. } => "AccountChanged",
                AEvent::AccountBalanceChanged { .. } => "AccountBalanceChanged",
                AEvent::QueryCacheHit { .. } => "QueryCacheHit",
                AEvent::ReplaceUpdated { .. } => "ReplaceUpdated",
                AEvent::OrderNoMapping { .. } => "OrderNoMapping",
                AEvent::OrderManualReview { .. } => "OrderManualReview",
                AEvent::RiskPanic { .. } => "RiskPanic",
                AEvent::HealthChanged { .. } => "HealthChanged",
                AEvent::MockAccountChanged { .. } => "MockAccountChanged",
                AEvent::WsLagged { .. } => "WsLagged",
                AEvent::Unknown { .. } => "Unknown",
            };
            assert_eq!(name, variant);

            if let AEvent::QueryCacheHit {
                data,
                timestamp_ms,
                from_cache,
                ..
            } = &event
            {
                assert_eq!(data["value"], 1);
                assert_eq!(*timestamp_ms, Some(1730000000000_i64));
                assert!(!from_cache);
            } else {
                assert!(!matches!(&event, AEvent::Unknown { .. }));
            }
        }
    }

    #[test]
    fn a_event_unknown_preserves_type_data_and_timestamp() {
        let event: AEvent = serde_json::from_value(json!({
            "type": "future.event",
            "timestamp_ms": 42,
            "data": {"x": 1}
        }))
        .unwrap();
        match event {
            AEvent::Unknown {
                type_name,
                data,
                timestamp_ms,
            } => {
                assert_eq!(type_name, "future.event");
                assert_eq!(data["x"], 1);
                assert_eq!(timestamp_ms, Some(42));
            }
            _ => panic!("expected unknown"),
        }
    }

    #[test]
    fn a_event_converts_to_unified_broker_event() {
        let event: AEvent = serde_json::from_value(json!({
            "type": "order.updated",
            "timestamp_ms": 42,
            "data": {"client_order_id": "C1"}
        }))
        .unwrap();
        let unified: crate::types::BrokerEvent = event.into();
        assert!(matches!(
            unified,
            crate::types::BrokerEvent::OrderUpdated {
                timestamp_ms: Some(42),
                ..
            }
        ));

        let unknown: AEvent = serde_json::from_value(json!({
            "type": "future.event",
            "timestamp_ms": 7,
            "data": {"x": 1}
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
                assert_eq!(data["x"], 1);
                assert_eq!(timestamp_ms, Some(7));
            }
            _ => panic!("expected unknown"),
        }
    }

    #[test]
    fn a_event_query_cache_hit_preserves_cache_markers() {
        let event: AEvent = serde_json::from_value(json!({
            "type": "query.cache_hit",
            "timestamp_ms": 7,
            "data": {
                "from_cache": true,
                "cached_at": "2026-01-01T00:00:00Z",
                "account": "A1"
            }
        }))
        .unwrap();
        match event {
            AEvent::QueryCacheHit {
                data,
                from_cache,
                cached_at,
                timestamp_ms,
            } => {
                assert!(from_cache);
                assert_eq!(cached_at.as_deref(), Some("2026-01-01T00:00:00Z"));
                assert_eq!(data["account"], "A1");
                assert_eq!(timestamp_ms, Some(7));
            }
            _ => panic!("expected query cache hit"),
        }
    }

    #[test]
    fn a_event_new_v040_types_preserve_payload_and_timestamp() {
        let mock: AEvent = serde_json::from_value(json!({
            "type": "mock.account_changed",
            "timestamp_ms": 1730000000000_i64,
            "data": {"cash": 100000.0, "positions": []}
        }))
        .unwrap();
        assert!(matches!(
            mock,
            AEvent::MockAccountChanged { data, timestamp_ms }
                if data["cash"] == 100000.0 && timestamp_ms == Some(1730000000000)
        ));

        let lagged: AEvent = serde_json::from_value(json!({
            "type": "ws.lagged",
            "timestamp_ms": 1730000000001_i64,
            "data": {"skipped": 17, "message": "consumer lagged, some events were skipped"}
        }))
        .unwrap();
        match lagged {
            AEvent::WsLagged { data, timestamp_ms } => {
                assert_eq!(data["skipped"], 17);
                assert_eq!(timestamp_ms, Some(1730000000001));
            }
            other => panic!("expected WsLagged, got {other:?}"),
        }
    }

    #[test]
    fn a_event_new_v040_types_convert_to_unified_events() {
        let mock: AEvent = serde_json::from_value(json!({
            "type": "mock.account_changed",
            "timestamp_ms": 42,
            "data": {"updated": true}
        }))
        .unwrap();
        assert!(matches!(
            crate::types::BrokerEvent::from(mock),
            crate::types::BrokerEvent::MockAccountChanged {
                data,
                timestamp_ms: Some(42)
            } if data["updated"] == true
        ));

        let lagged: AEvent = serde_json::from_value(json!({
            "type": "ws.lagged",
            "timestamp_ms": 43,
            "data": {"skipped": 3}
        }))
        .unwrap();
        assert!(matches!(
            crate::types::BrokerEvent::from(lagged),
            crate::types::BrokerEvent::WsLagged {
                data,
                timestamp_ms: Some(43)
            } if data["skipped"] == 3
        ));
    }

    #[test]
    fn a_event_unknown_type_remains_unknown_after_new_types_are_added() {
        let event: AEvent = serde_json::from_value(json!({
            "type": "future.event",
            "timestamp_ms": 44,
            "data": {"x": 1}
        }))
        .unwrap();
        assert!(matches!(event, AEvent::Unknown { type_name, .. } if type_name == "future.event"));
    }

    #[test]
    fn a_event_without_timestamp_still_parses() {
        let event: AEvent = serde_json::from_value(json!({
            "type": "order.updated",
            "data": {"status": "FILLED"}
        }))
        .unwrap();
        match event {
            AEvent::OrderUpdated { timestamp_ms, data } => {
                assert_eq!(timestamp_ms, None);
                assert_eq!(data["status"], "FILLED");
            }
            _ => panic!("expected order updated"),
        }
    }

    #[test]
    fn a_event_malformed_json_is_rejected_by_strict_deserialize() {
        // AEvent's Deserialize is strict; the WebSocket layer converts malformed
        // text into an Unknown event so the stream never panics.
        assert!(serde_json::from_str::<AEvent>("not json").is_err());
    }

    #[test]
    fn order_request_without_mock_keeps_the_030_wire_bytes() {
        // Regression guard: adding `mock` must not add a byte to existing
        // request bodies. `dry_run=false` still serializes because it has been
        // part of the wire contract since 0.1.0; `mock=false` is omitted
        // because the server defaults it to false.
        let request = OrderRequest::new("C1", "512100", "buy", 3.305, 100, false);
        assert_eq!(
            serde_json::to_string(&request).unwrap(),
            r#"{"client_order_id":"C1","symbol":"512100","side":"buy","price":3.305,"quantity":100,"dry_run":false}"#
        );
    }

    #[test]
    fn order_request_mock_constructor_sends_mock_with_dry_run_false() {
        let request = OrderRequest::mock("c1", "512100", "buy", 3.305, 100);
        assert_eq!(
            serde_json::to_string(&request).unwrap(),
            r#"{"client_order_id":"c1","symbol":"512100","side":"buy","price":3.305,"quantity":100,"dry_run":false,"mock":true}"#
        );
    }

    #[test]
    fn order_parses_mock_fill_receipt_fields() {
        let order: Order = serde_json::from_value(json!({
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
        }))
        .unwrap();
        assert_eq!(order.mock, Some(true));
        assert_eq!(order.fill_price, Some(3.312));
        assert_eq!(order.filled_quantity, Some(100.0));
        assert_eq!(order.filled_at_ms, Some(1787910698040));
        // `contract_id` is now the typed `order_no` (B6 alignment); it must not
        // be duplicated in the flatten catch-all.
        assert_eq!(order.order_no.as_deref(), Some("MOCK-1787910698040-c1"));
        assert!(order.extra.get("contract_id").is_none());
    }

    #[test]
    fn order_without_mock_receipt_fields_is_none() {
        // Real and dry-run responses carry explicit nulls for the receipt
        // fields; older servers omit them entirely. Both become `None`.
        let explicit_null: Order = serde_json::from_value(json!({
            "client_order_id": "c2",
            "status": "Submitted",
            "dry_run": true,
            "mock": false,
            "fill_price": null,
            "filled_quantity": null,
            "filled_at_ms": null
        }))
        .unwrap();
        assert_eq!(explicit_null.mock, Some(false));
        assert_eq!(explicit_null.fill_price, None);
        assert_eq!(explicit_null.filled_quantity, None);
        assert_eq!(explicit_null.filled_at_ms, None);

        let absent: Order = serde_json::from_value(json!({"client_order_id": "c3"})).unwrap();
        assert_eq!(absent.mock, None);
        assert_eq!(absent.fill_price, None);
        assert_eq!(absent.filled_at_ms, None);
    }

    #[test]
    fn order_parses_typed_named_mock_account() {
        let order: Order = serde_json::from_value(json!({
            "client_order_id": "c4",
            "status": "Filled",
            "mock": true,
            "account": "factor_maker"
        }))
        .unwrap();
        assert_eq!(order.account.as_deref(), Some("factor_maker"));
        // `account` must be typed, not duplicated in the flatten catch-all.
        assert!(order.extra.get("account").is_none());
    }

    #[test]
    fn order_without_account_keeps_extra_clean() {
        let order: Order = serde_json::from_value(json!({"client_order_id": "c5"})).unwrap();
        assert_eq!(order.account, None);
        assert!(order.extra.get("account").is_none());
    }

    #[test]
    fn mock_account_parses_server_shape() {
        let account: MockAccount = serde_json::from_value(json!({
            "cash": 100000.0,
            "positions": [{
                "symbol": "518850",
                "quantity": 1000.0,
                "available_quantity": 900.0,
                "average_cost": 9.0
            }],
            "created_at_ms": 1787910698040_u64,
            "updated_at_ms": 1787910698041_u64
        }))
        .unwrap();
        assert_eq!(account.cash, 100000.0);
        assert_eq!(account.positions.len(), 1);
        assert_eq!(account.positions[0].symbol, "518850");
        assert_eq!(account.positions[0].quantity, 1000.0);
        assert_eq!(account.positions[0].available_quantity, 900.0);
        assert_eq!(account.positions[0].average_cost, 9.0);
        assert_eq!(account.created_at_ms, 1787910698040);
        assert_eq!(account.updated_at_ms, 1787910698041);
    }

    #[test]
    fn mock_account_defaults_positions_and_average_cost() {
        let account: MockAccount = serde_json::from_value(json!({
            "cash": 0.0,
            "positions": [{"symbol": "518850", "quantity": 1.0, "available_quantity": 1.0}],
            "created_at_ms": 1_u64,
            "updated_at_ms": 1_u64
        }))
        .unwrap();
        assert_eq!(account.positions[0].average_cost, 0.0);

        let empty: MockAccount = serde_json::from_value(json!({
            "cash": 0.0,
            "created_at_ms": 1_u64,
            "updated_at_ms": 1_u64
        }))
        .unwrap();
        assert!(empty.positions.is_empty());
    }

    #[test]
    fn init_mock_account_request_serializes_server_shape() {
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
        assert_eq!(
            serde_json::to_string(&request).unwrap(),
            r#"{"cash":100000.0,"positions":[{"symbol":"518850","quantity":1000.0,"available_quantity":1000.0,"average_cost":9.0}],"reset":false}"#
        );

        let reset = InitMockAccountRequest {
            cash: 0.0,
            ..Default::default()
        };
        assert_eq!(
            serde_json::to_string(&reset).unwrap(),
            r#"{"cash":0.0,"positions":[],"reset":false}"#
        );
    }

    #[test]
    fn account_funds_parses_real_server_field_names() {
        let value: AccountFunds = serde_json::from_value(json!({
            "total_asset": 12345.67,
            "total_market_value": 8000.0,
            "cash_balance": 4345.67,
            "withdrawable": 4000.0,
            "available": 4200.0,
            "frozen": 145.67,
            "total_pnl": 123.45,
            "day_pnl": -6.78,
            "raw": {"总资产": "12345.67"}
        }))
        .unwrap();
        assert_eq!(value.total_asset, Some(12345.67));
        assert_eq!(value.market_value, Some(8000.0));
        assert_eq!(value.cash, Some(4345.67));
        assert_eq!(value.withdrawable, Some(4000.0));
        assert_eq!(value.available, Some(4200.0));
        assert_eq!(value.frozen, Some(145.67));
        assert_eq!(value.total_pnl, Some(123.45));
        assert_eq!(value.day_pnl, Some(-6.78));
        for key in [
            "total_market_value",
            "cash_balance",
            "withdrawable",
            "total_pnl",
            "day_pnl",
        ] {
            assert!(value.extra.get(key).is_none(), "{key} must be typed");
        }
    }

    #[test]
    fn position_parses_real_server_field_names() {
        let value: Position = serde_json::from_value(json!({
            "symbol": "512100",
            "name": "沪深300ETF",
            "total": 1000.0,
            "available": 900.0,
            "cost": 3.25,
            "current_price": 3.30,
            "market_value": 3300.0,
            "today_qty": 100.0,
            "yesterday_qty": 900.0,
            "raw": ["1", "2"]
        }))
        .unwrap();
        assert_eq!(value.quantity, Some(1000.0));
        assert_eq!(value.available_quantity, Some(900.0));
        assert_eq!(value.cost_price, Some(3.25));
        assert_eq!(value.last_price, Some(3.30));
        assert_eq!(value.market_value, Some(3300.0));
        // The server sends no `market_price`; it must stay `None` here and be
        // resolved to `last_price` by the unified conversion.
        assert_eq!(value.market_price, None);
        for key in ["total", "available", "cost", "current_price"] {
            assert!(value.extra.get(key).is_none(), "{key} must be typed");
        }
    }

    #[test]
    fn panel_order_parses_contract_id_filled_price_and_times() {
        let value: Order = serde_json::from_value(json!({
            "order_date": "20260826",
            "order_time": "09:00:00",
            "symbol": "600000",
            "name": "浦发银行",
            "side": "买入",
            "status": "已成",
            "quantity": 100.0,
            "filled_quantity": 100.0,
            "price": 10.0,
            "filled_price": 10.0,
            "contract_id": "586406",
            "raw": []
        }))
        .unwrap();
        assert_eq!(value.order_no.as_deref(), Some("586406"));
        assert_eq!(value.fill_price, Some(10.0));
        assert_eq!(value.order_date.as_deref(), Some("20260826"));
        assert_eq!(value.order_time.as_deref(), Some("09:00:00"));
        assert_eq!(value.status.as_deref(), Some("已成"));
        for key in ["contract_id", "filled_price", "order_date", "order_time"] {
            assert!(value.extra.get(key).is_none(), "{key} must be typed");
        }
    }

    #[test]
    fn order_record_parses_epoch_times_and_trading_day() {
        let value: Order = serde_json::from_value(json!({
            "client_order_id": "C1",
            "status": "Filled",
            "symbol": "600000",
            "side": "buy",
            "price": 10.0,
            "quantity": 100.0,
            "dry_run": false,
            "mock": true,
            "account": "factor_maker",
            "contract_id": "586406",
            "created_at_ms": 1787910698040_u64,
            "updated_at_ms": 1787910698041_u64,
            "trading_day": "2026-12-10",
            "message": "委托已挂单"
        }))
        .unwrap();
        assert_eq!(value.order_no.as_deref(), Some("586406"));
        assert_eq!(value.created_at_ms, Some(1787910698040));
        assert_eq!(value.updated_at_ms, Some(1787910698041));
        assert_eq!(value.trading_day.as_deref(), Some("2026-12-10"));
        assert_eq!(value.account.as_deref(), Some("factor_maker"));
        assert_eq!(value.mock, Some(true));
        for key in [
            "contract_id",
            "created_at_ms",
            "updated_at_ms",
            "trading_day",
        ] {
            assert!(value.extra.get(key).is_none(), "{key} must be typed");
        }
    }

    #[test]
    fn trade_and_pnl_parse_real_server_field_names() {
        let trade: Trade = serde_json::from_value(json!({
            "trade_date": "20260826",
            "trade_time": "09:00:00",
            "symbol": "600000",
            "name": "浦发银行",
            "side": "买入",
            "quantity": 100.0,
            "price": 10.0,
            "amount": 1000.0,
            "contract_id": "586406",
            "trade_id": "T1",
            "trade_type": "成交",
            "raw": []
        }))
        .unwrap();
        assert_eq!(trade.order_no.as_deref(), Some("586406"));
        assert_eq!(trade.trade_date.as_deref(), Some("20260826"));
        assert_eq!(trade.trade_type.as_deref(), Some("成交"));
        for key in ["contract_id", "trade_date", "trade_type"] {
            assert!(trade.extra.get(key).is_none(), "{key} must be typed");
        }

        let pnl: Pnl = serde_json::from_value(json!({
            "day_pnl": -12.5,
            "total_pnl": 99.5
        }))
        .unwrap();
        assert_eq!(pnl.today_pnl, Some(-12.5));
        assert_eq!(pnl.total_pnl, Some(99.5));
        assert!(pnl.extra.get("day_pnl").is_none());
    }

    #[test]
    fn order_state_maps_english_enum_and_panel_text() {
        let cases = [
            ("Pending", Some(OrderState::Pending)),
            ("Filling", Some(OrderState::Filling)),
            ("Filled", Some(OrderState::Working)),
            ("Confirmed", Some(OrderState::Filled)),
            ("need_manual_review", Some(OrderState::NeedManualReview)),
            ("Cancelled", Some(OrderState::Cancelled)),
            ("Rejected", Some(OrderState::Rejected)),
            ("Failed", Some(OrderState::Failed)),
            ("已成", Some(OrderState::Filled)),
            ("全部成交", Some(OrderState::Filled)),
            ("已报", Some(OrderState::Working)),
            ("部分成交", Some(OrderState::PartiallyFilled)),
            ("部成", Some(OrderState::PartiallyFilled)),
            ("已撤", Some(OrderState::Cancelled)),
            ("已废", Some(OrderState::Void)),
            ("待撤", Some(OrderState::PendingCancel)),
            ("", None),
            ("mystery", None),
        ];
        for (status, expected) in cases {
            let order: Order = serde_json::from_value(json!({"status": status})).unwrap();
            assert_eq!(order.state(), expected, "status {status:?}");
        }

        let no_status: Order = serde_json::from_value(json!({})).unwrap();
        assert_eq!(no_status.state(), None);
    }

    #[test]
    fn cached_preserves_stale_flag() {
        let wrapped: Cached<Vec<Position>> = serde_json::from_value(json!({
            "data": [],
            "from_cache": true,
            "stale": true,
            "cached_at": 1
        }))
        .unwrap();
        assert!(wrapped.from_cache);
        assert_eq!(wrapped.stale, Some(true));

        let mapped = wrapped.map(|positions| positions.len());
        assert_eq!(mapped.stale, Some(true));

        let bare: Cached<Vec<Position>> = serde_json::from_value(json!([])).unwrap();
        assert_eq!(bare.stale, None);

        let explicit_false: Cached<AccountFunds> = serde_json::from_value(json!({
            "data": {"account": "A1"},
            "from_cache": true,
            "stale": false
        }))
        .unwrap();
        assert_eq!(explicit_false.stale, Some(false));
    }

    #[test]
    fn health_live_parses_all_fields_and_keeps_unknown_ones() {
        let live: HealthLive = serde_json::from_value(json!({
            "status": "alive",
            "pid": 4242,
            "version": "0.4.2",
            "started_at_ms": 1787910000000_u64,
            "uptime_ms": 1038040_u64,
            "config_generation": 7,
            "screen_locked": false,
            "last_deep_probe_ok_ms": 1787911000000_u64,
            "timestamp_ms": 1787911038040_u64,
            "future_field": {"x": 1}
        }))
        .unwrap();
        assert_eq!(live.status.as_deref(), Some("alive"));
        assert_eq!(live.pid, Some(4242));
        assert_eq!(live.version.as_deref(), Some("0.4.2"));
        assert_eq!(live.started_at_ms, Some(1787910000000));
        assert_eq!(live.uptime_ms, Some(1038040));
        assert_eq!(live.config_generation, Some(7));
        assert_eq!(live.screen_locked, Some(false));
        assert_eq!(live.last_deep_probe_ok_ms, Some(1787911000000));
        assert_eq!(live.timestamp_ms, Some(1787911038040));
        assert_eq!(live.extra["future_field"]["x"], 1);

        let minimal: HealthLive = serde_json::from_value(json!({"status": "alive"})).unwrap();
        assert_eq!(minimal.pid, None);
        assert_eq!(minimal.last_deep_probe_ok_ms, None);
    }

    #[test]
    fn health_parses_m12_layered_diagnostics() {
        let health: Health = serde_json::from_value(json!({
            "status": "degraded",
            "reason": "ax_probe_timeout",
            "reasons": ["ax_probe_timeout", "ths_offline"],
            "retryable": true,
            "recommended_action": "inspect_ths_gui",
            "screen_locked": false,
            "probe_timeout": true,
            "probe": {
                "state": "timeout",
                "inflight_ms": 1000,
                "last_ok_ms": 1787910000000_i64
            },
            "ths_online": null,
            "ax_permission": null,
            "gui_queue_depth": 0,
            "gui_busy": false,
            "last_refresh_at_ms": 1787910698040_i64,
            "last_order_success": true,
            "last_cancel_success": false,
            "last_gui_ok_ms": 1787910698000_i64,
            "live_enabled": true,
            "market_feed": {
                "ok": false,
                "reason": "feed_empty",
                "since_ms": 1787910000000_u64,
                "last_checked_ms": 1787911000000_u64,
                "samples": 12
            },
            "config_generation": 9,
            "version": "0.4.2",
            "panic": {"panicked": false},
            "audit_writable": true,
            "last_refresh_error": {"code": "refresh_failed", "at_ms": 1787910500000_u64},
            "gui_idle_ms": 300000,
            "snapshot_age_ms": 120000,
            "uptime_ms": 1038040,
            "timestamp_ms": 1787911038040_i64
        }))
        .unwrap();

        assert_eq!(health.reason.as_deref(), Some("ax_probe_timeout"));
        assert_eq!(health.reasons, ["ax_probe_timeout", "ths_offline"]);
        assert_eq!(health.retryable, Some(true));
        assert_eq!(
            health.recommended_action.as_deref(),
            Some("inspect_ths_gui")
        );
        assert_eq!(health.screen_locked, Some(false));
        assert_eq!(health.probe_timeout, Some(true));
        // A probe timeout leaves both booleans null; callers must read `reason`.
        assert_eq!(health.ths_online, None);
        assert_eq!(health.ax_permission, None);

        let probe = health.probe.as_ref().unwrap();
        assert_eq!(probe.state.as_deref(), Some("timeout"));
        assert_eq!(probe.inflight_ms, Some(1000));
        assert_eq!(probe.last_ok_ms, Some(1787910000000));

        let error = health.last_refresh_error.as_ref().unwrap();
        assert_eq!(error.code.as_deref(), Some("refresh_failed"));
        assert_eq!(error.at_ms, Some(1787910500000));

        let feed = health.market_feed.as_ref().unwrap();
        assert_eq!(feed.ok, Some(false));
        assert_eq!(feed.reason.as_deref(), Some("feed_empty"));
        assert_eq!(feed.since_ms, Some(1787910000000));
        assert_eq!(feed.last_checked_ms, Some(1787911000000));
        assert_eq!(feed.samples, Some(12));

        assert_eq!(health.gui_idle_ms, Some(300000));
        assert_eq!(health.snapshot_age_ms, Some(120000));
        assert_eq!(health.uptime_ms, Some(1038040));
        assert_eq!(health.live_enabled, Some(true));
        assert_eq!(health.last_gui_ok_ms, Some(1787910698000));
        assert_eq!(health.config_generation, Some(9));

        for key in [
            "reason",
            "reasons",
            "retryable",
            "recommended_action",
            "screen_locked",
            "probe_timeout",
            "probe",
            "last_refresh_error",
            "gui_idle_ms",
            "snapshot_age_ms",
            "uptime_ms",
            "market_feed",
            "live_enabled",
            "last_gui_ok_ms",
            "config_generation",
        ] {
            assert!(health.extra.get(key).is_none(), "{key} must be typed");
        }
    }

    #[test]
    fn transaction_parses_real_server_operation_shape() {
        let tx: Transaction = serde_json::from_value(json!({
            "date": "20260826",
            "time": "09:00:00",
            "symbol": "600000",
            "name": "浦发银行",
            "operation": "买入",
            "quantity": 100,
            "price": 10,
            "amount": 1000,
            "balance": 5000,
            "raw": []
        }))
        .unwrap();
        assert_eq!(tx.transaction_type.as_deref(), Some("买入"));
        assert_eq!(tx.date.as_deref(), Some("20260826"));
        assert_eq!(tx.time.as_deref(), Some("09:00:00"));
        assert_eq!(tx.name.as_deref(), Some("浦发银行"));
        assert_eq!(tx.symbol.as_deref(), Some("600000"));
        assert_eq!(tx.quantity, Some(100.0));
        assert_eq!(tx.price, Some(10.0));
        assert_eq!(tx.amount, Some(1000.0));
        assert_eq!(tx.balance, Some(5000.0));
        // Fields the server never sends stay `None` for source compatibility.
        assert_eq!(tx.transaction_id, None);
        assert_eq!(tx.remark, None);
        assert_eq!(tx.created_at, None);
        for key in [
            "date",
            "time",
            "symbol",
            "name",
            "operation",
            "quantity",
            "price",
            "amount",
            "balance",
        ] {
            assert!(tx.extra.get(key).is_none(), "{key} must be typed");
        }
    }

    #[test]
    fn transaction_still_parses_legacy_client_shape() {
        let tx: Transaction = serde_json::from_value(json!({
            "transaction_id": "X1",
            "transaction_type": "buy",
            "symbol": "600000",
            "amount": -100.0,
            "remark": "manual",
            "created_at": "2026-08-26T09:00:00Z"
        }))
        .unwrap();
        assert_eq!(tx.transaction_id.as_deref(), Some("X1"));
        assert_eq!(tx.transaction_type.as_deref(), Some("buy"));
        assert_eq!(tx.amount, Some(-100.0));
        assert_eq!(tx.remark.as_deref(), Some("manual"));
        assert_eq!(tx.created_at.as_deref(), Some("2026-08-26T09:00:00Z"));
        assert_eq!(tx.date, None);
        assert_eq!(tx.quantity, None);
    }

    #[test]
    fn order_parses_failure_classification() {
        let order: Order = serde_json::from_value(json!({
            "client_order_id": "F1",
            "status": "Failed",
            "failure": {
                "code": "ths_loading",
                "message": "盘口加载中",
                "retryable": true,
                "retry_after_ms": 30000,
                "detail": {"panel": "quote"}
            }
        }))
        .unwrap();
        let failure = order.failure.as_ref().unwrap();
        assert_eq!(failure.code.as_deref(), Some("ths_loading"));
        assert_eq!(failure.message.as_deref(), Some("盘口加载中"));
        assert_eq!(failure.retryable, Some(true));
        assert_eq!(failure.retry_after_ms, Some(30000));
        assert_eq!(failure.detail["panel"], "quote");
        // `failure` must be typed, not duplicated in the flatten catch-all.
        assert!(order.extra.get("failure").is_none());

        let old: Order = serde_json::from_value(json!({"client_order_id": "F2"})).unwrap();
        assert_eq!(old.failure, None);
    }

    #[test]
    fn order_parses_cancel_and_replace_lifecycle_fields() {
        let order: Order = serde_json::from_value(json!({
            "client_order_id": "L1",
            "status": "Filled",
            "cancel_requested_at_ms": 1787910698000_u64,
            "cancel_status": "confirmed",
            "cancel_message": "已撤",
            "cancel_attempt_count": 2,
            "replace_requested_at_ms": 1787910699000_u64,
            "replace_status": "failed",
            "replace_message": "改单失败",
            "replace_attempt_count": 1,
            "previous_price": 10.0,
            "previous_quantity": 100.0
        }))
        .unwrap();
        assert_eq!(order.cancel_requested_at_ms, Some(1787910698000));
        assert_eq!(order.cancel_status.as_deref(), Some("confirmed"));
        assert_eq!(order.cancel_message.as_deref(), Some("已撤"));
        assert_eq!(order.cancel_attempt_count, Some(2));
        assert_eq!(order.replace_requested_at_ms, Some(1787910699000));
        assert_eq!(order.replace_status.as_deref(), Some("failed"));
        assert_eq!(order.replace_message.as_deref(), Some("改单失败"));
        assert_eq!(order.replace_attempt_count, Some(1));
        assert_eq!(order.previous_price, Some(10.0));
        assert_eq!(order.previous_quantity, Some(100.0));
        assert_eq!(order.reason, None);
        for key in [
            "cancel_requested_at_ms",
            "cancel_status",
            "cancel_message",
            "cancel_attempt_count",
            "replace_requested_at_ms",
            "replace_status",
            "replace_message",
            "replace_attempt_count",
            "previous_price",
            "previous_quantity",
        ] {
            assert!(order.extra.get(key).is_none(), "{key} must be typed");
        }

        // `CancelOrderResponse.reason` is typed on the same model.
        let cancelled: Order = serde_json::from_value(json!({
            "client_order_id": "L1",
            "status": "Cancelled",
            "reason": "manual"
        }))
        .unwrap();
        assert_eq!(cancelled.reason.as_deref(), Some("manual"));
        assert!(cancelled.extra.get("reason").is_none());
    }
}
