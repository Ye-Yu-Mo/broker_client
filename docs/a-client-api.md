# HTTP / WebSocket API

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

查询接口支持限流；超限返回 `429`。查询失败且本地有最近快照时，会降级返回缓存并在响应中标记 `from_cache: true` 与 `cached_at`；快照已过期时还会带 `stale: true`。客户端 `Cached<T>` 同时保留这三个标记（`stale: Option<bool>`，服务端未带该键时为 `None`）。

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

### 订单状态语义（`Order::state()`）

server 引擎的状态名与直觉**相反**：`Confirmed` = 已成交，`Filled` = 已报（未成或部成）。
`a::Order::state()` 同时接受本地记录的英文枚举和面板中文原文，返回 `OrderState`：

| 输入 | `OrderState` | 含义 |
|---|---|---|
| `Confirmed` | `Filled` | 已成交 |
| `Filled` | `Working` | 已报 / 未成（引擎把部成也并入 `Filled`） |
| `Pending` / `Filling` | `Pending` / `Filling` | 待报 / 报单中 |
| `Cancelled` | `Cancelled` | 已撤 |
| `Rejected` / `Failed` / `NeedManualReview` | 同名 | 拒绝 / 失败 / 需人工 |
| `已成` / `全部成交` / `完全成交` | `Filled` | 面板已成交 |
| `未成` / `未报` / `待报` / `已报` / `已申报` / `正常` | `Working` | 面板已报 |
| `部分成交` / `部成` | `PartiallyFilled` | 部成 |
| `已撤` / `已撤销` | `Cancelled` | 已撤 |
| `已废` / `废单` | `Void` | 废单 |
| `待撤` | `PendingCancel` | 待撤 |
| 未知 / 空串 | `None` | — |

`state()` 只读语义化，`status` 字段仍透传服务端原文，wire 契约不变。

### 统一视图

- 统一 `Account` 新增 `total_pnl` / `day_pnl`；`withdrawable` 已有。
- 统一 `Position.market_price` 在 A 转换中回退到 `last_price`（即 `current_price`）。
- 统一 `OrderStatus`：`order_no` 由 `contract_id` alias 填充；`created_at_ms` / `updated_at_ms` /
  `trading_day` / `order_date` / `order_time` 没有统一字段，转换时重新写回统一 `extra`，保持视图无损。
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
