# A 股客户端覆盖审计（AClient ↔ stock_broker_a_server）

> **SUPERSEDED（历史审计快照，2026-12-31 M20 标注）**：2026-12-11 只读审计原文（所列缺口已由 M3 等后续里程碑补齐；保留供追溯，不删改）。当前 A 客户端权威文档见 [`a-client-api.md`](a-client-api.md) 与 [`docs/index.md`](index.md)。
> last_verified: 2026-12-31（代码基线 `142cc76`（其后仅 docs-only 提交，HEAD 以 `git log -1` 为准）；校验：`git log -1` + `PLAN.md` 状态；历史快照，未改写原文）
>
> 日期：2026-12-11　作者：plan@broker_client　性质：只读审计（未连真实服务、未下单、未部署）
> 事实基准：`stock_broker_a_server/docs/api.md`（2026-12-11 读）+ server 源码
> `src/api/http.rs`、`src/engine/order.rs`、`src/engine/state.rs`、`src/broker/{funds,positions,orders}.rs`、
> `src/state/{store,mock}.rs`；客户端 `broker_client` HEAD（0.4.x，M1/M2 已验收）。
> 触发：用户要求「用 broker_client 全量接入 stock_broker_a_server（支持 mock 配置）」+
> `CLAUDE.md` §8「上下游服务先封装客户端」。

## 1. 结论

**不能算全量接入。** 文档列出的主要 HTTP 端点除 `GET /v1/health/live` 外都已封装，
WebSocket 12 种事件全部覆盖；但存在 **1 个缺失端点、1 类响应字段静默错位（B6 同类）、
1 组健康诊断字段未类型化、若干订单生命周期字段只落在 `extra`**。

- 主要写路径（下单/撤单/改单/refresh/panic/resume）与 mock 账户三件套已完整，请求体与文档一致。
- 缺口集中**只读侧**：`/v1/health/live`、M12 health 分层诊断、资金流水 `Transaction` 字段名、
  本地订单记录的 `failure` 分类。
- 全部缺口都可以用**非破坏增量**补齐：新增方法/新增 `Option` 字段/`serde(alias)`，
  不改已有方法签名、请求体字节和 trait 必需项。

结论：**需要 PLAN/TODO-M3，只补客户端**；不涉及 server、不部署。

## 2. 端点覆盖矩阵

| `docs/api.md` 端点 | 客户端入口 | 覆盖 | 备注 |
|---|---|---|---|
| `GET /v1/account` | `AClient::account`、trait `account` | ✅ | `Cached<AccountFunds>`，字段与 server 对齐（M2） |
| `GET /v1/positions` | `AClient::positions`、trait `positions` | ✅ | 字段别名对齐（M2） |
| `GET /v1/orders?type=order` | `AClient::list_orders` | ✅ | 支持裸数组与 `{data,from_cache,stale,cached_at}` 两种包装 |
| `GET /v1/orders?type=trade` | `AClient::list_trades` | ✅ | `Trade` 字段对齐 |
| `GET /v1/orders?status=...` | `AClient::orders_by_status` | ⚠️ | 路径/参数对；客户端不校验 status；server 对非法 status 会**返回全部记录**（静默） |
| `GET /v1/orders/{id}` | `AClient::get_order` | ✅ | `OrderRecord` 解析；`failure` 未类型化（见 §3.4） |
| `GET /v1/pnl` | `AClient::pnl` | ✅ | `day_pnl` alias → `today_pnl` |
| `GET /v1/account/transactions` | `AClient::transactions` | ❌ 字段错位 | 端点对，但响应字段名与 server 不符（见 §3.3） |
| `GET /v1/health` | `AClient::health`（`Value`）/ `health_info`（`Health`） | ⚠️ 部分 | M12 分层诊断字段全部落 `extra`（见 §3.1） |
| `GET /v1/health/live` | — | ❌ **缺失** | 无方法、无类型；`docs/api.md` 明确它是毫秒级存活探针 |
| `GET /v1/metrics` | `AClient::metrics` | ✅ | 原始 Prometheus 文本 |
| `POST /v1/refresh` | `AClient::refresh` | ✅ | |
| `POST /v1/mock/init_account` | `AClient::init_mock_account`、trait 同名 | ✅ | 支持 `account`/`reset`，与 server 一致 |
| `GET /v1/mock/account` | `AClient::mock_account` | ✅ | |
| `GET /v1/mock/account?account=` | `AClient::mock_account_for` | ✅ | 客户端先校验 `[A-Za-z0-9_-]{1,32}`，空名降级默认账户 |
| `POST /v1/orders` | `AClient::submit_order`、trait 同名 | ✅ | `mock`/`dry_run` 互斥提前拒绝；**不发 `X-Decision-Ms`**（见 §5） |
| `POST /v1/orders/{id}/cancel` | `AClient::cancel_order`、trait 同名 | ✅ | 可选 `reason` |
| `POST /v1/orders/{id}/replace` | `AClient::replace_order` | ✅ | 客户端校验 `new_price`/`new_quantity` 至少一个 |
| `POST /v1/control/panic` | `AClient::panic` | ✅ | |
| `POST /v1/control/resume` | `AClient::resume` | ✅ | |
| `GET /v1/ws`（legacy `/ws`） | `AClient::connect_ws` / `event_stream` | ✅ | 12 种事件全覆盖；未知事件透传；Bearer 头鉴权 |
| *（api.md 未列）* `POST /v1/notify/test` | `AClient::notify_test` | ✅ | server 路由存在 |
| *（api.md 未列）* `GET /v1/config` | — | 未封装 | 脱敏只读配置；**不在 `docs/api.md` 契约内**，M3 不做 |
| *（api.md 未列）* `GET /v1/orders?start/end` | — | 未封装 | server 支持本地记录时间范围过滤；**未写入 api.md**，M3 不做 |

## 3. 字段不符明细

### 3.1 `GET /v1/health`：M12 分层诊断未类型化（重要）

server（`src/api/http.rs::health`）实际返回的字段远多于 `a::Health` 已声明的：

| server JSON | 语义 | 客户端现状 |
|---|---|---|
| `reason` | 单一原因（`ok`/`screen_locked`/`panic_latched`/`ax_probe_timeout`/…） | 落 `extra` |
| `reasons[]` | 本次全部命中项（同优先级排序） | 落 `extra` |
| `retryable` | 是否可稍后重试 | 落 `extra` |
| `recommended_action` | `none`/`unlock_screen`/… | 落 `extra` |
| `screen_locked` | 锁屏（`true`/`false`/`null`） | 落 `extra` |
| `probe_timeout` | AX 探针超时 | 落 `extra` |
| `probe{state,inflight_ms,last_ok_ms}` | 探针状态 | 落 `extra` |
| `last_refresh_error{code,at_ms}` | 最近刷新失败分类 | 落 `extra` |
| `gui_idle_ms` / `snapshot_age_ms` / `uptime_ms` | 诊断数值 | 落 `extra` |
| `market_feed{ok,reason,since_ms,last_checked_ms,samples}` | M7 行情源健康 | 落 `extra` |
| `live_enabled` / `last_gui_ok_ms` / `config_generation` | 运行态 | 落 `extra` |

**后果**：`docs/api.md` §「健康分层诊断」明确警告「`ax_probe_timeout` 不等于未授权/THS 没运行，
客户端必须先读 `reason`，不要用 `bool(None)` 判定」；而类型化 `Health` 没有 `reason`，
调用方只能退回 `extra` 或误用 `ths_online.unwrap_or(false)`——正是契约禁止的用法。

### 3.2 `GET /v1/health/live`：完全缺失（重要）

server 返回：
`status, pid, version, started_at_ms, uptime_ms, config_generation, screen_locked,
last_deep_probe_ok_ms, timestamp_ms`。

它是「隧道断 vs 进程未起 vs AX 卡死」判据链的毫秒级探针（`docs/preflight-health-contract.md`），
客户端目前没有任何入口，watchdog/preflight 只能自己拼裸 HTTP。

### 3.3 `GET /v1/account/transactions`：`Transaction` 与 server 字段错位（B6 同类）

server（`src/state/store.rs::Transaction`）返回：

`date, time, symbol, name, operation, quantity, price, amount, balance, raw`

客户端 `a::Transaction` 声明：

`transaction_id, transaction_type, symbol, amount, balance, remark, created_at, extra`

| server JSON | 客户端 | 结果 |
|---|---|---|
| `operation` | —（`transaction_type` 无 alias） | 落 `extra`；`transaction_type` 恒 `None` |
| `date` / `time` | —（`created_at` 无 alias） | 落 `extra`；`created_at` 恒 `None` |
| `quantity` / `price` / `name` | — | 落 `extra` |
| `transaction_id` / `remark` | 客户端字段 | server 从不发送，恒 `None` |
| `symbol` / `amount` / `balance` | 同名 | ✅ |

**后果**：调用方按文档读 `transaction_type`/`created_at` 会静默拿到 `None`，
与 B6 资金/持仓问题的机制完全一样（`serde(default)` + flatten 不报错）。
`docs/a-client-api.md` 的 parity 表当前**根本没有资金流水一节**，也需补。

### 3.4 `GET /v1/orders/{id}` / `?status=`：`failure` 未类型化（重要）

server 的 `OrderRecord`（`src/engine/state.rs`）在 M7/T4/D52 增加了：

```json
"failure": { "code": "...", "message": "...", "retryable": true, "retry_after_ms": 30000, "detail": {...} }
```

客户端 `a::Order` 没有 `failure` 字段 → 整个对象落 `extra`。策略侧要判断
「盘口空是 `ths_loading` 可重试还是 `halted` 终态」必须直接挖 `extra["failure"]`，
与「上游先提供 typed 客户端」的目标不符。

### 3.5 订单生命周期字段只落在 `extra`

`a::Order` 已类型化 `client_order_id/status/symbol/side/price/quantity/filled_quantity/
mock/account/fill_price/filled_at_ms/dry_run/created_at_ms/updated_at_ms/trading_day/
order_date/order_time/message`。

server `OrderRecord` 仍发送、但客户端未类型化的稳定字段：
`cancel_requested_at_ms, cancel_status, cancel_message, cancel_attempt_count,
replace_requested_at_ms, replace_status, replace_message, replace_attempt_count,
previous_price, previous_quantity`；以及 `CancelOrderResponse.reason`、
`ReplaceOrderResponse.previous_*/replace_status`。

M7 前向埋点（`decision_ms/request_ms/quote_*/submit_*/fill_ms/book_bid1/book_ask1/price_delta`）
按 M2 的决定**保留在 `extra`**（provisional），M3 不追。

### 3.6 已对齐、无需改动的部分

`AccountFunds`、`Position`、`Order`（除上述）、`Trade`、`Pnl`、`MockAccount`、
`MockPosition`、`InitMockAccountRequest`、`OrderRequest`（body）、`CancelRequest`、
`ReplaceRequest`、`RefreshResponse`、`NotifyTestResponse`、12 种 WS 事件 —— 与 server 当前 JSON 一致。
`Cached<T>` 正确保留 `from_cache/stale/cached_at`（裸响应与 `{data:...}` 包装都支持）。

## 4. 现有测试覆盖

`src/client/a/mod.rs` 的 wiremock 用例已覆盖：account/positions/pnl/transactions 路径、
orders 三种查询、get_order（含 URL 编码）、refresh/notify/submit（dry_run/mock/failure body）、
cancel/replace/panic/resume、mock 三件套与错误映射；`ws.rs` 覆盖 12 事件与重连。

缺口：
- 没有 `/v1/health/live` 用例；
- 没有 M12 完整 health JSON（`reason/reasons/probe/...`）解析用例；
- `transactions` 用例只喂了客户端自己的字段名，**没有喂 server 真实字段**，所以错位没被发现；
- 没有 `failure` 分类解析用例；
- README 没有 mock 配置示例（base_url + token + account），也没有编译检查。

## 5. 契约边界与已知取舍

- **不连真实服务**：M3 全部用 wiremock（`src/client/a/mod.rs` 现有模式）+ `tests/unified.rs`。
- **不改请求体**：`OrderRequest` 序列化保持 0.4.1 逐字节一致（M1/M2 已锁）。
- **不加 trait 必需方法**：`health_live` 只做 `AClient` 固有方法；统一 `BrokerClient` 不动签名，
  health 新字段以 `Option` 追加。
- **`X-Decision-Ms` 暂不做**：server 支持可选的每单决策时间戳头，但它是 M7 provisional
  前向埋点，且客户端 HTTP 层没有 per-request header 入口；M3 明确列为非目标，避免把
  provisional 字段锁进稳定 API。
- **`GET /v1/config`、`orders?start/end` 不做**：未写入 `docs/api.md` 契约，等 server 补文档。

## 6. 建议

开 **M3「A 客户端全量接入补齐」**（TODO-M3），只做增量：
`health_live` + M12 health 类型化 + `Transaction` 字段对齐 + `failure` 类型化 +
订单生命周期字段类型化 + 上述契约测试 + README mock 示例/parity 表。
不改已有接口、不改请求体、不改 TW、不 bump 版本、不部署。详见 `PLAN.md` §6 M3 与 `TODO-M3.md`。
