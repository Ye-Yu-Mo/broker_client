# HTTP / WebSocket API

> last_verified: 2027-01-01（代码基线 `78d2a066`（M26 merge；其后仅 docs-only 提交，HEAD 以 `git log -1` 为准）；校验：`git log -1` + `PLAN.md` 状态；M26 收口核对：Debug 脱敏与 `default_headers` 保留键优先级已交付（lane `819c06be` → merge `78d2a066`；audit draw `20270101T073531Z-8607f7` BC-15/BC-16）；M15 收口：scoped cancel/replace 已交付（lane `6572b35` → merge `639dd669`；a_server M20 已收口 `48ff7ff`））
> 文档索引见 [`docs/index.md`](index.md)。

所有需要鉴权的接口通过请求头传递：

```http
Authorization: Bearer <token>
# 或
X-Auth-Token: <token>
```

## 版本

- 新接口统一使用 `/v1` 前缀，例如 `GET /v1/account`。
- 旧路径（`/account`、`/orders` 等）在过渡期继续可用，但建议新调用方迁移到 `/v1`。
- `/v1` 错误统一返回：
  ```json
  { "code": "error", "message": "...", "detail": {} }
  ```

## 只读接口

- `GET /v1/account`：资金账户，返回 `AccountFunds`
- `GET /v1/positions`：持仓列表；会自动切换到持仓面板后刷新；每项包含 `today_qty`（今仓）和 `yesterday_qty`（昨仓）
- `GET /v1/orders?type=order`：委托列表；会自动切换到委托面板后刷新
- `GET /v1/orders?type=trade`：成交列表；会自动切换到成交面板后刷新
- `GET /v1/orders?status=Confirmed`：本地订单记录按状态筛选
- `GET /v1/orders/{client_order_id}`：单笔本地订单记录
- `GET /v1/pnl`：当日盈亏/总盈亏
- `GET /v1/account/transactions`：资金流水/对账单
- `GET /v1/health`：结构化健康状态，包含同花顺在线、AX 权限、GUI 队列、最近刷新、最近操作、panic、审计可写性，以及 M12 分层诊断（`reason`/`reasons`/`probe`/`last_refresh_error`/`market_feed` 等）
- `GET /v1/health/live`：毫秒级存活探针，不触碰 AX、不读快照；只证明进程活着
- `GET /v1/metrics`：Prometheus 文本格式指标

查询接口支持限流；超限返回 `429`。查询失败且本地有最近快照时，会降级返回缓存并在响应中标记 `from_cache: true` 与 `cached_at`；快照已过期时还会带 `stale: true`。客户端 `Cached<T>` 同时保留这三个标记（`stale: Option<bool>`，服务端未带该键时为 `None`）。`cached_at` 在服务端是 **epoch 毫秒 JSON 数值**（`Option<u64>`）；客户端 `Cached<T>::cached_at` 与 `AEvent::QueryCacheHit::cached_at` 类型仍为 `Option<String>`，反序列化同时接受数值（归一为十进制字符串，如 `"1766400000000"`）与旧/异常字符串（原样保留，含 ISO-8601）；`null`/缺失为 `None`。

## 响应字段契约（B6 对齐）

A server 的 JSON 使用面板原名，客户端的 Rust 字段使用语义名。客户端通过 `#[serde(alias = ...)]`
读取服务端真实字段，并把原有 Rust 字段名保留为反序列化别名；**新增字段一律 `Option`，服务端不回显的
字段恒为 `None`**。以下 parity 表是客户端与 `stock_broker_a_server` 0.4.2 的验收依据。

### `GET /v1/account` → `AccountFunds` / 统一 `Account`

| server JSON | 语义 | 客户端字段 | 说明 |
|---|---|---|---|
| `total_asset` | 总资产 | `total_asset` | 同名 |
| `total_market_value` | 持仓市值 | `market_value` | `alias` |
| `cash_balance` | 现金余额 | `cash` | `alias` |
| `withdrawable` | 可取 | `withdrawable` | 新增 |
| `available` | 可用 | `available` | 同名 |
| `frozen` | 冻结 | `frozen` | 同名 |
| `total_pnl` | 累计盈亏 | `total_pnl` | 新增 |
| `day_pnl` | 当日盈亏 | `day_pnl` | 新增 |
| `raw` | 原始面板行 | `extra` | 审计用，不类型化 |

服务端当前不发送 `account` / `currency` / `updated_at`，这三个字段恒为 `None`。

### `GET /v1/positions` → `Position`

| server JSON | 语义 | 客户端字段 | 说明 |
|---|---|---|---|
| `total` | 股票余额 | `quantity` | `alias` |
| `available` | 可用余额 | `available_quantity` | `alias` |
| `cost` | 成本价 | `cost_price` | `alias` |
| `current_price` | 现价 | `last_price` | `alias` |
| `market_value` | 市值 | `market_value` | 同名 |
| `today_qty` / `yesterday_qty` | 今仓 / 昨仓 | 同名 | 同名 |
| `symbol` / `name` | 代码 / 名称 | 同名 | 同名 |
| `raw` | 原始行 | `extra` | 不类型化 |

`market_price` **不加 alias**：服务端不发这个键，统一转换使用
`market_price: position.market_price.or(position.last_price)` 回退到现价。
服务端当前不发送 `account` / `pnl` / `pnl_ratio` / `updated_at`，这些字段恒为 `None`。

### 委托 / 成交 / 本地订单

`GET /v1/orders?type=order`（面板委托，server `broker/orders.rs::Order`）：

| server JSON | 语义 | 客户端字段 | 说明 |
|---|---|---|---|
| `contract_id` | 合同号 | `order_no` | `alias`；不另设 `contract_id` 字段 |
| `filled_price` | 成交价 | `fill_price` | `alias` |
| `order_date` / `order_time` | 委托日期 / 时间 | `order_date` / `order_time` | 新增 |
| `status` | 状态原文（中文） | `status` | 保持原文 |
| `quantity` / `filled_quantity` / `price` / `symbol` / `name` / `side` | — | 同名 | 同名 |
| `raw` | 原始行 | `extra` | 不类型化 |

`GET /v1/orders/{id}`、`POST /v1/orders`、cancel/replace（本地 `OrderRecord`）：

| server JSON | 语义 | 客户端字段 | 说明 |
|---|---|---|---|
| `client_order_id` / `status` / `symbol` / `side` / `price` / `quantity` / `dry_run` / `mock` / `account` / `fill_price` / `filled_quantity` / `filled_at_ms` / `message` | — | 同名 | 同名 |
| `contract_id` | THS 合同号 | `order_no` | `alias` |
| `created_at_ms` / `updated_at_ms` | 创建 / 更新时间（epoch ms） | `created_at_ms` / `updated_at_ms` | 新增；旧 `created_at` / `updated_at` 保留但恒 `None` |
| `trading_day` | 交易日 `YYYY-MM-DD` | `trading_day` | 新增 |
| `failure` | 失败分类 `{code,message,retryable,retry_after_ms,detail}` | `failure` | 类型化 `OrderFailure`；无失败或缺省为 `None` |
| `cancel_requested_at_ms` / `cancel_status` / `cancel_message` / `cancel_attempt_count` | 撤单生命周期 | 同名 | 类型化 |
| `replace_requested_at_ms` / `replace_status` / `replace_message` / `replace_attempt_count` | 改单生命周期 | 同名 | 类型化 |
| `previous_price` / `previous_quantity` | 改单前价格 / 数量 | 同名 | 类型化 |
| `reason` | `CancelOrderResponse.reason` | `reason` | 类型化；`get_order` 无此键时为 `None` |
| `decision_ms` / `request_ms` / `quote_*` / `submit_*` / `fill_ms` / `book_*` | M7 前向埋点（provisional） | `extra` | 仍在 `extra`，本版不类型化 |

`cancel_*` / `replace_*` / `previous_*` / `reason` 已从 `extra` 提升为类型化字段；M7 前向埋点按原决定继续留在 `extra`。

`GET /v1/orders?type=trade`（成交面板，server `Trade`）：

| server JSON | 语义 | 客户端字段 | 说明 |
|---|---|---|---|
| `contract_id` | 合同号 | `order_no` | `alias` |
| `trade_date` / `trade_type` | 成交日期 / 类型 | `trade_date` / `trade_type` | 新增 |
| `trade_id` / `trade_time` / `symbol` / `name` / `side` / `quantity` / `price` / `amount` | — | 同名 | 同名 |
| `raw` | 原始行 | `extra` | 不类型化 |

### `GET /v1/pnl` → `Pnl`

| server JSON | 语义 | 客户端字段 | 说明 |
|---|---|---|---|
| `day_pnl` | 当日盈亏 | `today_pnl` | `alias` |
| `total_pnl` | 累计盈亏 | `total_pnl` | 同名 |

服务端当前不发送 `realized_pnl` / `unrealized_pnl` / `total_asset` / `updated_at`，这些字段恒为 `None`。

### `GET /v1/account/transactions` → `Transaction`

server（`src/state/store.rs::Transaction`）逐行返回：

| server JSON | 语义 | 客户端字段 | 说明 |
|---|---|---|---|
| `operation` | 业务类型（`买入` / `卖出` / …） | `transaction_type` | `alias` |
| `date` / `time` | 日期 / 时间 | `date` / `time` | 新增 |
| `name` | 证券名称 | `name` | 新增 |
| `quantity` / `price` | 数量 / 价格 | `quantity` / `price` | 新增 |
| `symbol` / `amount` / `balance` | 代码 / 金额 / 余额 | 同名 | 同名 |
| `raw` | 原始面板行 | `extra` | 不类型化 |

服务端**不发送** `transaction_id` / `remark` / `created_at`；这些字段为源码兼容保留，恒为 `None`。

### `GET /v1/health` → `Health`（M12 分层诊断）

`Health` 已类型化 server 的机读诊断字段（旧字段保持原样）：

| server JSON | 客户端字段 | 说明 |
|---|---|---|
| `reason` | `reason` | 单一原因，按优先级取第一个 |
| `reasons[]` | `reasons` | 本次全部命中项，同优先级排序 |
| `retryable` | `retryable` | 是否可稍后重试 |
| `recommended_action` | `recommended_action` | `none` / `unlock_screen` / `resume_panic` / `inspect_ths_gui` / `grant_accessibility` / `start_ths` / `check_audit_path` / `wait_startup` / `check_service` |
| `screen_locked` | `screen_locked` | `true` / `false` / `null` |
| `probe_timeout` | `probe_timeout` | AX 探针硬超时 |
| `probe{state,inflight_ms,last_ok_ms}` | `probe` | `state` = `ok` / `timeout` / `skipped_screen_locked` / `unknown` |
| `last_refresh_error{code,at_ms}` | `last_refresh_error` | 最近一次刷新失败（成功清空） |
| `gui_idle_ms` / `snapshot_age_ms` / `uptime_ms` | 同名 | 诊断数值；无值为 `null` |
| `market_feed{ok,reason,since_ms,last_checked_ms,samples}` | `market_feed` | M7 行情源健康，不参与 `status` |
| `live_enabled` / `last_gui_ok_ms` / `config_generation` | 同名 | 运行态 |

`reason` 优先级：
`ok` → `screen_locked` → `panic_latched` → `ax_probe_timeout` → `ax_permission_denied` →
`ths_offline` → `audit_unwritable` → `no_snapshot` → `degraded_other`。

**先读 `reason`，不要用布尔判据**：`ax_probe_timeout` 时 `ths_online` / `ax_permission`
都是 `None`，`bool(None)` 会把超时误判为“未授权 / 同花顺没运行”。

### `GET /v1/health/live` → `HealthLive`

毫秒级存活探针，**不触碰 AX、不读快照**；AX/GUI 卡死时它照样返回 `200`，深状态以
`GET /v1/health` 为准。客户端入口：`AClient::health_live()`。

| server JSON | 客户端字段 | 说明 |
|---|---|---|
| `status` | `status` | 恒为 `alive` |
| `pid` | `pid` | 进程号 |
| `version` | `version` | server 版本 |
| `started_at_ms` / `uptime_ms` | 同名 | 启动时刻 / 运行时长（ms） |
| `config_generation` | `config_generation` | 配置代次 |
| `screen_locked` | `screen_locked` | 锁屏状态 |
| `last_deep_probe_ok_ms` | `last_deep_probe_ok_ms` | 最近一次深探针成功时刻；从未成功为 `null` |
| `timestamp_ms` | `timestamp_ms` | 响应时间 |

### 订单状态语义（`Order::state()` / `Order::is_final()`）

server 引擎的状态名与直觉**相反**：live 路径 `Confirmed` = 已成交，`Filled` = 已报（未成或部成）；
mock 路径（`mock=true`）立即全额成交，wire `Filled` 即成交终态。`a::Order::state()` 同时接受
本地记录的英文枚举和面板中文原文，返回 `OrderState`：

| 输入 | `mock` | `OrderState` | 含义 |
|---|---|---|---|
| `Confirmed` | 任意 | `Filled` | 已成交（live 终态） |
| `Filled` | `false` / 缺省 | `Working` | live 已报 / 未成（引擎把部成也并入 `Filled`，非终态） |
| `Filled` | `true` | `Filled` | mock 立即成交（终态；wire `status` 原文仍为 `Filled`） |
| `Pending` / `Filling` | 任意 | `Pending` / `Filling` | 待报 / 报单中 |
| `Cancelled` | 任意 | `Cancelled` | 已撤 |
| `Rejected` / `Failed` / `NeedManualReview` | 任意 | 同名 | 拒绝 / 失败 / 需人工 |
| `已成` / `全部成交` / `完全成交` | 任意 | `Filled` | 面板已成交 |
| `未成` / `未报` / `待报` / `已报` / `已申报` / `正常` | 任意 | `Working` | 面板已报 |
| `部分成交` / `部成` | 任意 | `PartiallyFilled` | 部成 |
| `已撤` / `已撤销` | 任意 | `Cancelled` | 已撤 |
| `已废` / `废单` | 任意 | `Void` | 废单 |
| `待撤` | 任意 | `PendingCancel` | 待撤 |
| 未知 / 空串 | 任意 | `None` | — |

`state()` 只读语义化，`status` 字段仍透传服务端原文，wire 契约不变。

**additive `is_final`（M13-3）**：

- `a::Order` 新增 `is_final: Option<bool>`（`serde(default, skip_serializing_if)`）：a_server M16
  本地订单记录与 THS 面板行返回 bool；旧服务端缺省为 `None`（不落入 `extra`）。
- `Order::is_final()`：显式 `is_final: Some(v)` 直接返回 `v`（优先于 `status`/中文文案/mock 推断）；
  缺省按 `state()` fallback——终态集合为 `Filled`（`Confirmed`、mock `Filled`、面板 `已成`）、
  `Cancelled`（`已撤`）、`Void`（`已废`）、`Rejected`、`Failed`；live `Filled`（`Working`）及
  `Pending`/`Filling`/`PartiallyFilled`/`PendingCancel`/`NeedManualReview`/未知为空 → `false`。
- `Order::is_terminal()` 与 `Order::is_final()` 完全一致（既有 0.5.0 golden 结果不变：
  非 mock `Filled` 仍 `false`，`Confirmed` 仍 `true`）。`was_accepted()` 不变。
- 非布尔 `is_final` 按标准 serde 处理：`null` → `None`；字符串/数字/对象/数组 → 反序列化错误
  （不做隐式转换、不落入 `extra`）。
- `status_semantic` / `status_kind` 本 M 不类型化，继续透传在 `extra`。
- 完整映射矩阵、golden/负例、与 `trading_protocol` 差异及消费方提示见
  [`docs/m13-3-a-order-status-mapping.md`](m13-3-a-order-status-mapping.md)。

### 统一视图

- 统一 `Account` 新增 `total_pnl` / `day_pnl`；`withdrawable` 已有。
- 统一 `Position.market_price` 在 A 转换中回退到 `last_price`（即 `current_price`）。
- 统一 `OrderStatus`：`order_no` 由 `contract_id` alias 填充；`created_at_ms` / `updated_at_ms` /
  `trading_day` / `order_date` / `order_time` 没有统一字段，转换时重新写回统一 `extra`，保持视图无损。
- 统一 `OrderStatus.is_final: Option<bool>`（M13-3 additive）：A 转换始终回填为确定值
  （`order.is_final` 优先，否则按 `Order::is_final()` fallback）；TW/Ft 保持 `None` 且不序列化
  （不输出 `"is_final": null`，既有 JSON golden 不变）。
- 统一 `OrderStatus.failure: Option<OrderFailure>` 透传 A 的失败分类（`code`/`message`/
  `retryable`/`retry_after_ms`/`detail`）。
- 撤改单生命周期字段（`cancel_*` / `replace_*` / `previous_*` / `reason`）同样没有统一字段，
  转换时写回统一 `extra`。
- 以前读 `extra["total"]`、`extra["cash_balance"]`、`extra["contract_id"]` 等键的调用方应改用类型化字段。

## 写接口

### `POST /v1/refresh`

刷新同花顺账户快照并持久化。

### `POST /v1/notify/test`

发送飞书测试报警，便于验证 webhook 配置。无需请求体。

### `POST /v1/orders`

提交订单。请求：

```json
{
  "client_order_id": "unique-id",
  "symbol": "512100",
  "side": "buy",
  "price": 3.305,
  "quantity": 100,
  "dry_run": false
}
```

`dry_run=true` 只填表单不点确认。

`mock=true` 不提交真实委托：服务端向同花顺交易界面输入证券代码，读取界面上的买一/卖一，**仅用于判断此刻能否成交**（买看卖一、卖看买一；涨停/跌停/停牌等单边盘口只有一边有价时同样可以成交），**成交价取委托价**，并结算到服务端的模拟账户。`mock` 与 `dry_run` **互斥**，同时为 `true` 时服务端返回 `400`；客户端在 `AClient::submit_order` 里就提前拒绝，不发请求。

mock 下单可通过可选 `account` 字段指定结算到哪个模拟账户（字符集 `[A-Za-z0-9_-]{1,32}`，省略或为空 = 默认账户）。撮合执行与 HTTP 请求解耦：请求超时或客户端断开**不会**取消已被服务端接受的撮合，结果以 `GET /v1/orders/{client_order_id}` / 本地订单记录为准；服务端重启时会把残留的非终态 mock 单判为 `Failed`。

请求体的 `mock` 字段在 `false` 时**不发送**（服务端默认 `false`），因此不启用 mock 的调用方请求体与旧版本逐字节一致。

返回订单状态和消息。mock 成交的响应额外带：

| 字段 | 含义 |
|---|---|
| `mock` | `true` 表示这笔是模拟成交 |
| `account` | 这笔单结算到的模拟账户；实盘/未指定账户的响应为 `null` |
| `contract_id` | 模拟合同编号，形如 `MOCK-<ms>-<client_order_id>` |
| `fill_price` | 模拟成交价 |
| `filled_quantity` | 模拟成交量 |
| `filled_at_ms` | 模拟成交时间（epoch 毫秒） |

普通真实下单与 dry-run 响应里 `fill_price` / `filled_at_ms` 为 `null`。

### `POST /v1/orders/{client_order_id}/cancel`

撤单。请求体可选：

```json
{ "reason": "manual" }
```

### `POST /v1/orders/{client_order_id}/replace`

改单（改量/改价）。请求：

```json
{
  "action": "replace",
  "order_no": "12345",
  "new_price": 3.30,
  "new_quantity": 200,
  "dry_run": false
}
```

`new_price` 与 `new_quantity` 至少提供一个。当前同花顺自动化流程不支持直接“改单”，接口按“先撤原委托，再按新价格/新数量重新下单”实现；`dry_run=true` 只做请求校验，不实际撤单/下单。

## 熔断接口

### `POST /v1/control/panic`

触发熔断。所有新下单/撤单/改单被拒绝，只读接口仍可用。请求体可选：

```json
{ "reason": "发现异常" }
```

### `POST /v1/control/resume`

解除熔断，恢复交易写操作。

## 模拟账户（mock）

服务端维护一个或多个**按名隔离**的模拟账户（省略 `account` 时用默认账户），与同花顺真实账户完全隔离：`mock=true` 的订单和这两个接口都只碰模拟账户，不读取也不修改真实账户快照。模拟账户持久化在服务端，重启后仍在。

### `POST /v1/mock/init_account`

初始化模拟账户。请求：

```json
{
  "account": "factor_maker",
  "cash": 100000,
  "positions": [
    {
      "symbol": "518850",
      "quantity": 1000,
      "available_quantity": 1000,
      "average_cost": 9.0
    }
  ],
  "reset": false
}
```

`account` 可选：服务端按名字隔离模拟账户，字符集 `[A-Za-z0-9_-]{1,32}`，省略或为空串表示默认账户；不发送该字段时请求体与旧版本逐字节一致。

`positions` 与 `reset` 可省略。已有模拟账户时默认返回 `409`；只有显式 `reset=true` 才会覆盖现金和持仓。参数非法（现金为负、代码为空或重复、`available_quantity > quantity`）返回 `400`。

响应为模拟账户快照：

```json
{
  "cash": 100000.0,
  "positions": [
    {
      "symbol": "518850",
      "quantity": 1000.0,
      "available_quantity": 1000.0,
      "average_cost": 9.0
    }
  ],
  "created_at_ms": 1787910698040,
  "updated_at_ms": 1787910698040
}
```

初始化成功会推送 `mock.account_changed` 事件（见下方「[WebSocket](#websocket)」的事件清单）。

### `GET /v1/mock/account`

读取当前（默认）模拟账户，响应结构同上。尚未初始化时返回 `404`。

### `GET /v1/mock/account?account=<name>`

按名读取一个模拟账户，响应结构同上。`account` 为空时等同默认账户；名字不在 `[A-Za-z0-9_-]{1,32}` 内时客户端直接返回 `Error::InvalidRequest`，不发请求。账户不存在时返回 `404`。

客户端侧对应：

- `AClient::init_mock_account(&InitMockAccountRequest)` → `POST /v1/mock/init_account`
- `AClient::mock_account()` → `GET /v1/mock/account`
- `AClient::mock_account_for(account)` → `GET /v1/mock/account?account=<name>`

统一 `BrokerClient` 上三者分别对应 `init_mock_account` / `mock_account` / `mock_account_for`（TW 同签名）。A 的 `Order`/统一 `OrderStatus` 都有类型化 `account` 字段，可据此归因每笔 mock 单。两个接口的错误都会映射为 `Error::Api`（`code = "error"`），不会退化成看不到服务端消息的传输错误。

### `GET /v1/mock/accounts`（M15 T2，未上线）

服务端 M15 T2 拟新增只读枚举端点（当前线上 server 尚未提供，本仓仅用 wiremock 验证解析）：

```json
{
  "accounts": [
    { "account": "dca", "cash": 100000.0, "positions_count": 2, "updated_at_ms": 1787910698041 }
  ]
}
```

客户端 `AClient::list_mock_accounts()` → `Result<Vec<BrokerAMockAccountSummary>>`：解析
`{"accounts":[...]}` 并按 `account` 字典序排序；未知字段保留在 `BrokerAMockAccountSummary::extra`。
端点不存在时 404 原样映射为 `Error::Api`。

## broker-a 模拟盘执行（D165，`AClient`）

本组 API 面向定投拆单等「只走 broker-a 模拟盘」的调用方（`ft_slicing`），以及 console 的
只读账户展示。均为非破坏增量（M8 新增，随 `broker_client` 0.5.0 首次发布；0.5.0 已于 2026-12-31 发布，crates.io 0.5.0 / tag `v0.5.0` → `38ee702`）。

### D165 重试/幂等契约

- **仅提交前网络/未受理失败 5min 后幂等重试 1 次**；已受理后不重发；跨日不补发。
  `HttpClient` 对 POST 从不自动重试，重试调度由调用方（ft_slicing）控制。
- 「是否已受理」以 `find_order(client_order_id)` / `GET /v1/orders/{id}` 是否有本地记录判定；
  有记录（即使 `Failed`）就不重发。`find_order` **只有 404 返回 `Ok(None)`**，传输/超时/解码/非 404
  API 错误原样 `Err` —— 不得把不确定当不存在。
- server 以 `client_order_id` 幂等：同账户重发返回**原记录**（含已成交或已落盘的 `Failed` 记录，
  不重读盘口、不重复扣款/加仓）；跨账户复用同一 `client_order_id` 返回 `400`。
- mock 单受理后立即撮合为终态（`Filled` 或 `Failed`），**mock 成交后不可撤单/改单**
  （server 返回 `400`）。
- mock 单查询/对账必须读**本地订单记录**（`GET /v1/orders/{id}` 或 `list_orders_query`）；
  `GET /v1/orders?type=order|trade` 是**同花顺实盘面板**（不含 mock 单），不得用于对账。

### 客户端方法

```rust,no_run
use broker_client::{AClient, AOrderRequest, ClientConfig, ListOrdersQuery};

async fn demo() -> Result<(), broker_client::Error> {
    let client = AClient::new(ClientConfig::new("http://127.0.0.1:8787"))
        // 只允许 mock 写：非 mock submit 与所有 cancel/replace 在本地拒绝（零 HTTP）。
        .with_mock_only(true);

    // 参数校验 + 强制 mock=true / dry_run=false + 设置 account 后 POST /v1/orders。
    let order = client
        .submit_mock_order(
            Some("dca"),
            &AOrderRequest::new("dca-20261222-512690-1", "512690", "buy", 1.234, 200, false),
        )
        .await?;
    println!("mock={} terminal={} accepted={}", order.is_mock(), order.is_terminal(), order.was_accepted());

    // 幂等前置查询：只有 404 → None；其它错误透传。
    match client.find_order("dca-20261222-512690-1").await? {
        Some(existing) if existing.was_accepted() => { /* 不重发 */ }
        _ => { /* 可重试 */ }
    }

    // 对账：本地记录过滤查询（绝不发送 type=order|trade）；全缺省时发送 start=0。
    let records = client
        .list_orders_query(&ListOrdersQuery {
            status: Some("Filled".to_owned()),
            start_ms: Some(1_787_000_000_000),
            end_ms: None,
        })
        .await?;
    println!("{} local records", records.data.len());
    Ok(())
}
```

- `AClient::with_mock_only(bool)`（builder，默认 `false`）：开启后 `submit_order` 对
  `request.mock != Some(true)` 返回 `Error::InvalidRequest`，`cancel_order` / `replace_order`
  一律 fail-closed 返回 `Error::InvalidRequest`，**零 HTTP**。默认 `false` 时既有方法行为与请求体
  逐字节不变。`is_mock_only()` 可查询当前开关。
- `AClient::submit_mock_order(account, &OrderRequest)`：校验 `client_order_id` / `symbol` 去空白
  后非空、`price` 有限且 `> 0`、`quantity > 0`、`dry_run == false`、`account`（若给出）匹配
  `[A-Za-z0-9_-]{1,32}`（空串 = 默认账户并省略 `account` 字段）；忽略调用方请求里的 `mock` /
  `dry_run` / `account` 并强制为 `mock=true`、`dry_run=false`、规范化后的 `account`。
- `AClient::find_order(client_order_id) -> Result<Option<Order>>`：`GET /v1/orders/{id}`；
  `Error::Api{status:404}`（含 `{"error":...}` 与 `{code,message,detail}` 两种错误体）与
  `Error::Http{status:404}` → `Ok(None)`，其它错误透传。
- `AClient::list_orders_query(&ListOrdersQuery{status, start_ms, end_ms})`：
  `GET /v1/orders` 仅带 `status` / `start`（epoch ms）/ `end`（epoch ms），缺省字段不发送；
  三者全缺省时发送 `start=0` 以进入 server 本地记录分支；`status` 原样透传不做本地枚举校验。
- `Order::{is_mock,is_terminal,is_final,was_accepted}`：
  `is_mock` = `mock == Some(true)`；`is_final` 优先取服务端显式 `is_final`，缺省按「订单状态语义」
  fallback（`Confirmed`/`已废`/`Rejected`/`Failed` 等终态为 `true`；mock `Filled` 为 `true`；
  live `Filled` 仍为 `Working`，非终态）；`is_terminal` 与 `is_final` 恒等；
  `was_accepted` = 有非空 `status` 且语义状态不是 `Rejected`/`Failed`。
- A 股 `client_order_id` 路径编码保留 RFC 3986 unreserved 字符（`-`/`.`/`_`/`~` 不转 `%XX`），
  其余特殊字符（`/`、`?`、`#`、空格等）仍百分号编码。

### M88 模拟驻留订单（broker-a M17）

三个方法均要求 `AClient::with_mock_only(true)` 和显式模拟账户，例如 `dca`。账户去除首尾空白后
须符合 `[A-Za-z0-9_-]{1,32}`，空值和保留名 `default` 在发送 HTTP 前拒绝。三个方法均禁用
重定向，两个 POST 各只发送一次。

| 方法 | HTTP 行为 |
|---|---|
| `submit_resting_mock_order(&self, account: &str, request: &OrderRequest, parent_id: &str, daily_max_quantity: i64) -> Result<Order>` | `POST /v1/orders`，固定 `mock=true`、`dry_run=false`、`mock_execution=resting`，以显式账户覆盖请求内的账户。要求非空 COID 和标的、有限正价、正量，以及去除首尾空白后非空的 parent 和至少覆盖本单数量的 cap。 |
| `get_resting_mock_order(&self, account: &str, client_order_id: &str) -> Result<RestingMockOrder>` | `GET /v1/orders/{encoded_id}`，逐字核对 COID 和回执账户。404 和其它 HTTP/API/解码错误按原语义返回。 |
| `match_resting_mock_orders(&self, account: &str, symbol: &str, max_fill_quantity: Option<f64>) -> Result<Vec<RestingMockOrder>>` | `POST /v1/mock/match`，显式发送账户和去除首尾空白后的标的。可选上限须为有限正数，在本次 pass 内逐单应用。空 `orders` 表示零变更，任一回执记录不合规时整批返回错误。 |

下单回执须匹配 COID、委托标的和规范化后的 parent。M17 下单回执省略 `account`，服务端在订单锁内对
同键回放检查账户归属，调用方可用 typed GET 确认。下单、回读和撮合回执均须明确标记为模拟驻留，
并提供一致的状态、终态标志、累计成交量及逐笔合计。下单和回读均在本地拒绝空白 COID 及会被
URL 归一化的 `.` 和 `..`。M17 的 `Working`、`PartiallyFilled` 和 `Cancelled`
映射至同名 `OrderState`，`Confirmed` 映射至 `OrderState::Filled`。`RestingMockOrder` 提供
`state()`、`is_final()`、`filled_quantity`、`parent_id` 和逐笔 `fills`。每笔包含
`seq`、`price`、`quantity` 和毫秒时间 `filled_at_ms`，服务端可省略空 `fills`。
下单返回的 `Order` 可通过 `state()`、`is_final()` 和 `fills()` 读取这些状态和成交信息。

安全撤单/改单：a_server M20 已在同一订单锁内提供原子 scope 校验的
`POST /v1/orders/{id}/cancel` / `replace`，broker_client 以 M15 的
`cancel_resting_mock_order` / `replace_resting_mock_order` 接入（见下节「M15 驻留 mock scoped 撤单/改单」）。
mock-only 客户端对泛用 `cancel_order` / `replace_order` 仍零 HTTP 拒绝；M13 三入口不变。

在批准交付的本地 checkout 上，可用 `cargo test --offline --locked --features client-a --test a_mock_resting`
复现 wiremock 回归。该 checkout 的 crate 版本为 0.5.0。若需验证消费方，可在隔离 fixture 中以该
checkout 为 path dependency 并使用独立 lock。ft_slicing 的 crates.io 0.4.2 约束不匹配 0.5.0。

### M15 驻留 mock scoped 撤单/改单（broker-a M20）

a_server M20（`docs/mock-resting-scope-contract.md`）为 `POST /v1/orders/{client_order_id}/cancel` 与
`/replace` 增加 additive `scope` 对象：同一 `order_gate` 临界区内先校验目标（`mock=true`、`dry_run=false`、
`mock_execution="resting"` 及 `account`/`symbol`/`parent_id` 精确匹配）再撤/改，失败零变更；不带 `scope` 的
旧请求行为逐字不变。客户端封装如下（全部 additive，不改 `CancelRequest`/`ReplaceRequest` 序列化与 M13 三入口）：

| 类型/方法 | 说明 |
|---|---|
| `RestingMockScope { account, symbol: Option<String>, parent_id: Option<String> }` | 序列化为 `{"account":...,"symbol":...,"parent_id":...}`（`None` 省略；字段序 account→symbol→parent_id）。`from_account(account)` / `.with_symbol(s)` / `.with_parent_id(p)`；`validate()`：`account` 须为合法具名 mock 账户（trim 后 `[A-Za-z0-9_-]{1,32}`、非 `default`、原值无首尾空白）；`symbol`/`parent_id` 出现时非空白且无首尾空白。 |
| `ScopedCancelRequest { reason, scope }` | wire body `{"reason"?: "...", "scope": {...}}`（`reason=None` 省略）。 |
| `ScopedReplaceRequest { new_price, new_quantity, scope }` | wire body `{"new_price"?: ..., "new_quantity"?: ..., "scope": {...}}`（`None` 省略）；`validate()` 与 `ReplaceRequest::validate` 同规则。 |
| `AClient::cancel_resting_mock_order(account, client_order_id, scope, reason) -> Result<Order>` | `POST /v1/orders/{encoded_id}/cancel`。 |
| `AClient::replace_resting_mock_order(account, client_order_id, request, scope) -> Result<Order>` | `POST /v1/orders/{encoded_id}/replace`，由 `ReplaceRequest` 取 `new_price`/`new_quantity`（`action`/`order_no`/`dry_run` 不发送；`dry_run=true` 本地拒绝）。 |

**门禁（固定顺序，全部 `Error::InvalidRequest`、零 HTTP）**：`with_mock_only(true)`（否则消息含 `mock-only`）→
具名 `account`（同 M13，trim 规范化、拒绝空白与 `default`）→ `client_order_id` trim 非空且非 `.`/`..` →
`scope.validate()` → `scope.account == 规范化后的 account` →（replace）`request.validate()` 与 `dry_run == false`。
服务端 400/404/409 不会触发降级：不重试、不换键、不先 GET、不退回无 scope 请求。

**单跳写**：独立单跳客户端（不跟随重定向、不自动重试），每个调用恰好 1 次 POST；路径编码同 M13（`-`/`.`/`_`/`~`
字面保留，其余百分号编码）。新入口是 mock-only 路径，不要求 `with_live_writes`（该门禁默认仍关）。

**响应（`Order`）fail-closed 校验**（任一不满足 → `Error::Decode`，绝不返回未校验回执）：

| 校验项 | 规则 |
|---|---|
| `client_order_id` | 必须与请求精确一致 |
| `status` | 必须是 `Working`/`PartiallyFilled`/`Confirmed`/`Cancelled` 之一；cancel 只接受 `Cancelled`/`Confirmed`（终态） |
| `status_semantic`（`Order.extra`） | 必须存在并与 `status` 一一对应：`Working↔working`、`PartiallyFilled↔partially_filled`、`Confirmed↔filled`、`Cancelled↔cancelled` |
| `is_final` | 必须存在且等于语义终态（`Confirmed`/`Cancelled` true；`Working`/`PartiallyFilled` false） |
| `fills`（`Order.extra`，`Order::fills()`） | 缺席 → 空；出现须为数组，每项 `{seq,price,quantity,filled_at_ms}`，`seq` 从 1 连续递增，`price`/`quantity` 有限 `> 0` |
| replace `price`/`quantity`/`replace_status` | `price`/`quantity` 存在且有限 `> 0`；`replace_status == Some("confirmed")`；请求给出 `new_price` 时响应 `price` 必须相等，给出 `new_quantity` 时响应 `quantity` 必须相等（含同 payload 终态幂等回放 200） |

> **M20 成功响应形状（事实基准：a_server `src/engine/order.rs` `CancelOrderResponse`/`ReplaceOrderResponse`）**：
> cancel 200 返回 `{client_order_id, status, message, reason, contract_id, is_final, status_semantic, fills?}`；
> replace 200 返回 `{client_order_id, status, price, quantity, previous_price, previous_quantity, message,
> replace_status, contract_id, is_final, status_semantic, fills?}`。两者**不携带** `mock`、`dry_run`、
> `mock_execution`、`symbol`、`account`、`parent_id`、`filled_quantity`（这些只在 M17 的 Order-record 视图
> GET/match/submit 响应里），因此客户端不校验这些字段；`mock=true`/`dry_run=false`/`resting` 与
> account/symbol/parent_id 的原子校验由服务端在同一 `order_gate` 临界区保证，是唯一安全边界。
> **事实校正（broker-main 2027-01-01 确认）**：不要求 a_server 增加响应字段；客户端不可自证 `mock`/`resting`，
> 以服务端同锁校验为准；契约 `mock-resting-scope-contract.md` §8 第 3 列按此代码事实对齐。
> 响应 `Order` 的 `filled_quantity` 为 `None`，已成交量可从 `fills()` 逐笔读取。未知响应字段保留在 `Order.extra`。

**错误映射（`Error::Api{code,message,detail,status}` 原样保留；不吞 code/不重试）**：

| HTTP | code | `Error::class()` | 触发 / 调用方处置 |
|---|---|---|---|
| 400 | `cancel_scope_invalid` / `replace_scope_invalid` | `Validation` | scope 畸形（调用方 bug；不重试） |
| 404 | `not_found` | `NotFound` | scoped 路径订单不存在（legacy 无 scope 404 仍 `code="error"`） |
| 409 | `cancel_scope_mismatch` / `replace_scope_mismatch` | `IdempotencyConflict` | 目标非 resting mock 或 account/symbol/parent_id 不匹配（不重试、不降级无 scope） |
| 400 | `error` / `risk_rejected` / `daily_cap_exceeded` / `insufficient_cash` / `insufficient_position` | 依 M12 `Error::class()` | replace 既有校验 / 风控 / parent 上限 / 占用不足 |
| 5xx / 302·307 | — | `ServerError` / `Unknown` | `Error::Http`（或 API 错误）原样返回，仅 1 次请求、不跟随重定向 |

`tests/a_mock_resting_scope.rs` 为离线 wiremock 回归（`#![cfg(feature = "client-a")]` 自动发现）：
`cargo test --offline --locked --features client-a --test a_mock_resting_scope`。该 checkout 的 crate 版本为 0.5.0。

## M12 live 写门禁、部分成交 helper 与错误分级（D206）

### live 写门禁默认关（fail-closed，零 HTTP）

`AClient` 默认拒绝 live 写（D206：准备 ≠ 现在下真钱）：

- `with_live_writes(bool)`（builder，默认 `false`）、`with_live_approval(impl Into<String>)`、
  `live_write_gate_open() -> bool`：仅当 `live_writes == true` 且 approval id trim 后非空时为 `true`
  （空白/空串保持关闭）。
- `submit_order`：仅当请求为 live 写（`!request.mock && !request.dry_run`）且 gate 未开时返回
  `Error::InvalidRequest`（消息含 `live write gate` 与 `approval`），**零 HTTP**；mock、`dry_run=true`
  与 `submit_mock_order` 照常允许。
- `cancel_order` / `replace_order`：除既有 `mock_only` 拒绝外，总是要求 gate 打开，否则
  `Error::InvalidRequest` 零 HTTP（`replace_order` 的 `dry_run=true` 也无例外）。
- 既有 `with_mock_only(true)` 行为保持不变且优先：其拒绝消息含 `mock-only`，在 gate 检查之前触发；
  开启后非 mock submit 与全部 cancel/replace 仍零 HTTP 拒绝，mock submit 仍允许。
- 放行后请求体/路径/响应与原版本逐字节一致。

```rust
let live = AClient::new(ClientConfig::new("http://127.0.0.1:8787"))
    .with_live_writes(true)                 // 显式 opt-in（默认 false）
    .with_live_approval("approval-20261228"); // 非空 approval id
assert!(live.live_write_gate_open());
```

### 部分成交 / 余量 / 增量 helper（fail-closed）

- `Order::is_partially_filled() -> bool`：仅语义状态为 `OrderState::PartiallyFilled`
  （面板 `部分成交`/`部成`、resting mock `PartiallyFilled`）时为 `true`。live wire `Filled` 仍映射为
  `Working`（在途/可能部成），不靠 raw status 判断部成，请用余量/增量。
- `Order::filled_quantity_value() -> Option<f64>`：仅返回有限且非负的 `filled_quantity`；缺失/NaN/∞/负
  → `None`。
- `Order::remaining_quantity(ordered: f64) -> Option<f64>`：`ordered` 非有限或 `<= 0`、filled 非法或
  `filled > ordered` → `None`；否则 `Some(ordered - filled)`。
- `Order::filled_delta(previous: f64) -> Option<f64>`：`previous` 非有限/负、filled 非法或回退
  （`filled < previous`）→ `None`；否则 `Some(filled - previous)`。
- 不改变 `state()` / `is_final()` / `is_terminal()` / `was_accepted()` 既有语义（M10/M13 golden 不变）。
  live `Filled`（`Working`）非终态，`Confirmed` 终态；mock `Filled` 终态；面板文案遵循既有映射。

### 统一错误分级（`src/error.rs`）

- `ErrorClass` 13 类：`Validation`、`Authentication`、`Permission`、`NotFound`、
  `IdempotencyConflict`、`LimitExceeded`、`RouteError`、`RateLimited`、`ServerError`、`Timeout`、
  `Transport`、`Decode`、`Unknown`；`as_str()` 返回 snake_case
  （`validation`/`authentication`/`permission`/`not_found`/`idempotency_conflict`/`limit_exceeded`/
  `route_error`/`rate_limited`/`server_error`/`timeout`/`transport`/`decode`/`unknown`）。
- `Error::class()`：`InvalidRequest`→Validation；`Timeout`→Timeout；`Transport`→Transport；
  `Decode`→Decode；`WebSocket`/`InvalidUrl`/其余→Unknown；`Http{status}` 按 400 Validation、401
  Authentication、403 Permission、404 NotFound、409 IdempotencyConflict、422 RouteError、429
  RateLimited、5xx ServerError、其余 Unknown；`Api{code,status}` 优先按 code（大小写不敏感：
  `validation_error`/`invalid_request`、`auth_error`/`unauthorized`/`token_expire`、
  `write_not_approved`/`forbidden`、`not_found`、`idempotency_conflict`、`limit_exceeded`、
  `route_error`、`rate_limited`），未知 code 回退 `status`，仍未知 → `Unknown`。
- `is_retryable()`：仅 `Timeout`/`Transport`/`RateLimited`/`ServerError`（含已识别 code 的
  `Api{status: None}`，如 `rate_limited` → `true`）；既有 GET 重试语义保留，写请求仍**永不自动重试**。
- `is_ambiguous()`：`Timeout`/`Transport`/`Decode`/`ServerError`/`Unknown`；`is_definite()` 为
  `!is_ambiguous()`。不确定结果由调用方按原 `client_order_id` 查询对账。
- 不改变既有 `Error` 变体/字段/Display/HTTP 重试策略。

### 协议兼容与演练接口

- `replace_order`：`POST /v1/orders/{id}/replace`，请求体 `action=replace`/`order_no`/`new_price`/
  `new_quantity`/`dry_run`（`new_price` 与 `new_quantity` 至少一个）。服务端非原子实现（先撤后下）：
  成功后新委托以确定性键 `{client_order_id}-replaced` 提交，可用 `get_order("<id>-replaced")` 读取；
  mock 订单不支持改单（服务端 `400`，分类 `Validation`）。
- live `Filled` 为在途/可能部成（`Working`），`Confirmed` 为成交终态；mock `Filled` 为终态。
- 演练/只读入口（gate 关闭时也可用，纯只读或控制端点不受 live 写门影响）：
  `health()` / `health_info()`（`GET /v1/health`，含 `panic`/`live_enabled` 等诊断）、
  `health_live()`（`GET /v1/health/live` 存活探针）、`panic(reason)`（`POST /v1/control/panic`）、
  `resume()`（`POST /v1/control/resume`）；错误同样经 `class()` 分级（如 403 `write_not_approved`
  → `Permission`，503 → `ServerError`）。真实启用/演练执行须用户最终批准并走 ops 流程。

## M14 A 股 live typed 后续（`sync_order` / `fills[]` / `reconcile` / `health.live_gate`）

全部 additive，不改既有 `Order` 字段布局、`extra` 透传与 M12 门禁。对应服务端
`stock_broker_a_server` M18（`docs/live-20261228-contract.md` §1/§4/§6/§7、`docs/api.md`）。
消费方 `ft_slicing` M95 只依赖本客户端 typed API（D111，不裸 HTTP）。

### `POST /v1/orders/{client_order_id}/sync` → `AClient::sync_order`

只读刷新 live 订单状态并返回经校验的 `Order`（不点按钮、不撤改、不合成成交）。

**门禁顺序（固定，全部零 HTTP `Error::InvalidRequest`）**：

1. `with_mock_only(true)` → 消息含 `mock-only`（优先于 live gate，即使 gate 打开也拒绝；mock 单走
   `match_resting_mock_orders`）；
2. `!live_write_gate_open()` → 消息含 `live write gate` 与 `approval`（`with_live_writes(true)` 且
   approval id trim 非空才放行）；
3. `client_order_id` 校验：trim 后非空且不是 `.` / `..`。

**单跳 HTTP**：放行后仅发一次 `POST /v1/orders/{encode_path_segment(id)}/sync`，请求体 `{}`，
`Content-Type: application/json`；路径保留 `-` 字面（不编码成 `%2D`）。复用独立单跳客户端
（`redirect::Policy::none()`）：`302/307` 不跟随、收到即 `Err`；`5xx`/timeout 仅 1 次请求、不重试、
不换键、不降级为 GET。

**响应字段（a_server M18）与 fail-closed 校验**（任一不满足 → `Error::Decode`，绝不返回未校验回执）：

| M18 字段 | 客户端位置 | 校验规则 |
|---|---|---|
| `client_order_id` | `Order.client_order_id` | 必须存在且与请求精确一致 |
| `status_semantic` | `Order.extra["status_semantic"]`（`status_semantic_kind()`） | 必须存在、字符串、`OrderStatusSemantic::parse` 成功（精确 snake_case） |
| `is_final` | `Order.is_final` | 必须存在且等于 `status_semantic.is_final()`（仅 `filled`/`rejected`/`failed`/`cancelled` 为 true） |
| `mock` | `Order.mock` | 必须 `Some(false)`（缺失/`true` → 错误） |
| `dry_run` | `Order.dry_run` | 不得为 `Some(true)` |
| `symbol` | `Order.symbol` | 必须存在且 trim 非空 |
| `fills[]` | `Order.extra["fills"]`（`Order::fills()` → `Vec<OrderFill>`） | 缺省 → 空（契约空成交时省略，不伪造）；`null`/非数组 → 错误；每项必须有 `seq:u64`/`price:f64`/`quantity:f64`/`filled_at_ms:u64`，`seq >= 1` 且严格递增（重复/乱序 → 错误），`price`/`quantity` 有限且 `> 0`；非法项不静默跳过 |
| `filled_quantity` | `Order.filled_quantity` | `Some(q)` 须有限非负；空 fills 时须 `Some(0.0)` 或缺失，非空 fills 时缺失 → 错误；非空时与 `Σfills.quantity` 在 `max(1e-6, 1e-9·max(|sum|,|q|))` 内一致 |
| `fill_price` | `Order.fill_price` | 空 fills 时须为 `None`；非空 fills 时须 `Some(p)` 有限 `> 0`，与加权均价 `Σ(price·qty)/Σqty` 在 `1e-6·max(1,|p|)` 内一致 |
| `evidence`（M16/a_server M27–M29 additive） | `Order.extra["evidence"]`（`Order::sync_evidence()` / `Order::recovery_candidates()`） | 缺失/`null` → `None`（旧 payload 兼容）；存在则必须严格解析为 `SyncEvidence`（`recovery_candidates: Vec<RecoveryCandidate>` + `extra`），畸形（非对象、`recovery_candidates` 非数组/`null`、候选缺 `contract_id`/`trade_id`/`trade_date`/`trade_time` 或类型错）→ `Error::Decode`（即使调用方不读 evidence 也 fail-closed；仅 1 次 HTTP、不重试） |

- `OrderFill` 是既有 `RestingMockFill` 的类型别名（`{seq, price, quantity, filled_at_ms}`），不重复定义。
- 状态语义：live wire `Filled` → `OrderStatusSemantic::Working`/`OrderState::Working`（非终态）；
  `Confirmed` → `Filled`（终态）；`PartiallyFilled` → `PartiallyFilled`（M14 additive 英文映射）。
  `Order::status_semantic_kind()` 只读 `extra`，不把 `status_semantic` 移出 `extra`；缺失/非字符串/未知 → `None`。
- 重复 sync 同一映射到服务端累计值：每次重新解析，客户端不在本地累加 `fills()` 或 `filled_quantity`。
- 调用方用 `is_final()` / `state()` / `status_semantic_kind()` / `filled_quantity_value()` /
  `remaining_quantity(ordered)` / `filled_delta(previous)` / `fills()` / `fill_price`。
- **`evidence.recovery_candidates` typed 视图（M16，a_server M27/M29 additive；不改 `Order` 布局）**：
  - `SyncEvidence { recovery_candidates: Vec<RecoveryCandidate>, extra: Value }`
    （`recovery_candidates` 缺失 → 空；显式 `null`/类型错 → `Decode`；`extra` flatten skip null）。
  - `RecoveryCandidate { contract_id: String, price: Option<f64>, quantity: Option<f64>,
    trade_id: String, trade_date: String, trade_time: String, extra: Value }`；
    `price`/`quantity` 缺失或 `null` → `None`（类型错 → `Decode`）；`contract_id`/`trade_id`/
    `trade_date`/`trade_time` 必填字符串；未知键保留在候选 `extra`。
  - `Order::sync_evidence() -> Result<Option<SyncEvidence>>`：`extra["evidence"]` 缺失或 `null`
    → `Ok(None)`；存在 → 严格解析，畸形 → `Error::Decode`（`source` 含 `invalid sync receipt: malformed evidence`）。
  - `Order::recovery_candidates() -> Result<Vec<RecoveryCandidate>>`：`None` → 空；畸形向上传播 `Decode`。
  - `AClient::sync_order` 回执校验包含 evidence 解析：畸形 evidence 回执整单 `Decode`、仅 1 次 HTTP；
    旧 payload（无 `evidence`）行为与 M14 33 tests 不变。`evidence` 仍在 `Order.extra`（不提升为字段）。

**错误映射**（保留 `Error::Api{code,message,detail,status}` / `Error::Http` 原文；`ErrorClass` 沿用 M12）：

| HTTP / 场景 | 服务端 code | `Error` | `class()` |
|---|---|---|---|
| 401 | 任意 | `Api{status: Some(401)}` | `Authentication` |
| 403 | `live_disabled` / `symbol_not_allowed` / `market_closed` | `Api{status: Some(403)}` | `Permission` |
| 400 | mock 订单/`dry_run`/空 COID | `Api{status: Some(400)}` | `Validation` |
| 404 | 订单不存在 | `Api{status: Some(404)}` | `NotFound` |
| 409 | 幂等冲突 | `Api{status: Some(409)}` | `IdempotencyConflict` |
| 500 / 502 / 503 | 内部/执行失败/Unavailable | `Api{status: Some(5xx)}` | `ServerError` |
| timeout | — | `Timeout` | `Timeout` |
| 连接失败 | — | `Transport` | `Transport` |
| HTTP 2xx 但违反上表校验 | — | `Decode` | `Decode` |

### `GET /v1/reconcile?day=YYYY-MM-DD` → `AClient::reconcile(day)`

只读对账，**不受** live write gate 或 `with_mock_only(true)` 限制（gate 关闭时照常可调用），只发 GET、
无写副作用。

- **严格日期校验（零 HTTP）**：必须精确 `YYYY-MM-DD`（长度 10，位置 4/7 为 `-`，其余 ASCII 数字；不 trim，
  前后空白、URL 编码、时间戳、`YYYYMMDD` 均拒），且为真实公历日期（月 1..=12，日不超过当月天数，
  闰年 `%4==0 && (%100!=0 || %400==0)`，年份 `0001..=9999`）；非法 → `Error::InvalidRequest`
  （消息含 `invalid day` 与 `YYYY-MM-DD`）。不引入 `chrono` 等新依赖。
- **响应校验**：`ReconcileReport { day: Option<String>, ok: Option<bool>, diffs: Option<Vec<ReconcileDiff>>, evidence: Option<ReconcileEvidence>, extra }`；
  `ReconcileDiff { kind: String, symbol: String, local: f64, account: f64, extra }`（四项必填，缺失/类型错 → `Decode`）。
  `report.day` 若为 `Some(d)` 必须等于请求 `day`（不一致 → `Decode`）；`local`/`account` 非有限 → `Decode`；
  report 与 diff 的未知字段分别保留在各自 `extra`。未知 `kind` 保留原始字符串，不丢弃/不改名。
  report 的 `evidence` 缺失/`null` → `None`（旧 M18 payload 兼容）；存在则必须为对象，字段类型错
  （字符串/浮点/负 `snapshot_captured_at_ms`/负计数/非数组 `sources_used`/非对象）→ `Decode`（fail-closed）；
  `snapshot_age_ms = -1` 合法解析为 `Some(-1)`（非 `Decode`），由派生 `verified` 判 false。
- **`is_ok()` 语义（fail-closed，保持旧语义不变）**：仅当 `ok == Some(true)` **且** `diffs == Some([])` 时为 `true`；
  `ok` 缺失/`null`/`false`、`ok=true` 但 `diffs` 缺失/非空 → 一律 `false`。`diffs()` 返回切片，`None` → 空切片。
- `ReconcileDiffKind`：`PositionQuantity`（`position_quantity`）、`CashChange`（`cash_change`）、
  `Turnover`（`turnover`）、`BrokerActivityUnrecorded`（`broker_activity_unrecorded`）、
  `LocalFillUnmatched`（`local_fill_unmatched`）、`AccountCoverageMissing`（`account_coverage_missing`）、
  `SnapshotStale`（`snapshot_stale`）+ `parse(&str) -> Option<Self>` / `as_str()`（精确 snake_case；未知 → `None`，原始 `kind` 保留在 `ReconcileDiff.kind`）。

#### Reconcile `evidence` typed + 派生 `verified`（M16，a_server M27；109 定稿）

- **wire `evidence`（M27 additive）**：`ReconcileEvidence`（`Debug, Clone, Deserialize, PartialEq, Serialize`）：
  `snapshot_captured_at_ms: Option<u64>`、`snapshot_age_ms: Option<i64>`、`positions_available: Option<bool>`、
  `orders_available: Option<bool>`、`trades_available: Option<bool>`、`transactions_day_count: Option<u64>`、
  `trades_day_count: Option<u64>`、`positions_today_qty_available: Option<bool>`、
  `sources_used: Vec<String>`（缺失 → 空；未知取值如 `future_source` 原样保留、不置 false）、
  `extra: Value`（未知键原样保留；已知字段不重复进 `extra`）。逐字段 `#[serde(default)]` +
  `skip_serializing_if = "Option::is_none"`。
- **`verified` 是客户端派生（非 wire 字段；wire 伪造 `verified: true` 只留在 `report.extra`、不影响判定）**：
  `verified() == true` 当且仅当：
  `ok == Some(true)` **且** `diffs == Some([])`（缺失/非空/含未知 kind → false）**且** `evidence` 存在
  **且** 四个 `*_available == Some(true)` **且** `snapshot_captured_at_ms == Some(c), c > 0`
  **且** `snapshot_age_ms == Some(a), a >= 0, a <= max_snapshot_age_ms`。缺一即 `false`（旧 payload/缺失/`null`/`{}` → false）。
- **阈值单一来源**：`pub const DEFAULT_RECONCILE_MAX_SNAPSHOT_AGE_MS: u64 = 300_000;`（对应 a_server
  `query.reconcile_max_snapshot_age_ms` 默认值）。`verified()` 用默认阈值；调用方可配置
  `verified_with_max_snapshot_age_ms(max)`（`300_000` 通过、`300_001` 失败；自定义 `1000` 时 `1000` 通过、`1001` 失败）。
- **`is_authoritative_ok()` / `is_authoritative_ok_with_max_snapshot_age_ms(max)`**：仅 `verified` 为 `true` 时放行；
  建议调用方改用权威判定替代旧 `is_ok()`（旧 `is_ok()` 语义完全不变，仅看 `ok` + `diffs`）。
- **`reconcile_checked=false` 的 `exit!=0` + 告警属调用方/prewindow 层**（不在 typed 层实现）。
- `src/lib.rs` 在 `client-a` 下重导出 `ReconcileEvidence`、`DEFAULT_RECONCILE_MAX_SNAPSHOT_AGE_MS`、
  `SyncEvidence`、`RecoveryCandidate`。

| a_server 里程碑 | wire 变更 | broker_client typed |
|---|---|---|
| M27 | `GET /v1/reconcile` additive `evidence`；`diffs[].kind` 新增 4 种；sync `evidence.recovery_candidates` | `ReconcileEvidence`、`ReconcileDiffKind` 新变体、`ReconcileReport::{verified, is_authoritative_ok}`、`SyncEvidence`/`RecoveryCandidate`、`Order::sync_evidence`/`recovery_candidates` |
| M28/M29 | NMR sync 候选形状冻结（`contract_id`/`price`/`quantity`/`trade_id`/`trade_date`/`trade_time`；无候选 `[]`） | `RecoveryCandidate` 必填/可选字段与 `extra`；畸形 → `Decode` |
- **错误映射**：400 `invalid_day` → `Validation`；409 `screen_locked` → `Error::Api{code: "screen_locked",
  status: Some(409)}`（`class()` 沿用 M12 状态回退为 `IdempotencyConflict`，**消费方按 `code` 判断锁屏**，不改
  `error.rs`）；503 `account_read_empty` → `ServerError`；401 → `Authentication`；500 → `ServerError`。

### `Health.live_gate`（M18 additive typed）

- `Health.live_gate: Option<LiveGateStatus>`（`health_info()` 返回；`health()` 原始 `Value` 不变）：
  - `LiveGateStatus { live_enabled: Option<bool>, live_ready: Option<bool>, blocking_reasons: Vec<String>,
    extra: Value }`；逐字段 `#[serde(default)]`；缺失/`null` 的布尔保持 `None`（绝不默认 `false`/`true`），
    `blocking_reasons` 缺失 → 空；未知键保留在 `extra`（不提升为字段）；类型非法 → `Decode`。
  - `LiveGateStatus::is_ready()` 仅当 `live_ready == Some(true)` 时为 `true`。
  - 旧 payload 无 `live_gate`（或 `null`）→ `None`，既有 golden 不变。
  - `HealthLive`（`GET /v1/health/live`）**不变**，不携带 `live_gate`。
- 不合成、不打印任何 token/凭证值；`live_gate` 与启动自检仅含键名/原因。

### 与 a_server M18 对齐与 `ft_slicing` M95 用法

`OrderStatusSemantic` 9 变体与 M18 `status_semantic` 逐字对齐：`pending`、`filling`、`working`、
`partially_filled`、`filled`、`rejected`、`failed`、`cancelled`、`need_manual_review`；终态仅
`filled`/`rejected`/`failed`/`cancelled`（与 server `is_final_for_mock` 一致）。

```rust,no_run
use broker_client::{AClient, OrderStatusSemantic, ReconcileDiffKind};

async fn follow_up(
    client: &AClient,
    client_order_id: &str,
    day: &str,
) -> Result<(), broker_client::Error> {
    // 1) live 订单状态回执（单跳 POST，不重试不跟随重定向）。
    let order = client.sync_order(client_order_id).await?;
    match order.status_semantic_kind() {
        Some(OrderStatusSemantic::Filled) => {
            let _fills = order.fills(); // Vec<OrderFill>
            let _avg = order.fill_price;
        }
        Some(OrderStatusSemantic::PartiallyFilled) => {
            let _remaining = order.remaining_quantity(300.0);
            let _delta = order.filled_delta(0.0);
        }
        _ => {}
    }

    // 2) 只读对账（gate 关闭也可调用）。
    let report = client.reconcile(day).await?;
    if !report.is_ok() {
        for diff in report.diffs() {
            let _kind = ReconcileDiffKind::parse(&diff.kind);
            let _ = (&diff.symbol, diff.local, diff.account);
        }
    }

    // 3) 健康就绪（仅 live_ready == Some(true) 才 is_ready）。
    let health = client.health_info().await?;
    if let Some(gate) = health.live_gate.as_ref() {
        let _ready = gate.is_ready();
        let _reasons = &gate.blocking_reasons;
    }
    Ok(())
}
```

## 只读账户视图（console 用）

只读、无写请求、脱敏：不包含 `raw` 面板原文、token、Cookie 或完整物理账号。

```rust,no_run
use broker_client::{AClient, BrokerAAccountKind};

async fn demo(client: &AClient) -> Result<(), broker_client::Error> {
    // 实盘：GET /v1/account + /v1/positions + /v1/health（3 次只读）。
    let live = client.live_account_view().await?;
    assert_eq!(live.kind, BrokerAAccountKind::Live);
    println!("{:?}", live.masked_account_id); // 仅末 4 位，如 "********9012"

    // 模拟：GET /v1/mock/account?account=<label>（单次只读；None/空 = 默认账户，label=None）。
    let mock = client.mock_account_view(Some("dca")).await?;
    assert_eq!(mock.kind, BrokerAAccountKind::Mock);
    assert_eq!(mock.equity, None); // 模拟账户无行情价，不编造 equity

    // 服务端 M15 T2 枚举端点（未上线时 404 → Error::Api）。
    let _accounts = client.list_mock_accounts().await?;
    Ok(())
}
```

- `BrokerAAccountKind`：serde 小写 `"live"` / `"mock"`，显式区分实盘与模拟（server 响应无模式字段）。
- `BrokerAAccountView`：`kind`、`label`、`masked_account_id`、`cash`、`equity`、`positions
  (Vec<PositionView>)`、`updated_at_ms`、`as_of`、`halted`、`live_enabled`、`health_reason`。
- `live_account_view()`：`/v1/account` 或 `/v1/positions` 失败整体 `Err`（fail-closed）；
  `/v1/health` 失败时账户/持仓仍返回，`halted` / `live_enabled` / `health_reason` 为 `None`。
  `halted` 来自 health 的 `panic.panicked`。
- `mock_account_view(label)`：`label` 校验同 `mock_account_for`（非法 → `InvalidRequest` 零 HTTP）；
  server 不回显账户名，客户端注入规范化后的 `label`；`equity` 恒 `None`（缺价不编造）；
  404 映射为 `Error::Api`。server 当前**无** mock 账户枚举端点（M15 T2 未上线），console 需按
  已知 label 逐个查询。
- 掩码口径：账号长度 > 4 时保留末 4 位、其余替换为 `*`；长度 ≤ 4 时全 `*`；空/缺失为 `None`。

## WebSocket

`GET /v1/ws` 建立长连接，服务端推送事件：

```json
{ "type": "order.updated", "timestamp_ms": 1730000000000, "data": { ... } }
```

事件类型：

- `order.updated`：下单/撤单/状态变化
- `position.changed`：持仓变化
- `account.changed`：刷新后资金/账户变化
- `account.balance_changed`：余额变化
- `query.cache_hit`：查询降级返回缓存
- `replace.updated`：改单状态变化
- `order.no_mapping`：本地订单未找到合同编号映射
- `order.manual_review`：订单需要人工介入
- `risk.panic`：手动或自动熔断状态变化
- `health.changed`：健康状态变化
- `mock.account_changed`：模拟账户变化（初始化模拟账户、mock 成交结算后推送）
- `ws.lagged`：广播通道消费滞后，部分事件已被丢弃；`data.skipped` 为跳过的事件数量

> `ws.lagged` 意味着**订阅方已经漏事件了**，不是心跳。收到后应重新拉取账户/持仓/委托快照，而不是继续依赖增量推送。

### M21 传输层与 WebSocket 行为（BC-1/2/3/5/6/7）

- **共享 `HttpClient` 单跳、无传输层重试**：`HttpClient::new` 与 `single_hop` 共用同一 reqwest builder：
  `redirect::Policy::none()` + `retry(reqwest::retry::never())`。所有请求（含 A live `submit_order`/`cancel_order`/
  `replace_order`、mock/控制端点与 GET）**不跟随** `301/302/303/307/308`，收到即 `Error::Http { status, body }`；
  reqwest 内部不会重放任何请求（写 POST/DELETE 仍只有 1 次尝试；GET 的线性重试仅由客户端自己的 `config.retry` 循环执行）。
- **WebSocket 建连超时**：`connect_async` 外包 `tokio::time::timeout(ClientConfig.timeout, ...)`（默认 10s）；
  超时返回 `Error::Timeout`（`event_stream` 中以 `_connect_error` 事件呈现，之后按 `ws_max_reconnect_attempts`
  计数，耗尽发 `_stream_terminated`）。
- **WebSocket 鉴权**：按 `ClientConfig.auth_method` 发送 token 头（`Bearer` → `Authorization: Bearer <token>`；
  `XAuthToken` → `X-Auth-Token: <token>`），与 HTTP 层同源；a_server `ws_authorized` 两种都接受。
- **A 侧 keepalive / 读空闲**：`event_stream` 连接建立后每 **15s** 发 text `"ping"`（a_server 回 text `"pong"`）；
  text `"pong"` 帧仅作活性信号，**不会**作为业务事件转发（不产生 `_malformed`）。任何入站帧（含 pong/心跳）都刷新
  读空闲计时；**30s** 内未收到任何帧视为半开死链，发出
  `AEvent::Unknown { type_name: "_idle_timeout", data: "no WebSocket frame received for <N> ms", timestamp_ms: None }`
  （转统一 `BrokerEvent::Unknown` 原样保留 `type_name`），随后按既有重连/backoff 规则重连。既有事件名与类型
  （`_connect_error`/`_stream_terminated`/`ws.lagged` 等）不变；`_idle_timeout` 为 additive 事件名。
- **客户端侧写校验（零 HTTP）**：`submit_order`（live/mock/dry_run）在既有门禁后校验 `client_order_id`/`symbol`
  非空白、`price` 有限且 `> 0`、`quantity > 0`；`ReplaceRequest::validate` 除「至少一个字段」外校验
  `new_price` 有限且 `> 0`、`new_quantity > 0`；不合法返回 `Error::InvalidRequest`，不改变合法请求体字节。
- 已知 P2 backlog（本 M 未做，不排期）：TW WS resubscribe 首败即 break/毒化锁；FT typed 校验缺口与统一层丢
  `quantity_e8`；TW→`BrokerEvent` 重序列化改写 wire 负载；统一层缺 `UnifiedOrderState`（TW/FT `is_final` 恒 `None`）；
  错误码大小写/下划线归一与 TW 200 信封 code 映射。

## 配置 Debug 脱敏与默认请求头优先级（M26；BC-15/BC-16）

- **Debug 脱敏（BC-15）**：`ClientConfig` 手写 `Debug`，`token` 恒输出 `Some("***")`（任意 `Some(_)`，含空串）或 `None`；其余字段（`base_url`/`auth_method`/`timeout`/`retry`/`ws_*`/`user_agent`/`default_headers`）按原字段名正常输出。`token` 字段类型仍为 `Option<String>`（不加 `secrecy` 等依赖）。`HttpClient`、`AClient`、`TwClient`、`FtClient` 的 derive(Debug) 内嵌 `ClientConfig`，随之内嵌脱敏（`format!("{:?}", client)` 不会出现 token 明文）。TW `LoginRequest` 同步手写 `Debug`：`password`/`pfx_pass` 输出 `Some("***")`/`None`，`account`/`pfx_path` 正常（`Serialize` 请求体不变）。注意：`ClientConfig.default_headers` 的值在 `Debug` 中按原样输出，凭据请放 `token` 字段，不要把敏感值放进 `default_headers` 后打印配置。
- **默认请求头优先级（BC-16）**：`HttpClient` 用 `HeaderMap` 组装请求头——先按名（大小写不敏感，`HeaderName` 归一为小写）`insert` 用户 `default_headers`，再 `insert` 内置头（`user-agent` = `ClientConfig.user_agent`、`x-request-id` = 调用方传入或生成的 UUID、按 `ClientConfig.auth_method` 的 auth 头、有 body 时 `content-type: application/json`）。`HeaderMap::insert` 为 replace，因此**内置头胜出**：用户 `default_headers` 中与本次请求内置头同名（任意大小写，如 `Authorization`/`authorization`/`AUTHORIZATION`）的值被覆盖，每个保留键只发送 **1 条**；非冲突自定义头（如 `X-Custom`）原样保留。`token` 为 `None`/空串时不发内置 auth 头；无 body 时不发内置 `content-type`（用户未配置同名默认头时请求无 `content-type`）。`default_headers` 自身仍是 `HashMap<String, String>`；大小写变体的重复键按 `HeaderMap` 归并，最终值不确定（`HashMap` 迭代顺序）。非法 header 名/值在发送前返回 `Error::Transport`（零 HTTP、不 panic；错误消息只含 header 名不含值）。**WebSocket 握手**：按 `auth_method` 用 `headers_mut().insert` 写 auth 头（replace，无重复头），既有实现不把 `default_headers` 应用到 WS 握手（如需 WS 自定义头另立小 M）。
