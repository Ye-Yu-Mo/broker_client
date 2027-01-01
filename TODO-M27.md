---
sha: 83bc7417a871e6a2acbc14e254768c8e373137bc
tdd: false
status: accepted
---

# TODO-M27: 文档真源收口 —— TODO-M15:11 矛盾修正 + 3 篇 docs 基线 142cc76 → 78d2a066 + 模板去「其后仅 docs-only」+ 活动 TODO/docs 头只读断言（audit draw `20270101T172524Z-e39457` FAIL-D1/FAIL-D2；docs-only）

> last_verified: 2027-01-02（HEAD 以 `git log -1` 为准；draw 快照 `054786d`；代码基线 `78d2a066`）
> 对应 PLAN：`PLAN.md` §5/§6 M27　状态：**已验收/已提交**（docs-only，无 TDD lane；主提交 `83bc7417`（16 files，approval `ap-mydaadhn-7f7dac`；README.md 为 broker-main Edit 同批）；受验 `83bc7417`；main 验收 2027-01-01T17:47:45.919Z；evidence E1–E8（E6 awk 字段写法错误已弃用）；Linus 🟢；详见 §收口记录）
> 流程（docs-only，已完成）：无 TDD lane；plan evidence_run → scope_check → commit_request → broker-main 批准 → commit（不 push）→ main 验收 → 收口回填 → broker-main 扫描并 push `release/v0.4.1`
> 程序阶段：P1　事实基准：2027-01-02 `release/v0.4.1` @ `83bc7417`（M27 主提交/受验；代码基线 `78d2a066`；HEAD 以 `git log -1` 为准；crate 0.5.0 已发布，M1–M27 已验收/已提交（27/27；M22–M26 docs-only 收口，最新收口 M27 `83bc7417`；M15 已收口 `639dd669`））
> 决策依据：algo-main 01:4x 定时审核 broker_client（Proxy item 565，draw `20270101T172524Z-e39457`，HEAD `054786d` clean，origin==HEAD；mpt 26/26 全部完成）FAIL×2（低·docs-only），其余 7 项 PASS 接受：
> - **FAIL-D1**：`TODO-M15.md:11` 写「M1–M26 已验收/已提交（26/26），M26 已验收/已提交（lane `819c06b`，merge/收口待完成）」自相矛盾（实际 M26 merge `78d2a066`、收口 `054786d`、PLAN M26 accepted/committed）；`docs/index.md:26/29` 仍列 TODO-M15 为最新收口之一。
> - **FAIL-D2**：`docs/ft-client-contract.md`、`docs/r12-loopback.md`、`docs/release-0.5.0.md` 均写基线 `142cc76`「其后仅 docs-only 提交」，但之后有 3 次代码合并（M21 `9f31c1a`、M15 `639dd66`、M26 `78d2a06`）。
> - **非致命（记 backlog，不在本 M 处理）**：校验缺口 / 重复模块 / CHANGELOG / 大文件 / Dec 27 陈旧目录。
> - **push 来源**：20:00 `release/v0.4.1` 更新为合法（proxy 已确认；本 M 不 push，push 由 broker-main 扫描后做）。
> - **事实复核（2027-01-02 只读）**：`git log --oneline --merges 142cc76..78d2a066` = `9f31c1a`（M21）、`639dd66`（M15）、`78d2a06`（M26）；`git log --oneline 78d2a066..054786d` = `054786d`（M26 收口 docs-only）。代码基线写 `78d2a066`；模板删「其后仅 docs-only 提交」自指句式，只留「代码基线 `<sha>`；HEAD 以 `git log -1` 为准」。
> 执行者：`plan@broker_client`（docs-only；只改 PLAN/TODO/docs；`README.md:3` 由 broker-main Edit，随本 M 同批提交）
> 验收：broker-main（审批时核 diff）；不改 `src/**` / `tests/**` / `Cargo.toml` / `Cargo.lock` / `rust-toolchain.toml` / `config/**` / 版本 / `CHANGELOG.md` / 冻结 `docs/milestones/**/handoff.md` / 手写 `docs/evidence/*.jsonl` / 历史 M 记录；不跑 cargo；不 ssh、不部署、不 push；编辑只用 Edit/Write（根 `CLAUDE.md` §6.15）。

## 0. 背景与目标

algo-main 定时审核在 `broker_client`（HEAD `054786d` clean；mpt 26/26）报 2 项低影响 docs-only FAIL：

1. **FAIL-D1（TODO-M15 自相矛盾 + index 最新收口口径）**：`TODO-M15.md:11` 同时写「M26 已验收/已提交（26/26）」与「M26 已验收/已提交（lane `819c06b`，merge/收口待完成）」；`docs/index.md` `:26`/`:29`（及 `:8`/`:27`）仍把 TODO-M15 列为「最新收口」之一，但最新收口是 M26（merge `78d2a066`、收口 `054786d`）。
2. **FAIL-D2（基线陈旧 + 自指句式）**：`docs/ft-client-contract.md:3`、`docs/r12-loopback.md:3`、`docs/release-0.5.0.md:3` 写「代码基线 `142cc76`（其后仅 docs-only 提交…）」，但 `142cc76..78d2a066` 间有 3 次代码合并（M21 `9f31c1a`、M15 `639dd66`、M26 `78d2a06`）→ 失实；且「其后仅 docs-only」句式在下一次代码合并即再次失实，应删去，只留「代码基线 `<sha>`；HEAD 以 `git log -1` 为准」。其它现行 docs 头部（`README.md:3`、`PLAN.md:3`、`docs/index.md:3/:17`、`docs/a-client-api.md`、`docs/tw-client-api.md`、`docs/ft-client-api.md`）仍有同一句式（基线已是 `78d2a066`），4 篇 SUPERSEDED 快照头部也仍是 `142cc76` 旧句式，一并收敛。
3. **防复发（规则 6/7）**：`docs/index.md` 文档规则 7 增加活动 TODO/docs 头只读断言——活动（无 SUPERSEDED 横幅）且 `status: accepted|committed` 的 TODO 状态行与现行 docs 头部 `last_verified` 不得出现 `待完成`/`todo_ready`/`planned`；`README.md:3`/`docs/index.md:17` 不得出现「其后仅 docs-only 提交」；附可直接执行的只读命令（exit 0）。
4. **非致命 backlog**：校验缺口 / 重复模块 / CHANGELOG / 大文件 / Dec 27 陈旧目录仅记录，不在本 M 处理（另立小 M）。

非目标（本 M 不做）：不改 `src/**`/`tests/**`/Cargo/版本/CHANGELOG；不跑 cargo；不 ssh/不部署/不 push（push 由 broker-main 扫描后做）；不改写历史 M 记录（`TODO-M22.md`、`PLAN.md` M22 历史行、冻结 handoff/evidence）；不重排或删除 TODO 历史链接（立项时 M27 尚未验收；收口回填见 §收口记录，2027-01-02 已完成）。

### 0.1 影响文件

- **影响文件**:
  - `PLAN.md`
  - `TODO-M15.md`
  - `TODO-M27.md`
  - `README.md`
  - `docs/index.md`
  - `docs/ft-client-contract.md`
  - `docs/r12-loopback.md`
  - `docs/release-0.5.0.md`
  - `docs/a-client-api.md`
  - `docs/tw-client-api.md`
  - `docs/ft-client-api.md`
  - `docs/a-client-coverage-audit.md`
  - `docs/broker-a-mock-readonly-scoping.md`
  - `docs/m13-3-a-order-status-mapping.md`
  - `docs/12-28-live-critical-path.md`
  - `docs/evidence/M27.jsonl`（`evidence_run` 机器写入）
- **测试命令**：无（docs-only；不跑 cargo）
- **只读检查命令**：见 §2（`git log` 只读复核 + 断言 + `git diff --check` + `git diff --stat` + `mpt-workflow status`）

## 1. 任务（docs-only；直接 Edit/Write）

- [x] **T1 — FAIL-D1 TODO-M15:11**：`TODO-M15.md:11` 事实基准改为「2027-01-01 canonical `639dd669`（`release/v0.4.1`；crate 0.5.0 已发布；M15 已收口：受验 `3981ab08` → lane `6572b35` → merge `639dd669`；最新 M26 已收口 `78d2a066`/`054786d`（M1–M26 已验收/已提交，26/26）；a_server M20 已收口 `48ff7ff`；HEAD 以 `git log -1` 为准）」，删除「M26 已验收/已提交（lane `819c06b`，merge/收口待完成）」矛盾句。
- [x] **T2 — FAIL-D1 docs/index 最新收口口径**：`:8` 最新收口记录去掉 `TODO-M15.md`（改「`TODO-M15.md` 已于 2027-01-01 收口（`639dd669`，非最新收口）」）；`:26`/`:27` 列表去掉「M15 代码」（移入「另见已收口」）；`:29` 改「收口 TODO（M15：…；2027-01-01 收口，非最新）」；`:30–:34` 的「最新收口 TODO」改「收口 TODO」（仅 `:28` M26 保留「最新收口 TODO」）；`:9` 注明 M15 非最新。
- [x] **T3 — FAIL-D2 3 篇 docs 基线 + 模板**：`docs/ft-client-contract.md`、`docs/r12-loopback.md`、`docs/release-0.5.0.md` 头部 `last_verified` 改 `2027-01-02（代码基线 \`78d2a066\`；HEAD 以 \`git log -1\` 为准；校验：\`git log -1\` + \`PLAN.md\` 状态；M27 复核：142cc76..78d2a066 间 3 次代码合并（M21 \`9f31c1a\`、M15 \`639dd66\`、M26 \`78d2a06\`），基线由 \`142cc76\` 更新为 \`78d2a066\`；M20 原核对）`；删「其后仅 docs-only 提交」句式。
- [x] **T4 — 其它现行 docs + 快照头部收敛**：`docs/a-client-api.md`、`docs/tw-client-api.md`、`docs/ft-client-api.md`、`PLAN.md:3`、`docs/index.md:3/:17` 头部去「（M26 merge；其后仅 docs-only 提交，…）」，改「代码基线 `78d2a066`；HEAD 以 `git log -1` 为准」；4 篇 SUPERSEDED 快照（`a-client-coverage-audit.md`、`broker-a-mock-readonly-scoping.md`、`m13-3-a-order-status-mapping.md`、`12-28-live-critical-path.md`）头部 `last_verified` 改 `2027-01-02（代码基线 \`78d2a066\`；HEAD 以 \`git log -1\` 为准；…；M27 复核基线；历史…，未改写原文）`（仅头部元数据，原文不改）；`docs/index.md` `:23–25`、`:18–:22`、`:35–:38`、`:41`、当前 TODO 区补 `TODO-M27.md` 行并同步。
- [x] **T5 — 规则 7 + README 镜像**：`docs/index.md` 文档规则 7「活动 TODO / docs 头只读断言（M27 起）」写入并附可执行命令；`docs/index.md:17` README 行与 `README.md:3` 新口径逐字一致（`2027-01-02（代码基线 \`78d2a066\`；HEAD 以 \`git log -1\` 为准；校验：\`git log -1\` + \`PLAN.md\` 状态；0.5.0 已于 2026-12-31 发布，M1–M26 已验收/已提交（26/26；M22–M25 docs-only 已收口，最新收口 M26（\`78d2a066\`，merge）；M15 已收口（\`639dd669\`，merge）；mpt status 含在途 M27 显示 26/27））`）；`README.md:3` 由 broker-main Edit（plan ACL 外），随本 M 同批提交。
- [x] **T6 — 只读核对**：按 §2 记录 `evidence_run(M27)`（`git log` 只读复核 3 次代码合并、活动 TODO/docs 头断言、`README.md:3`↔`docs/index.md:17` 镜像、无「其后仅 docs-only」、`mpt-workflow status` 实数 26/27、`git diff --check` exit 0、`git diff --stat` 仅本 M 文件、链接/文档存在检查）；`scope_check` PASS；Cargo 版本仍 0.5.0、未改 src/tests/Cargo；`commit_request` → broker-main 批准 → `commit`（不 push）→ 回主提交 SHA/clean。

## 验收标准

- [x] **M27-A1（FAIL-D1）**：`TODO-M15.md:11` 不再含「merge/收口待完成」，写清 M15 已收口（`639dd669`）与最新 M26 已收口（`78d2a066`/`054786d`）；`docs/index.md` `:8`/`:26`/`:27`/`:29` 不再把 TODO-M15 列为最新收口（M26 为最新）。
- [x] **M27-A2（FAIL-D2）**：`docs/ft-client-contract.md`、`docs/r12-loopback.md`、`docs/release-0.5.0.md` 头部代码基线为 `78d2a066`、日期 `2027-01-02`，不再出现 `142cc76` 基线或「其后仅 docs-only」；`docs/index.md:23–25` 同步。
- [x] **M27-A3（现行 docs 头部一致）**：`README.md:3`、`PLAN.md:3`、`docs/index.md:3/:17`、`docs/a-client-api.md`、`docs/tw-client-api.md`、`docs/ft-client-api.md` 与 4 篇 SUPERSEDED 快照头部均为「代码基线 `78d2a066`；HEAD 以 `git log -1` 为准」口径，无「其后仅 docs-only」句式（`TODO-M22.md`/`PLAN.md` M22 历史行不改）。
- [x] **M27-A4（规则 7 断言）**：`docs/index.md` 文档规则 7 存在且 §2 的可执行断言 exit 0（活动已收口 TODO 状态行与现行 docs `last_verified` 无 `待完成`/`todo_ready`/`planned`；`README.md:3`/`docs/index.md:17` 无「其后仅 docs-only」）。
- [x] **M27-A5（流程/边界）**：`PLAN.md` 有 M27 行/§6；`docs/index.md` 有 `TODO-M27.md` 行；`evidence_run(M27)` 记录 §2 全命令真实 rc；`scope_check(repo=broker_client, milestone=M27)` PASS；`git diff --stat` 仅本 M 影响文件；未改 `src/**`/`tests/**`/`Cargo.*`/版本/`CHANGELOG.md`/冻结 evidence/handoff/历史 M 记录；未跑 cargo、未 ssh、未部署、未 push。
- [x] **M27-A6（提交/收口）**：`commit_request`（milestone M27；含 `README.md` 时附 `WF_ALLOW_PATHS=README.md` + 理由「README 在 plan ACL 外，由 broker-main Edit 按 M25 规则」）→ broker-main 批准 → `commit`（不 push）→ 回主提交 SHA/clean 给 broker-main；main accept → 收口 docs（规则 6 口径更新 `README.md:3`/`docs/index.md:17` 为 `M1–M27 已验收/已提交（27/27；最新收口 M27（主提交 sha）；mpt status 27/27）`、`docs/index.md` 最新收口/当前 TODO 行、`TODO-M27.md` 状态与 §收口记录）→ broker-main 扫描并 push `release/v0.4.1`。

## 2. 证据命令（`evidence_run(M27)`；只读，真实 rc）

```bash
# E1 只读复核：142cc76..78d2a066 间 3 次代码合并（M21 9f31c1a、M15 639dd66、M26 78d2a06）；78d2a066..054786d 仅 docs-only 收口
git log --oneline --merges 142cc76..78d2a066
git log --oneline 78d2a066..054786d

# E2 活动 TODO/docs 头只读断言（规则 7；须 exit 0）
grep -nE '^> last_verified:.*(待完成|todo_ready|planned)' README.md PLAN.md docs/*.md && exit 1
for f in TODO-M*.md; do
  grep -q '^status: accepted' "$f" || continue
  grep -q 'SUPERSEDED' "$f" && continue
  sed -n '/^> 对应 PLAN：/p' "$f" | grep -qE '待完成|todo_ready|planned' && { echo "STALE_STATUS_LINE $f"; exit 1; }
done
! sed -n '3p' README.md | grep -Fq '其后仅 docs-only' && ! sed -n '17p' docs/index.md | grep -Fq '其后仅 docs-only' && echo ACTIVE_DOC_HEADERS_CLEAN

# E3 模板/基线收敛断言（3 篇 docs + 现行 docs）
for f in docs/ft-client-contract.md docs/r12-loopback.md docs/release-0.5.0.md docs/a-client-api.md docs/tw-client-api.md docs/ft-client-api.md; do
  sed -n '3p' "$f" | grep -Fq '代码基线 `78d2a066`' || { echo "BAD_BASELINE $f"; exit 1; }
  sed -n '3p' "$f" | grep -Fq '其后仅 docs-only' && { echo "STALE_PHRASE $f"; exit 1; }
done
grep -Fq '代码基线 `78d2a066`' PLAN.md && ! sed -n '3p' PLAN.md | grep -Fq '其后仅 docs-only' && \
grep -Fq 'M15 已收口：受验 `3981ab08` → lane `6572b35` → merge `639dd669`；最新 M26 已收口 `78d2a066`/`054786d`' TODO-M15.md && \
! grep -Fq 'merge/收口待完成' TODO-M15.md && \
grep -Fq '活动 TODO / docs 头只读断言（M27 起' docs/index.md && \
! grep -nE '^\| 最新(已验收里程碑记录|文档收口记录).*M15 代码' docs/index.md && \
! grep -nE '^\| 最新收口 TODO（M15' docs/index.md && \
echo BASELINE_AND_TEMPLATE_PASS

# E4 README.md:3 ↔ docs/index.md:17 逐字镜像（broker-main Edit README 后执行）
[ "$(sed -n '3p' README.md | sed 's/^> last_verified: //')" = "$(sed -n '17p' docs/index.md | cut -d'|' -f4 | sed 's/^ //; s/ $//')" ] && echo README_INDEX_MIRROR_PASS

# E5 mpt 实数：M27 在途，M1–M26 accepted/committed（26/27）
mpt-workflow status 2>/dev/null | grep -E 'broker_client|M27'

# E6 diff 健康与范围
git diff --check
git status --short
git diff --stat
grep -n '^version' Cargo.toml
```

（E4 若 README 尚未由 broker-main Edit，则记录失败为已知协同点并在 commit_request 附 exact README:3 替换行，待 broker-main Edit 后复跑。）

## 3. 兼容性与回滚

- 纯文档；不改变任何接口/行为；回滚 = revert 本 M 提交（含收口回填提交）。

## 4. 非致命 backlog（不在本 M 处理，记 PLAN/TODO 待后续小 M）

- 校验缺口 / 重复模块 / CHANGELOG / 大文件 / Dec 27 陈旧目录：按 audit 建议记 backlog，另立小 M 逐项评估；本 M 只修 FAIL-D1/FAIL-D2 并加规则 7 防复发。

## 验收记录

- 2027-01-01T17:47:45.919Z **通过** by main — head 83bc7417 (dirty)
  - 依据: git diff --check && git status --short && git diff --stat && grep -n '^version' Cargo.toml && git diff -- src tests Cargo.toml Cargo.lock CHANGELOG.md | wc -l && echo FINAL_DIFF_OK (exit 0)
  - 说明: broker-main 验收 M27（docs-only；algo-main 定时审核 draw 20270101T172524Z-e39457 FAIL-D1/FAIL-D2 / Proxy item 565）：主提交 83bc7417（16 files：TODO-M15:11 矛盾修正、docs/ft-client-contract.md+r12-loopback.md+release-0.5.0.md 基线 142cc76→78d2a066、docs/index:17–29 同步与规则 7 活动 TODO/docs 头只读断言、模板去「其后仅 docs-only」、4 篇快照头部同步、README 为 broker-main Edit 同批、PLAN/TODO-M27/evidence M27；无 src/tests/Cargo/CHANGELOG diff；E1–E5/E7–E9 exit0）。 注意：最新证据之后工作区又发生了变化，建议重新跑 evidence_run。

## 收口记录（2027-01-02，plan@broker_client）

- **结论**：M27 已验收 / 已提交（docs-only；不部署、不 push、不接真钱）；仅 docs/PLAN/TODO/README 改动；未改 `src/**`/`tests/**`/`Cargo.*`/版本/`CHANGELOG.md`/冻结 `docs/milestones/**/handoff.md`/手写 evidence；未跑 `cargo`。
- **提交**：主提交 `83bc7417a871e6a2acbc14e254768c8e373137bc`（16 files，+208/-38；approval `ap-mydaadhn-7f7dac`；README.md 为 broker-main Edit 原文，`WF_ALLOW_PATHS=README.md` + 理由「README 在 plan ACL 外，由 broker-main Edit 按 M25 规则」）；未 push。收口回填为独立 docs commit（本文件状态行/§1 T1–T6 勾选/§收口记录 + 验收记录保留、PLAN 头部/M27 行/§6 状态与收口记录、docs/index `:3`/`:8`/`:9`/`:17`/`:18`/`:19`/`:26`/`:27`/`:28`/`:29`/`:42` 与规则 6/7 口径、`docs/evidence/M27.jsonl` E10 起收口复验机器追加（E13 尾部空行已修）；README.md:3 由 broker-main Edit 同批纳入 27/27 口径）。
- **修复回执**：
  - **audit FAIL-D1（TODO-M15:11 自相矛盾 + index 最新收口口径）**：`TODO-M15.md:11` 改「M15 已收口：受验 `3981ab08` → lane `6572b35` → merge `639dd669`；最新 M26 已收口 `78d2a066`/`054786d`（M1–M26 已验收/已提交，26/26）」（删「lane `819c06b`，merge/收口待完成」）；`docs/index.md` `:8`/`:26`/`:27`/`:29` 不再把 TODO-M15 列为最新收口（改「已收口/非最新」，M21–M25 行去重复「最新」前缀，仅最新 M26/M27 行按事实标注）。
  - **audit FAIL-D2（3 篇 docs 基线陈旧 + 自指句式）**：只读复核 `git log --merges 142cc76..78d2a066` = `9f31c1a`（M21）、`639dd66`（M15）、`78d2a06`（M26）；`docs/ft-client-contract.md`、`docs/r12-loopback.md`、`docs/release-0.5.0.md` 头部 `last_verified` 基线 `142cc76` → `78d2a066`（日期 2027-01-02）；模板删「其后仅 docs-only 提交」自指句式，只留「代码基线 `78d2a066`；HEAD 以 `git log -1` 为准」；现行 docs（README/PLAN/index/a/tw/ft/ft-client-api）与 4 篇 SUPERSEDED 快照头部统一（快照仅头部元数据、原文不改）；`docs/index.md:23–25` 及 `:18–:22`/`:35–:38`/`:41` 同步。
  - **规则 6/7 口径**：`docs/index.md` 新增文档规则 7「活动 TODO / docs 头只读断言（M27 起）」（活动 `status: accepted|committed` TODO 状态行与现行 docs `last_verified` 不得出现 `待完成`/`todo_ready`/`planned`；`README.md:3`/`docs/index.md:17` 不得出现「其后仅 docs-only」；附可执行命令）；规则 6 口径保持（README/index:17 M 范围 `M1–M27 已验收/已提交（27/27）`、最新收口 M27 `83bc7417`、mpt status 27/27；README 与 index 同批提交）。
  - **非致命 backlog（不本 M 做）**：校验缺口 / 重复模块 / CHANGELOG / 大文件 / Dec 27 陈旧目录（见 §4，另立小 M）。
- **证据**：`evidence_run(M27)` E1–E8 为主提交前/收口前只读证据（E1 git 合并复核 exit0；E2 基线/模板/规则 7 断言 exit0；E3 mpt 26/27 exit0；E4/E7 diff-check/stat/version 0.5.0 与 src/tests/Cargo/CHANGELOG 零 diff exit0；E5 活动头断言 exit0；E6 exit1 为 awk 字段写法错误已弃用；E8 README:3↔docs/index.md:17 镜像 exit0）；收口复验 E10–E15（E10 活动头断言 ACTIVE_DOC_HEADERS_CLEAN、E11 README↔index 镜像 README_INDEX_MIRROR_PASS、E12 mpt 27/27 M27_CLOSEOUT_STATUS_MATCH、E13 exit2 为 TODO-M27 尾部多空行已修、E14 收口文档断言 M27_CLOSURE_DOCS_PASS、E15 最终 diff-check/stat/version FINAL_CLOSURE_DIFF_OK）见 `docs/evidence/M27.jsonl`。`scope_check(repo=broker_client, milestone=M27)` PASS。
- **验收**：main@broker `milestone_claim`→`milestone_complete`→`milestone_accept`（受验 SHA `83bc7417a871e6a2acbc14e254768c8e373137bc`；2027-01-01T17:47:45.919Z；见 §验收记录）；收口后 mpt 27/27 全部完成。Linus 视角：品味 🟢（删掉会随下一次代码合并失真的自指句式，只留可用 `git log -1` 核对的基线 SHA；一条只读断言钉死活动文档头状态词）；致命问题 无；改进方向：非致命项另立小 M，长期索引行可只引用 README 的 `last_verified` 不复制日期。
- **回执**：已随收口 commit 报 broker-main（转 audit-main 复核 resolve draw `20270101T172524Z-e39457` / Proxy item 565）；本 M 不 push，收口后由 broker-main 扫描并 push `release/v0.4.1`。
