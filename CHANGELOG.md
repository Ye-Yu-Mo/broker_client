# Changelog

变更记录

格式基于 [Keep a Changelog](https://keepachangelog.com/zh-CN/1.0.0/)

版本号遵循 [语义化版本](https://semver.org/lang/zh-CN/)

---

## 版本号说明

- **主版本号（Major）**：不兼容的 API 变更或架构重构
- **次版本号（Minor）**：向后兼容的功能新增（新模块、新页面、新接口）
- **修订号（Patch）**：向后兼容的问题修正、小优化、文档更新

---

## [0.5.0] - 2026-12-22

### Added

- 新 feature `client-ft`（默认关闭，默认构建不含）：`ClientConfig::ft_default()`、`FtClient`（`health` / `accounts` / `account_for` / `positions_for` / `list_orders` / `get_order` / `submit_order` / `cancel_order`；默认只读 `allow_writes=false`，`with_allow_writes(bool)` 显式打开写入，`with_default_account`；实现 `BrokerClient` 兼容层）；测试 `tests/ft_client.rs`、示例 `examples/ft_loopback_check.rs`（R12 本地 loopback，见 `docs/r12-loopback.md`）
- A 客户端 `AClient::with_mock_only(bool)`（builder，默认 `false`；`is_mock_only()`）：开启后 `submit_order` 拒绝非 `mock=true` 请求、`cancel_order` / `replace_order` 一律 fail-closed 返回 `Error::InvalidRequest`，**零 HTTP**；默认关闭时既有写接口行为与请求体逐字节不变
- `AClient::submit_mock_order(account, &OrderRequest)`：校验 `client_order_id`/`symbol` 非空、`price`/`quantity` 有效、`dry_run != true`、`account` 字符集 `[A-Za-z0-9_-]{1,32}`，强制 `mock=true`/`dry_run=false` 并设置 `account` 后 POST `/v1/orders`
- `AClient::find_order(client_order_id) -> Result<Option<Order>>`：仅 404（`Error::Api` 或 `Error::Http`）→ `Ok(None)`，业务/传输错误透传
- `ListOrdersQuery { status, start_ms, end_ms }` + `AClient::list_orders_query`：查询本地订单记录（`GET /v1/orders` 仅带 `status`/`start`/`end`，绝不发送 `type=order|trade`；全缺省发送 `start=0`）
- `Order::{is_mock,is_terminal,was_accepted}` 幂等/终态辅助（`Filled` 线值仍为 Working，`Confirmed` 才是已成）
- 只读脱敏账户视图：`BrokerAAccountKind`（serde `"live"`/`"mock"`）、`BrokerAAccountView`、`PositionView`；`AClient::live_account_view()`（account+positions+health，账号末 4 位掩码，health 失败降级 `None`，account/positions 失败 fail-closed）、`AClient::mock_account_view(label)`（注入 label，equity 缺价不编造，非法 label 零 HTTP，404 透传）
- `AClient::list_mock_accounts()` + `BrokerAMockAccountSummary`：解析 `GET /v1/mock/accounts`（server M15 T2，未上线仅 wiremock）按 `account` 排序，未知字段留在 `extra`
- 测试：`tests/a_mock_readonly.rs`（wiremock）覆盖 mock-only 写门零 HTTP、`submit_mock_order` 校验与请求体、`find_order` 404/500/传输错误、`list_orders_query` 查询串、`Order` 辅助、live/mock 账户视图与掩码、默认客户端写请求体逐字节回归
- 文档：`docs/a-client-api.md` 增加 broker-a 模拟盘执行（D165 重试/幂等契约：提交前未受理失败 5min 后幂等重试 1 次、已受理不重发、跨日不补、mock 成交后不可撤单、server 同键回放含 `Failed`/跨账户 400）与只读账户视图章节；`README.md` 示例
- `FtClient::submit_order_routed(route_key, &SubmitOrderRequest)`：`POST /v1/orders?route_key=<percent-encoded trimmed route_key>`，按 `route_key` 路由到唯一虚拟子账户，不发送 `account`（即使配置了默认账户）；空/空白 `route_key` 与只读写门下 `dry_run=false` 均在发送 HTTP 前返回 `Error::InvalidRequest`（零 HTTP），`dry_run=true` 始终允许，真实写入需 `with_allow_writes(true)`；响应解析 `replayed: true` 幂等回放并保留 `result`/`extra` 未知字段；`422 route_error` / `limit_exceeded`、`409 idempotency_conflict`、`403 write_not_approved` 映射为 `Error::Api`，非 JSON 非 2xx 保留 `Error::Http`；既有 `submit_order(account, ..)`、`cancel_order` 签名、行为与请求字节不变
- 测试：`tests/ft_route_key.rs`（wiremock）覆盖 `submit_order_routed` 路径/查询串/请求体、空 `route_key` 与写门零 HTTP、`dry_run=true` 默认客户端可调、`with_allow_writes(true)` 真实提交、`replayed:true` 解析、上述错误映射，以及既有 account 提交请求体逐字节回归
- A 股 `Filled`/`Confirmed` typed 状态统一映射（M10，`119cd1ca` / merge `e361b455`）：`a::Order.is_final: Option<bool>`（显式字段优先，旧响应缺省 `None` 走既有 fallback）、mock `Filled`=成交终态、`Order::is_final()`、统一 `OrderStatus.is_final`；测试 `tests/m13_3_order_status.rs`；文档 `docs/m13-3-a-order-status-mapping.md`
- `FtClient` typed 撤改/部分成交/查询（M11，`00002c16` / merge `7ded5b33`）：`FtOrderState`、`OrderUpdate` / `QueryOrderResponse` helpers、`ReplaceOrderRequest` / `ReplaceOrderResponse`、`replace_order` / `replace_order_routed` / `cancel_order_routed`；写门与幂等 fail-closed；测试 `tests/ft_lifecycle.rs`
- A/TW live 写门禁默认关（M12，`fd24729f` / merge `9f1fc7b8`）：`with_live_writes` 默认 `false`、`with_live_approval`、`live_write_gate_open`（未显式开启 live gate 的 live 写请求零 HTTP 拒绝；mock/dry-run/mock 账户例外），A/TW 部分成交/余量/增量 helper，`ErrorClass` + `Error::{class,is_retryable,is_ambiguous,is_definite}`；测试 `tests/live_readiness.rs`；文档 `docs/12-28-live-critical-path.md`
- A 股 DCA 驻留 mock 客户端（M13，`d76c169c` / merge `dadef091`）：`AClient::submit_resting_mock_order` / `get_resting_mock_order` / `match_resting_mock_orders`、`RestingMockOrder` / `RestingMockFill`、mock-only 零 HTTP 门禁；测试 `tests/a_mock_resting.rs`
- A 股 live typed 后续（M14，`ebdaae6b`）：`AClient::sync_order`（回执 fail-closed）、`AClient::reconcile(day)`、`ReconcileReport` / `ReconcileDiff` / `ReconcileDiffKind`、`LiveGateStatus` + `a::Health.live_gate`、`OrderStatusSemantic` + `Order::status_semantic_kind`、`OrderFill` 别名；测试 `tests/live_followup.rs`（33 tests）

### Changed

- 版本号升至 `0.5.0`（`Cargo.toml` / `Cargo.lock`，仅 `broker_client` 本包版本；不新增依赖）
- 文档：`docs/ft-client-api.md` 方法路由表新增 `submit_order_routed`，错误处理表补充 `replayed` 幂等回放语义与 `route_error`/`limit_exceeded`/409/403 说明；`README.md` 增加 routed 提交简短示例
- 发布准备（本地完成，未打 tag / 未 push / 未 `cargo publish`）：`cargo test --locked --all-features`、`cargo test --locked`、clippy、fmt、`cargo package --list --allow-dirty`、`cargo publish --dry-run --locked --allow-dirty` 检查通过
- 文档收口（M18）：`CHANGELOG.md` 补 M10–M14 条目；`README.md` 按 `infra/inventory/services.yaml`（2026-12-29 只读）更新 `stock_broker_ft_server` 部署状态（leaf `127.0.0.1:8789`，`ft-broker-http.service`，dry-run；仅 loopback），并将 0.5.0 状态改为发布已获用户批准（item 121）、tag/push/`cargo publish` 由用户本人执行（尚未执行）

---

## [0.4.2] - 2026-12-16

### Added

- A 客户端补齐只读覆盖（非破坏增量）：新增 `AClient::health_live()` / `HealthLive`（`GET /v1/health/live`）；`a::Health` 与统一 `Health` 类型化 M12 分层诊断（`reason`/`reasons`/`retryable`/`recommended_action`/`screen_locked`/`probe`/`last_refresh_error`/`market_feed` 等）；`Transaction` 按 server 真实 JSON 对齐（`operation` alias 到 `transaction_type`，新增 `date`/`time`/`name`/`quantity`/`price`）；`a::Order` 与统一 `OrderStatus` 类型化 `failure` 及撤改单生命周期字段（旧 `transaction_id`/`remark`/`created_at` 保留但恒 `None`）
- A 股 `Order` 新增类型化 `account` 字段，对应 A server 0.4.2 的 `OrderRecord.account`（这笔 mock 单落在哪个模拟账户）；不再落在 `extra`
- 统一 `OrderStatus.account` 在 A 的 `Order` 转换中回填，`Box<dyn BrokerClient>` 可归因每笔 mock 单
- `BrokerClient::mock_account_for(account)` 默认方法（第三方实现继承 `Error::InvalidRequest`），A 走 `GET /v1/mock/account?account=<name>`，TW 走 `GET /api/v1/mock/accounts/{account}`
- 测试：A 命名模拟账户的 init 透传、按名查询、mock 单账户归因；TW 按名查询
- A 股响应类型按 server 真实 JSON 字段名解析（B6 对齐）：`AccountFunds` 新增 `withdrawable` / `total_pnl` / `day_pnl`，`market_value` / `cash` 分别 alias `total_market_value` / `cash_balance`；`Position` 的 `quantity` / `available_quantity` / `cost_price` / `last_price` 分别 alias `total` / `available` / `cost` / `current_price`；`Order` 的 `order_no` / `fill_price` 分别 alias `contract_id` / `filled_price`，并新增 `created_at_ms` / `updated_at_ms` / `trading_day` / `order_date` / `order_time`；`Trade` 新增 `trade_date` / `trade_type`，`order_no` alias `contract_id`；`Pnl.today_pnl` alias `day_pnl`
- `a::OrderState` 与 `Order::state()`：把服务端英文枚举（`Confirmed` = 已成、`Filled` = 已报）和面板中文原文统一成语义状态，未知/空串返回 `None`；`status` 字段仍透传原文
- `Cached<T>` 新增 `stale: Option<bool>`，解析缓存降级响应里的 `stale` 标记；`map()` 保留该字段
- 统一 `Account` 新增 `total_pnl` / `day_pnl`；统一 `Position.market_price` 在 A 转换中回退到 `last_price`；A `Order` 转统一 `OrderStatus` 时把 `created_at_ms` / `updated_at_ms` / `trading_day` / `order_date` / `order_time` 写回统一 `extra`
- 测试：A 真实响应 JSON 形状的资金/持仓/委托/成交/盈亏/缓存 `stale` 单测与 wiremock 集成用例；`Order::state()` 中英文映射用例

### Changed

- 统一 `BrokerClient::init_mock_account` 的 A 实现尊重 `request.account`（此前硬编码空串，只能初始化默认账户）；`account = None` 时请求体与 0.4.1 逐字节一致
- `MockAccountInitRequest.account` 文档：TW 要求 `MOCK-` 前缀；A 用服务端字符集 `[A-Za-z0-9_-]{1,32}`，空 = 默认账户
- `docs/a-client-api.md` 补充 A 0.4.2 行为：mock 成交价取委托价、下单执行脱离 HTTP 请求（超时/断开不取消撮合）、启动对账把残留非终态 mock 单判 `Failed`、单边盘口（涨停/跌停/停牌）可交易
- `docs/a-client-api.md` 补充 A 股响应字段 parity 表、订单状态语义与“服务端不回显字段恒 `None`”说明

### 兼容性说明

- `a::Order` 是响应类型（仅 `Deserialize`）：新增 `account: Option<String>` 只影响极少用结构体字面量构造它的调用方
- 若此前通过 `order.extra["account"]` 读取账户名，请改用 `order.account`
- 若此前通过 `extra` 读取资金/持仓/委托的 wire key（`total_market_value`、`cash_balance`、`total`、`available`、`cost`、`current_price`、`contract_id`、`filled_price`、`created_at_ms`、`updated_at_ms`、`trading_day`、`order_date`、`order_time`、`trade_date`、`trade_type`、`day_pnl`），请改用对应的类型化字段；这些 key 不再出现在 `extra`
- trait 新方法带默认实现，第三方 `impl BrokerClient` 无需改动
- `Cached<T>` 新增 `stale`：读取方向源码兼容；仅用结构体字面量构造 `Cached` 的下游需补 `stale` 字段

---

## [0.4.1] - 2026-09-17

### Added

- 测试：A 股 mock 账户未初始化时下单映射为 `Error::Api`，覆盖 `/v1` 错误中间件重写前后的两种错误体
- 测试：台股 `ApCode::AfterHours` 下单的请求体断言（补全 `ap_code` 枚举覆盖，此前只有 `ODD_LOT`）

### Changed

- 无

### Fixed

- `docs/a-client-api.md` 补齐 v0.4.0 新增的 `mock.account_changed` / `ws.lagged` WebSocket 事件，并消除「初始化会推送 `mock.account_changed`」与事件清单不一致的问题

### Security

- 无

---

## [0.4.0] - 2026-09-15

### Added

- A 股 `OrderRequest::mock(...)` 构造器与 `mock` 字段，对应服务端 `POST /v1/orders` 的 `mock=true` 模拟撮合（不提交真实委托，按 GUI 盘口模拟全量成交）
- A 股 `Order` 新增 `mock` / `fill_price` / `filled_at_ms` 字段，用于读取 mock 成交回执（`contract_id` 无类型化字段，仍保留在 `extra` 中不丢数据）
- `AClient::mock_account()` → `GET /v1/mock/account`
- `AClient::init_mock_account()` → `POST /v1/mock/init_account`
- 新增类型 `MockAccount` / `MockPosition` / `InitMockAccountRequest`，与 A server `state/mock.rs` 字段一一对应，并在 crate 根重导出
- 响应解析：A 股 `{"error": "..."}` 形式的错误体也映射为 `Error::Api`，与 `/v1` 错误中间件重写后的 `{code,message,detail}` 信封保持一致
- 统一 `OrderRequest` 新增 `mock: Option<bool>` 字段与 `with_mock(bool)` builder，两个 server 的 mock 下单均可从统一请求发起
- `HttpClient::delete_json()`：DELETE + JSON 解码，写操作不重试
- `TwClient::init_mock_account()` → `POST /api/v1/mock/accounts/init`
- `TwClient::mock_account()` → `GET /api/v1/mock/accounts/{account}`
- `TwClient::deactivate_mock_account()` → `DELETE /api/v1/mock/accounts/{account}`
- 新增类型 `MockAccountInitRequest` / `MockPositionInit` / `MockAccount`，请求侧与响应侧的持仓结构差异由两个类型分别表达
- 新增 TW `ApCode` 语义枚举（`Regular` / `OddLot` / `IntradayOddLot` / `AfterHours`）和 `OrderRequest::with_ap_code()`；请求序列化为语义字符串，反序列化同时兼容旧数字 `0/2/4/7`，非法值不回退
- `BrokerClient` 新增统一 `mock_account()` / `init_mock_account()`；A/TW 可通过同一份 trait-object 流程完成模拟账户初始化、查询、mock 下单和查单，默认实现让第三方 `BrokerClient` 实现保持源码兼容
- 新增统一 `MockAccountInitRequest` / `MockPositionInit` / `MockAccount`，由 A/TW 实现映射各自不同的字段名、持仓形状和时间格式；统一 `OrderStatus` 新增类型化 `mock` 字段
- 新增统一 `BrokerEvent::MockAccountChanged` 与 `BrokerEvent::WsLagged`，A 股 `AEvent` 可识别 `mock.account_changed` / `ws.lagged` 并保留 data/timestamp；`ws.lagged.data.skipped` 可直接读取
- TW 客户端继续将 A 股专属事件保留为 `Unknown`，不伪造 TW server 不提供的语义

### Changed

- A 股订单请求体新增 `mock` 字段；`mock=false` 时不序列化，不启用 mock 的请求体与 0.3.0 逐字节一致
- `AClient::submit_order` 增加 `mock && dry_run` 本地前置校验，直接返回 `Error::InvalidRequest` 而不发请求（服务端本就会 `400`，只是提前到客户端）
- A 股 `Order` → 统一 `OrderStatus` 的转换把 mock 成交回执折回 `extra`，统一视图不丢字段
- **破坏性变更（`types::OrderRequest` 结构体加字段）**：`types::OrderRequest` 新增 `mock` / `ap_code` 字段并改为 `derive(Default)`，`types::OrderAction` 同步 `derive(Default)`（缺省 `New`）。下游若用结构体字面量构造 `OrderRequest`，需补 `..Default::default()`（本仓库 `tests/unified.rs` 已改）。`AClient::submit_order` / `TwClient::submit_order` 现在把统一请求的 `mock` 透传给各自 server；`OrderRequest::a_new(...).with_mock(true)` 在 A 端不再被静默忽略。`ap_code=None` 时字段不序列化，服务端沿用 `REGULAR` 默认值
- **Breaking API change**：`a::Order` 和统一 `OrderStatus` 新增公共字段，旧的无 `..` struct literal 无法继续编译；`derive(Default)` 仅提供迁移写法，不能恢复旧 literal 兼容性。迁移请使用构造器或 `..Default::default()`
- **Breaking API change**：A 股专用 `a::OrderRequest` 新增公开 `mock: bool` 字段；旧版下游使用不带该字段的完整 struct literal 会触发 `E0063`。请改用 `AOrderRequest::new(...)` / `AOrderRequest::mock(...)` 构造器，或在字面量中补 `mock` 字段
- **Breaking API change**：`AEvent` / `BrokerEvent` 新增事件变体，穷举 `match` 必须补 `MockAccountChanged` / `WsLagged`，或增加 wildcard 分支
- `OrderStatus` 新增的可选字段在值为 `None` 时不再序列化为 `null`，保持旧状态 JSON 输出形状；字段有值时仍正常输出

- **Breaking API change**：`Error::Api` 新增 `status: Option<u16>`，用于保留 HTTP API 错误状态并恢复 GET 429/5xx 重试；下游显式解构 `Error::Api` 时需增加该字段或使用 `..`
- TW `submit_stock_order`、`order.updated` / 查单响应现在会从嵌套 `data` 提升 `mock`、`fill_price`、`filled_qty`（兼容 `filled_quantity`）到统一 `OrderStatus`，同时保留原始 payload
- 修复 TW mock 统一初始化在 `i64::MAX as f64` 舍入边界上的超范围数量转换
- TW mock 账户名校验与服务端对齐 `min_length=6` / `max_length=64`

### Security

- 无

---

## [0.3.0] - 2026-08-29

### Added

- 新增统一类型模型 `src/types.rs`：`OrderRequest`、`OrderStatus`、`Position`、`Account`、`BrokerEvent`、`CancelOrderRequest`
- 新增 `BrokerClient` trait，`AClient` / `TwClient` 均可作为 `Box<dyn BrokerClient>` 使用
- 新增 `examples/unified_flow.rs` 统一 trait 示例
- 新增 A/TW WebSocket `BrokerEvent` 统一事件流转换测试

### Changed

- TW `OrderRequest`、`OrderStatus`、`Position` 改为统一类型的 alias，保留旧构造器与字段

### Fixed

- 修复 rustdoc 链接警告

### Security

- 无

---

## [0.2.1] - 2026-08-29

### Added

- 无

### Changed

- 更新 TW WebSocket 文档：认证仅使用 `Authorization: Bearer` header，不再通过 URL query 传递 token

### Fixed

- WS 重连计数改为成功收到首个事件后才归零，避免“连接成功但未收到任何事件”时错误重置重连上限
- 移除 `Mutex::lock().expect(...)` panic 路径，Mutex 中毒时安全恢复继续操作

### Security

- WebSocket token 不再出现在 URL query 中，仅通过 `Authorization: Bearer` header 传递

---

## [0.2.0] - 2026-08-28

### Added

- A 股 `Position` 新增 `today_qty`（今仓）和 `yesterday_qty`（昨仓）字段
- `AClient` 新增 `notify_test()`，对应 `POST /v1/notify/test`
- 新增 `NotifyTestResponse` 类型
- 更新 `docs/a-client-api.md`，同步 A 股 server v0.3.0 接口变更

### Changed

- 无（向后兼容新增）

### Fixed

- 无

### Security

- 无

---

## [0.1.0] - 2026-08-28

### Added

#### M1: 公共核心与可测试骨架

- 新增统一异步 HTTP 客户端：
  - 连接池复用
  - 可配置 timeout
  - 仅对幂等 GET 自动重试，POST/PUT/DELETE 等写操作不自动重试
  - 自动注入 `Authorization: Bearer` / `X-Auth-Token`
  - 自动生成或透传 `X-Request-ID`
  - 统一 `User-Agent` 与默认 headers
- 新增 `ClientConfig`：
  - `base_url`、`token`、`auth_method`、`timeout`、`retry`
  - `user_agent`、`default_headers`
  - WebSocket 重连相关配置
- 新增统一错误类型 `Error` / `Result<T>`：
  - transport / timeout / HTTP status / API error / decode / WebSocket / invalid URL / invalid request
  - 保留原始 HTTP body 与服务端 `code/message/detail`
- 新增响应解析：
  - TW 成功 envelope `{ code, message, data }`
  - TW 错误 envelope `{ detail: { code, message, detail } }`
  - A 股错误 body `{ code, message, detail }`
- 新增 feature 开关：
  - `client-a`
  - `client-tw`
  - `ws`
- 新增 `TwClient::default()` / `AClient::default()`：
  - TW 默认 `http://127.0.0.1:8000`
  - A 股默认 `http://127.0.0.1:8787`
- 新增基于 `wiremock` 的 mock server 测试
- 新增 README 与快速开始示例

#### M2: TW server client 完整实现

- 新增 `TwClient` 完整 HTTP 接口：
  - 登录 / 登出 / 会话状态
  - 账户 / 持仓 / 结算 / 盈亏 / 报表
  - 行情订阅 / 退订 / 已订阅列表 / 快照 / 分时 / 分价 / K 线 / 个股资讯
  - 下单 / 撤单 / 改价 / 改量 / 订单查询
  - panic / resume / recovery
- 新增 TW 类型模型：
  - `SessionInfo`、`Position`、`Balance`、`Settlement`
  - `Pnl*`、`RealReport*`、`OrderTradeReport`
  - `QuoteSnapshot`、`Tick`、`Kline`、`StockInfo`
  - `OrderRequest`、`OrderStatus`、`RecoveryItem`
- 新增 `TwEvent`：
  - `welcome`、`Login`、`RR_RealReport`、`RR_RealReportMerge`
  - `real_report`、`real_report_merge`、`order.updated`、`quote.updated`
  - `heartbeat`、订阅原始事件、未知事件透传
- 新增 WebSocket：
  - `connect_ws()`
  - `event_stream()` 自动重连
  - 重连后通过 HTTP 重新订阅已订阅列表
- 新增 `ClientConfig::ws_base_url`，支持 HTTP 与 WebSocket 分离配置
- 新增订单幂等语义保护：client 层不隐式重发

#### M3: A server client 完整实现与整体收尾

- 新增 `AClient` 完整 HTTP 接口：
  - 账户 / 持仓 / 盈亏 / 资金流水
  - 委托列表 / 成交列表 / 订单状态筛选 / 订单详情
  - health / metrics
  - refresh / 下单 / 撤单 / 改单
  - panic / resume
- 新增 A 股类型模型：
  - `AccountFunds`、`Position`、`Order`、`Trade`、`Pnl`
  - `Transaction`、`Health`、`OrderRequest`
  - `CancelRequest`、`ReplaceRequest`、`RefreshResponse`
- 新增 `Cached<T>`：
  - 保留 `from_cache` / `cached_at` 缓存降级标记
  - 同时支持直接响应与 `{ data, from_cache, cached_at }` 包装响应
- 新增 `AEvent`：
  - `order.updated`、`position.changed`、`account.changed`
  - `account.balance_changed`、`query.cache_hit`、`replace.updated`
  - `order.no_mapping`、`order.manual_review`、`risk.panic`
  - `health.changed`、未知事件透传
  - 所有事件保留 `timestamp_ms` 与原始 `data`
- 新增 A 股 WebSocket：
  - `connect_ws()`
  - `event_stream()` 自动重连
- 新增统一示例 `examples/quickstart.rs`，同时覆盖 A 股与 TW server
- 新增 README 完整使用文档
- 新增 `.github/workflows/ci.yml` CI：
  - `cargo fmt --check`
  - `cargo clippy --all-targets --all-features -- -D warnings`
  - `cargo test --all-features`

### Changed

- 无（首次发布）

### Fixed

- 无（首次发布）

### Security

- token 通过 `Authorization` 请求头传递
- WebSocket URL 中的 token 使用百分号编码
- 写操作默认不自动重试，避免重复下单/撤单/改单
