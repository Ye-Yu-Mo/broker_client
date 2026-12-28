---
tdd: true
status: planned
---

# TODO-M14: A 股 live typed 后续（`sync_order`/`fills[]`/`reconcile`/`health.live_gate` + 协议兼容）

> 对应 PLAN：`PLAN.md` §5/§6 M14　状态：**planned（草案，待 main 确认 + a_server M18 B3/B4 契约定稿；不 claim/spawn 实现）**
> 程序阶段：P1　事实基准：2026-12-28（canonical `9f1fc7b8`，M12 已合并；M1–M13 已交付）
> 决策依据：D206/D228 解除（用户 2026-12-28 14:52 CST 恢复 A/TW 定投准备）；D249 边界；
> 2026-12-28 只读盘点（12-28 live 关键路径 B7 跨仓 typed client 对齐）；`docs/12-28-live-critical-path.md` BC-L8；
> main 2026-12-28 15:00「M14/M15 的 PLAN/TODO 草案可以先写并提 commit_request 供审阅，**不要 claim/spawn 实现**」。
> 执行者：`todo@broker_client`（TDD red 由 `test@broker_client/M14`；**待 main 确认与 a_server M18 契约落地后**）
> 验收：`plan@broker_client`
> 边界：仅本地 wiremock/fixture 单测与文档；**不网络/不连真实账户或券商/不打印凭证/不真钱/不部署/**
> **不 push/tag/publish**；不改 a_server/他仓/服务端 live gate/`live_enabled`/凭证/`PAUSE`/`ARM`；
> 不改 M12 live 写门禁默认关；不改版本/CHANGELOG/`Cargo.lock`/依赖/features（`Cargo.toml` 仅可加 `[[test]]`）。

## 0. 依赖与前置（未满足前不进入 todo_ready）

- **服务端契约**：`stock_broker_a_server` M18 T1/T4/T6（`TODO-M18.md` 草案）：
  - `/health` 与 `/v1/health` additive `live_gate: {live_enabled, live_ready, blocking_reasons: []}`；
  - `POST /v1/orders/{id}/sync`：只读面板刷新，返回 additive `is_final`/`status_semantic`（含
    `partially_filled`）/`filled_quantity`/`fills[]`（`{seq, price, quantity, filled_at_ms}`）/`fill_price`；
    按 `(order_id, seq)` 幂等增量；`live_enabled=false` → 403 `live_disabled`；mock 订单 sync → 400；
  - `GET /v1/reconcile?day=YYYY-MM-DD`：只读 `{ok, diffs: [...]}`；一致/差异/锁屏/空读数路径；无写副作用。
- 待 a_server M18 合入/验收并给出 `docs/api.md` 最终字段/错误码后，plan 更新本 TODO 为 `todo_ready`
  并报 main 确认；**M14 不依赖 a_server M20**（live 路径不变）。
- 复用 M12：`ErrorClass`/`Error::{class,is_retryable,is_ambiguous,is_definite}`、A `Order` 部分成交/
  余量/增量 helper、`AClient` live write gate 默认关（`with_live_writes`/`with_live_approval`/
  `live_write_gate_open`）。

## 0.1 边界

**做什么**：
1. **`AClient::sync_order(client_order_id) -> Result<Order>`**（或按 a_server 契约命名的 typed 回执）：
   - `POST /v1/orders/{client_order_id}/sync`；校验 COID 非空/合法（与 M13 `validate_resting_order_id`
     同口径）；**live 写门禁**：`sync_order` 视为 live 写，门未开 → `Error::InvalidRequest`（含
     `live write gate`/`approval`）**零 HTTP**；`with_mock_only(true)` 按旧行为零 HTTP 拒绝；不自动重试/
     不重定向/不换键；
   - 解析 additive 字段：`is_final`/`status_semantic`/`filled_quantity`/`fills[]`/`fill_price`；未知/缺省
     字段 fail-closed（`fills` 缺省按契约 `[]`/`null` 解析为空/None，不伪造成交；每笔 fill 需
     `seq`/`price`/`quantity`/`filled_at_ms` 类型化，缺失/非法不静默合成）；保留 `extra` 与既有 `Order`
     字段/golden；客户端只解析服务端幂等结果，不在本地重复累加 `(order_id, seq)`；
   - 403 `live_disabled`→`Error::Api`（`ErrorClass::Permission`）；mock sync 400→`Validation`；409/5xx 按
     `ErrorClass`；写 POST 永不自动重试。
2. **`AClient::reconcile(day) -> Result<ReconcileReport>`**：
   - `GET /v1/reconcile?day=YYYY-MM-DD`（只读，无写门）；客户端严格校验 `day` 为真实日期
     `YYYY-MM-DD`（非法 → `Error::InvalidRequest` 零 HTTP）；`ReconcileReport{ok, diffs, extra}`，
     `ok` 缺失/非布尔 → `None`（fail-closed：不得把缺失当 `true`）；未知字段保留 `extra`；
   - 不写库/不改单/无副作用；错误分级复用 M12。
3. **health typed `live_gate`**：`a::Health` / `HealthLive` / `HealthInfo`（及需要时的统一 `Health`）
   additive 解析 `live_gate: Option<LiveGateStatus{ live_enabled: Option<bool>, live_ready:
   Option<bool>, blocking_reasons: Vec<String>, extra: Value }>`；旧服务缺省 → `None`；不泄漏
   token/凭证/原始敏感值；既有字段/Display/golden 不变。
4. **协议兼容 + 测试 + 文档**：
   - 新增 `tests/live_followup.rs`（`#![cfg(feature = "client-a")]` 或 `[[test]]` gated `client-a`）：
     sync 状态序列 `Working → PartiallyFilled（多笔 fills 增量）→ Confirmed`、重复 sync 幂等解析、
     `live_enabled=false` 403 `live_disabled`、mock sync 400、门关零 HTTP、不重试；reconcile 一致/差异/
     空读数/非法 day 零 HTTP、`ok` 缺失 fail-closed；health/health_live `live_gate` 解析与旧 payload
     兼容、无敏感值；M12 既有测试/golden 回归；
   - 更新 `docs/a-client-api.md`（sync_order/reconcile/health.live_gate/门禁/错误分级/演练）；
     不改 CHANGELOG/版本。
5. **不改变**：M12 既有 `Order` 语义（`is_final`/`is_terminal`/`state`/部分成交 helper）、A/TW live
   写门禁默认关与拒绝消息、`with_mock_only` 旧行为、既有请求体/路径/响应 golden。

**不做什么**：
- 不改 `stock_broker_a_server`/`stock_broker_tw_server`/`ft_slicing`/`ex_monitor`/`console` 等他仓代码/
  配置/pin；不改服务端 `live_enabled`/`live_gate`/token/白名单/交易日历；不真实下单/不真钱/不 live/
  不打印或提交凭证；不改 `PAUSE`/`ARM`；不 `ops_request`/不部署/不 push/tag/publish。
- 不做 M15 scoped 驻留 mock cancel/replace（另 M）；不做消费仓 pin 升级/适配；不 bump 版本/不改
  `Cargo.lock`；不改 FtClient。

### 0.2 影响文件（草案；待 a_server M18 契约定稿后确认）

- **影响文件**:
  - `src/client/a/mod.rs`
  - `src/client/a/types.rs`
  - `tests/live_followup.rs`
  - `Cargo.toml`（仅允许新增 `[[test]] live_followup`；不改依赖/features/版本）
  - `docs/a-client-api.md`
- **测试命令**：`cargo test --locked --test live_followup`（待实现后定稿）
- **回归命令**：`cargo test --locked --all-features && cargo test --locked && cargo clippy --locked --all-targets --all-features -- -D warnings && cargo fmt --all -- --check`

## 1. 任务（草案）

### T1 — `sync_order` typed live 状态同步 + 写门

- [ ] `AClient::sync_order` + typed `fills[]`/`status_semantic`/`fill_price`/`is_final` 解析（fail-closed）。
- [ ] live 写门默认关零 HTTP；`with_mock_only` 拒绝；403 `live_disabled`→Permission；写 POST 不重试。

### T2 — `reconcile` 只读 typed

- [ ] `AClient::reconcile(day)` + 严格 day 校验 + `ReconcileReport{ok, diffs, extra}`（`ok` 缺失 fail-closed）。

### T3 — health `live_gate` typed

- [ ] `a::Health`/`HealthLive`/`HealthInfo` additive `live_gate` 解析（缺省 None、无敏感值、旧 golden 不变）。

### T4 — 测试与文档

- [ ] `tests/live_followup.rs` wiremock/fixture 覆盖 T1–T3 与 M12 回归；`docs/a-client-api.md` 更新。

## 验收标准（草案）

- [ ] `sync_order` live 门默认关 `InvalidRequest` 零 HTTP；门开仅发送一次 POST，不自动重试/不重定向；`mock` 400/403 `live_disabled` 错误分级正确
- [ ] `fills[]`/`status_semantic`/`fill_price`/`is_final` 类型化解析；缺失/非法 fail-closed 不伪造；幂等重复 sync 不重复累加
- [ ] `reconcile(day)` 严格校验 day（非法零 HTTP）；`ok` 缺失/非法不当作 true；只读无副作用；未知字段保留 extra
- [ ] health/health_live `live_gate` additive 解析；旧响应缺省 None；无 token/凭证泄漏；既有 golden 不变
- [ ] `cargo test --locked --test live_followup`、`cargo test --locked --all-features`、`cargo test --locked` 全绿
- [ ] `cargo clippy --locked --all-targets --all-features -- -D warnings` exit 0；`cargo fmt --all -- --check` exit 0
- [ ] `Cargo.toml` 仅新增 `[[test]] live_followup`（无依赖/features/版本改动）；版本仍 0.5.0、CHANGELOG 未改
- [ ] 文档 `docs/a-client-api.md` 更新；`scope_check` PASS；不改他仓/服务端 live gate/凭证/PAUSE/ARM；未 tag/push/publish/部署

## 4. 证据命令（`evidence_run(M14)`，待定稿）

```bash
cargo test --locked --test live_followup
cargo test --locked --all-features
cargo test --locked
cargo clippy --locked --all-targets --all-features -- -D warnings
cargo fmt --all -- --check
git diff --stat HEAD
```

## 5. 兼容性与回滚

- 兼容：全部 additive（新方法/新可选字段/新测试/文档）；既有 `Order`/`Health`/请求体与 golden 不变；
  live 写门 inherit M12 默认关。
- 风险：a_server M18 契约字段（sync/reconcile/live_gate）若在定稿时变化，须先更新本 TODO 与 wiremock
  fixture 再启动；未知字段保留 extra 以容忍 additive 演进。
- 回滚：revert M14 commit；不改服务端/配置/数据；无部署。

## 6. 提交与交付

- 前置：main 明确确认 + a_server M18 B3/B4 契约落地 → plan 更新本 TODO 为 `todo_ready` 并 `scope_check` →
  spawn test red lane → todo green → test verify → plan accept → `commit_request` → main/user 批准 → commit（不 push）。
- **当前状态：draft/planned，不 claim/spawn 实现。**
