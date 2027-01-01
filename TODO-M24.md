---
sha: 4312b25985a56cfa077be8a6fe86f79c919f6e62
tdd: false
status: accepted
---

# TODO-M24: 文档索引 README 行 last_verified 同步 + TODO-M23 任务勾选补齐（audit FAIL；docs-only）

> last_verified: 2027-01-01（HEAD 以 `git log -1` 为准；draw 快照 `a02ad21`；代码基线 `9f31c1a`）
> 对应 PLAN：`PLAN.md` §5/§6 M24　状态：**已验收/已提交**（docs-only；主提交 `4312b25`（5 files，approval `ap-mycdyx90-45f0f6`）；`evidence_run` E1–E3 全 exit 0；main 验收 2027-01-01T02:44:35.944Z（force，3 evidence）；Linus 🟢；详见 §收口记录）
> 流程（docs-only，已完成）：无 TDD lane；plan 直接 commit_request → broker-main 批准 → commit（不 push）→ main 验收 → 收口回填
> 程序阶段：P1　事实基准：2027-01-01 `release/v0.4.1` @ `a02ad21`（draw 快照；代码基线 `9f31c1a`；HEAD 以 `git log -1` 为准；crate 0.5.0 已发布，M1–M14/M16–M23 已验收/已提交，M15 planned-blocked）
> 决策依据：algo-main 抽检 broker_client（draw `20270101T023525Z-01decc`；HEAD `a02ad21` clean；branch `release/v0.4.1`）1 项低影响文档真源 FAIL（item 424，Proxy 转 broker-main）：
> - **FAIL（文档规则 1 / 索引真源一致）**：`README.md:3` `last_verified` 已为 `2027-01-01`（代码基线 `9f31c1a`；M1–M14/M16–M23 已验收/已提交，M15 planned-blocked），但 `docs/index.md:17` README 行 `last_verified` 列仍「2026-12-31（末更 2026-12-31；M20 核对并加 `last_verified`；M22 改 HEAD-agnostic）」（index 最后修改 `2b22345` 早 20 秒）。
> - **顺带**：`TODO-M23.md` §1 T1–T5 任务清单未勾选（`- [ ]`；验收标准已 `- [x]`），仅补齐勾选、不改语义。
> 执行者：`plan@broker_client`（docs-only；只改 PLAN/TODO/docs）
> 验收：broker-main（审批时核 diff）；不改 `src/**` / `tests/**` / `Cargo.toml` / `Cargo.lock` / 版本 / CHANGELOG / 冻结 `docs/milestones/**/handoff.md` / 手写 `docs/evidence/*.jsonl`；不跑 cargo；不部署、不 push；编辑只用 Edit/Write（根 `CLAUDE.md` §6.15）。

## 0. 背景与目标

M23 收口后 `README.md:3` 由 broker-main 更新为 `2027-01-01`（提交 `a02ad21`；早前收口回填 `2b22345` 早 20 秒），但 `docs/index.md:17` README 行仍停留在 2026-12-31，索引真源与 README 头部不一致。另 `TODO-M23.md` §1 任务清单 T1–T5 未勾选。

1. **索引同步（主修复）**：`docs/index.md:17` README 行 `last_verified` 改为 `2027-01-01（末更 2027-01-01；M23 收口 \`a02ad21\`；代码基线 \`9f31c1a\`；HEAD 以 \`git log -1\` 为准；M1–M14/M16–M23 已验收/已提交，M15 planned-blocked；M24 索引同步）`，与 `README.md:3` 口径一致（含日期 `2027-01-01` / 代码基线 `9f31c1a` / `HEAD 以 \`git log -1\` 为准`）。
2. **索引自洽**：`docs/index.md:3` 本轮更新说明改 M24；`:18` PLAN 行「M21–M23 新增」→「M21–M24 新增」；`:19`「M21–M23 更新」→「M21–M24 更新」；索引表补 `TODO-M24.md` 行（`todo_ready；docs-only`）。
3. **顺带勾选**：`TODO-M23.md` §1 T1–T5 由 `- [ ]` 改 `- [x]`（仅任务清单，不改语义；§收口记录加一行「M24 补齐」注记）。
4. **防漂移断言**：`evidence_run(M24)` 记录 `README.md:3` 与 `docs/index.md:17` 均含 `2027-01-01`、`9f31c1a`、`HEAD 以 \`git log -1\` 为准`、`M1–M14/M16–M23 已验收/已提交`；文档规则 1 仍为 HEAD-agnostic（不写死 canonical HEAD）；README 无写死 HEAD。

非目标（本 M 不做）：不改 README（已在 `a02ad21` 正确）；不改源码/测试/Cargo/版本/CHANGELOG/冻结 evidence/handoff；不更新「最新收口记录」（M24 尚未验收，待收口回填）；不跑 cargo；不部署/不 push。

### 0.1 影响文件

- **影响文件**:
  - `PLAN.md`
  - `TODO-M24.md`
  - `TODO-M23.md`
  - `docs/index.md`
  - `docs/evidence/M24.jsonl`

## 1. 任务（docs-only；直接 Edit/Write）

- [x] **T1 — `docs/index.md:17`** README 行 `last_verified` 改为与 `README.md:3` 一致的 `2027-01-01` 口径。
- [x] **T2 — `docs/index.md` 同步**：`:3` 本轮更新说明改 M24；`:18` `M21–M23 新增` → `M21–M24 新增`；`:19` `M21–M23 更新` → `M21–M24 更新`；索引表补 `TODO-M24.md` 行。
- [x] **T3 — `TODO-M23.md`**：§1 T1–T5 勾选 `- [x]`；§收口记录注明 M24 补齐（仅勾选、不改语义）。
- [x] **T4 — 新建 `TODO-M24.md` + `PLAN.md` M24 行/§6**（PLAN 头部状态注记加 M24 docs-only todo_ready）。
- [x] **T5 — 只读核对**：grep 文本断言（见 §2）；`git diff --check` exit 0；`git diff --stat` 仅本文件清单；Cargo 版本仍 0.5.0、未改 src/tests/Cargo。

## 验收标准

- [x] `docs/index.md:17` README 行 `last_verified` 为 `2027-01-01` 口径，含 `2027-01-01`、`9f31c1a`、`HEAD 以 \`git log -1\` 为准`、`M1–M14/M16–M23 已验收/已提交`，与 `README.md:3` 一致
- [x] `TODO-M23.md` §1 T1–T5 为 `- [x]`（验收标准保持 `- [x]`，语义不变）；§收口记录有 M24 补齐注记
- [x] `PLAN.md` 有 M24 行与 §6；`docs/index.md` 有 `TODO-M24.md` 行
- [x] 防漂移断言 exit 0（README/index 一致项 + 文档规则/README 无写死 HEAD）；`git diff --check` exit 0；`scope_check(repo=broker_client, milestone=M24)` PASS；仅 docs/PLAN/TODO 文件改动；未改 src/tests/Cargo/版本/冻结 evidence/handoff；未 push/部署
- [x] commit_request（milestone M24）→ broker-main 批准 → commit（不 push）→ 回执 commit sha 给 broker-main；main 验收后收口回填

## 2. 证据命令

```bash
sed -n '3p' README.md | grep -Fq '2027-01-01' && sed -n '3p' README.md | grep -Fq '9f31c1a' && sed -n '3p' README.md | grep -Fq 'HEAD 以 `git log -1` 为准' && sed -n '3p' README.md | grep -Fq 'M1–M14/M16–M23 已验收/已提交' && sed -n '17p' docs/index.md | grep -Fq '2027-01-01' && sed -n '17p' docs/index.md | grep -Fq '9f31c1a' && sed -n '17p' docs/index.md | grep -Fq 'HEAD 以 `git log -1` 为准' && sed -n '17p' docs/index.md | grep -Fq 'M1–M14/M16–M23 已验收/已提交' && sed -n '17p' docs/index.md | grep -Fq 'M23 收口 `a02ad21`' && ! sed -n '17p' docs/index.md | grep -Fq '2026-12-31' && grep -Fq '不写死 canonical HEAD' docs/index.md && ! grep -Fq 'canonical HEAD' README.md && grep -Fq 'HEAD 以 `git log -1` 为准' README.md && grep -Fq -- '- [x] **T5 —' TODO-M23.md && ! grep -Fq -- '- [ ] **T' TODO-M23.md && grep -Fq '| M24 |' PLAN.md && grep -Fq '### M24 ' PLAN.md && grep -Fq 'TODO-M24.md' docs/index.md && echo M24_ASSERTIONS_PASS
git diff --check
git status --short && git diff --stat && grep -n '^version' Cargo.toml
```

> 注（M25 起）：上面 E1 的断言口径（`M1–M14/M16–M23 已验收/已提交`、`M23 收口 \`a02ad21\``）为 M24 当时事实，**已被 M25 的「收口自检只读 grep 断言」规则口径取代**（`docs/index.md` 文档规则 6）：M25 起收口前断言 `README.md:3` 的 M 范围/计数/最新收口/待办状态与 `docs/index.md` README 行（`:17`）及 `mpt-workflow status` 实数一致，README 与 index README 行同批提交，同日 grep 断言 exit 0（模板见 `TODO-M25.md` §2）。`docs/evidence/M24.jsonl` 为 `evidence_run` 机器写入的冻结证据，不改写；本 M 历史断言不再复跑。

## 3. 兼容性与回滚

- 纯文档；不改变任何接口/行为；回滚 = revert 本 M 提交（含收口回填提交）。

## 验收记录

- 2027-01-01T02:44:35.944Z **通过** by main — head 4312b259 (dirty) (force)
  - 依据: git status --short && git diff --stat && grep -n '^version' Cargo.toml (exit 0)
  - 说明: docs-only M24（audit draw 20270101T023525Z-01decc FAIL，item 424）：主提交 4312b25985a56cfa077be8a6fe86f79c919f6e62（5 files：docs/index.md:17 README 行 last_verified 对齐 README.md:3（2027-01-01、M23 收口 a02ad21、代码基线 9f31c1a、HEAD 以 git log -1 为准）+ :3/:18/:19 同步 + TODO-M24 行；TODO-M23 §1 T1–T5 勾选；PLAN M24；evidence M24 E1–E3 exit0）；scope_check PASS；§6.15 合规；Linus 🟢 好品味；致命问题 无；改进方向：索引长期只引用 README 不复制日期另立小 M。 注意：最新证据之后工作区又发生了变化，建议重新跑 evidence_run。
  - force: true（跳过状态/证据检查；原因见说明）

## 收口记录（2027-01-01，plan@broker_client）

- **结论**：M24 已验收 / 已提交（docs-only；不部署、不 push、不接真钱）；仅 docs/PLAN/TODO/机器 evidence 改动；未改 `src/**`/`tests/**`/`Cargo.*`/版本/CHANGELOG/冻结 `docs/milestones/**/handoff.md`/手写 evidence；未跑 `cargo`。
- **提交**：`4312b25985a56cfa077be8a6fe86f79c919f6e62`（5 files：`PLAN.md` M24 行/§6、`TODO-M24.md`、`TODO-M23.md`、`docs/index.md`、`docs/evidence/M24.jsonl`；approval `ap-mycdyx90-45f0f6`）。收口回填为独立 docs commit（本文件 §1 勾选/状态行/§收口记录、PLAN M24 行/§6 状态与备注、docs/index 最新收口指针/证据日志 `M24.jsonl`）。
- **修复回执**：
  - **audit FAIL（文档规则 1 / 索引真源一致）**：`docs/index.md:17` README 行 `last_verified` 改为 `2027-01-01（末更 2027-01-01；M23 收口 \`a02ad21\`；代码基线 \`9f31c1a\`；HEAD 以 \`git log -1\` 为准；M1–M14/M16–M23 已验收/已提交，M15 planned-blocked；M24 索引同步）`，与 `README.md:3` 一致；`docs/index.md:3` 本轮更新说明改 M24、`:18` `M21–M24 新增`、`:19` `M21–M24 更新`、索引表补 `TODO-M24.md` 行；收口时 `:8`/`:26`/`:27` 首项补 M24，`:39` 证据日志补 `M24.jsonl`。
  - **顺带**：`TODO-M23.md` §1 T1–T5 由 `- [ ]` 勾选为 `- [x]`（仅任务清单、不改语义），§收口记录加「M24 补齐」注记。
- **证据**：`evidence_run(M24)` E1（防漂移 grep 断言）exit 0、E2（`git diff --check`）exit 0、E3（`git status --short && git diff --stat && grep -n '^version' Cargo.toml`）exit 0；收口复验 E4 grep 断言 exit 1（断言自身 `- [ ] **T` 模式命中本文件说明文字，非内容失败，如实留痕）、E5 修正断言 exit 0、E6 `git diff --check` exit 0、E7 status/diff stat/version exit 0（见 `docs/evidence/M24.jsonl`）。`scope_check(repo=broker_client, milestone=M24, as_role=plan)` PASS。
- **验收**：main@broker `milestone_claim`→`milestone_complete`→`milestone_accept(force=true)`（3 evidence；受验 SHA `4312b25985a56cfa077be8a6fe86f79c919f6e62`；2027-01-01T02:44:35.944Z）；Linus 视角：品味 🟢（最小改动对齐 + 断言防漂移）；致命问题 无；改进方向：长期索引行只引用 README 的 `last_verified` 不复制日期（改表结构另立小 M）；后续收口回填同时改两处并勾选任务清单。
- **回执**：已随收口 commit 报 broker-main（转 Proxy / algo-main audit draw `20270101T023525Z-01decc`）；不 push。
