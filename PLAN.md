# PLAN: broker_client — A/TW 客户端契约对齐

> last_verified: 2027-01-02（代码基线 `78d2a066`；HEAD 以 `git log -1` 为准；校验：`git log -1` + mpt `status` / 本文件 §5–§6；0.5.0 已于 2026-12-31 发布，M1–M27 已验收/已提交（27/27；M22–M26 docs-only 已收口，最新收口 M27（`83bc7417`，2027-01-02）；M15 已收口（`639dd669`，merge）；mpt status 27/27））
> 版本：v0.4.x → v0.5.0（**0.5.0 已于 2026-12-31 发布**：crates.io 0.5.0 / tag `v0.5.0` → `38ee702`；见 `docs/release-0.5.0.md` §5）　日期：2026-12-22　作者：plan@broker_client
> 程序阶段：P1　状态：active
> 契约：`broker-http-v1` @ `stock_broker_a_server@v0.4.1`（pinned_sha 4abff1f；v0.4.2 未打 tag，pin 由 main/user 决定）
> TW 事实基准：`stock_broker_tw_server@v0.1.10`
> 文档索引真源：`docs/index.md`（事实优先级：代码/git/线上实测 > 文档）

## 1. 目标

把 Rust 异步客户端库 `broker_client` 对齐到 `stock_broker_a_server` / `stock_broker_tw_server` 的当前接口，
在保持**非破坏、不影响 live**的前提下补齐类型化字段与统一抽象。

## 2. 非目标

- 不改行情/策略；不动 live；不部署。
- 不改 server / 协议 / TW schema；`stock_broker_tw_server` 只做回归。
- M1–M3 不 bump `Cargo.toml` 版本、不打 tag、不改 `program.yaml` 契约 pin；**M4 仅做 0.4.2 发布准备**
  （版本号、CHANGELOG、打包/发布前检查）；commit/tag/push/`cargo publish` 仍由用户执行（agent 不做）。
- M1/M2 不做全量 parity；**M3 专项做 A 客户端全量接入审计后的补缺**（见 `docs/a-client-coverage-audit.md`），
  仍不含 TW、不含 server 侧改动。
- M7 provisional 前向埋点（`decision_ms`/`quote_*`/`submit_*`/`book_*` 等）与未写入
  `docs/api.md` 的 `GET /v1/config`、`orders?start/end` 不在 M3 范围。

## 3. 前置条件与依赖

- 契约版本 / pinned SHA：`broker-http-v1` = `stock_broker_a_server@v0.4.1`；A server 现为 0.4.2（未打 tag）。
- 其他仓的依赖：`ex_monitor` / `stock_broker_a_server` 使用本库，接口保持向后兼容。
- 已交付基线：0.4.1（`release/v0.4.1`，`e3a09d9` / `f9da621` / `c579360`）已实现 2026-09 那轮 mock/ap_code/统一 trait/新事件；
  该轮 TODO 已归档到 `docs/archive/m1-delivered-2026-09-mock-adaptation.md`。

## 4. 不可违反的约束

- 现有方法签名语义、写操作重试策略不变；新增字段一律 `Option` + `skip_serializing_if`。
- 不携带新字段时请求体与 0.4.1 **逐字节一致**。
- TW server 0.1.10 只做回归，不引入新 schema。

## 5. 里程碑总览

| M | 名称 | 目标 | 验收 | 依赖 |
|---|---|---|---|---|
| M1 | 适配 A / TW server 最新一轮更新（A 0.4.2 多账户归因） | `Order.account` 类型化；统一 `init_mock_account` 尊重 `account`；trait 按名读模拟账户；文档/测试 | 见 `TODO-M1.md` §3 | 0.4.1 基线 |
| M2 | A 股字段契约对齐（B6）+ 多账户回归 | A 响应类型按 server 真实 JSON 名/语义映射（资金/持仓/订单/盈亏/状态）；parity 表；回归 M1 多账户 | 见 `TODO-M2.md` §5 | M1 已验收（f3e5c9e） |
| M3 | A 客户端全量接入补齐 | 补 `/v1/health/live`、M12 health 分层诊断类型化、`Transaction` 字段对齐、订单 `failure`/生命周期字段类型化；契约测试 + README mock 示例 | 见 `TODO-M3.md` §5 | M2 已验收（f3e5c9e）；审计见 `docs/a-client-coverage-audit.md` |
| M4 | 0.4.2 发布准备（版本 / CHANGELOG / 打包检查） | `Cargo.toml`/`Cargo.lock` 版本 **0.4.2**；`CHANGELOG` `[Unreleased]` → `[0.4.2] - 2026-12-16`；纳入未跟踪的 `docs/agent-questions.md`；`cargo test --locked`、clippy、fmt、`cargo package --list`、`cargo publish --dry-run` 全绿 | 见 `TODO-M4.md` §3 | M1/M2/M3 已验收/提交（a8b1a34）；解锁 `ft_slicing` M8 |
| M5 | `FtClient` 最小骨架（`client-ft`：非凸仿真盘 loopback HTTP 8789） | `client-ft` feature（默认关闭）；`ClientConfig::ft_default()`；`FtClient` 实现 `BrokerClient` trait；typed 模型 + health/accounts/positions/orders/order/submit_order(dry-run+写门)/cancel_order；wiremock 测试；契约/README 文档；默认只读 `allow_writes=false` | 见 `TODO-M5.md` §3 | Q-stock_broker_ft_server-006=A（main 2026-12-17）；**依赖 stock_broker_ft_server M8 HTTP 服务端（未实现，M5 不联调真服务）** |
| M6 | R12 跨服务 loopback 联调（`FtClient` ↔ `stock_broker_ft_server` M8/M13 HTTP 服务端） | 新增 `examples/ft_loopback_check.rs`（feature `client-ft`），对 `stock_broker_ft_server` 的 `examples/r12_loopback_server.rs` 本地 loopback 校验 health/accounts/account/positions/list_orders/get_order、dry_run 提交（result=SUBMIT_OUTCOME_UNSPECIFIED/dry_run/dry_run/0/0/CURRENCY_CNY）、401 `auth_error`、403 `write_not_approved` 映射与默认只读写门；合成样本 sim-alpha / C-R12-001 / 515220.XSHG BUY 100@1.204 / cash 5000 CNY；文档 + 本地联调证据 | 见 `TODO-M6.md` §3；**已验收/已提交**（feature `404ccfe`；merge `8d4ff98`；E8 E2E 16/16 PASS；E9–E14 全绿） | M5 已提交（2d8943e）；`stock_broker_ft_server` M8/M13/M14/M15 已提交（未部署）；main 2026-12-17 R12 任务；无新依赖/不联网/无真实凭证 |
| M7 | `FtClient` 补全（`route_key` 提交 + 幂等回放/错误映射）+ 0.5.0 发布准备 | `FtClient::submit_order_routed(route_key, request)`（`POST /v1/orders?route_key=`，同一写门/零 HTTP 校验，422 `route_error`/`limit_exceeded`、409、403、`replayed` 映射）；幂等回放/错误语义测试与 `docs/ft-client-api.md`/`README` 更新；`Cargo.toml`/`Cargo.lock` **0.5.0**、`CHANGELOG` `[Unreleased]`→`[0.5.0] - 2026-12-22`、`cargo package --list`、`cargo publish --dry-run` 全通过（不真 publish/tag/push） | 见 `TODO-M7.md` 验收标准 | M6 已验收/提交（014bbac/3f8a15a）；M8 已合并（c3604654）；**0.5.0 含 M8 A 侧新增**，供 `ft_slicing` M44 / console M52 消费（当前 `ft_slicing` pin 0.4.2，发布后由消费仓改 pin）；`trades` 不做（ft_server 无 `/v1/trades`）；ft_server 只读子账户 API 契约待定（另 M） |
| M8 | broker-a 模拟盘执行 + 只读账户视图（typed client；D165/Q-root-113=A + Q-root-114=A） | 仅客户端、非破坏增量：`AClient` mock-only 安全模式（`with_mock_only` 默认关，开启后拒绝任何 `mock!=Some(true)` 写请求且零 HTTP）+ `submit_mock_order` typed 便捷入口（校验 client_order_id/account 字符集/价格数量）；幂等查询 `find_order`（404→None）+ `list_orders_query`（status/start/end 过滤；本地记录，不发 `type`）+ `list_mock_accounts`（`GET /v1/mock/accounts`，M15 T2 契约）；只读账户视图 `BrokerAAccountKind::{Live,Mock}` + `BrokerAAccountView`（显式实盘/模拟标识、账户名/掩码、现金/持仓、健康与 halted/live_enabled、as_of；不暴露 token/Cookie/raw/敏感物理账号）；wiremock 契约测试 + 文档 | 见 `TODO-M8.md` 验收标准；**已验收/已提交/已合并**（feature `de87dc21`；merge `c3604654`；TDD red→green→verify 全绿 E1–E9；lane released） | D165（root `4a37d86` Q-root-113=A 定投拆单 broker-a 模拟盘；Q-root-114=A console 只读展示 broker-a 模拟盘/实盘）；server 契约 `stock_broker_a_server` docs/api.md + M15 `docs/dca-mock-broker-a.md`；不碰 THS 实盘参数、不部署、不真钱 |
| M9 | 0.5.0 发布收尾（docs-only：发布 runbook + CHANGELOG 补 `client-ft`/`FtClient` + 文档一致性） | `docs/release-0.5.0.md` 发布 checklist/runbook（预检结果、用户步骤、权限、yank 回滚、下游 pin 顺序）；`CHANGELOG.md` `[0.5.0]` 补 `client-ft`/`FtClient` 新增条目；`docs/a-client-api.md` 旧注记修正 | 见 `TODO-M9.md` 验收标准 | M7 已合并（`339428ae`）；`docs/release-0.5.0.md` §3 缺口清单 |
| M10 | M13-3（broker_client 侧）：A 股 `Filled`/`Confirmed` typed 状态统一映射 + mock/live 消费方回归（D172；配合 a_server lead） | 消费服务端 additive `is_final`/显式映射（缺失时兼容 fallback）；`a::Order`/统一 `OrderStatus` 显式终态映射（live `Filled`=Working、`Confirmed`=Filled；mock `Filled`=成交终态；中文面板语义不变）；新增 `Order::is_final()` 等 additive API；golden/负例与 mock/live 消费方回归；与 `trading_protocol` 状态枚举差异文档化 | 见 `TODO-M10.md` 验收标准；**accepted/committed**（TODO accept `5abcdb2b`；lane commit `119cd1ca` → merge `e361b455`；E1–E11） | D172（root `3e8b79a`）；plan@stock_broker_a_server lead 联合；M13-1/M13-2 契约为前置参考；首跑优先（08:30–09:40 不跑 cargo/evidence，代码/证据 09:40 后优先 13:30 后）；不改真钱门禁/不改 live/不 push |
| M11 | `FtClient` typed 撤改/部分成交/查询 + 写门/幂等 fail-closed（D188/D176 S1-C 配套；wiremock/fixture） | `FtOrderState` + `OrderUpdate`/`QueryOrderResponse` 状态/部分成交/余量/增量 helper；`ReplaceOrderRequest/Response`、`replace_order`/`replace_order_routed`/`cancel_order_routed`；`allow_writes=false` 零 HTTP 写门；请求校验/409/403/422/5xx 不重试/不自动降级/不换键；S1-C 部分成交与撤改同步 fixture；`Cargo.toml` 仅新增 `[[test]] ft_lifecycle`；文档 `docs/ft-client-contract.md` + `docs/ft-client-api.md` | 见 `TODO-M11.md` 验收标准；**accepted/committed**（TODO accept `5a258b33`；lane commit `00002c16` → merge `7ded5b33`；E1–E13） | D188（root `528dbff`）第 2 项；D176/Q-root-132=A + ft_slicing execution-contract §9.1；并行 ft_server 端点解耦；不网络/不真钱/不部署/不改他仓 |
| M12 | 12-28 实盘准备（D206）——A/TW typed cancel/replace/部分成交 + live 写门禁默认关 + 错误分级 + 协议兼容/演练接口 | A/TW `with_live_writes`（默认 false）/`with_live_approval`/`live_write_gate_open` + live 写零 HTTP 拒绝（mock/dry-run/mock 账户例外，`mock_only` 旧行为保持）；A `Order`/TW `TwOrderState`+`OrderRecord` 部分成交/余量/增量 fail-closed helper；`ErrorClass` + `class/is_retryable/is_ambiguous/is_definite`；A/TW 协议兼容/`panic`/`resume`/`health` 演练回归；`tests/live_readiness.rs` wiremock/fixture；`Cargo.toml` 仅新增 `[[test]] live_readiness`；文档 `docs/12-28-live-critical-path.md` + `docs/a-client-api.md` + `docs/tw-client-api.md` | 见 `TODO-M12.md` 验收标准；**accepted/committed**（TODO accept `dadef091`；lane 单 commit `fd24729f` → merge `9f1fc7b8`；E1–E22；冻结测试 hash `844df24c…`；lane released） | D206 + 2026-12-28 14:52 D228 解除恢复（用户「继续推进A股和台股的定投」）；准备≠现在下真钱/不改服务端 live gate/不打印凭证/不部署；不改他仓/pin/版本；不网络/不真钱 |
| M13 | DCA A 股 M88 客户端依赖（模拟专用） | 保留 canonical 的 M12 E1 驻留受理补丁，在隔离 lane 落地受理、类型化只读回读和具名账户＋标的单次撮合 | 见 `TODO-M13.md`；本地证据、版本和源码 SHA；由 main 审阅；**accepted/committed**（TODO accept `7258edad`；lane commit `d76c169c` → merge `dadef091`；E1–E14） | a_server M17 `3029b0f`；撤单等待服务端原子 mock/account 校验；ft_slicing 0.4.2 pin 保持 |
| M14 | A 股 live typed 后续（`sync_order`/`fills[]`/`reconcile`/`health.live_gate` + 协议兼容） | `AClient::sync_order`（单跳 POST `/v1/orders/{id}/sync`，门禁顺序 `mock_only`→live write gate→COID 全部零 HTTP；回执 fail-closed 校验 `fills[]`/`status_semantic`/`fill_price`/`is_final`/`filled_quantity`，不重试不重定向）、`AClient::reconcile(day)`（只读 GET `/v1/reconcile?day=`，严格公历 `YYYY-MM-DD` 零 HTTP、`ReconcileReport::{is_ok,diffs}` `ok` 缺失/矛盾 fail-closed）、`LiveGateStatus` + `a::Health.live_gate` additive typed、`OrderStatusSemantic` + `Order::status_semantic_kind`（`Order` 字段/`extra` 布局不变）、`OrderFill` 别名 + `src/lib.rs` 重导出、`tests/live_followup.rs`（自动发现，不改 Cargo.toml）+ `docs/a-client-api.md` | 见 `TODO-M14.md` 验收标准；**accepted/committed**（TODO accept `0c50df00`；实现 commit `ebdaae6b`；E1–E5；`tests/live_followup.rs` 33 passed；无 TDD lane（todo 共享工作区）） | a_server M18 已验收/合入（`eb023e7`/`3d82a40`，`docs/live-20261228-contract.md`）；复用 M12；不依赖 M20；m14 已合入 canonical（不 push/不部署） |
| M15 | A 股驻留 mock scoped cancel/replace（a_server M20 已收口 `48ff7ff`；已收口） | `RestingMockScope{account,symbol?,parent_id?}`（精确序列化/校验）＋ `ScopedCancelRequest`/`ScopedReplaceRequest` ＋ `AClient::cancel_resting_mock_order`/`replace_resting_mock_order`（mock-only 必需、显式 account 与 scope.account 一致、single-hop 写不重试不重定向不先 GET、响应 `Order` fail-closed 校验实际返回字段、400 `*_scope_invalid`/409 `*_scope_mismatch`/404 `not_found` 保留 code+status）、`tests/a_mock_resting_scope.rs`（14 用例）+ `docs/a-client-api.md` | 见 `TODO-M15.md` 验收标准；**accepted/committed**（docs 立项 `3981ab08`（approval `ap-myco6q5h-6136a3`）；受验 `3981ab08` → lane `6572b35` → merge `639dd669`；approval `ap-mycpz6ya-ce589a`；TDD red E1 → green E2–E13 → verify E14–E21 全 rc=0；E22 收口断言；Linus 🟢；见 §6 M15） | broker-main item 456（M20 已收口 `48ff7ff`）；M20 成功响应不含 mock/dry_run/mock_execution 字段（事实校正经 broker-main 确认：客户端不可自证 mock/resting，服务端同锁 scope 校验为准）；不改 M13 三入口语义；不改泛用 mock-only 拒绝；不改版本/CHANGELOG/Cargo/他仓；不部署/不 push |
| M18 | 0.5.0 发布材料收口（docs-only：CHANGELOG 补 M10–M14 + PLAN/TODO 状态 + README/契约部署状态修正 + release runbook 用户命令清单） | `CHANGELOG.md` `[0.5.0]` 补 M10–M14 条目（实际合并 sha/内容）；PLAN M10–M15 行与 TODO-M10/M11/M12/M14 正文状态改为 accepted/committed 实际 SHA；M15 标 blocked-by a_server M20；`README.md` / `docs/ft-client-contract.md` / `docs/ft-client-api.md` 去掉 ft_server「尚未部署」旧话（以 infra inventory 事实为准）；`docs/release-0.5.0.md` 范围表补 M10–M14 + 用户本人发布精确命令 checklist + 复跑只读检查；M16/M17 另批（T3/T4）；不改 `src/`/`tests/`/`Cargo.toml`/`Cargo.lock`/版本 | 见 `TODO-M18.md` 验收标准；**accepted/committed**（主提交 `ebdaae6`；docs-only） | M10–M14 已提交（`119cd1ca`/`e361b455`、`00002c16`/`7ded5b33`、`fd24729f`/`9f1fc7b8`、`d76c169c`/`dadef091`、`ebdaae6b`）；用户 item 121 已批准 0.5.0 发布（tag/push/`cargo publish` 由用户本人执行）；不 tag/push/publish |
| M16 | A 股 `reconcile` / `sync_order` 证据 typed 对齐 a_server M27–M29（T3；additive） | `ReconcileEvidence`（`snapshot_age_ms`/`*_available`/`sources_used` 等 + `extra`）+ 新 diff kinds（`broker_activity_unrecorded`/`local_fill_unmatched`/`account_coverage_missing`/`snapshot_stale`；未知 kind 原样保留）；派生 `verified`（默认阈值 `300_000` ms，可配置）/`is_authoritative_ok()`（`is_ok()` 语义不变）；`Order::sync_evidence()`/`recovery_candidates()` typed（`evidence` 仍在 `extra`，旧 payload 兼容、畸形 fail-closed）；`tests/a_reconcile_coverage.rs` + `docs/a-client-api.md` | 见 `TODO-M16.md` 验收标准；**accepted/committed**（merge `16b5835`；lane commit `7bcfc66`） | main@broker 109 定稿（a_server M27 `2e82d2e2` / M28 `d57dc8e7` / M29 `bb3e3d5`，canonical `23565a09`）；仅本地 wiremock；不改既有字段/`is_ok()`/版本/CHANGELOG；不部署/不真钱/不 push |
| M17 | TwClient 只读 live gate / readiness typed（T4；additive） | `TwLiveGateState`（`closed`/`not_approved`/`open` + fail-closed `Blocked`）、`TwReadiness` / `TwSubaccountReadiness` / `TwSubaccountList` / `TwSubaccount`、`TwClient::list_subaccounts()` / `subaccount_readiness(id)`；未知/缺失/`false`(sim) 一律 fail-closed blocked；`ready_for_real_orders`/`config_mode_600`/`live_orders_blocked`/`reasons` 规则；不新增请求字段（请求体逐字节不变）；`tests/tw_readiness.rs` + `docs/tw-client-api.md` | 见 `TODO-M17.md` 验收标准；**accepted/committed**（merge `38ee702`；lane commit `91a07e7`） | main@broker 110 定稿（tw_server M8 `docs/api.md` §12、`subaccounts.py:581-624`、`http.py:1054-1079`；ft-main 核对真源）；仅本地 wiremock；不改既有写入口/版本/CHANGELOG；不部署/不真钱/不 push |
| M19 | 0.5.0 发布后回填（docs-only：release runbook「发布结果」+ README/API 文档状态改 0.5.0 已发布） | `docs/release-0.5.0.md` 追加「发布结果」小节（日期 2026-12-31；crates.io created `2026-12-31T09:07:35Z`、yanked=false、checksum `b068197d…b28042`；tag `v0.5.0` → `38ee702d…`，annotated tag `a550b949`）；`README.md` / `docs/ft-client-api.md` / `docs/a-client-api.md` 状态改为「0.5.0 已发布」；不改源码/Cargo/CHANGELOG | 见 `TODO-M19.md` 验收标准；**accepted/committed**（主提交 `ec622fa`；docs-only） | 用户已完成 0.5.0 发布（crates.io + tag；proxy 17:50 CST 复核 + 本仓 2026-12-31 只读复核一致）；docs-only；不 push/tag/publish |
| M20 | 文档真源收口（docs-only：`docs/index.md` 索引 + `last_verified` + SUPERSEDED 横幅 + README 现状刷新） | 新建 `docs/index.md` 真源表（主题 → 权威文档 → `last_verified` → owner；PLAN=里程碑状态真源、`docs/index.md`=文档索引真源、handoff 冻结、evidence 机器写入、agent-questions 流程记录；历史归档口径；事实优先级 代码/git/线上实测 > 文档）；`README.md`/`PLAN.md`/主题文档头部加 `last_verified`（2026-12-31 + canonical HEAD `ec622fa` + 校验方式 `git rev-parse HEAD` + PLAN 状态）；历史 `TODO-M1..M14/M16..M19` 文首 SUPERSEDED 横幅（保留原位、不删历史；TODO-M15 仍 planned/blocked 不标）；历史快照文档原位 SUPERSEDED（`12-28-live-critical-path.md`、`a-client-coverage-audit.md`、`broker-a-mock-readonly-scoping.md`、`m13-3-a-order-status-mapping.md`）；`README.md` 现状与代码/git 一致并指向 `docs/index.md` | 见 `TODO-M20.md` 验收标准；**accepted/committed**（`TODO-M20.md`；docs-only；Linus 🟢；E1/E2/E3 exit 0；主提交 `afc89933`；approval `ap-mybqcecd-1fa11e`；plan `milestone_accept` force，docs-only 无 TDD lane；不部署/不 push；见 §6 M20） | 2026-12-31 用户指示（audit 连续 4/4 FAIL 文档真源类）+ broker-main 派单 item 275；docs-only；不重开代码 lane；不 push |
| M21 | 第二波代码自查 P1 最小修复（BC-1/BC-2/BC-3/BC-5/BC-6/BC-7；离线 TDD，只改 broker_client） | BC-1 `Cached.cached_at`/`AEvent::QueryCacheHit.cached_at` 兼容 a_server 数值 epoch-ms 与字符串（类型保持 `Option<String>`，数值归一十进制字符串；真实 a_server 响应样本回归）；BC-2 A/TW WS `connect` 用 `config.timeout` 超时 + A 侧 15s text ping/过滤 pong/30s 读空闲 + TW 90s 读空闲，超时发 additive `Unknown{type_name:"_idle_timeout"}` 并重连（不改 a_server）；BC-3 A/TW WS 复用 `ClientConfig.auth_method`（TW 文档注明服务端只认 Bearer）；BC-5 共享 `HttpClient` `.retry(reqwest::retry::never())`；BC-6 共享 `HttpClient` 统一 `redirect::Policy::none()`（写端点不跟随 307/308）；BC-7 live `submit_order` 与 `ReplaceRequest::validate` finite/>0 共享校验（零 HTTP）；`tests/m21_p1_fixes.rs` + `src/client/{a,tw}/ws_test.rs` + `docs/a-client-api.md`/`docs/tw-client-api.md`/`docs/index.md` | 见 `TODO-M21.md` 验收标准；**accepted/committed**（lane commit `6db2e19` → merge `9f31c1a`；approval `ap-mybwirhe-d9a871`；TDD E1 red → E2–E7 green → E8–E16 verify 全 rc=0；Linus 🟢；见 §6 M21） | Proxy 2027-01-01 01:2x CST 裁定（BC-5/BC-6 升 P1 并入；BC-3 顺手修；BC-7 小并入；只合源码不发布 0.5.1；BC-12/13 属 trading_protocol 另立小 M）+ broker-main 同意（msg_c9ec31557eca）；审查报告 `/tmp/broker-code-review-20270101/broker_client_protocols.md`；不发布/不 tag/不 push/不部署/不改他仓 |
| M22 | 文档 `last_verified` 去 HEAD 写死（audit FAIL-1；docs-only） | 全部权威文档头部 `last_verified` 改 HEAD-agnostic（日期 + 代码基线 `142cc76` +「其后仅 docs-only 提交，HEAD 以 `git log -1` 为准」+ 校验方式）；`docs/index.md` 文档规则 1 改为不写死 canonical HEAD；README/PLAN/index/a-client-api/tw-client-api/ft-client-api/ft-client-contract/r12-loopback/release-0.5.0 与 4 篇历史快照头部统一口径；索引表补 `TODO-M22.md` 行 | 见 `TODO-M22.md` 验收标准；**accepted/committed**（docs-only；主提交 `1e43184`（13 files，approval `ap-mybv51gl-faeb38`）+ README `fef31eb`（broker-main）；plan accept force；Linus 🟢；见 §6 M22） | audit-main 抽检 broker_client（draw `20261231T174537Z-162486`）FAIL-1（item 335，broker-main 2027-01-01 派单 msg_f703bf41c357）；仅 docs；不改 src/tests/Cargo/版本；不部署/不 push |
| M23 | 收口状态行与文档索引口径对齐（audit FAIL-1/FAIL-2；docs-only） | `TODO-M21.md:9`/`TODO-M22.md:9` 正文状态行改「已验收/已提交」（写受验/merge sha 与 approval；TDD/流程描述移至下一行）；`docs/index.md:8` 历史归档口径改「最新收口记录：TODO-M22.md（docs-only）/ TODO-M21.md（代码）；TODO-M20 及之前为历史归档」；`:25`/`:26` 表行改指向 M21/M22 最新收口记录（M19/M20 为历史），顺查 `:27–:29`/`:35`（补 M21 handoff）/`:36`（证据日志 `M1..M21`）；补 `TODO-M23.md` 行；PLAN 补 M23 行/§6 | 见 `TODO-M23.md` 验收标准；**accepted/committed**（docs-only；主提交 `e309415`（6 files，approval `ap-myc6vkbp-953dfb`）；`evidence_run` E1–E3 全 exit 0；main 验收 2026-12-31T23:23:06Z（force，3 evidence）；Linus 🟢；见 §6 M23） | 收口抽检（draw `20261231T231529Z-a3fd5c`，HEAD `9351726`，branch `release/v0.4.1`）FAIL-1/FAIL-2（console-main 抽检，Proxy 转 broker-main）；仅 docs；不改 src/tests/Cargo/版本/冻结 evidence/handoff；不部署/不 push |
| M24 | 文档索引 README 行 last_verified 同步 + TODO-M23 任务勾选补齐（audit FAIL；docs-only） | `docs/index.md:17` README 行 `last_verified` 对齐 `README.md:3`（2027-01-01；M23 收口 `a02ad21`；代码基线 `9f31c1a`；HEAD 以 `git log -1` 为准；M1–M14/M16–M23 已验收/已提交，M15 planned-blocked）；`docs/index.md` 同步 `:3`/`:18`/`:19` 并补 `TODO-M24.md` 行；`TODO-M23.md` §1 T1–T5 勾选 `- [x]` 并在 §收口记录注记 M24 补齐；PLAN 补 M24 行/§6；evidence 增加防漂移 grep 断言 | 见 `TODO-M24.md` 验收标准；**accepted/committed**（docs-only；主提交 `4312b25`（5 files，approval `ap-mycdyx90-45f0f6`）；`evidence_run` E1–E3 全 exit 0；main 验收 2027-01-01T02:44:35Z（force，3 evidence）；Linus 🟢；见 §6 M24） | algo-main 抽检 draw `20270101T023525Z-01decc`（HEAD `a02ad21` clean；item 424，Proxy 转 broker-main）；仅 docs；不改 src/tests/Cargo/版本/冻结 evidence/handoff；不部署/不 push |
| M25 | README/索引口径对齐 + 收口自检只读 grep 断言规则（audit draw `20270101T032526Z-649606`；docs-only） | `docs/index.md:17` README 行 `last_verified` 同步 M24 收口口径（2027-01-01；M24 收口 `4312b25`/`4f4bf30`；代码基线 `9f31c1a`；HEAD 以 `git log -1` 为准；M1–M14/M16–M24 已验收/已提交（23/24；M22–M24 docs-only 收口，最新收口 M24；范围计数＝已验收/已提交 23 / M1–M24 范围 24，mpt status 含在途 M25 显示 23/25）；M15 planned-blocked；M25 索引同步），与 `README.md:3`（broker-main Edit，随本 M 同批提交）一致；`docs/index.md` 文档规则新增第 6 条「收口自检只读 grep 断言（M25 起，防 README/索引漂移）」（含范围计数口径＝已验收/已提交数 / 范围总数＝mpt accepted/committed；mpt 总分母 = accepted + 在途 + blocked）；`docs/index.md` 同步 `:3`/`:18`/`:19`/在途区/证据范围并补 `TODO-M25.md` 行；`TODO-M24.md` §2 与 PLAN §6 M24 注明旧 E 断言口径已被 M25 取代；PLAN 补 M25 行/§6 + 头部 M 范围对齐 M16–M24（23/24） | 见 `TODO-M25.md` 验收标准；**accepted/committed**（docs-only；主提交 `9336e1c`（6 files，approval `ap-mycfv02n-7901d6`）；`evidence_run` E1–E8 全 exit 0；main 验收 2027-01-01T03:35:22Z；收口 approval 见收口 commit；Linus 🟢；见 §6 M25） | audit draw `20270101T032526Z-649606`（HEAD `4f4bf30` clean；mpt 23/24 committed，仅 M15 planned；item 431，Proxy 转 broker-main；与 stock_broker_a_server f4dfeb 同款）；仅 docs；不改 src/tests/Cargo/版本/冻结 evidence/handoff；不部署/不 push |
| M26 | 代码审计 P2 修复：`ClientConfig` Debug 脱敏（BC-15）+ `default_headers` 保留键优先级（BC-16）（audit draw `20270101T073531Z-8607f7`；离线 TDD） | `ClientConfig` 手写 `Debug` 脱敏 `token`（`Some("***")`/`None`，零依赖、不改 `Option<String>` 字段类型；`HttpClient`/`AClient`/`TwClient`/`FtClient` 随之内嵌脱敏）；顺查 `LoginRequest`（`src/client/tw/types.rs`）手写 `Debug` 脱敏 `password`/`pfx_pass`；`HttpClient::execute_attempt` 改 `HeaderMap`（用户 `default_headers` 先按名（大小写不敏感）insert，再 insert 内置 `USER_AGENT`/`x-request-id`/auth（按 `auth_method`）/有 body 时 `content-type`，内置胜出、每保留键恰 1 条；非法 header name/value → `Error::Transport` 零 HTTP）；WS 握手已核用 `insert` 无 append 重复（不改代码，文档注明不应用 `default_headers`）；`tests/m26_redaction_headers.rs` + `docs/a-client-api.md`/`docs/tw-client-api.md`/`docs/ft-client-api.md`/`docs/index.md` | 见 `TODO-M26.md` 验收标准；**accepted/committed**（docs 立项 `b9be3799`（approval `ap-mycp1683-9e2400`）；受验 `b9be3799` → lane `819c06be` → merge `78d2a066`；approval `ap-myctswfi-101c7f`；TDD red E1 exit101 → green E4 exit0 → verify E6–E10 全 rc=0；收口 evidence E11 起；Linus 🟢；见 §6 M26） | audit draw `20270101T073531Z-8607f7`（algo-main；HEAD `3981ab0` clean；item 470；Proxy handoff msg_ecdf292e9fd3；broker-main 派单）；与在途 M15 lane 文件不重叠（不动 `config.rs`/`http.rs`/`a/mod.rs`/`a/types.rs`）；不改 `token` 字段类型/版本/Cargo/依赖/CHANGELOG/他仓；不部署/不 push |
| M27 | 文档真源收口：TODO-M15:11 矛盾修正 + 3 篇 docs 基线 142cc76 → 78d2a066 + 模板去「其后仅 docs-only」+ 规则 6/7 活动 TODO/docs 头只读断言（audit draw `20270101T172524Z-e39457` FAIL-D1/FAIL-D2；docs-only） | TODO-M15.md:11 事实基准改「M15 已收口：受验 `3981ab08` → lane `6572b35` → merge `639dd669`；最新 M26 已收口 `78d2a066`/`054786d`（M1–M26 已验收/已提交，26/26）」（删「lane `819c06b`，merge/收口待完成」矛盾句）；docs/index.md :8/:26/:27/:29 不再把 TODO-M15 列为最新收口（改「已收口/非最新」）；docs/ft-client-contract.md、docs/r12-loopback.md、docs/release-0.5.0.md 头部代码基线 `142cc76` → `78d2a066`（只读复核 142cc76..78d2a066 间 3 次代码合并：M21 `9f31c1a`、M15 `639dd66`、M26 `78d2a06`），模板删「其后仅 docs-only 提交」只留「代码基线 `78d2a066`；HEAD 以 `git log -1` 为准」，现行 docs 头部（README/PLAN/index/a/tw/ft-client-api 与 4 篇 SUPERSEDED 快照）统一；docs/index.md :23–25 及 :3/:17/:18–:22/:35–:38/:41 同步；docs/index.md 规则 7 加活动 TODO/docs 头只读断言（已收口活动 TODO 状态行与现行 docs last_verified 不得出现 待完成/todo_ready/planned；附可执行命令）；PLAN M27 行/§6 + TODO-M27 + evidence_run(M27) 只读证据 | 见 `TODO-M27.md` 验收标准；**accepted/committed**（docs-only，无 TDD lane；主提交 `83bc7417`（16 files，approval `ap-mydaadhn-7f7dac`；README.md 为 broker-main Edit 同批，`WF_ALLOW_PATHS=README.md`）；受验 `83bc7417`；main 验收 2027-01-01T17:47:45.919Z；evidence E1–E8（E6 awk 字段写法错误已弃用）；scope_check PASS；Linus 🟢；收口 docs 见 §6 M27 与 TODO-M27 §收口记录；2027-01-02） | algo-main 01:4x 定时审核（Proxy item 565，draw `20270101T172524Z-e39457`，HEAD `054786d` clean，origin==HEAD，mpt 26/26）FAIL×2（低·docs-only：FAIL-D1 TODO-M15:11 自相矛盾 + index:26/29；FAIL-D2 3 篇 docs 基线 142cc76「其后仅 docs-only」失实；其余 7 项 PASS 接受；非致命校验缺口/重复模块/CHANGELOG/大文件/Dec27 陈旧目录记 backlog）；不代码/不 ssh/不部署/不 push；历史 M 记录不改写 |

## 6. 里程碑详情

### M1 — 适配 A / TW server 最新一轮更新（A 0.4.2 多账户归因）

- 背景：A server 0.4.2 引入「按名隔离的模拟账户」并把 `account` 写进 `OrderRecord`；客户端 0.4.1
  已支持 `mock_account_for`，但 `a::Order` 未类型化 `account`，统一 `BrokerClient::init_mock_account`
  的 A 实现忽略 `request.account`，统一抽象也无法按名读 A 模拟账户。
- 目标：补齐上述三项，保持非破坏。
- 交付物：见 `TODO-M1.md` §1（T1–T5）。
- 非目标：tag/发布/契约 pin；全量 parity；TW 新 schema。
- 验收标准（可执行）：
  - [ ] `cargo test --locked --all-features` 全绿（含新增多账户用例）。
  - [ ] `cargo fmt --all -- --check`、`cargo clippy --locked --all-targets --all-features -- -D warnings`、`cargo doc --no-deps --all-features` 全绿。
  - [ ] 不携带 `account` 时 A 请求体与 0.4.1 逐字节一致。
- 证据要求：`evidence_run(M1)` 记录上述命令。
- 风险 / 回滚：全部为增量字段/默认方法；回滚 = revert 本 M 提交，无运行时/live 影响。

### M2 — A 股字段契约对齐（B6）+ 多账户回归

- 背景：`docs/08-issues.md` B6 —— 客户端 A 股响应类型的 Rust 字段名与 server JSON 不一致，
  持仓/资金/订单的关键值静默落进 `extra`（`quantity` vs `total`、`cost_price` vs `cost`、
  `last_price` vs `current_price`、`cash` vs `cash_balance`、`market_value` vs
  `total_market_value`、`order_no` vs `contract_id`、`fill_price` vs `filled_price`、
  `today_pnl` vs `day_pnl`、`created_at` vs `created_at_ms`）。mock 路径字段恰好对得上，
  所以线上真实账户一接就静默变空；`ex_monitor` 再 `unwrap_or(0)`。
- 目标：以**非破坏**方式（`serde(alias)` + 新增 `Option` 字段）让 A 响应类型按 server 真实
  JSON 名解析；统一视图同步；补 `OrderState` 语义化（server `Filled` = 已报、`Confirmed` = 已成）；
  产出 parity 表与契约测试。
- 范围边界：只动 A 客户端反序列化/统一映射/测试/文档；不改 server、不改 TW schema
  （TW 0.1.10 仅回归）、不改请求体、不动 live、不碰 `ex_monitor` 的 mock/live 开关。
- 交付物：见 `TODO-M2.md` §3（T1–T7）。
- 非目标：bump 版本、打 tag、契约 pin、push、部署；全量 parity；M7 前向埋点字段类型化。
- 验收标准（可执行）：见 `TODO-M2.md` §5。
- 真钱边界（`Q-broker_client-002` = **A**，2026-12-10 main 答复）：B6 修好后 `a::Position` 会真正填值，
  `ex_monitor` 的 `missing_snapshot` 天然拒单条件消失（审查 R2）；本 M 不改变任何 live 开关，
  **只做 B6 契约对齐**，是否允许 `mock=false` 由 main/user 在 `ex_monitor` 侧另立里程碑
  （live 硬闸 + 影子期）决定，完成前保持 mock。
- 证据要求：`evidence_run(M2)` 记录 TODO §6 的命令。
- 风险 / 回滚：alias/新增字段均为反序列化侧增量；回滚 = revert 本 M 提交，无运行时/live 影响。

### M3 — A 客户端全量接入补齐（health/live + 诊断 + 流水 + 订单失败分类）

- 背景：用户要求「用 broker_client 全量接入 stock_broker_a_server（支持 mock 配置）」。
  只读审计（`docs/a-client-coverage-audit.md`，2026-12-11）结论：主端点已封装，但有
  1 个缺失端点（`GET /v1/health/live`）、1 类响应字段静默错位（`Transaction` 的
  `operation`/`date`/`time`）、M12 health 分层诊断字段全部落 `extra`、订单 `failure`
  分类未类型化；README 缺 mock 配置示例。
- 目标：以**非破坏增量**补齐 A 客户端覆盖：
  - `HealthLive` 类型 + `AClient::health_live()`（固有方法，不加 trait 必需项）；
  - `a::Health` 增加 M12 字段（`reason`/`reasons`/`retryable`/`recommended_action`/
    `screen_locked`/`probe`/`last_refresh_error`/`market_feed`/诊断数值），统一 `Health` 同步；
  - `Transaction` 按 server 真实 JSON 对齐（`operation` alias、`date`/`time`/`name`/
    `quantity`/`price` 类型化，旧字段保留但文档标注恒 `None`）；
  - 订单 `failure` 类型化（`code`/`message`/`retryable`/`retry_after_ms`/`detail`），
    cancel/replace 生命周期稳定字段类型化；
  - wiremock 契约测试 + README mock 配置示例 + parity 文档。
- 范围边界：只动 A 客户端类型/反序列化/统一映射/测试/文档；不改 server、不改 TW schema、
  不改任何请求体、不加 trait 必需方法、不动 live、不部署。
- 交付物：见 `TODO-M3.md` §1（T1–T7）。
- 非目标：bump 版本、打 tag、契约 pin、push、部署；M7 provisional 前向埋点类型化；
  `GET /v1/config` 与 `orders?start/end`（未写入 `docs/api.md`）；`X-Decision-Ms` 每单头。
- 验收标准（可执行）：见 `TODO-M3.md` §3。
- 证据要求：`evidence_run(M3)` 记录 TODO §4 的命令。
- 风险 / 回滚：全部是新增类型/`Option` 字段/只读方法；回滚 = revert 本 M 提交，
  无运行时/live 影响。唯一行为差异是新增方法可发 `GET /v1/health/live`（只读、无 AX 触碰）。

### M4 — 0.4.2 发布准备（版本 / CHANGELOG / 打包检查）

- 背景：`ft_slicing` M8 依赖 crates.io 上的 `broker_client 0.4.2`；本地 HEAD `a8b1a34`
  已含 M1（0.4.2 多账户归因）、M2（B6 字段契约）与 M3（health/live、M12 诊断、流水、failure）
  的 Unreleased 改动，但 `Cargo.toml` 仍是 `0.4.1`、`CHANGELOG` 仍是 `[Unreleased]`、
  无 `v0.4.2` tag（crates.io 最新 0.4.1）。
- 目标：只做**发布准备**的本地改动与检查：
  - `Cargo.toml` `version = "0.4.2"`，同步 `Cargo.lock` 中 `broker_client` 包版本（不动依赖图）；
  - `CHANGELOG.md` `## [Unreleased]` → `## [0.4.2] - 2026-12-16`（条目内容保持不变，核对覆盖 M1/M2/M3）；
  - 把 canonical 未跟踪的 `docs/agent-questions.md`（closed Q-broker_client-001/002 记录）原样纳入提交，
    消除 canonical dirty、避免阻塞 `lane_merge`；
  - 发布前检查：`cargo test --locked`（另跑 `--all-features` 回归）、
    `cargo clippy --all-targets --locked -- -D warnings`、`cargo fmt --all -- --check`、
    `cargo package --list`（确认不含凭证/样例密钥/.mcp.json/.claude）、`cargo publish --dry-run`。
- 范围边界：只动 `Cargo.toml`、`Cargo.lock`、`CHANGELOG.md`、`docs/agent-questions.md`；
  不改任何源码/公共 API/请求体/依赖；不新增测试依赖；不 push、不 tag、不 `cargo publish`、
  不建远端、不改根 `program.yaml` 契约 pin。
- 交付物：见 `TODO-M4.md` §1（T1–T4）。
- 非目标：不在本 M 执行 commit/tag/push/`cargo publish`（由用户执行）；不改公共契约；
  不改 `ft_slicing` 的 pin（属 `ft_slicing` M8）；不新增长期 pin 版本的 guard 测试
  （本仓 M2/M3 惯例 `tdd: false`，发布前检查以 evidence_run 记录）。
- 验收标准（可执行）：见 `TODO-M4.md` §3。
- 证据要求：`evidence_run(M4)` 记录 `TODO-M4.md` §4 的命令。
- 风险 / 回滚：仅包元数据与文档；回滚 = revert 本 M 提交。发布后语义版本为非破坏增量（0.4.1 → 0.4.2）。

### M5 — `FtClient` 最小骨架（`client-ft`：非凸仿真盘 loopback HTTP 8789）

- 背景：用户硬规则（2026-12-17）：**所有下单都必须走 `broker_client` crate，不得直接请求 broker server**
  （非凸算法拆单、自研拆单、同花顺统一；CLAUDE.md §8 上下游先封装客户端）。`broker_client` 0.4.2
  目前只有 `AClient`（`stock_broker_a_server`/同花顺）与 `TwClient`（台股），没有非凸仿真盘客户端。
  `stock_broker_ft_server` 现只有 stdio `TradingEnvelope`/CLI；Q-stock_broker_ft_server-006 已定
  **A：本机 loopback HTTP `127.0.0.1:8789` + Bearer token**，本仓新增 `FtClient`（feature `client-ft`）。
- 依赖（显式注明）：`stock_broker_ft_server` 的 **M8 HTTP 服务端（`serve --http` + `/v1/...`）尚未实现/部署**；
  本 M 只按契约写客户端模型 + wiremock 测试，**不联调真实 server、不部署、不连非凸**。端点契约见
  `docs/ft-client-contract.md`（本仓事实源），与 `stock_broker_ft_server/docs/m8-draft.md` 对齐。
- 目标（最小骨架，可在 45–60 分钟内交付）：
  - `Cargo.toml`：`[features]` 新增 `client-ft = []`（**不加入 default**；default 仍 `client-a,client-tw`）；
    **不新增依赖、不 bump 版本**（0.5.0 发布准备留到 M7）。
  - `ClientConfig::ft_default()` → `http://127.0.0.1:8789`（`AuthMethod::Bearer` 默认）。
  - `FtClient`（`src/client/ft/`）：`new(ClientConfig)` 默认 `allow_writes=false`；builder
    `allow_writes(bool)` / `default_account(impl Into<String>)`；实现统一 `BrokerClient` trait；
    固有 typed 方法 `health`/`accounts`/`account_for`/`positions_for`/`list_orders`/`get_order`/
    `submit_order`/`cancel_order`。
  - 写门：客户端默认只读；`submit_order` 在 `dry_run=false` 且 `allow_writes=false` 时直接
    `Error::InvalidRequest`（**零 HTTP 请求**）；`dry_run=true` 允许调用（只读校验路径）；
    `cancel_order` 必须 `allow_writes=true`。server 侧 WriteGate 仍是最终裁决。
  - typed 模型（`src/client/ft/types.rs`）：`FtHealth`、`FtAccountsResponse`/`FtAccountSummary`、
    `AccountSnapshot`/`PositionSnapshot`、`OrderUpdate`、`QueryOrderResponse`、`SubmitOrderRequest`、
    `SubmitResult`、`SubmitOrderResponse`、`CancelOrderRequest`/`CancelOrderResponse`、`FtSymbol`、
    `Fees`、`FtErrorBody`；金额/数量 `*_e8: i64`，禁止浮点。
  - 端点（见 `docs/ft-client-contract.md`）：`GET /v1/health`、`GET /v1/accounts`、
    `GET /v1/account?account=`、`GET /v1/positions?account=`、`GET /v1/orders?account=&start_date=&end_date=`、
    `GET /v1/orders/{client_order_id}?account=`、`POST /v1/orders`、`POST /v1/orders/{id}/cancel`。
  - 测试：`tests/ft_client.rs` wiremock 覆盖只读端点、Bearer 头、写门（未开启零请求）、dry-run、
    错误体映射、`Box<dyn BrokerClient>` 兼容；`cargo test --locked` 与 `--all-features` 全绿。
  - 文档：`docs/ft-client-api.md`（契约摘要 + 示例 + 明确「依赖 stock_broker_ft_server M8 服务端，尚未上线」）；
    `README.md` 增加 `client-ft` feature 表行、`FtClient` 支持表行与 M8 依赖注记。
- 范围边界：只动 TODO-M5 §0.1 列出的文件；不改 A/TW 客户端任何行为/请求体；不改 `trading_protocol`；
  不改 server/他仓；不新增依赖；不 bump 版本/不 tag/不 push/不发布/不部署；不做 WS/stream、不做 `trades`
  端点（M7 补）。
- 交付物：见 `TODO-M5.md` §1（T1–T7）。
- 非目标：0.5.0 发版准备、`/v1/trades`、`/v1/status`、`/v1/stream`、真实 server 联调、非凸
  `t0-h5` 策略直连客户端（归 `ft_slicing` 自身或另立，见 `docs/ft-client-contract.md` §6 备注）。
- 验收标准（可执行）：见 `TODO-M5.md` §3。
- 证据要求：`evidence_run(M5)` 记录 `TODO-M5.md` §4 的命令。
- 风险 / 回滚：新增可选 feature 与独立模块，默认构建/现有 A/TW 客户端零行为变化；回滚 = revert 本 M 提交。

### M6 — R12 跨服务 loopback 联调（`FtClient` ↔ `stock_broker_ft_server` M8/M13 HTTP 服务端）

- 背景：`stock_broker_ft_server` 的 M8 loopback HTTP 服务端（`127.0.0.1:8789` + Bearer，M13 已接入
  `route_key` 限额/幂等隔离）已提交（`06c259f` / merge `2e12629`，未部署）；`broker_client` M5 已提交
  `FtClient`（`client-ft`，仅 wiremock）。main 2026-12-17 派 R12：两仓各出一个**本地 loopback 示例**做
  真实 HTTP 联调，不部署、不联网、不用真实凭证（`msg-20261217-848848-bdft` / `msg-20261217-208285-8c9k`）。
- 对齐口径（与 plan@stock_broker_ft_server 经 main 对齐）：
  - 对端 `stock_broker_ft_server/examples/r12_loopback_server.rs`：`HttpServer::bind` + 合成
    `HttpDataProvider`/`accounts.toml`/`ft_broker.toml`（127.0.0.1、Bearer env token、`[http] enabled=true`），
    仅内存合成数据；样本：账户 `sim-alpha`、订单 `C-R12-001`（`515220.XSHG` → `MARKET_CN_SSE`/`515220`，
    `ORDER_SIDE_BUY`，100 股 @ 1.204 → `quantity_e8=10000000000`、`price_e8=120400000`，
    `ORDER_STATUS_SUBMITTED`，`BROKER_FT_SIM`，`filled_quantity_e8=0`）、`cash_e8=500000000000`（5000 CNY）、
    `CURRENCY_CNY`、`ACCOUNT_SOURCE_BROKER_MOCK`。
  - 本仓 `examples/ft_loopback_check.rs`：`FtClient::new(ClientConfig::new(base_url).token(token))`，
    env `R12_FT_BASE_URL` / `R12_FT_TOKEN`（缺省 `http://127.0.0.1:8789` / 合成测试串），逐项断言：
    1. 只读：`health`（ok / service / simulation_only=true / read_only=true / trading_mode=dry_run / halted=false）、
       `accounts`（含 `sim-alpha`）、`account_for("sim-alpha")`（cash/equity/source/currency/as_of_date/positions）、
       `positions_for("sim-alpha")`（与 account 快照一致）、`list_orders`（含 `C-R12-001`）、
       `get_order("sim-alpha","C-R12-001")`（同 id/status/currency/e8 字段）;
    2. `dry_run=true` 提交（`SubmitOrderRequest::limit_dry_run`，默认 true）→ 200 `SubmitOrderResponse`：
       `replayed=false`，`result.outcome=SUBMIT_OUTCOME_UNSPECIFIED`、`status=dry_run`、`reason=dry_run`、
       `code=0`、`http_status=0`、`currency=CURRENCY_CNY`、`retryable=false`；
    3. 错误 token / 无 token → `Error::Api { code: "auth_error", status: Some(401), .. }`；
    4. 默认只读客户端：`dry_run=false` 提交与 `cancel_order` → `Error::InvalidRequest`（客户端写门，零 HTTP）；
       `with_allow_writes(true)` 后：`dry_run=false` 提交 → `Error::Api { code: "write_not_approved", status: Some(403) }`，
       `cancel_order` → 同 403 `write_not_approved`（server write gate 最终裁决）；
    5. `route_key → 422` 为可选：`FtClient` 本轮无 route_key 参数面，明确留给 M7（不在本 M 扩 API）。
  - 执行方式：本地分别 `cargo build --example ...` / `cargo run --example ...`，两端 127.0.0.1 临时端口，
    token 为合成测试串（env 传入，不落盘），无外网、无真实凭证；对端示例自动退出/受控结束，不涉及 kill/部署。
- 目标：
  - `Cargo.toml` 新增 `[[example]] name = "ft_loopback_check"` + `required-features = ["client-ft"]`
    （不新增依赖、不改版本/默认 feature）；
  - `examples/ft_loopback_check.rs` 实现上述全部断言（全过 exit 0；任一失败打印 `FAIL ...` 并 exit 1；
    所有请求走 `FtClient`，不直接拼 HTTP）；支持 `R12_FT_BASE_URL`/`R12_FT_TOKEN` env；
  - `docs/r12-loopback.md`（plan 预写契约/运行协议）+ `docs/ft-client-api.md` / `README.md` 增加 R12 本地联调说明
    （含明确「仍未部署/0.5.0 未发布」注记）；
  - 本地真实 loopback 跑通并 `evidence_run` 记录证据（含对端示例启动）。
- 范围边界：只动 TODO-M6 §0.1 列出的文件；不改 `src/**` 公共 API/现有测试（`tests/ft_client.rs` 不动）；
  不改他仓（只运行 `stock_broker_ft_server` 的示例二进制，不改其源码）；不新增依赖；不联网/不用真实凭证；
  不 bump 版本/不 tag/不 push/不 publish/不部署。
- 交付物：见 `TODO-M6.md` §1（T1–T5）。
- 非目标：`FtClient` 补全（route_key/trades/幂等回放/0.5.0 发布）归 M7；生产部署、真实非凸网络、
  真实凭证、WS/stream。
- 验收标准（可执行）：见 `TODO-M6.md` §3。
- 证据要求：`evidence_run(M6)` 记录 `TODO-M6.md` §4 的命令（含 loopback 联调）。
- 风险 / 回滚：仅新增示例/文档；默认构建与现有 A/TW/FT 行为零变化；回滚 = revert 本 M 提交。
- **结果回填（2026-12-17）**：已验收/已提交（feature `404ccfe`；merge `8d4ff98`；lane `broker_client-M6-ce5e1b` released）。
  - 改动文件：`Cargo.toml`（`[[example]] ft_loopback_check` + `required-features=["client-ft"]`）、
    `examples/ft_loopback_check.rs`、`docs/ft-client-api.md`、`README.md`（+ `TODO-M6.md`、`docs/evidence/M6.jsonl`）。
  - 证据：E8 canonical E2E exit 0，16 项全 PASS（对端 `stock_broker_ft_server` M14+M15，HEAD `e228c95`/`22e8e63`：
    readonly_client_default/health/accounts/account_for/positions_for/list_orders/get_order/submit_dry_run/
    auth_wrong_token/auth_missing_token/readonly_gate_submit/readonly_gate_cancel/writer_client/
    writer_gate_submit/writer_gate_cancel/summary）；E9–E14 静态全绿（`cargo test --locked`、`--all-features`、
    `--no-default-features --features client-ft`、clippy `-D warnings`、fmt `--check`、build example）。
  - 预检发现并修复的跨服务问题：`broker_client` `encode_path_segment` 严格编码 `C-R12-001 → C%2DR12%2D001`，
    对端 M8 未解码 path segment → `get_order` 404（E7 历史失败）。经 main 裁决（`msg-20261217-996082-824t`）
    **客户端编码保持不变**（既有 tw/unified 测试断言 `%2D` 为既定行为）；对端立 M15 hotfix 做
    path/query percent-decode（`8af0b81` / merge `e228c95`）后 E8 全 PASS。`route_key → 422` 仍留 M7。

### M8 — broker-a 模拟盘执行 + 只读账户视图（typed client；D165/Q-root-113=A + Q-root-114=A）

- 背景：用户 2026-12-22 新需求（D165，root `4a37d86`）：
  - Q-root-113=A：新增 `ft_slicing`「broker-a 模拟盘」执行适配——**经 `broker_client` → `stock_broker_a_server`
    mock 下单**（`mock=true`、`dry_run=false`、按名模拟账户）；连跑 3 个交易日评估（可改 5）；期间非凸
    `normal_simulation` 不下单；重试仅提交前网络/未受理失败 5min 后幂等重试 1 次，已受理不重发/跨日不补；
    失败/差异告警飞书；实盘另批；不碰 THS 实盘参数。
  - Q-root-114=A：console 只读展示定投策略账户（**实盘 + 模拟盘**，显式标识）——由 `broker_client`/
    `stock_broker_a_server` 提供只读账户接口（经 typed client，不直连 DB，fail-closed，脱敏）。
- 只读 scoping 结论（详见 `docs/broker-a-mock-readonly-scoping.md`）：
  - 已有：`AClient` `submit_order`（`OrderRequest::mock`，`mock`/`dry_run` 互斥提前拒）、`Order.mock`/
    `account`/`failure{code,message,retryable,retry_after_ms}`、`get_order`/`list_orders`/`cancel_order`、
    `mock_account`/`mock_account_for`/`init_mock_account`、`account`/`positions`/`health_info`（含
    `live_enabled`/halted）；server 以 `client_order_id` 幂等回放（同账户返回原记录、跨账户 400），
    mock 成交后撤单被拒（`mock 订单已成交，不允许撤单`），POST 不自动重试。
  - 缺口（本 M）：① `AClient` 无「仅 mock」安全模式——误发 `mock=false` 会走真实下单路径，需
    `with_mock_only(true)` 写门 + `submit_mock_order` typed 便捷入口；② `get_order` 404 是错误，
    缺 `find_order -> Result<Option<Order>>` 幂等前置查询；`list_orders` 不支持 `status`/`start`/`end`
    过滤（server 已支持，未入 api.md）；③ 无只读「账户视图」模型（实盘/模拟显式 `AccountKind`、按名 mock
    账户标签注入（server 不回显 `account`）、掩码、健康/halted/as_of、脱敏）；④ 文档未写明 D165 重试/
    幂等契约与 mock 撤单限制。
  - 不在本仓（报 main，跨仓）：`stock_broker_a_server` 无 `GET /v1/mock/accounts` 枚举端点（console 只能按
    已知 label 查询，或由 server 补列表）；`stock_broker_ft_server` 无只读虚拟子账户/母单子单 HTTP 端点
    （现有仅 health/accounts/account/positions/orders），`FtClient` 的只读子账户 typed 方法须待其契约落地。
- 目标：
  - `AClient::with_mock_only(bool)`（默认 `false`，保持既有行为/请求字节）：开启后 `submit_order` 对
    `mock != Some(true)` 返回 `Error::InvalidRequest` 且**零 HTTP**；`submit_mock_order(account: Option<&str>,
    request)` 强制 `mock=true`/`dry_run=false`、校验非空 `client_order_id` 与 account 字符集
    `[A-Za-z0-9_-]{1,32}`，返回 typed `Order`。
  - `AClient::find_order(client_order_id) -> Result<Option<Order>>`（仅 `Error::NotFound`→`None`，其它
    错误原样返回）；`AClient::list_order_records(ListOrdersQuery{status,start_ms,end_ms})`（本地订单记录：
    `GET /v1/orders` 带 `status`/`start`/`end`，**不发 `type`**——`type=order|trade` 是实盘面板不含 mock；
    无过滤时 `start=0`；对齐 a_server M15 契约）。
  - `Order` 只读辅助：`is_mock()`、`is_terminal()`（复用 `OrderState`）、`was_accepted()`（用于「已受理不重发」
    判定；规则见 docs）。
  - 只读账户视图：`BrokerAAccountKind::{Live, Mock}`、`BrokerAAccountView{kind, label, masked_account_id,
    cash, equity, positions, as_of/updated_at, halted, live_enabled, health_reason}`；
    `AClient::live_account_view()`（`/v1/account` + `/v1/positions` + `/v1/health`）与
    `AClient::mock_account_view(label)`（`/v1/mock/account?account=`，`kind=Mock`、注入 label、计算
    equity=现金+持仓市值（缺价则 `None`，不编造））、`list_mock_accounts()`（`GET /v1/mock/accounts`，
    a_server M15 T2 契约 `{accounts:[{account,cash,positions_count,updated_at_ms}]}`，只读模拟账户/子账户
    枚举）；`kind` serde 为 `"live"`/`"mock"`（对齐 console M52）；只读、无写请求、不返回 token/Cookie/raw；
    物理账号字段掩码（仅末位/`****`）。既有公共类型/字段不变。
  - 测试：wiremock 覆盖 mock-only 写门零 HTTP、`submit_mock_order` 校验与请求体、`find_order` 404/200、
    `list_orders_query` 查询串、live/mock 视图（实盘/模拟标识与掩码）、`is_terminal`/`was_accepted`；
    既有默认行为与请求字节回归（`cargo test --locked --all-features`）。
  - 文档：`docs/a-client-api.md`（mock 执行/重试幂等契约/只读视图示例/限制）、`docs/broker-a-mock-readonly-scoping.md`、
    `README.md`、`CHANGELOG.md` `[Unreleased]`；**不 bump 版本**（0.5.0 发布准备仍归 M7）。
- 范围边界：只动 `TODO-M8.md` §0.1 列出文件；不改 server / `ft_slicing` / `console` / `stock_broker_ft_server`；
  不改统一 `types::OrderRequest` / `BrokerClient` trait 必需项（新增内容走 `AClient` 固有方法 + 新类型）；
  不新增依赖；不联网/不用真实凭证；不部署/不 push；不碰 THS 实盘参数（`live_enabled` 不改）。
- 交付物：见 `TODO-M8.md` §1（T1–T6）。
- 非目标：`FtClient` 补全/`route_key`/0.5.0（M7）；ft_server 只读子账户 API（待 ft_server 立契约后另开）；
  server 端 `/v1/mock/accounts` 枚举（跨仓）；`ft_slicing` 执行器与重试调度实现（在 ft_slicing 仓）；
  console 页面/API（在 console 仓）。
- 验收标准（可执行）：见 `TODO-M8.md` §3。
- 证据要求：`evidence_run(M8)` 记录 `TODO-M8.md` §4 的命令。
- 风险 / 回滚：纯增量客户端 API + 默认关闭的 `mock_only` 开关；默认路径零行为/字节变化；回滚 = revert 本 M 提交。
- **结果回填（2026-12-22）**：已验收/已提交/已合并。
  - 提交：feature `de87dc21`（9 文件：`src/client/a/mod.rs`、`src/client/a/types.rs`、`src/lib.rs`、
    `tests/a_mock_readonly.rs`、`docs/a-client-api.md`、`README.md`、`CHANGELOG.md`、
    `docs/evidence/M8.jsonl`、`TODO-M8.md`）；merge canonical `c3604654`（`release/v0.4.1`；TODO-M8 冲突保留
    lane accepted 版 `sha b1594be/status accepted/tdd true`）；lane `broker_client-M8-e215f1` released。
  - TDD：red（`tests/a_mock_readonly.rs` sha256 `9ae64738…`；E1 exit 101，37 预期失败）→ green（36/36 PASS；
    E2–E5 全 exit 0）→ verify（E6–E9 全 exit 0：`cargo test --locked --all-features`（unit 205 + a_mock_readonly
    36 + ft_client 15 + unified 16）、`cargo test --locked`、clippy `-D warnings`、fmt `--check`）。
  - 交付 API：`AClient::with_mock_only` / `is_mock_only`、`submit_mock_order`、`find_order`（仅 404→None）、
    `list_orders_query`（本地记录，仅 `status`/`start`/`end`，全缺省 `start=0`，不发 `type`）、
    `live_account_view`（3 GET、末 4 位掩码、无 `raw`/完整账号、health 失败降级、account/positions 失败 Err）、
    `mock_account_view`（注入 label、equity 缺价 None、非法 label 零 HTTP）、`list_mock_accounts`
    （`GET /v1/mock/accounts`，M15 T2 未上线仅 wiremock）、`BrokerAAccountKind`/`BrokerAAccountView`/
    `PositionView`/`BrokerAMockAccountSummary`/`ListOrdersQuery`、`Order::{is_mock,is_terminal,was_accepted}`。
  - 兼容：`Cargo.toml`/`Cargo.lock` 零 diff（仍 0.4.2，无新依赖）；默认 `submit_order`/`cancel_order` 请求体
    逐字节回归通过；文档含 D165 重试/幂等契约与 M15 对齐注记。
  - 消费方：`ft_slicing` M44（需 0.5.0 发布后改 pin 或 path）、console M52（只读视图；非凸虚拟子账户仍待
    `stock_broker_ft_server` 只读端点契约）。

### M7 — `FtClient` 补全（`route_key` + 幂等回放/错误映射）+ 0.5.0 发布准备

- 背景：M5/M6 已交付 `FtClient` 最小骨架与本地 loopback 联调；M6 明确 `route_key` 参数面留给 M7。
  `stock_broker_ft_server` M8/M13/M15 已支持 `POST /v1/orders?route_key=<key>`（与 `account` 互斥内联、
  双给须解析到同一账户；缺/歧义 → 422 `route_error`；M9 限额上下文 → 422 `limit_exceeded`；`dry_run`
  默认 true；写门 403 `write_not_approved`；同键同 payload → `replayed:true`，不同 payload → 409
  `idempotency_conflict`）。M8 已合入 A 侧新增，0.5.0 应一并发布（`ft_slicing` 当前 pin 0.4.2，发布后由消费仓
  改 pin；`cargo publish`/tag/push 由用户执行）。
- 对齐口径（2026-12-22）：
  1. `FtClient::submit_order_routed(&self, route_key: &str, request: &SubmitOrderRequest)`：
     - `route_key` trim 后为空 → `Error::InvalidRequest`，零 HTTP；
     - 写门同 `submit_order`：`dry_run=false && !allow_writes` → `InvalidRequest` 零 HTTP；`dry_run=true` 始终可调；
     - `POST /v1/orders?route_key=<encode_query_value(route_key)>`（不发送 `account`）；
     - 响应解析 `SubmitOrderResponse`（含 `replayed`/`result.retryable`/`retry_after_ms`/`extra`）。
     - 不改变既有 `submit_order(account, request)` 签名/行为/请求字节。
  2. 幂等/错误映射契约测试（wiremock）：`replayed:true` 回放解析；409 `idempotency_conflict`、
     422 `route_error`/`limit_exceeded`、403 `write_not_approved` → `Error::Api { code, status }`；
     `docs/ft-client-api.md` 方法路由与错误处理表补 `submit_order_routed`/`route_key`/`replayed`/409/422 说明。
  3. 0.5.0 发布准备：`Cargo.toml` `version = "0.5.0"`、`Cargo.lock` 仅 broker_client 版本跟随（不升级其他依赖）、
     `CHANGELOG.md` `[Unreleased]` → `[0.5.0] - 2026-12-22`（含 M8 + M7 条目，去掉「0.5.0 尚未发布」注记）、
     `docs/ft-client-api.md`/`README.md` 更新版本状态；`cargo package --list`（确认不含 `.claude/.mcp/.mpt-root`
     等）、`cargo publish --dry-run --locked --allow-dirty` 通过（**不真 publish、不 tag、不 push**）。
- 范围边界：只动 `TODO-M7.md` §0.1 文件；不改他仓、不改 server；不新增依赖；不联网写/不用真实凭证；
  `ft_slicing`/`stock_broker_ft_server` 的 pin 更新各自仓负责。
- 非目标：`trades`（`stock_broker_ft_server` 无 `/v1/trades` 路由）、`/v1/stream` WS、`/v1/status`、`/v1/export`；
  `stock_broker_ft_server` 只读虚拟子账户/母单子单端点（待对端契约，另 M）；真发布/tag/push。
- 交付物：见 `TODO-M7.md` §1（T1–T4）。
- 验收标准：见 `TODO-M7.md` 验收标准。
- 风险 / 回滚：增量方法 + 版本/文档；默认路径零行为变化；回滚 = revert 本 M 提交（0.5.0 发布前）。
- **结果回填（2026-12-22）**：已验收/已提交/已合并（feature `02c7981`；merge canonical `339428ae`，`release/v0.4.1`；
  lane `broker_client-M7-e0c5cc`；`TODO-M7.md` 验收记录在 `docs/evidence/M7.jsonl`）。
  - 交付：`FtClient::submit_order_routed`（`route_key` + 幂等回放/错误映射）；`Cargo.toml`/`Cargo.lock` = `0.5.0`；
    `CHANGELOG.md` `[0.5.0] - 2026-12-22`（含 M8 + M7）；`docs/ft-client-api.md`/`README.md` 发布准备注记；
    `tests/ft_route_key.rs`。
  - 合并后复核（2026-12-22 22:43–22:55 CST，plan@broker_client）：`cargo test --locked --all-features` 205+36+15+9+16
    全过、clippy `-D warnings`、fmt `--check`、`cargo package --list --locked`（59 文件，无 `.claude/.mcp/.mpt-*/AGENTS.md`）、
    `cargo publish --dry-run --locked`（aborting upload due to dry run）均 exit 0；crates.io `max_version = 0.4.2`；
    tag 最新 `v0.4.2`；`origin/release/v0.4.1 = 3f8a15a`（HEAD 领先 8 提交，可 fast-forward）。
  - 发布约束不变：**未 tag / 未 push / 未 publish**；tag/push/`cargo publish`/`cargo yank` 只能由用户执行，
    agent 与 main 都不代执行。发布 checklist/runbook 见 `docs/release-0.5.0.md`。
  - 缺口：`CHANGELOG.md` `[0.5.0]` 未写 `client-ft` / `FtClient`（M5/M6 新增）条目 → 转 M9 docs-only 补齐；
    下游 pin：`ft_slicing` 0.4.2 发布后第一批升 0.5.0；`ex_monitor` `"0.4"` 实测解析 crates.io 0.4.2（非必须）。

### M9 — 0.5.0 发布收尾（docs-only：发布 runbook + CHANGELOG 补 `client-ft`/`FtClient` + 文档一致性）

- 背景：M7 已合并并完成 0.5.0 发布准备（`339428ae`，未 tag/publish）；用户 2026-12-22 22:43 催 0.5.0 发布准备。
  plan 复核发现 `CHANGELOG.md` `[0.5.0]` 只写了 `FtClient::submit_order_routed`，缺 M5/M6 随 0.5.0 首次发布的
  `client-ft` feature 与 `FtClient` 既有方法条目；plan 无 `CHANGELOG.md` 写 ACL，立 docs-only 里程碑由 todo 补录。
- 目标：
  1. 落盘 `docs/release-0.5.0.md`（发布范围、实测核对表、缺口、权限、用户命令、yank 回滚、下游 pin 升级顺序）。
  2. `docs/a-client-api.md` 旧注记修正为「M8 新增，随 0.5.0 首次发布；尚未发布」。
  3. `CHANGELOG.md` `[0.5.0] - 2026-12-22` Added 补 `client-ft` feature（默认关闭）与 `FtClient` 只读/写门方法、
     `tests/ft_client.rs`、`examples/ft_loopback_check.rs`；不改更早版本条目。
  4. 核对 `README.md` / `docs/ft-client-api.md` / `docs/a-client-api.md` / `docs/release-0.5.0.md` 的 0.5.0 状态注记一致。
- 范围边界：docs-only；不改 `src/`、`tests/`、`Cargo.toml`、`Cargo.lock`；不 tag/push/publish；不部署；
  不改 `ft_slicing` / `ex_monitor` / 其它仓（下游 pin 由各仓在发布后自行立里程碑）。
- 非目标：真发布；发布后回填（发布完成后的另一次 docs 动作）；下游 pin 改动。
- 交付物：见 `TODO-M9.md` §1。
- 验收标准：见 `TODO-M9.md` 验收标准。
- 证据要求：`evidence_run(M9)` 记录 `TODO-M9.md` §4 命令。
- 风险 / 回滚：纯文档；无代码/依赖/行为变化；回滚 = revert 本 M 提交。
- **结果回填（2026-12-22）**：已验收/已提交/已合并（feature `4c615a9`；merge canonical `1f4cefd`，`release/v0.4.1`；
  lane `broker_client-M9-43026a` released；`TODO-M9.md` 验收记录 + `docs/evidence/M9.jsonl` E1–E9）。
  - 交付：`CHANGELOG.md [0.5.0]` Added 补 `client-ft` / `FtClient` 条目（纯新增 1 行，旧条目未动）；
    `docs/release-0.5.0.md` 发布 runbook/checklist；`README.md` 0.5.0 内容修正为「M5/M6（client-ft / FtClient）、M7 与 M8」；
    `docs/a-client-api.md` 旧注记修正（`92aef79`）。
  - 合并后在 HEAD `1f4cefd` 复跑：`cargo test --locked --all-features` 205+36+15+9+16 全过、
    `cargo package --list --locked` 62 文件（无 `.claude/.mcp/.mpt-*/AGENTS.md`）、
    `cargo publish --dry-run --locked` exit 0（`aborting upload due to dry run`）。
  - 发布边界不变：**未 tag / 未 push / 未 publish**；tag/push/`cargo publish`/`cargo yank` 由用户执行
    （步骤见 `docs/release-0.5.0.md` §5）。下游 pin：`ft_slicing` 发布后第一批升 0.5.0（独立里程碑）；
    `console` 无 crate pin；`ex_monitor` `"0.4"` 解析 crates.io 0.4.2（非必须）。

### M10 — M13-3（broker_client 侧）：A 股 `Filled`/`Confirmed` typed 状态统一映射 + mock/live 消费方回归

- 背景：D172（root `3e8b79a`）批准推进 M13；M13 调研（`docs/modules/M13-order-oms.md`）指出 A 股
  `Filled` 语义冲突：服务端 live `Filled`=已报/在途、`Confirmed`=成交终态，而 mock 把 `Filled` 当成交终态并写
  fill 字段；既有 `broker_client` 把 `a::Order` wire `Filled` 一律映射为 `Working`、`Confirmed`→`Filled`
  （`src/client/a/types.rs:309-445`），导致 mock 已成交单 `is_terminal()==false`。D172 第 6 条：服务端/协议
  **additive 暴露 `is_final`/显式映射**并保持旧字段兼容；`broker_client`/消费方统一映射；mock/live 统一且不破坏
  既有测试/golden。plan@stock_broker_a_server 为 M13-3 lead（服务端 additive `is_final` + 消费方回归协调），
  broker_client 侧映射与测试由本仓负责。
- 目标：
  1. 消费服务端 additive 终态标记：`a::Order` 新增 `is_final: Option<bool>`（serde additive；旧响应缺省
     `None` 走兼容 fallback）；显式 `is_final` 优先于状态串推断。
  2. 统一 typed 映射：live `Filled`=Working/非终态、`Confirmed`=Filled/终态；mock `Filled`（`mock==true`）=
     成交终态（`OrderState::Filled`/终态）；中文面板文案语义不变；新增 additive `Order::is_final()`
     （`is_terminal()` 复用/委托，保持既有非 mock golden 结果不变）；统一 `OrderStatus` 增加
     `is_final: Option<bool>`（serde `skip_serializing_if = "Option::is_none"`，A 转换回填）。
  3. 清理/标注与 `trading_protocol` v1 `OrderStatus` 枚举/e8 的差异（docs：`docs/a-client-api.md` 状态映射表 +
     新增 `docs/m13-3-a-order-status-mapping.md`），不新增 `trading_protocol` 依赖、不做 e8 转换。
  4. 测试：golden/负例矩阵（wire `Filled`/`Confirmed`/`Cancelled`/`Rejected`/`Failed`/`NeedManualReview`/
     中文文案/未知状态 × `mock` × `is_final` 三态）、mock 与 live 消费方流程回归（`submit_mock_order` →
     已成交终态、`find_order`/`list_orders_query` 幂等判定、`was_accepted` 不变）、既有 0.5.0 全部测试/golden 不变。
- 范围边界：只改 broker_client 本仓（`src/client/a/types.rs`、`src/client/a/mod.rs`、`src/types.rs`、
  测试、文档）；不改 `stock_broker_a_server`、`trading_protocol`、`factor_maker`/`ex_monitor`/`ft_slicing`/
  `console`（消费方自身 pin/代码升级另立里程碑 M13-7/M13-8 或各仓）；不改真钱门禁/live/PAUSE/ARM；
  不部署、不 push、不 tag/publish。
- 候选问题（与 a_server lead / main 对齐；不阻塞 PLAN/TODO 立稿，实施前需定）：
  1. wire 字段名/位置：服务端 additive 终态标记的最终 JSON 键是否为 `is_final: bool`（`OrderRecord`/列表/
     详情/mock 响应统一；缺省或旧版不输出）？本仓默认按 `is_final: Option<bool>` 兼容消费，待 a_server M13-3
     契约确认后对齐；若 a_server 另有字段/枚举（如 `phase`），以 a_server 契约为准调整 serde alias。
  2. mock `Filled` 无 `is_final` 时的 fallback：是否接受 `mock==true && status=="Filled"` → 终态
     `OrderState::Filled`（本仓默认方案，保持 `status` 原文不改写）？还是 mock 也一律等 `is_final`？
  3. 消费方回归范围：本仓以 fixture/wiremock 模拟 ex_monitor（`is_terminal`/`was_accepted`）、ft_slicing
     （DCA mock 终态）、console（JSON `status`/`is_final` 只读）行为；真实消费仓改 pin/代码是否确认留在
     后续独立里程碑、本 M 不碰？
  4. 协议差异处理：本 M 是否确认仅在文档标注 `trading_protocol` `OrderStatus`/e8 差异、不引入依赖、
     不改统一模型 `f64`/`i64` 既有字段？
- 交付物：见 `TODO-M10.md` §1（T1–T4）。
- 验收标准：见 `TODO-M10.md` 验收标准。
- 滚动计划 / ETA（2026-12-23）：08:25 前 PLAN/TODO/候选问题回执；首跑窗口 08:30–09:40 不跑 cargo/evidence
  （只读对齐 a_server `is_final` 契约）；red 测试 lane 09:40 后启动、优先 13:30 后窗口；目标 12-23 15:30 CST
  前完成 green/verify/accept + `commit_request`（最迟 12-24 10:00 CST；依赖首跑/复盘与 a_server 契约对齐）。
- 恢复留痕（2026-12-23 18:20 CST，Q-broker_client-003=A，main 批准）：todo@broker_client/M10
  （dispatch `ctx_a9fd2a1cb7ec`）在 implementing 阶段因 red 测试 `tests/m13_3_order_status.rs` 自身 E0308
  （492-506 行 `&str`/`None` 混用）ask `Q-broker_client-M10-001` 后退出；mpt 无 implementing→green
  恢复通道。main 批准一次性 worker 崩溃恢复例外：plan 仅将 lane `broker_client-M10-5b1bfd` 的
  `TODO-M10.md` frontmatter status 由 implementing 回退为 todo_ready（不改其它内容），保留 T1/T2 实现与
  red 测试，随后复用同 lane spawn todo(green, red_reviewed=true)；verify 时 plan 用 `handoff_note`
  重锁 `tests/m13_3_order_status.rs` sha256。
- 风险 / 回滚：增量映射/字段，旧 JSON 缺省走兼容 fallback；默认非 mock 行为不变；回滚 = revert 本 M 提交。

### M11 — `FtClient` typed 撤改/部分成交/查询 + 写门/幂等 fail-closed（D188/D176 S1-C 配套；wiremock/fixture）

- 背景：D188（root `528dbff`，2026-12-24 09:08 CST）要求立即收口 D176 新路径（S1-C 双腿 mock 下单与撤改同步，
  幂等 fail-closed），并列出 `broker_client` typed `FtClient` cancel/replace/部分成交未立项；ft_slicing
  `docs/research/dca-plan1-execution-contract.md` §9.1 与 M65/M66 要求所有 broker 调用经 `broker_client`，
  提供 typed cancel/replace/部分成交/查询（含 `client_order_id` 幂等、`order_no`、`filled_qty`/`remaining_qty`/
  `avg_fill_price`、终态/在途状态），D111 非凸写例外在 `FtClient` 写路径就绪后关闭。
- 目标：
  1. `FtOrderState` 与 `OrderUpdate`/`QueryOrderResponse` typed helper：状态解析、终态/部分成交判断、
     `remaining_quantity_e8`/`filled_delta_e8` 边界 fail-closed、additive `quantity_e8`/`remaining_quantity_e8`；
  2. `FtClient` typed 写面：`replace_order`/`replace_order_routed`/`cancel_order_routed`（account/route_key 与
     `submit_order_routed` 对称），`ReplaceOrderRequest/Response`，写门 `allow_writes=false` 零 HTTP，
     请求校验 fail-closed，POST 不自动重试/不自动降级 cancel+submit/不换键；
  3. wiremock/fixture 测试 `tests/ft_lifecycle.rs`（状态/部分成交/余量/撤改同步/幂等回放/错误映射/S1-C fixture）；
     既有 0.5.0 ft/unified golden 与请求字节不变；
  4. 文档 `docs/ft-client-contract.md`（replace/cancel_routed/部分成交/幂等，标注 fixture 契约与 ft_server 并行依赖）
     + `docs/ft-client-api.md` 方法/写门/消费方说明；不 bump 版本/不写 CHANGELOG 版本头。
- 范围边界：仅 `client-ft`（`src/client/ft/types.rs`、`mod.rs`、`tests/ft_lifecycle.rs`、`Cargo.toml` 仅新增
  `[[test]] ft_lifecycle`、docs 两文件）；不改他仓/不联网/无真实凭证/不真钱/不 live/不部署/不 push/publish；
  不做统一 trait 与 A/TW 客户端改造（另立里程碑）；不改现有 `submit_order`/`submit_order_routed`/`cancel_order`
  签名与请求字节。
- 交付物/验收：见 `TODO-M11.md` §1 与验收标准。
- 滚动计划 / ETA（2026-12-24）：09:30 前立项 docs commit + spawn test(red) lane；首跑窗口 08:30–09:40 只写
  red/fixture 不跑 cargo/evidence，09:40 后跑 green/verify；目标 12-24 12:00 CST 前完成 verify/accept +
  `commit_request`（最晚 12-24 15:00 CST）。
- 风险 / 回滚：replace/cancel_routed 端点为客户端契约提案（ft_server 并行 lane 另行落）；本 M 仅 wiremock/fixture，
  不视为生产可用；增量 additive 字段/方法，旧响应缺省走 `None`/非终态 fail-closed；回滚 = revert 本 M 提交。

### M12 — 12-28 实盘准备（D206）——A/TW typed cancel/replace/部分成交 + live 写门禁默认关 + 错误分级 + 协议兼容/演练接口

- 背景：D206（用户 2026-12-24 14:20 CST「12-28 实盘继续推进，不要暂停」；D174/D176/D188 paused 口径作废；
  准备≠现在下真钱，真实账户启用/实盘下单/参数切换仍须用户最终批准；不改服务端 live gate/不打印凭证/不部署）。
  main 要求 broker_client 恢复 12-28 实盘准备 lane 并更新 PLAN/TODO/ops-backlog/关键路径清单。
- 目标：
  1. **live 写门禁默认关（A + TW）**：`with_live_writes(bool)` 默认 false + `with_live_approval(...)` +
     `live_write_gate_open()`；A 非 mock/dry-run submit、cancel、replace 与 TW 非 mock `submit_stock_order`
     （含 cancel/replace）默认 `Error::InvalidRequest` 零 HTTP；mock/dry-run/`submit_mock_order`/
     TW `mock=true`/mock 账户管理仍允许；`with_mock_only(true)` 旧行为保持；既有 wiremock 测试显式 opt-in
     且请求字节/golden 不变；
  2. **A/TW typed 部分成交/余量/增量 + 状态 fail-closed**：A `Order::{is_partially_filled,
     filled_quantity_value, remaining_quantity, filled_delta}`；TW `TwOrderState` parse/is_final/
     is_partially_filled/is_working + `OrderRecord` 同口径 helper；非法/回退/超量 → `None`/false；
  3. **统一错误分级**：`ErrorClass`（13 类）+ `Error::class()/is_retryable()/is_ambiguous()/is_definite()`；
     写 POST 仍不自动重试/不换键；既有 `Error` 变体/Display/重试策略不变；
  4. **协议兼容 + 演练接口 + 文档**：A replace 非原子/新键/live Filled 在途 vs Confirmed 终态 vs mock Filled；
     TW 单字段 replace/同时改价量 400/mock vs real；`panic`/`resume`/`health`/`health_live` typed 演练入口；
     新增 `docs/12-28-live-critical-path.md`（含 ops-backlog BC-L1..L7），更新 `docs/a-client-api.md` +
     `docs/tw-client-api.md`；
  5. **测试**：新增 `tests/live_readiness.rs`（feature `client-a` + `client-tw`）wiremock/fixture 覆盖 gate 真值表/
     helper/错误分级/协议兼容/演练/既有 golden；`Cargo.toml` 仅新增 `[[test]] live_readiness`。
- 范围边界：影响文件见 `TODO-M12.md`（src/error.rs、src/client/a/{types,mod}.rs、src/client/tw/{types.rs,tw.rs}、
  tests/live_readiness.rs、tests/a_mock_readonly.rs、tests/unified.rs（仅 live gate opt-in 构造）、Cargo.toml、
  docs 三文件）；不改他仓/服务端 live gate/凭证/PAUSE/ARM/版本/CHANGELOG；不网络/不真钱/不部署/不 push。
- 交付物/验收：见 `TODO-M12.md` §1 与验收标准。
- 滚动计划 / ETA（2026-12-24 初版）：14:40 前 PLAN/TODO-M12/关键路径文档 commit_request → 批准后 commit 并 spawn
  test(red) lane；15:00 red、16:30 green、17:30 verify+accept+commit_request（最晚 20:00 CST）；
  12-26/27 演练窗口由 ops_request 另行审批（本仓不部署）。
- **2026-12-28 恢复（用户 14:52 CST「继续推进A股和台股的定投」；D228 暂停解除，D206 准备 lane 恢复）**：
  基准 HEAD `dadef09`（M13 已合并；M12 的旧 E1 驻留单补丁已由 M13 落地，E1 不作为本 M 验收证据）。
  14:22 CST `scope_check(M12)` PASS；已启动 test red lane `broker_client-M12-958652`（dispatch
  `ctx_0c47393a866a`）。滚动 ETA：red handoff 15:30 → todo green 17:15 → test verify 17:45 →
  plan accept + commit_request 18:00（硬底线 18:30 CST）→ 经批准 commit（不 push/不部署/不真钱）。
  计划修订：TW `OrderRecord` 增加真实 wire `filled_qty`/`filled_quantity` 双读与真实形状 wiremock fixture；
  既有 `Error::is_retryable` GET 重试语义不得回归；`docs/12-28-live-critical-path.md` 为更新而非新建。
- 提案（2026-12-28，未立项，待 main 确认）：→ **已转正式草案 M14/M15（见下）**
- **2026-12-28 M12 收尾（15:00–16:00 CST）**：
  - M12 已验收/已合并 canonical：lane `broker_client-M12-958652` 单 commit `fd24729f`（parent canonical
    `9115592`，15 文件 full-diff）→ main `lane_merge(local)` 回归通过 → **canonical merge `9f1fc7b8`**；
    lane released。证据 E1–E22（red 101 → green/verify/回归全 exit 0）；冻结测试 hash `844df24c…`；
    `docs/evidence/M12.jsonl` + `docs/milestones/M12/handoff.md` 已入库；未 push/未部署/未真钱。
  - **2026-12-28 14:45–14:46 新决定（main 转 proxy/user）**：
    1. 用户批 **台股 00635U 5 股实盘测试单** 定 **12-29 09:00–09:30 CST** 零股窗（前置 12-29 08:45 CST
       前完成 VPS 部署 main HEAD、600 subaccounts 1:1:1、临时 live gate、一次受控 PROD 登录/演练、临时
       `[risk]` 限制、余额只读、fail-closed；ops 执行，proxy 预批 routine ops）。**Tier 0 走 ops 直调
       VPS HTTP（broker_client 非硬依赖）**；若后经 TwClient，需 M12 gate 默认关 + 明确批准。
    2. **A 股 512690/159707**：用户批 **先 12-29–31 模拟（M45/M48）后**再报实盘审批；默认参数 200 股/腿 +
       1 母单/日（D176）；参数/真实账户/上限/窗口须用户最终批准；`live_enabled=false` 保持。
    3. **broker_client 0.5.0 供 ft_slicing 暂用本地 path 依赖**（`../broker_client`，按 canonical SHA 记录，
       **不 crates.io publish**；M12 合并后再定 0.5.0 版本/CHANGELOG；BC-L7 仍用户决定 tag/publish）。
    4. **a_server 已立 M20**（mock 驻留单原子 scope cancel/replace 契约，代理 14:40 决定；排期 12-29 12:30
       起，M18 合入后；仅离线/mock），供本仓 **M15** 后续；M14 不依赖 M20。
    5. live 写门禁默认关保持不放宽；不真钱/不部署/不 push。
- 风险 / 回滚：默认 live 写关闭为 D206 明确行为变更（fail-closed），未 opt-in 调用方会返回 InvalidRequest；
  mock/dry-run/mock 账户路径不变；TW cancel/replace 在 gate 关闭时被客户端拒绝（紧急撤单由 ops/直连 HTTP 承担，
  取舍待 main/用户确认，默认不放宽）；回滚=revert 本 M commit；不改服务端/配置/数据。

### M14 — A 股 live typed 后续（`sync_order`/`fills[]`/`reconcile`/`health.live_gate` + 协议兼容）

- 状态：**accepted/committed**（TODO 验收 sha `0c50df00`；实现 commit `ebdaae6b`；E1–E5 全 exit 0；`tests/live_followup.rs` 33 passed；无 TDD lane（todo 共享工作区）；不 push/不部署）。
- 背景：2026-12-28 只读盘点（12-28 live 关键路径 B7 跨仓 typed client 对齐）；a_server `M18`（已验收 `eedd1db6`，
  合入 `eb023e7` / merge `3d82a40`，`feat/quote-unavailable` HEAD `90e92d5`；`docs/live-20261228-contract.md` §1/§4/§6/§7 +
  `docs/api.md`）提供 `/health` + `/v1/health` additive `live_gate:{live_enabled,live_ready,blocking_reasons[]}`；
  `POST /v1/orders/{client_order_id}/sync`（`SyncOrderResponse`：`client_order_id`/`status`/`status_semantic`/
  `is_final`/`symbol`/`mock`/`contract_id`/`filled_quantity`/`fill_price`/`filled_at_ms`/`fills[{seq,price,quantity,filled_at_ms}]`
  空时省略/`message`；幂等按 `(order_id, seq)`）；`GET /v1/reconcile?day=YYYY-MM-DD`
  `{day, ok, diffs[{kind,symbol,local,account}]}` 只读；M12 未含（已记 BC-L8）；**不依赖 a_server M20/M19 部署**。
- 目标（详见 `TODO-M14.md` §0.1；影响文件 5 个）：
  1. `AClient::sync_order`：单跳 POST sync；门禁顺序 `mock_only`（`mock-only`）→ live write gate（`live write gate`+
     `approval`）→ COID 校验，全部 `InvalidRequest` 零 HTTP；回执 fail-closed（COID 匹配、`is_final` 必在与
     `status_semantic` 一致、语义已知、`mock==false`、`fills` 逐项 typed 正数严格递增、`filled_quantity`/`fill_price`
     与 fills 一致），非法 → `Decode`；缺省 fills → 空不伪造；不重试/不重定向/不换键/不本地重复累加；
     403 `live_disabled`→`Api`+Permission、mock 400→Validation；
  2. `AClient::reconcile(day)`：只读 GET（不受 gate/mock_only 限制）；严格公历 `YYYY-MM-DD`（不 trim、零 HTTP、
     不引入 chrono）；`ReconcileReport{day,ok,diffs,extra}` + `is_ok()` 仅 `ok==Some(true) && diffs==Some([])`；
     `day` 回显不一致/非法类型 → `Decode`；无副作用；
  3. `LiveGateStatus` + `a::Health.live_gate` additive typed（缺省 `None`、缺字段 `None`/空、`is_ready()` 仅
     `Some(true)`、无凭证泄漏、旧 golden 不变；`HealthLive` 不变）；`OrderStatusSemantic` +
     `Order::status_semantic_kind`（`status_semantic`/`fills` 留在 `extra`，不破坏 M10/M13-3 断言）；
     `OrderFill` 别名 + `src/lib.rs` 重导出；
  4. `tests/live_followup.rs`（`#![cfg(feature = "client-a")]` 自动发现，**不改 Cargo.toml**）+ `docs/a-client-api.md`；
     不改版本/CHANGELOG/Cargo.lock/依赖/features/src/error.rs/src/http.rs；不改他仓/服务端/凭证；不真钱/不部署/不 push。
- 依赖：**已满足**（a_server M18 已验收/合入；main 2026-12-29 08:41Z 立项指令 `msg-20261229-482118-r50h`）；复用 M12。
- 压缩计划 / ETA（用户 2026-12-29 16:38 CST `msg-20261229-533818-o0b6` 要求压缩关键路径）：12-29 09:30Z 前
  TODO `todo_ready` + commit_request；10:30Z 前 test red lane；15:00Z 前 todo green；17:00Z 前 verify+accept；
  12-30 12:00Z 前 commit 合入（不 push），供 ft_slicing M95 接入并留出 12-30 Air/ops 闭环窗口。

### M15 — A 股驻留 mock scoped cancel/replace（a_server M20 已收口 `48ff7ff`；已收口）

- 状态：**accepted/committed**（docs 立项 `3981ab08`（5 files，approval `ap-myco6q5h-6136a3`）；lane commit `6572b35`（6 files +2194/-8，approval `ap-mycpz6ya-ce589a`）→ canonical merge `639dd669`（Merge lane `broker_client-M15-0eac05`；local 回归 rc=0；lane 已释放）；受验 SHA `3981ab08`；TDD red E1 → green E2–E13 → verify E14–E21 全 rc=0；E22 收口只读断言；Linus 🟢；详见 `TODO-M15.md` §收口记录）。
- 背景：M13 交付后 M17 共用 `POST /v1/orders/{id}/cancel`/`replace` 缺原子 mock/account/resting scope 校验；
  a_server M20 定稿（选 A，受验 `e402e9a9` → lane `3230145c` → merge `11b1a4d8` → 收口 `48ff7ff`）：
  请求 additive `scope {account, symbol?, parent_id?}`（缺席=legacy 逐字不变；畸形 → 400 `*_scope_invalid`），
  顺序 400 语法 → scoped 404 `not_found`（legacy 404 仍 `code="error"`）→ 409 `*_scope_mismatch`
  （mock=true + dry_run=false + resting + account/symbol/parent_id 精确匹配；零变更/脱敏 message）→ 终态幂等，
  校验+写在同一 `order_gate` 临界区；契约真源 `stock_broker_a_server/docs/mock-resting-scope-contract.md` §8。
- 目标（详见 `TODO-M15.md` §0–§1）：
  1. `RestingMockScope` typed 模型（精确序列化 `{account, symbol?, parent_id?}` + 本地校验）+
     `ScopedCancelRequest`/`ScopedReplaceRequest`（不改既有 `CancelRequest`/`ReplaceRequest` 序列化 golden）；
  2. `AClient::cancel_resting_mock_order`/`replace_resting_mock_order`：必须 `with_mock_only(true)`、
     显式 account 与 scope.account 一致、COID 合法、replace 校验与 dry_run 拒绝，违规 `InvalidRequest` 零 HTTP；
     single-hop 写（不重定向/不重试不换键/不先 GET/不降级无 scope）；
  3. 响应 `Order` fail-closed 校验**M20 实际返回字段**（COID 精确、status/status_semantic/is_final 一致、
     fills 结构、cancel 仅终态、replace price/quantity/replace_status 与请求一致）→ `Error::Decode`；
     **注意**：M20 成功响应（`CancelOrderResponse`/`ReplaceOrderResponse`）不携带 `mock`/`dry_run`/
     `mock_execution`/`symbol`/`account`/`parent_id`（实测 `src/engine/order.rs:497-596`；契约 §8 第 2 列
     「成功走既有 M17 响应」），草案旧文「响应校验 mock=true/dry_run=false/resting」不可实现，以实测/契约 §8
     第 2 列为准；服务端同临界区 scope 校验是唯一安全边界；
  4. 服务端 400 `*_scope_invalid` / 404 `not_found` / 409 `*_scope_mismatch` 保留 `Error::Api` code+status
     （class：400 Validation、409 IdempotencyConflict、404 `not_found` NotFound）；
  5. 不改 M13 三入口语义/既有测试；泛用 cancel/replace 在 mock_only 下仍零 HTTP 拒绝；`with_live_writes`
     默认关不影响 mock-only 新入口；
  6. `tests/a_mock_resting_scope.rs` + `docs/a-client-api.md`；不改版本/CHANGELOG/依赖/Cargo.lock；
     不改他仓/服务端/凭证；不真钱/不部署/不 push。
- 依赖：**已满足**（a_server M20 已收口 `48ff7ff`；broker-main item 456 派单 2027-01-01）；可复用 M12 ErrorClass/helper。
- 收口（2027-01-01）：TDD lane `broker_client-M15-0eac05`（test red E1 exit 101 仅缺新 API 编译错 → todo green E2–E13 → test verify E14–E21 全 exit 0：定向 14/14、`--all-features`、默认、`+1.89.0 clippy -D warnings`、`fmt --check`、`git diff --check`、受保护路径零 diff）→ plan accept（2027-01-01T08:13:48.211Z）→ lane commit `6572b35`（approval `ap-mycpz6ya-ce589a`）→ merge `639dd669`（local 回归 rc=0）→ 收口 docs/evidence E22。冻结测试仅 Q-broker_client-M15-001 裁定 A 一行 borrow 修正（hash `ad3c943c…`→`49b673a2…`，handoff_note 接受）。事实校正：M20 成功响应不含 `mock`/`dry_run`/`mock_execution`/`symbol`/`account`/`parent_id`/`filled_quantity`，客户端 fail-closed 只校验实际返回字段；客户端不可自证 mock/resting，服务端同 `order_gate` scope 校验为准（broker-main 2027-01-01 确认）。非阻塞改进：`ScopedReplaceRequest::validate` 与 `ReplaceRequest::validate` 规则/文案重复可共用 helper。

### M18 — 0.5.0 发布材料收口（docs-only）

- 状态：**accepted/committed**（主提交 `ebdaae6`；docs-only；`TODO-M18.md`；2026-12-31）。
- 背景：0.5.0 发布准备自 2026-12-22（M7/M9）后，M10–M14 陆续合入 canonical（`119cd1ca`/`e361b455`、
  `00002c16`/`7ded5b33`、`fd24729f`/`9f1fc7b8`、`d76c169c`/`dadef091`、`ebdaae6b`），但 `CHANGELOG.md`
  `[0.5.0]` 未覆盖 M10–M14、PLAN/TODO 仍有 `todo_ready` 旧状态、README/契约仍写 ft_server「尚未部署」、
  `docs/release-0.5.0.md` 范围表仍只到 M8；用户 item 121 已批准 0.5.0 发布（tag/push/`cargo publish` 由用户本人执行）。
- 目标：
  1. `CHANGELOG.md` `[0.5.0]` 补 M10–M14 条目（以实际合并 sha/内容为准，既有条目不改）；
  2. `PLAN.md` M10–M15 行 + §6 M14/M15 状态、`TODO-M10/M11/M12/M14` 正文状态改为 accepted/committed 实际 SHA；
     M15 标 blocked-by a_server M20（延后）；
  3. `README.md`、`docs/ft-client-contract.md`、`docs/ft-client-api.md` 去掉 `stock_broker_ft_server`「尚未部署」旧话，
     以 `infra/inventory/services.yaml`（leaf `127.0.0.1:8789` `ft-broker-http.service`，dry-run，2026-12-29 只读 active）
     为事实源；不写未验证部署事实；
  4. `docs/release-0.5.0.md` 范围表补 M10–M14、复跑只读 `cargo publish --dry-run`/测试/打包检查、补「用户本人执行」
     精确命令 checklist（每步注明 agent 不执行 + 失败/回滚处置）；
  5. `docs/a-client-api.md`、`docs/12-28-live-critical-path.md` 同步 0.5.0 状态/BC-L8/L9 事实。
- 范围边界：docs-only（含 `CHANGELOG.md`、`README.md`、`docs/**`、`PLAN.md`、`TODO-*.md`）；不改 `src/`/`tests/`/
  `Cargo.toml`/`Cargo.lock`/版本；不 tag/push/publish/部署；不改他仓。
- 交付物：见 `TODO-M18.md` §1。
- 验收标准：见 `TODO-M18.md` 验收标准。
- 证据要求：`evidence_run(M18)` 记录 `TODO-M18.md` §4 命令。
- 风险 / 回滚：纯文档；回滚 = revert 本 M 提交。

### M16 — A 股 `reconcile` / `sync_order` 证据 typed 对齐 a_server M27–M29（T3；additive）

- 状态：**accepted/committed**（merge `16b5835`；lane commit `7bcfc66`；`TODO-M16.md`；2026-12-31）。
- 背景：12-31 T1 事故证明 `ReconcileReport::is_ok()`（仅 `ok==Some(true) && diffs==Some([])`）会把“快照陈旧/面板未读
  导致全盲”判健康；a_server M27（`2e82d2e2`）/M28（`d57dc8e7`）/M29（`bb3e3d5`，canonical `23565a09`，未部署 Air）
  已改为 fail-closed 并在 wire 输出 `evidence` + 新 diff kinds + sync `evidence.recovery_candidates`。本 M 只读对齐真实 wire
  （不猜、不改 a_server），新增客户端派生 `verified` / `is_authoritative_ok()`，旧 `is_ok()` 语义不变。
- 目标（详见 `TODO-M16.md` §0/§1；影响文件 5 个）：
  1. `ReconcileReport.evidence: Option<ReconcileEvidence>`（`snapshot_captured_at_ms`/`snapshot_age_ms`/`positions_available`/
     `orders_available`/`trades_available`/`transactions_day_count`/`trades_day_count`/`positions_today_qty_available`/`sources_used` +
     `extra`）；`ReconcileDiffKind` 新增 `BrokerActivityUnrecorded`/`LocalFillUnmatched`/`AccountCoverageMissing`/`SnapshotStale`
     （保留 M14 既有 `PositionQuantity`/`CashChange`/`Turnover`；未知 kind 原样保留不丢）；
  2. 派生 `verified`（非 wire 字段；109 定稿规则）：`ok==true && diffs==Some([]) && evidence 全可用 && snapshot_age_ms>=0 且
     <= 阈值 && snapshot_captured_at_ms>0`；阈值单一常量 `DEFAULT_RECONCILE_MAX_SNAPSHOT_AGE_MS = 300_000` + 带参可配置 API；
     `is_authoritative_ok()` 仅 `verified==true` 放行；`is_ok()` 不变；
  3. `Order::sync_evidence()` / `recovery_candidates()` typed 视图（`evidence.recovery_candidates[{contract_id,price,quantity,
     trade_id,trade_date,trade_time}]`；`evidence` 仍在 `extra`，`Order` 布局不变；旧 payload 无 `evidence` 兼容；畸形 → `Decode`）；
  4. `tests/a_reconcile_coverage.rs`（wiremock；旧 payload 回归 + 阈值边界 300000/300001/负值/缺失 + 已知/未知 kind + sync 候选/负例）
     + `docs/a-client-api.md`；不改版本/CHANGELOG/Cargo/他仓；不网络/不真钱/不部署/不 push。
- 交付物/验收：见 `TODO-M16.md` §1 与验收标准。
- 证据要求：`evidence_run(M16)` 记录 `TODO-M16.md` §4 命令；用例名 + 真实 rc + 关键 diff 留 item 109 并发 risk-main。
- 风险 / 回滚：全部 additive；旧 payload 无 `evidence` → `verified=false`（fail-closed）；回滚 = revert M16 提交。

### M17 — TwClient 只读 live gate / readiness typed（T4；additive）

- 状态：**accepted/committed**（merge `38ee702`；lane commit `91a07e7`；`TODO-M17.md`；2026-12-31）。
- 背景：TW 01-08 live 前置；`TwClient` 无 subaccounts/readiness/live_gate typed 只读面；tw_server M8（`docs/api.md` §12、
  `subaccounts.py:581-624`、`http.py:1054-1079`）提供只读 `/api/v1/subaccounts` 与 `/api/v1/subaccounts/{id}/readiness`。
- 目标（详见 `TODO-M17.md` §0/§1；影响文件 5 个）：
  1. `TwLiveGateState`（`closed`/`not_approved`/`open` + fail-closed `Blocked`；sim `false`/未知/缺失/类型不符 → `Blocked`）；
     `TwReadinessReason` 四枚举 + 未知 reason 原样保留；`TwReadiness`（`config_mode_600`/`ready_for_real_orders`/`reasons` +
     `extra`；`ready_for_real_orders` 只从 readiness 读、`true` → anomaly 告警信号、`config_mode_600=false`/缺失 → 未就绪）；
     `TwSubaccountReadiness` / `TwSubaccountList` / `TwSubaccount`（列表/详情顶层 `live_gate: bool` 独立类型；`live_orders_blocked`
     以 wire 为准，缺失 fail-closed true）；
  2. `TwClient::list_subaccounts()`、`subaccount_readiness(id)`（只读 GET、不受 live write gate 限制、非法 id 零 HTTP）；
     不新增 `route_key`/`subaccount_id` 请求字段（请求体逐字节不变，新增回归护栏）；
  3. `tests/tw_readiness.rs`（closed/not_approved/open/unknown/缺字段/非 200/sim false/顶层缺 ready_for_real_orders/
     ready_for_real_orders=true 告警/config_mode_600=false + 请求体逐字节回归）+ `docs/tw-client-api.md`；
     不改版本/CHANGELOG/Cargo/他仓/写入口；不网络/不真钱/不部署/不 push。
- 交付物/验收：见 `TODO-M17.md` §1 与验收标准。
- 证据要求：`evidence_run(M17)` 记录 `TODO-M17.md` §4 命令；用例名 + 真实 rc + 关键 diff 留 item 110 并发 risk-main。
- 风险 / 回滚：全部 additive 只读；未知 live_gate fail-closed 不误解为 open；回滚 = revert M17 提交。

### M19 — 0.5.0 发布后回填（docs-only）

- 状态：**accepted/committed**（主提交 `ec622fa`；docs-only；`TODO-M19.md`；2026-12-31）。
- 背景：`broker_client 0.5.0` 已由用户本人发布并验证（crates.io `0.5.0` created `2026-12-31T09:07:35Z`、`yanked=false`、
  checksum `b068197d9c035f0560bad569c40e97db574a2f045cf9b10db57b994937b28042`；远端 `v0.5.0^{}` =
  `38ee702db4533f55aefcdfeeedc3b792521eedf4` = canonical HEAD，annotated tag `a550b949`；proxy 17:50 CST 复核 +
  本仓 2026-12-31 只读复核一致）。`docs/release-0.5.0.md` §5 第 8 步要求发布后回填文档状态。
- 目标：
  1. `docs/release-0.5.0.md` 追加「发布结果」小节（发布日期/时间、tag SHA、crates.io checksum、只读复核事实）；
  2. `README.md`、`docs/ft-client-api.md`、`docs/a-client-api.md` 中「未发布 / 尚未打 tag 或发布 / 尚未执行」状态改为「0.5.0 已发布」；
  3. 只改上述 docs（+ PLAN/TODO-M19/evidence 书签）；不改 `src/`/`tests/`/`Cargo.toml`/`Cargo.lock`/`CHANGELOG.md`/版本；
     不 tag/push/publish/部署。
- 交付物/验收：见 `TODO-M19.md` §1 与验收标准。
- 证据要求：`evidence_run(M19)` 记录 `TODO-M19.md` §4 命令。
- 风险 / 回滚：纯文档；回滚 = revert 本 M 提交；不回改已发布包内容（不重发同一版本）。

### M20 — 文档真源收口（docs-only）

- 状态：**accepted/committed**（`TODO-M20.md`；docs-only；Linus 🟢；E1 真源校验/E2 链接校验（14 篇）/E3 `git diff --check` 全 exit 0；主提交 `afc89933`；approval `ap-mybqcecd-1fa11e`；plan `milestone_accept`（force，docs-only 无 TDD lane）；item 275；不部署/不 push）。
- 背景：audit 连续 4/4 FAIL 均为文档真源类（无 `docs/index.md`、`README.md`/`PLAN.md`/主题文档无 `last_verified`、历史 TODO 未标归档、README 有旧状态）；事实基线 canonical HEAD `ec622fa`（0.5.0 已发布，M19 已提交）。
- 目标（详见 `TODO-M20.md` §0/§1；不重开代码 lane）：
  1. 新建 `docs/index.md` 真源表（主题 → 权威文档 → `last_verified` → owner）；写明 `PLAN.md` 是里程碑状态真源、`docs/index.md` 是文档索引真源、`docs/milestones/**/handoff.md` 是 TDD 冻结证据（不改写）、`docs/evidence/*.jsonl` 机器写入、`docs/agent-questions.md` 属流程记录（不作事实索引）；历史归档口径；事实优先级 代码/git/线上实测 > 文档；
  2. `README.md`、`PLAN.md`、主题文档（`a-client-api`/`tw-client-api`/`ft-client-api`/`ft-client-contract`/`r12-loopback`/`release-0.5.0`）头部加 `last_verified`（2026-12-31 + canonical HEAD `ec622fa` + 校验方式 `git rev-parse HEAD` + PLAN 状态）；
  3. 过时/重复文档原位 SUPERSEDED（保留历史/审计记录、不断链）：`12-28-live-critical-path.md`、`a-client-coverage-audit.md`、`broker-a-mock-readonly-scoping.md`、`m13-3-a-order-status-mapping.md`；历史 `TODO-M1..M14/M16..M19` 文首 SUPERSEDED 横幅（`TODO-M15.md` 仍 planned/blocked，不标归档）；
  4. `README.md` 现状与代码/git 一致（0.5.0 已发布、项目结构、文档索引指针）；
  5. 文档规则写入 `docs/index.md`（新/改权威文档带 `last_verified`；只改真源、不新增平行文档）。
- 边界：docs-only；不改 `src/**`/`tests/**`/`Cargo.toml`/`Cargo.lock`/`rust-toolchain.toml`/`config/**`；不跑 `cargo`；不改 `docs/milestones/**/handoff.md` 与手写 `docs/evidence/*.jsonl`；不改 `docs/agent-questions.md`；不部署/不 push；编辑只用 Edit/apply_patch（根 `CLAUDE.md` §6.15）。
- 交付物/验收：见 `TODO-M20.md` §1 与验收标准。
- 证据要求：`evidence_run(M20)` 记录 `TODO-M20.md` §4 命令。
- 风险 / 回滚：纯文档；回滚 = revert 本 M 提交。

### M21 — 第二波代码自查 P1 最小修复（BC-1/BC-2/BC-3/BC-5/BC-6/BC-7）

- 状态：**accepted/committed**（TDD：red E1 → green E2–E7 → verify E8–E16 全 rc=0；lane commit `6db2e199d74d03f2bd08e42899057d5d7bc8c5fa` → merge `9f31c1a88a20803f00fb96f527e0bf963d6e9078`；approval `ap-mybwirhe-d9a871`；只改 broker_client 源码/测试/文档；不发布 0.5.1/不 push/不部署/不改 a_server 或 tw_server；2027-01-01）。
- 依据：只读审查报告 `/tmp/broker-code-review-20270101/broker_client_protocols.md`（BC-1/2 P1、BC-3/5/6/7 P2→Proxy 裁定 BC-5/BC-6 升 P1 并入、BC-3 顺手修、BC-7 小并入；BC-4/8/9/10/11/14 留 P2 backlog，不排期；BC-12/13 属 `trading_protocol` CI 门禁，Proxy 另派小 M）+ plan 逐项源码/服务端只读复核（见 `TODO-M21.md` §0 表）。
- 目标（详见 `TODO-M21.md` §1；TDD 任务 T1–T8）：
  1. **BC-1**（确证缺陷）：`Cached.cached_at` 与 `AEvent::QueryCacheHit.cached_at` 只按 JSON string 解析，而 a_server 发 `Option<u64>` epoch-ms 数值（`a_server http.rs:1086-1089/1131-1137/1337-1344`、`engine/events.rs:145-155`）→ 生产恒 `None`。修复：保留 `Option<String>`（不破 0.5.0 已发 API 与 `ft_slicing`/`ex_monitor` 的 `.as_deref()`），自定义解析 number（u64/i64→十进制字符串）+ string（原样保留），`Cached`/`QueryCacheHit` 同改，补真实 a_server 响应样本回归（flat account / wrapped positions/orders / WS `query.cache_hit` / `live_account_view().as_of`）。
  2. **BC-2**（P1 风险）：WS `connect_async` 无超时、读方向无心跳/空闲超时；A 服务端无主动帧（仅 text `ping`→`pong`），TW 服务端 30s heartbeat 但客户端无读超时 → 半开隧道静默挂死且不重连。修复：A/TW `connect` 包 `tokio::time::timeout(config.timeout, ...)`（超时 `Error::Timeout`）；A 侧 15s text `"ping"`、过滤 text `"pong"` 不转发、读空闲 30s；TW 侧读空闲 90s（>2×30s）；超时发 additive `Unknown { type_name: "_idle_timeout", .. }`（不改既有事件名/枚举，文档化）→ 触发重连；不改 a_server。单元测试用内部 `run_event_loop_with_timings`（毫秒级注入）；集成测试覆盖 connect timeout/`_connect_error`/`_stream_terminated`。
  3. **BC-3**（一致性，复核修正）：A/TW WS 硬编码 Bearer 忽略 `config.auth_method`；A 服务端 `ws_authorized` 同时接受 Bearer 与 `x-auth-token`（报告「→401」对 A 不成立），TW 服务端（HTTP/WS）只认 Bearer → WS 统一复用 `config.auth_method`（`auth.rs:15-30`），TW 文档注明服务端只认 Bearer。
  4. **BC-5**（升级 P1，契约矛盾）：`HttpClient::new` 用 `reqwest::Client::new()` 默认 `ProtocolNacks` 重试（`retry.rs:196-197` max 2；`retry.rs:270-315` 仅 h2 `GOAWAY(NO_ERROR)`/`REFUSED_STREAM` 触发，当前明文 HTTP/1.1 未触发）→ `HttpClient::new`/`single_hop` 共用 `.retry(reqwest::retry::never())`；离线无 h2/TLS 依赖无法 wire 层 red，验收如实说明，以编译+审阅+h1 单次连接护栏/既有不重试用例为准。
  5. **BC-6**（升级 P1，潜在重复下单）：默认 redirect `limited(10)`，A live 写 `submit_order`/`cancel_order`/`replace_order` 走默认 client 会跟随 307/308 重放 body → 共享 `HttpClient` 统一 `redirect::Policy::none()`（所有读写 single-hop，`Error::Http` 暴露重定向）；测试断言 307/308 不跟随、目标 0 请求。
  6. **BC-7**（小，并入）：live `submit_order` 无 price/quantity/id/symbol 校验、`ReplaceRequest::validate` 仅 `is_some()` → 抽共享 helper（coid/symbol 非空、price finite>0、quantity>0；`new_price` finite>0、`new_quantity`>0），mock/live submit 与 replace 同源零 HTTP 拒绝；合法请求字节不变。
  7. 文档：`docs/a-client-api.md`、`docs/tw-client-api.md`、`docs/index.md` 同步（数值 `cached_at` 归一、WS 超时/keepalive/`_idle_timeout`/auth_method/TW Bearer 事实、single-hop HttpClient 语义、P2 backlog 清单）。
- 非目标 / P2 backlog（只记清单，不排期不擅改）：BC-4（TW resubscribe 首败即 break + 毒化锁）、BC-8（FT typed 校验）、BC-9（FT 统一层丢 quantity_e8）、BC-10（TW→BrokerEvent 重序列化改写负载）、BC-11（统一层缺 UnifiedOrderState / TW/FT `is_final` None）、BC-14（错误码归一/TW 200 信封）；BC-12/BC-13（`trading_protocol` pb2 漂移门禁 + `--quant-core` 接线）Proxy 另派小 M。
- 边界：不改版本（仍 0.5.0）/CHANGELOG/Cargo.toml/Cargo.lock/依赖/features；不发布 crates.io / 不 tag / 不 push / 不部署 / 不 ssh / 不接真钱；不改 `stock_broker_a_server`/`stock_broker_tw_server`/他仓；编辑只用 Edit/apply_patch（根 `CLAUDE.md` §6.15）；cargo 持 `build.lock`、真实 rc、touch lane 源防共享 target 串。
- 交付物/验收：见 `TODO-M21.md` §1 与验收标准。
- 证据要求：`evidence_run(M21)` 记录 `TODO-M21.md` §2 命令（定向 `--test m21_p1_fixes` + `--all-features` 全量 + 默认全量 + `+1.89.0 clippy -D warnings` + `fmt --check`）；回执逐条含编号/severity/文件:行/失败场景/复核结论/commit sha+TDD 证据/现网与 0.5.0 影响。
- 风险 / 回滚：BC-1/3 兼容增量（类型/默认 Bearer 不变）；BC-2 新增 `_idle_timeout` 为 Unknown 事件名（additive）；BC-5/6 读 GET 亦不跟随重定向（生产直连端点无重定向）；BC-7 仅拒绝此前会发出的非法值；回滚 = revert 本 M 提交，无服务端/数据/部署影响。
- 验收/收口备注（Linus 🟢）：① BC-5 reqwest `ProtocolNacks` 仅对 HTTP/2 `GOAWAY(NO_ERROR)`/`REFUSED_STREAM` 触发，离线无 h2/TLS 依赖无法构造 red，以 `.retry(never())` 编译+代码审阅+h1 单次连接护栏/既有不重试用例为准（如实记录）；② 读 GET 现也不跟随重定向（统一 single-hop，已文档化+测试锁定）；③ A ping 发送失败复用 `_connect_error`（data 说明原因）；④ **已知取舍（broker-main nit）**：`build_single_hop_client().expect("build reqwest client")` 把 `reqwest::Client::new()` 的构建期 expect 保留为可能 panic 点（TLS 初始化失败本就不可用）；如需彻底消除可后续改 `HttpClient::new` 为 `Result`；⑤ P2 backlog 未做（BC-4/8/9/10/11/14）；BC-12/13 属 `trading_protocol` 另立小 M（item 324）；⑥ `ReplaceRequest.order_no` 空值校验未加（BC-7 范围外，记改进）。

### M22 — 文档 `last_verified` 去 HEAD 写死（audit FAIL-1；docs-only）

- 状态：**accepted/committed**（docs-only，无 TDD lane；主提交 `1e43184`（13 files，approval `ap-mybv51gl-faeb38`）+ README `fef31eb`（broker-main）；plan accept force；Linus 🟢；2027-01-01）。
- 依据：audit-main 抽检 broker_client（draw `20261231T174537Z-162486`）FAIL-1：`README.md:3` last_verified 写死 `ec622fa`（实际已前进）、`docs/index.md:3` 写 `66c33c5`、`docs/index.md:42` 规则 1 仍要求写 canonical HEAD → 每次提交即过期（item 335；broker-main 派单 msg_f703bf41c357）。
- 目标（详见 `TODO-M22.md`）：
  1. `README.md`、`PLAN.md`、`docs/index.md`、`docs/a-client-api.md`、`docs/tw-client-api.md`、`docs/ft-client-api.md`、`docs/ft-client-contract.md`、`docs/r12-loopback.md`、`docs/release-0.5.0.md` 与 4 篇历史快照头部 `last_verified` 改为 HEAD-agnostic：日期 + 代码基线 `142cc76` +「其后仅 docs-only 提交，HEAD 以 `git log -1` 为准」+ 校验方式；不写死 canonical HEAD；
  2. `docs/index.md` 文档规则 1 改为 HEAD-agnostic 口径；索引表补 `TODO-M22.md` 行；
  3. `README.md` 状态行对齐：M1–M14/M16–M20 已验收/已提交、M15 planned-blocked、M21 todo_ready、M22 docs-only。
- 边界：docs-only；不改 src/tests/Cargo/Cargo.lock/版本/CHANGELOG；不跑 cargo；不部署/不 push；编辑只用 Edit/Write（§6.15）。
- 交付物/验收：见 `TODO-M22.md` 验收标准。
- 证据要求：`TODO-M22.md` §2（`rg` 无 `canonical HEAD` 命中、`git diff --check` exit 0、`git diff --stat` 仅 docs）。
- 风险 / 回滚：纯文档；回滚 = revert 本 M 提交。

### M23 — 收口状态行与文档索引口径对齐（audit FAIL-1/FAIL-2；docs-only）

- 状态：**accepted/committed**（docs-only，无 TDD lane；主提交 `e309415`（6 files，approval `ap-myc6vkbp-953dfb`）；`evidence_run` E1–E3 全 exit 0；main 验收 2026-12-31T23:23:06Z（force，3 evidence）；Linus 🟢；收口回填见 `TODO-M23.md` §收口记录；2027-01-01）。
- 背景：M21（代码）/ M22（docs-only）均已验收/已提交，但收口抽检（console-main draw `20261231T231529Z-a3fd5c`；HEAD `9351726`，branch `release/v0.4.1`）发现 2 项低影响 docs-only FAIL：
  1. **FAIL-1**：`TODO-M21.md:9` 与 `TODO-M22.md:9` 正文状态行仍为「todo_ready（TDD：…）/（docs-only…）」，与 frontmatter `status: accepted`、PLAN §6 已记 accepted/committed 矛盾（`TODO-M21.md` §收口记录自述已验收/已提交）；
  2. **FAIL-2**：`docs/index.md:8`「`TODO-M20.md` 为最新收口记录」与 `:25`「最新已验收里程碑记录（M19…）」/`:26`「最新文档收口记录（M20…）」过时（M21/M22 已收口）。
  - 观察（非阻塞，本 M 不做）：`src/client/a/types.rs` 3369 行等大文件建议另立小 M 拆；M22 docs-only 无 evidence 文件（TODO-M22 未要求，非缺证，index 已注记）。
- 目标（详见 `TODO-M23.md`）：
  1. `TODO-M21.md:9`、`TODO-M22.md:9` 正文状态行改「已验收/已提交」（写受验/merge sha 与 approval）；TDD/流程描述移至下一行；确保 TODO 正文/frontmatter/PLAN §6 三处一致；
  2. `docs/index.md:8` 历史归档口径改为「最新收口记录：`TODO-M22.md`（docs-only）/ `TODO-M21.md`（代码）；`TODO-M20.md` 及之前为历史归档」（保留 SUPERSEDED 说明与历史内容）；`:25`/`:26` 表行指向 M21/M22 最新收口记录（M19/M20 保留为历史）；`:27`/`:28` 由「现行 TODO」改「最新收口 TODO」；补 `TODO-M23.md` 行；`:35` 补 M21 handoff、`:36` 证据日志范围更新为 `M1..M21`（注明 M22 docs-only 无 evidence 文件）；
  3. 新建 `TODO-M23.md`；`PLAN.md` 补 M23 行/§6；`scope_check` PASS、`evidence_run` 记录只读校验（grep 文本断言 + `git diff --check` exit 0）。
- 边界：docs-only；不改 `src/**`/`tests/**`/`Cargo.toml`/`Cargo.lock`/版本/CHANGELOG；不改冻结 `docs/milestones/**/handoff.md` 与手写 `docs/evidence/*.jsonl`；不跑 cargo；不部署/不 push；编辑只用 Edit/Write（根 `CLAUDE.md` §6.15）。
- 交付物/验收：见 `TODO-M23.md` 验收标准。
- 证据要求：`evidence_run(M23)` 记录 `TODO-M23.md` §2 命令（grep 断言 + `git diff --check` exit 0 + `git diff --stat` 仅 docs）。
- 风险 / 回滚：纯文档；回滚 = revert 本 M 提交。
- 验收/收口备注（Linus 🟢）：① 收口后 M23 自身成为最新已收口里程碑，`docs/index.md` `:8`/`:25`/`:26` 首项补 M23（M23/M22 docs-only、M21 代码；M20 及之前历史指针保留），避免刚修好的「最新」口径立刻再次过时；② 正文状态行与 frontmatter/PLAN 双写是漂移根源，约定「frontmatter+PLAN 工具为真源、正文同步」；③ `src/client/a/types.rs` 3369 行等大文件拆分另立小 M（本 M 不做）；④ M22 docs-only 无 evidence 文件（TODO-M22 未要求，非缺证）。

### M24 — 文档索引 README 行 last_verified 同步 + TODO-M23 任务勾选补齐（audit FAIL；docs-only）

- 状态：**accepted/committed**（docs-only，无 TDD lane；主提交 `4312b25`（5 files，approval `ap-mycdyx90-45f0f6`）；`evidence_run` E1–E3 全 exit 0；main 验收 2027-01-01T02:44:35Z（force，3 evidence）；Linus 🟢；收口回填见 `TODO-M24.md` §收口记录；2027-01-01）。
- 背景：algo-main 抽检 broker_client（draw `20270101T023525Z-01decc`；HEAD `a02ad21` clean；branch `release/v0.4.1`）1 项低影响文档真源 FAIL（item 424；Proxy 转 broker-main）：`README.md:3` `last_verified` 已为 `2027-01-01`（代码基线 `9f31c1a`；M1–M14/M16–M23 已验收/已提交），但 `docs/index.md:17` README 行 `last_verified` 列仍为 `2026-12-31（末更 2026-12-31；…）`（index 最后修改 `2b22345` 早 20 秒）；另 `TODO-M23.md` §1 T1–T5 任务清单未勾选（验收标准已勾）。
- 目标（详见 `TODO-M24.md`）：
  1. `docs/index.md:17` README 行 `last_verified` 改为 `2027-01-01（末更 2027-01-01；M23 收口 \`a02ad21\`；代码基线 \`9f31c1a\`；HEAD 以 \`git log -1\` 为准；M1–M14/M16–M23 已验收/已提交，M15 planned-blocked；M24 索引同步）`（与 `README.md:3` 一致；含日期 `2027-01-01` / 代码基线 `9f31c1a` / `HEAD 以 \`git log -1\` 为准`）；
  2. 顺带：`TODO-M23.md` §1 T1–T5 勾选 `- [x]`（仅任务清单，不改语义；在 `TODO-M23.md` §收口记录注记 M24 补齐）；`docs/index.md` 同步 `:3`/`:18`/`:19` 并补 `TODO-M24.md` 行；
  3. 防漂移：`evidence_run(M24)` 增加 grep 断言（`README.md:3` 与 `docs/index.md:17` 均含 `2027-01-01`、`9f31c1a`、`HEAD 以 \`git log -1\` 为准`、`M1–M14/M16–M23 已验收/已提交`；文档规则/README 无写死 HEAD）；`git diff --check` exit 0、`git diff --stat` 仅 docs/PLAN/TODO。
- 边界：docs-only；不改 `src/**`/`tests/**`/`Cargo.toml`/`Cargo.lock`/版本/CHANGELOG；不改冻结 `docs/milestones/**/handoff.md` 与手写 `docs/evidence/*.jsonl`；不跑 cargo；不部署/不 push；编辑只用 Edit/Write（根 `CLAUDE.md` §6.15）。
- 交付物/验收：见 `TODO-M24.md` 验收标准。
- 证据要求：`evidence_run(M24)` 记录 `TODO-M24.md` §2 命令（grep 断言 + `git diff --check` exit 0 + `git diff --stat` 仅 docs）。
- 风险 / 回滚：纯文档；回滚 = revert 本 M 提交（含收口回填提交）。
- 验收/收口备注（Linus 🟢）：① 本轮以最小改动对齐 `README.md:3` 与 `docs/index.md:17`（`2027-01-01` / 代码基线 `9f31c1a` / HEAD-agnostic / `M1–M14/M16–M23` 口径一致），并用 grep 断言钉住防漂移；② 长期更好的数据结构是索引行只引用 README 的 `last_verified` 不复制日期（改索引表结构另立小 M）；③ 收口时按事实把 `docs/index.md` 最新收口/文档收口指针首项补 M24、证据日志补 `M24.jsonl`；`README.md:3` 的 `M1–M14/M16–M23` 范围不改 M16–M24（README 在 plan ACL 外；与任务要求的 index:17 一致项保持一致）；④ 不改 README/源码/测试/Cargo/版本/冻结 evidence/handoff；⑤（M25 注行）本 M 的 E1 grep 断言口径（`M1–M14/M16–M23 已验收/已提交`、`M23 收口 \`a02ad21\``）为当时事实，已被 M25「收口自检只读 grep 断言」规则口径取代（见 `docs/index.md` 文档规则 6 与 `TODO-M25.md` §2）；`docs/evidence/M24.jsonl` 冻结不改写。

### M25 — README/索引口径对齐 + 收口自检只读 grep 断言规则（audit draw `20270101T032526Z-649606`；docs-only）

- 状态：**accepted/committed**（docs-only，无 TDD lane；主提交 `9336e1c`（6 files，approval `ap-mycfv02n-7901d6`）；`evidence_run` E1–E8 全 exit 0；main 验收 2027-01-01T03:35:22Z；收口回填见 `TODO-M25.md` §收口记录；Linus 🟢；2027-01-01）。
- 背景：audit draw `20270101T032526Z-649606`（HEAD `4f4bf30` clean；mpt 23/24 committed，仅 M15 planned；Proxy 转 broker-main）1 项低影响文档真源 FAIL（item 431，与 a_server f4dfeb 同款）：`README.md:3` 原「M1–M14/M16–M23 已验收/已提交，M15 planned-blocked」未含 M24（`4312b25`/`4f4bf30` docs-only，已收口）、无最新收口 M24 表述；`docs/index.md:17` README 行仍以 M23 收口 `a02ad21` 为口径（与 `:8`/`:26`「最新收口 M24」矛盾）；缺「收口自检只读 grep 断言」规则（a_server M55 已加）；M24 的 E 断言口径也钉在旧 `M16–M23`。
- 目标（详见 `TODO-M25.md`）：
  1. `docs/index.md:17` README 行 `last_verified` 同步同口径：`2027-01-01（末更 2027-01-01；M24 收口 \`4312b25\`/\`4f4bf30\`；代码基线 \`9f31c1a\`；HEAD 以 \`git log -1\` 为准；M1–M14/M16–M24 已验收/已提交（23/24；M22–M24 docs-only 收口，最新收口 M24；范围计数＝已验收/已提交 23 / M1–M24 范围 24，mpt status 含在途 M25 显示 23/25）；M15 planned-blocked；M25 索引同步）`；`README.md:3` 由 broker-main 用 Edit 改好，原样随本 M 同批提交（`WF_ALLOW_PATHS=README.md` + 理由）；broker-main 裁决（msg_fb314d14c8fc，A）保留 `23/24` 为 M1–M24 范围计数（不改 23/25、不回退 README.md:3）；
  2. `docs/index.md` 文档规则新增第 6 条「收口自检只读 grep 断言（M25 起，防 README/索引漂移）」：任何收口 `commit_request` 前须在 evidence 记录只读断言——`README.md:3` 的 M 范围/范围计数/最新收口/待办状态与 `docs/index.md` README 行一致；范围计数口径＝已验收/已提交数 / 所写 M 范围总数（不含在途 M），必等于 `mpt-workflow status` accepted/committed 数；mpt 总分母 = accepted + 在途 + blocked（`23/25` = 23 accepted + M15 planned + M25 在途），断言同时核数值关系；`README.md` 与 `docs/index.md` README 行同批（同 `commit_request` 或紧邻同批）提交；同日 grep 断言 exit 0；
  3. `docs/index.md:3`/`:18`/`:19`/在途区/证据范围补 M25（与既有风格一致）；`TODO-M24.md` §2 与本节 M24 备注注明旧 E 断言口径已被 M25 取代；PLAN 加 M25 行/本节 + 头部 M 范围对齐 M16–M24（23/24）；
  4. 流程：`scope_check` PASS、`evidence_run(M25)` 记录只读 grep 断言（README:3 vs docs/index:17/最新收口/范围计数 23/24 + mpt status `23/25` = 23 accepted + M15 planned + M25 在途 数值关系一致，且 README 与 index 同批）+ `git diff --check` exit 0；`commit_request`（files：`PLAN.md`、`TODO-M25.md`、`TODO-M24.md`、`README.md`、`docs/index.md`、`docs/evidence/M25.jsonl`）报 broker-main 审（Linus 完整版格式）；批准后 commit（不 push）+ 回报主提交 SHA；随后 main@broker `milestone_claim`→`complete`→`accept`；收口时按新 grep 断言把 `README.md:3` 更新为 M1–M14/M16–M25 已验收/已提交（24/25；最新收口 M25（本 M 主提交 sha））+ `docs/index.md` README 行/最新收口 M25 同批提交（README 由 broker-main Edit 或按流程）。
- 边界：docs-only；不改 `src/**`/`tests/**`/`Cargo.toml`/`Cargo.lock`/版本/CHANGELOG；不改冻结 `docs/milestones/**/handoff.md` 与手写 `docs/evidence/*.jsonl`；不跑 cargo；不部署/不 push；编辑只用 Edit/Write（根 `CLAUDE.md` §6.15）。
- 交付物/验收：见 `TODO-M25.md` 验收标准。
- 证据要求：`evidence_run(M25)` 记录 `TODO-M25.md` §2 命令（收口自检 grep 断言 + `mpt-workflow status` 实数一致 + `git diff --check` exit 0 + `git diff --stat` 仅本 M 需求文件）。
- 风险 / 回滚：纯文档；回滚 = revert 本 M 提交（含收口回填提交）。
- 验收/收口备注（Linus 🟢）：【品味评分】🟢 好品味（README 与索引行同口径 + 规则 6 把范围计数与 mpt accepted/在途/blocked 的数值关系写死，grep 断言直接核两者，消除分母口径歧义）；【致命问题】无；【改进方向】长期索引行只引用 README 的 `last_verified` 不复制日期（改表结构另立小 M）；① 计数口径冲突（`23/24` ＝ M1–M24 范围计数 vs mpt `23/25` 含在途 M25）已由 broker-main 裁决 A（msg_fb314d14c8fc）并写入规则 6 与 index:17；② 主提交 `9336e1c`（6 files，approval `ap-mycfv02n-7901d6`），README.md:3 为 broker-main Edit 原文（`WF_ALLOW_PATHS=README.md` + 理由）；③ 收口时按新 grep 断言把 `README.md:3`、`docs/index.md:17`、PLAN 头部/行/§6、TODO-M25 同批更新为 `M1–M14/M16–M25 已验收/已提交（24/25；最新收口 M25（9336e1c）；mpt status 24/25）`，去掉「在途」表述；④ 不改 src/测试/Cargo/版本/冻结 evidence/handoff。

### M26 — 代码审计 P2 修复：`ClientConfig` Debug 脱敏（BC-15）+ `default_headers` 保留键优先级（BC-16）（audit draw `20270101T073531Z-8607f7`）

- 状态：**accepted/committed**（TDD：red E1 exit101 → green E4 exit0 → verify E6–E10 全 rc=0；受验 `b9be3799` → lane commit `819c06be` → canonical merge `78d2a066`；approval `ap-myctswfi-101c7f`（代码）/`ap-mycp1683-9e2400`（立项 docs）；Linus 🟢；2027-01-01）。
- 背景：audit draw `20270101T073531Z-8607f7`（algo-main；HEAD `3981ab0` clean；item 470；Proxy handoff msg_ecdf292e9fd3；broker-main 派单）2 项代码级 FAIL（P2，建议视使用面升 P1）：
  1. **BC-15（安全）**：`ClientConfig`（`src/config.rs:14-19`）derive(Debug) 含 `pub token: Option<String>`；`HttpClient`/`AClient`/`TwClient`/`FtClient` 均 derive(Debug) 内嵌 → 任何 `{:?}` 日志/panic/错误上报输出 token 明文（与 M8「不暴露 token」口径冲突）。顺查发现 TW `LoginRequest`（`src/client/tw/types.rs:11-24`）derive(Debug) 含 `password`/`pfx_pass` 明文。
  2. **BC-16（逻辑/契约）**：`src/http.rs:192-208` 用 `RequestBuilder::header` 逐个 append 用户 `default_headers`，再 append 内置头（USER_AGENT/x-request-id/auth/CONTENT_TYPE）；reqwest `header()` 是 **append** 非 replace → 用户 `default_header("authorization", old)` + `token(new)` 会发两条 authorization（用户值在前 = 用户胜出），与注释「built-in cannot be overridden」相反；`x-request-id`/`content-type`/`user-agent` 同理重复。
- 目标（详见 `TODO-M26.md` §1；TDD 任务 T1–T4）：
  1. **BC-15**：`ClientConfig` 去掉 derive(Debug)，手写 `impl fmt::Debug`——`token` 输出 `Some("***")`（任意 `Some`）/`None`，其余字段正常；**不改 `token` 字段类型、不加 secrecy 依赖**；`HttpClient`/`AClient`/`TwClient`/`FtClient` Debug 随之内嵌脱敏；顺查 `LoginRequest` 同步手写 Debug 脱敏 `password`/`pfx_pass`（`account`/`pfx_path` 正常，Serialize 不变）；只读 grep 确认无其它 derive(Debug) 含 token/secret/password 出口。
  2. **BC-16**：`HttpClient::execute_attempt` 改 `reqwest::header::HeaderMap`——先按名（大小写不敏感、`HeaderName` 归一）`insert` 用户 `default_headers`，再 `insert` 内置头（`USER_AGENT`、`x-request-id`、按 `auth_method` 的 auth 头、有 body 时 `CONTENT_TYPE: application/json`）→ `HeaderMap::insert` = replace，内置胜出、每保留键恰 1 条；非冲突自定义头保留；非法 header name/value → `Error::Transport`（零 HTTP、不 panic、错误消息不含 value）；最后 `builder.headers(map)`。WS 握手已核：`a/ws.rs:117-129`、`tw/ws.rs:109-121` 用 `headers_mut().insert`（replace）无 append 问题；未应用 `default_headers` 为既有行为，本 M 不改（文档注明）。
  3. 测试（`tests/m26_redaction_headers.rs`，自动发现不改 Cargo.toml；wiremock 捕获 `received_requests()`）：`ClientConfig`/`HttpClient`/`AClient`/`TwClient`/`FtClient` Debug 不含 `SECRET` 且含 `Some("***")`、无 token 显示 `None`、其它字段可读；`LoginRequest` Debug 脱敏；`default_header("Authorization", old)` + `token(new)`（含大小写变体）→ 仅 1 条 authorization = `Bearer new`；`XAuthToken` 同理；`x-custom` 正常；`x-request-id`/`user-agent`/`content-type` 各恰 1 条且内置值胜出；无 body 不发 content-type；非法 header → `Error::Transport` 零 HTTP。
  4. 文档：`docs/a-client-api.md`、`docs/tw-client-api.md`、`docs/ft-client-api.md` 说明 Debug 脱敏与 `default_headers` 保留键优先级（内置胜出、大小写不敏感、非法 header → `Error::Transport`、无 body 不发 content-type、WS 握手不应用 default_headers）；`docs/index.md` 同步 M26。
- 非目标：不改 `token: Option<String>` 公共类型；不加 `secrecy` 或任何新依赖（`Cargo.toml`/`Cargo.lock` 不动）；不改版本（仍 0.5.0）/CHANGELOG；不改 `src/client/a/mod.rs`、`src/client/a/types.rs`、`tests/a_mock_resting_scope.rs` 等 M15 lane 文件；不改 WS 握手应用 default_headers（既有行为，另立小 M 才做）；不部署/不 push/不接真钱。
- 边界：仅本仓 `src/config.rs`、`src/client/tw/types.rs`、`src/http.rs` + `tests/m26_redaction_headers.rs` + docs/PLAN/TODO；编辑只用 Edit/apply_patch（根 `CLAUDE.md` §6.15）；cargo 持 `build.lock`（FIFO ticket + owner.pid + 单命令超时，禁 `cargo clean -p`，`touch src/lib.rs` 见 `Compiling broker_client`）、真实 rc、共享 `CARGO_TARGET_DIR`。
- 交付物/验收：见 `TODO-M26.md` §1/§3 验收标准（M26-A1..A9）。
- 证据要求：`evidence_run(M26)` 记录 red（expected fail）→ green → verify（定向 `--test m26_redaction_headers` + `--all-features` 全量 + 默认全量 + `+1.89.0 clippy -D warnings` + `fmt --check`）、只读 grep 断言、`git diff --check`、版本 0.5.0。
- 风险 / 回滚：Debug 文本脱敏不破公共 API（字段类型/方法签名不变）；请求头从 append 重复改为内置覆盖同名默认头（与既有注释契约一致，非冲突自定义头不变）；无服务端/数据/部署影响；回滚 = revert 本 M 提交。
- 验收/收口备注（Linus 🟢）：【品味评分】🟢 好品味（零依赖手写 Debug 脱敏且不改 `token: Option<String>` 公共类型；`HeaderMap` 单结构一次 insert 取代 append 分支，内置胜出语义自然，非法 default header 统一 `Error::Transport` fail-closed 且不泄 value）；【致命问题】无；【改进方向】① `default_headers` 值在 Debug 原样输出（文档注明勿放凭据，认证用 `token`）；② WS 握手仍不应用 `default_headers`（既有行为，另立小 M）；③ `default_headers` 同名大小写变体归并结果受 HashMap 顺序影响（契约已注明）；④ 顺查同源出口 `LoginRequest.password`/`pfx_pass` 已一并脱敏（BC-15-sweep）。TDD 证据：red E1 exit101（21 tests 6 passed/15 failed 预期断言）；green E4 exit0（21/21 passed）；verify E6 exit0（定向 21/21 + `--all-features` 全量 + 默认全量）、E7 exit0（锁内 `+1.89.0 clippy --all-targets --all-features -D warnings` / 默认 clippy / `cargo fmt --check` 全 0）、E8–E10 exit0（只读 diff --check、version 0.5.0、Cargo/Cargo.lock/CHANGELOG 零 diff、122 derive(Debug) 顺查仅 3 凭据字段均手写 Debug、WS `insert` 无 append）；E5 exit1 为旧文件票等待被 17:04 票规范中止（非代码失败）。冻结测试 `tests/m26_redaction_headers.rs` 按 plan 授权仅 rustfmt 3 处换行（sha `d8ff509e…` → `9f38b329…`，handoff 已登记 accepted change，`milestone_accept(force)` 原因已记录）。不改版本 0.5.0/Cargo/依赖/CHANGELOG/他仓；不部署/不 push。

### M27 — 文档真源收口（audit draw `20270101T172524Z-e39457` FAIL-D1/FAIL-D2；docs-only）

- 状态：**accepted/committed**（docs-only；无 TDD lane；主提交 `83bc7417`（16 files，approval `ap-mydaadhn-7f7dac`；README.md 为 broker-main Edit 同批）；受验 `83bc7417`；main 验收 2027-01-01T17:47:45.919Z；evidence E1–E8 全 rc=0（E6 为 awk 字段写法错误已弃用）；scope_check PASS；Linus 🟢；收口 2027-01-02；详见 `TODO-M27.md` §验收记录/§收口记录）。
- 背景：algo-main 01:4x 定时审核 broker_client（Proxy item 565，draw `20270101T172524Z-e39457`，HEAD `054786d` clean，origin==HEAD；mpt 26/26 全部完成）FAIL×2（低·docs-only），其余 7 项 PASS 接受：
  1. **FAIL-D1**：`TODO-M15.md:11` 写「M1–M26 已验收/已提交（26/26），M26 已验收/已提交（lane `819c06b`，merge/收口待完成）」自相矛盾（实际 M26 merge `78d2a066`、收口 `054786d`、PLAN M26 accepted/committed）；`docs/index.md:26/29` 仍列 TODO-M15 为最新收口之一。
  2. **FAIL-D2**：`docs/ft-client-contract.md`、`docs/r12-loopback.md`、`docs/release-0.5.0.md` 均写基线 `142cc76`「其后仅 docs-only 提交」，但之后有 3 次代码合并（M21 `9f31c1a`、M15 `639dd66`、M26 `78d2a06`）。
  - 非致命（记 backlog，不本 M 做）：校验缺口 / 重复模块 / CHANGELOG / 大文件 / Dec 27 陈旧目录。
  - push 来源 20:00 `release/v0.4.1` 更新为合法（proxy 已确认；本 M 不 push，push 由 broker-main 扫描后做）。
- 事实依据（2027-01-02 只读复核）：`git log --oneline --merges 142cc76..78d2a066` = `9f31c1a`（Merge lane M21）、`639dd66`（Merge lane M15）、`78d2a06`（Merge lane M26）；`git log --oneline 78d2a066..054786d` = `054786d`（M26 收口 docs-only）。故 `142cc76` 后并非仅 docs-only，代码基线应写 `78d2a066`。
- 目标（详见 `TODO-M27.md` §1）：
  1. **FAIL-D1**：`TODO-M15.md:11` 事实基准改「M15 已收口：受验 `3981ab08` → lane `6572b35` → merge `639dd669`；最新 M26 已收口 `78d2a066`/`054786d`（M1–M26 已验收/已提交，26/26）」（删矛盾句）；`docs/index.md` `:8`/`:26`/`:27`/`:29` 不再把 TODO-M15 列为「最新收口」（改「已收口/非最新」，M21–M25 行去掉重复「最新」前缀，仅 M26 为最新收口 TODO）。
  2. **FAIL-D2**：`docs/ft-client-contract.md`、`docs/r12-loopback.md`、`docs/release-0.5.0.md` 头部 `last_verified` 日期 `2027-01-02`、代码基线 `78d2a066`（记录 142cc76..78d2a066 间 3 次代码合并事实）；模板删「其后仅 docs-only 提交」句式，只留「代码基线 `<sha>`；HEAD 以 `git log -1` 为准」；现行 docs 头部（`README.md:3` 由 broker-main Edit、`PLAN.md:3`、`docs/index.md:3/:17`、`docs/a-client-api.md`、`docs/tw-client-api.md`、`docs/ft-client-api.md`）与 4 篇 SUPERSEDED 快照头部统一；`docs/index.md` `:23–25` 及 `:3`/`:17`/`:18–:22`/`:35–:38`/`:41` 同步。
  3. **规则 6/7**：`docs/index.md` 新增文档规则 7「活动 TODO / docs 头只读断言（M27 起）」——活动且 `status: accepted|committed` 的 TODO 状态行与现行 docs 头部 `last_verified` 不得出现 `待完成`/`todo_ready`/`planned`；`README.md:3`/`docs/index.md:17` 不得出现「其后仅 docs-only 提交」句式；附可直接执行的只读命令（exit 0）。
  4. **交付/流程**：`PLAN.md` M27 行/§6 + `TODO-M27.md` + `evidence_run(M27)`（diff-check/scope/mpt 实数/链接/断言 exit 0）+ README 如需计数/状态更新报 broker-main Edit；`commit_request` 报 broker-main（回 approval id + 文件清单 + evidence）；批准后 `commit`（不 push）回主提交 SHA/clean；随后 main accept → 收口 docs → broker-main 扫描并 push `release/v0.4.1`。
- 边界：docs-only（`PLAN.md`、`TODO-M15.md`、`TODO-M27.md`、`docs/**`；`README.md:3` 由 broker-main Edit）；不改 `src/**`/`tests/**`/`Cargo.toml`/`Cargo.lock`/`rust-toolchain.toml`/`config/**`/版本/`CHANGELOG.md`/冻结 `docs/milestones/**/handoff.md`/手写 `docs/evidence/*.jsonl`/历史 M 记录（含 `TODO-M22.md`、PLAN M22 历史行）；不跑 cargo；不 ssh/不部署/不 push；编辑只用 Edit/Write（根 `CLAUDE.md` §6.15）；检查保留真实 rc。
- 交付物/验收：见 `TODO-M27.md` §1/§3 验收标准。
- 证据要求：`evidence_run(M27)` 记录 `TODO-M27.md` §2 命令（`git log` 只读复核、活动 TODO/docs 头断言、README↔index:17 镜像断言、`mpt-workflow status` 实数、`git diff --check`、`git diff --stat` 仅本 M 文件、链接存在检查）。
- 风险 / 回滚：纯文档；无代码/依赖/行为变化；回滚 = revert 本 M 提交（含收口回填提交）。
- 验收/收口备注（Linus 视角）：【品味评分】🟢 好品味（删掉「其后仅 docs-only」这类随下一次代码合并立刻失真的自指句式，只留可随时用 `git log -1` 核对的基线 SHA；一条只读断言钉死活动文档头状态词，消除手写状态漂移这一类特殊情况）；【致命问题】无；【改进方向】非致命项（校验缺口/重复模块/CHANGELOG/大文件/Dec 27 陈旧目录）记 backlog 另立小 M；收口时按规则 6 更新 `README.md:3`/`docs/index.md:17` 为 `M1–M27 已验收/已提交（27/27；最新收口 M27（主提交 sha）；mpt status 27/27）`（README 由 broker-main Edit），并同步 `docs/index.md` 最新收口/当前 TODO 行。
- 收口记录（2027-01-02，plan@broker_client）：主提交 `83bc7417a871e6a2acbc14e254768c8e373137bc`（16 files，+208/-38；approval `ap-mydaadhn-7f7dac`；README.md 为 broker-main Edit 同批，`WF_ALLOW_PATHS=README.md`）；受验 `83bc7417`；main@broker `milestone_claim`→`milestone_complete`→`milestone_accept`（2027-01-01T17:47:45.919Z；见 `TODO-M27.md` §验收记录）；收口回填独立 docs commit：PLAN 头部/M27 行/§6 状态与本节、`TODO-M27.md` 状态行/§1 T1–T6 勾选/§收口记录（保留验收记录）、`docs/index.md` `:3`/`:8`/`:9`/`:17`/`:18`/`:19`/`:26`/`:27`/`:28`/`:29`/`:42` 与规则 6/7 口径、`README.md:3`（broker-main Edit，27/27 口径）同批、`docs/evidence/M27.jsonl` E10–E15 收口复验（E13 exit2 尾部空行已修）；mpt 27/27 全部完成；不改 src/tests/Cargo/版本 0.5.0/CHANGELOG/冻结 evidence/handoff/历史 M 记录；不 push（收口后由 broker-main 扫描并 push `release/v0.4.1`）。
