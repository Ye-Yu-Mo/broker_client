# Client API 文档

> last_verified: 2027-01-01（代码基线 `78d2a066`（M26 merge；其后仅 docs-only 提交，HEAD 以 `git log -1` 为准）；校验：`git log -1` + `PLAN.md` 状态；M26 收口核对：§1.1.1 Debug 脱敏与 `default_headers` 保留键优先级已交付（lane `819c06be` → merge `78d2a066`；BC-15/BC-16）；M21 核对）
> 文档索引见 [`docs/index.md`](index.md)。

本文档面向接入 stock-broker-tw-server 的客户端开发者，覆盖 HTTP API 与 WebSocket 推送。

- 服务默认地址：`http://127.0.0.1:8000`
- 默认认证：`Authorization: Bearer <api_token>`
- 如果服务端未配置 `api_token`，则不需要认证头。

## 1. 通用说明

### 1.1 请求头

| Header | 必填 | 说明 |
|---|---|---|
| `Authorization` | 视配置 | `Bearer <api_token>` |
| `Content-Type` | POST 必填 | `application/json` |
| `X-Request-ID` | 可选 | 请求追踪 ID，会写入审计日志 |

### 1.1.1 Debug 脱敏与 `default_headers` 保留键优先级（M26；BC-15/BC-16）

- **Debug 脱敏（BC-15）**：`ClientConfig` 手写 `Debug`，`token` 恒输出 `Some("***")`/`None`（字段类型仍 `Option<String>`，无新依赖）；`TwClient`/`HttpClient` 等内嵌 `ClientConfig` 的 `Debug` 随之内嵌脱敏，不会输出 token 明文。TW `LoginRequest` 手写 `Debug`：`password`/`pfx_pass` 输出 `Some("***")`/`None`，`account`/`pfx_path` 正常（序列化请求体不变）。`default_headers` 的值在 `Debug` 中按原样输出，不要把敏感值放进去（认证用 `token`）。
- **默认请求头优先级（BC-16）**：`HttpClient` 用 `HeaderMap` 先 `insert` 用户 `default_headers`（名称大小写不敏感、`HeaderName` 归一），再 `insert` 内置头（`user-agent`、`x-request-id`、按 `auth_method` 的 auth 头、有 body 时 `content-type: application/json`）；`insert` = replace → **内置头胜出**，同名保留键恰 1 条（用户写 `Authorization`/`authorization` 都会被 `config.token` 的 `Bearer` 值覆盖）；非冲突自定义头（如 `X-Custom`）保留；无 body 时不发内置 `content-type`；非法 header 名/值在发送前返回 `Error::Transport`（零 HTTP，错误消息不含 value）。`default_headers` 中大小写变体重复键按 `HeaderMap` 归并、最终值不确定（`HashMap` 迭代顺序）。
- **WebSocket 握手**：按 `auth_method` 用 `HeaderMap::insert` 写 auth 头（replace，无重复头）；既有实现不把 `default_headers` 应用到 WS 握手（仅 HTTP 请求生效；如需另立小 M）。

### 1.2 响应格式

成功响应统一为：

```json
{
  "code": 0,
  "message": "ok",
  "data": { }
}
```

失败响应使用 FastAPI/HTTPException 格式：

```json
{
  "detail": {
    "code": "ERROR_CODE",
    "message": "错误说明",
    "detail": { }
  }
}
```

### 1.3 常见错误码

| HTTP | code | 含义 |
|---|---|---|
| 401 | `UNAUTHORIZED` | 缺少或错误的 token |
| 400 | `INVALID_REQUEST` / `INVALID_DATE` / `MAX_PER_REQUEST_EXCEEDED` 等 | 请求参数错误 |
| 404 | `ORDER_NOT_FOUND` | 订单不存在 |
| 409 | `IDEMPOTENCY_CONFLICT` | `client_order_id` 已被不同操作使用 |
| 429 | `RATE_LIMITED` | 触发限流 |
| 502 | `QUERY_ERROR` / `SUBSCRIBE_FAILED` / `ORDER_REJECTED` 等 | 元大接口调用失败 |
| 503 | `CIRCUIT_OPEN` | 熔断开启，写接口暂时不可用 |

## 2. 健康与监控

### 2.1 健康检查

```
GET /health
```

无需认证。示例响应：

```json
{
  "status": "ok",
  "adapter_ready": true,
  "login_status": true,
  "event_queue_size": 0,
  "audit_enabled": true,
  "audit_file": null,
  "version": "0.1.0",
  "environment": "UAT",
  "panic": false,
  "circuit_breaker_open": false,
  "circuit_breaker": {
    "name": "yuanta",
    "state": "closed",
    "is_open": false,
    "consecutive_failures": 0,
    "failure_threshold": 5,
    "cooldown_seconds": 30.0,
    "last_error": null,
    "last_failure_at": null,
    "rejections": 0
  },
  "last_failure": null,
  "last_recovery": {
    "status": "ok",
    "unfinished_before": 0,
    "unfinished_after": 0,
    "reconciled": true,
    "unresolved_orders": 0,
    "unresolved_stock_orders": 0
  }
}
```

### 2.2 Prometheus 指标

```
GET /metrics
```

无需认证。客户端一般不需要调用，运维可通过该端点观察：

- `http_requests_total`
- `rate_limited_total`
- `circuit_breaker_state`
- `circuit_breaker_opens_total`
- `circuit_breaker_rejections_total`

## 3. 会话管理

### 3.1 登录

```
POST /api/v1/session/login
```

请求体可选；缺省使用服务端配置的账号。

```json
{
  "account": "S98875005091",
  "password": "your-password",
  "pfx_path": "/path/to/cert.pfx",
  "pfx_pass": "your-pfx-password"
}
```

响应：

```json
{
  "code": 0,
  "message": "ok",
  "data": {
    "login": {
      "login_list": [
        {
          "account": "S98875005091",
          "name": "測試用戶",
          "investor_id": "A123456789"
        }
      ]
    },
    "account": "S98875005091",
    "name": "測試用戶",
    "investor_id": "A123456789"
  }
}
```

### 3.2 登出

```
POST /api/v1/session/logout
```

### 3.3 查询会话状态

```
GET /api/v1/session/status
```

## 4. 账户与查询

所有查询接口均可选传 `account`；缺省使用服务端默认账户。

| 方法 | 路径 | 说明 |
|---|---|---|
| GET | `/api/v1/positions` | 库存/持仓 |
| GET | `/api/v1/account/balance` | 银行余额 |
| GET | `/api/v1/account/settlement` | 交割金额 |
| GET | `/api/v1/pnl/unrealized?market_type=TWSE&stk_code=2330` | 未实现损益 |
| GET | `/api/v1/pnl/realized?start_date=2026/01/01&end_date=2026/01/31` | 已实现损益 |
| GET | `/api/v1/pnl/reversal` | 反向损益，`re_gain_loss` 可传 JSON 字符串 |
| GET | `/api/v1/reports/real` | 实时回报 |
| GET | `/api/v1/reports/real-merge` | 合并回报 |
| GET | `/api/v1/reports/order-trade?notshow_cancel=false` | 委托/成交回报 |

示例：

```bash
curl -H "Authorization: Bearer test-token" \
  "http://127.0.0.1:8000/api/v1/positions?account=S98875005091"
```

## 5. 行情

### 5.1 订阅行情

```
POST /api/v1/quotes/subscribe
```

请求体：

```json
{
  "type": "five_tick",
  "symbols": ["2330", "2885"],
  "account": "S98875005091",
  "market_type": "TWSE",
  "index_flag": 7
}
```

`type` 支持：

| type | 对应元大订阅 |
|---|---|
| `watchlist` | SubscribeWatchlist |
| `watchlist_all` | SubscribeWatchlistAll |
| `five_tick` | SubscribeFiveTickA |
| `stock_tick` | SubscribeStockTick |
| `market_info` | SubscribeMarketInformation |
| `stock_info` | SubscribeStockInformation |

`index_flag` 主要用于 `watchlist`，相同股票不同 `index_flag` 会作为不同订阅保存。

### 5.2 取消订阅

```
POST /api/v1/quotes/unsubscribe
```

请求体与订阅相同。

### 5.3 查看已订阅

```
GET /api/v1/quotes/subscribed?source=local
GET /api/v1/quotes/subscribed?source=broker
GET /api/v1/quotes/subscribed?source=both
```

- `source=local`：默认，返回本地 SQLite 订阅清单。
- `source=broker`：调用元大 `GetQuoteList` 返回券商端实际已订阅清单。
- `source=both`：同时返回本地与券商端清单。

### 5.4 行情查询

| 方法 | 路径 | 说明 |
|---|---|---|
| GET | `/api/v1/quotes/snapshot?stk_code=2330&market_type=TWSE` | 报价快照 |
| GET | `/api/v1/quotes/ticks?stk_code=2330&market_type=TWSE&last_count=20` | 分时明细 |
| GET | `/api/v1/quotes/classify-price?stk_code=2330&market_type=TWSE` | 分价量 |
| GET | `/api/v1/quotes/kline?stk_code=2330&start_date=2026/01/01&end_date=2026/01/31` | K 线 |
| GET | `/api/v1/stocks/info?stk_code=2330&market_type=TWSE` | 个股资讯 |

## 6. 交易

### 6.1 委托下单 / 撤单 / 改价 / 改量

```
POST /api/v1/orders/stock
```

统一入口，通过 `action` 区分操作。

#### 新单

```json
{
  "client_order_id": "C001",
  "action": "new",
  "account": "S98875005091",
  "stk_code": "2330",
  "side": "B",
  "price": 500.0,
  "quantity": 10,
  "time_in_force": "ROD",
  "price_flag": "LIMIT"
}
```

`mock` 是可选字段，缺省 `false`。`mock=true` 走服务端离线撮合：不登录元大、不调用 Spark API，按服务端配置的盘口（默认 `bid1=99.0`、`ask1=101.0`）全量成交，并结算到独立的 `MOCK-` 模拟账户。`mock=true` 只能使用 `MOCK-*` 账户，`mock=false` 不能用 `MOCK-*` 账户，违反任一条服务端返回 `400`。

客户端用 `OrderRequest::with_mock(true)` 开启；不开启时该字段**不进入请求体**，请求字节与旧版本完全一致。

`ap_code` 也是可选字段，缺省为 `REGULAR`。建议使用语义值而不是元大 SDK 的旧数字：

| `ApCode` | 请求值 | 兼容旧数字 | 含义 |
|---|---|---:|---|
| `ApCode::Regular` | `REGULAR` | `0` | 整股 |
| `ApCode::OddLot` | `ODD_LOT` | `2` | 零股 |
| `ApCode::IntradayOddLot` | `INTRADAY_ODD_LOT` | `4` | 盘中零股 |
| `ApCode::AfterHours` | `AFTER_HOURS` | `7` | 盘后交易 |

```rust
use broker_client::{ApCode, OrderRequest};

let order = OrderRequest::new(
    "C-ODD", "S98875005091", "2330", "B", 500.0, 1, "ROD", "LIMIT",
)
.with_ap_code(ApCode::OddLot);
```

客户端始终把 `ApCode` 序列化为语义字符串；反序列化时同时接受语义字符串和旧数字 `0/2/4/7`。不调用 `with_ap_code` 时字段不进入请求体，由服务端使用 `REGULAR` 默认值，因此既有调用行为与请求字节均不变。

#### 撤单

```json
{
  "client_order_id": "C002",
  "action": "cancel",
  "account": "S98875005091",
  "order_no": "H00001",
  "trade_date": "2026/08/28",
  "stk_code": "2330",
  "side": "B"
}
```

#### 改价

```json
{
  "client_order_id": "C003",
  "action": "replace",
  "account": "S98875005091",
  "order_no": "H00001",
  "stk_code": "2330",
  "side": "B",
  "new_price": 510.0
}
```

#### 改量

```json
{
  "client_order_id": "C003",
  "action": "replace",
  "account": "S98875005091",
  "order_no": "H00001",
  "stk_code": "2330",
  "side": "B",
  "new_quantity": 20
}
```

> 注意：`replace` 不允许同时传 `new_price` 和 `new_quantity`，否则返回 `REPLACE_BOTH_FIELDS_UNSUPPORTED`。
> 客户端将取消/改单请求体按 `order_no`/`trade_date` 在前的文档顺序序列化；错误 400 映射为
> `Error::Api { code: "REPLACE_BOTH_FIELDS_UNSUPPORTED", status: Some(400) }`，分类 `Validation`。

**live write gate（M12 / D206，默认关）**：`POST /api/v1/orders/stock` 由 `TwClient::submit_stock_order`
及 `cancel_order`/`replace_price`/`replace_quantity` 统一走门禁：

- `with_live_writes(bool)`（builder，默认 `false`）、`with_live_approval(impl Into<String>)`、
  `live_write_gate_open() -> bool`：仅 `live_writes == true` 且 approval id trim 后非空才为 `true`。
- 仅 `OrderRequest.mock == Some(true)` 的 mock 写始终允许（无需 gate）；其余请求（live 或
  `mock` 缺省/`Some(false)` 的真实账户写，含 cancel/replace）在 gate 关闭时本地返回
  `Error::InvalidRequest`（消息含 `live write gate` 与 `approval`），**零 HTTP**。放行后请求体/路径/
  响应逐字节不变。
- `init_mock_account` / `mock_account` / `deactivate_mock_account` 等 mock 账户管理端点不受 live 写门影响。
- `get_order` 路径编码保留 RFC 3986 unreserved（`-`.`_` 等不转 `%XX`），其余特殊字符正常编码。

### 6.2 幂等性

`client_order_id` 是幂等键：

- 同一 `client_order_id` 相同 `action` 重复提交不会重复送单。
- 同一 `client_order_id` 不同 `action` 返回 `IDEMPOTENCY_CONFLICT`。

### 6.3 订单状态

| 状态 | 含义 |
|---|---|
| `PENDING` | 已接收，等待发送 |
| `SUBMITTED` | 已发送券商 |
| `ACCEPTED` | 已接受 |
| `PARTIALLY_FILLED` | 部分成交 |
| `FILLED` | 全部成交 |
| `CANCELLED` | 已取消 |
| `REJECTED` | 被拒绝 |
| `FAILED` | 本地失败 |
| `NEED_MANUAL_REVIEW` | 需要人工确认 |

M12 类型化映射（fail-closed）：`TwOrderState::parse(&str) -> Option<Self>` trim 且大小写不敏感；
`is_final()` 仅 `Filled`/`Cancelled`/`Rejected`/`Failed`；`is_partially_filled()` 仅
`PartiallyFilled`；`is_working()` 为 `Pending`/`Submitted`/`Accepted`/`PartiallyFilled`；
未知/空串 → `None`（`is_final`/`is_partially_filled` 均为 `false`）。

`tw::types::OrderRecord` 同口径 helper：`state()`、`is_final()`、`is_partially_filled()`、
`filled_quantity_value()`、`remaining_quantity(ordered)`、`filled_delta(previous)`。真实 wire 顶层
`filled_qty` 与旧 `filled_quantity` 双读（显式 `filled_quantity` 优先，缺省回退 `filled_qty`）；
`remaining_qty`、`is_final`、`status_semantic`、`can_cancel`、`can_replace`、`needs_manual_review` 及嵌套
`request`/`data` 保留在 `extra`，不用于伪造 filled/余量/增量。边界 fail-closed：缺失/负/NaN/∞/
回退（`filled < previous`）/超量（`filled > ordered`）/`ordered <= 0` → `None` 或 `false`。

### 6.4 查询订单

```
GET /api/v1/orders?account=S98875005091&status=ACCEPTED
GET /api/v1/orders/{client_order_id}
```

### 6.5 模拟账户（mock）

模拟账户使用独立的 `MOCK-` 命名空间（如 `MOCK-TEST`），与真实账户完全隔离。账户名必须匹配 `^MOCK-[A-Za-z0-9][A-Za-z0-9_.-]*$`。

Mock 行情默认来自服务端配置的离线固定盘口（默认 `bid1=99.0`、`ask1=101.0`），不需要登录元大、不需要 UAT。Mock 买单按 `ask1` 成交，Mock 卖单按 `bid1` 成交，默认全部成交。

#### 初始化 / 覆盖

```
POST /api/v1/mock/accounts/init
```

```json
{
  "account": "MOCK-TEST",
  "cash": 100000.0,
  "positions": [
    {"stk_code": "2330", "quantity": 1000, "avg_price": 99.5}
  ]
}
```

`positions` 可省略，`avg_price` 可为 `null`。响应 `data`：

```json
{
  "account": "MOCK-TEST",
  "cash": 100000.0,
  "positions": {"2330": {"quantity": 1000, "avg_price": 99.5}},
  "active": true,
  "created_at": "2026-09-12T04:31:38.040000+00:00",
  "updated_at": "2026-09-12T04:31:38.040000+00:00"
}
```

注意**请求与响应的持仓结构不同**：请求是 `stk_code/quantity/avg_price` 的数组，响应是以 `stk_code` 为键的 map。客户端因此用两个类型——`MockPositionInit` 表示请求侧，响应侧 `MockAccount::positions` 保持 `serde_json::Value` 原样透传，不做自定义反序列化。

相同 cash + positions 重复 init 是幂等的；若账户已有订单/成交历史且参数不同，返回 `400 MOCK_ACCOUNT_REINITIALIZE_REQUIRES_RESET`。

#### 查询

```
GET /api/v1/mock/accounts/{account}
```

未初始化或不使用 `MOCK-` 命名 → `404 MOCK_ACCOUNT_NOT_FOUND`。

#### 停用

```
DELETE /api/v1/mock/accounts/{account}
```

软停用，保留历史账本；停用后新订单返回 `409 MOCK_ACCOUNT_INACTIVE`。

#### 下单限制

Mock 撤单/改单不会发送 Spark API：已成交订单返回 `409 MOCK_ORDER_FINAL`，未决但不支持的操作返回 `409 MOCK_OPERATION_UNSUPPORTED`。

#### 客户端对应

| 方法 | 端点 |
|---|---|
| `TwClient::init_mock_account(&MockAccountInitRequest)` | `POST /api/v1/mock/accounts/init` |
| `TwClient::mock_account(account)` | `GET /api/v1/mock/accounts/{account}` |
| `TwClient::deactivate_mock_account(account)` | `DELETE /api/v1/mock/accounts/{account}` |

账户名不匹配 `MOCK-` 命名空间时，客户端本地直接返回 `Error::InvalidRequest`，不发请求；服务端返回的错误信封映射为 `Error::Api`（保留 `code` / `message`）。

### 6.6 错误分级与演练接口（M12）

- 统一错误分级与 A 客户端共用 `ErrorClass`（13 类，`as_str()` snake_case）：`Error::class()`、
  `is_retryable()`（仅 `Timeout`/`Transport`/`RateLimited`/`ServerError`；写 POST 永不自动重试/不换键）、
  `is_ambiguous()`（`Timeout`/`Transport`/`Decode`/`ServerError`/`Unknown`）、`is_definite()`。
  `Error::Api` 优先按大小写不敏感的 `code`（如 `INVALID_REQUEST`/`write_not_approved`/
  `route_error`/`limit_exceeded`/`rate_limited`/`auth_error`/`forbidden`/`not_found`/
  `idempotency_conflict`），未知 code 回退 HTTP status（400 Validation、401 Authentication、
  403 Permission、404 NotFound、409 IdempotencyConflict、422 RouteError、429 RateLimited、5xx ServerError）；
  既有 `Error::is_retryable` 语义（如 `Api{status:None}` 的未知 code 为 `false`）保持。
- 演练/只读 preflight（只读调用不受 live write gate 影响）：`health()`（原始 JSON）、
  `health_info()`（typed `Health`）、`panic()`（`POST /api/v1/control/panic`）、
  `resume()`（`POST /api/v1/control/resume`）；403 `FORBIDDEN`/`write_not_approved` → `Permission`，
  503 `CIRCUIT_OPEN` → `ServerError`。
- 真实账户启用/参数切换须用户最终批准；本客户端仅提供接口与测试，不部署/不连真实券商/不真钱。

### 6.7 子账户与 live gate / readiness（只读，M17）

> 对齐 `stock_broker_tw_server` M8（`docs/api.md` §12.2；`GET /api/v1/subaccounts`、
> `GET /api/v1/subaccounts/{id}/readiness`）。全部为 additive 只读面：**不**受
> `TwClient` live write gate（`with_live_writes`）或 `mock_only` 限制，默认客户端即可调用，
> 只发 GET，不发任何写请求。

#### 只读端点与客户端对应

| 方法 | 端点 | 返回类型 |
|---|---|---|
| `TwClient::list_subaccounts()` | `GET /api/v1/subaccounts`（无 query） | `TwSubaccountList` |
| `TwClient::subaccount_readiness(subaccount_id)` | `GET /api/v1/subaccounts/{id}/readiness`（无 query） | `TwSubaccountReadiness` |

- 失败响应：未知 id → 404 `SUBACCOUNT_NOT_FOUND`，映射为 `Error::Api` 并保留 `code` + `status`；
  401 无 token、非 200、信封 `code != 0` 按既有 `TwClient` 错误映射（`Error::Api` / `Error::Http`）；
  200 非 JSON → `Error::Decode`。
- `subaccount_readiness(id)` 本地校验 id：trim 后非空、非 `.`/`..`、不含 `/`、仅 ASCII
  `[A-Za-z0-9_-]`；非法 id 直接返回 `Error::InvalidRequest` 且**零 HTTP**。合法 id 经
  `encode_order_path_segment` 编码（`-`/`_` 保留字面）。
- 关键结构缺失（`subaccount_id`、`readiness` 块缺失或为 `null`、信封 `data` 缺失/null）→
  `Error::Decode`（fail-closed）。

#### 字段对齐表（tw_server M8 §12.2）

`GET /api/v1/subaccounts` → `data: { subaccounts: [...] }`，列表项 `TwSubaccount`：

| 字段 | 类型 | 说明 |
|---|---|---|
| `id` / `group_id` / `role` / `kind` / `market` | `String` | `role`: `sim`/`live`；`kind`: `paper`/`live` |
| `symbols` / `route_keys` | `Vec<String>` | 分派到该子账户的标的与路由键 |
| `physical_account_masked` | `String` | 仅掩码（如 `S****5091`），不含完整账号 |
| `physical_env` / `ledger` | `String` | 物理环境与账本名 |
| `live_gate` | **`bool`** | 列表项顶层布尔值，与三态枚举**独立类型**，不混用 |
| `live_orders_blocked` | `Option<bool>` | 以 wire 为准；缺失 → `is_live_orders_blocked()` 返回 `true`（fail-closed） |
| `enabled` | `bool` | 是否启用 |
| `allocation_twd` | `f64` | TWD 额度 |
| `readiness` | `TwReadiness` | 嵌套 readiness 对象（见下） |
| 其它 | `extra: Value` | 未知键原样保留 |

`GET /api/v1/subaccounts/{id}/readiness` → `data: TwSubaccountReadiness`：

| 字段 | 类型 | 说明 |
|---|---|---|
| `subaccount_id` | `String` | 必填，缺失 → `Error::Decode` |
| `readiness` | `TwReadiness` | 必填，缺失/null → `Error::Decode` |
| `live_gate` | `TwLiveGateState` | 顶层，与 `readiness.live_gate` 同值；解析规则同下（缺失/未知 → `Blocked`） |
| `live_orders_blocked` | `Option<bool>` | 以 wire 为准；缺失 → `live_orders_blocked_or_blocked()` 为 `true` |
| 其它（含顶层 `ready_for_real_orders`） | `extra: Value` | 未知键原样保留；**顶层 `ready_for_real_orders` 不被读取** |

`TwReadiness`：

| 字段 | 类型 | 说明 |
|---|---|---|
| `configured` / `mapping_unique` / `physical_env_matches_service` | `Option<bool>` | 原样透传 |
| `config_mode_600` | `Option<bool>` | `config_mode_600_ok()` 仅 `Some(true)` 为真；`false`/缺失 → 未就绪（且为告警信号） |
| `live_gate` | `TwLiveGateState` | 三态枚举 + `Blocked` fail-closed（见下） |
| `ready_for_real_orders` | `Option<bool>` | **只从 readiness 读**；当前预期恒 `false`；缺失/`false` → 未就绪 |
| `reasons` | `Vec<String>` | 原样保留（含未知 reason） |
| 其它 | `extra: Value` | 未知键原样保留 |

#### `live_gate` 三态 + sim bool / `Blocked` fail-closed

| 子账户 | wire `live_gate` | `TwLiveGateState` | `as_str()` | `is_open()` | 典型 reasons |
|---|---|---|---|---|---|
| live | `"closed"` | `Closed` | `closed` | `false` | 含 `LIVE_GATE_CLOSED` |
| live | `"not_approved"` | `NotApproved` | `not_approved` | `false` | 含 `LIVE_GATE_NOT_APPROVED` |
| live | `"open"` | `Open` | `open` | `true` | — |
| sim | `false`（JSON bool） | `Blocked` | `blocked` | `false` | — |
| 任意 | 未知字符串 / 其它类型（`true`、数字、`null`、数组、对象）/ 字段缺失 | `Blocked` | `blocked` | `false` | — |

- `TwLiveGateState::parse(&Value)`：仅精确匹配 `"closed"`/`"not_approved"`/`"open"`（大小写敏感）；
  其余一律 `Blocked`。**sim 的 JSON bool `false` 不当作枚举值**，按不可用/fail-closed 处理。
- 未知/缺失/类型不符**绝不**解析为 `Open` 或 ready。

#### `reasons` 枚举与未知保留

`TwReadinessReason::parse(&str) -> Option<Self>` 识别四值（`as_str()` 返回同串）：

| 枚举 | wire 字符串 |
|---|---|
| `ConfigModeNot600` | `CONFIG_MODE_NOT_600` |
| `LiveGateClosed` | `LIVE_GATE_CLOSED` |
| `LiveGateNotApproved` | `LIVE_GATE_NOT_APPROVED` |
| `PhysicalEnvMismatchService` | `PHYSICAL_ENV_MISMATCH_SERVICE` |

未知 reason（如 `FUTURE_REASON`）原样保留在 `readiness.reasons`，`parse` 返回 `None`，不导致解码失败。
`reasons` 的有无不改变 typed 判定（判定只看 `config_mode_600` 与 `ready_for_real_orders`）。

#### `ready_for_real_orders` / 告警信号 / `config_mode_600`

- `ready_for_real_orders` 只在 `readiness` 内读取（列表项/详情顶层的同名字段只进 `extra`，永不读取）。
- `TwReadiness::ready_for_real_orders()`：仅 `ready_for_real_orders == Some(true)` **且**
  `config_mode_600 == Some(true)` 时为 `true`；缺失/`false`/config 非 600 → `false`。
- `TwReadiness::ready_for_real_orders_anomaly()`（及 `TwSubaccountReadiness` 委托方法）：raw
  `Some(true)` 即 `true` —— 当前预期恒 `false`，出现 `true` 是**异常告警信号**，告警动作由调用方执行。
- `TwReadiness::config_mode_600_ok()`：仅 `Some(true)` 为 `true`；`false`/缺失 → 未就绪（告警信号）。
- `live_orders_blocked`：**以 wire 为准，不做二次推导**（live 规则为 `not(live_gate && approval_id 非空)`，
  sim 为 `false`）；字段缺失 → fail-closed 视为 blocked（`true`）。

#### 本 M 不加 `route_key` / `subaccount_id` 请求字段

`POST /api/v1/orders/stock` 的 `route_key` / `subaccount_id` 仍不在本客户端请求体中：
`OrderRequest` / `TwOrderBody` 逐字节不变（无这两个键），回归测试
`submit_stock_order_request_body_is_byte_identical_without_route_key_or_subaccount_id` 护栏。
如后续 live 需要，另开 additive `Option` + `skip_serializing_if` 里程碑并加逐字节回归。

## 7. 风控与运维控制

### 7.1 手动 Panic

```
POST /api/v1/control/panic
```

开启后所有下单/撤单/改单会被风控拒绝。

### 7.2 恢复

```
POST /api/v1/control/resume
```

关闭 Panic 并手动复位熔断器。

## 8. 恢复与人工确认

### 8.1 查看未解决订单

```
GET /api/v1/recovery/unresolved
```

响应 `data` 为数组，每项包含 `source`，取值 `orders`（M3 旧表）或 `stock_orders`（M4 新表）。

### 8.2 人工确认订单

```
POST /api/v1/recovery/{client_order_id}/resolve
```

请求体：

```json
{
  "status": "FILLED",
  "order_no": "H00001",
  "trade_date": "2026/08/28",
  "source": "stock_orders",
  "note": "人工确认"
}
```

- `source` 为 `orders` 时，必须提供 `order_no`。
- `source` 省略时优先按 M4 `stock_orders` 处理；若找不到，会尝试按 `order_no` 或路径参数作为 M3 旧订单号处理。

## 9. WebSocket

### 9.1 连接

```
WS /ws
```

认证使用请求头 `Authorization: Bearer <api_token>`（服务端 HTTP 与 WS 均只认 Bearer；客户端默认
`AuthMethod::Bearer`）。客户端 WS 按 `ClientConfig.auth_method` 生成 token 头（`XAuthToken` 配置会发
`X-Auth-Token`，但 TW 服务端不认该头，与 HTTP 层行为一致——接 TW 服务端须使用默认 `Bearer`）。

连接成功后先收到：

```json
{
  "type": "welcome",
  "message": "connected"
}
```

### 9.1.1 客户端 WS 超时与重连（M21）

- **建连超时**：`connect_async` 外包 `tokio::time::timeout(ClientConfig.timeout, ...)`（默认 10s），超时返回
  `Error::Timeout`；`event_stream` 中以 `_connect_error` 事件呈现，`ws_max_reconnect_attempts` 耗尽后发
  `_stream_terminated`。
- **读空闲超时**：服务端每 30s 推送 `heartbeat`（连接时先发 `welcome`）；客户端 90s（> 2×心跳）内未收到任何帧
  （含 `heartbeat`/控制帧）视为半开死链，发出
  `TwEvent::Unknown { type_name: "_idle_timeout", data: "no WebSocket frame received for <N> ms" }`
  （统一 `BrokerEvent::Unknown` 保留 `type_name`）并触发重连/重新 HTTP 订阅。既有 `_connect_error` /
  `_stream_terminated` / `_resubscribe_error` 事件名与类型不变；`_idle_timeout` 为 additive 事件名。TW 侧不发送
  应用层 ping（服务端忽略客户端消息，心跳由服务端驱动）。
- **共享 `HttpClient` 单跳、无传输层重试**：`HttpClient::new` 与 `single_hop` 共用 `redirect::Policy::none()` +
  `retry(reqwest::retry::never())`；所有 TW HTTP 请求（读与写）不跟随重定向（收到即 `Error::Http`），
  reqwest 内部不重放；写 POST 只有 1 次尝试，GET 重试仅由客户端 `config.retry` 循环执行。

### 9.2 接收事件

服务端会推送以下事件：

| type | 说明 |
|---|---|
| `Login` | 登录事件 |
| `RR_RealReport` | 实时回报原始事件 |
| `RR_RealReportMerge` | 合并回报原始事件 |
| `real_report` / `real_report_merge` | 处理后的回报事件 |
| `order.updated` | 订单状态更新 |
| `SubscribeWatchlist` / `SubscribeFiveTickA` 等 | 订阅原始行情事件 |
| `quote.updated` | 统一行情推送 |
| `heartbeat` | 每 30 秒心跳 |

示例回报推送：

```json
{
  "type": "order.updated",
  "data": {
    "client_order_id": "C001",
    "status": "FILLED",
    "order_no": "H00001",
    "trade_date": "2026/08/28",
    "request": { },
    "data": { },
    "last_error": null
  }
}
```

## 10. 快速示例

### 10.1 登录后查库存

```bash
TOKEN=test-token
BASE=http://127.0.0.1:8000

curl -X POST "$BASE/api/v1/session/login" \
  -H "Authorization: Bearer $TOKEN" \
  -H "Content-Type: application/json" \
  -d '{}'

curl "$BASE/api/v1/positions?account=S98875005091" \
  -H "Authorization: Bearer $TOKEN"
```

### 10.2 下一笔限价买单

```bash
curl -X POST "$BASE/api/v1/orders/stock" \
  -H "Authorization: Bearer $TOKEN" \
  -H "Content-Type: application/json" \
  -d '{
    "client_order_id": "C001",
    "action": "new",
    "account": "S98875005091",
    "stk_code": "2330",
    "side": "B",
    "price": 500.0,
    "quantity": 10
  }'
```

### 10.3 订阅五档行情并监听 WebSocket

```bash
curl -X POST "$BASE/api/v1/quotes/subscribe" \
  -H "Authorization: Bearer $TOKEN" \
  -H "Content-Type: application/json" \
  -d '{
    "type": "five_tick",
    "symbols": ["2330"]
  }'
```

```bash
# 使用 wscat 或其他 WebSocket 客户端
wscat -c "ws://127.0.0.1:8000/ws" -H "Authorization: Bearer test-token"
```
