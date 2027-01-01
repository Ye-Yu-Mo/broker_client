---
sha: e309415078f1c04b42c3d5349207245c5734f1ed
tdd: false
status: accepted
---

# TODO-M23: 收口状态行与文档索引口径对齐（audit FAIL-1/FAIL-2；docs-only）

> 对应 PLAN：`PLAN.md` §5/§6 M23　状态：**已验收/已提交**（docs-only；主提交 `e309415`；approval `ap-myc6vkbp-953dfb`；`evidence_run` E1–E3 全 exit 0；main 验收 2026-12-31T23:23:06Z（force，3 evidence）；Linus 🟢；详见 §收口记录）
> 流程（docs-only，已完成）：无 TDD lane；plan 直接 commit_request → broker-main 批准 → commit（不 push）→ main 验收
> 程序阶段：P1　事实基准：2027-01-01 canonical `9351726`（`release/v0.4.1`；crate 0.5.0 已发布，M1–M14/M16–M22 已验收/已提交，M15 planned-blocked）
> 决策依据：收口抽检（console-main draw `20261231T231529Z-a3fd5c`；HEAD `9351726` clean；branch `release/v0.4.1`）2 项低影响 docs-only FAIL（Proxy 转 broker-main）：
> - **FAIL-1**：`TODO-M21.md:9` 与 `TODO-M22.md:9` 正文状态行仍「todo_ready（TDD：test red → …）/（docs-only…）」，而 frontmatter `status: accepted`、PLAN §6 已记已验收/已提交（M21 lane `6db2e19` → merge `9f31c1a`、approval `ap-mybwirhe-d9a871`；M22 `1e43184` + README `fef31eb`、approval `ap-mybv51gl-faeb38`；`TODO-M21.md` §收口记录自述已验收/已提交与 :9 矛盾）。
> - **FAIL-2**：`docs/index.md:8`「`TODO-M20.md` 为最新收口记录」、`:26`「最新文档收口记录（M20…）」过时（M21/M22 已收口）；相邻 `:25`「最新已验收里程碑记录（M19…）」同样过时。
> 执行者：`plan@broker_client`（docs-only；只改 PLAN/TODO/docs）
> 验收：broker-main（审批时核 diff）；不改 `src/**` / `tests/**` / `Cargo.toml` / `Cargo.lock` / 版本 / CHANGELOG / 冻结 `docs/milestones/**/handoff.md` / 手写 `docs/evidence/*.jsonl`；不跑 cargo；不部署、不 push；编辑只用 Edit/Write（根 `CLAUDE.md` §6.15）。

## 0. 背景与目标

M21（第二波代码自查 P1 修复，代码）与 M22（`last_verified` 去 HEAD 写死，docs-only）均已验收/已提交，但收口抽检发现两处 docs-only 口径漂移：

1. **FAIL-1（状态行矛盾）**：两个 TODO 的 frontmatter `status: accepted` 与 PLAN §6 已是已验收/已提交，正文 `:9` 仍写 `todo_ready（TDD：…）` / `todo_ready（docs-only…）`。修复：正文状态行改「已验收/已提交」（写受验/merge sha 与 approval），把 TDD/流程描述移到下一行（`> 流程（…，已完成）：…`），不改 frontmatter、不改 PLAN 状态、不改验收/收口记录正文。
2. **FAIL-2（索引口径过时）**：`docs/index.md:8` 仍称 `TODO-M20.md` 为最新收口记录；`:25` 仍称 M19 为最新已验收里程碑记录、`:26` 仍称 M20 为最新文档收口记录。修复：按事实指向 M21/M22；M19/M20 及之前保留为历史（SUPERSEDED 说明与历史内容保留、不删）；顺查 `:27`/`:28`（「现行 TODO」→「最新收口 TODO」）、`:35`（补 M21 handoff）、`:36`（证据日志 `M1..M21`，注明 M22 docs-only 无 evidence 文件）。

非目标（本 M 不做）：`src/client/a/types.rs` 3369 行等大文件拆分（另立小 M）；M22 无 evidence 文件（TODO-M22 未要求，非缺证）；不改 README / 源码 / 测试 / Cargo / 版本 / CHANGELOG；不改冻结 evidence/handoff；不跑 cargo；不部署/不 push。

### 0.1 影响文件

- **影响文件**:
  - `PLAN.md`
  - `TODO-M23.md`
  - `TODO-M21.md`
  - `TODO-M22.md`
  - `docs/index.md`
  - `docs/evidence/M23.jsonl`

## 1. 任务（docs-only；直接 Edit/Write）

- [x] **T1 — `TODO-M21.md:9`** 正文状态行改「**已验收/已提交**」（lane commit `6db2e19` → merge `9f31c1a`；approval `ap-mybwirhe-d9a871`；TDD red E1 → green E2–E7 → verify E8–E16 全 rc=0；Linus 🟢；详见 §收口记录）；TDD 流程描述移至下一行。
- [x] **T2 — `TODO-M22.md:9`** 正文状态行改「**已验收/已提交**」（`1e43184` + README `fef31eb`；approval `ap-mybv51gl-faeb38`；plan accept force；Linus 🟢；详见 §收口记录）；docs-only 流程描述移至下一行。
- [x] **T3 — `docs/index.md`**：`:3` `last_verified` 注记本轮 M23 索引口径对齐（HEAD-agnostic，代码基线仍 `9f31c1a`）；`:8` 历史归档口径改「最新收口记录：`TODO-M22.md`（docs-only）/ `TODO-M21.md`（代码）；`TODO-M20.md` 及之前为历史归档」（保留 SUPERSEDED 历史说明与内容）；`:25` 改「最新已验收里程碑记录（M21 代码 / M22 docs-only）」并保留 M19/M20 历史指针；`:26` 改「最新文档收口记录（M22 docs-only；M21 代码）」并保留 M20 历史指针；`:27`/`:28` 改「最新收口 TODO」并补 approval；补 `TODO-M23.md` 行；`:35` 补 M21 handoff 链接；`:36` 证据日志范围改 `M1..M21`（注明 M22 docs-only 无 evidence 文件）。
- [x] **T4 — 新建 `TODO-M23.md` + `PLAN.md` M23 行/§6**（PLAN 头部状态注记加 M23 docs-only todo_ready）。
- [x] **T5 — 只读核对**：grep 文本断言（两 TODO 状态行、index 新旧口径、PLAN M23 行/节）；`git diff --check` exit 0；`git diff --stat` 仅本文件清单；Cargo 版本仍 0.5.0、未改 src/tests/Cargo。

## 验收标准

- [x] `TODO-M21.md:9` 与 `TODO-M22.md:9` 正文状态为「已验收/已提交」，含受验/merge sha 与 approval；TDD/流程描述移至下一行；与 frontmatter `status: accepted`、PLAN §6 三处一致
- [x] `docs/index.md:8` 为「最新收口记录：`TODO-M22.md`（docs-only）/ `TODO-M21.md`（代码）；`TODO-M20.md` 及之前为历史归档」；`:25`/`:26` 及相邻行按事实指向 M21/M22 最新收口记录，历史内容保留不删
- [x] `PLAN.md` 有 M23 行与 §6；`docs/index.md` 索引表有 TODO-M23 行
- [x] `git diff --check` exit 0；`scope_check(repo=broker_client, milestone=M23)` PASS；仅 docs/PLAN/TODO 文件改动；未改 src/tests/Cargo/版本/冻结 evidence/handoff；未 push/部署
- [x] commit_request（milestone M23）→ broker-main 批准 → commit（不 push）→ 回执一行 commit sha 给 broker-main；main 验收后收口回填

## 2. 证据命令

```bash
grep -Fq '状态：**已验收/已提交**' TODO-M21.md
grep -Fq '状态：**已验收/已提交**' TODO-M22.md
! grep -Fq 'todo_ready（TDD' TODO-M21.md
! grep -Fq 'todo_ready（docs-only' TODO-M22.md
grep -Fq '最新收口记录：`TODO-M22.md`（docs-only）/ `TODO-M21.md`（代码）' docs/index.md
! grep -Fq '为最新收口记录' docs/index.md
grep -Fq '最新已验收里程碑记录（M21 代码 / M22 docs-only）' docs/index.md
grep -Fq '最新文档收口记录（M22 docs-only；M21 代码）' docs/index.md
grep -Fq '| M23 |' PLAN.md && grep -Fq '### M23 ' PLAN.md
git diff --check
git diff --stat
```

## 3. 兼容性与回滚

- 纯文档；不改变任何接口/行为；回滚 = revert 本 M 提交（含收口回填提交）。

## 验收记录

- 2026-12-31T23:23:06.428Z **通过** by main — head e3094150 (dirty) (force)
  - 依据: git status --short && git diff --stat && grep -n '^version' Cargo.toml (exit 0)
  - 说明: docs-only M23（audit draw a3fd5c FAIL-1/FAIL-2，item 395）：主提交 e309415078f1c04b42c3d5349207245c5734f1ed（6 files：TODO-M21/TODO-M22 正文状态改已验收/已提交+受验/merge sha+approval、docs/index 最新收口记录改 M22/M21 并把 M20 及之前归历史归档、PLAN M23、evidence M23）；scope_check PASS，E1–E3 exit0；§6.15 合规（Edit/Write）；Linus 🟢 好品味；致命问题 无；改进方向：状态口径以 frontmatter+PLAN 工具为真源、正文同步。 注意：最新证据之后工作区又发生了变化，建议重新跑 evidence_run。
  - force: true（跳过状态/证据检查；原因见说明）

## 收口记录（2027-01-01，plan@broker_client）

- **结论**：M23 已验收 / 已提交（docs-only；不部署、不 push、不接真钱）；仅 docs/PLAN/TODO/机器 evidence 改动；未改 `src/**`/`tests/**`/`Cargo.*`/版本/CHANGELOG/冻结 `docs/milestones/**/handoff.md`/手写 evidence；未跑 `cargo`。
- **提交**：`e309415078f1c04b42c3d5349207245c5734f1ed`（6 files：`PLAN.md` M23 行/§6、`TODO-M23.md`、`TODO-M21.md:9`、`TODO-M22.md:9`、`docs/index.md`、`docs/evidence/M23.jsonl`；approval `ap-myc6vkbp-953dfb`）。收口回填为独立 docs commit（本文件 §验收记录/§收口记录、PLAN M23 行/§6 状态、docs/index M23 行状态）。
- **修复回执**：
  - **FAIL-1**：`TODO-M21.md:9` 正文状态改「已验收/已提交」（lane `6db2e19` → merge `9f31c1a`；approval `ap-mybwirhe-d9a871`；TDD red E1 → green E2–E7 → verify E8–E16 全 rc=0）；`TODO-M22.md:9` 同（`1e43184` + README `fef31eb`；approval `ap-mybv51gl-faeb38`；plan accept force）；TDD/流程描述移至下一行 `> 流程（…，已完成）：…`；正文/frontmatter/PLAN §6 三处一致。
  - **FAIL-2**：`docs/index.md:8` 历史归档口径改「最新收口记录：TODO-M22.md（docs-only）/ TODO-M21.md（代码）；TODO-M20.md 及之前为历史归档」（SUPERSEDED 说明与历史内容保留不删）；`:25` 改「最新已验收里程碑记录（M21 代码 / M22 docs-only）」（M19/M20 保留为历史指针）；`:26` 改「最新文档收口记录（M22 docs-only；M21 代码）」（M20 保留为历史指针）；顺带修正 `:27`/`:28`（「现行 TODO」→「最新收口 TODO」+ approval）、补 `TODO-M23.md` 行、`:35` 补 `milestones/M21/handoff.md`、`:36` 证据日志范围改 `M1..M21`（注明 M22 docs-only 无 evidence 文件）、`:12` 核对日期图例改 `2027-01-01`。
  - **收口时点补充**：M23 验收后自身成为最新已收口里程碑，按同一事实口径将 `docs/index.md` `:8`/`:25`/`:26` 的首项补为 `TODO-M23.md`（M23 docs-only；M22/M21/M20 口径与历史指针保留），避免刚修完的「最新」口径立刻再次过时；`docs/index.md` `:17`/`:18` 末更说明补 M23。
- **证据**：`evidence_run(M23)` E1（grep 文本断言）exit 0、E2（`git diff --check`）exit 0、E3（`git diff --stat` 仅 docs + 版本 0.5.0）exit 0；收口 docs commit 前再次 `evidence_run` 复验（见 `docs/evidence/M23.jsonl`）。`scope_check(repo=broker_client, milestone=M23, as_role=plan)` PASS。
- **验收**：main@broker `milestone_claim`→`milestone_complete`→`milestone_accept(force=true)`（3 evidence；受验 SHA `e309415078f1c04b42c3d5349207245c5734f1ed`；2026-12-31T23:23:06Z）；Linus 视角：品味 🟢（把「正文状态行与机器状态各写一份」的漂移收敛为「frontmatter+PLAN 工具为真源、正文同步」）；致命问题 无；改进方向：后续收口回填同步改正文状态行；大文件拆分另立小 M；M22 docs-only 无 evidence（非缺证）。
- **回执**：已随收口 commit 报 broker-main（转 Proxy / console-main audit draw `20261231T231529Z-a3fd5c`）；不 push。
- **M24 补齐**：2027-01-01 M24 将 §1 T1–T5 任务清单勾选补齐为 `- [x]`（仅勾选、不改语义；M23 收口时验收标准已勾，任务清单遗漏）。
