---
sha: 92aef797b43c43f818ee999ff21692e79522f6dd
status: accepted
tdd: false
---

# TODO-M9: 0.5.0 发布收尾（docs-only：CHANGELOG 补 `client-ft`/`FtClient` + 文档一致性）

> **SUPERSEDED（历史归档，2026-12-31 M20 标注）**：本里程碑已验收/已提交；本文件仅作历史记录（内容不删改），现行里程碑进展见 [PLAN.md](PLAN.md) 与 [docs/index.md](docs/index.md)。

> 对应 PLAN：`PLAN.md` §5/§6 M9　状态：todo_ready（待实现）
> 程序阶段：P1　事实基准：2026-12-22（canonical `release/v0.4.1` HEAD `339428ae`；`broker_client 0.5.0` 发布准备完成，未 tag/publish）
> 决策依据：用户 2026-12-22 22:43 催 0.5.0 发布准备；plan 复核缺口见 `docs/release-0.5.0.md` §3。
> 执行者：`todo@broker_client`　验收：`plan@broker_client`
> 发布边界：agent 只做本地文档改动 + 本地检查；**永不 push、不打 tag、不 `cargo publish`、不 `cargo yank`**——由用户执行。

## 0. 边界

**做什么**：
1. `CHANGELOG.md` `## [0.5.0] - 2026-12-22` 的 `### Added` 顶部补一条（相对 0.4.2 首次发布内容）：
   - 新 feature `client-ft`（默认关闭）：`ClientConfig::ft_default()`、`FtClient`（`health` / `accounts` /
     `account_for` / `positions_for` / `list_orders` / `get_order` / `submit_order` / `cancel_order`；默认只读
     `allow_writes=false`，`with_allow_writes(bool)` 显式打开，`with_default_account`；实现 `BrokerClient` 兼容层）；
     `tests/ft_client.rs`、`examples/ft_loopback_check.rs`（R12 本地 loopback，见 `docs/r12-loopback.md`）。
   - 只补条目，不改写/删减 `[0.5.0]` 现有条目，不动 0.4.2 及更早版本。
   - 核对 `grep -n '^## \[' CHANGELOG.md` 顶层仍是 `[0.5.0] - 2026-12-22`，无 `[Unreleased]`。
2. 核对 `README.md`、`docs/ft-client-api.md`、`docs/a-client-api.md`、`docs/release-0.5.0.md` 的 0.5.0 状态注记
   一致（均为「0.5.0 已完成发布准备，尚未打 tag 或发布」）；如有事实冲突按事实修正，不改功能契约语义。
3. 核对 `docs/release-0.5.0.md` §2/§3 与当前仓库一致（版本 0.5.0、CHANGELOG 条目、package/dry-run 结论）；
   补完 CHANGELOG 后把 §3 第 1 条标记为已在本 M 补齐（保留历史说明）。

**不做什么**：
- 不改 `src/**`、`tests/**`、`examples/**`、`Cargo.toml`、`Cargo.lock`；不新增依赖。
- 不改 `docs/ft-client-contract.md` 契约语义；不改 `docs/evidence/**`（workflow 机器管理）。
- 不改 `ft_slicing` / `ex_monitor` / `console` / `stock_broker_*` 等他仓；不改下游 pin。
- 不 `git tag` / `git push` / `cargo publish` / `cargo yank`；不联网写/不用真实凭证/不部署。

### 0.1 影响文件

- **影响文件**:
  - `CHANGELOG.md`
  - `README.md`
  - `docs/release-0.5.0.md`
  - `docs/a-client-api.md`
  - `docs/ft-client-api.md`

> 若需清单外文件先停下问 plan。`PLAN.md` / `TODO-M9.md` / `docs/evidence/M9.jsonl` 由 workflow 管理，不在此清单。
- **测试命令**：`cargo test --locked --all-features`
- **回归命令**：`cargo test --locked --all-features && cargo clippy --locked --all-targets --all-features -- -D warnings && cargo fmt --all -- --check`

## 1. 任务

### T1 — `CHANGELOG.md` 补 `client-ft` / `FtClient` 条目

- [ ] `[0.5.0]` `### Added` 增加 `client-ft` feature 与 `FtClient` 新增条目（见 §0 第 1 条内容，措辞可精简，
      但须覆盖 feature 名、默认关闭、默认只读写门、方法集、测试与示例文件）。
- [ ] 既有 `[0.5.0]` 条目与更早版本逐字不变（`git diff` 仅新增行）。

### T2 — 文档一致性核对

- [ ] 核对 `README.md`、`docs/ft-client-api.md`、`docs/a-client-api.md`、`docs/release-0.5.0.md` 的 0.5.0 状态
      注记一致；`docs/release-0.5.0.md` §3 第 1 条标注已补齐。

### T3 — 检查与证据

- [ ] `cargo test --locked --all-features`、`cargo package --list --locked`、`cargo publish --dry-run --locked`
      仍 exit 0（发布演练仍 `aborting upload due to dry run`）。
- [ ] `git diff --stat` 仅影响文件清单内文件；未 tag/push/publish。

## 验收标准

- [x] `CHANGELOG.md` `[0.5.0]` Added 含 `client-ft` / `FtClient` 条目；更早版本未改动；无 `[Unreleased]`
- [x] `README.md` / `docs/ft-client-api.md` / `docs/a-client-api.md` / `docs/release-0.5.0.md` 0.5.0 状态一致
- [x] `cargo test --locked --all-features` 全绿；clippy `-D warnings`、fmt `--check` exit 0
- [x] `cargo package --list --locked` 59 文件且不含 `.claude/`、`.mcp.json`、`.mpt-root`、`.mpt-lane.json`、`AGENTS.md`；`cargo publish --dry-run --locked` 成功（未真发）
- [x] 未改清单外文件（`scope_check` PASS）；未 tag/push/publish

## 4. 证据命令（`evidence_run(M9)`）

```bash
cargo test --locked --all-features
cargo clippy --locked --all-targets --all-features -- -D warnings
cargo fmt --all -- --check
cargo package --list --locked
cargo publish --dry-run --locked
git diff --stat 339428ae..HEAD   # 核对仅 docs/CHANGELOG/README
```

## 5. 兼容性与回滚

- 纯文档：无代码/依赖/行为变化。
- 回滚：revert 本 M 提交即可。

## 6. 提交与交付

- `todo@broker_client` 在 lane 实现 → `milestone_complete(M9)` → `plan@broker_client` 验收 →
  `commit_request(repo="broker_client", milestone="M9", ...)` → 用户/main 批准 → `commit`（不 push）。
- 完成后由 main 向用户给出 tag/push/`cargo publish` 命令（见 `docs/release-0.5.0.md` §5），**agent 不执行**。

## 验收记录

- 2026-12-22T14:53:51.484Z **通过** by plan — head 92aef797 (dirty)
  - 依据: git diff --stat && git status --short (exit 0)
  - 说明: plan 验收：lane broker_client-M9-43026a 仅改 CHANGELOG.md（[0.5.0] Added 顶部新增 1 行 client-ft/FtClient，纯新增不改旧条目）、README.md（0.5.0 内容含 M5/M6+M7+M8 事实修正）、docs/release-0.5.0.md（§2/§3 缺口标记已补齐）+ workflow 管理的 TODO-M9.md/evidence；E1-E9 核对（test 205+36+15+9+16、clippy、fmt exit 0；package --list 59 文件；publish --dry-run aborting upload due to dry run）。无代码/依赖改动；未 tag/push/publish。 注意：最新证据之后工作区又发生了变化，建议重新跑 evidence_run。

