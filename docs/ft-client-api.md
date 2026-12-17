# FtClient 非凸仿真盘 API

M5 实现了 [v1 契约](ft-client-contract.md) 的客户端，当前只通过本地 wiremock 验证。
`stock_broker_ft_server` M8 HTTP 服务端尚未完成实现和部署，联调与上线待 M8 部署和客户端 0.5.0 发布。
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
服务端独立检查权限，M8 仅支持只读及模拟校验，非模拟写入仍应拒绝。
模拟响应只代表校验结果，不能据此记作成交。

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
| `cancel_order` | POST /v1/orders/{client_order_id}/cancel | account 和 FtCancelOrderRequest |

`BrokerClient` 提供统一兼容层。使用 `with_default_account` 设置默认账户标签。
需要扩展字段时调用上表中的固有方法。价格和数量使用放大 10⁸ 倍的整数，日期使用东八区交易日 YYYYMMDD。
提交前分配唯一的 client_order_id。结果不确定时先查单，避免重复提交。

## 错误处理

符合契约的错误体映射到 `Error::Api`，保留状态、错误码、消息和详情。

| HTTP | 常见错误码 | 处理 |
|---|---|---|
| 400 | validation_error | 修正请求字段 |
| 401 | auth_error、unauthorized | 检查 Bearer token |
| 403 | write_not_approved、forbidden | 检查权限与本机访问限制 |
| 404 | not_found | 核对账户标签与订单号 |
| 409 | idempotency_conflict | 按原订单号核对结果 |
| 422 | route_error、limit_exceeded | 检查路由和虚拟账户限额 |
| 429 | rate_limited | 降低调用频率 |
| 5xx | 服务端错误 | 核对服务状态及订单结果 |
