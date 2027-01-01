# R12 跨服务 loopback 联调（`FtClient` ↔ `stock_broker_ft_server` M8/M13 HTTP）

> last_verified: 2027-01-02（代码基线 `78d2a066`；HEAD 以 `git log -1` 为准；校验：`git log -1` + `PLAN.md` 状态；M27 复核：142cc76..78d2a066 间 3 次代码合并（M21 `9f31c1a`、M15 `639dd66`、M26 `78d2a06`），基线由 `142cc76` 更新为 `78d2a066`；M20 原核对）
> 文档索引见 [`docs/index.md`](index.md)。
>
> 状态：**R12 契约/运行协议（本仓）**；对端为 `stock_broker_ft_server` M14
> `examples/r12_loopback_server.rs`。`cmd` 编号：M6（`TODO-M6.md`）。
> 口径来源：main 2026-12-17 `msg-20261217-848848-bdft` / `msg-20261217-297794-pphm`
> （plan@stock_broker_ft_server 确认）。
> 边界：**本地 loopback only**；无新依赖、无外网、无真实凭证、无真实下单/撤单、不部署、不 push。

## 1. 两端示例

| 仓库 | 文件 | 作用 |
|---|---|---|
| `stock_broker_ft_server` | `examples/r12_loopback_server.rs` | `HttpServer::bind` + 合成 `HttpDataProvider`/`accounts.toml`/`ft_broker.toml`，仅绑定 `127.0.0.1`，Bearer env token，常驻直到进程终止 |
| `broker_client` | `examples/ft_loopback_check.rs` | `FtClient` 对上述 loopback 服务执行只读/模拟提交/鉴权/写门断言，全过 exit 0，失败 exit 1 |

两端只在 `127.0.0.1` 临时端口通信；服务端数据全部为内存合成样本（无真实账户/凭证/订单）。

## 2. 启动协议与环境变量

对端 server 示例：

- `R12_FT_TOKEN`：Bearer token，缺省合成占位串 `synthetic-r12-token-001`（不是真实凭证，不打印）。
- `R12_FT_BIND_ADDR`：缺省 `127.0.0.1:0`（临时端口；仅接受 `127.0.0.1:<port>`）。
- 就绪后在 stdout 输出并 flush `R12_FT_URL=http://127.0.0.1:<port>`，随后常驻。

本仓 client 示例：

- `R12_FT_BASE_URL`：缺省 `http://127.0.0.1:8789`。
- `R12_FT_TOKEN`：缺省 `synthetic-r12-token-001`。
- 输出逐项 `PASS r12: ...` / `FAIL r12: ...`；任一失败 exit 1，全过 exit 0。

## 3. 对齐的合成样本（全部端点同一组）

- 账户：label `sim-alpha`（id `SIM_ALPHA`，`broker_id=ft`，`account_type=normal_simulation`，enabled，
  routes `["strategy-alpha","producer-alpha"]`）；`masked_account_id` 由 server 脱敏（不得等于原始 id）。
- `GET /v1/health`：`status=ok`、`service=stock_broker_ft_server`、`simulation_only=true`、
  `read_only=true`、`trading_mode=dry_run`、`halted=false`。
- `GET /v1/account?account=sim-alpha`：
  - `cash_e8=500000000000`（5000.00 CNY）、`equity_e8=500120400000`、`as_of_date=20261217`
  - `source=ACCOUNT_SOURCE_BROKER_MOCK`、`currency=CURRENCY_CNY`
  - `positions=[{symbol:{market:"MARKET_CN_SSE",code:"515220"}, quantity_e8:10000000000,
    available_e8:10000000000, average_cost_e8:120000000, currency:"CURRENCY_CNY"}]`
- `GET /v1/positions?account=sim-alpha`：同一组持仓（1 条，515220）。
- `GET /v1/orders?account=sim-alpha`：1 条 `OrderUpdate`：
  `client_order_id=C-R12-001`、`status=ORDER_STATUS_SUBMITTED`、`filled_quantity_e8=0`、
  `source=BROKER_FT_SIM`、`ts_ms=1765950000000`、`currency=CURRENCY_CNY`。
- `GET /v1/orders/C-R12-001?account=sim-alpha`：
  `client_order_id=C-R12-001`、`status=ORDER_STATUS_SUBMITTED`、`status_text=6109`、
  `filled_quantity_e8=0`、`order_no=R12-ORDER-001`、`http_status=200`、`code=0`、
  `ts_ms=1765950000000`、`currency=CURRENCY_CNY`（`filled_avg_price_e8` 缺省）。
- `POST /v1/orders?account=sim-alpha`（dry-run，缺省 `dry_run=true`）：
  - 请求：`client_order_id=C-R12-001`、`symbol={market:"MARKET_CN_SSE",code:"515220"}`（515220.XSHG）、
    `side=ORDER_SIDE_BUY`、`price_e8=120400000`（1.204）、`quantity_e8=10000000000`（100 股）、
    `order_type=ORDER_TYPE_LIMIT`、`attempt=0`、`currency=CURRENCY_CNY`。
  - 响应 200：`{client_order_id:"C-R12-001", replayed:false, result:{outcome:"SUBMIT_OUTCOME_UNSPECIFIED",
    status:"dry_run", code:"0", reason:"dry_run", retryable:false, http_status:0,
    message:"dry_run validated", currency:"CURRENCY_CNY"}, ts_ms:<now>}`。
- 鉴权失败：缺/错 Bearer → 401 `{error:{code:"auth_error", ...}}`（错误码是 `auth_error`，不是 `unauthorized`）。
- 写门拒绝：`dry_run=false` 提交 → 403 `write_not_approved`；`cancel`（即使 `allow_writes=true`）→
  403 `write_not_approved`；零写、零上游调用。

## 4. 本仓 `examples/ft_loopback_check.rs` 断言清单

默认只读客户端 `FtClient::new(ClientConfig::new(base_url).token(token))`（`allow_writes=false`）：

1. `health()`：字段与 §3 一致。
2. `accounts()`：含 `sim-alpha`，`enabled=true`，`masked_account_id` 存在、非空且不等于 `SIM_ALPHA`。
3. `account_for("sim-alpha")`：cash/equity/as_of_date/source/currency/positions 与 §3 逐字段一致。
4. `positions_for("sim-alpha")`：1 条 515220 持仓，与账户快照一致（symbol/quantity/available/average_cost/currency）。
5. `list_orders(&FtOrderQuery::new("sim-alpha"))`：含 `C-R12-001`，状态/来源/填充量/币种/ts_ms 一致。
6. `get_order("sim-alpha", "C-R12-001")`：id/status/status_text/filled_quantity_e8/order_no/http_status/code/ts_ms/currency 一致，
   `filled_avg_price_e8` 为 `None`。
7. `submit_order(Some("sim-alpha"), &SubmitOrderRequest::limit_dry_run(...))`：请求默认 `dry_run=true`；
   响应 `client_order_id=C-R12-001`、`replayed=false`、`result` 六项（outcome/status/reason/code/http_status/currency）
   与 `retryable=false` 一致。
8. 错误 token 客户端 `health()` → `Error::Api { code: "auth_error", status: Some(401), .. }`；
   无 token 客户端 `health()` → 同样 401 `auth_error`。
9. 默认只读客户端：`dry_run=false` 提交 → `Error::InvalidRequest`（客户端本地写门，零 HTTP）；
   `cancel_order` → `Error::InvalidRequest`（零 HTTP）。
10. `with_allow_writes(true)` 客户端：
    - `dry_run=false` 提交 → `Error::Api { code: "write_not_approved", status: Some(403), .. }`；
    - `cancel_order(Some("sim-alpha"), "C-R12-001", &FtCancelOrderRequest::default())` →
      `Error::Api { code: "write_not_approved", status: Some(403), .. }`。

可选：`route_key → 422` 本轮不做（`FtClient` 尚无 route_key 参数面，留给 M7 补全）。

## 5. 本地运行方式（两端就绪后）

```bash
# 终端 A：对端 server harness（stock_broker_ft_server，127.0.0.1 随机端口）
cd ../stock_broker_ft_server
R12_FT_BIND_ADDR=127.0.0.1:0 R12_FT_TOKEN=synthetic-r12-token-001 \
  cargo run --locked --example r12_loopback_server
# 输出：R12_FT_URL=http://127.0.0.1:<port>

# 终端 B：本仓 client 校验（使用上面打印的 URL）
cd broker_client
R12_FT_BASE_URL=http://127.0.0.1:<port> R12_FT_TOKEN=synthetic-r12-token-001 \
  cargo run --locked --no-default-features --features client-ft --example ft_loopback_check
# 全过 exit 0；随后停止终端 A 的进程
```

自动化证据（`evidence_run`，本地 loopback）：由 python 包装脚本启动对端 example、解析
`R12_FT_URL=`、运行 `ft_loopback_check`，结束后 `terminate()` 对端进程；全程无外网、无真实凭证。

## 6. 非目标 / 后续

- 不部署、不启动生产 `ft-broker serve --http`、不接真实非凸网络/凭证/资金。
- `FtClient` 补全（route_key、trades、幂等回放、0.5.0 发布）归 M7。

## 7. 执行结果（2026-12-17）

- **结论：R12 本地 loopback 联调通过**（全部 16 项断言 PASS，仅 `127.0.0.1` 临时端口，合成 token，无外网/真实凭证）。
- 版本/提交：
  - `broker_client`：docs `014bbac4`，feature `404ccfe`，merge `8d4ff98`（M6，lane `broker_client-M6-ce5e1b`）。
  - `stock_broker_ft_server`：M14 harness `e7e70e4` / merge `e71ba9c`；M15 percent-decode `8af0b81` / merge `e228c95`
    （canonical HEAD `22e8e63`，主线 442 tests）。
- 证据（`broker_client/docs/evidence/M6.jsonl`）：E8 canonical E2E exit 0（16 项：
  readonly_client_default / health / accounts / account_for / positions_for / list_orders / get_order /
  submit_dry_run / auth_wrong_token / auth_missing_token / readonly_gate_submit / readonly_gate_cancel /
  writer_client / writer_gate_submit / writer_gate_cancel / summary）；E9–E14 静态全绿
  （`cargo test --locked`、`--all-features`、`--no-default-features --features client-ft`、clippy `-D warnings`、
  fmt `--check`、`cargo build ... --example ft_loopback_check`）。E7 为预检历史失败记录。
- 预检发现的问题与处理：`FtClient` 的 `encode_path_segment` 严格执行百分号编码，`C-R12-001` 发为
  `C%2DR12%2D001`；对端 M8 最初直接按原始 path 段查询 → `get_order` 404 `not_found`。经 main 裁决
  （`msg-20261217-996082-824t`）**不改客户端编码**（既有 tw/unified 测试已固定 `%2D`/`%2E`/`%5F` 行为），
  对端在 M15 增加 path/query 单次 percent-decode（先拆 `/` 再逐段解码、非法 `%` → 400、`+` 不转空格），
  M15 合入后 E8 全 PASS。后续计划在 M7 补 `route_key` 参数面与 `route_key → 422` 验证。
