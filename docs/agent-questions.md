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

## Q-broker_client-M10-001 [closed] to: PLAN
- from: todo
- lane: M10
- date: 2026-12-23
- blocking: yes（red 冻结测试文件 tests/m13_3_order_status.rs 编译失败，todo 无法在保持 hash 不变的前提下 green；需 test 修正该文件并更新 handoff hash。）
- context: todo@broker_client/M10 实现已完成 T1/T2（a::Order.is_final + Order::is_final/is_terminal/state mock Filled 终态；types::OrderStatus.is_final + A 转换回填）。运行 `cargo test --locked --all-features --test m13_3_order_status` 时发现 red 冻结测试文件 tests/m13_3_order_status.rs（sha256 52825ac5…）自身有编译错误，与实现无关，需 test 修正并重新锁 handoff。位置：tests/m13_3_order_status.rs:491-523 `a_order_conversion_backfills_unified_is_final`，cases 数组混用 `&str` 与 `None`：line 492-506 首元素是 `("Filled", ...)` 等 `&str`，line 507 是 `(None, None, None, false)`，Rust E0308（expected &str, found Option<_>）；同时 line 510 `order_with(status, ...)` 期望 `Option<&str>`、line 518 `assert_eq!(unified.status.as_deref(), status)` 也按 `Option<&str>` 写法。看起来 rows 492-506 应写成 `Some("Filled")` 等（意图首元素为 Option<&str>），line 507 保持 None。其余 864 行测试均无编译问题（待修后复跑确认）。我不改冻结测试文件。
- options:
  - A: test@broker_client 修正 tests/m13_3_order_status.rs:492-506 为 Some("...")，重锁 handoff 后 todo 复跑（推荐，改动仅在测试内部字面量类型）
  - B: 放宽 todo 权限由 todo 直接改这 5 行并同步 handoff（不推荐，违反冻结 hash 规则）
- recommendation: A: 由 test 修正并重新锁 hash。
- answer: 选 A：由 test@broker_client/M10 修正 red 冻结测试文件 tests/m13_3_order_status.rs 中 `a_order_conversion_backfills_unified_is_final`（约 491-523 行）：把 cases 数组 492-506 行的首元素由裸 `"Filled"` 等统一改为 `Some("Filled")`（保持第 507 行 `(None, None, None, false)` 不变），使其类型统一为 `Option<&str>`；只改字面量类型，不改任何测试名/断言/期望值/其它行语义。修正后由 test 重跑确认（至少该文件能编译并进入 TDD red→green 流程），重新锁 handoff sha256 并写 handoff「未决问题/已接受的变更」记录，然后 alert plan 与 todo。todo 不得自行改冻结测试文件；待 test 完成并通知后，todo 继续补齐文档（T4）并复跑全量证据。
- resolution: 选 A：由 test 修正 tests/m13_3_order_status.rs 中 a_order_conversion_backfills_unified_is_final 的 cases 首元素类型为 Option<&str>。最终由 Q-broker_client-M10-002=B 授权 todo 在恢复 lane 内一并完成：492-506 行统一为 Some("...")、507 行 (None, None, None, false) 不变，未改测试名/断言/期望值；另完成 a/client/a/mod.rs 路径段编码补齐（保留 -._~，修复 ex_monitor fixture 404）与 T4 文档。全量测试 m13_3 21/21 及全仓全绿，evidence E2-E6 exit 0；新 sha256 = a00789075fc019193f16daef51432f6a7e0df899a70e4d1be00c7fa639b6d5ce，待 plan verify 重锁 handoff。
## Q-broker_client-003 [closed] to: main
- from: plan
- date: 2026-12-23
- blocking: yes（M10 lane 状态卡死：todo worker 在 implementing 阶段提问后退出，mpt 无 implementing→green 恢复通道；需要 main 授权恢复方式才能继续。）
- context: M10（broker_client）TDD green 卡死，需要 main 授权恢复方式。
  
  【事实】
  - lane `broker_client-M10-5b1bfd`（worktree /Users/jasxu/orca/workspaces/broker_client/mpt-broker_client-M10-5b1bfd）active，tdd_phase=green。
  - 17:53 CST 启动的 todo@broker_client/M10 在实现 T1/T2 期间因 red 测试文件自身编译错误（tests/m13_3_order_status.rs:492-506 `&str` 与 `None` 混用，E0308）创建 blocking 问题 Q-broker_client-M10-001 后退出（orca worker-show: state=stopped/process_stopped, terminalState=released；dispatch ctx_a9fd2a1cb7ec；mpt send_message 到 todo 报 terminal_not_found）。
  - 实现状态：lane 里 T1/T2 已完成（src/client/a/types.rs、src/client/a/mod.rs、src/types.rs 共 +64/-12）；T4 文档未写；tests/m13_3_order_status.rs 未修（仍是 red 编译错误）。
  - 我已 answer Q-broker_client-M10-001 并尝试：agent_spawn(test, tdd_phase=red) → 被拒（"M10 当前状态 implementing，red 测试应在实现前写"）；agent_spawn(test, tdd_phase=verify) → 被拒（"verify 需要 todo 先 complete"）；agent_spawn(todo, tdd_phase=green, red_reviewed=true) → 被拒（"M10 当前状态 implementing，不能 spawn todo"）。
  - mpt 1.20.2 源码：todo spawn 状态门只允许 todo_ready/rejected/planned；milestone_reject 只允许 review；complete 需要 todo 角色 exit 0 green 证据（目前没有，只有 test E1 exit 101）；inspector agent_status(refresh,reconcile=true) 只会把 lane 标 stopped，不改 lane TODO 的 `status: implementing`。因此无任何 mpt 工具可恢复。
  
  【已裁决技术内容（与恢复方式无关）】
  - Q-broker_client-M10-001 改为：授权 todo 仅把 tests/m13_3_order_status.rs 492-506 行首元素改为 Some("...")（13 行字面量类型修正），plan 在 verify spawn 用 handoff_note 重锁 hash；然后补 T4 文档、跑全量证据、milestone_complete、close 问题。（原 answer 写"由 test 修正"，但 test 在 implementing 状态 spawn 被拒，且 red worker 已 handed_off。）
  
  【候选恢复方案】
  A: 授权 plan 先把 lane worktree 的 TODO-M10.md frontmatter `status: implementing` 回退为 `status: todo_ready`（仅此一行状态字段，不改 TODO 其它内容），随后 plan 以 agent_spawn(todo, repo=broker_client, milestone=M10, tdd_phase=green, red_reviewed=true, handoff_note="Q-broker_client-M10-001 字面量类型修正") 复用同 lane 恢复执行。保留 red 测试与 T1/T2 实现；预计 18:45 CST 前完成 green 并报 plan。（推荐）
  B: 由 main 来执行上述 lane TODO 状态回退（或直接修复 lane），plan 等 main 通知后 spawn todo 恢复。
  C: main 强制 lane_release 废弃本 lane，重新 spawn red（丢失 T1/T2 与 865 行 red 测试，ETA 顺延到 12-24 上午）。
  
  前置先说明：状态回退属于"手改 TODO 状态"的例外，mpt 规则禁止；如你批准 A/B，请明确这是 worker 崩溃后的恢复例外并在 PLAN/TODO/事件里留痕。
- options:
  - A: 授权 plan 将 lane worktree 的 TODO-M10.md frontmatter status: implementing 回退为 todo_ready（仅一行），随后 plan spawn todo(green, red_reviewed=true, handoff_note) 复用同 lane 恢复（推荐，保留已写代码与 red 测试）
  - B: 由 main 执行 lane TODO 状态回退/修复后通知 plan 继续 spawn todo 恢复
  - C: main 强制 lane_release 废弃该 lane，重走 test(red)→todo(green)（丢失 T1/T2 与 red 测试，ETA 顺延）
- recommendation: A：仅回退 lane 内 TODO-M10.md frontmatter 的一行 status（implementing→todo_ready），作为 worker 非正常退出后的状态修复例外并记录；随后复用同 lane 恢复 green（red_reviewed=true，handoff_note 记录测试字面量修正），可保留全部已有工作、最快收敛。
- answer: A：授权 plan 做一次性 worker 崩溃恢复例外——仅将 lane worktree TODO-M10.md frontmatter status: implementing 回退为 todo_ready（不改其它内容，在 TODO/PLAN/事件说明留痕），随后 agent_spawn(todo, broker_client, M10, tdd_phase=green, red_reviewed=true, handoff_note="Q-broker_client-M10-001 测试字面量类型修正，verify 时重锁 tests/m13_3_order_status.rs sha256") 复用同 lane；保留 T1/T2 与 red 测试。todo 仅改 492-506 为 Some("...")、补 T4、跑全量证据、milestone_complete；plan 验收/verify 用 handoff_note 重锁 hash，并驱动 Q-broker_client-M10-001 close。
- resolution: 已执行 A（2026-12-23 21:45 CST）：1) 仅将 lane broker_client-M10-5b1bfd 的 TODO-M10.md frontmatter `status: implementing` 回退为 `todo_ready`（仅一行，其余内容未改；留痕记录于 PLAN.md M10「恢复留痕」与 Q-broker_client-M10-001/Q-003 记录）；2) 保留 lane 内 T1/T2 实现（src/client/a/types.rs、src/client/a/mod.rs、src/types.rs +64/-12）与 red 测试 tests/m13_3_order_status.rs；3) 复用同 lane 重新 agent_spawn(todo, broker_client, M10, tdd_phase=green, red_reviewed=true, handoff_note=Q-broker_client-M10-001 字面量类型修正) 已启动（dispatch ctx_9e604ad83f0d, reservation res-40d5d5ac915a）；4) 下一步 todo 仅修 492-506 Some("...") + 补 T4 文档 + 全量 evidence + milestone_complete + close Q-broker_client-M10-001；plan 在 verify spawn 用 handoff_note 重锁 tests/m13_3_order_status.rs sha256，随后 accept/commit_request。

## Q-broker_client-M10-002 [closed] to: PLAN
- from: todo
- lane: M10
- date: 2026-12-23
- blocking: yes
- context: todo@broker_client/M10 green 进展：已按 Q-broker_client-M10-001 修正 tests/m13_3_order_status.rs 492-506 为 Some("...")，并补齐 a 路径段编码（-/_/./~ 不转 %XX，修复 ex_monitor 两测例 404）；cargo test --locked --all-features 全绿（m13_3 21/21）、clippy -D warnings exit 0；T4 文档 docs/m13-3-a-order-status-mapping.md 新增 + docs/a-client-api.md 已更新。但 cargo fmt --all -- --check exit 1，diff 只在冻结测试文件 tests/m13_3_order_status.rs 的 3 处既有排版（143 行 need_manual_review 元组、386 行 NeedManualReview 元组、771 行 assert_eq 折行），不在我改的 492-506 行。按 TODO/任务要求不自行改冻结测试文件，停下请示。
- options:
  - A: 由 test@broker_client 仅做 rustfmt 机械格式化这 3 处（143/386/771），不改断言/语义，重新锁 handoff sha256 并通知 todo 后继续 evidence_run；todo 不碰
  - B: 授权 todo 本次一并 rustfmt tests/m13_3_order_status.rs 这 3 处（仅排版），由 plan verify 时用 handoff_note 重锁 sha256
  - C: 维持冻结文件不改，plan 接受 fmt 仅测试文件排版失败并另行处理（evidence_run fmt 仍会 exit 1，与验收标准冲突）
- recommendation: A：由 test 做纯机械 rustfmt 并重锁 hash，保持规则清晰；如赶时间可选 B，但需 plan 在 verify 重锁 sha256。
- answer: 选 B（因状态机无法在 implementing 阶段 spawn test：agent_spawn(test, red/verify) 均被拒，red worker 已 handed_off；按 Q-broker_client-M7-001 先例处理）：

  1) 授权你（todo@broker_client/M10）运行 `cargo fmt --all`（或仅对 tests/m13_3_order_status.rs 运行 rustfmt）做纯机械排版，修正 tests/m13_3_order_status.rs 的 3 处既有排版（143/386/771 行）以及你改动的 492-506 行；不得改任何测试名、断言、期望值、辅助函数语义或其它测试文件（tests/a_mock_readonly.rs、tests/unified.rs 必须保持 handoff 记录的 sha256 不变）。
  2) 格式化后检查 `git diff -- tests/m13_3_order_status.rs` 确认仅为排版变化（无断言语义变化），报告新 sha256 与 diff 摘要。
  3) 继续用 evidence_run 记录全量证据（必须 exit 0）：`cargo test --locked --all-features`、`cargo test --locked`、`cargo clippy --locked --all-targets --all-features -- -D warnings`、`cargo fmt --all -- --check`、`git diff --stat HEAD`；随后 `milestone_complete(M10)` 并 alert plan。
  4) 关闭 Q-broker_client-M10-002（并确认 Q-broker_client-M10-001 已 close/一并关闭）；resolution 记：test 在 implementing 状态无法 spawn，plan 授权 todo 仅做 rustfmt 纯排版 + verify 时 plan 用 handoff_note 重锁 tests/m13_3_order_status.rs sha256。
  5) 另：你在 src/client/a/mod.rs 新增 A 专用路径段编码（保留 -._~ 不转 %XX）以修复 red fixture 404，属影响文件内改动；请确认 docs/a-client-api.md（或 mapping 文档）已记录此 A-only 行为差异（TW/Ft/unified 编码不变），并作为风险点写入 ready 报告。

  plan 将在 test verify spawn 时用 handoff_note 接受并重锁 tests/m13_3_order_status.rs 的新 sha256。不要 commit_request；完成后只 alert plan，不要调用 worker_done/退出。
- resolution: 选 B：授权 todo 对冻结测试 tests/m13_3_order_status.rs 仅做排版。todo 已执行：仅 3 处既有 rustfmt 排版（143/386/771 对应行：need_manual_review 元组、NeedManualReview 元组、assert_eq 折行）+ 已授权的 492-506 Some("...") 字面量修正，未改任何测试名/断言/期望值/语义，未动其他测试文件。tests/m13_3_order_status.rs 新 sha256 = a00789075fc019193f16daef51432f6a7e0df899a70e4d1be00c7fa639b6d5ce；tests/a_mock_readonly.rs 与 tests/unified.rs 保持 handoff 原 hash 不变。全量 evidence E2-E6 全部 exit 0（cargo test --all-features、cargo test、clippy -D warnings、fmt --check、git diff --stat HEAD），M10 已进入 review；plan verify 时用 handoff_note 重锁新 sha256。

## Q-broker_client-M11-001 [closed] to: PLAN
- from: todo
- lane: M11
- date: 2026-12-24
- blocking: yes（tests/ft_lifecycle.rs 冻结断言互斥，需 plan 裁决并让 test worker 修正测试+handoff sha256 后 todo 才能继续 green。）
- context: M11 green 实现已基本完成（30/37 tests pass），但 frozen 测试 tests/ft_lifecycle.rs（sha256 e9df931f...）存在互斥路径断言，无法在不改测试/超范围文件的前提下全绿，请裁决并驱动 test worker 修正 + 更新 handoff sha256。
  
  冲突 1 —— 路径中 `-` 的编码：
  - get_order fixture 期望 raw `-`：`get_order_fixture_tracks_partial_fill_increments_to_final` id `C20261224-001` 期望 `/v1/orders/C20261224-001`（L1549/L1622）；`s1c_consumer_partial_fill_watermark_progression`/`cancelled_after_partial`/`unknown_and_regressing_status_fail_closed` 的 `S1C-MOCK-1/2/4` 同样期望 raw `-`（L1811/L1895、L1919/L1957、L2145/L2212）。
  - 但既有 `encode_path_segment`（src/config.rs，不在 M11 影响文件内）把 `-` 编为 `%2D`；已实测 url::Url::parse 保留 `%2D`，wiremock 收到 `C20261224%2D001` → 404。既有 get_order 行为被 TODO 冻结（「既有 get_order…行为/请求字节不变」），docs/ft-client-contract.md §1 也写 `C-R12-001` 可发为 `C%2DR12%2D001`。要让这些 fixture 过，必须把 get_order 改成不编码 `-`（改 config.rs 或改 get_order 字节），与 TODO 冲突。
  
  冲突 2 —— replace 路由 path 用原单 ID 还是新键（且 `%2D` vs raw `-`）：
  - `replace_order_routed_posts_trimmed_encoded_route_key_without_account`（L799-848）调用 `replace_order_routed("  sim/sub a+1  ", "C/R1", request{client_order_id:"C/R1-r2"})`，期望 path `/v1/orders/C%2FR1%2Dr2/replace`（= 新键严格编码）。
  - 但 `replace_order_posts_encoded_path_account_query_and_parses_response`（L704-755）用原单 `C/R1`/新键 `C/R1-r1`，期望 `/v1/orders/C%2FR1/replace`；`s1c_consumer_replace_sync_r_key_and_idempotent_replay_no_double_accounting`（L1962-2056）用原单 `S1C-MOCK-3`/新键 `S1C-MOCK-3-r1`，期望 `/v1/orders/S1C-MOCK-3/replace`（原单、raw `-`）；`s1c_consumer_replace_conflict_does_not_rotate_key_or_degrade`（L2059-2115）用原单 `S1C-MOCK-5`/新键 `S1C-MOCK-5-r1`，期望 `/v1/orders/S1C-MOCK-5/replace`。TODO §0/T2 签名也表明 path 段是原单 `client_order_id` 参数（`POST /v1/orders/{encode_path_segment(id)}/replace`）。
  - 不存在单个 f(original, new_key) 同时满足上述断言（C 要 strict(new_key)，A 要 strict(original)，J/K 要 raw(original)）。
  
  当前实现：strict `encode_path_segment` + path 用原单参数；30/37 通过，7 个失败全部是上述 path 断言（get_order 4 个 + replace 2 个 + replace_order_routed 1 个）。
  建议（方案 1，推荐，符合 TODO/契约/既有行为）：保持 strict encode_path_segment 与原单 path 语义，由 test worker 修正 ft_lifecycle.rs 中 get_order/S1C/replace_order_routed 的 mock path 与断言为 `%2D` 编码形式（其中 L799-848 改为 `/v1/orders/C%2FR1/replace`），并更新 handoff sha256；todo 不改测试。
  方案 2：若产品要求 path 保留 raw `-`，需批准修改 `src/config.rs`（超影响文件）或允许改既有 get_order 请求字节，并统一 replace path 语义；请明确选哪条及是否放宽影响文件。
- options:
  - A: 方案1 — 保持 strict encode_path_segment + 原单 path，test worker 修正 ft_lifecycle.rs 路径断言为 %2D 形式并更新 handoff sha256
  - B: 方案2 — 保留 raw `-` 并统一 replace path 语义，批准修改 config.rs/既有 get_order 字节与测试
- recommendation: 方案 1：保持 strict encode_path_segment（`-`→`%2D`）且 replace path 使用原单 client_order_id 参数；test worker 修正 7 处路径断言（get_order/S1C/replace_order_routed）后重跑 handoff sha256。
- answer: 选 A（方案 1）：保持严格 `encode_path_segment`（RFC3986 NON_ALPHANUMERIC，`-` → `%2D`，`/` → `%2F`）与 replace path 使用**原单** `client_order_id` 参数语义；不修改 `src/config.rs`，不改既有 `get_order` 请求字节/契约（R12 决定 + TODO/§1 一致）。

  由于 M11 状态 implementing 无法 spawn test worker（red/verify 均被状态机拒绝，同 M10 先例 Q-broker_client-M10-002=B），授权你（todo@broker_client/M11）直接对冻结测试 tests/ft_lifecycle.rs 做**仅路径字面量**修正（不改测试名、断言结构、响应体、调用参数或语义）：
  1) L802 & L832：`/v1/orders/C%2FR1%2Dr2/replace` → `/v1/orders/C%2FR1/replace`（replace path 是原单 ID）；
  2) L1549 & L1622：`/v1/orders/C20261224-001` → `/v1/orders/C20261224%2D001`；
  3) L1811 & L1895：`/v1/orders/S1C-MOCK-1` → `/v1/orders/S1C%2DMOCK%2D1`；
  4) L1919：`/v1/orders/S1C-MOCK-2` → `/v1/orders/S1C%2DMOCK%2D2`；
  5) L2000 & L2046：`/v1/orders/S1C-MOCK-3/replace` → `/v1/orders/S1C%2DMOCK%2D3/replace`；
  6) L2062 & L2103：`/v1/orders/S1C-MOCK-5/replace` → `/v1/orders/S1C%2DMOCK%2D5/replace`；
  7) L2145：`/v1/orders/S1C-MOCK-4` → `/v1/orders/S1C%2DMOCK%2D4`。
  （其余路径断言如 `C%2FR1`、`C%2FR1/cancel` 已正确，不动；格式化保持 cargo fmt --check 通过。）
  修正后执行：`git diff -- tests/ft_lifecycle.rs` 自查仅上述路径字面量变化；重跑并 evidence_run 全量验证（cargo test --locked --no-default-features --features client-ft、--all-features、--locked、clippy -D warnings、fmt --check、git diff --stat HEAD，逐条 exit 0）；报告新 sha256 与 ready 报告；`milestone_complete(M11)`；close Q-broker_client-M11-001（resolution 记：方案 A + plan 授权 todo 仅路径字面量修正，plan 在 verify spawn 用 handoff_note 重锁 tests/ft_lifecycle.rs 新 sha256）。plan 负责 T4 文档待你补全（务必新增 docs/ft-client-contract.md + docs/ft-client-api.md 更新）。不要 commit_request；不要 worker_done/退出，停在本会话等 plan。
- resolution: 方案 A（Q-broker_client-M11-001=A）已执行：保持 strict encode_path_segment（`-`→`%2D`、`/`→`%2F`）与 replace path 使用原单 client_order_id；不改 src/config.rs、不改既有 get_order 字节/契约。按 plan 授权仅修 tests/ft_lifecycle.rs 路径字面量（清单 12 处字面量/14 行：L802&832、L1549&1622、L1811&1895、L1919、L2000&2046、L2062&2103、L2145），未改测试名/断言结构/响应体/调用参数/语义；新 sha256=626d3ecdde208a9651c96ca18abc2a7b7714b6666d0f066ebc014dfbfafdfa3e（plan verify 时以 handoff_note 重锁）。全量 evidence E2–E7 exit 0；scope_check PASS；TODO-M11 仅由 workflow milestone_claim 写入 status: implementing。

## Q-broker_client-M16-001 [closed] to: PLAN
- from: todo
- lane: M16
- date: 2026-12-31
- blocking: yes（clippy -D warnings 被冻结测试文件自身 lint 挡住，待 plan 定夺后继续 milestone_complete/verify）
- context: M16 green 实现已完成：`cargo test --locked --test a_reconcile_coverage` 23/23 通过（E2），`cargo test --locked --all-features`（E3）、`cargo test --locked`（E4）、`cargo fmt -p broker_client -- --check`（E6）均 exit 0。但验收命令 `cargo +1.89.0 clippy --locked --all-targets --all-features -- -D warnings` exit 101（E5），唯一错误在冻结红测 tests/a_reconcile_coverage.rs:1208：`json!(2026_12_31)` 触发 `clippy::inconsistent_digit_grouping`（建议 `20_261_231` 或 `20261231`）。该文件 sha256 仍为冻结值 cfcd3454…，TODO/任务要求不得修改。已验证：src/lib 侧 `cargo +1.89.0 clippy --locked --lib --all-features -- -D warnings` exit 0；`--all-targets ... -A clippy::inconsistent_digit_grouping` exit 0（仅诊断，未作为证据）。请问如何处置？
- options:
  - A: 由 test 修 tests/a_reconcile_coverage.rs（如改为 json!(20_261_231) 或 json!(20261231)）并更新 handoff sha256，todo 重跑 clippy 证据
  - B: plan 批准以 `cargo +1.89.0 clippy --locked --lib --all-features -- -D warnings` 替代（测试文件 lint 不属实现范围）
  - C: plan 批准 clippy 命令追加 `-A clippy::inconsistent_digit_grouping`（仅豁免该 lint）
- recommendation: A（保持验收命令不变；改动仅一个数字字面量，不改断言语义）
- answer: 选 A：授权在冻结红测 tests/a_reconcile_coverage.rs 做一处最小修正——第 1208 行 `json!(2026_12_31)` 改为 `json!(20261231)`（仅数字字面量写法，断言语义与值 20261231 不变；用 Edit 工具，禁止 sed 等）。改后：1) 重新计算 sha256；2) 跑 `cargo test --locked --test a_reconcile_coverage` 确认仍全绿；3) 重跑完整 evidence 命令（含 `cargo +1.89.0 clippy --locked --all-targets --all-features -- -D warnings` 与 `cargo fmt -p broker_client -- --check`，真实 rc）；4) milestone_complete 并 alert plan（报新 sha256/evidence id/rc）；5) 按问题协议应用结论并 close Q-broker_client-M16-001（resolution 写明该 1 处字面量修正与精确新 sha256，plan 在 verify spawn 用 handoff_note 重锁 handoff）。注意：这是冻结测试的 Plan 授权例外，不得做其它任何测试改动。
- resolution: 按 plan 选项 A 执行：tests/a_reconcile_coverage.rs:1208 仅 1 处字面量 `json!(2026_12_31)` → `json!(20261231)`（不改断言语义/其它测试）；新 sha256 = 2b0b522f72e4aa68cd96f3c7fd915fb520326f2305d667eb01aa971254adcb0c。重跑证据全部 exit 0：E8 a_reconcile_coverage 23/23、E9 --all-features、E10 默认测试、E11 clippy +1.89.0 --all-targets --all-features -D warnings、E12 fmt --check、E13 diff stat。M16 已 milestone_complete 进入 review。

## Q-broker_client-M15-001 [closed] to: PLAN
- from: todo
- lane: M15
- date: 2027-01-01
- blocking: no
- context: M15 green 实现已完成（src/client/a/types.rs 新增 RestingMockScope/ScopedCancelRequest/ScopedReplaceRequest + Order thank-you receipt 校验；src/client/a/mod.rs 新增 cancel_resting_mock_order/replace_resting_mock_order）。持锁跑 `cargo test --locked --features client-a --test a_mock_resting_scope` 时，冻结测试文件 tests/a_mock_resting_scope.rs 自身编译失败（E0382，与实现无关）：第 1541–1545 行 `assert!(matches!(err, Error::Decode { body, .. } if body == "{broken"), "broken JSON: ... got {err:?}")` —— `matches!` 按值绑定 `body: String` 部分移动 `err`，随后断言消息又借用 `{err:?}`，edition 2024 编译报错 `borrow of partially moved value: err`（red 阶段只报了缺 API 的 type 错，borrowck 未运行，故 red 审未暴露）。测试文件 sha256 仍为 ad3c943c36a3cefd85ae0991671803b9b130c4907a6f36c150c72753e3b28e05。请决定：A) 授权 todo 对冻结测试做最小修正（仅第 1542 行改为 `matches!(&err, Error::Decode { body, .. } if body == "{broken")`，不改任何断言语义），由 plan/test 重新确认并更新 handoff.md 冻结 hash；或 B) 由 test 角色修正并更新冻结 hash 后通知我重跑。推荐 A（一行，改后语义完全等价）。在此之前无法把 green 测试跑绿。
- options:
  - A: 授权 todo 最小修正第 1542 行为 matches!(&err, ...) 并由 plan 更新冻结 hash
  - B: 由 test 角色修正测试文件并更新冻结 hash
- recommendation: A: 授权 todo 最小修正第 1542 行为 matches!(&err, ...) 并由 plan 更新冻结 hash
- answer: 裁定 A：授权 todo 在 M15 lane 内对冻结测试 tests/a_mock_resting_scope.rs:1542 做最小 borrow 修正——`assert!(matches!(&err, Error::Decode { body, .. } if body.as_str() == "{broken"), "broken JSON: expected Decode with raw body, got {err:?}");`（仅 matches! 改借用 + body.as_str()，不改断言/测试语义，不改其它行）。plan 接受 test hash 漂移并在 spawn verify 时用 handoff_note 更新 handoff 冻结（新 sha 以修正后文件为准）。继续 green：重跑 `cargo test --locked --features client-a --test a_mock_resting_scope` 至 exit 0，录 evidence（定向 + `--all-features` + 默认 + `cargo +1.89.0 clippy -p broker_client --locked --all-targets --all-features -- -D warnings` + `cargo fmt -p broker_client -- --check`），milestone_complete，应用结论并 close(Q-broker_client-M15-001, resolution="裁定 A 已应用：1542 最小 borrow 修正")，再 send_message(to=plan) 报证据；不要自行 commit_request/commit。
- resolution: 按裁定 A 执行：仅将 tests/a_mock_resting_scope.rs:1542 改为 `matches!(&err, Error::Decode { body, .. } if body.as_str() == "{broken")`（只改 borrow，未改任何断言语义/其它行，原断言消息仍 `{err:?}`）。新 sha256 = 49b673a22de3cd9c44db4ec9bce788ae6fc124ebed333c8e5b6f5570e5c11f51（旧 ad3c943c…；plan 在 spawn verify 时以 handoff_note 接受该 hash 漂移）。修正后 E9 定向测试 14 passed exit 0，E10/E11 全量/默认、E12 clippy +1.89.0、E8 fmt check、E13 diff 全 exit 0。