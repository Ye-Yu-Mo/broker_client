# FtClient 非凸仿真盘 API

M5 实现了 [v1 契约](ft-client-contract.md) 的客户端（`client-ft`）。
`stock_broker_ft_server` M8/M13 HTTP 服务端已实现，但**尚未部署**；客户端 0.5.0 已完成发布准备（版本号、CHANGELOG、打包 dry-run 检查），尚未打 tag 或发布。
M6/R12 提供了两端本地 loopback 联调示例（见下文「R12 本地 loopback 联调」）。
此功能默认关闭。可用 `cargo test --locked --no-default-features --features client-ft` 在本地验证。

## 配置与模拟校验

默认地址为 `http://127.0.0.1:8789`，仅限本机。调用方从受保护的配置读取 token，
传入裸值，客户端添加 Bearer 前缀。不要将 token 写入代码或日志。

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

默认 `allow_writes=false`。客户端会在发送 HTTP 前拒绝非模拟提交和撤单，返回
`Error::InvalidRequest`。显式调用 `with_allow_writes(true)` 只能打开客户端开关。
服务端独立检查权限，M8/M13 仅支持只读及模拟校验，非模拟写入仍应拒绝。
模拟响应只代表校验结果，不能据此记作成交。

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

> 注：`stock_broker_ft_server` M8/M13 服务端尚未部署；`broker_client` 0.5.0 已完成本地发布准备，
> 尚未打 tag 或发布；本示例只用于本地 loopback 联调。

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
| `cancel_order` | POST /v1/orders/{client_order_id}/cancel | account 和 FtCancelOrderRequest |

`submit_order_routed(route_key, &request)` 先去掉 `route_key` 首尾空白，再作为查询值百分号编码发送
`POST /v1/orders?route_key=<encoded>`；服务端据此解析唯一虚拟子账户，因此**不发送 `account`**（即使设置了默认账户）。
空/空白 `route_key` 以及只读客户端上的 `dry_run=false` 提交都会在发送 HTTP 前返回 `Error::InvalidRequest`（零 HTTP）；
`dry_run=true` 始终允许，真实写入需 `with_allow_writes(true)`。既有 `submit_order(account, &request)` 与 `cancel_order`
的签名、行为及请求字节保持不变。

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
