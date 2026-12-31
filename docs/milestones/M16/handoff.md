# TDD Handoff — M16

> 机器生成：mpt-workflow。red 阶段固定测试文件 hash；green/verify 交接时校验。

- milestone: M16
- repo: broker_client
- red evidence: E1
- verify command: `LOCK=/Users/jasxu/Documents/trade_system/.workflow/runtime/tmp/build.lock; got=0; for i in $(seq 1 20); do if mkdir "$LOCK" 2>/dev/null; then got=1; break; fi; sleep 30; done; [ "$got" = 1 ] || { echo LOCK_TIMEOUT; exit 97; }; trap 'rmdir /Users/jasxu/Documents/trade_system/.workflow/runtime/tmp/build.lock 2>/dev/null' EXIT; df -h /System/Volumes/Data | tail -1; CARGO_TARGET_DIR=/Users/jasxu/Documents/trade_system/target cargo test --locked --test a_reconcile_coverage`
- created: 2026-12-31T07:20:42.404Z
- updated: 2026-12-31T07:42:48.124Z

## 验收项 → 测试

| 验收项 | test id | 测试文件 |
|---|---|---|
| `ReconcileReport` 新增 typed `evidence`（全部字段 + `extra`）与新 diff kinds；未知 kind 原样保留不丢；M14 既有 kinds/字段/`is_ok()` 语义不变 | M16-A1 | tests/a_reconcile_coverage.rs |
| 派生 `verified` 严格按 §0.2：恰好 `300_000ms` 通过、`300_001ms` 失败、负值/缺失失败、`ok=true`+diffs 非空/缺失 false、未知 kind false、旧 payload/缺 evidence null false、类型不符 fail-closed（Decode） | M16-A2 | tests/a_reconcile_coverage.rs |
| `is_authoritative_ok()` 仅 `verified==true` 放行；带参可配置阈值 API 正确；`DEFAULT_RECONCILE_MAX_SNAPSHOT_AGE_MS==300_000` 单一定义 | M16-A3 | tests/a_reconcile_coverage.rs |
| `sync_order` 回执 `evidence`/`recovery_candidates` typed 视图（`Option` + fail-closed）；旧 payload 解析与 M14 33 tests 不回归；畸形 evidence → `Decode`；`Order` 字段/`extra` 布局不变 | M16-A4 | tests/a_reconcile_coverage.rs |
| 测试覆盖 main@broker 109 定稿要求的全部用例（五种/已知 kind 各一例 + unknown 一例 + 旧 payload 不回归 + sync 候选）；真实 wiremock，`tests/a_reconcile_coverage.rs` 自动发现且未改 Cargo.toml | M16-A5 | tests/a_reconcile_coverage.rs |
| `cargo test --locked --test a_reconcile_coverage`、`cargo test --locked --all-features`、`cargo test --locked` 全绿；`cargo +1.89.0 clippy ... -D warnings` exit 0；`cargo fmt -p broker_client -- --check` exit 0 | M16-A6 | tests/a_reconcile_coverage.rs |
| `docs/a-client-api.md` 已更新；版本仍 0.5.0，未改 CHANGELOG/Cargo.toml/Cargo.lock/他仓/服务端；`scope_check` PASS；未 tag/push/publish/部署 | M16-A7 | tests/a_reconcile_coverage.rs |
| 证据含用例名 + 真实 rc + 关键 diff 摘要，交 plan 汇总报 main@broker（item 109，转 risk-main） | M16-A8 | tests/a_reconcile_coverage.rs |

## 测试文件

| 路径 | sha256 |
|---|---|
| tests/a_reconcile_coverage.rs | 2b0b522f72e4aa68cd96f3c7fd915fb520326f2305d667eb01aa971254adcb0c |

## 未决问题

- (none)

## 已接受的变更

### 2026-12-31T07:42:48.123Z by plan@broker_client
- 原因: plan 授权 Q-broker_client-M16-001 选项 A：冻结红测 tests/a_reconcile_coverage.rs 仅 1 处字面量修正（1208 行 json!(2026_12_31) → json!(20261231)，值不变；断言语义未变），修复 clippy::inconsistent_digit_grouping；新 sha256 2b0b522f72e4aa68cd96f3c7fd915fb520326f2305d667eb01aa971254adcb0c（由 todo 在 plan 明确回答后执行并记录于 E13）。其余测试内容未改。
- 文件: tests/a_reconcile_coverage.rs

