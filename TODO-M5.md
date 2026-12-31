---
sha: d103a21c08daa2bf0eaebd76a3a9cdaf4e9bb511
status: accepted
tdd: false
---

# TODO-M5: FtClient 最小骨架（`client-ft`：非凸仿真盘 loopback HTTP 8789）

> **SUPERSEDED（历史归档，2026-12-31 M20 标注）**：本里程碑已验收/已提交；本文件仅作历史记录（内容不删改），现行里程碑进展见 [PLAN.md](PLAN.md) 与 [docs/index.md](docs/index.md)。

> 对应 PLAN：`PLAN.md` §5/§6 M5　状态：待实现
> 程序阶段：P1　事实基准：2026-12-17（HEAD `52d90b5`，`v0.4.2` 已 tag）
> 决策依据：用户硬规则 2026-12-17（所有下单必须走 `broker_client`）；Q-stock_broker_ft_server-006=A
> （loopback HTTP `127.0.0.1:8789` + Bearer token）；main `msg-20261217-226446-6jyh`
> 执行者：`todo@broker_client`　验收：`plan@broker_client` / main
> **依赖注记**：`stock_broker_ft_server` 的 M8 HTTP 服务端（`serve --http`）**尚未实现/部署**；
> 本 M 只做客户端模型 + wiremock 测试，**不联调真实 server、不连非凸、不部署**。
> 契约事实源：`docs/ft-client-contract.md`（本仓）；对照 `stock_broker_ft_server/docs/m8-draft.md`。

## 0. 边界

**做什么**：
1. `Cargo.toml` `[features]` 新增 `client-ft = []`（**不加入 default**、不加依赖、不改版本）；
2. `ClientConfig::ft_default()` → `http://127.0.0.1:8789`；
3. 新模块 `src/client/ft/{mod.rs,types.rs}`：typed 模型 + `FtClient`（实现 `BrokerClient` trait +
   固有 typed 方法），默认只读 `allow_writes=false`，`dry_run` 默认 true；
4. `src/lib.rs` / `src/client/mod.rs` 条件导出（`#[cfg(feature = "client-ft")]`）；
5. `tests/ft_client.rs` wiremock 测试（只读端点、Bearer 头、写门零请求、dry-run、错误体、trait 对象）；
6. `docs/ft-client-api.md`（契约摘要 + 用法 + 依赖 M8 服务端注记）；`README.md` 增 feature/支持表/注记。

**不做什么**：
- 不改 A 客户端（`src/client/a/**`）、TW 客户端（`src/client/tw/**`）、`src/types.rs`、`src/http.rs`、
  `src/response.rs`、`src/auth.rs`、`src/error.rs` 的现有行为与公共 API；不改请求体字节。
- 不新增依赖（复用现有 `reqwest`/`serde`/`wiremock`/`async-trait`）；不改 `Cargo.lock` 依赖图。
- 不实现 `/v1/trades`、`/v1/status`、`/v1/stream`、导出、WS。
- 不 bump 版本（仍 0.4.2）、不改 `CHANGELOG.md`（0.5.0 发布准备归 M6）、不打 tag、不 push、不 publish、不部署。
- 不改 `stock_broker_ft_server`/`ft_slicing`/`trading_protocol`/伞仓任何文件。

### 0.1 影响文件

- **影响文件**：
  - `Cargo.toml`
  - `src/lib.rs`
  - `src/config.rs`
  - `src/client/mod.rs`
  - `src/client/ft/mod.rs`
  - `src/client/ft/types.rs`
  - `tests/ft_client.rs`
  - `docs/ft-client-api.md`
  - `docs/ft-client-contract.md`（plan 已写入；todo **只读、不改**，仅列入影响清单以通过 scope_check）
  - `README.md`

> 恰好 10 个文件（其中 `docs/ft-client-contract.md` 由 plan 预写、todo 不改）；`scope_check(todo)` 必须 PASS。
> 若需第 11 个文件（例如发现 `Error` 需改），先停下问 plan。
> 注意：`Cargo.lock` **不在**影响文件内——只加空 feature 不改锁文件；若 `cargo test --locked` 报 lock 变化，
> 立即停下问 plan（不要自行改 Cargo.lock）。

## 1. 任务

### T1 — `Cargo.toml` feature + `ClientConfig::ft_default()`

- `Cargo.toml` `[features]` 增 `client-ft = []`（保留 `default = ["client-a", "client-tw"]` 不变）；
  可在 `description`/`keywords` 追加 `ft` 关键字（可选，不改名称/版本）。
- `src/config.rs`：`pub fn ft_default() -> Self { Self::new("http://127.0.0.1:8789") }`，doc 注明
  loopback 8789 + Bearer token（`stock_broker_ft_server` M8）。补单测（不启用 feature 也可测）：
  `ClientConfig::ft_default().base_url == "http://127.0.0.1:8789"` 且 `auth_method == Bearer`。
- DoD：`cargo build --no-default-features --features client-ft` 与默认构建都通过。

### T2 — `src/client/ft/types.rs` typed 模型

严格按 `docs/ft-client-contract.md` §2–§5。字段名/枚举字符串/`*_e8` 与 proto 一致；纯数据模型，
`Debug, Clone, PartialEq, Serialize, Deserialize`（可选字段 `Option<T>` + `#[serde(default, skip_serializing_if = "Option::is_none")]`；
未知字段用 `#[serde(flatten)] pub extra: serde_json::Map<String, Value>`，在响应类型上）。

至少包含：
- `FtSymbol { market: String, code: String }`；常量/辅助 `MARKET_CN_SSE` / `MARKET_CN_SZSE`
- `Fees { total_e8: Option<i64>, commission_e8: Option<i64>, exchange_e8: Option<i64>,
  stamp_duty_e8: Option<i64>, transfer_fee_e8: Option<i64>, currency: Option<String>, extra }`
- `FtHealth { status: String, service: Option<String>, version: Option<String>,
  simulation_only: Option<bool>, read_only: Option<bool>, trading_mode: Option<String>,
  halted: Option<bool>, extra }`
- `FtAccountSummary { account: String, enabled: Option<bool>, masked_account_id: Option<String>, extra }`
- `FtAccountsResponse { accounts: Vec<FtAccountSummary>, extra }`
- `PositionSnapshot { symbol: FtSymbol, quantity_e8: i64, available_e8: i64,
  average_cost_e8: Option<i64>, currency: Option<String>, extra }`
- `AccountSnapshot { cash_e8: i64, positions: Vec<PositionSnapshot>, equity_e8: Option<i64>,
  as_of_date: i32, source: Option<String>, currency: Option<String>, extra }`
- `FtPositionsResponse { positions: Vec<PositionSnapshot>, extra }`（server 返回 `{"positions":[...]}`）
- `FtErrorDetail { code: String, message: String, error_class: Option<String>, retryable: Option<bool>,
  retry_after_ms: Option<i64>, ts_ms: Option<i64>, extra }`（协议 `Error`）
- `OrderUpdate { parent_id: Option<String>, child_id: Option<String>, client_order_id: String,
  status: String, status_text: Option<String>, filled_quantity_e8: i64, filled_avg_price_e8: Option<i64>,
  fees: Option<Fees>, source: Option<String>, ts_ms: i64, order_no: Option<String>,
  message: Option<String>, error: Option<FtErrorDetail>, currency: Option<String>, extra }`
- `FtOrdersResponse { orders: Vec<OrderUpdate>, extra }`
- `QueryOrderResponse { client_order_id: String, status: String, status_text: Option<String>,
  filled_quantity_e8: Option<i64>, filled_avg_price_e8: Option<i64>, order_no: Option<String>,
  http_status: Option<u16>, code: Option<String>, message: Option<String>, ts_ms: Option<i64>,
  currency: Option<String>, extra }`
- `SubmitOrderRequest { client_order_id: String, symbol: FtSymbol, side: String, price_e8: i64,
  quantity_e8: i64, order_type: String, attempt: u32, dry_run: bool, parent_id: Option<String>,
  child_id: Option<String>, currency: String }` + 构造函数
  `SubmitOrderRequest::limit_dry_run(client_order_id, symbol, side, price_e8, quantity_e8)`（`dry_run=true`,
  `attempt=0`, `order_type="ORDER_TYPE_LIMIT"`, `currency="CURRENCY_CNY"`）；
  `Default` 不适用（字段必填）。若提供 `Serialize` 需省略 `None` 可选字段。
- `SubmitResult { outcome: String, status: String, code: String, reason: String, retryable: bool,
  retry_after_ms: Option<i64>, http_status: u32, fill_price_e8: Option<i64>,
  filled_quantity_e8: Option<i64>, order_no: Option<String>, message: String,
  currency: Option<String>, extra }`
- `SubmitOrderResponse { client_order_id: String, result: SubmitResult, replayed: bool,
  ts_ms: Option<i64>, extra }`
- `CancelOrderRequest { attempt: Option<u32>, reason: Option<String> }`
- `CancelOrderResponse { client_order_id: String, accepted: bool, status: String,
  status_text: Option<String>, http_status: Option<u16>, code: Option<String>,
  message: Option<String>, ts_ms: Option<i64>, extra }`
- 枚举字符串常量（`pub const` 或 impl 辅助，至少 `ORDER_SIDE_BUY/SELL`、`ORDER_TYPE_LIMIT`、
  `CURRENCY_CNY`、`ORDER_STATUS_*`、`SUBMIT_OUTCOME_*`、`BROKER_FT_SIM`、`ACCOUNT_SOURCE_BROKER_MOCK`）。

单测（`#[cfg(test)]`）：JSON 往返/字段解析（含 `null` 与缺省）、e8 大整数不经 f64、
`SubmitOrderRequest` 序列化字段名与 `docs/ft-client-contract.md` 示例一致（无浮点、无 `schema_version`）。

### T3 — `src/client/ft/mod.rs`：`FtClient`

- `pub struct FtClient { http: HttpClient, allow_writes: bool, default_account: Option<String> }`
- `pub fn new(config: ClientConfig) -> Self`（`allow_writes=false`, `default_account=None`）
- `pub fn with_allow_writes(mut self, allow_writes: bool) -> Self`（或 `allow_writes(bool)`；命名自选，文档写清）
- `pub fn with_default_account(mut self, account: impl Into<String>) -> Self`
- `pub fn config(&self) -> &ClientConfig`；`pub fn can_write(&self) -> bool`（可选）
- 只读固有方法：
  - `health(&self) -> Result<FtHealth>` → `GET /v1/health`
  - `accounts(&self) -> Result<FtAccountsResponse>` → `GET /v1/accounts`
  - `account_for(&self, account: &str) -> Result<AccountSnapshot>` → `GET /v1/account?account=<enc>`
  - `positions_for(&self, account: &str) -> Result<Vec<PositionSnapshot>>` → `GET /v1/positions?account=<enc>`，返回 `resp.positions`
  - `list_orders(&self, query: &FtOrderQuery) -> Result<Vec<OrderUpdate>>`：`FtOrderQuery { account: String, start_date: Option<String>, end_date: Option<String> }`（或等价；`account` 必填）→ `GET /v1/orders?account=...&start_date=...&end_date=...`，返回 `resp.orders`
  - `get_order(&self, account: &str, client_order_id: &str) -> Result<QueryOrderResponse>` →
    `GET /v1/orders/{encode_path_segment(client_order_id)}?account=<enc>`
- 写方法（`#[cfg(feature="client-ft")]` 模块内始终可编译）：
  - `submit_order(&self, account: Option<&str>, request: &SubmitOrderRequest) -> Result<SubmitOrderResponse>`：
    - 写门：**若 `request.dry_run == false && !self.allow_writes` → 立即 `Err(Error::InvalidRequest(...))`，零请求**；
      `dry_run == true` 始终允许。
    - `account` 取参数或 `default_account`；无 account → `Err(Error::InvalidRequest("account is required"))`（零请求）。
    - `POST /v1/orders?account=<enc>`（`account` 为空时用 `route_key` 的变体可留到 M6；本 M 仅 `account`）。
  - `cancel_order(&self, account: Option<&str>, client_order_id: &str, request: &CancelOrderRequest) -> Result<CancelOrderResponse>`：
    - **必须 `allow_writes=true`**，否则 `Err(Error::InvalidRequest(...))` 零请求；
    - `POST /v1/orders/{id}/cancel?account=<enc>`。
- URL 编码复用 `crate::config::encode_path_segment`（query 值用 `percent_encoding` 或简单安全编码；
  参考 A 客户端 query 用法）。
- 实现 `BrokerClient` trait（`#[async_trait]`）：
  - `config()` → `&ClientConfig`
  - `health()` → 调用固有 health，映射到 `crate::types::Health`（`status: Some(fh.status)`；其余按字段可填，未填 `None`/`extra`）
  - `account()` / `positions()` → 用 `default_account`；无默认账户 → `Err(Error::InvalidRequest("default account is not set"))`
  - `submit_order(&types::OrderRequest) -> Result<types::OrderStatus>`：**保守映射**——本 M 不做统一 `OrderRequest`
    → FT 的完整转换；未配置 `default_account` 或无法明确映射 `symbol/side/price/quantity` 时返回
    `Error::InvalidRequest`（不猜）。实现最小可用映射：`OrderRequest` 含 `client_order_id`、`symbol`（"000001.XSHE" 或
    "000001"，参考 server `symbol_from_str` 规则：`6/5/9`→`MARKET_CN_SSE`、`0/1/2/3`→`MARKET_CN_SZSE`）、
    `side`（"buy"/"BUY"/"B" → BUY，其它 → SELL 或校验）、`price`/`quantity` 转 e8 用整数/字符串精确转换并校验；
    简化：若字段缺失/非精确则 `InvalidRequest`。`dry_run` 取 `request.dry_run.unwrap_or(true)`。返回 `types::OrderStatus`。
  - `cancel_order(&types::CancelOrderRequest)` → 用 `default_account` + `client_order_id` + `allow_writes` 门，
    映射 `CancelOrderResponse` → `types::OrderStatus`。
  - `get_order(&client_order_id)` → 用 `default_account` 调固有 `get_order`，映射 `QueryOrderResponse` → `types::OrderStatus`。
  - 统一类型字段名见 `src/types.rs`（`types::Health`/`Account`/`Position`/`OrderStatus`/`OrderRequest`/`CancelOrderRequest`）；
    映射只填确有值字段，未填字段保持 `Default`/`None`/`extra`，不得编造。
  - 文档注释注明：统一 `BrokerClient` 是兼容层；生产调用请用 FtClient 固有 typed 方法（保留 attempt/parent_id/dry_run）。
- 错误映射：复用现有 `crate::response::http_error`（确认它解析 `{error:{...}}`；若 A/TW 约定不同，
  在 `ft/mod.rs` 内做本地解析：解析 `{"error":{"code","message","detail"}}` → `Error::Api{status:Some(s)}`，
  解析失败 → `Error::Http{status, body}`；**不要改 `src/response.rs`**，除非先问 plan）。

### T4 — 模块导出

- `src/client/mod.rs`：`#[cfg(feature = "client-ft")] pub mod ft;` + `#[cfg(feature = "client-ft")] pub use ft::FtClient;`
- `src/lib.rs`：`#[cfg(feature = "client-ft")] pub use client::FtClient;` + 常用类型重导出
  `FtHealth`、`FtAccountsResponse`、`AccountSnapshot as FtAccountSnapshot`、`PositionSnapshot as FtPositionSnapshot`、
  `OrderUpdate as FtOrderUpdate`、`QueryOrderResponse`、`SubmitOrderRequest`、`SubmitResult`、`SubmitOrderResponse`、
  `CancelOrderRequest as FtCancelOrderRequest`、`CancelOrderResponse`（命名避免与统一 types 冲突）。
- 不改现有 re-export 与默认 feature 集合。

### T5 — `tests/ft_client.rs` wiremock 集成测试

启用：文件顶部 `#![cfg(feature = "client-ft")]`（默认 `cargo test --locked` 不跑，`--all-features` 跑；
测试计划两条命令都记录）。使用 `wiremock` 断言语义：

1. 只读：`GET /v1/health` 返回契约示例 → `FtHealth` 解析、`status=="ok"`；断言 `Authorization: Bearer <token>` 头；
2. `GET /v1/accounts` → 列表解析；`GET /v1/account?account=sim-a` → `AccountSnapshot`（断言 query 参数编码）；
3. `GET /v1/positions?account=sim-a` → 返回 `{"positions":[...]}` 列表；
4. `GET /v1/orders?account=sim-a&start_date=20261217&end_date=20261217` → `OrderUpdate` 列表；
5. `GET /v1/orders/C%2F1?account=sim-a`（或普通 id）→ `QueryOrderResponse`；
6. 写门：`allow_writes=false` + `SubmitOrderRequest{dry_run:false}` → 返回 `Error::InvalidRequest` 且
   wiremock **未收到请求**（例如 server 设 `expect(0)`）；`allow_writes=false` + `dry_run:true` → 正常 POST
   到 `POST /v1/orders?account=sim-a` 且请求体字段/枚举/e8 与契约一致（`body_json` 断言、无 `schema_version`）；
7. `allow_writes=true` + `dry_run:false` → POST 成功解析 `SubmitOrderResponse`（`replayed=false`）；
8. 取消：`allow_writes=false` → 零请求 `InvalidRequest`；`allow_writes=true` → `POST /v1/orders/C1/cancel?account=sim-a`
   解析 `CancelOrderResponse`；
9. 错误体：401 `{"error":{"code":"auth_error","message":"bad token"}}` → `Error::Api{code,message,status:Some(401)}`；
   409 `idempotency_conflict`；非 JSON 500 → `Error::Http`；
10. `Box<dyn BrokerClient>`：用 `FtClient::new(...).with_default_account("sim-a")` 调 `health`/`account`/`positions`
    成功；未设默认账户时 `account()` → `InvalidRequest`；`submit_order` 未批准写 → `InvalidRequest`。
11. 回归：默认 feature 构建下现有测试不受影响（由 `cargo test --locked` 覆盖）。
- 所有测试不连真实网络/真实 server；wiremock 仅本地。

### T6 — `docs/ft-client-api.md`

- 契约摘要（引用 `docs/ft-client-contract.md`，列端点表、写门双层语义、错误码表、Bearer token 配置示例）；
- Rust 用法示例（`ClientConfig::ft_default().token(...)`；`FtClient::new(...)`；只读调用；`dry_run` 提交；
  `with_allow_writes(true)` 才可真写）；
- **显式注记**：`stock_broker_ft_server` M8 HTTP 服务端（`127.0.0.1:8789`）**尚未实现/上线**；
  FtClient 当前仅 wiremock 验证；联调/上线待 server M8 部署与 0.5.0 发布；
- 说明统一 `BrokerClient` 为兼容层、扩展字段走固有方法。

### T7 — `README.md`

- Feature 表新增 `client-ft`（默认：否；说明：非凸仿真盘 server 客户端 `FtClient`）；
- 支持 server 表新增 `FtClient` | `stock_broker_ft_server` | `http://127.0.0.1:8789`（仅 loopback）；
- 加一节 「FtClient（非凸仿真盘，`client-ft`）」：Bearer token、默认只读 `allow_writes=false`、
  **依赖 `stock_broker_ft_server` M8 HTTP 服务端（尚未上线）**、链接 `docs/ft-client-api.md`；
- 不改现有 A/TW 段落语义。

## 2. 测试计划

- **测试命令**：`cargo test --locked`
- **全 feature**：`cargo test --locked --all-features`
- **只 client-ft**：`cargo test --locked --no-default-features --features client-ft`
- **回归命令**：`cargo test --locked`（`lane_merge` 合并后运行）
- 附加：`cargo clippy --all-targets --locked --all-features -- -D warnings`、`cargo fmt --all -- --check`、
  `cargo clippy --all-targets --locked -- -D warnings`。

## 3. 验收标准

- [x] `Cargo.toml` 有 `client-ft = []`，`default` 仍为 `["client-a","client-tw"]`；无新增依赖；版本仍 `0.4.2`；`Cargo.lock` 未改。
- [x] `ClientConfig::ft_default()` = `http://127.0.0.1:8789`，`AuthMethod::Bearer`，有单测。
- [x] `FtClient` 可用 `client-ft` feature 编译并实现 `BrokerClient`；固有方法 `health`/`accounts`/`account_for`/`positions_for`/`list_orders`/`get_order`/`submit_order`/`cancel_order` 均存在且 typed。
- [x] 写门：`allow_writes=false` 且 `dry_run=false` 的 `submit_order` 与任意 `cancel_order` 返回 `Error::InvalidRequest` 且 **零 HTTP 请求**；`dry_run=true`（缺省 true）可发 dry-run POST；`allow_writes=true` 才可真写；统一 trait 的 `submit_order` 同受写门约束。
- [x] typed 模型字段/枚举字符串/`*_e8`/缺省与 `docs/ft-client-contract.md` 一致；JSON 无浮点、无 `schema_version`。
- [x] `tests/ft_client.rs` 覆盖只读端点、Bearer 头、写门零请求、dry-run、错误体→`Error::Api`、`Box<dyn BrokerClient>`。
- [x] `cargo test --locked`、`cargo test --locked --all-features`、`cargo test --locked --no-default-features --features client-ft` 全绿。
- [x] `cargo clippy --all-targets --locked --all-features -- -D warnings`、`cargo fmt --all -- --check` 全绿。
- [x] `docs/ft-client-api.md` 与 `README.md` 含 M8 服务端未上线依赖注记与 feature 表。
- [x] 未改 A/TW 源码与 `src/types.rs`/`src/http.rs`/`src/response.rs`/`src/auth.rs`/`src/error.rs`；未改版本/CHANGELOG/伞仓/他仓；未 push/部署。
- [x] 仅 §0.1 的 10 个文件改动（`docs/ft-client-contract.md` 为 plan 预写、未改）；`scope_check(todo)=PASS`。

## 4. 证据要求

```text
evidence_run(repo="broker_client", milestone="M5", command="cargo test --locked")
evidence_run(repo="broker_client", milestone="M5", command="cargo test --locked --all-features")
evidence_run(repo="broker_client", milestone="M5", command="cargo test --locked --no-default-features --features client-ft")
evidence_run(repo="broker_client", milestone="M5", command="cargo clippy --all-targets --locked --all-features -- -D warnings")
evidence_run(repo="broker_client", milestone="M5", command="cargo fmt --all -- --check")
```

`milestone_accept` 只认最新一轮全绿证据；任一失败先修再重跑。

## 5. 兼容性与回滚

- **兼容性**：新增可选 feature 与独立模块；默认 feature 集合不变、A/TW 客户端与请求体零变化；
  `Cargo.toml` 仅加空 feature；无新依赖；不 bump 版本。未启用 `client-ft` 时零新编译产物。
- **回滚**：revert 本 M 提交即可；无运行时/发布副作用。

## 6. 提交与交付

- `todo@broker_client` 在 lane 实现 → `milestone_complete(M5)` → `plan@broker_client` 验收 →
  `commit_request(repo="broker_client", milestone="M5", ...)` → main/user 批准 → `commit`（不 push）。
- 提交信息建议：`feat(M5): 新增 FtClient(client-ft) 最小骨架（loopback HTTP 8789 契约 + 写门）`。
- 完成后由 plan 汇总回报 main（含端点契约已写入 `docs/ft-client-contract.md` / `docs/ft-client-api.md`）。

## 验收记录

- 2026-12-17T07:36:33.003Z **通过** by plan — head d103a21c (dirty)
  - 依据: cargo fmt --all -- --check (exit 0)
  - 说明: plan 独立复核 lane broker_client-M5-9b11eb 后验收：scope_check(todo)=PASS（9 改动文件全在 TODO §0.1 影响清单内；docs/ft-client-contract.md 未改）；复核 FtClient 固有 typed 方法/写门（allow_writes=false 时 dry_run=false 提交与撤单零 HTTP）/错误映射 {error:{code,message,detail}}→Error::Api/Bearer 头/统一 BrokerClient 兼容层/README 与 docs/ft-client-api.md 的 M8 未上线注记均与冻结契约一致；plan 在当前树 b58b8169 复跑 E14–E18 全绿（cargo test --locked、--all-features、--no-default-features --features client-ft、clippy -D warnings、fmt --check）。提交时请包含 docs/evidence/M5.jsonl 与 TODO-M5.md（机器管理文件），不含未改动的 docs/ft-client-contract.md。

