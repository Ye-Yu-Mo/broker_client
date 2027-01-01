# broker_client 0.5.0 发布 Runbook / Checklist

> last_verified: 2027-01-02（代码基线 `78d2a066`；HEAD 以 `git log -1` 为准；校验：`git log -1` + `PLAN.md` 状态；M27 复核：142cc76..78d2a066 间 3 次代码合并（M21 `9f31c1a`、M15 `639dd66`、M26 `78d2a06`），基线由 `142cc76` 更新为 `78d2a066`；M20 原核对）
> 文档索引见 [`docs/index.md`](index.md)。
>
> 生成：2026-12-22（plan@broker_client，22:43–22:55 CST 实测）　更新：2026-12-31（M18 docs-only 收口；plan@broker_client）
> 状态：**0.5.0 已于 2026-12-31 发布（crates.io 0.5.0 / tag `v0.5.0` → `38ee702`；发布结果见 §5「发布结果（2026-12-31）」）；发布材料已收口（M10–M14 已合入 canonical；M18 补 CHANGELOG/范围表/命令清单）；用户 item 121 已批准 0.5.0 发布**
> 事实基准：本次实测 @ canonical `release/v0.4.1` HEAD `ebdaae6b` + M18 docs 工作树（M1–M14 已交付；工作树有 M18 docs 改动）
> 边界：`git tag` / `git push` / `cargo publish` / `cargo yank` **只能由用户本人执行**；agent 不执行，`main` 也不代执行。
> commit 必须先 `commit_request` → 用户/main 批准 → 才能 `commit`。本仓库 `PLAN.md`/`TODO-*.md` 状态由 milestone 工具维护。

## 1. 发布范围（0.5.0 = M5 + M6 + M7 + M8 + M10 + M11 + M12 + M13 + M14，相对 0.4.2）

| 里程碑 | 内容 | 是否破坏 |
|---|---|---|
| M8 | broker-a 模拟盘执行 + 只读账户视图：`AClient::with_mock_only` / `submit_mock_order` / `find_order` / `list_orders_query` / `list_mock_accounts` / `live_account_view` / `mock_account_view`、`BrokerAAccountKind` / `BrokerAAccountView` / `PositionView` / `BrokerAMockAccountSummary` / `ListOrdersQuery`、`Order::{is_mock,is_terminal,was_accepted}` | 非破坏增量 |
| M7 | `FtClient::submit_order_routed`（`POST /v1/orders?route_key=`，不发送 `account`）+ 幂等回放/错误映射；0.5.0 版本号 / CHANGELOG / 发布检查 | 非破坏增量 |
| M5 / M6 | 新 feature `client-ft`（默认关闭）+ `FtClient` 只读方法（`health`/`accounts`/`account_for`/`positions_for`/`list_orders`/`get_order`）与默认只读写门（`allow_writes=false`、`with_allow_writes`、`with_default_account`）+ `submit_order` / `cancel_order`；`tests/ft_client.rs`、`examples/ft_loopback_check.rs` | 非破坏增量（默认构建不含） |
| M10 | A 股 `Filled`/`Confirmed` typed 状态统一映射（`119cd1ca` / merge `e361b455`）：`a::Order.is_final: Option<bool>`（旧响应缺省 `None` 走 fallback）、mock `Filled`=成交终态、`Order::is_final()`、统一 `OrderStatus.is_final`、`docs/m13-3-a-order-status-mapping.md`、`tests/m13_3_order_status.rs` | 非破坏增量（显式 `is_final` 优先；旧 JSON 行为不变） |
| M11 | `FtClient` typed 撤改/部分成交/查询（`00002c16` / merge `7ded5b33`）：`FtOrderState`、`OrderUpdate`/`QueryOrderResponse` helpers、`ReplaceOrderRequest/Response`、`replace_order`/`replace_order_routed`/`cancel_order_routed`；写门/幂等 fail-closed；`tests/ft_lifecycle.rs` | 非破坏增量（`client-ft`，默认构建不含） |
| M12 | 12-28 实盘准备（`fd24729f` / merge `9f1fc7b8`）：A/TW live 写门禁默认关（`with_live_writes` 默认 `false`、`with_live_approval`、`live_write_gate_open`，live 写零 HTTP 拒绝；mock/dry-run/mock 账户例外）、A/TW 部分成交/余量/增量 helper、`ErrorClass` + `Error::{class,is_retryable,is_ambiguous,is_definite}`、`tests/live_readiness.rs`、`docs/12-28-live-critical-path.md` | 行为变更（fail-closed）：未显式打开 live gate 的调用方 live 写请求返回 `InvalidRequest`；mock/dry-run/mock 账户路径不变 |
| M13 | A 股 DCA 驻留 mock 客户端（`d76c169c` / merge `dadef091`）：`AClient::submit_resting_mock_order`/`get_resting_mock_order`/`match_resting_mock_orders`、`RestingMockOrder`/`RestingMockFill`、mock-only 零 HTTP 门禁、单跳 POST 不重定向、`tests/a_mock_resting.rs` | 非破坏增量 |
| M14 | A 股 live typed 后续（`ebdaae6b`）：`AClient::sync_order`（单跳 POST `/v1/orders/{id}/sync`，门禁 `mock_only`→live write gate→COID 零 HTTP；回执 fail-closed）、`AClient::reconcile(day)`（只读 GET `/v1/reconcile?day=`，严格公历 `YYYY-MM-DD` 零 HTTP，`ReconcileReport::is_ok` fail-closed）、`LiveGateStatus` + `a::Health.live_gate`、`OrderStatusSemantic` + `Order::status_semantic_kind`、`OrderFill` 别名、`tests/live_followup.rs`（33 tests） | 非破坏增量 |
| M18 | 0.5.0 发布材料收口（docs-only，本文件所在提交）：`CHANGELOG.md` 补 M10–M14、PLAN/TODO 状态回填、README/契约部署状态修正、本 runbook 范围表/命令清单 | 纯文档 |

- 默认 feature（`client-a` + `client-tw`）既有请求字节不变；无新增依赖；`Cargo.lock` 仅 `broker_client` 版本 0.4.2 → 0.5.0。
- M15（A 股驻留 mock scoped cancel/replace）**不在 0.5.0 范围**：`planned — blocked-by a_server M20`（a_server M20 仍 `planned`/未交付）。
- 对端状态（2026-12-31 只读）：`stock_broker_a_server` 0.4.2 canonical 含 M18 sync/reconcile/live_gate 与 M27–M29 reconcile coverage/fills/sync `evidence`（客户端 M16 对齐另批，T3；是否在本次 tag 前合入见 §3 注）；`/v1/mock/accounts`（a_server M15 T2）客户端仅 wiremock 验证。`stock_broker_ft_server` M8/M13/M15 HTTP 服务已登记部署于 leaf `127.0.0.1:8789`（`ft-broker-http.service`，dry-run；`infra/inventory/services.yaml` 2026-12-29 只读 active）。

## 2. 发布前核对（2026-12-31 实测 @ `ebdaae6b` + M18 docs 工作树，rustc/cargo 见各行）

| 检查项 | 命令 | 结论 |
|---|---|---|
| 版本 | `Cargo.toml` `[package] version`；`git diff v0.4.2..HEAD -- Cargo.lock` | `Cargo.toml` = `0.5.0`；`Cargo.lock` 仅 `broker_client` 版本行由 `0.4.2` → `0.5.0`，依赖图未动 |
| CHANGELOG | `grep -n '^## \[' CHANGELOG.md` | 顶层 `[0.5.0] - 2026-12-22`（含 M5–M14 条目），无 `[Unreleased]`；M10–M14 条目由 M18 补齐（既有条目未改） |
| README / docs | `grep -n "0\.5\.0" README.md docs/*.md` | `README.md` / `docs/ft-client-api.md` / `docs/a-client-api.md` 写明 0.5.0 发布已获用户批准（item 121），tag/push/`cargo publish` 由用户本人执行（尚未执行）；ft_server「尚未部署」旧话已按 infra inventory 事实修正 |
| 测试（全特性） | `cargo test --locked --all-features` | exit 0：unit 210 + `a_mock_readonly` 36 + `a_mock_resting` 13 + `ft_client` 15 + `ft_lifecycle` 37 + `ft_route_key` 9 + `live_followup` 33 + `live_readiness` 32 + `m13_3_order_status` 21 + `unified` 16 = **422 passed**，0 failed；Doc-tests 0 |
| 测试（默认特性） | `cargo test --locked` | exit 0：unit 185 + `a_mock_readonly` 36 + `a_mock_resting` 13 + `live_followup` 33 + `live_readiness` 31 + `m13_3_order_status` 21 + `unified` 16 = **335 passed**，0 failed |
| Clippy（1.89.0） | `cargo +1.89.0 clippy --locked --all-targets --all-features -- -D warnings` | exit 0（2026-12-31 实测；仓库历史验收工具链 rustc 1.89.0） |
| Clippy（默认 1.101.0） | `cargo clippy --locked --all-targets --all-features -- -D warnings` | **exit 101（预存 lint，非本批引入）**：`src/client/ft/mod.rs:508` `clippy::manual_range_patterns`（`b'0' \| b'1' \| b'2' \| b'3'` → 建议 `b'0'..=b'3'`；M5 代码 2026-12-17）。见 §3 第 3 条；T1 docs-only 不改 `src/` |
| Fmt | `cargo fmt -p broker_client -- --check`；`cargo fmt --all -- --check` | `-p broker_client` exit 0；`--all` 在根 workspace 会扫描其他成员（a_server 等有预存 rustfmt 漂移，非本仓信号） |
| 打包内容 | `cargo package --list --locked --allow-dirty` | 85 个文件（含 M10–M14 证据、`TODO-M18.md`、本文件）；不含 `.claude/`、`.mcp.json`、`.mpt-root`、`.mpt-lane.json`、`AGENTS.md`；仅文档内合成占位 `synthetic-r12-token-001` |
| 发布演练 | `cargo publish --dry-run --locked --allow-dirty` | exit 0；`Compiling broker_client v0.5.0` → `Uploading broker_client v0.5.0` → `warning: aborting upload due to dry run`（未上传）；manifest 有 1 条预存 `unused_dependencies` warning（`thiserror`，非阻断） |
| crates.io 现状 | 2026-12-22 实测 `max_version = 0.4.2` | 2026-12-31 未联网复核；0.5.0 尚未发布（发布前由用户复核） |
| 远端 git 现状 | `git ls-remote --tags origin`、`git ls-remote origin refs/heads/release/v0.4.1`（2026-12-31 只读） | tag 最新 `v0.4.2`（无 `v0.5.0`）；`origin/release/v0.4.1` = `ec02600e`（本地 HEAD `ebdaae6b` 领先 7 提交且为其后代，可 fast-forward） |
| 发布环境 | `rustc --version`、`cargo --version`、`rustup toolchain list` | 默认 `stable`（rustc/cargo **1.101.0**）；另有 `1.89.0` 工具链；凭证文件存在（不打印）；agent 不执行 publish |

## 3. 缺口清单

1. **（已在 M9 补齐）CHANGELOG `[0.5.0]` 缺 `client-ft` / `FtClient` 新增条目**：
   `[0.5.0]` Added 顶部已新增 `client-ft` feature（默认关闭）与 `FtClient` 条目（含方法集、默认只读写门、
   `with_allow_writes(bool)`、`with_default_account`、`BrokerClient` 兼容层、`tests/ft_client.rs`、
   `examples/ft_loopback_check.rs`）；既有 `[0.5.0]` 条目与更早版本未改动。
2. **M10–M14 条目**：已由 M18 在 `[0.5.0]` 补齐（实际合并 sha 与内容见 §1 与 `CHANGELOG.md`）；旧注记
   `docs/a-client-api.md` 已改为 0.5.0 状态；`docs/ft-client-contract.md` / `docs/ft-client-api.md` / `README.md`
   的 ft_server 部署表述已按 `infra/inventory/services.yaml` 修正。
3. **Clippy 在默认工具链 1.101.0 下失败（2026-12-31 发现；预存 lint，非 M10–M14/M18 引入）**：
   `cargo clippy --locked --all-targets --all-features -- -D warnings`（rustc 1.101.0）在 `src/client/ft/mod.rs:508`
   报 `clippy::manual_range_patterns`（`b'0' | b'1' | b'2' | b'3'` → `b'0'..=b'3'`；M5 代码 2026-12-17）。
   `cargo +1.89.0 clippy ...` exit 0。T1 为 docs-only，不改 `src/`；**发布前抉择**：(a) 用户用 1.89.0 复核后照常发布，
   或 (b) 另开一行代码小修（非本 M 范围，需 `commit_request` + 批准）后再 tag。另：`cargo fmt --all -- --check` 在根
   workspace 会扫描其他仓（a_server 等预存漂移）；本仓用 `cargo fmt -p broker_client -- --check`（exit 0）。
   已报 main@broker（T1 收口时）。
4. **无功能代码缺口**：M10–M14 验收/证据均已完成（M14 `tests/live_followup.rs` 33 passed；全特性 422 passed）；
   `cargo package --list` 与 `cargo publish --dry-run` 通过；manifest 仅有 1 条预存 `unused_dependencies` warning
   （`thiserror`，非阻断）。
5. **范围提示（M15/M16/M17）**：M15 `planned — blocked-by a_server M20`，不在 0.5.0 范围。12-31 的 T3/T4（M16
   ReconcileReport/sync evidence 对齐、M17 TwClient readiness typed）若在用户 tag **之前**合入 canonical，会成为
   0.5.0 内容，但按 T3/T4 边界不改 `CHANGELOG.md`/版本；发布前由用户/main 决定 tag 时点（先 tag 当前 HEAD，或
   接受 CHANGELOG 不含 M16/M17，或另批补 CHANGELOG）。
6. 非阻塞说明：打包内含 `PLAN.md`、`TODO-*.md`、`docs/evidence/*.jsonl`、`docs/release-0.5.0.md`、`docs/agent-questions.md`
   （沿用 0.4.2 打包范围，无凭证）；根 workspace `Cargo.lock` 同时含 registry `0.4.2`（`ex_monitor`）与 path `0.5.0`
   （workspace 成员），属预期（见 §7）。

## 4. 权限与执行者

| 动作 | 执行者 | 备注 |
|---|---|---|
| 补齐 CHANGELOG / docs 收口 | `todo@broker_client`（M9）；M18 由 plan+todo（docs-only） | 提交走 `commit_request` → 批准 → `commit` |
| `git tag -a v0.5.0` | **用户本人** | agent / main 不执行 |
| `git push`（分支 + tag） | **用户本人** | 永不 `--force` |
| `cargo publish` | **用户本人** | agent / main 不执行 |
| `cargo yank` | **用户本人** | 仅回滚时（§6） |
| `cargo publish --dry-run` / `cargo package --list` / 测试（只读检查） | agent 可只读跑；用户发布前复核 | 不产生上传/远端副作用 |
| 下游 pin 升级 | 各消费仓 plan/todo（独立里程碑） | 先发布、验证，再改 pin |

**用户批准**：item 121 已批准 `broker_client 0.5.0` 发布（2026-12-31 经 main@broker 转达）；批准不改变
「tag/push/`cargo publish` 由用户本人执行」的边界。

## 5. 用户发布步骤（**全部由用户本人执行；agent / main 不执行任何 tag/push/`cargo publish`**）

前置：M18 docs 收口已合并到 canonical；`git status --short` 为空；`Cargo.toml` = `0.5.0`；`CHANGELOG.md` 已含
M5–M14 条目。每步均为用户在本机 `~/Documents/trade_system/broker_client` 执行；agent 仅可在第 1/2 步做只读核对。

### 第 1 步：版本 / 分支 / tag 现状核对（用户执行；只读）

```bash
cd ~/Documents/trade_system/broker_client
git status --short                       # 期望空
grep -m1 '^version' Cargo.toml           # 期望 version = "0.5.0"
grep -n '^## \[0.5.0\]' CHANGELOG.md     # 期望一行
git rev-parse HEAD                       # 记录将打 tag 的 SHA
git tag -l v0.5.0                        # 期望空（本地无旧 tag）
git log --oneline -5                     # 确认 HEAD 为预期收口提交
```

- **失败/回滚处置**：工作树非空 → 停止，不要 tag/publish；版本不是 `0.5.0` → 停止并核对 `Cargo.toml`；
  已存在本地 `v0.5.0` → 停止（发布前仅用户可 `git tag -d v0.5.0` 后重来，见 §6）；HEAD 非预期 → 停止并核对。

### 第 2 步：`cargo publish --dry-run` 检查（用户执行；agent 已只读跑过 exit 0，不 publish）

```bash
cargo publish --dry-run --locked        # 需干净工作树；期望 "warning: aborting upload due to dry run"
```

- 期望输出：`Compiling broker_client v0.5.0` → `Uploading broker_client v0.5.0` → `warning: aborting upload due to dry run`。
- **失败/回滚处置**：编译/lint/打包失败 → 停止，不 tag/publish；无任何外部副作用。Clippy 若在默认工具链 1.101.0
  下失败见 §3 第 3 条（可用 `cargo +1.89.0` 复核或先代码小修）。

### 第 3 步：打 annotated tag（**用户本人执行；agent / main 不执行**）

```bash
git tag -a v0.5.0 -m "broker_client 0.5.0"
```

- **失败/回滚处置**：tag 已存在 → 停止；若 tag 打错对象（尚未 push）→ 用户 `git tag -d v0.5.0` 后重打，无外部副作用。

### 第 4 步：推分支（**用户本人执行；agent / main 不执行；永不 `--force`**）

```bash
git push origin HEAD:release/v0.4.1     # 2026-12-31 核对：origin/release/v0.4.1 = ec02600e，本地 HEAD 可 fast-forward
```

- 可选：若用户希望规范分支名，可新建 release/v0.5.0 推 HEAD + tag 代替本条；不要推 `master`（用户另行决定）。
- **失败/回滚处置**：non-fast-forward → **不要 `--force`**；先 `git fetch origin` 核对远端新提交，由用户决定
  rebase/merge 后重试，或中止（push 失败不改变本地仓库/已打 tag，无外部副作用；可用户 `git tag -d v0.5.0` 撤回本地 tag）。

### 第 5 步：推 tag（**用户本人执行；agent / main 不执行**）

```bash
git push origin v0.5.0                  # 仅推 v0.5.0 tag
```

- **失败/回滚处置**：tag 已推远端但发现错误且尚未 `cargo publish` → 仅用户可删远端 tag
  `git push origin :refs/tags/v0.5.0`，修复后重新 tag/push；不要推其它 tag；如已通知下游先撤回。

### 第 6 步：`cargo publish`（**用户本人执行；agent / main 不执行**）

```bash
cargo publish --locked                  # 需 ~/.cargo/credentials.toml 中的 token；过期则按提示 cargo login
```

- **失败/回滚处置**：上传被拒/网络中断 → 先只读核对 crates.io 是否已出现 0.5.0（避免重复上传）；未出现可重试一次；
  已出现则走发布后处置。若发布后发现严重缺陷 → §6 `cargo yank --version 0.5.0`（仅用户），修复后发 **0.5.1**（绝不重用 0.5.0）。

### 第 7 步：发布后验证（用户执行；只读）

```bash
curl -s -A 'trade-system-release-check' https://crates.io/api/v1/crates/broker_client \
  | python3 -c 'import sys,json; d=json.load(sys.stdin); print(d["crate"]["max_version"])'   # 期望 0.5.0
GIT_TERMINAL_PROMPT=0 git ls-remote --tags https://github.com/Ye-Yu-Mo/broker_client.git | tail -3   # 期望 v0.5.0
git rev-parse HEAD                       # 应与 v0.5.0^{} 一致
git rev-parse 'v0.5.0^{}'
```

- **失败/回滚处置**：crates.io 版本不是 0.5.0 → 检查 publish 日志/是否被拒（yank 前无外部影响）；tag 与 HEAD 不一致 →
  记录实际 SHA 并在回填时写明；内容错误 → §6 yank + 0.5.1。

### 第 8 步：发布后回填（另一次 docs 动作，需另批 `commit_request` + 批准；用户/main 协调）

- 在本文档追加「发布结果」小节（发布日期/时间、tag SHA、crates.io checksum），并把 `README.md`、`docs/ft-client-api.md`、
  `docs/a-client-api.md` 的「尚未打 tag 或发布」改为「0.5.0 已发布」；下游 pin 按 §7 在各消费仓独立里程碑处理。
- **失败/回滚处置**：回填不改已发布包内容；文档错误用后续 docs commit 修正或 revert；不重发同一版本。

### 发布结果（2026-12-31）

- **发布日期/时间**：2026-12-31；crates.io `broker_client` `0.5.0` `created_at = 2026-12-31T09:07:35.577735Z`
  （文档记 `2026-12-31T09:07:35Z`）；`yanked = false`。
- **crates.io checksum**：`b068197d9c035f0560bad569c40e97db574a2f045cf9b10db57b994937b28042`。
- **tag SHA**：`v0.5.0` annotated tag `a550b949cda8d9d861c32157e4595161b34c3682` →
  `v0.5.0^{}` = `38ee702db4533f55aefcdfeeedc3b792521eedf4`（= 被合并的 canonical HEAD，M17 merge `38ee702`）。
- **复核来源**：proxy 17:50 CST 复核；本仓 2026-12-31 只读复核一致（crates.io API
  `/api/v1/crates/broker_client/0.5.0`、`git ls-remote --tags`）。
- 本节不改已发布包内容；不回改 §5 第 1–7 步历史 checklist。

## 6. 回滚 / yank

- **发布前**（未 tag / 未 push / 未 publish）：本地 tag 若已建，用户 `git tag -d v0.5.0`；revert 对应 docs 提交即可，无外部副作用。
- **已 push tag、尚未 publish**：用户删远端 tag `git push origin :refs/tags/v0.5.0`（仅用户；如已通知下游则先撤回）；分支回退只由用户决定，agent 不做 force。
- **已 publish 后发现严重缺陷**：
  - 用户执行 `cargo yank --version 0.5.0`（需要 crates.io token；agent 永不执行）。yank 不删除版本、不影响已锁定的 `Cargo.lock`，只阻止新的解析选中它。
  - 撤销 yank：`cargo yank --version 0.5.0 --undo`（用户）。
  - 后续：修复后发 **0.5.1**（新版本号，绝不重用 0.5.0）；在 `CHANGELOG.md` 记录 0.5.0 yank 原因。
  - 下游若已升 0.5.0：消费仓把 pin 回退到 `0.4.2`，`cargo update -p broker_client`，重跑 `cargo test --locked` / clippy / fmt；等 0.5.1 再升。

## 7. 下游 pin 升级顺序（发布完成并验证后才改）

2026-12-31 实测（ft_slicing 已按 12-28 用户决定暂用本地 path）：

| 仓 / 位置 | 当前声明 | 当前解析 | 0.5.0 后动作 |
|---|---|---|---|
| `ft_slicing` | `broker_client = { path = "../broker_client", default-features = false, features = ["client-a", "client-tw"] }`（`ft_slicing/Cargo.toml`；2026-12-31 实测；M94/M95 已按 0.5.0 typed API 编码） | 本地 path（canonical `broker_client` 0.5.0） | 0.5.0 发布并验证后，在 `ft_slicing` 独立里程碑切回 crates.io：`broker_client = { version = "0.5.0", default-features = false, features = ["client-a", "client-tw"] }` → `cargo update -p broker_client` → 核对 `Cargo.lock` 来源 `registry+https://github.com/rust-lang/crates.io-index` 与 checksum → `cargo test --locked` / clippy / fmt；是否保留 path 由 main/user 决定 |
| `console` | Python 后端（无 `Cargo.toml`，不依赖本 crate） | — | 无 cargo pin 变更（`console` 已于 2026-12-29 按 D276 弃用清理） |
| `ex_monitor` | `broker_client = "0.4"` | crates.io **0.4.2**（根 `[patch.crates-io]` 为 0.5.0，对 `^0.4` 不生效） | **非必须**：0.x 次版本不 semver 兼容，0.5.0 不会自动升；当前无需动作。若需 0.5.0 的 A 侧新 API，另立里程碑显式改 `"0.5"` + `cargo update -p broker_client` + 测试 |
| 根 workspace `trade_system/Cargo.toml` | `[patch.crates-io] broker_client = { path = "broker_client" }` | 本地 path 0.5.0（workspace 成员）+ registry 0.4.2（ex_monitor） | 无需改动；根 `Cargo.lock` 双条目属预期 |
| 其它仓（`stock_broker_a_server` / `stock_broker_tw_server` / `stock_broker_ft_server` / `factor_maker` / `binance_broker_server` / `event_contract_broker` 等） | 无 cargo 依赖 | — | 无 |

顺序原则：**① 用户 `cargo publish` 0.5.0 → ② 验证 crates.io `max_version = 0.5.0` + tag → ③ `ft_slicing` 改 pin / 刷 lock / 验证 → ④ 其它消费仓按需（`ex_monitor` 可选）**。
发布前不把下游切到 crates.io 0.5.0（`ft_slicing` 的本地 path 是 12-28 用户临时决定，发布后由 ft_slicing 自行迁移）。

## 8. 参考

- 0.4.2 发布回填与下游 pin 实测：`ft_slicing/docs/dependency-release-checklist.md` §6.0。
- 0.5.0 内容：`CHANGELOG.md` `[0.5.0]`；`TODO-M5.md`–`TODO-M14.md`、`TODO-M18.md`；`PLAN.md` M5–M14/M18。
- 发布边界：根 `CLAUDE.md`「谁提交」「永远不要 push」；`TODO-M7.md` §0.1；`TODO-M18.md` §0；用户 item 121 批准记录。
- `stock_broker_ft_server` 部署事实：`infra/inventory/services.yaml`（`ft-broker-http`，leaf `127.0.0.1:8789`，2026-12-29 只读 active）。
