# broker-a 模拟盘执行 + 只读账户视图 scoping（D165，2026-12-22）

> **SUPERSEDED（历史 scoping，2026-12-31 M20 标注）**：2026-12-22 只读 scoping 原文（M8 已交付；保留供追溯，不删改）。当前接口以 [`a-client-api.md`](a-client-api.md) 为准；跨仓缺口状态以各仓 PLAN/实测为准；索引见 [`docs/index.md`](index.md)。
> last_verified: 2026-12-31（代码基线 `142cc76`（其后仅 docs-only 提交，HEAD 以 `git log -1` 为准）；校验：`git log -1` + `PLAN.md` 状态；历史快照，未改写原文）
>
> 作者：plan@broker_client　性质：只读审计（未连真实 server、未下单、未部署）
> 依据：D165（root `4a37d86`）Q-root-113=A（ft_slicing「broker-a 模拟盘」经 broker_client →
> stock_broker_a_server mock 下单）与 Q-root-114=A（console 只读展示定投策略账户实盘+模拟盘等，经 typed client）。
> 事实基准：`broker_client` HEAD `3f8a15a`（0.4.2）；`src/client/a/{mod,types}.rs`；`docs/a-client-api.md`；
> `stock_broker_a_server` `docs/api.md` / `src/api/http.rs` / `src/engine/order.rs`；
> `stock_broker_ft_server` `src/http.rs` / `PLAN.md` M9/M13。

## 1. 现有客户端能力（AClient）

| 需求 | 现有入口 | 状态 |
|---|---|---|
| mock 下单（`mock=true`，成交价=委托价，结算到按名模拟账户） | `OrderRequest::mock(...)` / `OrderRequest::with_account` + `AClient::submit_order`（`mock && dry_run` 提前拒） | ✅ 已有；无「仅 mock」安全模式与便捷校验方法 |
| mock 账户初始化/读取 | `init_mock_account` / `mock_account` / `mock_account_for`（校验 `[A-Za-z0-9_-]{1,32}`，空名降级默认） | ✅ 已有；server 不回显 `account` 名；**无枚举端点** |
| 订单查询/幂等 | `get_order(client_order_id)`（404 为 `Err`）、`list_orders()`（仅 `type=order`） | ⚠️ 缺 `find_order → Option`；缺 `status`/`start`/`end` 过滤（server `OrdersQuery` 已支持） |
| 撤单/改单 | `cancel_order` / `replace_order` | ✅ 已有；**mock 成交后撤单被 server 拒**（`mock 订单已成交，不允许撤单`） |
| 失败分类 | `Order.failure: Option<OrderFailure>{code,message,retryable,retry_after_ms,detail}` | ✅ 已有 |
| 实盘账户/持仓 | `account()`、`positions()`、`pnl()`、`transactions()` | ✅ 已有（原始模型）；无「实盘/模拟」统一只读视图 |
| 健康/熔断 | `health_info()`（`live_enabled`/halted 等）、`health_live()`、`panic`/`resume` | ✅ 只读已有；写不涉及 |
| 重试 | `HttpClient`：POST/DELETE **不自动重试**，GET 可重试 | ✅ 符合「不重发」要求 |
| server 幂等 | `client_order_id` 在同账户返回原记录（不重复下单），跨账户 400；账户名在幂等判断前解析 | ✅ server 侧已有 |

## 2. 缺口（本仓 M8 覆盖）

1. **仅 mock 写门**：`AClient` 现有 `submit_order` 允许 `mock=false` 真实下单路径；ft_slicing broker-a 模拟
   适配必须不可能误发真实单。→ `with_mock_only(true)`（默认 `false` 保持兼容）：非 `mock==Some(true)` 的
   `submit_order` 直接 `InvalidRequest` 零 HTTP；`cancel_order`/`replace_order` 同理 fail-closed。
2. **typed mock 提交入口**：`submit_mock_order(account, request)` 校验 `client_order_id` 非空、account
   字符集、`mock=true`/`dry_run=false`、价格数量/标的正数非空，设置 `account` 后 POST `/v1/orders`。
3. **幂等前置查询**：D165 要求「提交前网络/未受理失败 5min 后幂等重试 1 次；已受理不重发；跨日不补」。
   客户端提供 `find_order(id) -> Result<Option<Order>>`（仅 404→None，其它错误透传，避免把不确定当不存在）
   与 `Order::{is_mock,is_terminal,was_accepted}`；重试调度本身在 ft_slicing。
4. **对账查询**：`list_orders_query(ListOrdersQuery{status,start_ms,end_ms})`（server 已有 `status`/`start`/`end`）。
5. **只读账户视图（console）**：`BrokerAAccountKind::{Live,Mock}` + `BrokerAAccountView`；
   `live_account_view()`（账户+持仓+health，掩码）与 `mock_account_view(label)`（kind=Mock、注入 label、
   equity 缺价不编造）。只读、无写请求、不返回 token/Cookie/完整物理账号。

## 3. 跨仓缺口（报 main；不在 broker_client M8 实现）

- **`stock_broker_a_server`**：只有 `GET /v1/mock/account?account=<name>`，**无 `GET /v1/mock/accounts` 列表**；
  console 展示「定投策略账户（模拟盘）」需要知道 label 清单（配置注入已知 label，或 server 补枚举端点）。
  另：`/v1/account` 的 `account` 字段可能带真实账号，客户端视图已掩码，console 不得直出。
- **`stock_broker_ft_server`**：现有 HTTP 仅 `GET /v1/health|accounts|account|positions|orders[/id]` 与
  `POST /v1/orders`、cancel；**无只读虚拟子账户/限额/母单子单/拆单子账户 HTTP 端点**（M9 虚拟子账户账本与
  M13 route_key 限额已提交，但未暴露只读 API）。console 展示「非凸模拟盘（含虚拟子账户）」「非凸拆单子账户」
  需 ft_server 先立只读端点契约（`/v1/subaccounts` 等）；届时 `FtClient` 在 M7 或后续 M 补 typed 方法。
- **`ft_slicing`**：broker-a 模拟盘执行适配（母单/子单/全天节奏、5min 幂等重试 1 次、告警）在其本仓 M；
  只依赖本仓 M8 的 `AClient` 新方法。
- **`console`**：Python 侧 typed 适配器/只读 API/页面在其本仓；本仓提供 Rust typed 模型/方法与字段口径。

## 4. 结论

新增 **M8**（仅客户端、非破坏增量、不改版本）：`with_mock_only`、`submit_mock_order`、`find_order`、
`list_orders_query`、`Order` 辅助、`BrokerAAccountKind`/`BrokerAAccountView` + `live_account_view`/
`mock_account_view`，wiremock 测试 + 文档。存量 **M7**（`FtClient` 补全 + 0.5.0 发布准备）保持 planned、
TODO 待细拆；建议 M8 合入后做 M7，0.5.0 一并覆盖 A 侧新增。
