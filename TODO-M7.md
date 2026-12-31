---
sha: 2ebed52d02bb039c9c17a09adc81fb1e0f4ff92a
status: accepted
tdd: true
---

# TODO-M7: `FtClient` 补全（`route_key` + 幂等回放/错误映射）+ 0.5.0 发布准备

> **SUPERSEDED（历史归档，2026-12-31 M20 标注）**：本里程碑已验收/已提交；本文件仅作历史记录（内容不删改），现行里程碑进展见 [PLAN.md](PLAN.md) 与 [docs/index.md](docs/index.md)。

> 对应 PLAN：`PLAN.md` §5/§6 M7　状态：todo_ready（待实现）
> 程序阶段：P1　事实基准：2026-12-22（HEAD `c3604654`，`broker_client 0.4.2`；`stock_broker_ft_server` M8/M13/M15）
> 决策依据：M6 留 `route_key` 给 M7（PLAN M6/`docs/ft-client-contract.md` §3.7/§6）；M8 已合（`c3604654`，
> 0.5.0 含 M8 A 侧新增）；main 2026-12-22 `msg-20261222-906314-bwae` 要求回填 M8 收口 + M7 状态。
> 执行者：`todo@broker_client`　验收：`plan@broker_client` / main
> 契约事实源：`docs/ft-client-contract.md`（plan 只读）；`stock_broker_ft_server` `src/http.rs`
> （`resolve_submit_route` / strict `route_key`）与 `docs/architecture.md` M13。
> 发布边界：agent 只做本地改动 + 检查；**永不 push、不打 tag、不 `cargo publish`**——由用户执行。

## 0. 边界

**做什么**：
1. `FtClient` 增 `route_key` 提交面（非破坏增量）：
   - `pub async fn submit_order_routed(&self, route_key: &str, request: &SubmitOrderRequest) -> Result<SubmitOrderResponse>`：
     - `route_key.trim().is_empty()` → `Error::InvalidRequest`，**零 HTTP**；
     - 写门同 `submit_order`：`!request.dry_run && !self.allow_writes` → `Error::InvalidRequest`，零 HTTP；
       `dry_run=true` 始终可调；
     - `POST /v1/orders?route_key=<encode_query_value(route_key.trim())>`（**不发 `account`**）；
     - 正常返回 typed `SubmitOrderResponse`（`replayed`/`result.*`/`extra` 已有类型）。
   - 既有 `submit_order(account, request)` / `cancel_order` 签名、行为、请求字节逐字节不变。
2. 幂等回放/错误映射契约测试（wiremock，`tests/ft_client.rs` 或新增 `tests/ft_route_key.rs`）：
   - `submit_order_routed` 请求路径/查询串（`route_key` percent-encode）/请求体逐字段；`route_key` 空/空白零 HTTP；
     默认只读客户端 `dry_run=false` 零 HTTP；`with_allow_writes(true)` 才发；`dry_run=true` 默认客户端可发；
   - 响应：`replayed:true` 回放解析；`submit_order`（account）路径不变；
   - 错误映射：422 `route_error`、422 `limit_exceeded`、409 `idempotency_conflict`、403 `write_not_approved`
     → `Error::Api { code, status, message, .. }`（非 2xx 无法解析体 → `Error::Http`）。
3. 文档：`docs/ft-client-api.md` 方法路由表增 `submit_order_routed`（`POST /v1/orders?route_key=`），
   错误处理表补 `replayed` 幂等回放语义与 `route_error`/`limit_exceeded`/409 说明；`README.md` 增简短示例；
   顶部「0.5.0 尚未发布 / M8/M13 服务端未部署」注记更新为发布准备状态（不承诺已发布）。
4. 0.5.0 发布准备：
   - `Cargo.toml` `version = "0.5.0"`；`Cargo.lock` 仅 `broker_client` 版本更新（不升级其它依赖）；
   - `CHANGELOG.md` `[Unreleased]` → `[0.5.0] - 2026-12-22`（包含 M8 Added 条目 + M7 Added/Changed；去掉
     「0.5.0 尚未发布」注记）；
   - 发布前检查：`cargo test --locked --all-features`、`cargo test --locked`、clippy、fmt、
     `cargo package --list --allow-dirty`（确认不含 `.claude/`、`.mcp.json`、`.mpt-root`、`.mpt-lane.json`、
     `docs/evidence` 之外的意外文件/凭证）、`cargo publish --dry-run --locked --allow-dirty`（须走到
     dry-run 提示，不真发布）。

**不做什么**：
- 不改 `stock_broker_ft_server` / `ft_slicing` / `console` / 他仓；不改 `docs/ft-client-contract.md`（plan 事实源，
  todo 只读）；不改 `src/client/a/**`、`src/client/tw/**`、统一 `types`/trait；不改 `examples/ft_loopback_check.rs`
  的既有断言（如加 route_key 示例需可选且不改既有输出/PASS 项，默认不做）。
- 不新增依赖；不 `git tag`/`git push`/`cargo publish`/`cargo yank`；不联网写/不用真实凭证/不连真实非凸；
  不部署；不改 `ft_slicing` 的 0.4.2 pin（发布后由 ft_slicing 自己改）。
- 不做 `trades`（ft_server 无 `/v1/trades` 路由）、`/v1/stream` WS、`/v1/status`、`/v1/export`；不做
  `stock_broker_ft_server` 只读虚拟子账户/母单子单端点（待对端契约）。

### 0.1 影响文件

- **影响文件**：
  - `src/client/ft/mod.rs`
  - `tests/ft_client.rs`（或新增 `tests/ft_route_key.rs`）
  - `docs/ft-client-api.md`
  - `README.md`
  - `CHANGELOG.md`
  - `Cargo.toml`
  - `Cargo.lock`

> 若需清单外文件先停下问 plan。`docs/evidence/M7.jsonl` 由 workflow 机器管理，不手写。
- **测试命令**：`cargo test --locked --all-features`
- **回归命令**：`cargo test --locked --all-features && cargo clippy --locked --all-targets --all-features -- -D warnings && cargo fmt --all -- --check`（`lane_merge` 合并后运行）

## 1. 任务

### T1 — `FtClient::submit_order_routed`

- [ ] 新增 `submit_order_routed(&self, route_key: &str, request: &SubmitOrderRequest) -> Result<SubmitOrderResponse>`：
      空/空白 route_key 与只读写门（`dry_run=false && !allow_writes`）→ `InvalidRequest` 零 HTTP；
      否则 `POST /v1/orders?route_key=<encode_query_value(route_key.trim())>`；不发送 `account`。
- [ ] 不改变 `submit_order(account, request)` 与 `cancel_order` 的签名/行为/请求字节。

### T2 — 幂等回放/错误映射测试（wiremock）

- [ ] `submit_order_routed`：路径/查询串/请求体断言；空 route_key、只读写门零 HTTP；`dry_run=true` 可调；
      `with_allow_writes(true)` + `dry_run=false` 发送；`replayed:true` 解析。
- [ ] 错误映射：422 `route_error`、422 `limit_exceeded`、409 `idempotency_conflict`、403 `write_not_approved`
      → `Error::Api`；既有 account 路径测试全绿。

### T3 — 0.5.0 版本与 CHANGELOG

- [ ] `Cargo.toml` `version = "0.5.0"`；`Cargo.lock` 仅 `broker_client` 版本更新（无其他依赖变动）。
- [ ] `CHANGELOG.md` `[Unreleased]` → `[0.5.0] - 2026-12-22`（含 M8 + M7 条目）。

### T4 — 文档与发布前检查

- [ ] `docs/ft-client-api.md`：方法路由表（`submit_order_routed`）、错误处理（`route_error`/`limit_exceeded`/409/
      `replayed`）、版本注记（0.5.0 发布准备，未 tag/publish）；`README.md` 示例。
- [ ] `cargo package --list --allow-dirty` 检查；`cargo publish --dry-run --locked --allow-dirty` 成功 dry-run；
      **不执行**真 publish/tag/push。

## 验收标准

- [x] `cargo test --locked --all-features` 全绿（含新增 route_key/幂等/错误映射用例）
- [x] `cargo test --locked` 全绿
- [x] `cargo clippy --locked --all-targets --all-features -- -D warnings` exit 0
- [x] `cargo fmt --all -- --check` exit 0
- [x] `submit_order_routed`：空 route_key/只读写门零 HTTP；请求发 `?route_key=` 不发 `account`；既有 `submit_order` 请求字节不变
- [x] `replayed:true` 与 409/422/403 错误映射测试通过
- [x] `Cargo.toml`/`Cargo.lock` 版本 0.5.0（仅 broker_client）；`CHANGELOG` `[0.5.0] - 2026-12-22` 含 M8+M7；无新依赖
- [x] `cargo package --list` 不含 `.claude/`、`.mcp.json`、`.mpt-root`、`.mpt-lane.json`；`cargo publish --dry-run` 成功（未真发）
- [x] 未改清单外文件（`scope_check` PASS）；未 tag/push/publish

## 4. 证据命令（`evidence_run(M7)`）

```bash
cargo test --locked --all-features
cargo test --locked
cargo clippy --locked --all-targets --all-features -- -D warnings
cargo fmt --all -- --check
cargo package --list --allow-dirty
cargo publish --dry-run --locked --allow-dirty
git diff --stat c3604654..HEAD   # 核对影响文件
```

## 5. 兼容性与回滚

- 兼容：仅新增 `submit_order_routed` + 文档/版本号；默认行为零变化；0.5.0 向后兼容 0.4.2（A 侧新增为
  非破坏增量，见 M8）。
- 回滚：发布前 revert 本 M 提交即可；若已由用户发布 0.5.0，回滚 `Cargo.toml` 并发布下一 patch 由用户决定。

## 6. 提交与交付

- `todo@broker_client` 在 lane 实现 → `milestone_complete(M7)` → `plan@broker_client` 验收 →
  `commit_request(repo="broker_client", milestone="M7", ...)` → main/user 批准 → `commit`（不 push）。
- 发布（tag/push/`cargo publish`）由用户执行；发布后 `ft_slicing` M44 等消费仓改 pin。

## 验收记录

- 2026-12-22T13:18:26.769Z **通过** by plan — head 2ebed52d (dirty)
  - 依据: git diff --stat c3604654..HEAD (exit 0)
  - 说明: plan 验收：verify E13-E19 全 exit 0（test all-features 205+、default 180、clippy、fmt、package --list 59 文件无敏感项、publish --dry-run abort 未真发）；submit_order_routed 实现/测试/文档/版本 0.5.0 符合 TODO-M7；tests/ft_route_key.rs 的 rustfmt-only 重基线已按 Q-broker_client-M7-001 选项 A 经 handoff_note 接受并写入 handoff 已接受变更。未 tag/push/publish。

