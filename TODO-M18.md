---
sha: ebdaae6bea5a20372cc158e0ab6fcb843beb80fe
tdd: false
status: accepted
---

# TODO-M18: 0.5.0 发布材料收口（docs-only）

> **SUPERSEDED（历史归档，2026-12-31 M20 标注）**：本里程碑已验收/已提交（主提交 `ebdaae6`；docs-only）；本文件仅作历史记录（内容不删改），现行里程碑进展见 [PLAN.md](PLAN.md) 与 [docs/index.md](docs/index.md)。

> 对应 PLAN：`PLAN.md` §5/§6 M18　状态：**todo_ready（docs-only；`tdd: false`）**
> 程序阶段：P1　事实基线：2026-12-31 canonical `ebdaae6b`（`release/v0.4.1`；M1–M14 已交付；crate 0.5.0 未 tag/publish）
> 决策依据：main@broker 2026-12-31 批准本批 T1（items #5）；用户 item 121 已批准 `broker_client 0.5.0` 发布
> （**tag/push/`cargo publish` 只能由用户本人执行，agent/main 都不执行**）；`infra/inventory/services.yaml`
> 2026-12-29 只读事实：leaf `127.0.0.1:8789` `ft-broker-http.service` active（`stock_broker_ft_server` dry-run）。
> 执行者：`todo@broker_client`（`worktree=current` 共享工作区；plan 已写 PLAN/TODO/docs，todo 只写 `CHANGELOG.md` 与 `README.md`）
> 验收：`plan@broker_client`
> 边界：**docs-only**；不改 `src/`/`tests/`/`Cargo.toml`/`Cargo.lock`/版本/依赖；不 tag/push/publish/部署；不改他仓；
> 不写未验证的部署事实；不打印/落盘凭证；不网络/不真钱。

## 0. 边界

**做什么**（plan 已完成 PLAN/TODO-M10/M11/M12/M14/M15/docs；todo 负责本清单里的 `CHANGELOG.md`、`README.md`）：

1. **`CHANGELOG.md`**：`[0.5.0]` `### Added`（必要时 `### Changed`）补齐 M10–M14 条目（按实际合并 sha/内容，不写未验证的运维事实）：
   - M10（`119cd1ca` / merge `e361b455`）：A 股 `Filled`/`Confirmed` typed 状态统一映射——`a::Order.is_final: Option<bool>`、
     mock `Filled`=成交终态、`Order::is_final()`、统一 `OrderStatus.is_final`、`docs/m13-3-a-order-status-mapping.md`；
   - M11（`00002c16` / merge `7ded5b33`）：`FtClient` typed 撤改/部分成交/查询——`FtOrderState`、
     `OrderUpdate`/`QueryOrderResponse` helpers、`ReplaceOrderRequest/Response`、`replace_order`/`replace_order_routed`/
     `cancel_order_routed`、写门/幂等 fail-closed、`tests/ft_lifecycle.rs`；
   - M12（`fd24729f` / merge `9f1fc7b8`）：A/TW live 写门禁默认关（`with_live_writes` 默认 false、`with_live_approval`、
     `live_write_gate_open`）、A/TW 部分成交/余量/增量 helper、`ErrorClass` + `Error::{class,is_retryable,is_ambiguous,is_definite}`、
     `tests/live_readiness.rs`、`docs/12-28-live-critical-path.md`；
   - M13（`d76c169c` / merge `dadef091`）：A 股 DCA 驻留 mock 客户端——`submit_resting_mock_order`/`get_resting_mock_order`/
     `match_resting_mock_orders`、`RestingMockOrder`/`RestingMockFill`、mock-only 零 HTTP 门禁、`tests/a_mock_resting.rs`；
   - M14（`ebdaae6b`）：A 股 live typed 后续——`AClient::sync_order`、`AClient::reconcile(day)`、
     `ReconcileReport`/`ReconcileDiff`/`ReconcileDiffKind`、`LiveGateStatus` + `a::Health.live_gate`、
     `OrderStatusSemantic` + `Order::status_semantic_kind`、`OrderFill` 别名、`tests/live_followup.rs`（33 tests）。
   - 既有 `[0.5.0]` 条目、版本头与更早版本不改；无 `[Unreleased]`。
2. **`README.md`**：
   - 支持表 `FtClient` 行去掉「服务端 M8/M13 尚未部署」，改为已登记部署事实（leaf `127.0.0.1:8789`、
     `ft-broker-http.service`、dry-run、`infra/inventory/services.yaml` 2026-12-29 只读 active；仅 loopback）；
   - FtClient 段落去掉「已实现但**尚未部署**」，改同上事实；`broker_client 0.5.0` 状态改为「发布已获用户批准
     （item 121），tag/push/`cargo publish` 由用户本人执行（尚未执行）；内容含 M5–M14」；
   - 文末「0.5.0 已完成本地发布准备…」段落更新为 M5–M14 范围 + 用户批准/待用户执行状态。
   - 不得写「已发布/已上线」等未验证事实；不写真实凭证/账号。

**不做什么**：
- 不改 `src/`、`tests/`、`Cargo.toml`、`Cargo.lock`、版本、依赖、features、`.mcp.json`、`.claude/`；
- 不执行 `git tag`/`git push`/`cargo publish`/`cargo yank`/部署/重启/回滚；不改 `PLAN.md`/`TODO-*.md` 状态
  （由 plan 维护；todo 不手改）；不改他仓。

### 0.1 影响文件

- **影响文件**:
  - `CHANGELOG.md`
  - `README.md`
  - `docs/release-0.5.0.md`
  - `docs/ft-client-contract.md`
  - `docs/ft-client-api.md`
  - `docs/a-client-api.md`
  - `docs/12-28-live-critical-path.md`
- **测试命令**：`cargo test --locked --all-features`
- **回归命令**：`cargo test --locked --all-features && cargo clippy --locked --all-targets --all-features -- -D warnings && cargo fmt --all -- --check`

## 1. 任务

- [ ] **T1**：`CHANGELOG.md` `[0.5.0]` 补 M10–M14 条目（按 §0 第 1 条；既有条目与更早版本逐字不变）。
- [ ] **T2**：`README.md` 去掉 ft_server「尚未部署」旧话（改 infra inventory 事实）+ 更新 0.5.0 状态（用户 item 121 批准、
      tag/push/publish 由用户本人执行；M5–M14 范围）。

## 验收标准

- [x] `CHANGELOG.md` `[0.5.0]` 含 M10–M14 条目（实际合并 sha 与内容一致）；更早版本与既有 `[0.5.0]` 条目未改；无 `[Unreleased]`
- [x] `README.md` 无 `stock_broker_ft_server`「尚未部署」旧话；部署表述与 infra inventory（leaf 8789 ft-broker-http dry-run）一致；0.5.0 状态为「用户已批准、tag/push/publish 待用户执行」
- [x] `docs/release-0.5.0.md` 范围表含 M10–M14、用户本人精确命令 checklist（每步 agent 不执行 + 失败/回滚处置）、只读检查复跑结果
- [x] `docs/ft-client-contract.md` / `docs/ft-client-api.md` / `docs/a-client-api.md` / `docs/12-28-live-critical-path.md` 事实一致
- [x] `git diff --stat` 仅 §0.1 影响文件 + PLAN/TODO/evidence；未改 `src/`/`tests/`/`Cargo.toml`/`Cargo.lock`；未 tag/push/publish/部署
- [x] `scope_check(M18)` PASS；`evidence_run(M18)` 记录真实命令与退出码

## 4. 证据命令（`evidence_run(M18)`）

```bash
cargo test --locked --all-features
cargo clippy --locked --all-targets --all-features -- -D warnings
cargo fmt --all -- --check
git diff --stat HEAD
```

## 5. 兼容性与回滚

- 兼容：纯文档；无代码/依赖/行为变化。
- 回滚：revert 本 M 提交；若用户已 tag/push/publish（仅用户可执行），回滚按 `docs/release-0.5.0.md` §6（yank 等）。

## 6. 交付

- 流程：plan 写 PLAN/TODO/docs → `todo`（current 工作区）改 `CHANGELOG.md`/`README.md` → `milestone_complete` →
  plan 验收 → plan `commit_request`（全部 docs 文件）→ main@broker 批准 → 提交（**不 push/tag/publish**）。

## 验收记录

- 2026-12-31T07:03:16.133Z **通过** by plan — head ebdaae6b (dirty)
  - 依据: cargo test --locked --all-features && cargo +1.89.0 clippy --locked --all-targets --all-features -- -D warnings && cargo fmt -p broker_client -- --check && git diff --stat HEAD (exit 0)
  - 说明: plan 验收 M18（T1 docs-only）：CHANGELOG [0.5.0] 补 M10–M14（实际 sha 119cd1ca/e361b455、00002c16/7ded5b33、fd24729f/9f1fc7b8、d76c169c/dadef091、ebdaae6b；既有条目/更早版本未改，无 Unreleased）；README 去 ft_server「尚未部署」改 infra inventory 事实 + 0.5.0 用户批准状态；PLAN M10–M15/M18 行与 TODO-M10/11/12/14 正文状态/§6 M14/M15 更新；M15 标 blocked-by a_server M20（仍 planned）；docs/release-0.5.0.md 范围表 M10–M14 + 用户本人精确命令 checklist（每步 agent 不执行 + 失败/回滚处置）+ 2026-12-31 只读复跑（tests all-features 422/default 335；+1.89.0 clippy exit 0；fmt -p exit 0；package 85；publish --dry-run exit 0）；发现并记录：默认工具链 1.101.0 clippy 在预存 src/client/ft/mod.rs:508 manual_range_patterns 失败（1.89.0 exit 0；非本批引入，T1 docs-only 不改 src，已写入 release §3 并报 main）。唯一偏离：todo 工作区 worker 报完停止未 worker_done（E1 exit101 预存 clippy，E2 exit0 用 +1.89.0）；docs-only，未 tag/push/publish/部署。

