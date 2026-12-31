---
sha: 38ee702db4533f55aefcdfeeedc3b792521eedf4
tdd: false
status: accepted
---

# TODO-M19: 0.5.0 发布后回填（docs-only）

> **SUPERSEDED（历史归档，2026-12-31 M20 标注）**：本里程碑已验收/已提交（主提交 `ec622fa`；docs-only）；本文件仅作历史记录（内容不删改），现行里程碑进展见 [PLAN.md](PLAN.md) 与 [docs/index.md](docs/index.md)。

> 对应 PLAN：`PLAN.md` §5/§6 M19　状态：**todo_ready（docs-only；`tdd: false`）**
> 程序阶段：P1　事实基线：2026-12-31 canonical `38ee702d`（M16/M17 已合并；0.5.0 已发布）
> 决策依据：Proxy 2026-12-31 17:50 CST 复核 `broker_client 0.5.0` 已发布并派发本 docs 回填
> （`docs/release-0.5.0.md` §5 第 8 步）；tag/push/`cargo publish` 由用户本人执行（agent 不执行）。
> 执行者：`todo@broker_client`（`worktree=current` 共享工作区）
> 验收：`plan@broker_client`
> 边界：**docs-only**；不改 `src/`/`tests/`/`Cargo.toml`/`Cargo.lock`/`CHANGELOG.md`/版本/依赖；
> 不 tag/push/publish/部署；不改他仓；不网络/不真钱；源码/配置/文档编辑只用 Edit/apply_patch（根 `CLAUDE.md` §6.15）。

## 0. 发布事实（2026-12-31 只读复核；写入文档只用本节事实）

- **crates.io**：`broker_client` `0.5.0`，`created_at = 2026-12-31T09:07:35.577735Z`（文档可写 `2026-12-31T09:07:35Z`），
  `yanked = false`，checksum `b068197d9c035f0560bad569c40e97db574a2f045cf9b10db57b994937b28042`。
- **tag**：`v0.5.0` → annotated tag object `a550b949cda8d9d861c32157e4595161b34c3682`；
  `v0.5.0^{}` = `38ee702db4533f55aefcdfeeedc3b792521eedf4` = canonical HEAD（M17 merge `38ee702`）。
- **复核来源**：proxy 17:50 CST 复核；本仓 2026-12-31 只读复核一致（crates.io API `/api/v1/crates/broker_client/0.5.0`、
  `git ls-remote --tags`）。
- 不写未验证事实；不写凭证/账号；不回改已发布包内容。

### 0.1 影响文件

- **影响文件**:
  - `docs/release-0.5.0.md`
  - `README.md`
  - `docs/ft-client-api.md`
  - `docs/a-client-api.md`
- **测试命令**：`git diff --stat HEAD`
- **回归命令**：`git diff --stat HEAD`

## 1. 任务

- [ ] **T1 — `docs/release-0.5.0.md` 追加「发布结果」小节**（放在 §5 第 8 步之后、§6 之前，或文末 §8 前，标题如
  `### 发布结果（2026-12-31）`）：
  - 发布日期/时间：2026-12-31；crates.io created `2026-12-31T09:07:35Z`（`2026-12-31T09:07:35.577735Z`）；`yanked=false`；
  - crates.io checksum：`b068197d9c035f0560bad569c40e97db574a2f045cf9b10db57b994937b28042`；
  - tag SHA：`v0.5.0` annotated tag `a550b949cda8d9d861c32157e4595161b34c3682` → `v0.5.0^{}` =
    `38ee702db4533f55aefcdfeeedc3b792521eedf4`（= 被合并的 canonical HEAD）；
  - 复核来源（proxy 17:50 CST + 本仓只读 curl crates.io API / `git ls-remote --tags`）；
  - **不改** §5 第 1–7 步历史 checklist 文本（「用户本人执行」表述保留，作为历史记录）；
  - 不改 `CHANGELOG.md`、不改包内容/版本。
- [ ] **T2 — `README.md` 状态改为已发布**：
  - FtClient 段落（约 L50）：「`broker_client` 0.5.0 发布已获用户批准（item 121），tag/push/`cargo publish` 由用户本人执行（尚未执行），内容含 M5–M14」→ 改为已发布事实（2026-12-31；crates.io 0.5.0 / tag `v0.5.0` → `38ee702`；内容含 M5–M14），其余 loopback/部署事实不变；
  - 文末段落（约 L267）：「`broker_client` 0.5.0 发布已获用户批准（item 121），tag/push/`cargo publish` 由用户本人执行（尚未执行）；内容含 M5–M14…」→ 改为已发布事实（同 T1 事实 + 指向 `docs/release-0.5.0.md` 的「发布结果」）；
  - 小节标题「### 仅 mock 写门、幂等查询与只读账户视图（M8，未发布）」→ 去掉「未发布」（如改为「（M8，随 0.5.0 发布）」）；
  - 不改代码示例、不写未验证事实。
- [ ] **T3 — `docs/ft-client-api.md` 与 `docs/a-client-api.md` 状态改为已发布**：
  - `docs/ft-client-api.md` L4：「客户端 0.5.0 发布已获用户批准（item 121），tag/push/`cargo publish` 由用户本人执行（尚未打 tag 或发布）。」→ 改为「客户端 0.5.0 已于 2026-12-31 发布（crates.io 0.5.0，tag `v0.5.0` → `38ee702`）。」；前半句部署事实不动；
  - `docs/ft-client-api.md` L69（引用块）：「> `broker_client` 0.5.0 发布已获用户批准（item 121），tag/push/`cargo publish` 由用户本人执行（尚未执行）；」→ 改为已发布事实（同 T1）；
  - `docs/a-client-api.md` L401–402：「（M8 新增，随 `broker_client` 0.5.0 首次发布；用户 item 121 已批准 0.5.0 发布，tag/push/`cargo publish` 由用户本人执行，尚未打 tag 或发布）。」→ 改为「（M8 新增，随 `broker_client` 0.5.0 首次发布；0.5.0 已于 2026-12-31 发布，crates.io 0.5.0 / tag `v0.5.0` → `38ee702`）。」；
  - 其它版本的「尚未…」表述评查后如有遗漏同口径处理；不改无关内容。

**不做什么**：
- 不改 `src/`、`tests/`、`Cargo.toml`、`Cargo.lock`、`CHANGELOG.md`、版本、依赖、features、`.mcp.json`、`.claude/`；
- 不执行 `git tag`/`git push`/`cargo publish`/`cargo yank`/部署/重启/回滚；不改他仓；
- 不手改 `PLAN.md`/`TODO-*.md` 状态（由 plan/工具维护）。

## 验收标准

- [x] `docs/release-0.5.0.md` 含「发布结果」小节（日期/时间、checksum、tag SHA 与 §0 一致，含 annotated tag `a550b949`）；§5 第 1–7 步历史 checklist 未改；无未验证事实
- [x] `README.md`、`docs/ft-client-api.md`、`docs/a-client-api.md` 无「0.5.0 … 尚未执行 / 尚未打 tag 或发布 /（M8，未发布）」旧状态；统一为「0.5.0 已发布（2026-12-31，crates.io 0.5.0 / tag `v0.5.0` → `38ee702`）」
- [x] `git diff --stat` 仅 §0.1 影响文件 + `PLAN.md`/`TODO-M19.md`/`docs/evidence/M19.jsonl`；未改 `src/`/`tests/`/`Cargo.toml`/`Cargo.lock`/`CHANGELOG.md`/版本；未 tag/push/publish/部署
- [x] `scope_check(M19)` PASS；`evidence_run(M19)` 记录真实命令与退出码（最新证据 exit 0）
- [x] 编辑只用 Edit/apply_patch（§6.15）；未用 sed/heredoc/重定向写文档

## 4. 证据命令（`evidence_run(M19)`）

```bash
git diff --stat HEAD
grep -n "发布结果" docs/release-0.5.0.md
grep -n -E "0\.5\.0 (已发布|已于 2026-12-31 发布)|已于 2026-12-31 发布" README.md docs/ft-client-api.md docs/a-client-api.md
git diff --name-only HEAD
```

## 5. 兼容性与回滚

- 兼容：纯文档；无代码/依赖/行为变化。
- 回滚：revert 本 M 提交；不回改已发布包（不重发 0.5.0）。

## 6. 交付

- 流程：plan 写 PLAN/TODO-M19 → `todo@broker_client`（`worktree=current`）只改 §0.1 文档 + 记录证据 →
  `milestone_complete` → plan 验收 → plan `commit_request`（files 限 docs + PLAN/TODO-M19/evidence）→ proxy/main 批准 →
  commit（**不 push/tag/publish**）→ 回报 proxy + main。

## 验收记录

- 2026-12-31T09:18:35.357Z **通过** by plan — head 38ee702d (dirty)
  - 依据: git diff --name-only HEAD (exit 0)
  - 说明: plan accept M19（docs-only）：核对 4 个目标文档改动与只读复核事实一致（crates.io 0.5.0 created 2026-12-31T09:07:35Z、yanked=false、checksum b068197d…b28042；v0.5.0 annotated tag a550b949 → 38ee702d…）；旧状态「尚未执行/尚未打 tag 或发布/（M8，未发布）」已清除；release-0.5.0.md 追加「发布结果（2026-12-31）」并同口径更新顶部状态行；§5 第 1–7 步历史 checklist 未改；仅 4 文档 + PLAN/TODO-M19/evidence；未改 src/tests/Cargo/CHANGELOG/版本；未 tag/push/publish/部署；evidence E1–E4 全 exit 0；scope_check PASS。

