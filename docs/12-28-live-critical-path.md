# 12-28 实盘准备关键路径与演练接口（D206，2026-12-24 14:20 CST）

> **SUPERSEDED（历史快照，2026-12-31 M20 标注）**：2026-12-24/28 时点的 live 关键路径与 ops-backlog 计划快照，保留原文不删改；后续事实已变化（0.5.0 已于 2026-12-31 发布、M14/M16/M17/M19 已提交、M15 仍 blocked）。当前状态见 [`PLAN.md`](../PLAN.md)、[`docs/index.md`](index.md) 与 [`release-0.5.0.md`](release-0.5.0.md)。
> last_verified: 2026-12-31（代码基线 `142cc76`（其后仅 docs-only 提交，HEAD 以 `git log -1` 为准）；校验：`git log -1` + `PLAN.md` 状态；历史快照，未改写原文）
>
> 依据：D206（用户 14:20 CST「12-28 实盘继续推进，不要暂停」；D174/D176/D188 paused 口径作废；
> 准备 ≠ 现在下真钱，真实账户启用/实盘下单/参数切换仍须用户最终批准；不改服务端 live gate、不打印凭证、
> 不部署——部署走 ops_request → 批准 → ops_apply）。
> 输入事实：broker_client 当前 HEAD `9f1fc7b8`（2026-12-28，M12 已合并；M1–M13 已交付；M13 = A 股
> DCA 驻留 mock 客户端）。本文件为 12-28 live 关键路径与 ops-backlog 清单。
>
> **2026-12-28 14:52 CST 恢复**：用户指示「继续推进A股和台股的定投」，D228 暂停解除、D206 准备 lane 恢复；
> 14:22 CST `scope_check(M12)` PASS 并启动 test red lane `broker_client-M12-958652`（纯 wiremock/非真钱）。
> 滚动 ETA：red handoff 15:30 → green 17:15 → verify 17:45 → accept+commit_request 18:00（底线 18:30 CST）。
> 只读盘点新增缺口：TW real wire 用 `filled_qty`/`remaining_qty` 等顶层字段（非 `filled_quantity`）；
> M12 不含 A `sync_order`/`fills[]`/`reconcile`/`health.live_gate` 与驻留 mock scoped cancel/replace
> （后继提案 M14/M15）；ft_slicing 仍固定 `broker_client 0.4.2`。真实账户/live gate/参数仍未批准，保持关闭。
>
> **2026-12-28 M12 实现 + verify GREEN + plan accept（14:52）→ 已合并 canonical `9f1fc7b8`（merge lane 单 commit `fd24729f`，parent `9115592`；E1–E22；lane released）**：
> - T1 live 写门禁默认关：`AClient`/`TwClient` 新增 `with_live_writes(bool)`（默认 `false`）、
>   `with_live_approval(impl Into<String>)`、`live_write_gate_open() -> bool`（需 live_writes 为真且
>   approval id trim 后非空）；拒绝返回 `Error::InvalidRequest`（消息含 `live write gate` 与 `approval`）且
>   **零 HTTP**。A live submit（`!mock && !dry_run`）与全部 cancel/replace（含 replace `dry_run`）需 gate；
>   mock / dry-run / `submit_mock_order` 不受限。TW `submit_stock_order`（含 cancel/replace）仅
>   `mock == Some(true)` 始终允许，其余需 gate；mock 账户管理端点不受影响。`with_mock_only(true)` 旧拒绝
>   优先且行为不变（消息含 `mock-only`）。
> - T2 A `Order::{is_partially_filled, filled_quantity_value, remaining_quantity, filled_delta}` 与
>   TW `TwOrderState`（9 状态 `parse`/`is_final`/`is_partially_filled`/`is_working`）+
>   `OrderRecord::{state,is_final,is_partially_filled,filled_quantity_value,remaining_quantity,filled_delta}`；
>   `OrderRecord` 顶层 `filled_quantity`/`filled_qty` 双读（显式字段优先，回退 `filled_qty`；嵌套
>   `request`/`data` 与 `remaining_qty`/`is_final`/`status_semantic` 等保留在 `extra`）。全部边界
>   fail-closed（缺失/负/NaN/∞/回退/超量 → `None`/`false`，不伪造余量/增量）。
> - T3 统一错误分级：`ErrorClass` 13 类 + `as_str`；`Error::{class,is_retryable,is_ambiguous,is_definite}`
>   （`Api` 优先 code、回退 status；`is_retryable` 按 class，既有 GET 重试语义保持；写 POST 永不自动重试）。
> - T4 wiremock 覆盖 A replace 新键 `-replaced`/mock replace 400、TW 单字段 replace/
>   `REPLACE_BOTH_FIELDS_UNSUPPORTED` 400、A/TW panic/resume/health/health_live 只读 preflight 与错误分级。
> - 验证：`cargo test --locked --test live_readiness`（31 passed）、`cargo test --locked --all-features`、
>   `cargo test --locked`、`clippy -D warnings`、`fmt --check` 全绿；未改版本/CHANGELOG/Cargo.lock/他仓；
>   未真钱/未部署/未 push。真实账户启用仍待用户最终批准。
>
> **2026-12-28 收尾与 14:45–14:46 新决定（main 转 proxy/user）**：
> - **台股 00635U 5 股实盘测试单**：用户批准；定 **12-29 09:00–09:30 CST** 零股窗；前置（12-29 08:45 CST 前
>   完成 VPS 部署 main HEAD、600 subaccounts 1:1:1、临时 live gate、一次受控 PROD 登录/演练、临时
>   `[risk]` 限制、余额只读、Tier 0 残余接受；fail-closed；ops 执行，proxy 预批 routine ops）。
>   **Tier 0 走 ops 直调 VPS HTTP（broker_client 非硬依赖）**；如后续经 TwClient，须 M12 live 写门禁默认关
>   + 明确批准 + `with_live_writes(true)`/非空 approval。
> - **A 股 512690/159707**：用户批 **先 12-29–31 模拟（ft_slicing M45/M48）后**再报实盘审批；默认参数
>   200 股/腿 + 1 母单/日（D176）；参数/真实账户/上限/窗口须用户最终批准；`live_enabled=false` 保持。
> - **broker_client 0.5.0 供 ft_slicing 暂用本地 path 依赖**（`../broker_client`，按 canonical SHA 记录，
>   **不 crates.io publish**）；M12 合并后再定 0.5.0 版本/CHANGELOG（BC-L7 仍用户决定 tag/publish）。
> - **a_server 已立 M20**（mock 驻留单原子 scope cancel/replace 契约，代理 14:40 决定；排期 12-29 12:30
>   起，M18 合入后；仅离线/mock），对应本仓 **M15** 草案；**M14** 只依赖 a_server M18 B3/B4，不依赖 M20。
> - **M14/M15 草案已写**（`TODO-M14.md`/`TODO-M15.md`，frontmatter `status: planned`；**不 claim/spawn 实现**，
>   待 main 确认 + 服务端契约落地后由 plan 转 `todo_ready`）。
> - live 写门禁默认关保持不放宽；不真钱/不部署/不 push。

## 1. 12-28 live 关键路径（owner / ETA / 缺口 / 依赖 / 验收 / 回滚）

| # | 关键路径项 | owner | ETA（2026-12-24 CST） | 现状/缺口 | 依赖 | 验收 | 回滚 |
|---|---|---|---|---|---|---|---|
| 1 | 两端 typed cancel/replace/部分成交/查询（A+TW） | plan@broker_client / todo@broker_client | M12 立项 14:40；red lane 15:00；green 16:30；verify+accept+commit_request 17:30（最晚 20:00） | AClient 已有 cancel_order/replace_order（先撤后下/mock replace 400）；TwClient 已有 cancel_order/replace_price/replace_quantity（不同时改价量）；**缺口**：A/TW 部分成交/余量/增量 helper、状态 fail-closed 映射、同口径 typed 回归 | a_server M16 is_final（已合）；tw_server 状态枚举（PENDING/SUBMITTED/ACCEPTED/PARTIALLY_FILLED/FILLED/CANCELLED/REJECTED/FAILED/NEED_MANUAL_REVIEW）；M11 模式复用 | `tests/live_readiness.rs` wiremock：A/TW 状态/部分成交/余量/增量矩阵（A live Filled=在途/部成、Confirmed 终态、mock Filled 终态；TW 全状态）、cancel/replace 请求字节/错误映射/既有 golden 不回归 | 仅 additive 方法/字段；revert 本 M commit |
| 2 | 实盘写门禁默认关（live/真实账户未批准拒绝） | plan@broker_client / todo@broker_client | 随 M12（15:00–17:30） | AClient 仅 `with_mock_only`（默认 false，未默认关 live）；TwClient 无客户端写门；FtClient `allow_writes=false` 已有 | D206；不改服务端 live gate | 默认构造下 A/TW live/真实账户写（non-mock submit、cancel、replace）**零 HTTP** 返回 `Error::InvalidRequest`；需显式 `with_live_writes(true)` + 非空 approval id；mock/dry-run 仍允许；负例/回归全覆盖 | 默认关 fail-closed；revert commit 即回旧行为；服务端 live gate 不改 |
| 3 | broker_a/broker_tw 协议兼容 + 错误分级 | plan@broker_client / todo@broker_client | 随 M12（15:00–17:30） | 统一 `ErrorClass`（validation/authentication/permission/not_found/idempotency_conflict/limit_exceeded/route_error/rate_limited/server_error/timeout/transport/decode/unknown）+ `is_retryable`/`is_ambiguous`/`is_definite`；写请求不自动重试/不换键；A replace 非原子（新键 `-replaced`）/TW 单字段 replace/replace 400 同时改价量；文档化 mock vs live 语义 | a_server/tw_server 端点契约；M10/M11 文档 | wiremock 错误分级矩阵（400/401/403/404/409/422/429/5xx/timeout/transport/decode）；请求字节/幂等/无自动重试断言；`docs/a-client-api.md`/`docs/tw-client-api.md` 更新 | 仅客户端映射+文档；消费仓未升级前行为不变；revert commit |
| 4 | 审批与回滚演练接口 | plan@broker_client（客户端接口）+ plan@infra/ops（执行） | 接口随 M12；演练窗口 12-26/27（ops_request 另批） | A `panic/reason`+`resume`+`health_live`、TW `panic`+`resume`+`health` 已有；补 typed live gate 状态查询（`live_write_gate_open()`）与审批缺失拒绝测试；演练脚本/runbook 归 ops | 用户最终批准；ops 审批；a_server/tw_server 控制端点 | 单测/wiremock：审批缺失/空白拒绝、panic/resume typed 调用与错误映射、health/health_live 只读 preflight；ops 演练证据单独归档（本仓不部署） | 不改服务/配置；客户端回滚=revert commit；服务端回滚走 ops rollback（ops_request） |
| 5 | mock/wiremock/回归 + 消费方 pin | plan@broker_client | 17:30 前同批 | ex_monitor/ft_slicing/console 的 pin/适配另立里程碑（不改他仓）；本仓全量测试/clippy/fmt/scope | 仓内自测；不联网不真钱 | `cargo test --locked --all-features`、`cargo test --locked`、`cargo clippy --locked --all-targets --all-features -- -D warnings`、`cargo fmt --all -- --check`、`scope_check` PASS | revert 本 M commit；不 push/不发版/不部署 |

## 2. broker_client `ops-backlog`（12-28 live 准备仓内待办）

| ID | 事项 | 状态 | 依赖/备注 |
|---|---|---|---|
| BC-L1 | A/TW 客户端 live 写门禁默认关（`with_live_writes` + approval id；mock/dry-run 例外） | **M12 已合并 canonical `9f1fc7b8`**（E1–E22；lane released） | D206；不改服务端 live gate；TW cancel 在 gate 关闭时被客户端拒（紧急撤单由 ops/直连 HTTP，取舍待 main/用户确认） |
| BC-L2 | A/TW typed 部分成交/余量/增量 helper + 状态 fail-closed | **M12 已合并 canonical `9f1fc7b8`**（含 TW 真实 wire `filled_qty` 双读） | 复用 M10 A `is_final` / M11 `FtOrderState` 模式；`OrderRecord` 双读 `filled_quantity`/`filled_qty` 并保留嵌套 `request`/`data` 于 `extra` |
| BC-L3 | 统一错误分级（`ErrorClass`/retryable/ambiguous/definite） | **M12 已合并 canonical `9f1fc7b8`** | 写请求不自动重试/不换键；既有 `Error::is_retryable` GET 重试语义不回归（`Api` code 优先、status 回退） |
| BC-L4 | 协议兼容回归（A replace 非原子/ TW 单字段 replace/ 错误体/幂等） | **M12 已合并 canonical `9f1fc7b8`**（wiremock） | wiremock/fixture；不连真服务 |
| BC-L5 | 审批/回滚演练接口与只读 preflight（panic/resume/health/health_live） | 客户端接口 **M12 已合并**；演练 ops_request 另批 | 真实账户启用须用户最终批准；00635U 12-29 09:00–09:30 CST 测试单走 ops 直调 VPS HTTP |
| BC-L6 | 消费方 pin/适配（ex_monitor/ft_slicing/console） | 另立（他仓）；proxy 14:40 决定：ft_slicing 暂用本地 path 依赖 `../broker_client`（按 canonical SHA 记录，不 crates.io publish） | M12 合并后各仓自行升级；pin/版本由 main/user 协调 |
| BC-L7 | 版本/发布（0.5.x tag/publish） | **用户 item 121 已批准 `broker_client 0.5.0` 发布（2026-12-31）**；tag/push/`cargo publish` 由用户本人执行（尚未执行）；agent/main 不执行；范围与命令见 `docs/release-0.5.0.md`（M10–M14 已在 0.5.0 内；M18 材料收口） | 发布后回填/下游 pin 另批（§7） |
| BC-L8 | A live typed 后续：`sync_order`/`fills[]`/`reconcile`/`health.live_gate` | **M14 accepted/committed `ebdaae6b`**（TODO accept `0c50df00`；`tests/live_followup.rs` 33 passed；E1–E5；无 TDD lane；2026-12-30 合入 canonical，不 push/不部署） | a_server M18 契约（`docs/live-20261228-contract.md`）；后续 M16（T3）对齐 a_server M27–M29 reconcile coverage / sync `evidence`（12-31 另批） |
| BC-L9 | A 驻留 mock scoped cancel/replace | **M15 planned — blocked-by a_server M20（延后；a_server M20 仍 `planned`/未交付；不 claim/spawn）** | a_server M20 原子 scope cancel/replace 契约落地/验收后由 main 确认再转 todo_ready；M13 阻塞记录 |

## 3. 安全边界（硬规则）

- 准备 ≠ 现在下真钱：本仓仅本地 wiremock/fixture 单测与文档；**不连接真实账户/非凸/券商、不打印凭证、不部署、
  不 push/tag/publish**；不改服务端 live gate / live_enabled / PAUSE / ARM。
- 12-28 真实启用/实盘下单/参数切换须用户最终明确批准（D206）；生产部署与演练操作走
  `ops_request → 批准 → ops_apply`（ops@infra）。
- 写请求（A/TW/Ft submit/cancel/replace）永不自动重试/换键/降级；错误不确定（Timeout/Transport/Decode/5xx）
  标为 ambiguous，由调用方按原键查询对账。
