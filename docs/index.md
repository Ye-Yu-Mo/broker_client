# broker_client 文档真源索引

> last_verified: 2027-01-02（代码基线 `78d2a066`；HEAD 以 `git log -1` 为准；校验：`git log -1` + `PLAN.md` §5/§6 + `mpt-workflow status`；本轮 M27 文档真源修正与收口（audit draw `20270101T172524Z-e39457` FAIL-D1/FAIL-D2）：TODO-M15:11 矛盾修正、3 篇 docs 基线 142cc76 → 78d2a066、模板删「其后仅 docs-only」、规则 7 活动 TODO/docs 头只读断言、主提交 `83bc7417`（受验同 SHA，main 验收 2027-01-01T17:47:45.919Z）；M1–M27 已验收/已提交（27/27；M22–M26 docs-only 已收口，最新收口 M27（`83bc7417`，2027-01-02）；M15 已收口（`639dd669`，merge）；mpt status 27/27）；`docs/index.md:17` README 行与 `README.md:3` 逐字同口径（README 由 broker-main Edit）；文档规则含「收口自检只读 grep 断言」（M25 起）与「活动 TODO/docs 头只读断言」（M27 起））
> **真源分工**：`PLAN.md` 是里程碑状态真源（状态只由 mpt-workflow `milestone_*` 工具改，不手改状态行）；
> 本文件 `docs/index.md` 是文档索引真源（主题 → 权威文档 → `last_verified` → owner）。
> 事实优先级：**代码/git/线上实测 > 文档**。
> **历史归档口径**：`TODO-M1.md`..`TODO-M14.md`、`TODO-M16.md`..`TODO-M19.md` 已加 SUPERSEDED 横幅（保留原位、
> 不删历史内容，故不新建 `docs/archive/` 以免断链）；最新收口记录：`TODO-M27.md`（docs-only）/ `TODO-M26.md`（代码）/ `TODO-M25.md`（docs-only）/ `TODO-M24.md`（docs-only）/ `TODO-M23.md`（docs-only）/ `TODO-M22.md`（docs-only）/ `TODO-M21.md`（代码）；`TODO-M15.md` 已于 2027-01-01 收口（`639dd669`，非最新收口）；
> `TODO-M20.md` 及之前为历史归档；`TODO-M27.md` 已收口 accepted/committed（2027-01-02；主提交 `83bc7417`，受验同 SHA，main 验收 2027-01-01T17:47:45.919Z）、`TODO-M26.md` 已收口 accepted/committed（2027-01-01；lane `819c06be` → merge `78d2a066`）、`TODO-M15.md` 已收口 accepted/committed（2027-01-01；lane `6572b35` → merge `639dd669`，非最新），**非历史归档、不标 SUPERSEDED**；
> `docs/milestones/*/handoff.md` 为 TDD 冻结证据
> （**不改写**）；`docs/evidence/*.jsonl` 由 `evidence_run` 机器写入（不手改）；`docs/agent-questions.md` 属流程记录
> （只读，不作事实索引）。
> `last_verified` 列：`2027-01-01` 为本轮核对路径/主题；括号内为文档末次内容变更日（`git log`）。

| 主题 | 权威文档 | last_verified | owner |
|---|---|---|---|
| 仓库总览 / 职责 / 硬边界 / 特性 / 快速开始 | [`README.md`](../README.md) | 2027-01-02（代码基线 `78d2a066`；HEAD 以 `git log -1` 为准；校验：`git log -1` + `PLAN.md` 状态；0.5.0 已于 2026-12-31 发布，M1–M27 已验收/已提交（27/27；M22–M26 docs-only 已收口，最新收口 M27（`83bc7417`，2027-01-02）；M15 已收口（`639dd669`，merge）；mpt status 27/27）） | plan@broker_client（README 写入走 broker-main/main） |
| 里程碑状态（唯一真源） | [`PLAN.md`](../PLAN.md) | 2027-01-02（末更 2027-01-02；M27 收口；M26 收口；M15 收口；M21–M27 新增；M22 改 HEAD-agnostic） | plan@broker_client（状态只由 `milestone_*` 改） |
| 文档索引（唯一真源，本页） | [`docs/index.md`](index.md) | 2027-01-02（M27 文档真源修正与收口；M26 收口；M15 收口；M21–M26 更新；HEAD-agnostic；M25 加收口自检 grep 断言规则；M27 加活动 TODO/docs 头只读断言） | plan@broker_client |
| A 股客户端 API（HTTP/WS / typed 模型 / 写门 / reconcile） | [`a-client-api.md`](a-client-api.md) | 2027-01-02（末更 2027-01-02；M27 模板收敛（代码基线 `78d2a066`）；M26 收口核对（代码基线 `78d2a066`）；M15 收口（代码基线 `639dd669`）；M21；M22 改 HEAD-agnostic；M26 新增 Debug 脱敏/default_headers 优先级） | plan@broker_client |
| 台股客户端 API（HTTP/WS / readiness） | [`tw-client-api.md`](tw-client-api.md) | 2027-01-02（末更 2027-01-02；M27 模板收敛（代码基线 `78d2a066`）；M21；M22 改 HEAD-agnostic；M26 新增 Debug 脱敏/default_headers 优先级） | plan@broker_client |
| 非凸仿真盘客户端 API（`FtClient`，feature `client-ft`） | [`ft-client-api.md`](ft-client-api.md) | 2027-01-02（末更 2027-01-02；M27 模板收敛（代码基线 `78d2a066`）；M19；M22 改 HEAD-agnostic；M26 新增 Debug 脱敏/default_headers 优先级） | plan@broker_client |
| 非凸仿真盘端点契约（FT HTTP JSON v1） | [`ft-client-contract.md`](ft-client-contract.md) | 2027-01-02（末更 2027-01-02；M27 基线 142cc76 → 78d2a066 复核（142cc76..78d2a066 间 3 次代码合并：M21 `9f31c1a`、M15 `639dd66`、M26 `78d2a06`）+ 模板去「其后仅 docs-only」；M18；M22 改 HEAD-agnostic） | plan@broker_client |
| R12 跨服务 loopback 联调 runbook | [`r12-loopback.md`](r12-loopback.md) | 2027-01-02（末更 2027-01-02；M27 基线 142cc76 → 78d2a066 复核 + 模板去「其后仅 docs-only」；M22 改 HEAD-agnostic） | plan@broker_client |
| 0.5.0 发布 runbook / 发布结果（发布命令仅用户执行） | [`release-0.5.0.md`](release-0.5.0.md) | 2027-01-02（末更 2027-01-02；M27 基线 142cc76 → 78d2a066 + 模板去「其后仅 docs-only」；M19；M22 改 HEAD-agnostic） | plan@broker_client |
| 最新已验收里程碑记录（M27 docs-only / M26 代码 / M25 docs-only / M24 docs-only / M23 docs-only / M22 docs-only / M21 代码） | [`TODO-M27.md`](../TODO-M27.md)、[`TODO-M26.md`](../TODO-M26.md)、[`TODO-M25.md`](../TODO-M25.md)、[`TODO-M24.md`](../TODO-M24.md)、[`TODO-M23.md`](../TODO-M23.md)、[`TODO-M22.md`](../TODO-M22.md)、[`TODO-M21.md`](../TODO-M21.md) §验收记录 / §收口记录（另见已收口 [`TODO-M15.md`](../TODO-M15.md)；历史：[`TODO-M19.md`](../TODO-M19.md)、[`TODO-M20.md`](../TODO-M20.md)） | 2027-01-02 | plan@broker_client |
| 最新文档收口记录（M27 docs-only / M26 代码 / M25 docs-only / M24 docs-only / M23 docs-only / M22 docs-only；M21 代码） | [`TODO-M27.md`](../TODO-M27.md)、[`TODO-M26.md`](../TODO-M26.md)、[`TODO-M25.md`](../TODO-M25.md)、[`TODO-M24.md`](../TODO-M24.md)、[`TODO-M23.md`](../TODO-M23.md)、[`TODO-M22.md`](../TODO-M22.md)、[`TODO-M21.md`](../TODO-M21.md) §收口记录（另见已收口 [`TODO-M15.md`](../TODO-M15.md)；历史：[`TODO-M20.md`](../TODO-M20.md) 文档真源收口） | 2027-01-02 | plan@broker_client |
| 最新收口 TODO（M27：文档真源收口——TODO-M15:11 矛盾修正、3 篇 docs 基线 142cc76 → 78d2a066、模板去「其后仅 docs-only」、规则 7 活动 TODO/docs 头只读断言；audit draw `20270101T172524Z-e39457`；`accepted/committed`，docs-only） | [`TODO-M27.md`](../TODO-M27.md) | 2027-01-02（accepted/committed：主提交 `83bc7417`（16 files，approval `ap-mydaadhn-7f7dac`；README.md 为 broker-main Edit 同批）；受验 `83bc7417`；main 验收 2027-01-01T17:47:45.919Z；evidence E1–E8（E6 已弃用）；收口记录见 TODO-M27 §收口记录） | plan@broker_client |
| 收口 TODO（M26：代码审计 P2 修复——`ClientConfig` Debug 脱敏 BC-15 + `default_headers` 保留键优先级 BC-16，audit draw `20270101T073531Z-8607f7`；`accepted/committed`，TDD） | [`TODO-M26.md`](../TODO-M26.md) | 2027-01-01（accepted/committed：docs 立项 `b9be3799`（approval `ap-mycp1683-9e2400`）→ 受验 `b9be3799` → lane `819c06be`（approval `ap-myctswfi-101c7f`）→ merge `78d2a066`；TDD red E1 exit101 → green E4 exit0 → verify E6–E10 全 rc=0；E11 起收口断言） | plan@broker_client |
| 收口 TODO（M15：A 股驻留 mock scoped cancel/replace 客户端 API，a_server M20 对齐；`accepted/committed`，TDD；2027-01-01 收口，非最新） | [`TODO-M15.md`](../TODO-M15.md) | 2027-01-01（accepted/committed：docs 立项 `3981ab08` → lane `6572b35` → merge `639dd669`；approval `ap-mycpz6ya-ce589a`；受验 `3981ab08`；TDD red E1 → green E2–E13 → verify E14–E21 全 rc=0；E22 收口断言） | plan@broker_client |
| 收口 TODO（M21：第二波自查 P1 修复 BC-1/2/3/5/6/7；`accepted/committed`，TDD） | [`TODO-M21.md`](../TODO-M21.md) | 2027-01-01（accepted/committed：lane `6db2e19` → merge `9f31c1a`；approval `ap-mybwirhe-d9a871`） | plan@broker_client |
| 收口 TODO（M22：文档 `last_verified` 去 HEAD 写死，audit FAIL-1；docs-only，`accepted/committed`） | [`TODO-M22.md`](../TODO-M22.md) | 2027-01-01（accepted/committed：`1e43184` + README `fef31eb`；approval `ap-mybv51gl-faeb38`） | plan@broker_client |
| 收口 TODO（M23：收口状态行与文档索引口径对齐，audit FAIL-1/FAIL-2；docs-only，`accepted/committed`） | [`TODO-M23.md`](../TODO-M23.md) | 2027-01-01（accepted/committed：`e309415`（6 files，approval `ap-myc6vkbp-953dfb`）；main 验收 2026-12-31T23:23:06Z） | plan@broker_client |
| 收口 TODO（M24：docs 索引 README 行 `last_verified` 同步 + TODO-M23 §1 任务勾选补齐，audit FAIL；docs-only，`accepted/committed`） | [`TODO-M24.md`](../TODO-M24.md) | 2027-01-01（accepted/committed：`4312b25`（5 files，approval `ap-mycdyx90-45f0f6`）；main 验收 2027-01-01T02:44:35Z） | plan@broker_client |
| 收口 TODO（M25：README/索引口径对齐 + 收口自检只读 grep 断言规则，audit draw `20270101T032526Z-649606`；docs-only，`accepted/committed`） | [`TODO-M25.md`](../TODO-M25.md) | 2027-01-01（accepted/committed：`9336e1c`（6 files，approval `ap-mycfv02n-7901d6`）；main 验收 2027-01-01T03:35:22Z；收口 approval 见收口 commit） | plan@broker_client |
| A 股订单状态映射（M10 历史设计记录；`status_semantic` 已由 M14 typed 化） | [`m13-3-a-order-status-mapping.md`](m13-3-a-order-status-mapping.md) | 2027-01-02（**SUPERSEDED**；M27 头部基线复核为 `78d2a066`；当前接口以 `a-client-api.md` 为准） | plan@broker_client |
| 12-28 实盘准备关键路径 / ops-backlog（历史计划快照） | [`12-28-live-critical-path.md`](12-28-live-critical-path.md) | 2027-01-02（**SUPERSEDED**；M27 头部基线复核为 `78d2a066`；当前状态见 `PLAN.md` / `release-0.5.0.md`） | plan@broker_client |
| A 股客户端覆盖审计（2026-12-11 历史审计快照） | [`a-client-coverage-audit.md`](a-client-coverage-audit.md) | 2027-01-02（**SUPERSEDED**；M27 头部基线复核为 `78d2a066`；缺口已由 M3 等补齐） | plan@broker_client |
| broker-a 模拟盘 + 只读账户 scoping（2026-12-22 历史 scoping） | [`broker-a-mock-readonly-scoping.md`](broker-a-mock-readonly-scoping.md) | 2027-01-02（**SUPERSEDED**；M27 头部基线复核为 `78d2a066`；M8 已交付） | plan@broker_client |
| 2026-09 轮已交付归档（0.4.1 基线） | [`archive/m1-delivered-2026-09-mock-adaptation.md`](archive/m1-delivered-2026-09-mock-adaptation.md) | 2026-12-31（已归档；末更 2026-12-08） | plan@broker_client |
| TDD 冻结交接证据（只读，不改写） | [`milestones/M7/handoff.md`](milestones/M7/handoff.md)、[`M10`](milestones/M10/handoff.md)、[`M11`](milestones/M11/handoff.md)、[`M12`](milestones/M12/handoff.md)、[`M13`](milestones/M13/handoff.md)、[`M15`](milestones/M15/handoff.md)、[`M16`](milestones/M16/handoff.md)、[`M17`](milestones/M17/handoff.md)、[`M21`](milestones/M21/handoff.md)、[`M26`](milestones/M26/handoff.md) | 2027-01-01（M7–M17/M21/M15/M26 冻结；M15/M21/M26 handoff 为 TDD 冻结证据；均不改写） | test/todo lane（mpt-workflow 冻结） |
| 证据日志（机器写入，不手改） | `docs/evidence/M1.jsonl`..`M21.jsonl`（含 `M15.jsonl` E1–E25）+ [`M23.jsonl`](evidence/M23.jsonl) + [`M24.jsonl`](evidence/M24.jsonl) + [`M25.jsonl`](evidence/M25.jsonl) + [`M26.jsonl`](evidence/M26.jsonl)（E1–E10 实现/verify + 收口只读 E11 起）+ [`M27.jsonl`](evidence/M27.jsonl)（docs-only 只读证据 E1–E8 + 收口复验 E10–E15（E13 已修）；例：[`M15.jsonl`](evidence/M15.jsonl)、[`M25.jsonl`](evidence/M25.jsonl)、[`M26.jsonl`](evidence/M26.jsonl)） | 2027-01-02 | mpt-workflow `evidence_run` |
| 历史 TODO（SUPERSEDED，保留原位；M1–M14、M16–M19） | `TODO-M1.md`..`TODO-M14.md`、`TODO-M16.md`..`TODO-M19.md`（文首均有 SUPERSEDED 横幅） | 2026-12-31（M20 标注） | plan@broker_client |
| 流程问题记录（只读，不作事实索引） | [`agent-questions.md`](agent-questions.md) | 2026-12-31（已跟踪；只读） | 流程（mpt 问答板） |
| 版本变更记录（只读引用，不在本 M 修订范围） | [`CHANGELOG.md`](../CHANGELOG.md) | 2026-12-31（索引核对） | 发布记录 |

## 文档规则

1. **新/改权威文档必须在头部带 `last_verified`**：日期 + 校验方式（HEAD-agnostic 口径：写代码基线或「HEAD 以 `git log -1` 为准」，**不写死 canonical HEAD**；可用 `git log -1` + `PLAN.md` 状态核对）；
   不编造日期，按实际核实。
2. **只改真源、不新增平行文档**：主题内容更新到上表对应权威文档；过时/重复文档原位标 SUPERSEDED（保留历史/审计记录、
   不断链）或移入 `docs/archive/`，并在本表列明。
3. **冻结/机器文件**：`docs/milestones/**/handoff.md` 不改写；`docs/evidence/*.jsonl` 只由 `evidence_run` 写入；
   `docs/agent-questions.md` 只读、不作事实索引。
4. **状态与事实**：`PLAN.md` 里程碑状态只由 `milestone_*` 工具变化；文档与代码/git/线上实测冲突时，以事实为准并更新文档。
5. **未入库文档**：本轮 `git status` 干净，`docs/agent-questions.md` 已跟踪；无未入库 docs。
6. **收口自检只读 grep 断言（M25 起，防 README/索引漂移）**：任何收口 `commit_request` 前须在 evidence 记录只读断言——
   - `README.md:3` 的 M 范围/范围计数/最新收口/待办状态与 `docs/index.md` README 行（`:17`）一致；
   - 计数口径：README/索引写的是「已验收/已提交数 / 所写 M 范围总数」（**不含在途 M**，如 `M1–M14/M16–M24 已验收/已提交（23/24）`），必等于 `mpt-workflow status` 的 accepted/committed 数；`mpt-workflow status` 的总分母 = accepted + 在途（todo_ready/implementing 等）+ blocked（planned），断言同时核两者的数值关系（如 M25 在途时：README/index `23/24`（M1–M24 范围）↔ mpt `23/25` = 23 accepted + M15 planned + M25 在途）；
   - `README.md` 与 `docs/index.md` README 行同批（同 `commit_request` 或紧邻同批）提交；
   - 同日 grep 断言 exit 0（断言命令模板见 `TODO-M25.md` §2，每次收口按当日实数实例化；**M27 收口实例**：README/index:17 `M1–M27 已验收/已提交（27/27；最新收口 M27（83bc7417，2027-01-02）；mpt status 27/27）` ↔ mpt `broker_client 27/27 M 全部完成`，README:3 与 docs/index.md:17 逐字镜像 exit 0）。
7. **活动 TODO / docs 头只读断言（M27 起，防状态词漂移）**：活动（无 SUPERSEDED 横幅）且 `status: accepted|committed` 的 TODO 状态行（`> 对应 PLAN：… 状态：…`）与现行 docs 头部 `last_verified` **不得**出现 `待完成`、`todo_ready`、`planned`（在途 M 的 TODO 与历史 TODO/PLAN 历史行/冻结 evidence/handoff 不改写、不参与断言）；收口 `commit_request` 前须记录只读断言，evidence 须 exit 0（命令见下）：
   ```bash
   # 在 broker_client/ 运行（真实 rc；须 exit 0）
   grep -nE '^> last_verified:.*(待完成|todo_ready|planned)' README.md PLAN.md docs/*.md && exit 1
   for f in TODO-M*.md; do
     grep -q '^status: accepted' "$f" || continue
     grep -q 'SUPERSEDED' "$f" && continue
     sed -n '/^> 对应 PLAN：/p' "$f" | grep -qE '待完成|todo_ready|planned' && { echo "STALE_STATUS_LINE $f"; exit 1; }
   done
   echo ACTIVE_DOC_HEADERS_CLEAN
   ```
   - 另：`README.md:3` 与 `docs/index.md:17` 不得出现「其后仅 docs-only 提交」自指句式（代码基线变化即失实；只写「代码基线 `<sha>`；HEAD 以 `git log -1` 为准」），收口前断言：
     ```bash
     sed -n '3p' README.md | grep -Fq '其后仅 docs-only' && exit 1
     sed -n '17p' docs/index.md | grep -Fq '其后仅 docs-only' && exit 1
     echo NO_DOCS_ONLY_TEMPLATE
     ```
   - M27 收口复验：活动头断言 `ACTIVE_DOC_HEADERS_CLEAN`、`NO_DOCS_ONLY_TEMPLATE` 与 README:3↔docs/index.md:17 镜像均 exit 0（见 `docs/evidence/M27.jsonl` E10–E15；E13 exit2 尾部空行已修）。

## 已知历史遗留（不阻塞，不改写历史）

- `TODO-M19.md` frontmatter 的 `sha` 为验收时 canonical `38ee702`（M17 merge），M19 主提交为 `ec622fa`；历史记录保留原样。
