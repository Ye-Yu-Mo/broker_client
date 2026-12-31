---
sha: b1594be0e5b12e40a8bbe6f47a9f69379f24e63d
status: accepted
tdd: true
---

# TODO-M8: broker-a 模拟盘执行 + 只读账户视图（typed client）

> **SUPERSEDED（历史归档，2026-12-31 M20 标注）**：本里程碑已验收/已提交；本文件仅作历史记录（内容不删改），现行里程碑进展见 [PLAN.md](PLAN.md) 与 [docs/index.md](docs/index.md)。

> 对应 PLAN：`PLAN.md` §5/§6 M8　状态：todo_ready（待实现）
> 程序阶段：P1　事实基准：2026-12-22（HEAD `3f8a15a`，`broker_client 0.4.2`；`stock_broker_a_server` docs/api.md 0.4.2）
> 决策依据：D165（root `4a37d86`）：Q-root-113=A（定投拆单 broker-a 模拟盘：经 broker_client → stock_broker_a_server mock 下单）
> + Q-root-114=A（console 只读展示定投策略账户实盘+模拟盘/非凸模拟盘/子账户，经 typed client、只读、脱敏）。
> 执行者：`todo@broker_client`　验收：`plan@broker_client` / main
> 租约：只改客户端本仓；**不碰 THS 实盘参数、不部署、不真钱、不联网、不用真实凭证**；不 bump 版本（0.5.0 归 M7）。
> 只读 scoping：`docs/broker-a-mock-readonly-scoping.md`（plan 预写，todo 只读）。
> 跨仓对齐（2026-12-22 12:20）：`stock_broker_a_server` M15（`docs/dca-mock-broker-a.md` +
> `TODO-M15.md` T2 `GET /v1/mock/accounts`）、`ft_slicing` M44（经 `broker_client::AClient` mock 下单/查询/
> 撤单/幂等）、`console` M52（只读账户/子账户视图，mode live/mock 显式标识）。

## 0. 边界

**做什么**（均为非破坏增量，默认行为与请求字节不变）：
1. `AClient::with_mock_only(bool)`（builder；默认 `false`）：
   - 开启后 `submit_order` 当 `request.mock != Some(true)` → `Error::InvalidRequest`，**零 HTTP**；
   - 开启后 `cancel_order` / `replace_order` 拒绝非 mock 写（fail-closed → `Error::InvalidRequest`，零 HTTP；
     server 侧 mock 成交后撤单本就会被拒，规则写进 docs）。
   - 默认 `false` 时既有 `submit_order`/`cancel_order`/`replace_order` 行为逐字节不变。
2. `AClient::submit_mock_order(&self, account: Option<&str>, request: &OrderRequest) -> Result<Order>`：
   - 构造/校验：`client_order_id` 非空；`account` 若给出必须匹配 `[A-Za-z0-9_-]{1,32}`（与
     `mock_account_for` 一致；空串→`None`/默认账户）；`mock=true`、`dry_run=false`（请求里若为 `dry_run=true`
     直接 `InvalidRequest`）；`price>0`、`quantity>0`、`symbol` 非空；设置 `request.account = account`；
   - 走 `POST /v1/orders`，返回 typed `Order`（含 `mock`/`account`/`status`/`failure`/`fill_price`）。
   - 不绕过 server 风控/熔断。
3. 幂等/查询：
   - `AClient::find_order(&self, client_order_id: &str) -> Result<Option<Order>>`：`get_order` 返回
     `Error::NotFound` → `Ok(None)`；其它错误（`Transport`/`Timeout`/`Api` 非 404）原样 `Err`（**不得**
     把不确定当不存在）。
   - `AClient::list_order_records(&self, query: &ListOrdersQuery) -> Result<Vec<Order>>`（即原
     `list_orders_query`；**本地订单记录**，含 mock 单）：`GET /v1/orders` + 可选 `status` / `start`
     （epoch ms）/ `end`（epoch ms）；**不发 `type=order|trade`**（server 的 `type=order|trade` 是同花顺
     实盘面板，**不含 mock 单**，见 a_server M15 `docs/dca-mock-broker-a.md` §1/§2）；server 以
     `status`/`start`/`end` 任一存在走本地记录筛选（`created_at_ms >= start && <= end`）；无任何过滤时
     传 `start=0` 以取全部本地记录；缺省字段不发；裸数组响应解析。保留 `list_orders()` 现有行为。
   - `Order` 辅助：`is_mock(&self) -> bool`（`mock==Some(true)`）、`is_terminal(&self) -> bool`（基于
     `OrderState`）、`was_accepted(&self) -> bool`（有 `status` 且非拒绝/失败；文档写清口径）。
4. 只读账户视图（console 用；**只读、无写请求、脱敏**）：
   - `pub enum BrokerAAccountKind { Live, Mock }`（字符串 `"live"` / `"mock"`，显式实盘/模拟标识）。
   - `pub struct BrokerAAccountView { kind, label: Option<String>, masked_account_id: Option<String>,
     cash: Option<f64>, equity: Option<f64>, positions: Vec<PositionView>, updated_at_ms: Option<u64>,
     as_of: Option<String>, halted: Option<bool>, live_enabled: Option<bool>, health_reason: Option<String> }`
     （字段可微调，必须含 `kind` 与掩码，不得含 token/Cookie/完整物理账号）。
   - `AClient::live_account_view(&self) -> Result<BrokerAAccountView>`：`kind=Live`；聚合
     `GET /v1/account` + `GET /v1/positions` + `GET /v1/health`；`/v1/account` 或 `/v1/positions` 失败整体
     `Err`（fail-closed）；`/v1/health` 失败时账户数据仍返回，`halted=None`/`health_reason=None`；
     `masked_account_id` 仅末 4 位/`****`。
   - `AClient::mock_account_view(&self, label: Option<&str>) -> Result<BrokerAAccountView>`：`kind=Mock`
     （serde 字符串 `"mock"`；Live 为 `"live"`，对齐 console M52 `mode` 标签）；调
     `GET /v1/mock/account?account=<label>`（空/None=默认账户，标签校验同 `mock_account_for`）；server
     不回显 `account`，客户端注入 `label`；`cash`/`positions`/`updated_at_ms`；`equity` 仅在可算时给出
     （缺价 → `None`，**不编造**）；无写请求。
   - `AClient::list_mock_accounts(&self) -> Result<Vec<BrokerAMockAccountSummary>>`：`GET /v1/mock/accounts`
     （a_server M15 T2 契约：`{"accounts":[{"account","cash","positions_count","updated_at_ms"}]}`，按
     account 排序，未知字段进 `extra`）；只读枚举模拟账户（**子账户**视图供 console）；M15 T2 未上线前
     仅 wiremock 断言请求路径/解析，不连真实 server。
   - `live_account_view` 视图**不得携带** `/v1/account` 的 `raw` 字段（面板原文可能含资金账号，a_server M15
     脱敏要求）；`BrokerAAccountView` 只取结构化字段 + 掩码。
   - 不新增/不改统一 `types::*` 公共字段与 `BrokerClient` trait 必需项；新类型放 `src/client/a/types.rs`，
     通过 `src/lib.rs` 在默认 feature 下导出。
5. 测试（wiremock；不许联网/真实凭证）：mock-only 写门零 HTTP；`submit_mock_order` 参数校验与 wire 请求体；
   `find_order` 404→None / 200 / 500 透传；`list_orders_query` 查询串；live/mock 视图（`kind`、掩码、
   `equity=None` 缺价、label 注入）；`is_terminal`/`was_accepted`；默认 `AClient` 行为/请求字节回归。
6. 文档：`docs/a-client-api.md` 增「broker-a 模拟盘执行（D165 重试/幂等契约：提交前网络/未受理失败 5min
   后幂等重试 1 次；已受理不重发；跨日不补；mock 成交后不可撤单；server 以 `client_order_id` 幂等回放、
   同账户返回原记录、跨账户 400）」「只读账户视图（console 用；实盘/模拟标识与脱敏；mock 按已知 label
   查询——server 无枚举端点）」「`with_mock_only` / `find_order` / `list_orders_query` 用法」；
   `README.md` 示例；`CHANGELOG.md` `[Unreleased]`；不 bump 版本。

**不做什么**：
- 不改 server（`stock_broker_a_server` / `stock_broker_ft_server`）、不改 `ft_slicing` / `console` / 他仓。
- 不改既有公共方法签名/语义；不扩展统一 `types::OrderRequest` 或 `BrokerClient` trait 必需项；不改 `FtClient`。
- 不新增依赖；不改版本/`Cargo.lock`（仅新增源码）；不联网/不用真实凭证/不连真实 server；不部署/不 push/
  不 publish；不碰 THS 实盘参数（`live_enabled`、`control/*` 不调用）。
- 不做 `FtClient` 补全/route_key/0.5.0（M7）；不做 ft_server 只读子账户 API（待对端契约）；不做 server
  `/v1/mock/accounts` 枚举（跨仓）；不做 ft_slicing 重试调度/告警、console 页面（各属本仓）。

### 0.1 影响文件

- **影响文件**：
  - `src/client/a/mod.rs`
  - `src/client/a/types.rs`
  - `src/lib.rs`
  - `tests/a_mock_readonly.rs`（新增；如需测试目录文件）
  - `docs/a-client-api.md`
  - `docs/broker-a-mock-readonly-scoping.md`（plan 预写；todo **只读、不改**，列入清单以过 scope_check）
  - `README.md`
  - `CHANGELOG.md`

> 若需清单外文件（如 `Cargo.toml`、既有测试文件），先停下问 plan。`docs/evidence/M8.jsonl` 由 workflow 机器管理，不手写。
- **测试命令**：`cargo test --locked --all-features`
- **回归命令**：`cargo test --locked --all-features && cargo clippy --locked --all-targets --all-features -- -D warnings && cargo fmt --all -- --check`（`lane_merge` 合并后运行）

## 1. 任务

### T1 — `AClient::with_mock_only` 写门

- [ ] `AClient` 增加 builder `with_mock_only(mut self, enabled: bool) -> Self`（默认 `false`）；可加 `is_mock_only(&self) -> bool`。
- [ ] 开启时：`submit_order` 对 `request.mock != Some(true)` → `Error::InvalidRequest`，零 HTTP；`cancel_order` /
      `replace_order` 拒绝（`Error::InvalidRequest`，零 HTTP）。默认关闭时行为/请求字节不变。
- DoD：wiremock 断言 `server.received_requests().await` 为空；既有测试全绿。

### T2 — `submit_mock_order`

- [ ] `AClient::submit_mock_order(&self, account: Option<&str>, request: &OrderRequest) -> Result<Order>`：
      校验 `client_order_id` 非空、account 字符集 `[A-Za-z0-9_-]{1,32}`（空串视为 None）、`symbol` 非空、
      `price > 0`、`quantity > 0`；强制 `mock=true`、`dry_run=false`；设置 `account`；POST `/v1/orders`。
- [ ] wiremock：请求体断言 `mock:true`、`dry_run:false`、`account` 省略/给出；响应解析 `mock`/`account`/
      `status`/`failure`/`fill_price`；非法参数零 HTTP。

### T3 — 幂等查询与过滤查询

- [ ] `find_order(&self, client_order_id: &str) -> Result<Option<Order>>`：`Error::NotFound` → `Ok(None)`；
      其它错误透传。
- [ ] `AClient::list_order_records(&self, query: &ListOrdersQuery) -> Result<Vec<Order>>`：本地记录查询
      `GET /v1/orders` 带 `status`/`start`/`end`（**不发 `type`**）；无过滤时 `start=0`；字段名以 server
      `OrdersQuery` 为准；缺省不发送；裸数组响应解析。`ListOrdersQuery{status,start_ms,end_ms}`。
- [ ] `Order::{is_mock,is_terminal,was_accepted}` + 单元测试（含 `OrderState` 各态）。

### T4 — 只读账户视图

- [ ] `BrokerAAccountKind::{Live,Mock}`（`Serialize`/`Deserialize` 小写 `"live"`/`"mock"`）、
      `BrokerAAccountView` 与 `PositionView`（含 symbol/quantity/available/cost/last_price/market_value 的 Option 字段）。
- [ ] `live_account_view()`：`account` + `positions` + `health_info`；`kind=Live`；掩码 `account`；
      `halted`/`live_enabled`/`health_reason` 来自 `/v1/health`；`/v1/health` 失败时账户数据仍返回、健康字段
      `None`；账户/持仓失败必须 `Err`。
- [ ] `mock_account_view(label)`：`mock_account_for`；`kind=Mock`（serde `"mock"`）；注入 `label`；`cash`/`positions`/`equity`
      （缺价 None）/`updated_at_ms`；无写请求。
- [ ] `list_mock_accounts()`：`GET /v1/mock/accounts` → `Vec<BrokerAMockAccountSummary{account,cash,positions_count,updated_at_ms,extra}>`
      （wiremock 解析 `{"accounts":[...]}`、空数组、未知字段进 extra、401 映射）。
- [ ] 掩码口径：仅末 4 位，其余 `*`；空/短账号全 `*` 或 `None`；不输出原始完整账号、token、Cookie。
- [ ] wiremock：live/mock 视图字段断言、`kind` 标识、掩码、健康失败降级、mock 404 → `Err`、默认账户 label
      为空时 `label=None`。

### T5 — 测试与回归

- [ ] 新增 `tests/a_mock_readonly.rs`（或 `src/client/a/mod.rs` tests 模块内）覆盖 T1–T4。
- [ ] 回归：`cargo test --locked --all-features`、`cargo test --locked`、clippy `-D warnings`、fmt `--check`；
      既有请求字节测试保持绿。

### T6 — 文档

- [ ] `docs/a-client-api.md`：D165 mock 执行/重试幂等契约（「已受理」= `GET /v1/orders/{id}` 有本地记录，
      即使 Failed 也不重发；仅无记录/提交前网络失败 5min 后同 `client_order_id` 重试 1 次；跨日不补；mock
      成交后撤单被 server 400 拒；`?type=order|trade` 是同花顺实盘面板不含 mock，回执/对账必须用
      `get_order`/`list_order_records`）、`with_mock_only`、`submit_mock_order`、`find_order`、
      `list_order_records`、`list_mock_accounts`（M15 T2）、只读账户视图示例与掩码口径、`raw` 不透传、
      server 契约对齐注记（M15 T2 未上线前仅 wiremock）。
- [ ] `README.md` 示例；`CHANGELOG.md` `[Unreleased]`；注记「0.5.0 未发布；M8 不改版本」。

## 验收标准

- [ ] `cargo test --locked --all-features` 全绿（含新增 T1–T4 测试）
- [ ] `cargo test --locked` 全绿
- [ ] `cargo clippy --locked --all-targets --all-features -- -D warnings` exit 0
- [ ] `cargo fmt --all -- --check` exit 0
- [ ] wiremock 证明 mock-only 写门零 HTTP；`submit_mock_order` 请求体 `mock:true`/`dry_run:false`/`account` 正确
- [ ] `find_order` 仅 404→None、其它错误透传；`list_order_records` 查询串只带 `status`/`start`/`end`（不发 `type`，无过滤传 `start=0`）
- [ ] `live_account_view`/`mock_account_view` 输出含 `kind`（`"live"`/`"mock"`）、掩码生效、无敏感字段/无 `raw`、`equity` 缺价不编造；`list_mock_accounts` 解析 `{"accounts":[...]}` 并映射错误
- [ ] 既有公共 API/默认行为/请求字节零变化；未改清单外文件（`scope_check` PASS）

## 4. 证据命令（`evidence_run(M8)`）

```bash
cargo test --locked --all-features
cargo test --locked
cargo clippy --locked --all-targets --all-features -- -D warnings
cargo fmt --all -- --check
git diff --stat 3f8a15a..HEAD   # 或 lane base..HEAD，核对影响文件
```

## 5. 兼容性与回滚

- 兼容：纯新增类型/方法 + 默认关闭的 `mock_only`；既有调用方（ex_monitor/ft_slicing 0.4.x）零影响。
- 回滚：revert 本 M 提交即可；无运行时副作用。

## 6. 提交与交付

- `todo@broker_client` 在 lane 实现 → `milestone_complete(M8)` → `plan@broker_client` 验收 →
  `commit_request(repo="broker_client", milestone="M8", ...)` → main/user 批准 → `commit`（不 push）。
- 完成后 plan 汇总回报 main（含 API 清单、测试证据、跨仓缺口）。
