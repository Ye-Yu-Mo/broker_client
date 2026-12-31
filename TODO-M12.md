---
sha: dadef091a49a3969b9d719fcde176afc7fe8c6f7
status: accepted
tdd: true
---

# TODO-M12: 12-28 实盘准备（D206）——A/TW typed cancel/replace/部分成交 + live 写门禁默认关 + 错误分级 + 协议兼容/演练接口

> **SUPERSEDED（历史归档，2026-12-31 M20 标注）**：本里程碑已验收/已提交；本文件仅作历史记录（内容不删改），现行里程碑进展见 [PLAN.md](PLAN.md) 与 [docs/index.md](docs/index.md)。

> 对应 PLAN：`PLAN.md` §5/§6 M12　状态：**accepted/committed**（TODO 验收 sha `dadef091`；实现 lane 单 commit `fd24729f` → merge canonical `9f1fc7b8`；不 push/不部署）
> 程序阶段：P1　事实基准：2026-12-28（HEAD `dadef09`；M1–M13 已交付；M13 = A 股 DCA 驻留 mock 客户端
> `submit_resting_mock_order`/`get_resting_mock_order`/`match_resting_mock_orders`，mock-only）
> 决策依据：D206（用户 2026-12-24 14:20 CST「12-28 实盘继续推进，不要暂停」；D174/D176/D188 paused 口径作废；
> 准备≠现在下真钱；真实账户启用/实盘下单/参数切换仍须用户最终批准；不改服务端 live gate/不打印凭证/不部署）；
> **2026-12-28 14:52 CST 用户「继续推进A股和台股的定投」——D228 暂停解除，D206 准备 lane 恢复**；
> D249（crypto 模拟盘/冻结）不改变本仓边界。E1 说明：`docs/evidence/M12.jsonl` 的 2026-12-26 E1
> （head `7258edad`、dirty、role main）是旧 lane 残留；其 `submit_resting_mock_order` 补丁已由 M13 replay
> 合入 canonical（`d76c169`/merge `dadef09`），E1 不作为本 M 的 T1–T5 验收证据。
> 关键路径清单：`docs/12-28-live-critical-path.md`。
> 执行者：`todo@broker_client`（red 由 `test@broker_client/M12` 先写）　验收：`plan@broker_client`
> 边界：仅本地 wiremock/fixture 单测与文档；**不网络/不连真实账户或券商/不打印凭证/不真钱/不部署/不 push/tag/publish**；
> 不改服务端 `live_enabled`/`live_gate`/`PAUSE`/`ARM`；不改他仓/pin。

## 0. 边界

**做什么**：
1. **live 写门禁默认关（A + TW）**（`src/client/a/mod.rs`、`src/client/tw.rs`）：
   - `AClient` 新增 builder `with_live_writes(bool)`（默认 `false`）与 `with_live_approval(impl Into<String>)`，
     新增只读查询 `live_write_gate_open() -> bool`（仅当 `live_writes == true` 且 approval id trim 后非空，
     默认 `false`）；
   - `AClient::submit_order`：当请求为 live 写（`!request.mock && !request.dry_run`）且门未开 →
     `Error::InvalidRequest`（消息含 `live write gate` / `approval`）**零 HTTP**；mock / dry-run 照常允许；
     既有 `with_mock_only(true)` 行为保持（其优先拒绝 mock-only 违规，零 HTTP）；
   - `AClient::cancel_order` / `replace_order`：除既有 `mock_only` 拒绝外，还要求 `live_write_gate_open()`
     为真，否则 `Error::InvalidRequest` 零 HTTP；
   - `TwClient` 新增同款 builder/查询 `with_live_writes(bool)`（默认 `false`）、`with_live_approval(...)`、
     `live_write_gate_open() -> bool`；`submit_stock_order`（cancel/replace 亦经此入口）：`request.mock ==
     Some(true)` 为 mock 写始终允许；其余（live/缺省 real 账户）要求门开，否则 `Error::InvalidRequest`
     含 `live write gate`/`approval` 零 HTTP；`init_mock_account`/`mock_account`/`deactivate_mock_account`
     等 mock 账户管理端点不受 live gate 影响；
   - 既有 wiremock 单测中依赖默认客户端发 live/非 mock 写请求的构造点，改为显式
     `with_live_writes(true).with_live_approval("test-approval")` 等 opt-in；**请求体/路径/响应断言与
     golden 字节不变**。
2. **A/TW typed 部分成交/余量/增量 helper + 状态映射**：
   - `src/client/a/types.rs`：`Order` 新增 `is_partially_filled() -> bool`（仅 `state() == Some(PartiallyFilled)`，
     面板 `部分成交`/`部成`；live `Filled` 仍为 `Working` 可能部成，用余量/增量判断，文档注明）、
     `filled_quantity_value() -> Option<f64>`（缺失/非有限/负 → `None`）、
     `remaining_quantity(ordered: f64) -> Option<f64>`（`ordered` 非有限或 `<= 0`、filled 非法或
     `filled > ordered` → `None`，否则 `Some(ordered - filled)`）、`filled_delta(previous: f64) -> Option<f64>`
     （`previous` 非有限/负、filled 非法或 `filled < previous` → `None`，否则 `Some(filled - previous)`）；
     不改变 `is_final`/`is_terminal`/`state`/`was_accepted` 既有语义（M10 golden 不变）；
   - `src/client/tw/types.rs`：新增 `TwOrderState`（`Pending`/`Submitted`/`Accepted`/`PartiallyFilled`/`Filled`/
     `Cancelled`/`Rejected`/`Failed`/`NeedManualReview`）+ `parse(&str) -> Option<Self>`（trim、大小写不敏感，
     接受 `PENDING|SUBMITTED|ACCEPTED|PARTIALLY_FILLED|FILLED|CANCELLED|REJECTED|FAILED|NEED_MANUAL_REVIEW`，
     未知/空→`None`）+ `is_final()`（仅 `Filled|Cancelled|Rejected|Failed` 为 true；`Pending/Submitted/
     Accepted/PartiallyFilled/NeedManualReview` 与未知 false）、`is_partially_filled()`、`is_working()`
     （`Pending|Submitted|Accepted|PartiallyFilled`）；`tw::types::OrderRecord` 新增同口径 helper
     `state()`/`is_final()`/`is_partially_filled()`/`filled_quantity_value()`/`remaining_quantity(ordered)`/
     `filled_delta(previous)`（`f64`，非法/回退/超量 → `None`/false fail-closed，不伪造余量/增量）；
   - **TW 真实 wire 兼容（2026-12-28 只读核对补充）**：tw_server `GET /api/v1/orders/{client_order_id}`
     返回 `attach_order_semantics` 的顶层 `filled_qty`/`remaining_qty`/`cancel_qty`/`avg_price`/`is_final`/
     `status_semantic`/`can_cancel`/`can_replace`/`needs_manual_review`，并把 `stk_code`/`side`/`quantity`/`price`
     放在 `request`/`data` 嵌套对象里；`OrderRecord` 现只认顶层 `filled_quantity`（无 alias）。要求：
     `filled_quantity` 与 `filled_qty` 双读（显式字段优先，缺省回退 `filled_qty`；不得静默伪造 0/None 掩盖非法值），
     保留既有 `filled_quantity` fixture 断言；`filled_quantity_value`/`remaining_quantity`/`filled_delta` 对解析后的
     filled 值沿用 fail-closed 规则；新增一个真实 wire 形状的 wiremock 用例（含嵌套 `request`/`data` 与
     `is_final`/`status_semantic`/`can_cancel`/`can_replace`/`needs_manual_review` 保留在 `extra`）。
3. **统一错误分级**（`src/error.rs`）：
   - 新增 `pub enum ErrorClass { Validation, Authentication, Permission, NotFound, IdempotencyConflict,
     LimitExceeded, RouteError, RateLimited, ServerError, Timeout, Transport, Decode, Unknown }`
     + `as_str(&self) -> &'static str`（snake_case）；
   - `Error::class(&self) -> ErrorClass`：`InvalidRequest`→Validation；`Timeout`→Timeout；`Transport`→Transport；
     `Decode`→Decode；`WebSocket`/`InvalidUrl`/其余→Unknown；`Http{status,..}` 按 status（400→Validation、
     401→Authentication、403→Permission、404→NotFound、409→IdempotencyConflict、422→RouteError、
     429→RateLimited、5xx→ServerError、其余→Unknown）；`Api{code,status,..}` 优先按 code
     （`validation_error`/`invalid_request`→Validation、`auth_error`/`unauthorized`/`token_expire`→Authentication、
     `write_not_approved`/`forbidden`→Permission、`not_found`→NotFound、`idempotency_conflict`→IdempotencyConflict、
     `limit_exceeded`→LimitExceeded、`route_error`→RouteError、`rate_limited`→RateLimited），否则按 status 回退；
     `Error::is_retryable(&self) -> bool`（Timeout/Transport/RateLimited/ServerError 为 true，其余 false；
     写请求仍**永不自动重试**，仅作分类提示）；`Error::is_ambiguous(&self) -> bool`（Timeout/Transport/Decode/
     ServerError/Unknown 为 true，其余 false）与 `is_definite(&self) -> bool`（`!is_ambiguous()`）；
   - 不改变既有 `Error` 变体/字段/Display、错误映射与 HTTP 重试策略（GET 重试、写不重试不变）。
     **兼容注记（2026-12-28）**：既有 `Error::is_retryable()` 已用于 GET 重试（Timeout/Transport；`Http`/
     `Api` status 429/5xx；`Api` status `None`/Decode/WebSocket/InvalidUrl/InvalidRequest 为 false）。实现须保留
     既有单测语义（不得因新增 `RateLimited`/`ServerError` 分类把 `Api{status:None}` 或既有非重试情形变成
     true）；允许在内部按 `class()` 委托但必须逐条回归既有 `error.rs` 单测；写请求永不自动重试/换键。
4. **协议兼容 + 审批/回滚演练接口 + 测试文档**：
   - A：`replace_order` 路径/请求体/新键语义与非原子说明、live `Filled` 在途/部成 vs `Confirmed` 终态、
     mock `Filled` 终态、`panic`/`resume`/`health_live` typed 演练入口与错误分级回归；
   - TW：`cancel_order`/`replace_price`/`replace_quantity`（单字段 replace；同时改价量 400
     `REPLACE_BOTH_FIELDS_UNSUPPORTED` 映射）、mock vs real 语义、`panic`/`resume`/`health`/`health_info`
     只读 preflight 与错误分级回归；
   - 文档：`docs/12-28-live-critical-path.md` 已于 12-26 立项创建 → **更新/补齐**（2026-12-28 恢复状态/
     ETA/关键路径/ops-backlog/审批与回滚边界），不是新建；`docs/a-client-api.md` 与 `docs/tw-client-api.md`
     更新 live write gate 默认关/mock-dry-run 例外/部分成交 helper/错误分级/演练接口；不改 CHANGELOG/版本号。
5. **测试（TDD red → green；wiremock/fixture；不联网/无真实凭证/不真钱）**：
   - 新增 `tests/live_readiness.rs`（`[[test]]` gated `client-a` + `client-tw`）：
     - live write gate 真值表：默认 A/TW 非 mock submit、cancel、replace 全部 `Error::InvalidRequest` 零 HTTP；
       仅 `with_live_writes(true)` 无 approval 仍拒绝；`with_live_approval("id")` 无 live_writes 仍拒绝；
       空白 approval 仍拒绝；两者齐备后放行（wiremock 校验 method/path/query/body/响应）；A mock/dry-run
       与 `submit_mock_order` 默认允许；TW `mock=true` submit 默认允许；`with_mock_only(true)` 旧行为保持；
     - A/TW 部分成交/余量/增量 helper 边界（缺失/负/NaN/回退/filled>ordered → None/false）与状态映射矩阵
       （含 live Filled working、Confirmed、mock Filled、中文面板；TW 全状态/未知/空）；
     - 错误分级矩阵：A/TW/Ft 响应体 400/401/403/404/409/422/429/5xx、Timeout、Transport、Decode、
       无效请求/WebSocket 等 `class()/is_retryable()/is_ambiguous()/is_definite()`，且写 POST 不自动重试；
     - TW 真实 wire 形状 fixture：`GET /api/v1/orders/{cid}` 返回 `filled_qty`/`remaining_qty`/`cancel_qty`/
       `avg_price`/`is_final`/`status_semantic`/`can_cancel`/`can_replace`/`needs_manual_review` 与嵌套
       `request`/`data`，验证 OrderRecord 双读 helper 不返回伪造值且保留 extra；
     - 错误分级兼容回归：既有 `Error::is_retryable` 单测语义逐条保持（含 `Api{status:None}` false、
       Http/Api 429/5xx true、Decode/WebSocket/InvalidUrl/InvalidRequest false）；
     - 协议兼容 wiremock：A replace 请求与响应（含 `-replaced` 新键/400 mock 不支持）、TW cancel/replace_price/
       replace_quantity 请求体与 400 同时改价量错误映射、A/TW panic/resume/health 只读/控制 typed 调用；
     - 既有 golden 回归：`tests/a_mock_readonly.rs`、`tests/unified.rs` 与 crate 内测试在 opt-in live gate
       后请求字节/断言语义不变；
   - 既有测试仅允许为 live write gate opt-in 调整客户端构造（不改请求体/路径/响应 golden 断言）。

**不做什么**：
- 不改 `stock_broker_a_server`/`stock_broker_tw_server`/`stock_broker_ft_server`/`ex_monitor`/`ft_slicing`/
  `console`/`trading_protocol` 等他仓代码/配置/pin；不改服务端 `live_enabled`/`live_gate`/token/白名单/
  交易日历；不真实下单/不真钱/不 live/不打印或提交凭证；不改 `PAUSE`/`ARM`；不 `ops_request`/不部署/不 push/tag/publish。
- 不 bump 版本、不改 `Cargo.toml` 依赖/features/`Cargo.lock`、不改 `CHANGELOG.md` 版本头。
- 不做统一 `BrokerClient` trait 的 replace/写门改造（另立）；不改 FtClient（M11 已完成）；
  不做消费仓（ex_monitor/ft_slicing/console）pin 升级/适配。
- **本 M 不含（2026-12-28 盘点确认，后继提案 M14/M15）**：A `POST /v1/orders/{id}/sync` 的 typed
  `sync_order`/`fills[]` 增量、`GET /v1/reconcile`、`/health.live_gate` 解析（等 a_server M18 B3/B4 契约）；
  A 驻留 mock 的 scoped cancel/replace（M13 已知阻塞：M17 通用 cancel 无原子 mock/account/resting 校验，
  等 a_server 服务端契约）；也不改 M13 已合入的 mock-only 三入口语义（`submit_resting_mock_order` 等）。

### 0.1 影响文件

- **影响文件**:
  - `src/error.rs`
  - `src/client/a/types.rs`
  - `src/client/a/mod.rs`
  - `src/client/tw/types.rs`
  - `src/client/tw.rs`
  - `tests/live_readiness.rs`
  - `tests/a_mock_readonly.rs`
  - `tests/unified.rs`
  - `Cargo.toml`
  - `docs/12-28-live-critical-path.md`
  - `docs/a-client-api.md`
  - `docs/tw-client-api.md`

> `Cargo.toml` 仅允许新增 `[[test]] name = "live_readiness"` / `path = "tests/live_readiness.rs"` /
> `required-features = ["client-a", "client-tw"]`；不改依赖/features/版本。`tests/a_mock_readonly.rs`、
> `tests/unified.rs` 仅允许 live write gate opt-in 的客户端构造调整（请求字节/既有断言语义不变）。
> 若需清单外文件先停下问 plan。`PLAN.md` / `TODO-M12.md` / `docs/evidence/M12.jsonl` 由 workflow 管理，不在此清单。
- **测试命令**：`cargo test --locked --test live_readiness`
- **回归命令**：`cargo test --locked --all-features && cargo test --locked && cargo clippy --locked --all-targets --all-features -- -D warnings && cargo fmt --all -- --check`

## 1. 任务

### T1 — live 写门禁默认关（A + TW，fail-closed 零 HTTP）

- [ ] `AClient`/`TwClient` 新增 `with_live_writes(bool)` 默认 false、`with_live_approval(...)`、`live_write_gate_open()`。
- [ ] A：live submit/cancel/replace 默认 `Error::InvalidRequest` 零 HTTP；mock/dry-run/`submit_mock_order` 允许；`mock_only` 旧行为保持。
- [ ] TW：`submit_stock_order` 非 mock（含 cancel/replace）默认拒绝零 HTTP；`mock=true` 允许；mock 账户管理端点不受影响。
- [ ] 既有 wiremock 测试构造点 opt-in；请求字节/golden 断言不变。

### T2 — A/TW 部分成交/余量/增量 helper 与状态映射

- [ ] `a::Order::{is_partially_filled, filled_quantity_value, remaining_quantity, filled_delta}`（边界 fail-closed）。
- [ ] `TwOrderState` + parse/is_final/is_partially_filled/is_working；`tw::types::OrderRecord` 同口径 helper。

### T3 — 统一错误分级（`src/error.rs`）

- [ ] `ErrorClass`（13 类）+ `as_str`；`Error::class()`/`is_retryable()`/`is_ambiguous()`/`is_definite()` 按 §0 映射。
- [ ] 不改变现有 `Error` 变体/Display/HTTP 重试策略（写 POST 不重试）。

### T4 — 协议兼容/演练接口文档

- [ ] `docs/12-28-live-critical-path.md`（关键路径/ops-backlog/边界）更新（2026-12-28 已存在）；
- [ ] `docs/a-client-api.md` + `docs/tw-client-api.md` 更新 live gate/helper/错误分级/TW `filled_qty` wire/演练入口；不改版本/CHANGELOG。

### T5 — 测试（red 由 test@broker_client/M12 先写）

- [ ] `tests/live_readiness.rs` 覆盖 §0 第 5 项全部矩阵/负例/正例/错误映射/演练/回归；
- [ ] 既有 `tests/a_mock_readonly.rs`/`tests/unified.rs`/crate 单测 opt-in 后 golden 不变。

## 验收标准

- [x] A/TW 默认构造下 live/真实账户写全部 `Error::InvalidRequest` 且 wiremock 零请求；仅 `with_live_writes(true)` 或仅 approval 或空白 approval 仍拒绝；两者齐备放行
- [x] A mock/dry-run/`submit_mock_order` 与 TW `mock=true` 默认允许；`with_mock_only(true)` 旧行为保持
- [x] A/TW 部分成交/余量/增量 helper 对缺失/负/NaN/回退/filled>ordered 返回 `None`/false，不伪造；TW 状态矩阵未知 fail-closed
- [x] TW `OrderRecord` 对真实 wire `filled_qty`/`filled_quantity` 双读 + 真实形状 wiremock fixture 通过（嵌套 request/data 保留 extra）；既有 fixture 断言不变
- [x] `ErrorClass::class()/is_retryable()/is_ambiguous()/is_definite()` 对 400/401/403/404/409/422/429/5xx/Timeout/Transport/Decode/Unknown 映射正确，且既有 `Error::is_retryable` GET 重试单测语义不回归
- [x] A/TW replace/cancel 请求体/路径/响应与错误映射 wiremock 通过；写 POST 不自动重试
- [x] A/TW panic/resume/health/health_live 演练入口 typed 调用测试通过；既有 golden 请求字节不变
- [x] `cargo test --locked --test live_readiness`、`cargo test --locked --all-features`、`cargo test --locked` 全绿
- [x] `cargo clippy --locked --all-targets --all-features -- -D warnings` exit 0；`cargo fmt --all -- --check` exit 0
- [x] `Cargo.toml` 仅新增 `[[test]] live_readiness`（无依赖/features/版本改动）；版本仍 0.5.0、CHANGELOG 未改
- [x] 文档 `docs/12-28-live-critical-path.md` + `docs/a-client-api.md` + `docs/tw-client-api.md` 更新；`scope_check` PASS；不改他仓/服务端 live gate/凭证/PAUSE/ARM；未 tag/push/publish/部署

## 4. 证据命令（`evidence_run(M12)`）

```bash
cargo test --locked --test live_readiness
cargo test --locked --all-features
cargo test --locked
cargo clippy --locked --all-targets --all-features -- -D warnings
cargo fmt --all -- --check
git diff --stat HEAD   # 核对仅影响文件
```

## 5. 兼容性与回滚

- 兼容：新增 builder/只读 gate 查询/helper/错误分级 API；默认 live 写关闭是 D206 明确要求的行为变更
  （mock/dry-run/mock 账户路径不变；既有测试经显式 opt-in 保持请求字节与 golden 断言）；A M10 golden 不变。
- 风险：默认 live 写关闭会使未 opt-in 的既有 live 写调用方返回 `InvalidRequest`（fail-closed 预期）；
  TW cancel/replace 若不带 mock 标记也需 gate 开启（保守）。消费仓需在升级 pin 时显式配置。
- 回滚：revert 本 M commit 即回旧默认；不改服务端/配置/数据；无部署。

## 6. 提交与交付

- TDD：plan spawn `test` red（lane）→ todo green → test verify → plan 验收 →
  `commit_request(repo="broker_client", milestone="M12", ...)` → main/user 批准 → `commit`（不 push）。
- **2026-12-28 恢复执行记录**：14:22 CST `scope_check(M12)` PASS；启动 test red lane
  `broker_client-M12-958652`（dispatch `ctx_0c47393a866a`，worktree=lane）。滚动 ETA：red handoff 15:30；
  todo green 17:15；test verify 17:45；plan accept + commit_request 18:00（硬底线 18:30 CST）；经批准 commit。
- 与 D206 并行 lane 解耦：a_server/tw_server 服务端 live gate/凭证/交易日历归各自仓；
  ft_slicing/ex_monitor/console 适配另立；本仓准备≠现在下真钱。

## 验收记录

- 2026-12-28T06:52:35.462Z **通过** by plan — head dadef091 (dirty)
  - 依据: git diff --stat HEAD (exit 0)

