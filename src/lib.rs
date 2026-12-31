//! Broker client library for the TW and A-share stock servers.
//!
//! This crate provides a shared async HTTP foundation (`ClientConfig`,
//! `HttpClient`, `Error`) plus feature-gated server clients:
//!
//! - `TwClient` under the `client-tw` feature (default).
//! - `AClient` under the `client-a` feature (default).
//! - `FtClient` under the `client-ft` feature (non-default; FT simulated server).
//! - WebSocket dependencies/APIs under the `ws` feature.

pub mod auth;
pub mod client;
pub mod config;
pub mod error;
pub mod http;
pub mod response;
pub mod types;

#[cfg(feature = "client-tw")]
pub use client::TwClient;

#[cfg(feature = "client-tw")]
pub use client::tw::{
    ApCode, Balance, ClassifyPrice, Health, Kline, LoginInfo, LoginList, LoginRequest,
    LoginResponse, OrderAction, OrderRecord, OrderTradeReport, PnlRealized, PnlReversal,
    PnlUnrealized, QuoteSnapshot, QuoteSubscription, QuoteType, RealReport, RealReportMerge,
    RecoveryItem, RecoveryResolveRequest, SessionStatus, Settlement, StockInfo, SubscribedSource,
    Tick, TwEvent, TwLiveGateState, TwReadiness, TwReadinessReason, TwSubaccount, TwSubaccountList,
    TwSubaccountReadiness,
};

#[cfg(feature = "client-tw")]
pub use client::tw::{
    MockAccount as TwMockAccount, MockAccountInitRequest as TwMockAccountInitRequest,
    MockPositionInit as TwMockPositionInit,
};

#[cfg(feature = "client-a")]
pub use client::AClient;

#[cfg(feature = "client-a")]
pub use client::a::{
    AEvent, AccountFunds, BrokerAAccountKind, BrokerAAccountView, BrokerAMockAccountSummary,
    Cached, CancelRequest, DEFAULT_RECONCILE_MAX_SNAPSHOT_AGE_MS, InitMockAccountRequest,
    ListOrdersQuery, LiveGateStatus, MockPosition, NotifyTestResponse, Order, OrderFill,
    OrderStatusSemantic, PanicRequest, Pnl, PositionView, ReconcileDiff, ReconcileDiffKind,
    ReconcileEvidence, ReconcileReport, RecoveryCandidate, RefreshResponse, ReplaceRequest,
    SyncEvidence, Trade, Transaction,
};

#[cfg(feature = "client-a")]
pub use client::a::Health as AHealth;
#[cfg(feature = "client-a")]
pub use client::a::MockAccount as AMockAccount;
#[cfg(feature = "client-a")]
pub use client::a::OrderRequest as AOrderRequest;
#[cfg(feature = "client-a")]
pub use client::a::Position as APosition;

#[cfg(feature = "client-ft")]
pub use client::FtClient;

#[cfg(feature = "client-ft")]
pub use client::ft::{
    AccountSnapshot as FtAccountSnapshot, CancelOrderRequest as FtCancelOrderRequest,
    CancelOrderResponse, Fees, FtAccountsResponse, FtErrorDetail, FtHealth, FtOrderQuery, FtSymbol,
    OrderUpdate as FtOrderUpdate, PositionSnapshot as FtPositionSnapshot, QueryOrderResponse,
    SubmitOrderRequest, SubmitOrderResponse, SubmitResult,
};

pub use auth::AuthMethod;
pub use client::BrokerClient;
pub use config::ClientConfig;
pub use error::{Error, Result};
pub use types::{
    Account, BrokerEvent, CancelOrderRequest, MockAccount, MockAccountInitRequest,
    MockPositionInit, OrderRequest, OrderStatus, Position,
};
