# broker_client 0.5.0 发布 Runbook / Checklist

> 生成：2026-12-22（plan@broker_client，22:43–22:55 CST 实测）　状态：**发布准备完成；未 tag / 未 push / 未 publish**
> 事实基准：canonical `release/v0.4.1` HEAD `1f4cefd`（M9 docs 收尾 merge lane `broker_client-M9-43026a`；发布前核对 @ `339428ae`），工作区干净
> 边界：`git tag` / `git push` / `cargo publish` / `cargo yank` **只能由用户执行**；agent 不执行，`main` 也不代执行。
> commit 必须先 `commit_request` → 用户/main 批准 → 才能 `commit`。本仓库 `PLAN.md`/`TODO-*.md` 状态由 milestone 工具维护。

## 1. 发布范围（0.5.0 = M5 + M6 + M7 + M8，相对 0.4.2）

| 里程碑 | 内容 | 是否破坏 |
|---|---|---|
| M8 | broker-a 模拟盘执行 + 只读账户视图：`AClient::with_mock_only` / `submit_mock_order` / `find_order` / `list_orders_query` / `list_mock_accounts` / `live_account_view` / `mock_account_view`、`BrokerAAccountKind` / `BrokerAAccountView` / `PositionView` / `BrokerAMockAccountSummary` / `ListOrdersQuery`、`Order::{is_mock,is_terminal,was_accepted}` | 非破坏增量 |
| M7 | `FtClient::submit_order_routed`（`POST /v1/orders?route_key=`，不发送 `account`）+ 幂等回放/错误映射；0.5.0 版本号 / CHANGELOG / 发布检查 | 非破坏增量 |
| M5 / M6 | 新 feature `client-ft`（默认关闭）+ `FtClient` 只读方法（`health`/`accounts`/`account_for`/`positions_for`/`list_orders`/`get_order`）与默认只读写门（`allow_writes=false`、`with_allow_writes`、`with_default_account`）+ `submit_order` / `cancel_order`；`tests/ft_client.rs`、`examples/ft_loopback_check.rs` | 非破坏增量（默认构建不含） |

- 默认 feature（`client-a` + `client-tw`）行为与请求字节不变；无新增依赖；`Cargo.lock` 仅 `broker_client` 版本 0.4.2 → 0.5.0。
- 对端状态：`stock_broker_a_server` 0.4.2/M15（`/v1/mock/accounts` 未上线，客户端仅 wiremock 验证）；`stock_broker_ft_server` M8/M13/M15（未部署）。

## 2. 发布前核对（2026-12-22 实测 @ `339428ae`，干净工作区）

| 检查项 | 命令 | 结论 |
|---|---|---|
| 版本 | `Cargo.toml` `[package] version`；`git diff v0.4.2..HEAD -- Cargo.lock` | `Cargo.toml` = `0.5.0`；`Cargo.lock` 仅 `broker_client` 版本行由 `0.4.2` → `0.5.0`，依赖图未动 |
| CHANGELOG | `grep -n '^## \[' CHANGELOG.md` | 顶层 `[0.5.0] - 2026-12-22`（含 M8 + M7 条目），无 `[Unreleased]`；原缺口（缺 `client-ft` / `FtClient` 新增条目，见 §3 第 1 条）已由 M9 补齐 |
| README / docs | `grep -n "0\.5\.0" README.md docs/*.md` | `README.md` 与 `docs/ft-client-api.md` 已写「0.5.0 已完成发布准备，尚未打 tag 或发布」；`docs/a-client-api.md` 旧注记「`broker_client` 0.4.2；0.5.0 未发布，M8 不改版本」已在 M9 修正 |
| 测试 | `cargo test --locked --all-features` | exit 0：unit 205 + `a_mock_readonly` 36 + `ft_client` 15 + `ft_route_key` 9 + `unified` 16 passed，0 failed |
| Clippy | `cargo clippy --locked --all-targets --all-features -- -D warnings` | exit 0 |
| Fmt | `cargo fmt --all -- --check` | exit 0 |
| 打包内容 | `cargo package --list --locked` | 62 个文件（M9 合并后 @ `1f4cefd`：较 `339428ae` 的 59 个新增 `TODO-M9.md`、`docs/release-0.5.0.md`、`docs/evidence/M9.jsonl`）；不含 `.claude/`、`.mcp.json`、`.mpt-root`、`.mpt-lane.json`、`AGENTS.md`；无凭证/样例密钥（仅文档内合成占位 `synthetic-r12-token-001`） |
| 发布演练 | `cargo publish --dry-run --locked` | exit 0；`Compiling broker_client v0.5.0` → `Uploading broker_client v0.5.0` → `warning: aborting upload due to dry run`（未上传）；M9 合并后 @ `1f4cefd` 复跑仍 exit 0、`cargo test --locked --all-features` 205+36+15+9+16 全过 |
| crates.io 现状 | `curl -s -A 'trade-system-release-check' https://crates.io/api/v1/crates/broker_client` | `max_version = 0.4.2`（0.5.0 未发布） |
| 远端 git 现状 | `git ls-remote --tags origin`、`git ls-remote origin refs/heads/release/v0.4.1` | tag 最新 `v0.4.2`（→ `52d90b5`，是当前 HEAD 祖先）；`origin/release/v0.4.1` = `3f8a15a`，本地 HEAD 领先 8 个提交且为其后代（可 fast-forward）；`origin/master` = `5c3e54e` 滞后 |
| 发布环境 | `~/.cargo/credentials.toml`、`cargo --version`、`rustc --version` | 凭证文件存在；cargo/rustc `1.89.0`；`gh` 登录 `Ye-Yu-Mo`（见 `ft_slicing/docs/dependency-release-checklist.md` §6.0） |

## 3. 缺口清单

1. **（已在 M9 补齐）CHANGELOG `[0.5.0]` 缺 `client-ft` / `FtClient` 新增条目（发布前需补齐，M9 docs-only）**：
   `[0.5.0]` 的 Added 只写了 `FtClient::submit_order_routed`，没有写相对 0.4.2 **首次发布**的
   `client-ft` feature（默认关闭）与 `FtClient` 既有方法、默认只读写门、`tests/ft_client.rs`、
   `examples/ft_loopback_check.rs`。M5/M6 在 0.4.2 之后加入、随 0.5.0 发布；不补则升级方从 CHANGELOG
   看不出新 feature。plan 无 `CHANGELOG.md` 写 ACL，由 M9 docs lane（todo@broker_client）补录。
   **状态（M9 补齐）**：`[0.5.0]` Added 顶部已新增 `client-ft` feature（默认关闭）与 `FtClient` 条目（含方法集、
   默认只读写门、`with_allow_writes(bool)`、`with_default_account`、`BrokerClient` 兼容层、`tests/ft_client.rs`、
   `examples/ft_loopback_check.rs`）；既有 `[0.5.0]` 条目与更早版本未改动。
2. **`docs/a-client-api.md` 旧注记**（「0.4.2；0.5.0 未发布，M8 不改版本」）→ 已改为「0.5.0 新增；0.5.0 尚未发布」（本轮 plan 文档改动，随 M9 提交）。
3. **无代码缺口**：M7/M8 验收项全绿；`cargo package --list` 与 `cargo publish --dry-run` 通过；无需改 `src/`、`tests/`、`Cargo.toml`、`Cargo.lock`。
4. 非阻塞说明：打包内含 `PLAN.md`、`TODO-*.md`、`docs/evidence/*.jsonl`、`docs/release-0.5.0.md`、`docs/agent-questions.md`（沿用 0.4.2 打包范围，无凭证）；根 workspace `Cargo.lock` 同时含 registry `0.4.2`（`ex_monitor`）与 path `0.5.0`（workspace 成员），属预期（见 §7）。

## 4. 权限与执行者

| 动作 | 执行者 | 备注 |
|---|---|---|
| 补齐 CHANGELOG / docs 收尾 | todo@broker_client（M9 docs lane） | plan 验收；提交走 `commit_request` → 批准 → `commit` |
| `git tag v0.5.0` | **用户** | agent / main 不执行 |
| `git push`（分支 + tag） | **用户** | 永不 `--force` |
| `cargo publish` | **用户** | agent / main 不执行 |
| `cargo yank` | **用户** | 仅回滚时（§6） |
| 下游 pin 升级 | 各消费仓 plan/todo（独立里程碑） | 先发布、验证，再改 pin |

## 5. 用户发布步骤

前置：M9 docs 收尾已合并到 canonical；`git status` 干净；`Cargo.toml` = `0.5.0`；`CHANGELOG.md` 已含 `client-ft` 条目。

```bash
cd ~/Documents/trade_system/broker_client

# 1) 复核：干净、版本、CHANGELOG、dry-run
git status --short                       # 期望空
grep -m1 '^version' Cargo.toml           # 期望 version = "0.5.0"
grep -n '^## \[0.5.0\]' CHANGELOG.md     # 期望一行
cargo publish --dry-run --locked         # 期望 "warning: aborting upload due to dry run"

# 2) 打 annotated tag（打在含 0.5.0 + 本轮 docs 收尾的 HEAD 上）
git tag -a v0.5.0 -m "broker_client 0.5.0"

# 3) 推分支与 tag（快进；不要 --force）
git push origin HEAD:release/v0.4.1     # 3f8a15a -> 当前 HEAD，fast-forward
git push origin v0.5.0                   # 仅推 v0.5.0 tag
# 可选：如用户希望规范分支名，可新建 release/v0.5.0 推 HEAD + tag 代替上面第一条；
# 不要推 master（本地与远端均滞后，由用户另行决定）。

# 4) 发布到 crates.io（需 ~/.cargo/credentials.toml 中的 token；过期则按提示 cargo login）
cargo publish --locked
```

验证：

```bash
curl -s -A 'trade-system-release-check' https://crates.io/api/v1/crates/broker_client \
  | python3 -c 'import sys,json; d=json.load(sys.stdin); print(d["crate"]["max_version"])'   # 期望 0.5.0
GIT_TERMINAL_PROMPT=0 git ls-remote --tags https://github.com/Ye-Yu-Mo/broker_client.git | tail -3   # 期望 v0.5.0
git rev-parse HEAD                       # 应与 v0.5.0^{} 一致
git rev-parse 'v0.5.0^{}'
```

发布后回填（另一次 docs 动作）：在本文档追加「发布结果」小节（发布日期/时间、tag SHA、crates.io checksum），并把
`README.md`、`docs/ft-client-api.md`、`docs/a-client-api.md` 的「尚未打 tag 或发布」改为「0.5.0 已发布」。

## 6. 回滚 / yank

- **发布前**（未 tag / 未 push / 未 publish）：本地 tag 若已建，用户 `git tag -d v0.5.0`；revert 对应 docs 提交即可，无外部副作用。
- **已 push tag、尚未 publish**：用户删远端 tag `git push origin :refs/tags/v0.5.0`（仅用户；如已通知下游则先撤回）；分支回退只由用户决定，agent 不做 force。
- **已 publish 后发现严重缺陷**：
  - 用户执行 `cargo yank --version 0.5.0`（需要 crates.io token；agent 永不执行）。yank 不删除版本、不影响已锁定的 `Cargo.lock`，只阻止新的解析选中它。
  - 撤销 yank：`cargo yank --version 0.5.0 --undo`（用户）。
  - 后续：修复后发 **0.5.1**（新版本号，绝不重用 0.5.0）；在 `CHANGELOG.md` 记录 0.5.0 yank 原因。
  - 下游若已升 0.5.0：消费仓把 pin 回退到 `0.4.2`，`cargo update -p broker_client`，重跑 `cargo test --locked` / clippy / fmt；等 0.5.1 再升。

## 7. 下游 pin 升级顺序（发布完成并验证后才改）

2026-12-22 实测：

| 仓 / 位置 | 当前声明 | 当前解析 | 0.5.0 后动作 |
|---|---|---|---|
| `ft_slicing` | `broker_client = { version = "0.4.2", default-features = false, features = ["client-a"] }`（`ft_slicing/Cargo.toml`；`Cargo.lock` = 0.4.2 registry） | crates.io 0.4.2 | **第一批升级**：0.5.0 才含 M8（`with_mock_only` / `submit_mock_order` / `find_order` / `list_orders_query` / 只读账户视图 / `list_mock_accounts`）与 M7（`FtClient::submit_order_routed`）。在 `ft_slicing` 独立里程碑：改 `version = "0.5.0"`（若消费 FtClient 再加 `features = ["client-a", "client-ft"]`）→ `cargo update -p broker_client` → 核对 `Cargo.lock` 来源 `registry+https://github.com/rust-lang/crates.io-index` 与 checksum → `cargo test --locked` / clippy / fmt |
| `console` | Python 后端（无 `Cargo.toml`，不依赖本 crate） | — | 无 cargo pin 变更；按 `stock_broker_a_server` HTTP 与 M8 JSON 契约对齐（console M52）；注意 `/v1/mock/accounts` 依赖 a_server M15 未上线 |
| `ex_monitor` | `broker_client = "0.4"` | crates.io **0.4.2**（`cargo tree -p ex_monitor -i broker_client --locked` 实测；根 `[patch.crates-io]` 为 0.5.0，对 `^0.4` 不生效） | **非必须**：0.x 次版本不 semver 兼容，0.5.0 不会自动升；当前无需动作。若需 0.5.0 的 A 侧新 API，另立里程碑显式改 `"0.5"` + `cargo update -p broker_client` + 测试（届时 root workspace 内解析本地 path 0.5.0，独立构建解析 crates.io 0.5.0） |
| 根 workspace `trade_system/Cargo.toml` | `[patch.crates-io] broker_client = { path = "broker_client" }` | 本地 path 0.5.0（workspace 成员）+ registry 0.4.2（ex_monitor） | 无需改动；根 `Cargo.lock` 双条目属预期 |
| 其它仓（`stock_broker_a_server` / `stock_broker_tw_server` / `stock_broker_ft_server` / `factor_maker` / `binance_broker_server` / `event_contract_broker` 等） | 无 cargo 依赖 | — | 无 |

顺序原则：**① 用户 `cargo publish` 0.5.0 → ② 验证 crates.io `max_version = 0.5.0` + tag → ③ `ft_slicing` 改 pin / 刷 lock / 验证 → ④ 其它消费仓按需（`ex_monitor` 可选）**。
禁止在发布前先改下游 pin，或用 `path = "../broker_client"` 绕过 crates.io 发布。

## 8. 参考

- 0.4.2 发布回填与下游 pin 实测：`ft_slicing/docs/dependency-release-checklist.md` §6.0。
- 0.5.0 内容：`CHANGELOG.md` `[0.5.0]`；`TODO-M7.md`；`TODO-M8.md`；`PLAN.md` M7/M8。
- 发布边界：根 `CLAUDE.md`「谁提交」「永远不要 push」；`TODO-M7.md` §0.1。
