---
sha: 6b360c114bc173fe219cb6a765ac4c317b9c367d
tdd: true
status: accepted
---

# TODO-M16: A 股 `reconcile` / `sync_order` 证据 typed 对齐 a_server M27–M29（T3；additive）

> **SUPERSEDED（历史归档，2026-12-31 M20 标注）**：本里程碑已验收/已提交（merge `16b5835`）；本文件仅作历史记录（内容不删改），现行里程碑进展见 [PLAN.md](PLAN.md) 与 [docs/index.md](docs/index.md)。

> 对应 PLAN：`PLAN.md` §5/§6 M16　状态：**todo_ready（待实现；TDD：test red → todo green → test verify → plan accept）**
> 程序阶段：P1　事实基线：2026-12-31 canonical `ebdaae6b`（`release/v0.4.1`；M1–M14 已交付；crate 0.5.0；不 push/不部署）
> 决策依据：main@broker 2026-12-31 批准本批 T3（items #7）＋ **109 定稿口径**（main@broker → plan@broker_client，air-main + risk-main 定稿）：
> wire 冻结以 `stock_broker_a_server` canonical `23565a09` src 定义 + `tests/t1_reconcile_coverage_red_test.rs`、
> `tests/t1_sync_nmr_recovery_red_test.rs` 为准（a_server M27 `2e82d2e2` / M28 `d57dc8e7` / M29 `bb3e3d5` 已合入，
> **未部署 Air**）；文档草稿仅参考。a_server 归 air-main，**只读，不得改其文件**。
> 事故背景：12-31 T1 事故中 A 股 `ReconcileReport::is_ok()`（仅 `ok==Some(true) && diffs==Some([])`）会把
> “快照陈旧 / 面板未读导致全盲” 判健康；M27 已在服务端 fail-closed 并输出 `evidence` + 新 diff kinds，本 M 让
> broker_client 的 typed 视图对齐真实 wire，并新增客户端派生 `verified` / `is_authoritative_ok()`（**旧 `is_ok()` 语义完全不变**）。
> 执行者：`todo@broker_client`（TDD red 由 `test@broker_client/M16` 先写）
> 验收：`plan@broker_client`
> 边界：仅本地 wiremock/fixture 单测与文档；**不网络/不连真实账户或券商/不打印凭证/不真钱/不部署/不 push/tag/publish**；
> 不改 a_server/他仓/服务端；不改既有字段/枚举语义、不改 `is_ok()`、不改 M14 既有测试与 golden；不改版本/CHANGELOG/Cargo.toml/Cargo.lock/依赖/features；
> 不改 `src/error.rs`/`src/http.rs`/`src/client/ft/**`（若确需改动先 ask plan，超出影响文件）。

## 0. 契约事实（2026-12-31 只读核对；实现以本节为准）

### 0.1 `GET /v1/reconcile?day=YYYY-MM-DD` 真实 wire（a_server M27 canonical `23565a09`）

```json
{
  "day": "2026-12-31",
  "ok": true,
  "diffs": [{"kind": "position_quantity", "symbol": "512690", "local": 0.0, "account": 100.0}],
  "evidence": {
    "snapshot_captured_at_ms": 1798680977000,
    "snapshot_age_ms": 1200,
    "positions_available": true,
    "orders_available": true,
    "trades_available": true,
    "positions_today_qty_available": true,
    "transactions_day_count": 0,
    "trades_day_count": 0,
    "sources_used": ["positions.today_qty"]
  }
}
```

- 没有 wire 字段 `verified`（**verified 是 broker_client 客户端派生，非 wire 字段**）。
- `diffs[].kind` 实际取值：`position_quantity`、`cash_change`、`turnover`（M18 既有，**保留**）、
  `broker_activity_unrecorded`、`local_fill_unmatched`、`account_coverage_missing`、`snapshot_stale`（M27 新增）。
- `sources_used` 取值：`transactions` / `trades` / `positions.today_qty`；**未知取值不置 false，原样保留**。
- 旧 payload（M18：无 `evidence` 键、旧 diff kinds）仍须可解析；旧 `is_ok()` 语义不变。

### 0.2 派生 `verified` 规则（109 定稿；**不含 wire 字段**）

```text
verified := ok == Some(true)
         && diffs == Some([])                // 空数组；缺失/非空（含未知 kind）→ false
         && evidence 存在（非 null；旧 schema 缺失 → false）
         && positions_available == Some(true)
         && orders_available == Some(true)
         && trades_available == Some(true)
         && positions_today_qty_available == Some(true)
         && snapshot_captured_at_ms == Some(c) && c > 0
         && snapshot_age_ms == Some(a) && a >= 0 && a <= max_snapshot_age_ms
```

- 新鲜阈值：broker_client 可配置项，**默认 `300_000` ms**（对应 a_server `query.reconcile_max_snapshot_age_ms`
  默认 300_000）；**单一定义**（`DEFAULT_RECONCILE_MAX_SNAPSHOT_AGE_MS`，不要散落硬编码），typed 注释写明；
  另提供带参版本 `verified_with_max_snapshot_age_ms(max)` 供调用方配置；测试覆盖默认阈值边界：
  `300_000` 通过、`300_001` 失败、负值（`-1`）失败、缺失失败。
- `ok == true` 但 `diffs` 非空/缺失 → `verified == false`。
- 未知 diff kind（含 `extra`）一律视为非空 diff → `verified == false`，不得静默丢弃；typed 枚举保留上述已知 kind
  （含 M14 既有 `CashChange`/`Turnover`，不得破坏 M14 测试），未知 kind 的原始字符串保留在 `ReconcileDiff.kind`。
- `sources_used` 未知取值不置 false，原样保留。
- 缺失 / `null` / 旧 schema（无 `evidence`）/ 字段类型不符（解析失败 → `Error::Decode`）一律不得产生 `verified == true`（fail-closed）。
- **`is_ok()` 保持旧语义**（`ok == Some(true) && diffs == Some([])`）；**`is_authoritative_ok()` 仅 `verified == true` 时放行**
  （默认阈值；另提供 `is_authoritative_ok_with_max_snapshot_age_ms(max)`）。`reconcile_checked=false` 的 `exit!=0`+告警
  在调用方/prewindow 层，不在 typed 层。

### 0.3 `POST /v1/orders/{client_order_id}/sync` 真实 wire additive `evidence`（a_server M27/M29）

- 响应在 M18 字段基础上 additive：
  ```json
  "evidence": {
    "recovery_candidates": [
      {"contract_id": "123456", "price": 0.426, "quantity": 100.0,
       "trade_id": "T001", "trade_date": "2026-12-31", "trade_time": "09:31:05"}
    ]
  }
  ```
- 形状冻结（M29 §3）：`evidence` **仅**含 `recovery_candidates: [...]`（无候选 = `[]`）；候选对象字段：
  `contract_id: String`、`price: Option<f64>`、`quantity: Option<f64>`、`trade_id: String`、`trade_date: String`、
  `trade_time: String`。NMR 订单 sync 只返回候选，不改 status/fills（M29 已实现）。
- 旧 payload（无 `evidence` 键）解析不变；`evidence: null` 视为缺失；未知键保留 `extra`。
- **不得把 `evidence` 从 `Order.extra` 移出成 `Order` 字段**（`Order` 字段布局 / M10/M13/M14 golden 不变）。

## 0.4 影响文件

- **影响文件**:
  - `src/client/a/types.rs`
  - `src/client/a/mod.rs`
  - `src/lib.rs`
  - `tests/a_reconcile_coverage.rs`
  - `docs/a-client-api.md`
- **测试命令**：`cargo test --locked --test a_reconcile_coverage`
- **回归命令**：`cargo test --locked --all-features && cargo test --locked && cargo +1.89.0 clippy --locked --all-targets --all-features -- -D warnings && cargo fmt -p broker_client -- --check`
  > 注：clippy 用 `+1.89.0`（仓库历史验收工具链）；默认工具链 1.101.0 在预存的 `src/client/ft/mod.rs:508`
  > 有 `clippy::manual_range_patterns`（非本 M 文件/非本批引入，T1 已记入 `docs/release-0.5.0.md` §3）。不得为此改 `src/client/ft/**`。

## 1. 任务（TDD：test red → todo green → test verify）

- [ ] **T1 — reconcile typed evidence + 新 diff kinds + 派生 verified**（`src/client/a/types.rs`、`src/lib.rs`）：
  - `ReconcileEvidence`（`Debug, Clone, Deserialize, PartialEq, Serialize`；逐字段 `#[serde(default)]` + `skip_serializing_if`，
    未知键 `extra: Value`）：`snapshot_captured_at_ms: Option<u64>`、`snapshot_age_ms: Option<i64>`（允许负值解析并判 false）、
    `positions_available: Option<bool>`、`orders_available: Option<bool>`、`trades_available: Option<bool>`、
    `transactions_day_count: Option<u64>`、`trades_day_count: Option<u64>`、`positions_today_qty_available: Option<bool>`、
    `sources_used: Vec<String>`（`#[serde(default)]`）、`extra: Value`。
  - `ReconcileReport` 新增 `#[serde(default)] pub evidence: Option<ReconcileEvidence>`（缺失/`null` → `None`；
    保留 `day`/`ok`/`diffs`/`extra` 原样；`validate_reconcile_receipt` 既有校验不变）。
  - `ReconcileDiffKind` 新增 `BrokerActivityUnrecorded` / `LocalFillUnmatched` / `AccountCoverageMissing` / `SnapshotStale`
    （`parse`/`as_str`；保留 `PositionQuantity`/`CashChange`/`Turnover`；未知 kind `parse` → `None`，原始 `kind: String` 不丢）。
  - `pub const DEFAULT_RECONCILE_MAX_SNAPSHOT_AGE_MS: u64 = 300_000;`（单一来源，写清对应 a_server `query.reconcile_max_snapshot_age_ms`）。
  - `ReconcileReport::{verified, verified_with_max_snapshot_age_ms, is_authoritative_ok, is_authoritative_ok_with_max_snapshot_age_ms}`
    按 §0.2 规则实现；`is_ok()` 逐字不变；`diffs()` 不变。
  - `src/lib.rs` `#[cfg(feature = "client-a")]` 重导出 `ReconcileEvidence`、`DEFAULT_RECONCILE_MAX_SNAPSHOT_AGE_MS`。
- [ ] **T2 — sync receipt `evidence` / `recovery_candidates` typed（在 `Order.extra` 之上做 typed 视图，不改 `Order` 布局）**：
  - 新增 `SyncEvidence { #[serde(default)] recovery_candidates: Vec<RecoveryCandidate>, #[serde(default, flatten, skip_serializing_if = "Value::is_null")] extra: Value }`；
    `RecoveryCandidate { contract_id: String, #[serde(default, skip_serializing_if = "Option::is_none")] price: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")] quantity: Option<f64>, trade_id: String, trade_date: String,
    trade_time: String, #[serde(default, flatten, skip_serializing_if = "Value::is_null")] extra: Value }`。
  - `Order::sync_evidence(&self) -> Result<Option<SyncEvidence>>`：`extra["evidence"]` 缺失/null → `Ok(None)`；存在 → 严格解析，
    畸形 → `Error::Decode`（fail-closed）；`Order::recovery_candidates(&self) -> Result<Vec<RecoveryCandidate>>`（None → 空）。
  - `AClient::sync_order` 回执校验增加：若回执含 `evidence`（非 null），必须能按上述 typed 解析；畸形 → `Error::Decode`
    （调用方即使不读 evidence 也 fail-closed）；旧 payload 无 `evidence` 行为不变（M14 33 tests 不回归）。
  - `src/lib.rs` 重导出 `SyncEvidence`、`RecoveryCandidate`。
- [ ] **T3 — 测试 `tests/a_reconcile_coverage.rs`**（`#![cfg(feature = "client-a")]`，自动发现，**不改 Cargo.toml**，wiremock/fixture 离线）：
  - reconcile：旧 payload（无 `evidence`、旧 kinds）→ 可解析、`is_ok()` 旧语义、`verified()==false`、`is_authoritative_ok()==false`；
    `ok=true,diffs=[],evidence 全可用,fresh` → `verified()==true`、`is_authoritative_ok()==true`；
    阈值 `299_999/300_000` 通过、`300_001` 失败、`-1` 失败（不报 Decode）、缺失失败；`captured_at_ms=0`/缺失失败；
    每个 `*_available=false` 或缺失 → false；`evidence` 缺失/`null`/`{}` → false；`ok` 缺失/`null`/`false` → false；
    `ok=true` + diffs 非空/缺失 → false；未知 diff kind 原样保留（`kind`/`extra`）且 `verified==false`；
    已知 kinds（含 M14 既有 `cash_change`/`turnover`）逐个 `parse/as_str`；`sources_used` 未知取值保留且不置 false；
    `evidence.extra`/diff `extra` 未知键保留；`evidence` 字段类型不符 → `Decode`；`verified_with_max_snapshot_age_ms(1000)` 边界；
    `DEFAULT_RECONCILE_MAX_SNAPSHOT_AGE_MS == 300_000`；
  - sync：无 `evidence` 旧 payload → `Ok`、`sync_evidence()==Ok(None)`、`recovery_candidates()` 空；NMR + 候选 payload →
    `Ok`、候选 typed 字段逐项正确、未知键进 `extra`、`recovery_candidates()` len 1；`recovery_candidates: []` → Some(empty)；
    `evidence: null` → None；畸形 `evidence`（非对象 / `recovery_candidates` 非数组 / 候选缺 `contract_id`/`trade_id`/`trade_date`/`trade_time`
    或类型错）→ `sync_order` 返回 `Decode` 且仅 1 次 HTTP；对反序列化的 `Order` 调 `sync_evidence()` 返回 `Err(Decode)`；
  - 回归：既有 `tests/live_followup.rs`（33）、`m13_3_order_status.rs`、`a_mock_readonly.rs`、`a_mock_resting.rs`、`live_readiness.rs`、`unified.rs` 不改且全绿。
- [ ] **T4 — 文档 `docs/a-client-api.md`**：新增/更新 reconcile 章节（wire `evidence` 全字段、新 diff kinds 表、派生 `verified` 规则与阈值
  `DEFAULT_RECONCILE_MAX_SNAPSHOT_AGE_MS`/可配置带参 API、`is_ok()` 不变 vs `is_authoritative_ok()`、未知 kind/unknown source 保留、
  `reconcile_checked=false` 属调用方层）；sync 章节补 `evidence.recovery_candidates` typed 视图（`Order::sync_evidence`/`recovery_candidates`、
  缺失旧 payload 兼容、畸形 fail-closed、与 a_server M27–M29 对齐表）；不改 CHANGELOG/版本。

**不做什么**：
- 不改 `stock_broker_a_server` / 他仓；不改 `src/client/tw/**`、`src/client/ft/**`、`src/types.rs`、`src/error.rs`、`src/http.rs`；
  不改 `Order` 字段布局/既有字段语义、不改 `is_ok()`、不改 M14 测试断言/golden；不改 `Cargo.toml`/`Cargo.lock`/版本/CHANGELOG/依赖/features；
  不改服务端/凭证/`live_enabled`/`PAUSE`/`ARM`；不网络/不真钱/不部署/不 push/tag/publish。

## 验收标准

- [x] `ReconcileReport` 新增 typed `evidence`（全部字段 + `extra`）与新 diff kinds；未知 kind 原样保留不丢；M14 既有 kinds/字段/`is_ok()` 语义不变
- [x] 派生 `verified` 严格按 §0.2：恰好 `300_000ms` 通过、`300_001ms` 失败、负值/缺失失败、`ok=true`+diffs 非空/缺失 false、未知 kind false、旧 payload/缺 evidence null false、类型不符 fail-closed（Decode）
- [x] `is_authoritative_ok()` 仅 `verified==true` 放行；带参可配置阈值 API 正确；`DEFAULT_RECONCILE_MAX_SNAPSHOT_AGE_MS==300_000` 单一定义
- [x] `sync_order` 回执 `evidence`/`recovery_candidates` typed 视图（`Option` + fail-closed）；旧 payload 解析与 M14 33 tests 不回归；畸形 evidence → `Decode`；`Order` 字段/`extra` 布局不变
- [x] 测试覆盖 main@broker 109 定稿要求的全部用例（五种/已知 kind 各一例 + unknown 一例 + 旧 payload 不回归 + sync 候选）；真实 wiremock，`tests/a_reconcile_coverage.rs` 自动发现且未改 Cargo.toml
- [x] `cargo test --locked --test a_reconcile_coverage`、`cargo test --locked --all-features`、`cargo test --locked` 全绿；`cargo +1.89.0 clippy ... -D warnings` exit 0；`cargo fmt -p broker_client -- --check` exit 0
- [x] `docs/a-client-api.md` 已更新；版本仍 0.5.0，未改 CHANGELOG/Cargo.toml/Cargo.lock/他仓/服务端；`scope_check` PASS；未 tag/push/publish/部署
- [x] 证据含用例名 + 真实 rc + 关键 diff 摘要，交 plan 汇总报 main@broker（item 109，转 risk-main）

## 4. 证据命令（`evidence_run(M16)`）

```bash
cargo test --locked --test a_reconcile_coverage
cargo test --locked --all-features
cargo test --locked
cargo +1.89.0 clippy --locked --all-targets --all-features -- -D warnings
cargo fmt -p broker_client -- --check
git diff --stat HEAD
```

## 5. 兼容性与回滚

- 兼容：全部 additive（新类型/新可选字段/新枚举变体/新方法/新测试/文档）；`is_ok()`、`Order` 布局、M14 golden 不变；
  旧 payload 无 `evidence` 解析不变（`verified=false`）。
- 回滚：revert M16 提交；不改服务端/配置/数据；无部署。

## 6. 交付

- 流程：plan 写 PLAN/TODO → `commit_request` → main@broker 批准 → commit（plan docs）→ `test` red lane（冻结测试 hash）→
  `todo` green（`red_reviewed=true`）→ `test` verify → plan `milestone_accept` → `commit_request` → main@broker 批准 → commit（不 push）→ main 合并。
- 证据（用例名 + 真实 rc + 关键 diff）留 item 109 并发 risk-main（经 main@broker）。

## 验收记录

- 2026-12-31T07:57:01.993Z **通过** by plan — head 6b360c11 (dirty)
  - 依据: LOCK=/Users/jasxu/Documents/trade_system/.workflow/runtime/tmp/build.lock; until mkdir "$LOCK" 2>/dev/null; do sleep 30; done; echo "pid=$$" | tee "$LOCK/pid" >/dev/null; trap 'rm -rf "$LOCK"' EXIT; CARGO_TARGET_DIR=/Users/jasxu/Documents/trade_system/target cargo test --locked --all-features (exit 0)
  - 说明: plan 验收 M16（T3；Linus【品味评分】🟢 好品味 / 【致命问题】无 / 【改进方向】无阻断：单一定义 DEFAULT_RECONCILE_MAX_SNAPSHOT_AGE_MS=300_000，verified 规则严格按 109 定稿 fail-closed，is_ok() 原样，evidence 留在 extra），接受 Q-broker_client-M16-001=A 的 1 处冻结测试字面量修正（tests/a_reconcile_coverage.rs:1208 json!(2026_12_31)→json!(20261231)，新 sha256 2b0b522f…，verify spawn 已用 handoff_note 重锁）。证据 E1 red exit101 → E8–E13 green 全 rc0（专项 23/23、all-features、默认、clippy +1.89.0 -D warnings、fmt）→ E14–E18 verify（test 独立复验全 rc0：E14 23 passed；E15/E18 all-features；E16 默认；E17 clippy +1.89.0）。scope_check PASS（4 文件，仅影响文件；Cargo.toml/Cargo.lock/版本/CHANGELOG/他仓未改）；未网络/未真钱/未部署/未 push。

