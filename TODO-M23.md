---
tdd: false
status: todo_ready
---

# TODO-M23: 收口状态行与文档索引口径对齐（audit FAIL-1/FAIL-2；docs-only）

> 对应 PLAN：`PLAN.md` §5/§6 M23　状态：**todo_ready（docs-only，无 TDD lane；plan 直接 commit_request → broker-main 批准 → commit，不 push）**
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

- [ ] **T1 — `TODO-M21.md:9`** 正文状态行改「**已验收/已提交**」（lane commit `6db2e19` → merge `9f31c1a`；approval `ap-mybwirhe-d9a871`；TDD red E1 → green E2–E7 → verify E8–E16 全 rc=0；Linus 🟢；详见 §收口记录）；TDD 流程描述移至下一行。
- [ ] **T2 — `TODO-M22.md:9`** 正文状态行改「**已验收/已提交**」（`1e43184` + README `fef31eb`；approval `ap-mybv51gl-faeb38`；plan accept force；Linus 🟢；详见 §收口记录）；docs-only 流程描述移至下一行。
- [ ] **T3 — `docs/index.md`**：`:3` `last_verified` 注记本轮 M23 索引口径对齐（HEAD-agnostic，代码基线仍 `9f31c1a`）；`:8` 历史归档口径改「最新收口记录：`TODO-M22.md`（docs-only）/ `TODO-M21.md`（代码）；`TODO-M20.md` 及之前为历史归档」（保留 SUPERSEDED 历史说明与内容）；`:25` 改「最新已验收里程碑记录（M21 代码 / M22 docs-only）」并保留 M19/M20 历史指针；`:26` 改「最新文档收口记录（M22 docs-only；M21 代码）」并保留 M20 历史指针；`:27`/`:28` 改「最新收口 TODO」并补 approval；补 `TODO-M23.md` 行；`:35` 补 M21 handoff 链接；`:36` 证据日志范围改 `M1..M21`（注明 M22 docs-only 无 evidence 文件）。
- [ ] **T4 — 新建 `TODO-M23.md` + `PLAN.md` M23 行/§6**（PLAN 头部状态注记加 M23 docs-only todo_ready）。
- [ ] **T5 — 只读核对**：grep 文本断言（两 TODO 状态行、index 新旧口径、PLAN M23 行/节）；`git diff --check` exit 0；`git diff --stat` 仅本文件清单；Cargo 版本仍 0.5.0、未改 src/tests/Cargo。

## 验收标准

- [ ] `TODO-M21.md:9` 与 `TODO-M22.md:9` 正文状态为「已验收/已提交」，含受验/merge sha 与 approval；TDD/流程描述移至下一行；与 frontmatter `status: accepted`、PLAN §6 三处一致
- [ ] `docs/index.md:8` 为「最新收口记录：`TODO-M22.md`（docs-only）/ `TODO-M21.md`（代码）；`TODO-M20.md` 及之前为历史归档」；`:25`/`:26` 及相邻行按事实指向 M21/M22 最新收口记录，历史内容保留不删
- [ ] `PLAN.md` 有 M23 行与 §6；`docs/index.md` 索引表有 TODO-M23 行
- [ ] `git diff --check` exit 0；`scope_check(repo=broker_client, milestone=M23)` PASS；仅 docs/PLAN/TODO 文件改动；未改 src/tests/Cargo/版本/冻结 evidence/handoff；未 push/部署
- [ ] commit_request（milestone M23）→ broker-main 批准 → commit（不 push）→ 回执一行 commit sha 给 broker-main；main 验收后收口回填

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
