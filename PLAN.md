# PLAN: broker_client — A/TW 客户端契约对齐

> 版本：v0.4.x　日期：2026-12-10　作者：plan@broker_client
> 程序阶段：P1　状态：active
> 契约：`broker-http-v1` @ `stock_broker_a_server@v0.4.1`（pinned_sha 4abff1f；v0.4.2 未打 tag，pin 由 main/user 决定）
> TW 事实基准：`stock_broker_tw_server@v0.1.10`

## 1. 目标

把 Rust 异步客户端库 `broker_client` 对齐到 `stock_broker_a_server` / `stock_broker_tw_server` 的当前接口，
在保持**非破坏、不影响 live**的前提下补齐类型化字段与统一抽象。

## 2. 非目标

- 不做全量 parity 审计（逐条比对 server HEAD 的全部路由/事件）。
- 不改行情/策略；不动 live；不部署。
- 不 bump `Cargo.toml` 版本、不打 tag、不改 `program.yaml` 契约 pin（由 main/user 决定）。

## 3. 前置条件与依赖

- 契约版本 / pinned SHA：`broker-http-v1` = `stock_broker_a_server@v0.4.1`；A server 现为 0.4.2（未打 tag）。
- 其他仓的依赖：`ex_monitor` / `stock_broker_a_server` 使用本库，接口保持向后兼容。
- 已交付基线：0.4.1（`release/v0.4.1`，`e3a09d9` / `f9da621` / `c579360`）已实现 2026-09 那轮 mock/ap_code/统一 trait/新事件；
  该轮 TODO 已归档到 `docs/archive/m1-delivered-2026-09-mock-adaptation.md`。

## 4. 不可违反的约束

- 现有方法签名语义、写操作重试策略不变；新增字段一律 `Option` + `skip_serializing_if`。
- 不携带新字段时请求体与 0.4.1 **逐字节一致**。
- TW server 0.1.10 只做回归，不引入新 schema。

## 5. 里程碑总览

| M | 名称 | 目标 | 验收 | 依赖 |
|---|---|---|---|---|
| M1 | 适配 A / TW server 最新一轮更新（A 0.4.2 多账户归因） | `Order.account` 类型化；统一 `init_mock_account` 尊重 `account`；trait 按名读模拟账户；文档/测试 | 见 `TODO-M1.md` §3 | 0.4.1 基线 |
| M2 | A 股字段契约对齐（B6）+ 多账户回归 | A 响应类型按 server 真实 JSON 名/语义映射（资金/持仓/订单/盈亏/状态）；parity 表；回归 M1 多账户 | 见 `TODO-M2.md` §5 | M1 已验收（f3e5c9e） |

## 6. 里程碑详情

### M1 — 适配 A / TW server 最新一轮更新（A 0.4.2 多账户归因）

- 背景：A server 0.4.2 引入「按名隔离的模拟账户」并把 `account` 写进 `OrderRecord`；客户端 0.4.1
  已支持 `mock_account_for`，但 `a::Order` 未类型化 `account`，统一 `BrokerClient::init_mock_account`
  的 A 实现忽略 `request.account`，统一抽象也无法按名读 A 模拟账户。
- 目标：补齐上述三项，保持非破坏。
- 交付物：见 `TODO-M1.md` §1（T1–T5）。
- 非目标：tag/发布/契约 pin；全量 parity；TW 新 schema。
- 验收标准（可执行）：
  - [ ] `cargo test --locked --all-features` 全绿（含新增多账户用例）。
  - [ ] `cargo fmt --all -- --check`、`cargo clippy --locked --all-targets --all-features -- -D warnings`、`cargo doc --no-deps --all-features` 全绿。
  - [ ] 不携带 `account` 时 A 请求体与 0.4.1 逐字节一致。
- 证据要求：`evidence_run(M1)` 记录上述命令。
- 风险 / 回滚：全部为增量字段/默认方法；回滚 = revert 本 M 提交，无运行时/live 影响。

### M2 — A 股字段契约对齐（B6）+ 多账户回归

- 背景：`docs/08-issues.md` B6 —— 客户端 A 股响应类型的 Rust 字段名与 server JSON 不一致，
  持仓/资金/订单的关键值静默落进 `extra`（`quantity` vs `total`、`cost_price` vs `cost`、
  `last_price` vs `current_price`、`cash` vs `cash_balance`、`market_value` vs
  `total_market_value`、`order_no` vs `contract_id`、`fill_price` vs `filled_price`、
  `today_pnl` vs `day_pnl`、`created_at` vs `created_at_ms`）。mock 路径字段恰好对得上，
  所以线上真实账户一接就静默变空；`ex_monitor` 再 `unwrap_or(0)`。
- 目标：以**非破坏**方式（`serde(alias)` + 新增 `Option` 字段）让 A 响应类型按 server 真实
  JSON 名解析；统一视图同步；补 `OrderState` 语义化（server `Filled` = 已报、`Confirmed` = 已成）；
  产出 parity 表与契约测试。
- 范围边界：只动 A 客户端反序列化/统一映射/测试/文档；不改 server、不改 TW schema
  （TW 0.1.10 仅回归）、不改请求体、不动 live、不碰 `ex_monitor` 的 mock/live 开关。
- 交付物：见 `TODO-M2.md` §3（T1–T7）。
- 非目标：bump 版本、打 tag、契约 pin、push、部署；全量 parity；M7 前向埋点字段类型化。
- 验收标准（可执行）：见 `TODO-M2.md` §5。
- 真钱边界（`Q-broker_client-002` = **A**，2026-12-10 main 答复）：B6 修好后 `a::Position` 会真正填值，
  `ex_monitor` 的 `missing_snapshot` 天然拒单条件消失（审查 R2）；本 M 不改变任何 live 开关，
  **只做 B6 契约对齐**，是否允许 `mock=false` 由 main/user 在 `ex_monitor` 侧另立里程碑
  （live 硬闸 + 影子期）决定，完成前保持 mock。
- 证据要求：`evidence_run(M2)` 记录 TODO §6 的命令。
- 风险 / 回滚：alias/新增字段均为反序列化侧增量；回滚 = revert 本 M 提交，无运行时/live 影响。
