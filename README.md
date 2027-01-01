# broker_client

> last_verified: 2027-01-01（代码基线 `9f31c1a`（M21 merge；其后仅 docs-only 提交，HEAD 以 `git log -1` 为准）；校验：`git log -1` + `PLAN.md` 状态；0.5.0 已于 2026-12-31 发布，M1–M14/M16–M25 已验收/已提交（24/25；M22–M25 docs-only 已收口，最新收口 M25（`9336e1c`）；M15 已解阻转 todo_ready（a_server M20 收口 `48ff7ff`，TDD 待起），其余仅 M15 未提交；mpt status 24/25））
> 文档索引真源：[`docs/index.md`](docs/index.md)（事实优先级：代码/git/线上实测 > 文档）

[![CI](https://github.com/Ye-Yu-Mo/broker_client/actions/workflows/ci.yml/badge.svg)](https://github.com/Ye-Yu-Mo/broker_client/actions/workflows/ci.yml)

默认支持以下两个交易服务的 Rust 异步客户端库（另提供可选 `client-ft` feature 的非凸仿真盘客户端 `FtClient`）：

- **A 股 server**（`AClient`）— [stock_broker_a_server](https://github.com/Ye-Yu-Mo/stock_broker_a_server)：同花顺 macOS 自动化交易服务
- **台股 server**（`TwClient`）— [stock-broker-tw-server](https://github.com/Ye-Yu-Mo/stock-broker-tw-server)：台股交易服务
- **非凸仿真盘**（`FtClient`，feature `client-ft`，默认关闭）— `stock_broker_ft_server`：见下文「FtClient」。

库提供统一的异步 HTTP 基础、类型化模型、WebSocket 事件流、自动重连、缓存降级元数据，以及安全的写操作默认行为。

## 功能特性

| Feature | 默认 | 说明 |
|---|---|---|
| `client-a` | 是 | A 股 server 客户端（`AClient`） |
| `client-tw` | 是 | 台股 server 客户端（`TwClient`） |
| `client-ft` | 否 | 非凸仿真盘客户端 `FtClient`（loopback/仿真盘；默认只读） |
| `ws` | 否 | WebSocket 事件流与自动重连支持 |

```bash
cargo build --no-default-features          # 只编译公共核心
cargo build --features client-tw           # 只编译台股客户端
cargo build --features client-a            # 只编译 A 股客户端
cargo build --features client-a,client-tw  # 同时编译两个客户端（默认）
cargo build --all-features                 # 全部客户端及可用的 WebSocket 功能
```

## 支持的 server

| Client | Server | 默认地址 |
|---|---|---|
| `AClient` | [A 股 / 同花顺 server](https://github.com/Ye-Yu-Mo/stock_broker_a_server) | `http://127.0.0.1:8787` |
| `TwClient` | [stock-broker-tw-server](https://github.com/Ye-Yu-Mo/stock-broker-tw-server) | `http://127.0.0.1:8000` |
| `FtClient` | `stock_broker_ft_server`（已登记部署于 leaf `127.0.0.1:8789`（`ft-broker-http.service`，dry-run；infra inventory 2026-12-29 只读 active）） | `http://127.0.0.1:8789`（仅 loopback） |

A 股与台股客户端都支持 `Authorization: Bearer <token>` 和 `X-Auth-Token: <token>`。
默认使用 `Bearer`；A 股 server 同时接受 `X-Auth-Token`。

A 股客户端额外支持：

- 持仓 `today_qty` / `yesterday_qty`（今仓 / 昨仓）
- `notify_test()`：发送飞书测试报警，对应 `POST /v1/notify/test`

## FtClient（非凸仿真盘，`client-ft`）

启用 `client-ft` 后，使用 `ClientConfig::ft_default().token(token)` 配置 Bearer token。
客户端默认只读（`allow_writes=false`），允许模拟校验，拒绝实际提交与撤单。
依赖的 `stock_broker_ft_server` M8/M13 HTTP 服务端已登记部署于 leaf `127.0.0.1:8789`（`ft-broker-http.service`，
dry-run；infra inventory 2026-12-29 只读 active；仅 loopback）；`broker_client` 0.5.0 已于 2026-12-31 发布
（crates.io 0.5.0 / tag `v0.5.0` → `38ee702`；内容含 M5–M14）；本地用 wiremock 与 R12 本地 loopback 示例联调
（需先起对端 `r12_loopback_server`，见 [docs/r12-loopback.md](docs/r12-loopback.md)）：

```bash
cargo run --locked --no-default-features --features client-ft --example ft_loopback_check
```

按 `route_key` 路由提交（不发送 `account`；空/空白键与只读写门在发送 HTTP 前拒绝）：

```rust,no_run
use broker_client::{ClientConfig, FtClient, SubmitOrderRequest, SubmitOrderResponse};

async fn submit_routed(
    token: String,
    route_key: &str,
    mut order: SubmitOrderRequest,
) -> broker_client::Result<SubmitOrderResponse> {
    let client = FtClient::new(ClientConfig::ft_default().token(token));
    // dry_run=true 默认只读客户端即可调用；真实写入需 .with_allow_writes(true)。
    order.dry_run = true;
    client.submit_order_routed(route_key, &order).await
}
```

参见 [FtClient API 与模拟校验示例](docs/ft-client-api.md)。

## 统一抽象 `BrokerClient`

`AClient` 和 `TwClient` 都实现了同一个 [`BrokerClient`] trait。通过
`Box<dyn BrokerClient>`，调用方可以用同一份代码操作两个 server：

```rust,no_run
use broker_client::{AClient, BrokerClient, CancelOrderRequest, ClientConfig, OrderRequest, TwClient};

async fn unified_flow(client: &dyn BrokerClient, order: OrderRequest) {
    let _ = client.health().await;
    let _ = client.account().await;
    let _ = client.positions().await;
    let _ = client.submit_order(&order).await;
    let _ = client.get_order(&order.client_order_id).await;
    let _ = client.cancel_order(&CancelOrderRequest::new(order.client_order_id.clone())).await;
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let tw: Box<dyn BrokerClient> = Box::new(TwClient::new(ClientConfig::tw_default()));
    let a: Box<dyn BrokerClient> = Box::new(AClient::new(ClientConfig::a_default()));

    unified_flow(tw.as_ref(), OrderRequest::new(
        "tw-1", "S98875005091", "2330", "B", 500.0, 1, "ROD", "LIMIT",
    )).await;

    unified_flow(a.as_ref(), OrderRequest::a_new(
        "a-1", "512100", "buy", 3.305, 100, true,
    )).await;

    Ok(())
}
```

完整示例见 [`examples/unified_flow.rs`](examples/unified_flow.rs)。

### 统一类型映射

| 旧类型 | 统一类型 | 说明 |
|---|---|---|
| A `OrderRequest` / TW `OrderRequest` | `types::OrderRequest` | `client_order_id`、`symbol`/`stk_code`、`side`、`price`、`quantity` 为公共字段；A 的 `dry_run`、TW 的 `account`/`time_in_force`/`price_flag` 等以 `Option` 保留 |
| TW `OrderStatus` | `types::OrderStatus` | 同时兼容 A `Order` 的 `name`、`message`、`created_at` 等字段 |
| A `Position` / TW `Position` | `types::Position` | A 的 `today_qty` / `yesterday_qty`、TW 的 `stock_name` / `market_type` 都保留 |
| A `AccountFunds` / TW `Balance` | `types::Account` | `total_asset`、`available`、`total_balance`、`withdrawable` 等均可用 |
| A `AEvent` / TW `TwEvent` | `types::BrokerEvent` | 统一事件枚举，未知事件保留原始 `type`、`data`、`timestamp_ms` |

旧的 `AClient` / `TwClient` 专用**方法**继续保留，现有 HTTP/WS 方法调用语义不变。

⚠️ **0.4.0 有明确的源码级 breaking change**：`a::Order`、统一 `OrderRequest`、统一 `OrderStatus` 增加了公开字段，旧的无 `..` struct literal 需要补字段或改用构造器；`AEvent` / `BrokerEvent` 增加了事件变体，穷举 `match` 需要补 `MockAccountChanged` / `WsLagged`，或增加 wildcard 分支。`derive(Default)` 不能让旧的 field-complete struct literal 恢复编译。详见 [`CHANGELOG.md`](CHANGELOG.md)。

## 快速开始

```rust,no_run
use broker_client::{AClient, TwClient};

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    // 默认地址对应文档中的测试 server。
    let tw = TwClient::default();   // http://127.0.0.1:8000
    let a = AClient::default();     // http://127.0.0.1:8787

    println!("TW health: {:?}", tw.health_info().await);
    println!("A  health: {:?}", a.health_info().await);

    // A 股只读接口可能返回缓存降级响应，可以通过 from_cache 判断。
    if let Ok(account) = a.account().await {
        println!(
            "A account from_cache={}, cached_at={:?}",
            account.from_cache, account.cached_at
        );
    }

    // A 股 dry-run 下单：只填写表单并回读校验，不会点击确认。
    let request = broker_client::AOrderRequest::new(
        "demo-order-1",
        "512100",
        "buy",
        3.305,
        100,
        true,
    );
    if let Ok(order) = a.submit_order(&request).await {
        println!("A dry-run order: {:?}", order.status);
    }
    Ok(())
}
```

运行完整示例（server 不可用时只打印错误，不会 panic）：

```bash
cargo run --example quickstart
cargo run --all-features --example quickstart   # 同时尝试 WebSocket 事件
```

## 配置

```rust,no_run
use std::time::Duration;
use broker_client::{AClient, AuthMethod, ClientConfig};

let config = ClientConfig::new("http://127.0.0.1:8787")
    .token("your-token")
    .auth_method(AuthMethod::Bearer) // 或 AuthMethod::XAuthToken
    .timeout(Duration::from_secs(5))
    .retry(1)
    .ws_base_url("wss://127.0.0.1:9000/") // 可选，默认从 base_url 推导
    .user_agent("my-trader/1.0")
    .default_header("X-Environment", "UAT");

let client = AClient::new(config);
```

`ws_max_reconnect_attempts = 0` 表示事件流无限重连。
默认值为 `5` 次有限重连。

## A 股 mock 配置

`mock=true` 的订单只在服务端的模拟账户里撮合，**不提交真实委托**；它读取同花顺
界面的买一/卖一判断此刻能否成交，成交价取委托价。`mock` 与 `dry_run` 互斥：

```rust,no_run
use broker_client::{AClient, AOrderRequest, ClientConfig, InitMockAccountRequest};

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    // base_url 指向 A server；token 与 server 的 `server.token` 一致。
    let client = AClient::new(
        ClientConfig::new("http://127.0.0.1:8787")
            .token("test-token"),
    );

    // 账户名限制 [A-Za-z0-9_-]{1,32}；已存在时必须 reset=true 才会覆盖。
    client.init_mock_account(&InitMockAccountRequest {
        account: "factor_maker".to_owned(),
        cash: 100_000.0,
        reset: true,
        ..Default::default()
    }).await?;

    // account 决定这笔 mock 单结算到哪个模拟账户。
    let order = client.submit_order(
        &AOrderRequest::mock("c1", "512100", "buy", 3.305, 100)
            .with_account("factor_maker"),
    ).await?;
    println!("mock order: {:?}", order.status);
    Ok(())
}
```

- `base_url` 选择 server；`token` 写入 `Authorization: Bearer`；`account` 只影响模拟账户归属。
- `mock=false`（或不设置）时请求体与旧版逐字节一致：`mock` 字段不发送，`dry_run` 仍按原契约传递。
- `dry_run=true` 只填表单不点确认，与 `mock` 同时为 `true` 会被客户端提前拒绝（`Error::InvalidRequest`）。
- 模拟账户未初始化时 `mock` 下单返回 `400`，映射为 `Error::Api`（`message` 为服务端原文）。

### 仅 mock 写门、幂等查询与只读账户视图（M8，随 0.5.0 发布）

`AClient::with_mock_only(true)` 让客户端只允许模拟盘写：非 mock 下单与所有撤单/改单直接在本地
返回 `Error::InvalidRequest`（零 HTTP）。`submit_mock_order(account, &request)` 负责参数校验并强制
`mock=true` / `dry_run=false`；`find_order(id)` 只有 404 返回 `Ok(None)`（其它错误透传，避免把
不确定当不存在）；`list_orders_query(&ListOrdersQuery{..})` 查询**本地订单记录**（绝不发送
`type=order|trade`，那是同花顺实盘面板）。console 可用只读脱敏视图：

```rust,no_run
use broker_client::{AClient, AOrderRequest, BrokerAAccountKind, ClientConfig, ListOrdersQuery};

async fn demo() -> Result<(), broker_client::Error> {
    let client = AClient::new(ClientConfig::new("http://127.0.0.1:8787")).with_mock_only(true);

    let order = client
        .submit_mock_order(Some("dca"), &AOrderRequest::new("dca-1", "512690", "buy", 1.234, 200, false))
        .await?;
    println!("terminal={}", order.is_terminal());

    // 幂等/对账：仅 404 → None；缺省过滤会发送 start=0 读取全部本地记录。
    let _existing = client.find_order("dca-1").await?;
    let _records = client
        .list_orders_query(&ListOrdersQuery { status: Some("Filled".into()), ..Default::default() })
        .await?;

    // 只读脱敏视图：live 掩码末 4 位，mock 注入 label 且 equity 缺价不编造。
    let live = client.live_account_view().await?;
    assert_eq!(live.kind, BrokerAAccountKind::Live);
    let mock = client.mock_account_view(Some("dca")).await?;
    assert_eq!(mock.kind, BrokerAAccountKind::Mock);
    assert_eq!(mock.equity, None);
    Ok(())
}
```

`broker_client` 0.5.0 已于 2026-12-31 发布（crates.io 0.5.0 / tag `v0.5.0` → `38ee702`）；内容含
M5–M14（`client-ft` / `FtClient`、routed 提交、broker-a 模拟盘与只读账户视图、A 股 typed 状态映射、live 写门禁、
DCA 驻留 mock、A 股 live typed 后续）。详见 [docs/release-0.5.0.md](docs/release-0.5.0.md)（含「发布结果（2026-12-31）」）与
[docs/a-client-api.md](docs/a-client-api.md) 的「broker-a 模拟盘执行」「只读账户视图」章节。

## WebSocket 事件

启用 `ws` feature 后，两个客户端都提供：

- `connect_ws()` — 单条 WebSocket 连接
- `event_stream()` — 自动重连的事件流

A 股事件会保留 server 返回的原始 `data` 和 `timestamp_ms`；未知事件会以
`AEvent::Unknown` 透传。台股事件会解析为 `TwEvent`，未知类型同样保留。

```rust,no_run
# #[cfg(feature = "ws")]
# {
use broker_client::AClient;
use futures_util::StreamExt;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let a = AClient::default();
    let mut events = a.event_stream().await?;
    if let Some(event) = events.next().await {
        println!("A event: {event:?}");
    }
    Ok(())
}
# }
```

## 缓存降级元数据

A 股 server 可能在只读接口响应中标记 `from_cache: true` 和 `cached_at`。
客户端会通过 `Cached<T>` 保留这些标记，涉及的接口包括：

- `account()`
- `positions()`
- `pnl()`
- `transactions()`
- `list_orders()` / `list_trades()` / `orders_by_status()`
- `get_order()`

## 写操作安全

写操作（`submit_order`、`cancel_order`、`replace_order`、
`submit_stock_order`、`panic`、`resume` 等）**默认不会自动重试**，
避免重复下单、撤单或改单。

A 股 `replace_order` 不会隐式实现“先撤单再重新下单”；如果需要这种流程，
由调用方显式实现。

## 错误处理

所有方法返回 `broker_client::Result<T>`。`Error` 枚举会保留传输错误、
HTTP status/body、服务端 API code/message/detail 和 JSON 解析错误。

```rust,ignore
use broker_client::Error;

match client.health().await {
    Ok(_) => {}
    Err(Error::Timeout) => eprintln!("请求超时"),
    Err(Error::Api { code, message, .. }) => eprintln!("{code}: {message}"),
    Err(Error::InvalidRequest(message)) => eprintln!("请求参数错误: {message}"),
    Err(err) => eprintln!("{err}"),
}
```

## 项目结构

```text
src/
├── auth.rs            # Bearer / X-Auth-Token 辅助
├── config.rs          # 共享 ClientConfig 和 URL 工具
├── error.rs           # 统一 Error / Result
├── http.rs            # 共享异步 HTTP 客户端
├── lib.rs             # crate 入口与重导出
├── response.rs        # TW / A 股响应 envelope 解析
├── types.rs           # 统一类型与 BrokerEvent
└── client/
    ├── mod.rs
    ├── broker.rs      # 统一 BrokerClient trait
    ├── a/             # A 股 server 客户端
    │   ├── mod.rs
    │   ├── types.rs
    │   └── ws.rs
    ├── tw.rs          # 台股 server 客户端入口
    ├── tw/            # 台股类型与事件流
    │   ├── types.rs
    │   └── ws.rs
    └── ft/            # 非凸仿真盘客户端（client-ft）
        ├── mod.rs
        └── types.rs
```

## 开发

```bash
cargo fmt --all -- --check
cargo clippy --locked --all-targets --all-features -- -D warnings
cargo test --locked --all-features
cargo doc --no-deps --all-features
```

## 文档

- [`docs/index.md`](docs/index.md) — 文档真源索引（主题 → 权威文档；本仓文档入口）
- `docs/a-client-api.md` — A 股 server API 文档
- `docs/tw-client-api.md` — 台股 server API 文档
- `docs/ft-client-api.md` — FtClient API 与模拟校验示例
- `docs/release-0.5.0.md` — 0.5.0 发布 runbook 与发布结果
- `CHANGELOG.md` — 变更记录

## License

MIT
