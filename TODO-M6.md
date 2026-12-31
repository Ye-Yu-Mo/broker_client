---
sha: 014bbac4209e3c9ea67162cda7b4f97bd4f556d3
status: accepted
tdd: false
---

# TODO-M6: R12 跨服务 loopback 联调（`FtClient` ↔ `stock_broker_ft_server` M8/M13 HTTP）

> **SUPERSEDED（历史归档，2026-12-31 M20 标注）**：本里程碑已验收/已提交；本文件仅作历史记录（内容不删改），现行里程碑进展见 [PLAN.md](PLAN.md) 与 [docs/index.md](docs/index.md)。

> 对应 PLAN：`PLAN.md` §5/§6 M6　状态：待实现
> 程序阶段：P1　事实基准：2026-12-17（HEAD `2d8943e`，`broker_client 0.4.2`）
> 决策依据：main 2026-12-17 R12 任务 `msg-20261217-848848-bdft` / `msg-20261217-208285-8c9k`；
> 对端最终口径 `msg-20261217-297794-pphm`（plan@stock_broker_ft_server 确认）。
> 执行者：`todo@broker_client`　验收：`plan@broker_client` / main
> 契约/运行协议事实源：`docs/r12-loopback.md`（plan 预写，本 M 只读）；租约：无新依赖、本地 loopback only。
> 对端：`stock_broker_ft_server` M14 `examples/r12_loopback_server.rs`（并行实现；就绪后即可跑 E2E）。

## 0. 边界

**做什么**：
1. `Cargo.toml` 新增示例入口：
   ```toml
   [[example]]
   name = "ft_loopback_check"
   path = "examples/ft_loopback_check.rs"
   required-features = ["client-ft"]
   ```
   （不新增依赖、不改 `[features]`/版本/`Cargo.lock`）。
2. 新增 `examples/ft_loopback_check.rs`：用 `FtClient::new(ClientConfig::new(base_url).token(token))`
   对 `stock_broker_ft_server` 的本地 loopback 示例（`examples/r12_loopback_server.rs`）做 R12 断言：
   - 只读：`health` / `accounts` / `account_for("sim-alpha")` / `positions_for("sim-alpha")` /
     `list_orders` / `get_order("sim-alpha","C-R12-001")`，逐字段对齐 `docs/r12-loopback.md` §3；
   - `dry_run=true` 提交（`SubmitOrderRequest::limit_dry_run`，默认 `dry_run=true`）→ 200 响应字段；
   - 错 token / 无 token → 401 `auth_error` 映射；
   - 默认只读客户端 `dry_run=false` 提交 / `cancel_order` → `Error::InvalidRequest`（零 HTTP）；
   - `with_allow_writes(true)` 客户端 `dry_run=false` 提交 / `cancel_order` → 403 `write_not_approved` 映射；
   - 全过 exit 0，失败打印明确 `FAIL ...` 并 exit 1；所有 HTTP 必须经 `FtClient`，不手拼请求。
3. 更新 `docs/ft-client-api.md` 与 `README.md`：补充 R12 本地 loopback 联调示例说明（env、命令、
   `docs/r12-loopback.md` 链接），保留「M8/M13 服务端未部署、0.5.0 未发布」注记。
4. 本地真实 loopback 联调并记录证据（对端示例就绪后立即执行）。

**不做什么**：
- 不改 `src/**` 公共 API/行为（`FtClient` 本轮无 route_key 参数面；`route_key → 422` 可选，明确留给 M7）。
- 不改 `tests/ft_client.rs` 或任何既有测试；不改 `docs/ft-client-contract.md`（plan 已更新契约注记，todo 只读）。
- 不改 `stock_broker_ft_server` 源码或配置（只构建/运行其 `examples/r12_loopback_server.rs` 二进制）；
  不改 `ft_slicing`/`trading_protocol`/伞仓任何文件。
- 不新增依赖、不改版本/`Cargo.lock`、不联网、不用真实凭证、不连非凸、不部署、不 push、不 publish。
- 不做 route_key / trades / 幂等回放 / 0.5.0 发布（M7）。

### 0.1 影响文件

- **影响文件**：
  - `Cargo.toml`
  - `examples/ft_loopback_check.rs`
  - `docs/ft-client-api.md`
  - `README.md`
  - `docs/ft-client-contract.md`（plan 已更新契约注记；todo **只读、不改**，仅列入影响清单以通过 scope_check）
  - `docs/r12-loopback.md`（plan 预写；todo **只读、不改**，仅列入影响清单以通过 scope_check）

> 恰好 4 个文件由 todo 改动（`Cargo.toml`、`examples/ft_loopback_check.rs`、`docs/ft-client-api.md`、
> `README.md`）；`docs/ft-client-contract.md` / `docs/r12-loopback.md` 由 plan 提交，todo 不改。若需第 5 个
> 文件先停下问 plan。`docs/evidence/M6.jsonl` 由 workflow 机器管理，不手写。
> `Cargo.lock` 不在影响文件内——只加 example 不改锁文件；若 `cargo --locked` 报锁变化，停下问 plan。

## 1. 任务

### T1 — `Cargo.toml` 示例入口

- [ ] 增加 `[[example]] name = "ft_loopback_check"`、`path = "examples/ft_loopback_check.rs"`、
      `required-features = ["client-ft"]`（与现有 `[[test]] ft_client` / `[[example]] unified_flow` 风格一致）。
- [ ] 不改 `[features]`/`default`、不改 `version`、不增删依赖。DoD：
      `cargo build --locked --no-default-features --features client-ft --example ft_loopback_check` 通过；
      默认 feature 下 `cargo build --locked` 不构建该示例且无报错。

### T2 — `examples/ft_loopback_check.rs`

- [ ] 读取 env：`R12_FT_BASE_URL`（缺省 `http://127.0.0.1:8789`）、`R12_FT_TOKEN`（缺省合成占位串
      `synthetic-r12-token-001`；**不打印 token**）。用 `#[tokio::main]`（tokio dev-dep 可用）。
- [ ] 默认只读客户端 `let client = FtClient::new(ClientConfig::new(&base_url).token(&token));`，
      并断言 `!client.can_write()`。逐项断言（对照 `docs/r12-loopback.md` §3/§4）：
      1. `health()`：`status=="ok"`、`service==Some("stock_broker_ft_server")`、`version` 非空、
         `simulation_only==Some(true)`、`read_only==Some(true)`、`trading_mode==Some("dry_run")`、
         `halted==Some(false)`。
      2. `accounts()`：找到 `account=="sim-alpha"`，`enabled==Some(true)`，`masked_account_id`
         为 `Some` 且非空且 `!= "SIM_ALPHA"`。
      3. `account_for("sim-alpha")`：`cash_e8==500_000_000_000`、`equity_e8==Some(500_120_400_000)`、
         `as_of_date==20261217`、`source==Some("ACCOUNT_SOURCE_BROKER_MOCK")`、
         `currency==Some("CURRENCY_CNY")`；`positions` 恰 1 条：
         `symbol=={market:"MARKET_CN_SSE", code:"515220"}`、`quantity_e8==10_000_000_000`、
         `available_e8==10_000_000_000`、`average_cost_e8==Some(120_000_000)`、
         `currency==Some("CURRENCY_CNY")`。
      4. `positions_for("sim-alpha")`：1 条且与上一步 `positions` 完全相等。
      5. `list_orders(&FtOrderQuery::new("sim-alpha"))`：恰 1 条 `client_order_id=="C-R12-001"`：
         `status=="ORDER_STATUS_SUBMITTED"`、`filled_quantity_e8==0`、
         `source==Some("BROKER_FT_SIM")`、`ts_ms==1_765_950_000_000`、
         `currency==Some("CURRENCY_CNY")`。
      6. `get_order("sim-alpha","C-R12-001")`：`client_order_id=="C-R12-001"`、
         `status=="ORDER_STATUS_SUBMITTED"`、`status_text==Some("6109")`、
         `filled_quantity_e8==Some(0)`、`filled_avg_price_e8==None`、
         `order_no==Some("R12-ORDER-001")`、`http_status==Some(200)`、`code==Some("0")`、
         `ts_ms==Some(1_765_950_000_000)`、`currency==Some("CURRENCY_CNY")`。
      7. `submit_order` dry-run：构造
         `SubmitOrderRequest::limit_dry_run("C-R12-001", FtSymbol{market:MARKET_CN_SSE, code:"515220"},
         ORDER_SIDE_BUY, 120_400_000, 10_000_000_000)`（断言 `request.dry_run == true`、
         `order_type==ORDER_TYPE_LIMIT`、`currency==CURRENCY_CNY`、`attempt==0`）；
         `client.submit_order(Some("sim-alpha"), &request)` → Ok：
         `client_order_id=="C-R12-001"`、`replayed==false`、`result.outcome=="SUBMIT_OUTCOME_UNSPECIFIED"`、
         `result.status=="dry_run"`、`result.reason=="dry_run"`、`result.code=="0"`、
         `result.http_status==0`、`result.retryable==false`、`result.currency==Some("CURRENCY_CNY")`、
         `result.message=="dry_run validated"`、`ts_ms.is_some()`。
      8. 鉴权映射：`FtClient::new(ClientConfig::new(&base_url).token("wrong-r12-token"))` 与
         `FtClient::new(ClientConfig::new(&base_url))`（无 token）分别 `health()` →
         `Err(Error::Api { code=="auth_error", status: Some(401), .. })`（message 非空）。
      9. 默认只读写门（零 HTTP）：`request.dry_run = false` 后 `submit_order` →
         `Err(Error::InvalidRequest(_))`；`cancel_order(Some("sim-alpha"), "C-R12-001",
         &FtCancelOrderRequest::default())` → `Err(Error::InvalidRequest(_))`。
      10. server 写门：`let writer = FtClient::new(ClientConfig::new(&base_url).token(&token))
          .with_allow_writes(true);` 断言 `writer.can_write()`；`dry_run=false` 提交 →
          `Err(Error::Api { code=="write_not_approved", status: Some(403), .. })`；
          `cancel_order(Some("sim-alpha"), "C-R12-001", &FtCancelOrderRequest::default())` →
          `Err(Error::Api { code=="write_not_approved", status: Some(403), .. })`。
- [ ] 输出：每个断言打印一行 `PASS r12: <项>`；失败打印 `FAIL r12: <项>: <原因>` 到 stderr 并
      `std::process::exit(1)`；全部通过打印汇总并 exit 0。不打印 token、不打印整段原始响应。
- [ ] 所有请求只通过 `FtClient` 固有 typed 方法发出；不新增 HTTP 客户端调用；不访问 loopback 以外地址。

### T3 — 文档

- [ ] `docs/r12-loopback.md` 由 plan 预写；todo 只读不改。
- [ ] `docs/ft-client-api.md`：开篇更新（M5 客户端 + M6/R12 本地 loopback 联调；server M8/M13 已实现但
      **未部署**、0.5.0 未发布）；新增「R12 本地 loopback 联调」小节（env、示例运行命令、断言摘要、
      链接 `docs/r12-loopback.md`）。
- [ ] `README.md` FtClient 一节补一行/一段：本地 loopback 联调示例
      `cargo run --locked --no-default-features --features client-ft --example ft_loopback_check`
      （需先起对端 `r12_loopback_server`，见 `docs/r12-loopback.md`）；保留未部署注记。

### T4 — 本地 loopback 联调（对端就绪后）

- [ ] 确认对端 `stock_broker_ft_server/examples/r12_loopback_server.rs` 已存在并 `cargo build --locked --example r12_loopback_server` 通过。
- [ ] 用 `evidence_run` 运行 §4 的 E2E 包装命令：启动对端示例（`R12_FT_TOKEN=synthetic-r12-token-001`、
      `R12_FT_BIND_ADDR=127.0.0.1:0`），解析 `R12_FT_URL=`，以 `R12_FT_BASE_URL`/`R12_FT_TOKEN`
      运行 `ft_loopback_check`，`terminate()` 收尾；断言 exit 0 且输出含全部 `PASS r12:` 行。
- [ ] 若对端尚未就绪：先完成 T1–T3 并跑通 §2 构建/测试/静态检查；待 plan 通知对端就绪后立即补跑 T4 再
      `milestone_complete`（不要以“对方未就绪”为由跳过 E2E 或虚报通过）。

### T5 — 证据与收口

- [ ] `cargo test --locked`、`cargo test --locked --all-features`、
      `cargo test --locked --no-default-features --features client-ft` 全绿。
- [ ] `cargo clippy --all-targets --locked --all-features -- -D warnings`、
      `cargo fmt --all -- --check` exit 0。
- [ ] `evidence_run` 记录 §4 全部命令（含 E2E）；`scope_check(todo)` PASS；`milestone_complete` 报 plan 验收。

## 2. 测试计划

- **测试命令**：`cargo test --locked`
- **全 feature**：`cargo test --locked --all-features`
- **只 client-ft**：`cargo test --locked --no-default-features --features client-ft`
- **示例构建**：`cargo build --locked --no-default-features --features client-ft --example ft_loopback_check`
- **静态检查**：`cargo clippy --all-targets --locked --all-features -- -D warnings`、`cargo fmt --all -- --check`
- **回归命令**：`cargo test --locked`（`lane_merge` 合并后运行）
- **E2E**：§4 的对端 `r12_loopback_server` + 本仓 `ft_loopback_check` 包装命令（仅 `127.0.0.1`，无外网）。

## 3. 验收标准

- [x] `Cargo.toml` 含 `[[example]] ft_loopback_check` + `required-features = ["client-ft"]`；无新依赖、默认 features/版本不变、`Cargo.lock` 未改。
- [x] `examples/ft_loopback_check.rs` 使用 `FtClient` + `ClientConfig::new(base_url).token(token)`，读取 `R12_FT_BASE_URL`/`R12_FT_TOKEN`，覆盖 T2 全部 10 类断言；全过 exit 0、失败 exit 1；HTTP 全部经 `FtClient`。
- [x] dry-run 提交默认 `dry_run=true`，断言 200 响应 `outcome=SUBMIT_OUTCOME_UNSPECIFIED`/`status=dry_run`/`reason=dry_run`/`code=0`/`http_status=0`/`currency=CURRENCY_CNY`/`replayed=false`。
- [x] 错 token / 无 token → `Error::Api { code: "auth_error", status: Some(401), .. }`；默认只读写门零 HTTP；`with_allow_writes(true)` 后 `dry_run=false` 提交与 `cancel_order` → 403 `write_not_approved` 映射。
- [x] 本地真实 loopback E2E（对端 `r12_loopback_server`）exit 0 并记录 `evidence_run` 证据。
- [x] `cargo test --locked`、`--all-features`、`--no-default-features --features client-ft`、clippy（all-targets all-features `-D warnings`）、fmt `--check` 全绿。
- [x] `docs/ft-client-api.md` 与 `README.md` 含 R12 联调说明并保留「未部署 / 0.5.0 未发布」注记。
- [x] 未改 `src/**`、`tests/**`、`docs/ft-client-contract.md`、`docs/r12-loopback.md`、他仓源码/配置、伞仓；未联网/真实凭证/push/部署；仅 §0.1 范围内文件（todo 实际改动 4 个）。

## 4. 证据要求

```text
evidence_run(repo="broker_client", milestone="M6", command="cargo test --locked")
evidence_run(repo="broker_client", milestone="M6", command="cargo test --locked --all-features")
evidence_run(repo="broker_client", milestone="M6", command="cargo test --locked --no-default-features --features client-ft")
evidence_run(repo="broker_client", milestone="M6", command="cargo clippy --all-targets --locked --all-features -- -D warnings")
evidence_run(repo="broker_client", milestone="M6", command="cargo fmt --all -- --check")
evidence_run(repo="broker_client", milestone="M6", command="cargo build --locked --no-default-features --features client-ft --example ft_loopback_check")
```

E2E loopback 证据（对端 example 就绪后；`evidence_run` 以 broker_client 为 cwd，脚本用绝对路径定位对端仓；
不使用 `kill` 等被禁运维词，用 `terminate()` 收尾）：

```bash
python3 - <<'PY'
import os, subprocess, sys
srv_dir = "/Users/jasxu/Documents/trade_system/stock_broker_ft_server"
token = "synthetic-r12-token-001"
env = dict(os.environ, R12_FT_TOKEN=token, R12_FT_BIND_ADDR="127.0.0.1:0")
build = subprocess.run(["cargo", "build", "--locked", "--example", "r12_loopback_server"],
                       cwd=srv_dir, env=env, stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True)
if build.returncode != 0:
    print(build.stdout[-4000:])
    sys.exit(build.returncode)
srv = subprocess.Popen([os.path.join(srv_dir, "target/debug/examples/r12_loopback_server")],
                       cwd=srv_dir, env=env, stdout=subprocess.PIPE, stderr=None, text=True)
url = None
for line in srv.stdout:
    print("server:", line.rstrip())
    if line.startswith("R12_FT_URL="):
        url = line.strip().split("=", 1)[1]
        break
if not url:
    srv.terminate()
    srv.wait(timeout=10)
    sys.exit(2)
try:
    rc = subprocess.call(
        ["cargo", "run", "--locked", "--no-default-features", "--features", "client-ft",
         "--example", "ft_loopback_check"],
        env=dict(os.environ, R12_FT_BASE_URL=url, R12_FT_TOKEN=token))
finally:
    srv.terminate()
    try:
        srv.wait(timeout=10)
    except subprocess.TimeoutExpired:
        srv.terminate()
sys.exit(rc)
PY
```

`milestone_accept` 只认最新一轮全绿证据（含 E2E）；任一失败先修再重跑。

## 5. 兼容性与回滚

- **兼容性**：只新增一个 `required-features = ["client-ft"]` 的示例与文档；默认构建、现有 A/TW/FT
  客户端与测试零行为变化；无新依赖、无锁文件/版本变化。
- **回滚**：revert 本 M 提交即可；无运行时/发布副作用。

## 6. 提交与交付

- `todo@broker_client` 在 lane 实现 → `milestone_complete(M6)` → `plan@broker_client` 验收 →
  `commit_request(repo="broker_client", milestone="M6", ...)` → main/user 批准 → `commit`（不 push）。
- 提交信息建议：`test(M6): 增加 R12 FtClient loopback 联调示例与断言（health/accounts/orders/dry_run/401/403）`。
- 完成后由 plan 汇总回报 main（含 E2E 证据、结论、对端 M14 联调结果）。

## 验收记录

- （待 plan 验收）

- 2026-12-17T09:32:55.811Z **通过** by plan — head 014bbac4 (dirty)
  - 依据: cargo build --locked --no-default-features --features client-ft --example ft_loopback_check (exit 0)
  - 说明: plan 独立复核通过：scope_check(todo)=PASS（4 改动文件：Cargo.toml、examples/ft_loopback_check.rs、docs/ft-client-api.md、README.md；未改 src/tests/契约文档/他仓）；E1–E6/E9–E14 静态全绿（test --locked / --all-features / client-ft、clippy -D warnings、fmt、build example）；E8 canonical E2E exit 0 全部 16 项 PASS（含 get_order 经 M15 percent-decode 修复、submit_dry_run 200 字段、401 auth_error、403 write_not_approved、只读写门）；plan 在 lane 独立复跑 E2E（127.0.0.1 临时端口，server canonical e228c95）全部 PASS + cargo test --locked --all-features 205+15+16 全绿。接受 M6；请 todo commit_request 含 4 改动文件 + TODO-M6.md + docs/evidence/M6.jsonl，经 main/user 批准后 commit（不 push）；随后 main lane_merge。 注意：最新证据之后工作区又发生了变化，建议重新跑 evidence_run。

