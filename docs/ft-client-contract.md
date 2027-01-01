# FtClient ↔ stock_broker_ft_server 端点契约（v1，2026-12-17 定稿）

> last_verified: 2027-01-02（代码基线 `78d2a066`；HEAD 以 `git log -1` 为准；校验：`git log -1` + `PLAN.md` 状态；M27 复核：142cc76..78d2a066 间 3 次代码合并（M21 `9f31c1a`、M15 `639dd66`、M26 `78d2a06`），基线由 `142cc76` 更新为 `78d2a066`；M20 原核对）
> 文档索引见 [`docs/index.md`](index.md)。
>
> 状态：**本仓事实源（FT HTTP JSON v1）**，与 `stock_broker_ft_server/docs/m8-draft.md`（Q-stock_broker_ft_server-006=A）
> 对齐。`stock_broker_ft_server` 的 **M8/M13 HTTP 服务端（`127.0.0.1:8789`，仅 loopback）** 已登记部署于 leaf
> （`ft-broker-http.service`，dry-run；`infra/inventory/services.yaml` 2026-12-29 只读 active；本仓不负责部署、不写
> 未验证的运维事实）；本仓 `FtClient`（feature `client-ft`）按本契约落 typed 模型 + wiremock 测试，并在
> M6/R12 用两端本地 loopback 示例联调（见 `docs/r12-loopback.md`；不连真实非凸/不真钱）。
>
> 依据：用户硬规则（2026-12-17）「所有下单必须走 `broker_client` crate，不得直接请求 broker server」；
> `trading_protocol` v1 不变，HTTP JSON 是 `FtClient` ↔ server 传输层，语义与 M6 `wire::convert` 一致。

## 1. 传输与鉴权

- **Base URL**：`http://127.0.0.1:8789`（`ClientConfig::ft_default()`），只允许 loopback；server 默认禁用，
  须 600 配置显式开启；无 token 或非 loopback 拒绝启动。
- **鉴权**：每个请求 `Authorization: Bearer <token>`。token 由调用方从 600 文件/env 读入
  `ClientConfig.token`；`FtClient` 不持有任何非凸 Cookie/JWT/密码。
- **Content-Type**：`application/json`；响应亦为 JSON。
- **路径参数编码**：`{client_order_id}` 等 path 段可能被客户端按 RFC 3986 严格 percent-encode
  （例如 `C-R12-001` 可发为 `C%2DR12%2D001`）；server 必须先按 `/` 拆分路由、再对 path 段做**单次**
  percent-decode（非法 `%` → 400 `validation_error`；`+` 不转空格；解码出 `/` 不改变路由）。
  `stock_broker_ft_server` 自 M15（`8af0b81` / merge `e228c95`）起满足；R12 联调记录见 `docs/r12-loopback.md`。
- **重试**：`HttpClient` 现有策略——GET 可安全重试（`ClientConfig.retry`），POST/DELETE **不自动重试**。
- **写门（双层）**：
  1. 客户端：`FtClient` 默认 `allow_writes=false`。`submit_order` 当 `dry_run=false` 且
     `allow_writes=false` 时直接 `Error::InvalidRequest`，**不发任何 HTTP 请求**；`dry_run` 缺省
     **true**；`dry_run=true` 可随时调用（只读校验路径）。`cancel_order`、`cancel_order_routed`、
     `replace_order`、`replace_order_routed` 必须 `allow_writes=true`（**无 dry-run 例外**）；
     否则直接 `Error::InvalidRequest` 且零 HTTP。
  2. server：`WriteGate`（`trading_mode=sim_live` + 显式批准）仍是最终裁决；`simulation_only=true`
     不可关闭；未批准返回 `403 write_not_approved`。客户端不放宽 server 门。
- **M11 客户端契约提案（fixture 对齐）**：§3.9 `replace` 与 §3.10 `cancel?route_key=` 是
  `broker_client` M11 先行的**客户端契约提案**；对应服务端端点由并行 `stock_broker_ft_server`
  lane 另行落。本仓仅用 wiremock/fixture 验证，不依赖真服务、不联网、不部署。

## 2. 公共编码约定（与 `trading_protocol` v1 / M6 wire 一致）

- **字段名**：proto snake_case 字段名原样（`client_order_id`、`price_e8`、`quantity_e8`、`filled_quantity_e8` 等）；
  JSON **不带** `schema_version`（server 内部转换时补 1）。
- **定点数**：所有金额/价格/数量为 `int64` 的 `*_e8`（×1e8）；**禁止浮点**；服务器不截断/不四舍五入。
- **时间**：epoch milliseconds（`ts_ms`、`*_ts_ms`）；交易日 `YYYYMMDD`（UTC+8）。
- **枚举字符串**（= proto 枚举值名，避免歧义）：
  - `side`: `"ORDER_SIDE_BUY" | "ORDER_SIDE_SELL"`
  - `order_type`: `"ORDER_TYPE_LIMIT"`（首版只实现 LIMIT；其它拒绝）
  - `currency`: `"CURRENCY_CNY"`
  - `status`: `"ORDER_STATUS_SUBMITTED" | "ORDER_STATUS_FILLED" | "ORDER_STATUS_PARTIALLY_FILLED" |
    "ORDER_STATUS_REJECTED" | "ORDER_STATUS_CANCELLED" | "ORDER_STATUS_UNSPECIFIED"` 等 proto 名；
    未知原始码放 `status_text`
  - `outcome`: `"SUBMIT_OUTCOME_ACCEPTED" | "SUBMIT_OUTCOME_REJECTED" | "SUBMIT_OUTCOME_UNKNOWN" |
    "SUBMIT_OUTCOME_UNSPECIFIED"` 等
  - `source`: `"BROKER_FT_SIM"`；`AccountSource`: `"ACCOUNT_SOURCE_BROKER_MOCK"`
  - `market`: `"MARKET_CN_SSE" | "MARKET_CN_SZSE"`；`symbol = {"market": "...", "code": "600000"}`
  - `error_class`: proto `ErrorClass` 名（如 `"ERROR_CLASS_VALIDATION"`，见 `trading_protocol`）
- **可选字段**：缺省省略字段；`Some(0)` 为显式 0；客户端模型用 `Option<T>` 保留存在性。
- **脱敏**：响应中账户 id 等一律脱敏（`masked_account_id`）；不得回传 Cookie/JWT/token。

## 3. 端点

### 3.1 `GET /v1/health`

只读、不触碰非凸网络。响应：

```json
{
  "status": "ok",
  "service": "stock_broker_ft_server",
  "version": "0.4.0",
  "simulation_only": true,
  "read_only": true,
  "trading_mode": "dry_run",
  "halted": false
}
```

必填：`status`、`service`；其余可选，未知字段进 `extra`。

### 3.2 `GET /v1/accounts`

```json
{ "accounts": [ { "account": "sim-a", "enabled": true, "masked_account_id": "****1234" } ] }
```

`account` 为调用方使用的账户标签（route 用），`enabled`/`masked_account_id` 可选，未知字段进 `extra`。

### 3.3 `GET /v1/account?account=<label>`

→ `AccountSnapshot`（proto 字段）：

```json
{
  "cash_e8": 1234567890000,
  "equity_e8": 1300000000000,
  "as_of_date": 20261217,
  "source": "ACCOUNT_SOURCE_BROKER_MOCK",
  "currency": "CURRENCY_CNY",
  "positions": [
    { "symbol": {"market": "MARKET_CN_SZSE", "code": "000001"},
      "quantity_e8": 10000000000, "available_e8": 10000000000,
      "average_cost_e8": 1050000000, "currency": "CURRENCY_CNY" }
  ]
}
```

### 3.4 `GET /v1/positions?account=<label>`

→ `{"positions": [PositionSnapshot...]}`；若 server 直接返回数组也由客户端兼容（首版约束：返回
`{"positions": [...]}` 对象；见 §4 模型）。

### 3.5 `GET /v1/orders?account=<label>&start_date=YYYYMMDD&end_date=YYYYMMDD`

→ `{"orders": [OrderUpdate...]}`（只读列表；`account` 必填；日期窗口 UTC+8 交易日，可选）。

### 3.6 `GET /v1/orders/{client_order_id}?account=<label>`

→ `QueryOrderResponse`：

```json
{
  "client_order_id": "C20261217-001",
  "status": "ORDER_STATUS_SUBMITTED",
  "status_text": "6109",
  "filled_quantity_e8": 0,
  "filled_avg_price_e8": null,
  "order_no": "12345",
  "http_status": 200,
  "code": "0",
  "message": "",
  "ts_ms": 1765950000000,
  "currency": "CURRENCY_CNY"
}
```

（缺省/空值字段省略；上面 `null` 仅示意可选缺省。）

### 3.7 `POST /v1/orders?account=<label>`（或 `?route_key=<key>`）

`account` 与 `route_key` 至少给一个（`route_key` 走虚拟子账户路由，M9；缺失/歧义 → 422 `route_error`，
不默认第一个账户）。

请求体 `SubmitOrderRequest`（proto `SubmitOrder` 去掉 `schema_version`；`mock` 不发）：

```json
{
  "client_order_id": "C20261217-001",
  "symbol": {"market": "MARKET_CN_SZSE", "code": "000001"},
  "side": "ORDER_SIDE_BUY",
  "price_e8": 1050000000,
  "quantity_e8": 10000000000,
  "order_type": "ORDER_TYPE_LIMIT",
  "attempt": 0,
  "dry_run": true,
  "parent_id": "P1",
  "child_id": "C1",
  "currency": "CURRENCY_CNY"
}
```

- `dry_run` 客户端缺省 **true**；`attempt` 缺省 0（`0..=4`）；`parent_id`/`child_id` 可选。
- 响应 `SubmitOrderResponse`：

```json
{
  "client_order_id": "C20261217-001",
  "replayed": false,
  "result": {
    "outcome": "SUBMIT_OUTCOME_UNSPECIFIED",
    "status": "dry_run",
    "code": "0",
    "reason": "dry_run",
    "retryable": false,
    "http_status": 0,
    "message": "dry_run validated",
    "currency": "CURRENCY_CNY"
  },
  "ts_ms": 1765950000123
}
```

  `replayed: true` 表示幂等回放（同 `(account, client_order_id, attempt)` + 同 `request_sha256` 回放原结果，
  不发网络）；不同 payload → **409 `idempotency_conflict`**；本地 `SENDING`/`AMBIGUOUS` → 不重发，
  返回 `outcome=SUBMIT_OUTCOME_UNKNOWN`（或 409/明确错误码，server 实现为准，客户端按错误体解析）。

### 3.8 `POST /v1/orders/{client_order_id}/cancel?account=<label>`

请求体 `CancelOrderRequest`：`{"attempt": 0, "reason": "..."}`（都可选）。响应 `CancelOrderResponse`：

```json
{
  "client_order_id": "C20261217-001",
  "accepted": true,
  "status": "ORDER_STATUS_SUBMITTED",
  "status_text": "6111",
  "http_status": 200,
  "code": "0",
  "message": "",
  "ts_ms": 1765950000456
}
```

`accepted=false` 表示未受理（终态回放/无 sysno/未批准等，看 `code`/`message`）。
`POST /v1/orders/{client_order_id}/cancel` 也支持 `?route_key=<key>`（见 §3.10）。

### 3.9 `POST /v1/orders/{client_order_id}/replace?account=<label>`（或 `?route_key=<key>`）

> **客户端契约提案 / fixture 对齐（M11）**：服务端端点由并行 `stock_broker_ft_server` lane 实现；
> 本仓仅用 wiremock/fixture 验证，不联网/不部署。

- 路径段 `{client_order_id}` 是**被替换的原单 ID**，沿用 `encode_path_segment` 严格 percent-encode
  （`-` → `%2D`、`/` → `%2F`）；account 变体发 `?account=<encoded>`，路由变体先 trim `route_key`
  再发 `?route_key=<encoded>`，**不发 `account`**（即使配置了默认账户）。
- 请求体 `ReplaceOrderRequest`：

| 字段 | 类型 | 必填 | 说明 |
|---|---|:---:|---|
| `client_order_id` | string | 是 | 新确定性替换键（如原单 ID 加 `-r<n>`），trim 后非空且不得等于原单 ID |
| `new_price_e8` | int64 | 否 | 新限价（e8）；出现时必须 > 0 |
| `new_quantity_e8` | int64 | 否 | 新数量（e8）；出现时必须 > 0 |
| `attempt` | uint32 | 否 | 重试序号；客户端校验 `0..=4` |
| `reason` | string | 否 | 替换原因 |

  `new_price_e8` 与 `new_quantity_e8` 至少一个存在且为正（缺失/≤0/均为空 → 客户端
  `Error::InvalidRequest` 零 HTTP）；上述输入校验（空/空白原单 ID 或新键、新键==原单 ID、无有效变更、
  `attempt > 4`、缺 account、空白 `route_key`）全部在发送 HTTP 前 fail-closed。

- 响应 `ReplaceOrderResponse`：

```json
{
  "client_order_id": "C20261224-001-r1",
  "replaced_client_order_id": "C20261224-001",
  "accepted": true,
  "replayed": false,
  "status": "ORDER_STATUS_SUBMITTED",
  "status_text": "6111",
  "filled_quantity_e8": 0,
  "filled_avg_price_e8": null,
  "order_no": "12346",
  "http_status": 200,
  "code": "0",
  "message": "replaced",
  "ts_ms": 1765950000456,
  "currency": "CURRENCY_CNY"
}
```

| 字段 | 类型 | 缺省 | 说明 |
|---|---|---|---|
| `client_order_id` | string | 必填 | 服务端回显的新替换键 |
| `replaced_client_order_id` | string? | 省略 | 被替换的原单 ID |
| `accepted` | bool | 必填 | 是否受理；`false` 仍是 200 响应，由调用方看 `code`/`message` |
| `replayed` | bool | `false` | `true` 表示同一替换键的幂等回放，**不得重复记账**；序列化恒输出 |
| `status` | string | 必填 | 订单状态枚举串（语义见 §3.10） |
| `status_text` | string? | 省略 | 原始券商状态码 |
| `filled_quantity_e8` / `filled_avg_price_e8` | int64? | 省略 | 成交数量/均价（e8） |
| `order_no` | string? | 省略 | 券商订单号 |
| `http_status` / `code` / `message` / `ts_ms` / `currency` | 可选 | 省略 | 见 §3.6 同名字段 |
| 未知字段 | any | — | 保留在 `extra`（`flatten`） |

- **幂等/重试**：POST **不自动重试**（即使 `ClientConfig.retry > 0`），客户端**不自动降级**为
  `cancel + submit`、**不自动换键**；`replayed` / `accepted` 原样返回给调用方。

### 3.10 `POST /v1/orders/{client_order_id}/cancel?route_key=<key>` 与部分成交/终态语义

> **客户端契约提案 / fixture 对齐（M11）**：路由撤单端点由并行 `stock_broker_ft_server` lane
> 实现；本仓仅用 wiremock/fixture 验证，不联网/不部署。

- `cancel_order_routed(route_key, client_order_id, &CancelOrderRequest)`：路径为
  `POST /v1/orders/{encode_path_segment(client_order_id)}/cancel?route_key=<encoded>`；`route_key`
  先 trim 后编码；**不发 `account`**；空白 `route_key` / 空白原单 ID 在 HTTP 前返回
  `Error::InvalidRequest`。请求/响应体与 §3.8 `cancel_order` 相同（既有 `cancel_order` 签名与请求
  字节不变）。`accepted=false`（如终态回放 `code=terminal_replay`）按普通响应解析，不视为传输错误。
- **部分成交/终态语义**（`OrderUpdate` / `QueryOrderResponse` / `ReplaceOrderResponse.status`）：

| 状态枚举 | `is_final` | `is_partially_filled` | `is_working` |
|---|:---:|:---:|:---:|
| `ORDER_STATUS_SUBMITTED` | false | false | true |
| `ORDER_STATUS_PARTIALLY_FILLED` | false | true | true |
| `ORDER_STATUS_FILLED` | true | false | false |
| `ORDER_STATUS_CANCELLED` | true | false | false |
| `ORDER_STATUS_REJECTED` | true | false | false |
| `ORDER_STATUS_UNSPECIFIED` | false | false | false |
| 未知 / 空 / 空白 | false (`None`) | false | false |

  - `FtOrderState::parse` 接受 `ORDER_STATUS_*`，trim 空白且大小写不敏感；未知/空 → `None`。
  - `state()` 返回 `Option<FtOrderState>`；`is_final()` 对未知/`Unspecified`/空一律 `false`
    （fail-closed，不误判终态）；`is_partially_filled()` 仅在 `PartiallyFilled` 为 `true`。
  - `filled_quantity_e8()`：缺失或负值 → `None`。
  - `remaining_quantity_e8(ordered)`：`ordered <= 0`、`filled` 缺失/为负、或 `filled > ordered`
    → `None`（不伪造余量），否则 `Some(ordered - filled)`。
  - `filled_delta_e8(previous)`：`previous < 0`、`filled` 缺失/为负、或 `filled < previous`
    （回退）→ `None`；否则 `Some(filled - previous)`。供 S1-C 增量水位对账：重复终态轮询
    delta 为 `Some(0)`，不重复记账；撤单/终态回放不得虚构新成交。
- **additive 可选字段**（不破坏旧响应）：`OrderUpdate` 与 `QueryOrderResponse` 新增
  `quantity_e8: Option<i64>` 与 `remaining_quantity_e8: Option<i64>`，serde default + 缺省省略；
  旧响应缺省 `None`，且不会重复落入 `extra`；`extra` 仍保留未知字段。
- **幂等/错误 fail-closed**：`409 idempotency_conflict`（同键不同 payload）、
  `403 write_not_approved`、`422 route_error` / `limit_exceeded` 走既有 `Error::Api` 映射
  （`status: Some(http_status)`，`detail` 原样）；5xx 带错误体映射 `Error::Api`、非 JSON 5xx
  保留 `Error::Http`；传输失败 → `Error::Transport`。replace/cancel POST **均不自动重试**，
  不降级、不换键；调用方按原键查单/对账。

## 4. `OrderUpdate`（`GET /v1/orders` 列表项）

字段同 proto `OrderUpdate`（去掉 `schema_version`）：

```json
{
  "parent_id": "P1",
  "child_id": "C1",
  "client_order_id": "C20261217-001",
  "status": "ORDER_STATUS_REJECTED",
  "status_text": "6113",
  "filled_quantity_e8": 0,
  "filled_avg_price_e8": null,
  "fees": {"total_e8": 0, "currency": "CURRENCY_CNY"},
  "source": "BROKER_FT_SIM",
  "ts_ms": 1765950014000,
  "order_no": "12345",
  "message": "价格上涨买入涨停",
  "error": {
    "code": "6113",
    "message": "价格上涨买入涨停",
    "error_class": "ERROR_CLASS_DEFINITE",
    "retryable": false,
    "ts_ms": 1765950014000
  },
  "currency": "CURRENCY_CNY"
}
```

`fees` 在非凸普通接口无费用字段时可省略（不编造 0）。

## 5. 错误体

非 2xx 统一：

```json
{ "error": { "code": "write_not_approved", "message": "write gate not approved", "detail": {} } }
```

`detail` 可选。HTTP 状态与 `code` 约定：

| HTTP | `code` | 场景 |
|---:|---|---|
| 400 | `validation_error` | 请求体/字段/标的不合法、非 `normal_simulation` |
| 401 | `auth_error` / `unauthorized` | 缺/错 Bearer token |
| 403 | `write_not_approved` / `forbidden` | 写门未批准 / 非 loopback |
| 404 | `not_found` | 订单/账户不存在 |
| 409 | `idempotency_conflict` | 同键不同 payload；或 `AMBIGUOUS` 不重发 |
| 422 | `route_error` / `limit_exceeded` | 路由缺失/歧义；虚拟子账户限额 |
| 429 | `rate_limited` | 限流 |
| 5xx | 任意 | server 内部错误 |

客户端映射：解析 `{error:{code,message,detail}}` → `Error::Api { code, message, detail, status: Some(http_status) }`；
无法解析的非 2xx → `Error::Http { status, body }`；超时 → `Error::Timeout`；连接失败 → `Error::Transport`。

## 6. 模型归属与版本

- 类型位于 `src/client/ft/types.rs`（只在 `client-ft` feature 下编译）；统一 `BrokerClient` trait
  方法（`health`/`account`/`positions`/`submit_order`/`cancel_order`/`get_order`）内部把 FT 类型映射为
  `crate::types::{Health, Account, Position, OrderStatus}`；FT 专有字段（`attempt`、`parent_id`/`child_id`、
  `dry_run`、`allow_writes` 等）用 `FtClient` 固有 typed 方法访问，**不扩展**统一 `types::OrderRequest`
  （见 `src/types.rs` 的 design-debt 注释）。
- 版本：M5 不 bump（仍 0.4.2）；M7 统一做准备 `0.5.0`（`Cargo.toml`/`Cargo.lock`/`CHANGELOG`），
  server M8 依赖 pin 到 `broker_client 0.5.0`；tag/push/`cargo publish` 由用户执行。
- 不做 `/v1/stream`（WS）、`/v1/trades`、`/v1/status`、`/v1/export` 首版（M7 视需要补 `trades`）。
- 非凸 `t0-h5` 策略单/H5 只读直连（`ft_slicing/src/client`）是否收敛到本 crate：首版不在
  `FtClient` 范围（`FtClient` 只封装 `stock_broker_ft_server` 普通订单/账户/持仓/查询），另行评估。
