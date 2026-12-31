---
sha: a52ea98b4c30c43cccac973e218131a43390d6c5
status: accepted
tdd: false
---

# TODO-M4: 0.4.2 发布准备（版本 / CHANGELOG / 打包检查）

> **SUPERSEDED（历史归档，2026-12-31 M20 标注）**：本里程碑已验收/已提交；本文件仅作历史记录（内容不删改），现行里程碑进展见 [PLAN.md](PLAN.md) 与 [docs/index.md](docs/index.md)。

> 对应 PLAN：`PLAN.md` §6 M4　状态：待实现
> 程序阶段：P1　事实基准：2026-12-16（HEAD `a8b1a34` + crates.io 最新 0.4.1）
> 执行者：`todo@broker_client`　验收：`plan@broker_client` / main
> 决策依据：main 2026-12-16 指示（解锁 `ft_slicing` M8）；`ft_slicing/docs/dependency-release-checklist.md` §1
> 基线：M1（`f3e5c9e`）、M2（`a3a4170`）、M3（`a8b1a34`）均已验收/提交；**本 M 不改它们的功能与契约**。
> 发布边界：agent 只做本地改动 + 检查；**永不 push、不打 tag、不 `cargo publish`、不建远端仓**——由用户执行。

## 0. 边界

**做什么**：只做 `broker_client 0.4.2` 的**发布准备**：
1. `Cargo.toml` 版本 `0.4.1` → `0.4.2`，同步 `Cargo.lock` 中本包版本；
2. `CHANGELOG.md` 把 `## [Unreleased]` 改为 `## [0.4.2] - 2026-12-16`（条目内容保持不变，核对已覆盖 M1/M2/M3）；
3. 把 canonical 工作区未跟踪的 `docs/agent-questions.md`（closed `Q-broker_client-001`/`002`）
   **原文**纳入本 M 提交（不改内容），消除 canonical dirty，避免阻塞 `lane_merge`；
4. 跑发布前检查：测试、clippy、fmt、`cargo package --list`（确认不含凭证/样例密钥）、
   `cargo publish --dry-run`（不实际发布）。

**不做什么**：
- 不改任何源码（`src/**`）、测试（`tests/**`）、examples、README、`docs/a-client-api.md` 等。
- 不改公共 API / trait / 请求体字节 / 依赖项 / `Cargo.toml` 的其它字段；不新增 dev-dependency。
- 不 bump `ft_slicing` 的 pin，不改根 `.workflow/program.yaml` 的契约 pin，不部署，不动 live。
- **不 `git tag`、不 `git push`、不 `cargo publish`、不 `git remote add`**；不执行 `cargo yank`。
- 不新增长期 pin 版本的 guard 测试：本仓 M2/M3 惯例 `tdd: false`，本 M 为纯发布准备
  （版本/CHANGELOG/包元数据），无行为变更；以 `evidence_run` 记录发布前检查。

**禁止改动**：`src/**`、`tests/**`、`examples/**`、`README.md`、`docs/a-client-api.md`、
`docs/tw-client-api.md`、`.github/**`、根伞仓文件、工作流配置。

### 0.1 影响文件

- **影响文件**：
  - `Cargo.toml`
  - `Cargo.lock`
  - `CHANGELOG.md`
  - `docs/agent-questions.md`

> 恰好 4 个文件；`scope_check(repo="broker_client", milestone="M4")` 必须 PASS。
> 其中 `docs/agent-questions.md` 是从 canonical `broker_client/docs/agent-questions.md` **原样复制**
> 到 lane 后 `git add`，不得修改内容。
> 若发现需要改第 5 个文件（例如 README 有其他版本号），先停下问 plan，不要自行扩表。

## 1. 任务

### T1 — `Cargo.toml` / `Cargo.lock` 版本 0.4.2

- `Cargo.toml`：`[package] version = "0.4.2"`（只改这一行）。
- 刷新 `Cargo.lock`：仅使 `[[package]] name = "broker_client"` 的 `version = "0.4.2"`；
  **不得**改变任何依赖版本或增删依赖（可用 `cargo update --offline -p broker_client` 或
  `cargo check --offline` 触发，然后检查 `git diff Cargo.lock` 只有本包版本行差异）。
- 打包排除工作区工具文件（`Q-broker_client-M4-001` 选 A）：`Cargo.toml` `[package]` 增加
  `exclude = [".claude/**", ".mcp.json", ".mpt-root", ".mpt-lane.json", "AGENTS.md"]`。
  原因：lane worktree 中这些 mpt-workflow/Orca 工作区文件不在 git 树中、仅靠 `.git/info/exclude`
  隐藏，`cargo package --list` 仍会列出；显式 `exclude` 保证任何工作区发布都不带入本机工具文件
  （不含凭证，也不改依赖/编译）。`docs/agent-questions.md`、PLAN/TODO/evidence 等仓库文档仍照常打包。
- 断言：`cargo metadata --locked --no-deps --format-version 1` 中本包 version = `0.4.2`；
  `cargo test --locked` 可用（`--locked` 不报 lock 过期）。
- DoD：本地包版本 0.4.2，依赖图不变。

### T2 — `CHANGELOG.md` `[Unreleased]` → `[0.4.2] - 2026-12-16`

- 将 `## [Unreleased]` **替换**为 `## [0.4.2] - 2026-12-16`（按 main 2026-12-16 指示；
  不保留空的 `## [Unreleased]`，除非你发现仓库惯例需要——默认直接替换）。
- 条目内容**不要改写/删减**；只核对 0.4.2 确实覆盖：
  - M1：`a::Order.account`、统一 `init_mock_account` 尊重 `request.account`、`mock_account_for`；
  - M2：A 股响应字段 B6 alias/新增（资金/持仓/委托/成交/盈亏/`Cached.stale`/`Order::state()`）；
  - M3：`health_live()`/`HealthLive`、M12 health 分层诊断、`Transaction` 对齐、
    `failure` 与 cancel/replace 生命周期字段。
  若发现明显缺失可在「兼容性说明」前补一条 `Added`，但不要改动已有条目措辞。
- 格式校验：`grep -n '^## \[' CHANGELOG.md` 依次为 `[0.4.2] - 2026-12-16`、`[0.4.1] - 2026-09-17`、
  `[0.4.0] - 2026-09-15` …；`[Unreleased]` 不再出现（版本号说明章节的 `[Unreleased]` 若存在注意区分）。
- DoD：CHANGELOG 标题日期与版本准确，与 `Cargo.toml` 一致。

### T3 — 纳入未跟踪的 `docs/agent-questions.md`（原文，不改）

- 背景：canonical 工作区 `broker_client/docs/agent-questions.md` 未跟踪（closed
  `Q-broker_client-001`/`002` 记录），使 canonical `dirty=true`，会阻塞 `lane_merge`。
- 在 lane worktree 中把 canonical 的该文件**原样复制**过来（例如
  `cp /Users/jasxu/Documents/trade_system/broker_client/docs/agent-questions.md docs/agent-questions.md`），
  不改任何字符，然后 `git add docs/agent-questions.md`。
- 验证：`sha256sum`（或 `shasum -a 256`）与 canonical 副本一致；`git diff --cached --stat` 显示该文件为新增。
- 合并协调：lane 分支新增该文件时，canonical 仍留有未跟踪同名文件会导致 `git merge` 拒绝；
  **由 plan 在 `lane_merge` 前把 canonical 的未跟踪副本移出工作区**（内容已在本 lane 提交中），
  todo 不要删除 canonical 的文件。
- DoD：该文件进入本 M 的已批准提交，内容与原文逐字节一致。

### T4 — 发布前检查（证据）

在 lane 中执行并 `evidence_run(repo="broker_client", milestone="M4", ...)` 记录：

- `cargo test --locked`
- `cargo test --locked --all-features`（与 M3 验收 / 全部 feature 回归一致）
- `cargo clippy --all-targets --locked -- -D warnings`（CI 同款；若 lane 位于 workspace 内再补
  `cargo clippy --all-targets --locked --all-features -- -D warnings`）
- `cargo fmt --all -- --check`（若 lane 不在 umbrella workspace，等价于本包检查；
  若因跨仓预存漂移失败，改用 `cargo fmt -p broker_client -- --check` 并写明原因）
- `cargo package --list --allow-dirty`（或先 `git add -A` 后不带 `--allow-dirty`）：
  核对清单**不含** `.mcp.json`、`.claude/**`、`.cargo/**`、凭证/token/证书/抓包样例；
  允许包含 `docs/agent-questions.md`、PLAN/TODO/evidence 等仓库文档。
- `cargo publish --dry-run --locked --allow-dirty`（lane 工作区有未提交改动，需 `--allow-dirty`；
  必须成功走到 `warning: aborting upload due to dry run`，且**不执行**真正的 `cargo publish`）。
- 可附加只读校验：`cargo metadata --locked --no-deps --format-version 1 | grep '"version":"0.4.2"'`。

注意：`--allow-dirty` 仅因 lane 内改动尚未提交；用户提交后在干净树上执行终检时不应带该参数。

## 2. 测试计划

- **测试命令**：`cargo test --locked`
- **回归命令**：`cargo test --locked`
- **附加检查**：见 T4（`--all-features` 测试、clippy、fmt、`cargo package --list`、`cargo publish --dry-run`）。
- 全部为本地构建/测试/打包检查；**不连真实 server、不下单、不发布**。

## 3. 验收标准

- [x] `Cargo.toml` `version = "0.4.2"`；`Cargo.lock` 中 `broker_client` 版本为 `0.4.2`，无其它依赖变动。
- [x] `CHANGELOG.md` 顶层版本标题为 `## [0.4.2] - 2026-12-16`，原 `[Unreleased]` 内容完整保留且覆盖 M1/M2/M3。
- [x] `docs/agent-questions.md` 原文纳入提交（与 canonical 原文件逐字节一致），未改内容。
- [x] `cargo test --locked`、`cargo test --locked --all-features` 全绿。
- [x] `cargo clippy --all-targets --locked -- -D warnings` 全绿；`cargo fmt` 检查全绿（或按说明用 `-p broker_client`）。
- [x] `cargo package --list` 不含凭证/样例密钥/`.claude/**`/`.mcp.json`/`.mpt-root`/`.mpt-lane.json`/`AGENTS.md`；`cargo publish --dry-run` 通过（dry-run 中止上传）。
- [x] 未改任何源码/公共契约/依赖；未 push、未 tag、未 publish、未建远端。
- [x] 无越界文件（仅 §0.1 列出 4 个）；`scope_check(todo)=PASS`。

## 4. 证据要求

```text
evidence_run(repo="broker_client", milestone="M4", command="cargo test --locked")
evidence_run(repo="broker_client", milestone="M4", command="cargo test --locked --all-features")
evidence_run(repo="broker_client", milestone="M4", command="cargo clippy --all-targets --locked -- -D warnings")
evidence_run(repo="broker_client", milestone="M4", command="cargo fmt --all -- --check")
evidence_run(repo="broker_client", milestone="M4", command="cargo package --list --allow-dirty")
evidence_run(repo="broker_client", milestone="M4", command="cargo publish --dry-run --locked --allow-dirty")
```

`milestone_accept` 只认最新一轮全绿证据；任一失败先修再重跑。

## 5. 兼容性与回滚

- **兼容性**：0.4.1 → 0.4.2 为非破坏增量（新增字段/方法带默认实现、`serde(alias)`、只读端点封装）；
  请求体在未携带新字段时与 0.4.1 逐字节一致（M1/M2/M3 回归测试锁定）。
- **回滚**：revert 本 M 提交即可恢复版本/CHANGELOG；发布前无副作用。
  若已发布后发现严重问题，由用户决定是否 `cargo yank --version 0.4.2`（agent 不执行）。

## 6. 提交与交付

- 实现完成后由 `todo@broker_client` `milestone_complete(M4)` → `plan@broker_client` 验收 →
  `commit_request`，用户/main 批准后提交（lane 提交后由 main 合并/用户执行发布步骤）。
- 提交信息建议：`release(M4): 准备 broker_client 0.4.2（版本号、CHANGELOG、打包检查）`。
- 交付后由 main 向用户报告确切发布命令（commit / tag / push / `cargo publish`），**agent 不执行**。

## 验收记录

- 2026-12-16T05:12:14.821Z **通过** by plan — head a52ea98b (dirty)
  - 依据: cargo publish --dry-run --locked --allow-dirty (exit 0)
  - 说明: plan 验收：4 个影响文件符合 TODO-M4（Cargo.toml version 0.4.2 + package exclude 工作区工具文件；Cargo.lock 仅本包版本行；CHANGELOG [0.4.2] - 2026-12-16；docs/agent-questions.md 原文 staged）。证据 E7–E12 全部 exit 0：cargo test --locked / --all-features、clippy --all-targets --locked -D warnings、fmt --all --check、cargo package --list（不含 .mcp.json/.claude/.mpt-*/AGENTS.md）、cargo publish --dry-run --locked --allow-dirty（aborting upload due to dry run）。未改源码/公共契约/依赖；未 push/tag/publish。注：docs/agent-questions.md 为 workflow ACL 管理的 flat 文件，todo/plan 均不可手写，lane 内保留旧 Q-broker_client-001/002 原文；新 Q-broker_client-M4-001 由问答工具写入 canonical 工作区未跟踪副本，合并前会移出 canonical 以免阻塞 merge。 注意：最新证据之后工作区又发生了变化，建议重新跑 evidence_run。

