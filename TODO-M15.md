---
tdd: true
status: planned
---

# TODO-M15: A 股驻留 mock scoped cancel/replace（M13 阻塞解除；等 a_server M20 契约）

> 对应 PLAN：`PLAN.md` §5/§6 M15　状态：**planned — blocked-by a_server M20（延后；a_server M20 仍 planned/未交付）**（草案，待 main 确认 + a_server M20 契约定稿/落地；不 claim/spawn 实现）
> 程序阶段：P1　事实基准：2026-12-28（canonical `9f1fc7b8`，M12 已合并；M1–M13 已交付）
> 决策依据：D206/D228 解除（用户 2026-12-28 14:52 CST 恢复 A/TW 定投准备）；代理 2026-12-28 14:40
> 技术决定（a_server 立 M20 原子 scope cancel/replace 契约；main 14:41/14:46 转）；M13 交付说明
> （M17 通用 cancel/replace 缺原子 mock/account/resting scope 校验，broker_client 保留 mock-only 零 HTTP
> 拒绝）；`docs/12-28-live-critical-path.md` BC-L9；main 2026-12-28 15:00「M14/M15 的 PLAN/TODO 草案可以
> 先写并提 commit_request 供审阅，**不要 claim/spawn 实现**」。
> 执行者：`todo@broker_client`（TDD red 由 `test@broker_client/M15`；**待 main 确认与 a_server M20 契约落地后**）
> 验收：`plan@broker_client`
> 边界：仅本地 wiremock/fixture 单测与文档；**不网络/不连真实账户或券商/不打印凭证/不真钱/不部署/**
> **不 push/tag/publish**；不改 a_server/他仓/服务端 live gate/`live_enabled`/`PAUSE`/`ARM`；
> 不改 M12 live 写门禁默认关；不改 M13 已合入三入口语义；不改版本/CHANGELOG/`Cargo.lock`/依赖/features。

## 0. 依赖与前置（未满足前不进入 todo_ready）

- **blocked-by a_server M20（延后，2026-12-31）**：a_server PLAN/status 显示 M20 仍为 `planned`（未交付/未合并）；
  本节契约为草案，M15 延后，不 claim/spawn，待 a_server M20 落地/验收后由 main 确认再转 `todo_ready`。
- **服务端契约**：`stock_broker_a_server` M20（`PLAN.md` §6 M20，2026-12-28 14:40 代理决定；排期
  12-29 12:30 起，M18 合入后；**仅离线 mock-only**）。对接字段（草案，以 M20 `docs/mock-resting-scope-contract.md`
  + `TODO-M20.md` 定稿为准）：
  - `POST /v1/orders/{client_order_id}/cancel` 请求体新增可选 `scope`：
    `scope: { account: string（必填，trim 非空，精确匹配 record.account）, symbol?: string,
    parent_id?: string }`；`scope` 出现时要求目标 `mock == true`、`dry_run == false`、
    `mock_execution == "resting"`；
  - 错误码：畸形 scope → 400 `cancel_scope_invalid`（replace 为 `replace_scope_invalid`）；
    账户/标的/parent 不匹配或目标非 resting mock → 409 `cancel_scope_mismatch`（replace 为
    `replace_scope_mismatch`）；订单不存在 → 404 `not_found` 不变；错误体只含 `code`+通用 message；
  - `POST /v1/orders/{client_order_id}/replace` 增同一 `scope` 对象；匹配才进入 M17 既有 risk/parent
    cap/占用校验与改单；
  - scope 校验与状态变更在同一 `order_gate` 临界区（原子无 TOCTOU）；校验失败零变更/零 audit/WS；
    scope 校验先于终态幂等返回（错误 scope 对已 Cancelled 仍 409；同 scope 幂等 200）。
- 待 a_server M20 契约落地/验收并给出最终字段/错误码后，plan 更新本 TODO 为 `todo_ready` 并报 main
  确认；**M15 依赖 M20，不依赖 M14**（但可复用 M12 ErrorClass/部分成交 helper）。
- 下游：M20 验收 + broker_client M15 接线 + 版本/pin 升级（main/user 决定）后，解除 ft_slicing
  Plan1LegBroker / A 股信号镜像对驻留 mock 撤改的阻塞。

## 0.1 边界

**做什么**：
1. **typed scope 模型**（`src/client/a/types.rs`）：
   - 新增 `RestingMockScope { account: String, symbol: Option<String>, parent_id: Option<String> }`，
     序列化为 `{account, symbol?, parent_id?}`（`Option::None` 省略；未知字段不序列化）；构造时校验
     `account` 非空/trim 后有效（`validate_mock_account_label` 口径，拒绝服务端保留名 `default`）、
     `symbol`/`parent_id` 非空白字符串（若提供）；提供 `from_account(account)` 便捷构造；
   - 请求体类型 `ScopedCancelRequest{ reason?, scope }`（与现有 `CancelRequest` 区分，不改既有
     `CancelRequest` 序列化）；`ScopedReplaceRequest`：复用既有 `ReplaceRequest` 校验
     （至少 `new_price`/`new_quantity` 之一 + 数值校验）并附加 `scope`（不得改变既有 `ReplaceRequest`
     字段/序列化 golden）。
2. **`AClient::cancel_resting_mock_order(account, client_order_id, scope, reason) -> Result<Order>`**
   与 **`AClient::replace_resting_mock_order(account, client_order_id, request, scope) -> Result<Order>`**：
   - **必须 `with_mock_only(true)`**（与 M13 `resting_account` 同口径；未开 → `InvalidRequest` 零 HTTP）；
     显式 `account` 与 `scope.account` 必须一致（不匹配客户端零 HTTP 拒绝）；COID 通过 M13
     `validate_resting_order_id`；request 校验失败零 HTTP；
   - 写请求走 **single-hop** `resting_http`（M13 `submit_resting_mock_order`/`match_resting_mock_orders`
     同款：不跟随重定向/不自动重试/不换键/不降级），路径
     `POST /v1/orders/{encoded_id}/cancel` / `POST /v1/orders/{encoded_id}/replace`（编码同 M13 ID 规则）；
   - 响应解析为 `Order` 并 **fail-closed 校验**：`mock == Some(true)`、`dry_run == Some(false)`、
     `mock_execution == Some("resting")`、COID/标的/parent（如返回）/账户（若返回）与 scope 匹配；
     非 resting/real/legacy immediate/dry-run/跨账户/跨标的 → 拒绝，不暴露错误归因的订单；
   - 服务端错误：400 `cancel_scope_invalid`/`replace_scope_invalid`、409 `cancel_scope_mismatch`/
     `replace_scope_mismatch`、404 `not_found` 保留为 `Error::Api{code,status,..}`（不得吞掉 code 或
     伪装成 `InvalidRequest`）；`ErrorClass` 按 M12 规则（status 400→Validation、409→IdempotencyConflict、
     404→NotFound）；未知字段保留 `extra`;
   - 保留 M13 三入口（`submit_resting_mock_order`/`get_resting_mock_order`/`match_resting_mock_orders`）
     语义与既有测试 golden 不变；泛用 `cancel_order`/`replace_order` 在 `with_mock_only(true)` 下仍零 HTTP
     拒绝不变；`with_live_writes` 默认关不影响 mock-only 新入口（mock 路径不要求 live gate）。
3. **测试**：新增 `tests/a_mock_resting_scope.rs`（`#![cfg(feature = "client-a")]`，按 M13 自动发现）：
   - 成功路径：scoped cancel（Working→Cancelled/保留 fills）、scoped replace_price/replace_quantity
     （请求字节含 scope 精确字段序/无反斜杠/无未知字段；new_price 或 new_quantity 单字段）；
   - 负例/零 HTTP：未 mock_only、account 空/`default`/非法、account 与 scope 不一致、COID 空/非法、
     replace 无新价量/非法数值、scope symbol/parent 空白；均 `InvalidRequest` 零 HTTP；
   - 401/403/404/409/400 错误映射：`cancel_scope_mismatch`/`replace_scope_mismatch`/`cancel_scope_invalid`/
     `replace_scope_invalid`/`not_found` 保留 code+status，ErrorClass 正确；5xx/timeout 不自动重试（wiremock
     断言 1 次请求）；不跟随 302 重定向；
   - 响应 fail-closed：real/dry-run/非 resting/COID/标的/parent/账户不匹配、缺字段/未知状态拒收；
   - 回归：M13 `tests/a_mock_resting.rs` 与 M12 `tests/live_readiness.rs`/`a_mock_readonly.rs`/`unified.rs`
     既有断言不变；
   - 文档：`docs/a-client-api.md` 更新 scoped cancel/replace 字段、错误码、mock-only/single-hop 约束、
     与 a_server M20 契约对齐表、M13 阻塞解除路径；不改 CHANGELOG/版本。

**不做什么**：
- 不改 `stock_broker_a_server`（含 M17/M20）/`ft_slicing`/`ex_monitor`/`console` 等他仓代码/配置/pin；
  不改服务端 `live_enabled`/`live_gate`/token/白名单/交易日历；不真实下单/不真钱/不 live/不打印或提交
  凭证；不改 `PAUSE`/`ARM`；不 `ops_request`/不部署/不 push/tag/publish。
- 不做 M14 sync/reconcile/live_gate（另 M）；不改 M13 M17 契约之外的 mock 撮合/成交价语义；不做消费仓
  升级/pin 不 bump 版本/不改 `Cargo.lock`；不改 FtClient；不改泛用 A `cancel_order`/`replace_order`
  的非 mock-only 语义（其 live 路径已由 M12 gate 默认拒绝）。

### 0.2 影响文件（草案；待 a_server M20 契约定稿后确认）

- **影响文件**:
  - `src/client/a/mod.rs`
  - `src/client/a/types.rs`
  - `tests/a_mock_resting_scope.rs`
  - `docs/a-client-api.md`
- **测试命令**：`cargo test --locked --features client-a --test a_mock_resting_scope`（待实现后定稿）
- **回归命令**：`cargo test --locked --all-features && cargo test --locked && cargo clippy --locked --all-targets --all-features -- -D warnings && cargo fmt --all -- --check`

## 1. 任务（草案）

### T1 — `RestingMockScope` + scoped cancel/replace 请求体与门禁

- [ ] `RestingMockScope` 校验/序列化；`ScopedCancelRequest`/`ScopedReplaceRequest`（复用 ReplaceRequest 校验）。
- [ ] 两入口要求 `with_mock_only(true)`、显式 account 一致、COID 合法；违规 `InvalidRequest` 零 HTTP。

### T2 — `cancel_resting_mock_order` / `replace_resting_mock_order`

- [ ] single-hop 写（不重定向/不重试/不换键）；响应 Order fail-closed（mock=true/dry_run=false/
      resting/COID/scope 匹配）；错误 code/status 保留（400/404/409 等）。

### T3 — 测试与文档

- [ ] `tests/a_mock_resting_scope.rs` 覆盖成功/零 HTTP 负例/错误映射/不重试/响应 fail-closed/M13+M12 回归；
- [ ] `docs/a-client-api.md` 更新 scoped 撤改/错误码/与 M20 对齐；版本/CHANGELOG 不变。

## 验收标准（草案）

- [ ] 成功 scoped cancel/replace 请求体精确（`scope:{account,symbol?,parent_id?}` + 单字段 replace）；只发 1 次写请求、不重试/不跟随重定向
- [ ] 未 mock_only/account 空或 `default`/account 与 scope 不一致/COID 非法/ replace 无新价量 全部 `InvalidRequest` 零 HTTP
- [ ] 响应非 mock/dry-run/非 resting/跨账户/跨标的/parent 不符/非法字段 fail-closed；合法响应 typed `Order` + extra 保留
- [ ] 400 `cancel_scope_invalid`/`replace_scope_invalid`、409 `cancel_scope_mismatch`/`replace_scope_mismatch`、404 `not_found` 保留 code+status，ErrorClass 正确
- [ ] M13 三入口语义/既有测试与 M12 测试零回归；泛用 cancel/replace 在 mock_only 下仍零 HTTP 拒绝
- [ ] `cargo test --locked --features client-a --test a_mock_resting_scope`、`cargo test --locked --all-features`、`cargo test --locked` 全绿
- [ ] `cargo clippy --locked --all-targets --all-features -- -D warnings` exit 0；`cargo fmt --all -- --check` exit 0
- [ ] 版本仍 0.5.0、CHANGELOG/Cargo.lock/依赖/features 未改；文档 `docs/a-client-api.md` 更新；`scope_check` PASS；不改他仓/服务端 live gate/凭证/PAUSE/ARM；未 tag/push/publish/部署

## 4. 证据命令（`evidence_run(M15)`，待定稿）

```bash
cargo test --locked --features client-a --test a_mock_resting_scope
cargo test --locked --all-features
cargo test --locked
cargo clippy --locked --all-targets --all-features -- -D warnings
cargo fmt --all -- --check
git diff --stat HEAD
```

## 5. 兼容性与回滚

- 兼容：全部 additive（新类型/新入口/新测试/文档）；既有 `CancelRequest`/`ReplaceRequest`/M13 三入口/
  泛用写入口与 M12 gate 行为不变；mock-only 路径不变。
- 风险：a_server M20 最终字段/错误码若与草案不同，须先更新本 TODO/wiremock fixture 再启动；客户端
  不做先 GET 再写或重试；服务端原子 scope 校验是唯一安全边界，客户端只 fail-closed 解析。
- 回滚：revert M15 commit；不改服务端/配置/数据；无部署。

## 6. 提交与交付

- 前置：main 明确确认 + a_server M20 契约定稿/验收（预计 12-29 21:30 后）→ plan 更新本 TODO 为
  `todo_ready` 并 `scope_check` → spawn test red lane → todo green → test verify → plan accept →
  `commit_request` → main/user 批准 → commit（不 push）。
- **当前状态：draft/planned，不 claim/spawn 实现；M20 契约落地前不得启动 lane。**
