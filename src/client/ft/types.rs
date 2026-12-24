//! Typed wire models for the FT (非凸仿真盘) server HTTP JSON v1 contract.
//!
//! Field names, enum strings and fixed-point `*_e8` integers follow
//! `docs/ft-client-contract.md` and the `trading_protocol` v1 wire format.
//! All monetary/price/quantity values are `int64` scaled by `1e8`; JSON never
//! carries floating point numbers and never includes `schema_version`.

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

/// Enum string: buy side (`ORDER_SIDE_BUY`).
pub const ORDER_SIDE_BUY: &str = "ORDER_SIDE_BUY";
/// Enum string: sell side (`ORDER_SIDE_SELL`).
pub const ORDER_SIDE_SELL: &str = "ORDER_SIDE_SELL";

/// Enum string: limit order type (`ORDER_TYPE_LIMIT`).
pub const ORDER_TYPE_LIMIT: &str = "ORDER_TYPE_LIMIT";

/// Enum string: CNY currency (`CURRENCY_CNY`).
pub const CURRENCY_CNY: &str = "CURRENCY_CNY";

/// Enum string: order submitted (`ORDER_STATUS_SUBMITTED`).
pub const ORDER_STATUS_SUBMITTED: &str = "ORDER_STATUS_SUBMITTED";
/// Enum string: order filled (`ORDER_STATUS_FILLED`).
pub const ORDER_STATUS_FILLED: &str = "ORDER_STATUS_FILLED";
/// Enum string: order partially filled (`ORDER_STATUS_PARTIALLY_FILLED`).
pub const ORDER_STATUS_PARTIALLY_FILLED: &str = "ORDER_STATUS_PARTIALLY_FILLED";
/// Enum string: order rejected (`ORDER_STATUS_REJECTED`).
pub const ORDER_STATUS_REJECTED: &str = "ORDER_STATUS_REJECTED";
/// Enum string: order cancelled (`ORDER_STATUS_CANCELLED`).
pub const ORDER_STATUS_CANCELLED: &str = "ORDER_STATUS_CANCELLED";
/// Enum string: order status unspecified (`ORDER_STATUS_UNSPECIFIED`).
pub const ORDER_STATUS_UNSPECIFIED: &str = "ORDER_STATUS_UNSPECIFIED";

/// Typed order lifecycle state derived from an FT order status string.
///
/// Unknown, empty or unrecognised status codes never map to a state
/// (`FtOrderState::parse` returns `None`), so callers fail closed instead of
/// treating an ambiguous order as terminal.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum FtOrderState {
    /// Order accepted and working (`ORDER_STATUS_SUBMITTED`).
    Submitted,
    /// Order working with a partial fill (`ORDER_STATUS_PARTIALLY_FILLED`).
    PartiallyFilled,
    /// Order fully filled (`ORDER_STATUS_FILLED`).
    Filled,
    /// Order cancelled (`ORDER_STATUS_CANCELLED`).
    Cancelled,
    /// Order rejected (`ORDER_STATUS_REJECTED`).
    Rejected,
    /// Status unspecified by the server (`ORDER_STATUS_UNSPECIFIED`).
    Unspecified,
}

impl FtOrderState {
    /// Parses an `ORDER_STATUS_*` code, tolerating surrounding whitespace and
    /// ASCII case differences. Unknown or blank codes return `None`.
    pub fn parse(raw: &str) -> Option<Self> {
        match raw.trim().to_ascii_uppercase().as_str() {
            "ORDER_STATUS_SUBMITTED" => Some(Self::Submitted),
            "ORDER_STATUS_PARTIALLY_FILLED" => Some(Self::PartiallyFilled),
            "ORDER_STATUS_FILLED" => Some(Self::Filled),
            "ORDER_STATUS_CANCELLED" => Some(Self::Cancelled),
            "ORDER_STATUS_REJECTED" => Some(Self::Rejected),
            "ORDER_STATUS_UNSPECIFIED" => Some(Self::Unspecified),
            _ => None,
        }
    }

    /// Whether the state is terminal (`Filled`, `Cancelled` or `Rejected`).
    ///
    /// `Unspecified` is never terminal.
    pub fn is_final(self) -> bool {
        matches!(self, Self::Filled | Self::Cancelled | Self::Rejected)
    }

    /// Whether the order is currently partially filled.
    pub fn is_partially_filled(self) -> bool {
        matches!(self, Self::PartiallyFilled)
    }

    /// Whether the order is still working (`Submitted` or `PartiallyFilled`).
    pub fn is_working(self) -> bool {
        matches!(self, Self::Submitted | Self::PartiallyFilled)
    }
}

/// Enum string: submit accepted (`SUBMIT_OUTCOME_ACCEPTED`).
pub const SUBMIT_OUTCOME_ACCEPTED: &str = "SUBMIT_OUTCOME_ACCEPTED";
/// Enum string: submit rejected (`SUBMIT_OUTCOME_REJECTED`).
pub const SUBMIT_OUTCOME_REJECTED: &str = "SUBMIT_OUTCOME_REJECTED";
/// Enum string: submit outcome unknown (`SUBMIT_OUTCOME_UNKNOWN`).
pub const SUBMIT_OUTCOME_UNKNOWN: &str = "SUBMIT_OUTCOME_UNKNOWN";
/// Enum string: submit outcome unspecified (`SUBMIT_OUTCOME_UNSPECIFIED`).
pub const SUBMIT_OUTCOME_UNSPECIFIED: &str = "SUBMIT_OUTCOME_UNSPECIFIED";

/// Source marker for simulated FT broker updates (`BROKER_FT_SIM`).
pub const BROKER_FT_SIM: &str = "BROKER_FT_SIM";

/// Account source marker for the broker mock snapshot (`ACCOUNT_SOURCE_BROKER_MOCK`).
pub const ACCOUNT_SOURCE_BROKER_MOCK: &str = "ACCOUNT_SOURCE_BROKER_MOCK";

/// Market string for the Shanghai Stock Exchange (`MARKET_CN_SSE`).
pub const MARKET_CN_SSE: &str = "MARKET_CN_SSE";
/// Market string for the Shenzhen Stock Exchange (`MARKET_CN_SZSE`).
pub const MARKET_CN_SZSE: &str = "MARKET_CN_SZSE";

/// Exchange + numeric code pair (`symbol = {"market": "...", "code": "600000"}`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FtSymbol {
    /// Market enum string, e.g. `MARKET_CN_SZSE`.
    pub market: String,
    /// Numeric security code, e.g. `000001`.
    pub code: String,
}

/// Fees attached to an order update.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Fees {
    /// Total fees in e8 units.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub total_e8: Option<i64>,
    /// Commission in e8 units.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub commission_e8: Option<i64>,
    /// Exchange fee in e8 units.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub exchange_e8: Option<i64>,
    /// Stamp duty in e8 units.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stamp_duty_e8: Option<i64>,
    /// Transfer fee in e8 units.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub transfer_fee_e8: Option<i64>,
    /// Currency enum string.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub currency: Option<String>,
    /// Unknown fields preserved for forward compatibility.
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

/// `GET /v1/health` response.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FtHealth {
    /// Overall health status, e.g. `ok`.
    pub status: String,
    /// Server service name.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub service: Option<String>,
    /// Server version.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub version: Option<String>,
    /// Whether the server is restricted to simulation.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub simulation_only: Option<bool>,
    /// Whether writes are globally disabled.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub read_only: Option<bool>,
    /// Current trading mode, e.g. `dry_run`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub trading_mode: Option<String>,
    /// Whether trading is halted.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub halted: Option<bool>,
    /// Unknown fields preserved for forward compatibility.
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

/// One account entry from `GET /v1/accounts`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FtAccountSummary {
    /// Caller-facing account label used for routing.
    pub account: String,
    /// Whether the account is enabled, when reported.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub enabled: Option<bool>,
    /// Masked broker account id.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub masked_account_id: Option<String>,
    /// Unknown fields preserved for forward compatibility.
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

/// `GET /v1/accounts` response.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FtAccountsResponse {
    /// Configured accounts.
    pub accounts: Vec<FtAccountSummary>,
    /// Unknown fields preserved for forward compatibility.
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

/// One position snapshot in e8 fixed-point units.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PositionSnapshot {
    /// Security symbol.
    pub symbol: FtSymbol,
    /// Total position quantity in e8 units.
    pub quantity_e8: i64,
    /// Available (sellable) quantity in e8 units.
    pub available_e8: i64,
    /// Average cost in e8 units.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub average_cost_e8: Option<i64>,
    /// Currency enum string.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub currency: Option<String>,
    /// Unknown fields preserved for forward compatibility.
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

/// `GET /v1/account?account=<label>` response.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AccountSnapshot {
    /// Cash balance in e8 units.
    pub cash_e8: i64,
    /// Positions held in the account.
    pub positions: Vec<PositionSnapshot>,
    /// Total equity in e8 units.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub equity_e8: Option<i64>,
    /// Snapshot trading date as `YYYYMMDD` (UTC+8).
    pub as_of_date: i32,
    /// Account source enum string, e.g. `ACCOUNT_SOURCE_BROKER_MOCK`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source: Option<String>,
    /// Currency enum string.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub currency: Option<String>,
    /// Unknown fields preserved for forward compatibility.
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

/// `GET /v1/positions?account=<label>` response.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FtPositionsResponse {
    /// Position snapshots.
    pub positions: Vec<PositionSnapshot>,
    /// Unknown fields preserved for forward compatibility.
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

/// Error detail embedded in an order update (proto `Error`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FtErrorDetail {
    /// Broker/server error code.
    pub code: String,
    /// Human-readable message.
    pub message: String,
    /// Proto `ErrorClass` enum name.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub error_class: Option<String>,
    /// Whether the caller may retry.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub retryable: Option<bool>,
    /// Suggested retry delay in milliseconds.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub retry_after_ms: Option<i64>,
    /// Epoch milliseconds of the error.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ts_ms: Option<i64>,
    /// Unknown fields preserved for forward compatibility.
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

/// One order update (proto `OrderUpdate` without `schema_version`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct OrderUpdate {
    /// Parent order id, if any.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub parent_id: Option<String>,
    /// Child order id, if any.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub child_id: Option<String>,
    /// Client-generated idempotency key.
    pub client_order_id: String,
    /// Order status enum string.
    pub status: String,
    /// Raw broker status text.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub status_text: Option<String>,
    /// Filled quantity in e8 units.
    pub filled_quantity_e8: i64,
    /// Filled average price in e8 units.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub filled_avg_price_e8: Option<i64>,
    /// Fees, when reported.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fees: Option<Fees>,
    /// Source marker, e.g. `BROKER_FT_SIM`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source: Option<String>,
    /// Event timestamp in epoch milliseconds.
    pub ts_ms: i64,
    /// Broker order number.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub order_no: Option<String>,
    /// Human-readable message.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub message: Option<String>,
    /// Structured error detail, when rejected/failed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub error: Option<FtErrorDetail>,
    /// Currency enum string.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub currency: Option<String>,
    /// Additive: ordered quantity in e8 units, when reported.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub quantity_e8: Option<i64>,
    /// Additive: remaining quantity in e8 units, when reported.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub remaining_quantity_e8: Option<i64>,
    /// Unknown fields preserved for forward compatibility.
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

impl OrderUpdate {
    /// Typed lifecycle state; `None` for unknown/blank status codes (fail-closed).
    pub fn state(&self) -> Option<FtOrderState> {
        FtOrderState::parse(&self.status)
    }

    /// Whether the order is in a terminal state; unknown/`Unspecified` → `false`.
    pub fn is_final(&self) -> bool {
        self.state().is_some_and(FtOrderState::is_final)
    }

    /// Whether the order is partially filled.
    pub fn is_partially_filled(&self) -> bool {
        self.state() == Some(FtOrderState::PartiallyFilled)
    }

    /// Filled quantity in e8 units; negative values fail closed to `None`.
    pub fn filled_quantity_e8(&self) -> Option<i64> {
        (self.filled_quantity_e8 >= 0).then_some(self.filled_quantity_e8)
    }

    /// Remaining quantity for a known ordered quantity, or `None` when the
    /// inputs are invalid (`ordered <= 0`, missing/negative `filled`, or
    /// `filled > ordered`) so callers never see a fabricated remainder.
    pub fn remaining_quantity_e8(&self, ordered_quantity_e8: i64) -> Option<i64> {
        if ordered_quantity_e8 <= 0 {
            return None;
        }
        let filled = self.filled_quantity_e8()?;
        if filled > ordered_quantity_e8 {
            return None;
        }
        Some(ordered_quantity_e8 - filled)
    }

    /// Incremental filled quantity since `previous_filled_e8`, or `None` when
    /// the watermark or fill is invalid/regressed (fail-closed).
    pub fn filled_delta_e8(&self, previous_filled_e8: i64) -> Option<i64> {
        if previous_filled_e8 < 0 {
            return None;
        }
        let filled = self.filled_quantity_e8()?;
        if filled < previous_filled_e8 {
            return None;
        }
        Some(filled - previous_filled_e8)
    }
}

/// `GET /v1/orders` response.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FtOrdersResponse {
    /// Order updates.
    pub orders: Vec<OrderUpdate>,
    /// Unknown fields preserved for forward compatibility.
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

/// `GET /v1/orders/{client_order_id}?account=<label>` response.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct QueryOrderResponse {
    /// Client-generated idempotency key.
    pub client_order_id: String,
    /// Order status enum string.
    pub status: String,
    /// Raw broker status text.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub status_text: Option<String>,
    /// Filled quantity in e8 units.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub filled_quantity_e8: Option<i64>,
    /// Filled average price in e8 units.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub filled_avg_price_e8: Option<i64>,
    /// Broker order number.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub order_no: Option<String>,
    /// Broker HTTP status, when recorded.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub http_status: Option<u16>,
    /// Broker response code.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub code: Option<String>,
    /// Human-readable message.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub message: Option<String>,
    /// Event timestamp in epoch milliseconds.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ts_ms: Option<i64>,
    /// Currency enum string.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub currency: Option<String>,
    /// Additive: ordered quantity in e8 units, when reported.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub quantity_e8: Option<i64>,
    /// Additive: remaining quantity in e8 units, when reported.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub remaining_quantity_e8: Option<i64>,
    /// Unknown fields preserved for forward compatibility.
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

impl QueryOrderResponse {
    /// Typed lifecycle state; `None` for unknown/blank status codes (fail-closed).
    pub fn state(&self) -> Option<FtOrderState> {
        FtOrderState::parse(&self.status)
    }

    /// Whether the order is in a terminal state; unknown/`Unspecified` → `false`.
    pub fn is_final(&self) -> bool {
        self.state().is_some_and(FtOrderState::is_final)
    }

    /// Whether the order is partially filled.
    pub fn is_partially_filled(&self) -> bool {
        self.state() == Some(FtOrderState::PartiallyFilled)
    }

    /// Filled quantity in e8 units; missing/negative values fail closed to `None`.
    pub fn filled_quantity_e8(&self) -> Option<i64> {
        self.filled_quantity_e8.filter(|filled| *filled >= 0)
    }

    /// Remaining quantity for a known ordered quantity, or `None` when the
    /// inputs are invalid (`ordered <= 0`, missing/negative `filled`, or
    /// `filled > ordered`) so callers never see a fabricated remainder.
    pub fn remaining_quantity_e8(&self, ordered_quantity_e8: i64) -> Option<i64> {
        if ordered_quantity_e8 <= 0 {
            return None;
        }
        let filled = self.filled_quantity_e8()?;
        if filled > ordered_quantity_e8 {
            return None;
        }
        Some(ordered_quantity_e8 - filled)
    }

    /// Incremental filled quantity since `previous_filled_e8`, or `None` when
    /// the watermark or fill is invalid/regressed (fail-closed).
    pub fn filled_delta_e8(&self, previous_filled_e8: i64) -> Option<i64> {
        if previous_filled_e8 < 0 {
            return None;
        }
        let filled = self.filled_quantity_e8()?;
        if filled < previous_filled_e8 {
            return None;
        }
        Some(filled - previous_filled_e8)
    }
}

/// `POST /v1/orders` request body (proto `SubmitOrder` without `schema_version`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SubmitOrderRequest {
    /// Client-generated idempotency key.
    pub client_order_id: String,
    /// Security symbol.
    pub symbol: FtSymbol,
    /// Side enum string (`ORDER_SIDE_BUY` / `ORDER_SIDE_SELL`).
    pub side: String,
    /// Limit price in e8 units.
    pub price_e8: i64,
    /// Quantity in e8 units.
    pub quantity_e8: i64,
    /// Order type enum string (`ORDER_TYPE_LIMIT`).
    pub order_type: String,
    /// Retry attempt number (`0..=4`).
    pub attempt: u32,
    /// Dry-run flag; defaults to `true` on the client.
    pub dry_run: bool,
    /// Parent order id, if any.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub parent_id: Option<String>,
    /// Child order id, if any.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub child_id: Option<String>,
    /// Currency enum string (`CURRENCY_CNY`).
    pub currency: String,
}

impl SubmitOrderRequest {
    /// Builds a limit-order dry-run request (`dry_run=true`, `attempt=0`,
    /// `order_type=ORDER_TYPE_LIMIT`, `currency=CURRENCY_CNY`).
    pub fn limit_dry_run(
        client_order_id: impl Into<String>,
        symbol: FtSymbol,
        side: impl Into<String>,
        price_e8: i64,
        quantity_e8: i64,
    ) -> Self {
        Self {
            client_order_id: client_order_id.into(),
            symbol,
            side: side.into(),
            price_e8,
            quantity_e8,
            order_type: ORDER_TYPE_LIMIT.to_owned(),
            attempt: 0,
            dry_run: true,
            parent_id: None,
            child_id: None,
            currency: CURRENCY_CNY.to_owned(),
        }
    }
}

/// Submit outcome detail returned by `POST /v1/orders`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SubmitResult {
    /// Submit outcome enum string (`SUBMIT_OUTCOME_*`).
    pub outcome: String,
    /// Order status or terminal result string, e.g. `dry_run`.
    pub status: String,
    /// Broker/server result code.
    pub code: String,
    /// Machine-readable reason.
    pub reason: String,
    /// Whether the caller may retry.
    pub retryable: bool,
    /// Suggested retry delay in milliseconds.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub retry_after_ms: Option<i64>,
    /// HTTP status recorded by the server (0 for paths without one).
    pub http_status: u32,
    /// Fill price in e8 units, when filled.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fill_price_e8: Option<i64>,
    /// Filled quantity in e8 units, when filled.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub filled_quantity_e8: Option<i64>,
    /// Broker order number.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub order_no: Option<String>,
    /// Human-readable message.
    pub message: String,
    /// Currency enum string.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub currency: Option<String>,
    /// Unknown fields preserved for forward compatibility.
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

/// `POST /v1/orders` response.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SubmitOrderResponse {
    /// Client-generated idempotency key.
    pub client_order_id: String,
    /// Submit result detail.
    pub result: SubmitResult,
    /// Whether this response is an idempotent replay of an earlier submit.
    pub replayed: bool,
    /// Server timestamp in epoch milliseconds.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ts_ms: Option<i64>,
    /// Unknown fields preserved for forward compatibility.
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

/// `POST /v1/orders/{client_order_id}/cancel` request body.
///
/// Both fields are optional; serialization omits absent ones.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct CancelOrderRequest {
    /// Attempt number, when set.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub attempt: Option<u32>,
    /// Cancellation reason, when set.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reason: Option<String>,
}

/// `POST /v1/orders/{client_order_id}/cancel` response.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CancelOrderResponse {
    /// Client-generated idempotency key.
    pub client_order_id: String,
    /// Whether the cancel request was accepted.
    pub accepted: bool,
    /// Order status enum string (or terminal replay status).
    pub status: String,
    /// Raw broker status text.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub status_text: Option<String>,
    /// Broker HTTP status, when recorded.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub http_status: Option<u16>,
    /// Broker response code.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub code: Option<String>,
    /// Human-readable message.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub message: Option<String>,
    /// Event timestamp in epoch milliseconds.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ts_ms: Option<i64>,
    /// Unknown fields preserved for forward compatibility.
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

/// `POST /v1/orders/{client_order_id}/replace` request body.
///
/// `client_order_id` is the caller's new deterministic replacement key (e.g.
/// the original id with an `-r<n>` suffix); it must differ from the order id
/// in the URL. At least one of `new_price_e8` / `new_quantity_e8` must be a
/// positive e8 value. `attempt` is validated by the client to `0..=4`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct ReplaceOrderRequest {
    /// New deterministic replacement key (must differ from the original id).
    #[serde(default)]
    pub client_order_id: String,
    /// New limit price in e8 units, when replacing the price.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub new_price_e8: Option<i64>,
    /// New quantity in e8 units, when replacing the quantity.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub new_quantity_e8: Option<i64>,
    /// Retry attempt number (`0..=4`), when set.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub attempt: Option<u32>,
    /// Replacement reason, when set.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reason: Option<String>,
}

/// `POST /v1/orders/{client_order_id}/replace` response.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ReplaceOrderResponse {
    /// New replacement key echoed by the server.
    pub client_order_id: String,
    /// Original order id that was replaced, when reported.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub replaced_client_order_id: Option<String>,
    /// Whether the replace request was accepted.
    pub accepted: bool,
    /// Whether this response is an idempotent replay of an earlier replace.
    #[serde(default)]
    pub replayed: bool,
    /// Resulting order status enum string.
    pub status: String,
    /// Raw broker status text.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub status_text: Option<String>,
    /// Filled quantity in e8 units, when reported.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub filled_quantity_e8: Option<i64>,
    /// Filled average price in e8 units, when reported.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub filled_avg_price_e8: Option<i64>,
    /// Broker order number.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub order_no: Option<String>,
    /// Broker HTTP status, when recorded.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub http_status: Option<u16>,
    /// Broker response code.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub code: Option<String>,
    /// Human-readable message.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub message: Option<String>,
    /// Event timestamp in epoch milliseconds.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ts_ms: Option<i64>,
    /// Currency enum string.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub currency: Option<String>,
    /// Unknown fields preserved for forward compatibility.
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

/// Query parameters for `GET /v1/orders`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FtOrderQuery {
    /// Account label (required by the server).
    pub account: String,
    /// Inclusive start trading date `YYYYMMDD` (UTC+8), optional.
    pub start_date: Option<String>,
    /// Inclusive end trading date `YYYYMMDD` (UTC+8), optional.
    pub end_date: Option<String>,
}

impl FtOrderQuery {
    /// Creates a query for one account with no date window.
    pub fn new(account: impl Into<String>) -> Self {
        Self {
            account: account.into(),
            start_date: None,
            end_date: None,
        }
    }

    /// Sets the inclusive start trading date (`YYYYMMDD`).
    pub fn start_date(mut self, start_date: impl Into<String>) -> Self {
        self.start_date = Some(start_date.into());
        self
    }

    /// Sets the inclusive end trading date (`YYYYMMDD`).
    pub fn end_date(mut self, end_date: impl Into<String>) -> Self {
        self.end_date = Some(end_date.into());
        self
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn health_parses_contract_example_and_preserves_unknown_fields() {
        let health: FtHealth = serde_json::from_value(json!({
            "status": "ok",
            "service": "stock_broker_ft_server",
            "version": "0.4.0",
            "simulation_only": true,
            "read_only": true,
            "trading_mode": "dry_run",
            "halted": false,
            "future_field": {"x": 1}
        }))
        .unwrap();
        assert_eq!(health.status, "ok");
        assert_eq!(health.service.as_deref(), Some("stock_broker_ft_server"));
        assert_eq!(health.version.as_deref(), Some("0.4.0"));
        assert_eq!(health.simulation_only, Some(true));
        assert_eq!(health.read_only, Some(true));
        assert_eq!(health.trading_mode.as_deref(), Some("dry_run"));
        assert_eq!(health.halted, Some(false));
        assert_eq!(health.extra["future_field"], json!({"x": 1}));
        assert!(health.extra.get("status").is_none());
    }

    #[test]
    fn missing_and_null_optional_fields_are_none_and_omitted_on_serialize() {
        let health: FtHealth = serde_json::from_value(json!({
            "status": "degraded",
            "version": null
        }))
        .unwrap();
        assert_eq!(health.status, "degraded");
        assert_eq!(health.version, None);
        assert_eq!(health.service, None);

        let serialized = serde_json::to_value(&health).unwrap();
        assert_eq!(serialized, json!({"status": "degraded"}));
    }

    #[test]
    fn account_snapshot_parses_large_e8_integers_without_floats() {
        let snapshot: AccountSnapshot = serde_json::from_value(json!({
            "cash_e8": 1234567890000_i64,
            "equity_e8": 1300000000000_i64,
            "as_of_date": 20261217,
            "source": ACCOUNT_SOURCE_BROKER_MOCK,
            "currency": CURRENCY_CNY,
            "positions": [
                {
                    "symbol": {"market": MARKET_CN_SZSE, "code": "000001"},
                    "quantity_e8": 10000000000_i64,
                    "available_e8": 10000000000_i64,
                    "average_cost_e8": 1050000000_i64,
                    "currency": CURRENCY_CNY
                }
            ]
        }))
        .unwrap();
        assert_eq!(snapshot.cash_e8, 1_234_567_890_000);
        assert_eq!(snapshot.equity_e8, Some(1_300_000_000_000));
        assert_eq!(snapshot.as_of_date, 20261217);
        assert_eq!(snapshot.source.as_deref(), Some(ACCOUNT_SOURCE_BROKER_MOCK));
        assert_eq!(snapshot.positions.len(), 1);
        assert_eq!(snapshot.positions[0].symbol.market, MARKET_CN_SZSE);
        assert_eq!(snapshot.positions[0].symbol.code, "000001");
        assert_eq!(snapshot.positions[0].quantity_e8, 10_000_000_000);
        assert_eq!(snapshot.positions[0].average_cost_e8, Some(1_050_000_000));

        let text = serde_json::to_string(&snapshot).unwrap();
        assert!(text.contains("1234567890000"));
        assert!(!text.contains("1234567890000.0"));
    }

    #[test]
    fn order_update_parses_contract_example_with_nested_fees_and_error() {
        let raw = json!({
            "parent_id": "P1",
            "child_id": "C1",
            "client_order_id": "C20261217-001",
            "status": ORDER_STATUS_REJECTED,
            "status_text": "6113",
            "filled_quantity_e8": 0,
            "filled_avg_price_e8": null,
            "fees": {"total_e8": 0, "currency": CURRENCY_CNY},
            "source": BROKER_FT_SIM,
            "ts_ms": 1765950014000_i64,
            "order_no": "12345",
            "message": "价格上涨买入涨停",
            "error": {
                "code": "6113",
                "message": "价格上涨买入涨停",
                "error_class": "ERROR_CLASS_DEFINITE",
                "retryable": false,
                "ts_ms": 1765950014000_i64
            },
            "currency": CURRENCY_CNY,
            "future_field": "kept"
        });
        let update: OrderUpdate = serde_json::from_value(raw).unwrap();
        assert_eq!(update.parent_id.as_deref(), Some("P1"));
        assert_eq!(update.child_id.as_deref(), Some("C1"));
        assert_eq!(update.client_order_id, "C20261217-001");
        assert_eq!(update.status, ORDER_STATUS_REJECTED);
        assert_eq!(update.status_text.as_deref(), Some("6113"));
        assert_eq!(update.filled_quantity_e8, 0);
        assert_eq!(update.filled_avg_price_e8, None);
        let fees = update.fees.as_ref().unwrap();
        assert_eq!(fees.total_e8, Some(0));
        assert_eq!(fees.currency.as_deref(), Some(CURRENCY_CNY));
        assert_eq!(update.source.as_deref(), Some(BROKER_FT_SIM));
        assert_eq!(update.ts_ms, 1_765_950_014_000);
        let error = update.error.as_ref().unwrap();
        assert_eq!(error.code, "6113");
        assert_eq!(error.error_class.as_deref(), Some("ERROR_CLASS_DEFINITE"));
        assert_eq!(error.retryable, Some(false));
        assert_eq!(update.extra["future_field"], "kept");
        assert!(update.extra.get("status").is_none());
    }

    #[test]
    fn query_and_cancel_responses_parse_with_optional_fields_absent() {
        let query: QueryOrderResponse = serde_json::from_value(json!({
            "client_order_id": "C20261217-001",
            "status": ORDER_STATUS_SUBMITTED,
            "status_text": "6109",
            "filled_quantity_e8": 0,
            "filled_avg_price_e8": null,
            "order_no": "12345",
            "http_status": 200,
            "code": "0",
            "message": "",
            "ts_ms": 1765950000000_i64,
            "currency": CURRENCY_CNY
        }))
        .unwrap();
        assert_eq!(query.client_order_id, "C20261217-001");
        assert_eq!(query.status, ORDER_STATUS_SUBMITTED);
        assert_eq!(query.filled_quantity_e8, Some(0));
        assert_eq!(query.filled_avg_price_e8, None);
        assert_eq!(query.http_status, Some(200));
        assert_eq!(query.ts_ms, Some(1_765_950_000_000));

        let cancel: CancelOrderResponse = serde_json::from_value(json!({
            "client_order_id": "C20261217-001",
            "accepted": true,
            "status": ORDER_STATUS_SUBMITTED,
            "status_text": "6111",
            "http_status": 200,
            "code": "0",
            "message": "",
            "ts_ms": 1765950000456_i64
        }))
        .unwrap();
        assert!(cancel.accepted);
        assert_eq!(cancel.status, ORDER_STATUS_SUBMITTED);
        assert_eq!(cancel.ts_ms, Some(1_765_950_000_456));
    }

    #[test]
    fn submit_order_request_serializes_exactly_like_the_contract_example() {
        let request = SubmitOrderRequest {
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
        };
        let value = serde_json::to_value(&request).unwrap();
        assert_eq!(
            value,
            json!({
                "client_order_id": "C20261217-001",
                "symbol": {"market": "MARKET_CN_SZSE", "code": "000001"},
                "side": "ORDER_SIDE_BUY",
                "price_e8": 1050000000_i64,
                "quantity_e8": 10000000000_i64,
                "order_type": "ORDER_TYPE_LIMIT",
                "attempt": 0,
                "dry_run": true,
                "parent_id": "P1",
                "child_id": "C1",
                "currency": "CURRENCY_CNY"
            })
        );
        let text = serde_json::to_string(&request).unwrap();
        assert!(!text.contains("schema_version"));
        assert!(!text.contains('.'));
    }

    #[test]
    fn limit_dry_run_constructor_defaults_and_omits_optional_ids() {
        let request = SubmitOrderRequest::limit_dry_run(
            "C2",
            FtSymbol {
                market: MARKET_CN_SSE.to_owned(),
                code: "600000".to_owned(),
            },
            ORDER_SIDE_SELL,
            1_000_000_000,
            500_000_000,
        );
        assert!(request.dry_run);
        assert_eq!(request.attempt, 0);
        assert_eq!(request.order_type, ORDER_TYPE_LIMIT);
        assert_eq!(request.currency, CURRENCY_CNY);
        assert_eq!(request.parent_id, None);
        assert_eq!(request.child_id, None);
        let value = serde_json::to_value(&request).unwrap();
        assert!(value.get("parent_id").is_none());
        assert!(value.get("child_id").is_none());
        assert_eq!(value["dry_run"], true);
        assert_eq!(value["order_type"], "ORDER_TYPE_LIMIT");
        assert_eq!(value["currency"], "CURRENCY_CNY");
    }

    #[test]
    fn submit_order_response_parses_contract_example() {
        let response: SubmitOrderResponse = serde_json::from_value(json!({
            "client_order_id": "C20261217-001",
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
        }))
        .unwrap();
        assert_eq!(response.client_order_id, "C20261217-001");
        assert!(!response.replayed);
        assert_eq!(response.result.outcome, SUBMIT_OUTCOME_UNSPECIFIED);
        assert_eq!(response.result.status, "dry_run");
        assert_eq!(response.result.http_status, 0);
        assert_eq!(response.result.retry_after_ms, None);
        assert_eq!(response.result.fill_price_e8, None);
        assert_eq!(response.ts_ms, Some(1_765_950_000_123));
    }

    #[test]
    fn cancel_request_omits_absent_fields() {
        assert_eq!(
            serde_json::to_value(CancelOrderRequest::default()).unwrap(),
            json!({})
        );
        let full = CancelOrderRequest {
            attempt: Some(0),
            reason: Some("user".to_owned()),
        };
        assert_eq!(
            serde_json::to_value(&full).unwrap(),
            json!({"attempt": 0, "reason": "user"})
        );
    }

    #[test]
    fn positions_response_parses_object_shape() {
        let response: FtPositionsResponse = serde_json::from_value(json!({
            "positions": [{
                "symbol": {"market": MARKET_CN_SSE, "code": "600000"},
                "quantity_e8": 100,
                "available_e8": 50
            }],
            "extra_known": 1
        }))
        .unwrap();
        assert_eq!(response.positions.len(), 1);
        assert_eq!(response.positions[0].average_cost_e8, None);
        assert_eq!(response.extra["extra_known"], 1);
    }
}
