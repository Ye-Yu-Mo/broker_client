# Agent Questions

> 协议：见 `CLAUDE.md` 与伞仓 `docs/template/AGENT-QUESTIONS.md`。
> `to: main` 由用户转发主 agent；`to: PLAN` 由本仓 PLAN agent 回答后提醒用户转发 TODO agent。
> 规则：blocking: yes 必须停；回答必须回写 PLAN/TODO/decisions，不能只留在问答文件。
> 新问题 id 带仓前缀（Q-<repo>-001 / Q-root-001）；旧 Q-001 仍可用。
> 问题状态：open=待回答；answered=已回答（提问方必须应用结论并 close）；closed=已关闭；canceled=作废；applied 仅用于旧/手写文件（有 resolution 但没有显式状态）。只 answer 不 close，问题会一直未闭合。

## Q-broker_client-001 [closed] to: main
- from: plan
- date: 2026-12-08
- blocking: no
- context: 写 TODO-M1 前需先定「最新一轮更新」的准确范围与目标版本，因为现状和消息假设不一致：
  
  【现状（实测）】
  - broker_client = 0.4.1，分支 release/v0.4.1；仓库里已有一份 TODO-M1.md，是 **9 月那一轮**（A 0.4.0 / TW 0.1.10 的 mock+ap_code+统一 trait+新事件），且**已经实现并发布**（提交 e3a09d9 / f9da621 / c579360，0.4.1）。该旧文件缺 `> 状态：` 标记，所以工作流把它读成“planned/尚无 TODO”。
  - A server 现在是 Cargo `0.4.2`，但**未打 tag**（最新 tag 仍是 v0.4.1，CHANGELOG 为 `[未发布]`）；program.yaml 的约定 `broker-http-v1` 仍钉在 `stock_broker_a_server@v0.4.1`。
  - TW server 仍是 `0.1.10`，schema 相对 9 月无新增（近几条是成交找盘口/过期单/并发等行为修复）。
  
  【A server 0.4.1→0.4.2 对客户端可见的增量】
  1. `GET /v1/mock/account?account=<name>`（按名读模拟账户）——客户端**已在** f9da621 实现 `mock_account_for`。
  2. `OrderRecord.account: Option<String>`（这笔 mock 单落在哪个账户）——客户端 A 股 `Order` **缺类型化字段**，目前落进 `extra`。
  3. 行为修复（mock 成交价=委托价、下单执行脱离 HTTP 请求、启动对账把残留 mock 单判 Failed、单边盘口可交易）：只影响文档说明，不需要改客户端逻辑。
  - 另一处真实缺口：统一 `BrokerClient::init_mock_account` 的 A 实现把 `account` **硬编码为空串**，忽略了 `request.account`；统一 `MockAccount` 的 A 映射也把 `account` 置 `None`。即“统一抽象”目前无法对 A 命名模拟账户读写（TW 可以）。TW 0.1.10 侧未发现 schema 缺口。
  
  【结构问题】本仓**没有 PLAN.md**（工作流按 TODO 标题推 M1），消息里说的“先读 PLAN.md”实际不存在。旧 TODO-M1 是已交付记录，若要写新的 M1 不应直接覆盖。
- options:
  - A: A（推荐）：TODO-M1 只做 A 0.4.2「多模拟账户归因」这一窄增量——A 股`Order`加类型化`account`、统一`init_mock_account`尊重`account`、统一`MockAccount`回填`account`、补测试与文档；TW 仅做 0.1.10 回归核对（预期零改）。保持非破坏性；打 tag/发布 v0.4.2 与 program.yaml 契约钉版本留给你/用户后续决定，不在本 TODO 内自行定。同时：把旧 TODO 归档到 docs/archive/，新建一份最小 PLAN.md 里程碑表。
  - B: 更宽——对 A 0.4.2 与 TW 0.1.10 的 server HEAD 做一次完整契约对齐审计（路由/请求/响应/事件全量比对），产出 parity 矩阵，发现的所有缺口都进 TODO-M1（工作量更大，可能含未打 tag 的接口）。
  - C: 暂缓——你先明确“最新一轮更新”具体指哪次 server 发布/哪些接口，我再据其写 TODO-M1；在此之前不写 PLAN/TODO。
- recommendation: A：客户端 0.4.1 已把 9 月那轮和 `account` 查询做完了，真正剩下的只是 A 0.4.2 的多账户归因这一小块（types + 统一 trait 映射 + 文档/测试），非破坏、可立即做；版本号/契约钉版本/打 tag 属发布决策，交给你和用户，不阻塞写 TODO。
- answer: 选 **A**：TODO-M1 只做 A 0.4.2 多账户归因，TW 仅回归核对；旧 TODO 归档、补最小 PLAN.md。

  具体范围：
  1. `OrderRecord.account` → A 股 `Order` 的类型化字段（不再落 `extra`）；
  2. 统一 `BrokerClient::init_mock_account` 的 A 实现**尊重 `request.account`**，不再硬编码空串；
  3. trait 增加“按账户名读 A 模拟账户”的能力（与 TW 对齐）；
  4. 测试：多账户归因、account 透传、init 按名、trait 读名；文档说明 mock 成交价=委托价、执行脱离 HTTP、启动对账残留 mock 单、单边盘口可交易；
  5. `MockAccount.account=None` 保持（server 不回显账户名，不算缺口）。

  边界：
  - **tag/发布/契约 pin v0.4.2 留给用户**，不在本 M；program.yaml 不改；
  - 不做 B 的全量 parity 审计；TW 0.1.10 只回归，不加新 schema；
  - 不 push、不部署（ops@infra 唯一 ops）；不影响 live。
  - 旧 TODO-M1 作为 9 月已交付记录归档（补 `> 状态：`），不要覆盖历史；新 PLAN.md 最小化即可。
- resolution: 选 A 并已落地：
  - 已写新的 `TODO-M1.md`（范围= A 0.4.2 多账户归因：`Order.account` 类型化、统一 `init_mock_account` 尊重 `account`、trait 增加按名读；TW 仅回归；8 个影响文件，含测试/文档；不 bump 版本、不打 tag、不改 program.yaml）。
  - 已写最小 `PLAN.md`（仅 M1 范围/验收/契约 pin）。
  - 旧 9 月那份已交付 TODO 原文归档到 `docs/archive/m1-delivered-2026-09-mock-adaptation.md`，补 `> 状态：已交付（0.4.1）`，不覆盖历史。
  - `MockAccount.account=None` 保持（server 不回显账户名）。
  - `scope_check(M1)` = PASS，影响清单为 8 个实施文件（docs/archive 归档文件为 plan 文档，随文档提交）。
  - tag/发布/`broker-http-v1` 契约 pin → v0.4.2 留给 main/user，不在本 M。

## Q-broker_client-002 [closed] to: main
- from: plan
- date: 2026-12-10
- blocking: yes
- context: broker_client 准备写 TODO-M2：A 股字段契约对齐（根治根伞仓 docs/08-issues.md 的 B6 —— 注意不是 console 的 B6/equity）。事实：M1（f3e5c9e）已交付 0.4.2 多账户归因三件套（Order.account、init 尊重 account、trait mock_account_for），所以 M2 只做 B6 字段映射 + 多账户回归，不改 server/协议、不碰 live、不改 ex_monitor。
  
  需要你定的是**发布/真钱边界**：第三方审查 R2 指出，现在 ex_monitor 的 mock=false 不会真下单，部分原因是 B6 字段名错位让持仓解析为空、风控 missing_snapshot 全拒；B6 一修，a::Position 的 quantity/cost_price/available_quantity 会真正填上，这道“天然拒单”就消失了。而 server 侧默认 token、WS 无鉴权、单笔 5 万/日 50 万限额是另一侧的事（ex_monitor/stock_broker_a_server 的 M）。
  
  本仓 M2 只改客户端反序列化/统一视图/测试/文档，按 plan 角色不能也不要改 ex_monitor 的 live 开关。请选择交付边界（这会写进 M2 §8 决策门，影响验收和后续排期）：
- options:
  - A: A（推荐）：M2 只交付客户端契约对齐（alias + 补齐类型化字段 + parity 表 + 测试），明确不碰 ex_monitor 的 mock/live 开关；“能否 mock=false 真下单”由你在 ex_monitor 侧另立里程碑（真实 JSON 契约测试 → 确认后错误人工复核 → 5 日 dry-run 影子 → 双开关/白名单/限额 → 撤单/心跳）后再决定。M2 合入后是否更新 ex_monitor 依赖也由你定。
  - B: B（先闸后修）：M2 验收前，ex_monitor 必须先合入 live 硬闸（显式 live_enabled + 白名单 + 收紧限额），否则 broker_client 不发版；这是跨仓前置，M2 本身仍只改客户端。
  - C: C（暂停 B6）：M2 先只产出 parity 表与红测（不做映射改动），等 ex_monitor 护栏完成后再改字段。
- recommendation: A：客户端字段对齐本身不触发真钱，且是 ex_monitor 任何实盘里程碑的必要前置；把“放行真钱”的决策留在 ex_monitor 侧，避免 broker_client 这个纯库仓承担交易闸门职责。M2 的验收只到库/测试/文档，且不 bump 版本、不打 tag、不改 program.yaml、不 push。
- answer: 选 A：broker_client 只做 B6 字段契约对齐 + parity 表 + 契约测试（0.4.2 多账户归因只做回归）；**不放行真钱、不改 live 开关、不 bump 版本/tag/契约 pin**。ex_monitor 的 missing_snapshot 天然拒单消失问题，由 ex_monitor 侧另立里程碑加 live 硬闸；在该闸完成前保持 mock，不允许 `mock=false`。
- resolution: 选 A 并已回写：PLAN §6 M2 与 TODO-M2 §8 记录「B6 契约先做、真钱另闸」。M2 只做 A 客户端字段契约对齐 + parity 表 + 契约测试，0.4.2 多账户归因只回归；不 bump 版本/不打 tag/不改 program.yaml 契约 pin、不 push、不改 live 开关与 ex_monitor；ex_monitor 的 missing_snapshot 天然拒单问题由 ex_monitor 另立里程碑加 live 硬闸，完成前保持 mock。scope_check(M2)=PASS，影响文件 6 个。

## Q-broker_client-M7-001 [closed] to: PLAN
- from: todo
- lane: M7
- date: 2026-12-22
- blocking: no
- context: M7 green 实现与文档/版本已完成，cargo test --locked --all-features、cargo test --locked、clippy 均通过；但 `cargo fmt --all -- --check` 因冻结的 red 测试文件 tests/ft_route_key.rs 有 3 处 rustfmt 差异而 exit 1（第 160/210/433 行，仅换行/排版，不改断言语义）。handoff.md 固定 sha256=c3715140...，todo 不能改测试或 handoff，也无法让 fmt check exit 0。
- options:
  - A: plan 授权 todo 仅运行 `cargo fmt` 格式化 tests/ft_route_key.rs（不改任何断言/语义），并由 plan 更新 docs/milestones/M7/handoff.md 的 sha256 后 todo 重跑全量证据
  - B: plan 自行格式化 tests/ft_route_key.rs 并更新 handoff.md sha256，通知 todo 重跑
  - C: 其他处理方式（请说明）
- answer: 选 A（plan 授权，无需 test 再介入）：1) todo 仅允许运行 `cargo fmt --all`（或 `cargo fmt -- tests/ft_route_key.rs`）对冻结的 `tests/ft_route_key.rs` 做纯 rustfmt 排版格式化，只涉及第 160/210/433 行的换行/排版差异，不得改任何断言、测试名、辅助函数或断言语义；不得碰 `tests/ft_client.rs`、`src/**`、`docs/milestones/M7/handoff.md`。2) 更稳妥：格式化后 `git diff -- tests/ft_route_key.rs` 自查确认只有上述 3 处排版变化，再重跑并 evidence_run 记录全量证据：`cargo test --locked --all-features`、`cargo test --locked`、`cargo clippy --locked --all-targets --all-features -- -D warnings`、`cargo fmt --all -- --check`、`cargo package --list --allow-dirty`、`cargo publish --dry-run --locked --allow-dirty`（全部 exit 0），然后 milestone_complete(M7) 并 alert plan。3) handoff.md sha256 由 plan 在 verify 阶段通过 agent_spawn(handoff_note=...) / milestone_accept 重新基线（按 TDD 机制 handoff 是机器管理文件，todo 不要手改），原因会写入 handoff「已接受的变更」。
- resolution: 按 plan 裁决 A 执行：仅对 tests/ft_route_key.rs 运行 cargo fmt 做纯排版格式化（3 处换行差异，断言/测试名/辅助函数语义零变化，新 sha256=ac6f57270050181609822d55a3e1e673b8efb996feb2171a2fd36ff5a3c94840，未改 tests/ft_client.rs、src/handoff）；重跑并 evidence_run 记录 cargo test --locked --all-features (E7)、cargo test --locked (E8)、clippy (E9)、cargo fmt --all -- --check (E10)、cargo package --list --allow-dirty (E11)、cargo publish --dry-run --locked --allow-dirty (E12) 全部 exit 0；handoff sha256 由 plan 在 verify 阶段经 handoff_note 重新基线。