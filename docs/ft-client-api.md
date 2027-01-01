# FtClient 非凸仿真盘 API

> last_verified: 2027-01-01（代码基线 `78d2a066`（M26 merge；其后仅 docs-only 提交，HEAD 以 `git log -1` 为准）；校验：`git log -1` + `PLAN.md` 状态；M26 收口核对：Debug 脱敏与 `default_headers` 保留键优先级已交付（lane `819c06be` → merge `78d2a066`；BC-15/BC-16）；M20 核对）
> 文档索引见 [`docs/index.md`](index.md)。

M5 实现了 [v1 契约](ft-client-contract.md) 的客户端（`client-ft`）。
`stock_broker_ft_server` M8/M13 HTTP 服务端已登记部署于 leaf `127.0.0.1:8789`（`ft-broker-http.service`，dry-run；`infra/inventory/services.yaml` 2026-12-29 只读 active；本仓不负责部署）；客户端 0.5.0 已于 2026-12-31 发布（crates.io 0.5.0，tag `v0.5.0` → `38ee702`）。
M6/R12 提供了两端本地 loopback 联调示例（见下文「R12 本地 loopback 联调」）。
此功能默认关闭。可用 `cargo test --locked --no-default-features --features client-ft` 在本地验证。

## 配置与模拟校验

默认地址为 `http://127.0.0.1:8789`，仅限本机。调用方从受保护的配置读取 token，
传入裸值，客户端添加 Bearer 前缀。不要将 token 写入代码或日志。

- **Debug 脱敏（M26 / BC-15）**：`ClientConfig`/`FtClient`/`HttpClient` 的 `Debug` 对 `token` 恒输出 `Some("***")`/`None`（字段类型仍 `Option<String>`，无新依赖）；`default_headers` 值按原样输出，勿在其中放敏感凭据。
- **默认请求头优先级（M26 / BC-16）**：`HttpClient` 用 `HeaderMap` 先放用户 `default_headers`，再放内置头（`user-agent`、`x-request-id`、按 `auth_method` 的 auth 头、有 body 时 `content-type: application/json`）→ 内置头覆盖同名默认头（大小写不敏感，恰 1 条）；非冲突自定义头保留；无 body 不发内置 `content-type`；非法 header 名/值返回 `Error::Transport`（零 HTTP，消息不含 value）。

```rust
use broker_client::{ClientConfig, FtClient, Result, SubmitOrderRequest, SubmitOrderResponse};

async fn validate(token: String, account: &str, mut order: SubmitOrderRequest)
    -> Result<SubmitOrderResponse>
{
    let client = FtClient::new(ClientConfig::ft_default().token(token));
    client.health().await?;
    client.account_for(account).await?;
    order.dry_run = true;
    client.submit_order(Some(account), &order).await
}
```

默认 `allow_writes=false`。客户端会在发送 HTTP 前拒绝非模拟提交、撤单与改单，返回
`Error::InvalidRequest`（零 HTTP）。`submit_order`/`submit_order_routed` 的 `dry_run=true`
始终允许；`dry_run=false` 及 `cancel_order`/`cancel_order_routed`/`replace_order`/`replace_order_routed`
必须 `with_allow_writes(true)`（无 dry-run 例外）。显式调用 `with_allow_writes(true)` 只能打开客户端开关。
服务端独立检查权限，M8/M13 仅支持只读及模拟校验，非模拟写入仍应拒绝。
模拟响应只代表校验结果，不能据此记作成交。

> M11 新增的 `replace_order`/`replace_order_routed`/`cancel_order_routed` 与 typed 部分成交 helper
> 属于**客户端契约提案 / fixture 对齐**（见 [契约 §3.9/§3.10](ft-client-contract.md)）；对应服务端端点由并行
> `stock_broker_ft_server` lane 实现，本仓仅以 wiremock/fixture 验证，不联网/不部署，调用方在服务端就绪前
> 不得据 fixture 视为生产可用。

## R12 本地 loopback 联调

`examples/ft_loopback_check.rs` 对 `stock_broker_ft_server` 的本地合成示例
`examples/r12_loopback_server.rs` 执行端到端校验（仅 `127.0.0.1`，无外网、无真实凭证）。
运行协议、合成样本与完整断言清单见 [docs/r12-loopback.md](r12-loopback.md)。

环境变量：

- `R12_FT_BASE_URL`：本仓客户端示例的目标地址，缺省 `http://127.0.0.1:8789`。
- `R12_FT_TOKEN`：Bearer token，缺省合成占位串 `synthetic-r12-token-001`（不是真实凭证，不打印）。

```bash
# 终端 A：对端 server harness（stock_broker_ft_server，127.0.0.1 随机端口）
cd ../stock_broker_ft_server
R12_FT_BIND_ADDR=127.0.0.1:0 R12_FT_TOKEN=synthetic-r12-token-001 \
  cargo run --locked --example r12_loopback_server
# 输出：R12_FT_URL=http://127.0.0.1:<port>

# 终端 B：本仓客户端校验（使用上面打印的 URL）
R12_FT_BASE_URL=http://127.0.0.1:<port> R12_FT_TOKEN=synthetic-r12-token-001 \
  cargo run --locked --no-default-features --features client-ft --example ft_loopback_check
```

逐项输出 `PASS r12: <项>`；任一失败输出 `FAIL r12: <项>: <原因>` 并 exit 1，全过 exit 0。
断言覆盖：`health` / `accounts` / `account_for` / `positions_for` / `list_orders` /
`get_order` 只读字段；`dry_run=true` 默认提交的 200 响应字段；错 token / 无 token 的
401 `auth_error` 映射；默认只读客户端写门（`Error::InvalidRequest`，零 HTTP）；
`with_allow_writes(true)` 后 `dry_run=false` 提交与 `cancel_order` 的 403 `write_not_approved` 映射。

> 注：`stock_broker_ft_server` M8/M13 服务端已登记部署于 leaf `127.0.0.1:8789`（dry-run；infra inventory 2026-12-29 只读 active）；
> `broker_client` 0.5.0 已于 2026-12-31 发布（crates.io 0.5.0，tag `v0.5.0` → `38ee702`）；
> 本示例只用于本地 loopback 联调。

## 方法与路由

| 方法 | HTTP | 参数 |
|---|---|---|
| `health` | GET /v1/health | 无 |
| `accounts` | GET /v1/accounts | 无 |
| `account_for` | GET /v1/account | account |
| `positions_for` | GET /v1/positions | account |
| `list_orders` | GET /v1/orders | account，可选 start_date、end_date |
| `get_order` | GET /v1/orders/{client_order_id} | account |
| `submit_order` | POST /v1/orders | account 和 SubmitOrderRequest |
| `submit_order_routed` | POST /v1/orders | route_key 和 SubmitOrderRequest（不发 account） |
| `cancel_order` | POST /v1/orders/{client_order_id}/cancel | account 和 CancelOrderRequest |
| `cancel_order_routed` | POST /v1/orders/{client_order_id}/cancel | route_key 和 CancelOrderRequest（不发 account） |
| `replace_order` | POST /v1/orders/{client_order_id}/replace | account 和 ReplaceOrderRequest |
| `replace_order_routed` | POST /v1/orders/{client_order_id}/replace | route_key 和 ReplaceOrderRequest（不发 account） |

`submit_order_routed(route_key, &request)` 先去掉 `route_key` 首尾空白，再作为查询值百分号编码发送
`POST /v1/orders?route_key=<encoded>`；服务端据此解析唯一虚拟子账户，因此**不发送 `account`**（即使设置了默认账户）。
空/空白 `route_key` 以及只读客户端上的 `dry_run=false` 提交都会在发送 HTTP 前返回 `Error::InvalidRequest`（零 HTTP）；
`dry_run=true` 始终允许，真实写入需 `with_allow_writes(true)`。既有 `submit_order(account, &request)` 与 `cancel_order`
的签名、行为及请求字节保持不变。

`cancel_order_routed`、`replace_order`、`replace_order_routed` 同样在 `allow_writes=false` 时零 HTTP 拒绝；
路径段使用严格 `encode_path_segment`（`-`→`%2D`、`/`→`%2F`）编码**原单** `client_order_id`；路由变体先 trim
`route_key` 再百分号编码，且不发 `account`。客户端先做 fail-closed 输入校验（零 HTTP）：空白原单 ID /
route_key / 新替换键、replace 无正的 `new_price_e8`/`new_quantity_e8` 变更、`attempt > 4`、新键等于原单 ID、
缺 account。POST 不自动重试、不自动降级为 cancel+submit、不自动换键；响应 `replayed: true` /
`accepted: false` 原样返回，交由调用方对账。

## 订单状态与部分成交 helper

`FtOrderState`（`Submitted` / `PartiallyFilled` / `Filled` / `Cancelled` / `Rejected` / `Unspecified`）
与 `FtOrderState::parse` 兼容 `ORDER_STATUS_*`（trim 空白、大小写不敏感，未知/空 → `None`）：

- `is_final()` 仅 `Filled`/`Cancelled`/`Rejected` 为 `true`；未知、`Unspecified`、空一律 `false`（fail-closed）。
- `is_partially_filled()` 仅 `PartiallyFilled` 为 `true`；`is_working()` 为 `Submitted`/`PartiallyFilled`。

`OrderUpdate` 与 `QueryOrderResponse` 提供同名 helper：

| helper | 语义 |
|---|---|
| `state()` | `Option<FtOrderState>`；未知/空为 `None` |
| `is_final()` / `is_partially_filled()` | 基于 `state()`；未知不判终态 |
| `filled_quantity_e8()` | 缺失/负值 → `None` |
| `remaining_quantity_e8(ordered)` | `ordered <= 0`、`filled` 缺失/为负、或 `filled > ordered` → `None`（不伪造余量） |
| `filled_delta_e8(previous)` | `previous < 0` 或 `filled` 缺失/为负/回退（`filled < previous`）→ `None`；否则 `Some(filled - previous)` |

两结构另有 additive 可选字段 `quantity_e8` / `remaining_quantity_e8`（serde default + 缺省省略；旧响应缺省
`None` 且不重复进入 `extra`），既有字段/序列化 golden 不变。

## 消费方说明（ft_slicing S1-C / S1-B2）

- **只读观察/父单跟踪**：mock 腿与父单控制观察使用只读客户端（`can_write() == false`），仅
  `list_orders`/`get_order`，不产生任何写请求；`parent_id`/`child_id` 原样读取。
- **部分成交增量水位对账**：轮询 `get_order` 用 `filled_quantity_e8()` + `filled_delta_e8(watermark)`；
  仅在正增量时推进水位与记账，重复终态轮询 delta=`Some(0)` 不重复计数；未知/`Unspecified` 状态按
  非终态 fail-closed，继续查询而非当作完成；回退/超量（`filled > ordered`）返回 `None` 不伪造数据。
- **撤改同步（`-r<n>` 新键）**：改单使用确定性替换键（如原单 ID + `-r1`）；同键同 payload 重放返回
  `replayed: true`，消费方不得重复记账；`accepted: false`（如终态拒绝 `order_terminal`）按拒绝处理；
  撤单/终态后 `filled_delta_e8(watermark)` 应为 `0`，不虚构新成交。
- **幂等冲突/错误**：`409 idempotency_conflict`、`403 write_not_approved`、`422 route_error`/`limit_exceeded`
  映射为 `Error::Api`；客户端/消费方不得换键重试或降级为 cancel+submit，应按原键查单核对。

`BrokerClient` 提供统一兼容层。使用 `with_default_account` 设置默认账户标签。
需要扩展字段时调用上表中的固有方法。价格和数量使用放大 10⁸ 倍的整数，日期使用东八区交易日 YYYYMMDD。
提交前分配唯一的 client_order_id。结果不确定时先查单，避免重复提交。

## 错误处理

符合契约的错误体映射到 `Error::Api`，保留状态、错误码、消息和详情；非 2xx 但错误体不是契约 JSON 时保留
`Error::Http { status, body }`。

提交响应的 `replayed: true` 表示这是同一 `client_order_id` 的幂等回放（服务端返回既有结果而非再次提交）。
客户端按普通 `SubmitOrderResponse` 解析 `result`、`replayed`、`ts_ms` 及未知字段 `extra`；调用方应据此区分首次受理与回放，
不要把回放当作新的成交或重复记账。

| HTTP | 常见错误码 | 处理 |
|---|---|---|
| 400 | validation_error | 修正请求字段 |
| 401 | auth_error、unauthorized | 检查 Bearer token |
| 403 | write_not_approved、forbidden | `write_not_approved` 表示服务端写门未批准（客户端 `allow_writes` 不能替代），检查权限与本机访问限制 |
| 404 | not_found | 核对账户标签与订单号 |
| 409 | idempotency_conflict | 同一 `client_order_id` 的请求体与既有记录不一致；按原订单号核对结果，不要换单号盲目重发 |
| 422 | route_error、limit_exceeded | `route_error`：`route_key` 未能唯一解析到虚拟子账户或路由非法，核对并修正路由键；`limit_exceeded`：虚拟子账户日限额用尽，停止新增并检查限额；两者均为不可重试的业务拒绝 |
| 429 | rate_limited | 降低调用频率 |
| 5xx | 服务端错误 | 核对服务状态及订单结果 |
