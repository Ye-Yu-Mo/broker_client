---
sha: fef31ebbcfbad9229aaa654a2d34be5752e06ce0
tdd: false
status: accepted
---

# TODO-M22: 文档 last_verified 去 HEAD 写死（audit FAIL-1；docs-only）

> 对应 PLAN：`PLAN.md` §5/§6 M22　状态：**已验收/已提交**（`1e43184` + README `fef31eb`；approval `ap-mybv51gl-faeb38`；plan accept force；Linus 🟢；详见 §收口记录）
> 流程（docs-only，已完成）：无 TDD lane；plan 直接 commit_request → broker-main 批准 → commit（不 push）
> 程序阶段：P1　事实基准：2027-01-01 canonical `142cc76`（M21 docs 立项已提交；其后源码改动由 M21 TDD lane 另行提交）
> 决策依据：audit-main 抽检 broker_client（draw `20261231T174537Z-162486`）报 **FAIL-1 文档 HEAD 写死**（item 335；broker-main 2027-01-01 核对并派单，msg_f703bf41c357）：
> `README.md:3` last_verified 写死 canonical HEAD `ec622fa`（实际已前进到 `142cc76`）、`docs/index.md:3` 写 `66c33c5`、`docs/index.md:42` 文档规则 1 仍要求「日期 + canonical HEAD + 校验方式」→ 每次提交都会让 last_verified 立即过期。
> 执行者：`plan@broker_client`（docs-only；`README.md` 按 ACL 由 broker-main/main 写入或 plan 经其确认后写入）
> 验收：broker-main（审批时核 diff）；不改 `src/**` / `tests/**` / `Cargo.toml` / `Cargo.lock` / 版本 / CHANGELOG；不跑 cargo；不部署、不 push；编辑只用 Edit/Write（根 `CLAUDE.md` §6.15）。

## 0. 背景与目标

audit FAIL-1（item 335）：文档头部把 canonical HEAD 写死成具体 SHA，提交一次（哪怕 docs-only）就立刻漂移，audit 抽检前言不搭后语。本 M 把 `last_verified` 改成 **HEAD-agnostic 口径**：

- 头部 `last_verified` 写：日期 + **代码基线**（最近一次改动代码/立项的 SHA，如 `142cc76`；或「HEAD 以 `git log -1` 为准」）+ 校验方式（`git log -1` + `PLAN.md` 状态）+ 明确注明「其后仅 docs-only 提交，HEAD 以 `git log -1` 为准」，**不写死 canonical HEAD**；
- `docs/index.md` 文档规则 1 改为 HEAD-agnostic 要求；
- 统一清理仓库内所有 `last_verified: ... canonical HEAD \`<sha>\`` 写法（README、PLAN、index、a/tw/ft API、ft contract、r12-loopback、release-0.5.0，以及历史快照文档头部由 M20 加的 last_verified 行），最小改动、不改正文内容；
- `docs/index.md` 索引表补 `TODO-M22.md` 行；`PLAN.md` 补 M22 行/§6；
- README 状态行对齐最新：M1–M14/M16–M20 已验收/已提交、M15 planned-blocked、M21 todo_ready（P1 修复 TDD 进行中）、M22 docs-only。

### 0.1 影响文件

- **影响文件**:
  - `README.md`
  - `PLAN.md`
  - `TODO-M22.md`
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

## 1. 任务（docs-only；直接 Edit/Write）

- [ ] **T1 — 新建 `TODO-M22.md` + `PLAN.md` M22 行/§6**（docs-only 立项，注明 audit draw `20261231T174537Z-162486` / FAIL-1 / item 335）；`PLAN.md` 头部 `last_verified` 改 HEAD-agnostic 口径（代码基线 `142cc76` + `git log -1` + PLAN 状态；M21 todo_ready、M22 docs-only）。
- [ ] **T2 — `README.md:3`** last_verified 改 HEAD-agnostic：日期 2027-01-01 + 代码基线 `142cc76`（其后仅 docs-only 提交，HEAD 以 `git log -1` 为准）+ 校验方式（`git log -1` + `PLAN.md` 状态）+ 状态（0.5.0 已发布，M1–M14/M16–M20 已验收/已提交，M15 planned-blocked，M21 todo_ready，M22 docs-only）。
- [ ] **T3 — `docs/index.md`**：`last_verified` 行改 HEAD-agnostic（代码基线 `142cc76`，HEAD 以 `git log -1` 为准）；文档规则 1 改为「日期 + 校验方式（HEAD-agnostic 口径：写代码基线或『HEAD 以 `git log -1` 为准』，**不写死 canonical HEAD**）」；索引表补 `TODO-M22.md` 行；同步 README/PLAN/a/tw API 行的 `last_verified` 列（注明 M22 口径统一）。
- [ ] **T4 — `docs/a-client-api.md` / `docs/tw-client-api.md` / `docs/ft-client-api.md` / `docs/ft-client-contract.md` / `docs/r12-loopback.md` / `docs/release-0.5.0.md`** 头部 `last_verified` 统一 HEAD-agnostic（保留各自核验日期与轮次说明，仅把 `canonical HEAD \`<sha>\`` 换成 `代码基线 \`142cc76\`（其后仅 docs-only 提交，HEAD 以 \`git log -1\` 为准）` + 校验 `git log -1` + `PLAN.md` 状态）。
- [ ] **T5 — 历史快照 4 篇**（`docs/12-28-live-critical-path.md`、`docs/a-client-coverage-audit.md`、`docs/broker-a-mock-readonly-scoping.md`、`docs/m13-3-a-order-status-mapping.md`）头部 last_verified 同口径替换（保留「历史快照，未改写原文」注记与 SUPERSEDED 声明）。
- [ ] **T6 — 只读核对**：`rg -n "canonical HEAD \`" README.md PLAN.md docs/` 无命中（历史 TODO/archive 内若出现属冻结历史可保留，须在回执说明）；`git diff --check` exit 0；`git diff --stat` 仅本文件清单；版本仍 0.5.0、未改 src/tests/Cargo。

**不做什么**：不改 src/tests/Cargo/Cargo.lock/版本/CHANGELOG；不改 M21 lane 或其影响文件（源码/测试）；不重写历史快照正文；不跑 cargo；不部署/不 push/不接真钱。

## 验收标准

- [x] `README.md`、`docs/index.md`、`PLAN.md`、`docs/a-client-api.md`、`docs/tw-client-api.md` 等全部主题文档头部不再写死 canonical HEAD，改为日期 + 代码基线（`142cc76`）+「HEAD 以 `git log -1` 为准」+ 校验方式
- [x] `docs/index.md` 文档规则 1 明确 HEAD-agnostic 口径（不写死 canonical HEAD）
- [x] `PLAN.md` 有 M22 行与 §6；`docs/index.md` 索引表有 TODO-M22 行
- [x] `git diff --check` exit 0；`scope_check(repo=broker_client, milestone=M22)` PASS；仅 docs 文件改动（含 README.md，由 broker-main 写入或确认）；未改 src/tests/Cargo；未 push/部署
- [x] commit_request（milestone M22）→ broker-main 批准 → commit（不 push）→ 回执一行 commit sha 给 broker-main（转 item 335/audit-main）

## 2. 证据命令

```bash
rg -n "canonical HEAD \`" README.md PLAN.md docs/ || true   # 期望：无命中（历史 TODO/archive 除外）
git diff --check
git diff --stat
```

## 3. 兼容性与回滚

- 纯文档；不改变任何接口/行为；回滚 = revert 本 M 提交。

## 验收记录

- 2026-12-31T17:56:02.714Z **通过** by plan — head fef31ebb (force)
  - 依据: (force)
  - 说明: M22 docs-only（audit FAIL-1/item 335）：13 文件 docs commit 1e43184 + README.md commit fef31eb（broker-main 写）；scope_check PASS；git diff --check rc=0；rg 无 last_verified canonical HEAD 写死（历史记录文本除外）；不 push/不部署/不改 src/tests/Cargo/版本。
  - force: true（跳过状态/证据检查；原因见说明）

## 收口记录（2027-01-01，plan@broker_client）

- **结论**：M22 已验收 / 已提交（docs-only；不部署、不 push、不接真钱）；仅 docs/README/PLAN/TODO 改动；未改 `src/**`/`tests/**`/`Cargo.*`/版本/CHANGELOG；未跑 `cargo`。
- **提交**：`1e43184642d55c3ea229c3cb27a17443c3ee2791`（13 files：PLAN.md M22 行/§6、TODO-M22.md、docs/index.md 规则 1 HEAD-agnostic + TODO-M22 行、a/tw/ft API、ft-client-contract、r12-loopback、release-0.5.0、4 篇历史快照头部；approval `ap-mybv51gl-faeb38`）+ `fef31ebbcfbad9229aaa654a2d34be5752e06ce0`（README.md:3，由 broker-main Edit 写入并单独提交；plan ACL 不含 README.md）。
- **口径**：全部 `last_verified` 改为「日期 + 代码基线 `142cc76`（其后仅 docs-only 提交，HEAD 以 `git log -1` 为准）+ 校验：`git log -1` + `PLAN.md` 状态」；`docs/index.md` 文档规则 1 明确不写死 canonical HEAD；`TODO-M1..M20`/`docs/archive` 等历史记录正文与 PLAN 历史里程碑描述中的旧「canonical HEAD」字样属冻结历史，保留不改（回执说明）。
- **验收**：plan `milestone_accept(repo="broker_client", milestone="M22", force=true)`（docs-only 无 TDD lane）；Linus 视角：品味 🟢（把「每次提交即过期」的特殊情况消除，口径收敛为一条规则）；致命问题 无；改进方向：后续新增/修改文档按 `docs/index.md` 规则 1 执行 HEAD-agnostic 口径。
- **回执**：broker-main `fef31eb` 后转 item 335 / audit-main 复核。
