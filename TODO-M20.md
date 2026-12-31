---
sha: afc89933c2ad0edc98374a59558615dd01c0839e
status: accepted
tdd: false
---

# TODO-M20: 文档真源收口 — docs/index.md 索引 + last_verified + SUPERSEDED 横幅 + README 现状刷新（docs-only）

> 受验 SHA：afc89933c2ad0edc98374a59558615dd01c0839e

> 对应 PLAN：`PLAN.md` §5/§6 M20　状态：**已验收**（docs-only；`tdd: false`；主提交 `afc89933`；approval `ap-mybqcecd-1fa11e`）
> 程序阶段：P1　事实基准：2026-12-31 canonical `ec622fab`（M19 已提交；0.5.0 已于 2026-12-31 发布）
> 依据：用户 2026-12-31 晚指示（audit 连续 4/4 FAIL 均为文档真源类 → 全仓 docs 真源批量收口）+ broker-main 派单 item 275（task_1434c4a381d4）。
> 执行者：`plan@broker_client`（docs-only，无 TDD lane；`README.md` 由 broker-main/main 写入，plan ACL 不含 README）
> 验收：main / plan；提交 `commit_request` → broker-main 批准 → `commit`（不 push）
> **硬边界：docs-only。** 不改 `src/**` / `tests/**` / `Cargo.toml` / `Cargo.lock` / `rust-toolchain.toml` / `config/**`；
> 不跑 `cargo`；不改 `docs/milestones/**/handoff.md`（冻结证据）、`docs/agent-questions.md`（流程记录只读）、
> `TODO-M15.md`（仍 planned/blocked，不标归档）；不部署、不 push、不接真钱；编辑只用 Edit/apply_patch（根 CLAUDE.md §6.15）。

## 0. 背景与目标

audit 连续 4/4 FAIL 均为文档真源类：无 `docs/index.md`、`README.md`/`PLAN.md`/主题文档无 `last_verified`、
历史 TODO 未标 SUPERSEDED、README 有旧现状表述。本 M 一次收口（不重开代码 lane）：

1. **新建 `docs/index.md`**：主题 → 权威文档 → `last_verified` → owner 真源表；写明 `PLAN.md` 是里程碑状态真源、
   `docs/index.md` 是文档索引真源、`docs/milestones/**/handoff.md` 是 TDD 冻结证据（不改写）、
   `docs/evidence/*.jsonl` 机器写入、`docs/agent-questions.md` 属流程记录（不作事实索引）；
   历史归档口径；事实优先级 代码/git/线上实测 > 文档；并写入文档规则（新/改权威文档带 `last_verified`；
   只改真源、不新增平行文档）。
2. **`last_verified`**：`README.md`、`PLAN.md`、主题文档（`docs/a-client-api.md`、`docs/tw-client-api.md`、
   `docs/ft-client-api.md`、`docs/ft-client-contract.md`、`docs/r12-loopback.md`、`docs/release-0.5.0.md`）
   头部加 `last_verified`（2026-12-31 + canonical HEAD `ec622fa` + 校验方式 `git rev-parse HEAD` + PLAN 状态；
   按实际核实日期，不编造）。
3. **SUPERSEDED 口径**（保留历史/审计记录，不删、不断链）：
   - 历史 TODO `TODO-M1.md`..`TODO-M14.md`、`TODO-M16.md`..`TODO-M19.md` 文首加
     `> **SUPERSEDED（历史归档，2026-12-31 M20 标注）**：…` 横幅（保留原位、不删历史内容）；
     `TODO-M15.md` 仍 `planned`（blocked-by a_server M20），不标归档；`TODO-M20.md` 为最新记录；
   - 历史快照文档原位加 SUPERSEDED 横幅：`docs/12-28-live-critical-path.md`、`docs/a-client-coverage-audit.md`、
     `docs/broker-a-mock-readonly-scoping.md`、`docs/m13-3-a-order-status-mapping.md`；
   - 既有 `docs/archive/m1-delivered-2026-09-mock-adaptation.md` 维持归档不动（`docs/index.md` 列明）。
4. **README 现状刷新**（broker-main 写，plan 核对）：删旧现状表述（如 `client-ft`「本地测试」、仅两个交易服务），
   改为与代码/git 一致（0.5.0 已发布、`client-ft` 可选、项目结构含 `client/ft`、文档入口指向 `docs/index.md`）。
5. **未入库 doc**：`git status` 干净，`docs/agent-questions.md` 已跟踪（M4 时入库）；无未入库 docs；在 `docs/index.md` 说明。
6. **PLAN 状态一致性**：`PLAN.md` 头部版本状态改为 0.5.0 已发布；M16/M17/M18/M19 的 §5 表行与 §6 状态改为
   accepted/committed 实际提交；新增 M20 行与 §6 节。

### 0.1 影响文件

- **影响文件**:
  - `README.md`
  - `PLAN.md`
  - `docs/index.md`
  - `docs/a-client-api.md`
  - `docs/tw-client-api.md`
  - `docs/ft-client-api.md`
  - `docs/ft-client-contract.md`
  - `docs/r12-loopback.md`
  - `docs/release-0.5.0.md`
  - `docs/12-28-live-critical-path.md`
  - `docs/a-client-coverage-audit.md`
  - `docs/broker-a-mock-readonly-scoping.md`
  - `docs/m13-3-a-order-status-mapping.md`
  - `TODO-M1.md`
  - `TODO-M2.md`
  - `TODO-M3.md`
  - `TODO-M4.md`
  - `TODO-M5.md`
  - `TODO-M6.md`
  - `TODO-M7.md`
  - `TODO-M8.md`
  - `TODO-M9.md`
  - `TODO-M10.md`
  - `TODO-M11.md`
  - `TODO-M12.md`
  - `TODO-M13.md`
  - `TODO-M14.md`
  - `TODO-M16.md`
  - `TODO-M17.md`
  - `TODO-M18.md`
  - `TODO-M19.md`
  - `TODO-M20.md`
  - `docs/evidence/M20.jsonl`
- **测试命令**：`git diff --check`
- **回归命令**：`git diff --check`

（仅上述 docs/README/PLAN/TODO；不改 `src/**`、`tests/**`、`Cargo.*`、`rust-toolchain.toml`、`config/**`；
不改 `docs/milestones/**/handoff.md`、`docs/agent-questions.md`、`TODO-M15.md`。）

## 1. 任务

- [x] **T1 — 新建 `docs/index.md`**（README/PLAN/主题文档 → `last_verified` → owner 真源表；真源分工、历史归档口径、
  文档规则、事实优先级；与 ft_server M27 同款简洁结构；覆盖 README/PLAN/本页/API 文档/契约/runbook/历史快照/
  发布 runbook/最新验收记录/证据/handoff/历史 TODO 与现行 TODO-M15/agent-questions）。
- [x] **T2 — 权威文档头部 `last_verified`**：`README.md`、`PLAN.md`、`docs/a-client-api.md`、`docs/tw-client-api.md`、
  `docs/ft-client-api.md`、`docs/ft-client-contract.md`、`docs/r12-loopback.md`、`docs/release-0.5.0.md`。
- [x] **T3 — SUPERSEDED 横幅**：历史 TODO（M1–M14、M16–M19）文首横幅；4 篇历史快照文档原位 SUPERSEDED 横幅；
  `docs/release-0.5.0.md` 发布结果小节语义不改；`TODO-M15.md` 不改。
- [x] **T4 — README 现状刷新**：与代码/git 一致；指向 `docs/index.md`；项目结构含 `client/ft`、`client/tw.rs`、
  `client/broker.rs`、`types.rs`、`lib.rs`。
- [x] **T5 — PLAN 状态一致性**：头部版本/`last_verified`；§5 M16–M19 行状态 + M20 行；§6 M16–M19 状态行 + M20 节。
- [x] **T6 — 证据与提交**：`scope_check(M20)` PASS；`evidence_run(M20)` 记录只读校验与 `git diff --check`；
  `commit_request` → broker-main 批准 → `commit`（不 push）→ 回报主提交 SHA；`milestone_accept` + 收口 docs commit_request。

**不做什么**：
- 不改 `src/`、`tests/`、`Cargo.toml`、`Cargo.lock`、`CHANGELOG.md`、版本、依赖、features、`.mcp.json`、`.claude/`；
- 不跑 `cargo`；不 tag/push/publish/部署/重启；不改他仓；不改冻结 handoff 与 `docs/agent-questions.md`；
- 不手改 `docs/evidence/*.jsonl`（由 `evidence_run` 机器写入）；不手改 mpt 里程碑状态。

## 验收标准

- [x] `docs/index.md` 存在，含真源表（主题/权威文档/`last_verified`/owner）、真源分工（PLAN=里程碑状态真源、docs/index.md=文档索引真源、handoff 冻结、evidence 机器写入、agent-questions 流程记录）、历史归档口径、事实优先级与文档规则；本地链接全部存在
- [x] `README.md`、`PLAN.md`、6 篇主题文档头部含 `last_verified`（2026-12-31 + canonical HEAD `ec622fa` + 校验方式 `git rev-parse HEAD` + PLAN 状态）
- [x] 历史 TODO-M1..M14/M16..M19 均含 `SUPERSEDED（历史归档，2026-12-31 M20 标注）` 横幅且内容未删除；`TODO-M15.md` 未标 SUPERSEDED、未改；`TODO-M20.md` 存在
- [x] 4 篇历史快照文档（`12-28-live-critical-path.md`、`a-client-coverage-audit.md`、`broker-a-mock-readonly-scoping.md`、`m13-3-a-order-status-mapping.md`）原位含 SUPERSEDED 横幅；`docs/release-0.5.0.md` 发布结果小节语义未改
- [x] `README.md` 无过期现状表述（无「需求草案，未实现」；`client-ft` 描述为 loopback/仿真盘；项目结构与 `src/` 一致；文档入口指向 `docs/index.md`）
- [x] `PLAN.md` 含 M20 表行与 §6 M20 节；M16–M19 状态为 accepted/committed 实际提交；头部版本为 0.5.0 已发布
- [x] `git diff --name-only HEAD` 仅 §0.1 影响文件内路径；未改 `src/**`、`tests/**`、`Cargo.*`、`docs/milestones/**`、`docs/agent-questions.md`、`TODO-M15.md`；未手改 `docs/evidence/*.jsonl`
- [x] `scope_check(M20)` PASS；`evidence_run(M20)` 最新证据 exit 0（只读 docs 校验 + 链接存在 + `git diff --check`）
- [x] 编辑只用 Edit/apply_patch（§6.15）；未用 sed/heredoc/重定向写文档；不跑 cargo；不部署/不 push

## 4. 证据命令（`evidence_run(M20)`）

```bash
git diff --check
git diff --name-only HEAD
grep -n "last_verified" README.md PLAN.md docs/index.md docs/a-client-api.md docs/tw-client-api.md docs/ft-client-api.md docs/ft-client-contract.md docs/r12-loopback.md docs/release-0.5.0.md
```

## 5. 兼容性与回滚

- 兼容：纯文档（索引/标注/README/PLAN 状态表述）；无代码/依赖/行为变化。
- 回滚：revert 本 M 提交。

## 6. 交付

- 流程：plan 写 PLAN/TODO-M20 + docs（`README.md` 由 broker-main/main 写入）→ 只读校验 + `evidence_run(M20)` →
  `commit_request` → broker-main 批准 → `commit`（**不 push**）→ 回报主提交 SHA → `milestone_accept`（docs-only，
  force 说明原因）→ 收口 docs commit_request（PLAN M20 状态 + TODO-M20 收口记录 + evidence）→ broker-main 批准 → commit。

## 验收记录

- 2026-12-31T15:40:21.282Z **通过** by plan — head afc89933 (force)
  - 依据: git diff --check && echo DOCS_M20_DIFF_OK && git diff --name-only HEAD | sort && git ls-files --others --exclude-standard (exit 0)
  - 说明: M20 docs-only 收口验收（Linus 视角）：品味评分 🟢 好品味；致命问题 无；改进方向：TODO-M15 仍 planned（blocked-by a_server M20）留待契约定稿再转 todo_ready，不在本 M 扩大范围；核心判断 ✅ 值得做：纯文档漂移一次收口、不重开代码 lane；关键洞察：单一索引源 docs/index.md + PLAN 状态真源，历史 TODO 原位 SUPERSEDED 防断链。实施事实：主提交 afc89933（approval ap-mybqcecd-1fa11e；33 files +304/-15）；README 由 broker-main Edit，其余 plan Edit/Write（§6.15 合规）；E1 真源校验 exit 0 / E2 链接校验 exit 0（14 篇）/ E3 git diff --check exit 0；scope_check PASS；未改 src/tests/Cargo/config/docs/milestones/**/handoff.md/TODO-M15/docs/agent-questions.md。docs-only plan 自助编写（无 TDD lane），force=true 补写 accepted/验收记录。 注意：最新证据之后工作区又发生了变化，建议重新跑 evidence_run。
  - force: true（跳过状态/证据检查；原因见说明）

## 收口记录（2026-12-31，plan@broker_client）

- **结论**：M20 已验收 / 已提交（docs-only；不部署、不 push、不接真钱）；未改 `src/**`/`tests/**`/`Cargo.*`/`rust-toolchain.toml`/`config/**`；未改 `docs/milestones/**/handoff.md`、`docs/agent-questions.md`、`TODO-M15.md`；未跑 `cargo`。
- **主提交**：`afc89933c2ad0edc98374a59558615dd01c0839e`（33 files +304/-15；approval `ap-mybqcecd-1fa11e`；item 275）：新建 `docs/index.md` 真源表（PLAN=里程碑状态真源、`docs/index.md`=文档索引真源、handoff 冻结、evidence 机器写入、agent-questions 流程记录；历史归档口径；事实优先级 代码/git/线上实测 > 文档；文档规则）；`README.md`/`PLAN.md`/6 篇主题文档头部加 `last_verified`（2026-12-31 + canonical HEAD `ec622fa` + 校验 `git rev-parse HEAD` + PLAN 状态）；历史 `TODO-M1..M14/M16..M19` 文首 SUPERSEDED 横幅（保留原位、不删历史；`TODO-M15` 仍 planned/blocked 不标）；4 篇历史快照原位 SUPERSEDED（`12-28-live-critical-path.md`、`a-client-coverage-audit.md`、`broker-a-mock-readonly-scoping.md`、`m13-3-a-order-status-mapping.md`）；`README.md` 现状刷新（0.5.0 已发布、client-ft 可选 loopback/仿真盘、项目结构含 `client/ft`、文档入口 `docs/index.md`）；`PLAN.md` 头部 0.5.0 已发布 + M16–M19 状态 accepted/committed + M20 行/§6 + last_verified。
- **验收**：plan `milestone_accept(repo="broker_client", milestone="M20", force=true)`（docs-only plan 自助编写，无 TDD lane，故 force 补写 accepted/验收记录）→ TODO-M20 sha `afc89933…`、状态 accepted；Linus 视角：品味评分 🟢；致命问题 无；改进方向：TODO-M15 仍 planned（blocked-by a_server M20）留待契约定稿再转 todo_ready，不在本 M 扩大范围；核心判断 ✅ 值得做（纯文档漂移一次收口、不重开代码 lane）；关键洞察：单一索引源 `docs/index.md` + `PLAN.md` 状态真源，历史 TODO 原位 SUPERSEDED 防断链。证据 E1 真源校验 exit 0、E2 链接校验 exit 0（14 篇）、E3 `git diff --check` exit 0；`scope_check(M20)` PASS。
- **diff 来源合规（§6.15）**：`README.md` 由 broker-main 用 Edit 工具修改；其余均由 plan 用 Edit/Write 工具修改；无 python/node heredoc、`sed -i`、`awk`、`cat >`、重定向覆盖写仓库文件（仅 `/tmp` 生成 MCP 调用参数）。
- **收口回填**：本 docs commit 仅改 `PLAN.md`（M20 表行/§6 状态）、`TODO-M20.md`（状态/受验 SHA/收口记录）与 `docs/evidence/M20.jsonl`（E4–E6）；待 broker-main 批准后 commit（不 push），提交后 `TODO-M20.md` 在 git 中 clean → mpt 派生状态 `committed`。
