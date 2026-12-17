//! R12 local loopback check for `FtClient` against `stock_broker_ft_server`'s
//! `examples/r12_loopback_server.rs`.
//!
//! The check exercises the read-only endpoints, a dry-run submit, auth error
//! mapping, and both layers of the write gate. Every HTTP request goes through
//! `FtClient`'s typed methods; no other host than loopback is contacted.
//!
//! Environment:
//! - `R12_FT_BASE_URL` (default `http://127.0.0.1:8789`)
//! - `R12_FT_TOKEN` (default `synthetic-r12-token-001`; never printed)
//!
//! Run with:
//! ```bash
//! cargo run --locked --no-default-features --features client-ft --example ft_loopback_check
//! ```

use broker_client::client::ft::{
    ACCOUNT_SOURCE_BROKER_MOCK, BROKER_FT_SIM, MARKET_CN_SSE, ORDER_SIDE_BUY,
    ORDER_STATUS_SUBMITTED, ORDER_TYPE_LIMIT, SUBMIT_OUTCOME_UNSPECIFIED,
};
use broker_client::{
    ClientConfig, Error, FtCancelOrderRequest, FtClient, FtOrderQuery, FtSymbol, SubmitOrderRequest,
};

const DEFAULT_BASE_URL: &str = "http://127.0.0.1:8789";
const DEFAULT_TOKEN: &str = "synthetic-r12-token-001";
const ACCOUNT: &str = "sim-alpha";
const CLIENT_ORDER_ID: &str = "C-R12-001";
const TS_MS: i64 = 1_765_950_000_000;

fn fail(item: &str, reason: impl AsRef<str>) -> ! {
    eprintln!("FAIL r12: {item}: {}", reason.as_ref());
    std::process::exit(1);
}

fn pass(item: &str) {
    println!("PASS r12: {item}");
}

macro_rules! ensure {
    ($item:expr, $cond:expr, $($arg:tt)*) => {
        if !$cond {
            fail($item, format!($($arg)*));
        }
    };
}

fn error_summary(err: &Error) -> String {
    match err {
        Error::Api {
            code,
            message,
            detail,
            status,
        } => format!(
            "Api {{ code: {code:?}, message: {message:?}, status: {status:?}, detail: {detail:?} }}"
        ),
        Error::Http { status, .. } => format!("Http {{ status: {status} }}"),
        Error::InvalidRequest(message) => format!("InvalidRequest({message:?})"),
        Error::Decode { source, .. } => format!("Decode {{ source: {source:?} }}"),
        Error::Transport(_) => "Transport(..)".to_owned(),
        Error::Timeout => "Timeout".to_owned(),
        Error::WebSocket(_) => "WebSocket(..)".to_owned(),
        Error::InvalidUrl(_) => "InvalidUrl(..)".to_owned(),
    }
}

fn ensure_api_error<T: std::fmt::Debug>(
    item: &str,
    result: broker_client::Result<T>,
    expected_code: &str,
    expected_status: u16,
    require_message: bool,
) {
    match result {
        Err(Error::Api {
            code,
            message,
            status,
            ..
        }) => {
            ensure!(
                item,
                code == expected_code,
                "code={code:?}, expected {expected_code:?}"
            );
            ensure!(
                item,
                status == Some(expected_status),
                "status={status:?}, expected Some({expected_status})"
            );
            if require_message {
                ensure!(item, !message.is_empty(), "message is empty");
            }
        }
        Err(other) => fail(
            item,
            format!(
                "expected Api({expected_code}, {expected_status}), got {}",
                error_summary(&other)
            ),
        ),
        Ok(value) => fail(item, format!("expected error, got Ok({value:?})")),
    }
}

fn ensure_invalid_request<T: std::fmt::Debug>(item: &str, result: broker_client::Result<T>) {
    match result {
        Err(Error::InvalidRequest(_)) => {}
        Err(other) => fail(
            item,
            format!(
                "expected InvalidRequest (client write gate), got {}",
                error_summary(&other)
            ),
        ),
        Ok(value) => fail(item, format!("expected InvalidRequest, got Ok({value:?})")),
    }
}

fn ensure_loopback(base_url: &str) {
    let parsed = match url::Url::parse(base_url) {
        Ok(parsed) => parsed,
        Err(err) => fail("config", format!("invalid R12_FT_BASE_URL: {err}")),
    };
    ensure!(
        "config",
        parsed.scheme() == "http" && parsed.host_str() == Some("127.0.0.1"),
        "R12_FT_BASE_URL must be loopback http://127.0.0.1:<port>, got scheme={:?} host={:?}",
        parsed.scheme(),
        parsed.host_str()
    );
}

#[tokio::main]
async fn main() {
    let base_url = std::env::var("R12_FT_BASE_URL").unwrap_or_else(|_| DEFAULT_BASE_URL.to_owned());
    let token = std::env::var("R12_FT_TOKEN").unwrap_or_else(|_| DEFAULT_TOKEN.to_owned());
    ensure_loopback(&base_url);

    let client = FtClient::new(ClientConfig::new(base_url.as_str()).token(token.as_str()));
    ensure!(
        "readonly_client_default",
        !client.can_write(),
        "default client must have allow_writes=false"
    );
    pass("readonly_client_default");

    // 1. health
    let health = match client.health().await {
        Ok(health) => health,
        Err(err) => fail(
            "health",
            format!("health() failed: {}", error_summary(&err)),
        ),
    };
    ensure!(
        "health",
        health.status == "ok",
        "status={:?}",
        health.status
    );
    ensure!(
        "health",
        health.service.as_deref() == Some("stock_broker_ft_server"),
        "service={:?}",
        health.service
    );
    ensure!(
        "health",
        health.version.as_deref().is_some_and(|v| !v.is_empty()),
        "version={:?}",
        health.version
    );
    ensure!(
        "health",
        health.simulation_only == Some(true),
        "simulation_only={:?}",
        health.simulation_only
    );
    ensure!(
        "health",
        health.read_only == Some(true),
        "read_only={:?}",
        health.read_only
    );
    ensure!(
        "health",
        health.trading_mode.as_deref() == Some("dry_run"),
        "trading_mode={:?}",
        health.trading_mode
    );
    ensure!(
        "health",
        health.halted == Some(false),
        "halted={:?}",
        health.halted
    );
    pass("health");

    // 2. accounts
    let accounts = match client.accounts().await {
        Ok(accounts) => accounts,
        Err(err) => fail(
            "accounts",
            format!("accounts() failed: {}", error_summary(&err)),
        ),
    };
    let Some(account) = accounts.accounts.iter().find(|a| a.account == ACCOUNT) else {
        fail(
            "accounts",
            format!("account {ACCOUNT:?} not found in accounts response"),
        );
    };
    ensure!(
        "accounts",
        account.enabled == Some(true),
        "enabled={:?}",
        account.enabled
    );
    let masked = match account.masked_account_id.as_deref() {
        Some(masked) if !masked.is_empty() => masked,
        other => fail(
            "accounts",
            format!("masked_account_id must be non-empty Some, got {other:?}"),
        ),
    };
    ensure!(
        "accounts",
        masked != "SIM_ALPHA",
        "masked_account_id must not equal the raw id"
    );
    pass("accounts");

    // 3. account_for
    let snapshot = match client.account_for(ACCOUNT).await {
        Ok(snapshot) => snapshot,
        Err(err) => fail(
            "account_for",
            format!("account_for() failed: {}", error_summary(&err)),
        ),
    };
    ensure!(
        "account_for",
        snapshot.cash_e8 == 500_000_000_000,
        "cash_e8={}",
        snapshot.cash_e8
    );
    ensure!(
        "account_for",
        snapshot.equity_e8 == Some(500_120_400_000),
        "equity_e8={:?}",
        snapshot.equity_e8
    );
    ensure!(
        "account_for",
        snapshot.as_of_date == 20261217,
        "as_of_date={}",
        snapshot.as_of_date
    );
    ensure!(
        "account_for",
        snapshot.source.as_deref() == Some(ACCOUNT_SOURCE_BROKER_MOCK),
        "source={:?}",
        snapshot.source
    );
    ensure!(
        "account_for",
        snapshot.currency.as_deref() == Some("CURRENCY_CNY"),
        "currency={:?}",
        snapshot.currency
    );
    ensure!(
        "account_for",
        snapshot.positions.len() == 1,
        "expected 1 position, got {}",
        snapshot.positions.len()
    );
    let position = &snapshot.positions[0];
    ensure!(
        "account_for",
        position.symbol.market == MARKET_CN_SSE,
        "symbol.market={:?}",
        position.symbol.market
    );
    ensure!(
        "account_for",
        position.symbol.code == "515220",
        "symbol.code={:?}",
        position.symbol.code
    );
    ensure!(
        "account_for",
        position.quantity_e8 == 10_000_000_000,
        "quantity_e8={}",
        position.quantity_e8
    );
    ensure!(
        "account_for",
        position.available_e8 == 10_000_000_000,
        "available_e8={}",
        position.available_e8
    );
    ensure!(
        "account_for",
        position.average_cost_e8 == Some(120_000_000),
        "average_cost_e8={:?}",
        position.average_cost_e8
    );
    ensure!(
        "account_for",
        position.currency.as_deref() == Some("CURRENCY_CNY"),
        "position.currency={:?}",
        position.currency
    );
    pass("account_for");

    // 4. positions_for
    let positions = match client.positions_for(ACCOUNT).await {
        Ok(positions) => positions,
        Err(err) => fail(
            "positions_for",
            format!("positions_for() failed: {}", error_summary(&err)),
        ),
    };
    ensure!(
        "positions_for",
        positions.len() == 1,
        "expected 1 position, got {}",
        positions.len()
    );
    ensure!(
        "positions_for",
        positions == snapshot.positions,
        "positions do not match account snapshot positions"
    );
    pass("positions_for");

    // 5. list_orders
    let orders = match client.list_orders(&FtOrderQuery::new(ACCOUNT)).await {
        Ok(orders) => orders,
        Err(err) => fail(
            "list_orders",
            format!("list_orders() failed: {}", error_summary(&err)),
        ),
    };
    ensure!(
        "list_orders",
        orders.len() == 1,
        "expected 1 order, got {}",
        orders.len()
    );
    let order = &orders[0];
    ensure!(
        "list_orders",
        order.client_order_id == CLIENT_ORDER_ID,
        "client_order_id={:?}",
        order.client_order_id
    );
    ensure!(
        "list_orders",
        order.status == ORDER_STATUS_SUBMITTED,
        "status={:?}",
        order.status
    );
    ensure!(
        "list_orders",
        order.filled_quantity_e8 == 0,
        "filled_quantity_e8={}",
        order.filled_quantity_e8
    );
    ensure!(
        "list_orders",
        order.source.as_deref() == Some(BROKER_FT_SIM),
        "source={:?}",
        order.source
    );
    ensure!("list_orders", order.ts_ms == TS_MS, "ts_ms={}", order.ts_ms);
    ensure!(
        "list_orders",
        order.currency.as_deref() == Some("CURRENCY_CNY"),
        "currency={:?}",
        order.currency
    );
    pass("list_orders");

    // 6. get_order
    let queried = match client.get_order(ACCOUNT, CLIENT_ORDER_ID).await {
        Ok(queried) => queried,
        Err(err) => fail(
            "get_order",
            format!("get_order() failed: {}", error_summary(&err)),
        ),
    };
    ensure!(
        "get_order",
        queried.client_order_id == CLIENT_ORDER_ID,
        "client_order_id={:?}",
        queried.client_order_id
    );
    ensure!(
        "get_order",
        queried.status == ORDER_STATUS_SUBMITTED,
        "status={:?}",
        queried.status
    );
    ensure!(
        "get_order",
        queried.status_text.as_deref() == Some("6109"),
        "status_text={:?}",
        queried.status_text
    );
    ensure!(
        "get_order",
        queried.filled_quantity_e8 == Some(0),
        "filled_quantity_e8={:?}",
        queried.filled_quantity_e8
    );
    ensure!(
        "get_order",
        queried.filled_avg_price_e8.is_none(),
        "filled_avg_price_e8={:?}",
        queried.filled_avg_price_e8
    );
    ensure!(
        "get_order",
        queried.order_no.as_deref() == Some("R12-ORDER-001"),
        "order_no={:?}",
        queried.order_no
    );
    ensure!(
        "get_order",
        queried.http_status == Some(200),
        "http_status={:?}",
        queried.http_status
    );
    ensure!(
        "get_order",
        queried.code.as_deref() == Some("0"),
        "code={:?}",
        queried.code
    );
    ensure!(
        "get_order",
        queried.ts_ms == Some(TS_MS),
        "ts_ms={:?}",
        queried.ts_ms
    );
    ensure!(
        "get_order",
        queried.currency.as_deref() == Some("CURRENCY_CNY"),
        "currency={:?}",
        queried.currency
    );
    pass("get_order");

    // 7. submit_order dry-run
    let request = SubmitOrderRequest::limit_dry_run(
        CLIENT_ORDER_ID,
        FtSymbol {
            market: MARKET_CN_SSE.to_owned(),
            code: "515220".to_owned(),
        },
        ORDER_SIDE_BUY,
        120_400_000,
        10_000_000_000,
    );
    ensure!(
        "submit_dry_run",
        request.dry_run,
        "limit_dry_run must default dry_run=true"
    );
    ensure!(
        "submit_dry_run",
        request.order_type == ORDER_TYPE_LIMIT,
        "order_type={:?}",
        request.order_type
    );
    ensure!(
        "submit_dry_run",
        request.currency == "CURRENCY_CNY",
        "currency={:?}",
        request.currency
    );
    ensure!(
        "submit_dry_run",
        request.attempt == 0,
        "attempt={}",
        request.attempt
    );
    let submitted = match client.submit_order(Some(ACCOUNT), &request).await {
        Ok(submitted) => submitted,
        Err(err) => fail(
            "submit_dry_run",
            format!("submit_order(dry_run=true) failed: {}", error_summary(&err)),
        ),
    };
    ensure!(
        "submit_dry_run",
        submitted.client_order_id == CLIENT_ORDER_ID,
        "client_order_id={:?}",
        submitted.client_order_id
    );
    ensure!(
        "submit_dry_run",
        !submitted.replayed,
        "replayed={}",
        submitted.replayed
    );
    let result = &submitted.result;
    ensure!(
        "submit_dry_run",
        result.outcome == SUBMIT_OUTCOME_UNSPECIFIED,
        "outcome={:?}",
        result.outcome
    );
    ensure!(
        "submit_dry_run",
        result.status == "dry_run",
        "status={:?}",
        result.status
    );
    ensure!(
        "submit_dry_run",
        result.reason == "dry_run",
        "reason={:?}",
        result.reason
    );
    ensure!(
        "submit_dry_run",
        result.code == "0",
        "code={:?}",
        result.code
    );
    ensure!(
        "submit_dry_run",
        result.http_status == 0,
        "http_status={}",
        result.http_status
    );
    ensure!(
        "submit_dry_run",
        !result.retryable,
        "retryable={}",
        result.retryable
    );
    ensure!(
        "submit_dry_run",
        result.currency.as_deref() == Some("CURRENCY_CNY"),
        "result.currency={:?}",
        result.currency
    );
    ensure!(
        "submit_dry_run",
        result.message == "dry_run validated",
        "message={:?}",
        result.message
    );
    ensure!(
        "submit_dry_run",
        submitted.ts_ms.is_some(),
        "ts_ms must be Some"
    );
    pass("submit_dry_run");

    // 8. auth error mapping (wrong token, then no token)
    let wrong_token_client =
        FtClient::new(ClientConfig::new(base_url.as_str()).token("wrong-r12-token"));
    ensure_api_error(
        "auth_wrong_token",
        wrong_token_client.health().await,
        "auth_error",
        401,
        true,
    );
    pass("auth_wrong_token");

    let no_token_client = FtClient::new(ClientConfig::new(base_url.as_str()));
    ensure_api_error(
        "auth_missing_token",
        no_token_client.health().await,
        "auth_error",
        401,
        true,
    );
    pass("auth_missing_token");

    // 9. default read-only client write gate (zero HTTP)
    let mut write_request = request.clone();
    write_request.dry_run = false;
    ensure_invalid_request(
        "readonly_gate_submit",
        client.submit_order(Some(ACCOUNT), &write_request).await,
    );
    pass("readonly_gate_submit");

    ensure_invalid_request(
        "readonly_gate_cancel",
        client
            .cancel_order(
                Some(ACCOUNT),
                CLIENT_ORDER_ID,
                &FtCancelOrderRequest::default(),
            )
            .await,
    );
    pass("readonly_gate_cancel");

    // 10. server write gate with allow_writes=true
    let writer = FtClient::new(ClientConfig::new(base_url.as_str()).token(token.as_str()))
        .with_allow_writes(true);
    ensure!(
        "writer_client",
        writer.can_write(),
        "with_allow_writes(true) must set can_write()=true"
    );
    pass("writer_client");

    ensure_api_error(
        "writer_gate_submit",
        writer.submit_order(Some(ACCOUNT), &write_request).await,
        "write_not_approved",
        403,
        false,
    );
    pass("writer_gate_submit");

    ensure_api_error(
        "writer_gate_cancel",
        writer
            .cancel_order(
                Some(ACCOUNT),
                CLIENT_ORDER_ID,
                &FtCancelOrderRequest::default(),
            )
            .await,
        "write_not_approved",
        403,
        false,
    );
    pass("writer_gate_cancel");

    println!("PASS r12: summary: all checks passed");
}
