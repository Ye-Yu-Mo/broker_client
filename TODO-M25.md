---
tdd: false
status: todo_ready
---

# TODO-M25: README/索引口径对齐 + 收口自检只读 grep 断言规则（audit draw `20270101T032526Z-649606`；docs-only）

> last_verified: 2027-01-01（HEAD 以 `git log -1` 为准；draw 快照 `4f4bf30`；代码基线 `9f31c1a`）
> 对应 PLAN：`PLAN.md` §5/§6 M25　状态：**todo_ready（docs-only，无 TDD lane；plan 直接 commit_request → broker-main 批准 → commit，不 push）**
> 流程（docs-only）：无 TDD lane；plan commit_request → broker-main 批准 → commit（不 push）→ main 验收 → 收口回填
> 程序阶段：P1　事实基准：2027-01-01 `release/v0.4.1` @ `4f4bf30`（draw 快照 clean；代码基线 `9f31c1a`；HEAD 以 `git log -1` 为准；crate 0.5.0 已发布，M1–M14/M16–M24 已验收/已提交（23/24；M22–M24 docs-only 收口，最新收口 M24 `4312b25`/`4f4bf30`），M15 planned-blocked，M25 docs-only 在途）
> 决策依据：audit draw `20270101T032526Z-649606`（HEAD `4f4bf30` clean；mpt 23/24 committed，仅 M15 planned；Proxy 转 broker-main）1 项低影响文档真源 FAIL（item 431，与 stock_broker_a_server f4dfeb 同款）：
> - **FAIL（文档真源 / 收口口径）**：`README.md:3` 原「M1–M14/M16–M23 已验收/已提交，M15 planned-blocked」未含 M24（`4312b25`/`4f4bf30` docs-only，已收口）、无最新收口 M24 表述；`docs/index.md:17` README 行仍以 M23 收口 `a02ad21` 为口径（与 `:8`/`:26`「最新收口 M24」矛盾）；缺「收口自检只读 grep 断言」规则（a_server M55 已加）；M24 的 E 断言口径钉在旧「M16–M23」。
> - **裁决（broker-main msg_fb314d14c8fc，选项 A）**：README.md:3 与 docs/index.md:17 的「M1–M14/M16–M24 已验收/已提交（23/24）」是 M1–M24 范围计数（23 accepted / 24 范围里程碑，M15 planned-blocked），与 mpt status 含在途 M25 的 `23/25` 是同一事实两种口径，不改为 23/25，勿回退 README.md:3；index:17 同口径写明范围计数并补「mpt status 含在途 M25 显示 23/25」；文档规则写明计数口径与断言数值关系；M24 E 断言口径同步；收口时 README:3/index:17 更新为 M1–M14/M16–M25 已验收/已提交（24/25，最新收口 M25 主提交 sha）且不再写「在途」。
> 执行者：`plan@broker_client`（docs-only；只改 PLAN/TODO/docs；README.md:3 由 broker-main Edit，随本 M 同批提交）
> 验收：broker-main（审批时核 diff）；不改 `src/**` / `tests/**` / `Cargo.toml` / `Cargo.lock` / 版本 / CHANGELOG / 冻结 `docs/milestones/**/handoff.md` / 手写 `docs/evidence/*.jsonl`；不跑 cargo；不部署、不 push；编辑只用 Edit/Write（根 `CLAUDE.md` §6.15）。

## 0. 背景与目标

M24 收口后 `README.md:3` 已由 broker-main Edit 为 M1–M14/M16–M24（23/24，最新收口 M24 `4312b25`/`4f4bf30`，M15 planned-blocked，M25 在途），但 `docs/index.md:17` README 行仍停留在 M23 收口 `a02ad21` 口径；且收口自检缺只读 grep 断言规则，M24 的 E 断言口径钉在旧 `M16–M23`。

1. **README 行对齐（主修复）**：`docs/index.md:17` README 行 `last_verified` 改为 `2027-01-01（末更 2027-01-01；M24 收口 \`4312b25\`/\`4f4bf30\`；代码基线 \`9f31c1a\`；HEAD 以 \`git log -1\` 为准；M1–M14/M16–M24 已验收/已提交（23/24；M22–M24 docs-only 收口，最新收口 M24；范围计数＝已验收/已提交 23 / M1–M24 范围 24，mpt status 含在途 M25 显示 23/25）；M15 planned-blocked；M25 索引同步）`，与 `README.md:3` 同口径；`README.md:3` 由 broker-main 用 Edit 改好，原样随本 M 提交（`WF_ALLOW_PATHS=README.md` + 理由）。
2. **收口自检只读 grep 断言规则**：`docs/index.md` 文档规则新增第 6 条（M25 起，防 README/索引漂移）：任何收口 `commit_request` 前须在 evidence 记录只读断言——`README.md:3` 的 M 范围/范围计数/最新收口/待办状态与 `docs/index.md` README 行一致；范围计数口径＝「已验收/已提交数 / 所写 M 范围总数」（不含在途 M，如 `23/24`），必等于 `mpt-workflow status` 的 accepted/committed 数；mpt 总分母 = accepted + 在途 + blocked（如 `23/25` = 23 accepted + M15 planned + M25 在途），断言同时核两者数值关系；README 与 index README 行同批（同 `commit_request` 或紧邻同批）提交；同日 grep 断言 exit 0。
3. **索引自洽**：`docs/index.md:3` 本轮更新说明改 M25；`:18` PLAN 行「M21–M24 新增」→「M21–M25 新增」；`:19`「M21–M24 更新」→「M21–M25 更新；M25 加收口自检 grep 断言规则」；在途区补 `TODO-M25.md` 行；证据范围补 `M25.jsonl`。
4. **旧断言口径注记**：`TODO-M24.md` §2 与 `PLAN.md` §6 M24 注明 M24 的 E1 断言口径（`M16–M23`/`M23 收口 a02ad21`）已被 M25 规则口径取代（`docs/evidence/M24.jsonl` 冻结不改写）。

非目标（本 M 不做）：不改 `src/**`/`tests/**`/Cargo/版本/CHANGELOG/冻结 evidence/handoff；不跑 cargo；不部署/不 push；不更新「最新收口记录」首项（M25 尚未验收，待收口回填；收口时 `README.md:3` 更新为 M1–M14/M16–M25 已验收/已提交（24/25；最新收口 M25（本 M 主提交 sha）；不再写「在途」）由 broker-main Edit，index README 行/最新收口 M25 同批提交）。

### 0.1 影响文件

- **影响文件**:
  - `PLAN.md`
  - `TODO-M25.md`
  - `TODO-M24.md`
  - `README.md`
  - `docs/index.md`
  - `docs/evidence/M25.jsonl`

## 1. 任务（docs-only；直接 Edit/Write）

- [ ] **T1 — `docs/index.md:17`** README 行 `last_verified` 同步 M24 收口口径（含范围计数 23/24 与「mpt status 含在途 M25 显示 23/25」注记，与 `README.md:3` 一致）。
- [ ] **T2 — `docs/index.md` 文档规则** 新增「收口自检只读 grep 断言（M25 起，防 README/索引漂移）」（含计数口径与数值关系）。
- [ ] **T3 — `docs/index.md` 自洽**：`:3` 本轮更新说明改 M25；`:18`/`:19` 扩至 M25；在途区补 `TODO-M25.md` 行；证据范围补 `M25.jsonl`。
- [ ] **T4 — 旧口径注记**：`TODO-M24.md` §2 与 `PLAN.md` §6 M24 注明 M24 E 断言口径已被 M25 取代（M24.jsonl 冻结不改）。
- [ ] **T5 — 新建 `TODO-M25.md` + `PLAN.md` M25 行/§6**（PLAN 头部 M 范围对齐 M16–M24（23/24），M25 在途）。
- [ ] **T6 — 只读核对**：按 §2 记录 grep 断言（README:3 vs docs/index:17/最新收口 vs `mpt-workflow status` 23/25 数值关系，README 与 index 同批）；`git diff --check` exit 0；`git diff --stat` 仅本文件清单；Cargo 版本仍 0.5.0、未改 src/tests/Cargo。

## 验收标准

- [ ] `docs/index.md:17` README 行 `last_verified` 为 `2027-01-01（末更 2027-01-01；M24 收口 \`4312b25\`/\`4f4bf30\`；代码基线 \`9f31c1a\`；HEAD 以 \`git log -1\` 为准；M1–M14/M16–M24 已验收/已提交（23/24；M22–M24 docs-only 收口，最新收口 M24；范围计数＝已验收/已提交 23 / M1–M24 范围 24，mpt status 含在途 M25 显示 23/25）；M15 planned-blocked；M25 索引同步）`，与 `README.md:3` 一致（README 原文不回退）
- [ ] `docs/index.md` 文档规则含「收口自检只读 grep 断言（M25 起，防 README/索引漂移）」：README:3 与 index README 行同口径；范围计数＝已验收/已提交数 / 范围总数，必等于 mpt accepted/committed；mpt 总分母 = accepted + 在途 + blocked，断言同时核数值关系；README 与 index README 行同批提交；同日 grep 断言 exit 0
- [ ] `docs/index.md` `:3`/`:18`/`:19`/在途区/证据范围已补 M25；`TODO-M24.md` §2 与 `PLAN.md` §6 M24 有旧断言口径被 M25 取代注记；`PLAN.md` 有 M25 行/§6；`docs/index.md` 有 `TODO-M25.md` 行
- [ ] 收口自检断言 exit 0（README:3 与 docs/index:17 的 M 范围/范围计数/最新收口/待办状态一致；mpt status `23/25` = 23 accepted + M15 planned + M25 在途；README 与 index 同批）；`git diff --check` exit 0；`scope_check(repo=broker_client, milestone=M25)` PASS；仅 docs/PLAN/TODO/README 改动；未改 src/tests/Cargo/版本/冻结 evidence/handoff；未 push/部署
- [ ] commit_request（milestone M25；README 附 `WF_ALLOW_PATHS=README.md` + 理由）→ broker-main 批准 → commit（不 push）→ 回执主提交 SHA 给 broker-main；main 验收后收口回填（README.md:3 改 M1–M14/M16–M25 已验收/已提交（24/25；最新收口 M25（本 M 主提交 sha）；不再写「在途」）+ index README 行/最新收口 M25 同批）

## 2. 证据命令

收口自检只读 grep 断言模板（每次收口按当日实数实例化；M25 主提交时 README.md:3 与 docs/index.md:17 范围计数 `23/24`（M1–M24 范围）、最新收口 M24，mpt status `23/25` = 23 accepted + M15 planned + M25 在途）：

```bash
# [1] README.md:3 与 docs/index.md:17 同口径（M 范围/范围计数/最新收口/待办状态）
sed -n '3p' README.md | grep -Fq 'M1–M14/M16–M24 已验收/已提交（23/24' && \
sed -n '3p' README.md | grep -Fq '最新收口 M24（`4312b25`/`4f4bf30`）' && \
sed -n '3p' README.md | grep -Fq 'M15 planned-blocked' && \
sed -n '3p' README.md | grep -Fq 'M25 docs-only 索引/断言对齐在途' && \
sed -n '17p' docs/index.md | grep -Fq 'M24 收口 `4312b25`/`4f4bf30`' && \
sed -n '17p' docs/index.md | grep -Fq 'M1–M14/M16–M24 已验收/已提交（23/24' && \
sed -n '17p' docs/index.md | grep -Fq 'mpt status 含在途 M25 显示 23/25' && \
sed -n '17p' docs/index.md | grep -Fq '最新收口 M24' && \
sed -n '17p' docs/index.md | grep -Fq 'M15 planned-blocked' && \
sed -n '17p' docs/index.md | grep -Fq 'M25 索引同步' && \
grep -Fq '收口自检只读 grep 断言（M25 起，防 README/索引漂移）' docs/index.md && \
grep -Fq '| M25 |' PLAN.md && grep -Fq '### M25 ' PLAN.md && \
grep -Fq 'TODO-M25.md' docs/index.md && grep -Fq 'M25.jsonl' docs/index.md && \
echo M25_ASSERTIONS_PASS
# [2] mpt-workflow status 数值关系：23/25 = 23 accepted + M15 planned + M25 在途（todo_ready）
out=$(mpt-workflow status 2>/dev/null) && \
printf '%s\n' "$out" | grep -Eq 'broker_client +23/25 M' && \
printf '%s\n' "$out" | grep -Fq 'M15  planned' && \
printf '%s\n' "$out" | grep -Eq 'M25 +todo_ready' && \
echo M25_STATUS_MATCH
git diff --check
git status --short && git diff --stat && grep -n '^version' Cargo.toml
```

## 3. 兼容性与回滚

- 纯文档；不改变任何接口/行为；回滚 = revert 本 M 提交（含收口回填提交）。

## 验收记录

（待 main 验收后由 mpt-workflow 追加）

## 收口记录

（待 M25 验收后由 plan@broker_client 回填）
