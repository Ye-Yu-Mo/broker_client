---
sha: 5abcdb2bcd324b5d42ecd706bc6a79623db96198
status: accepted
tdd: true
---

# TODO-M10: M13-3（broker_client 侧）A 股 `Filled`/`Confirmed` typed 状态统一映射 + mock/live 消费方回归

> **SUPERSEDED（历史归档，2026-12-31 M20 标注）**：本里程碑已验收/已提交；本文件仅作历史记录（内容不删改），现行里程碑进展见 [PLAN.md](PLAN.md) 与 [docs/index.md](docs/index.md)。

> 对应 PLAN：`PLAN.md` §5/§6 M10　状态：**accepted/committed**（TODO 验收 sha `5abcdb2b`；实现 lane commit `119cd1ca` → merge canonical `e361b455`；不 push/不部署）
> 程序阶段：P1　事实基准：2026-12-23（HEAD `dc57486`，`broker_client 0.5.0` 发布准备完成未发布）
> 决策依据：D172（root `3e8b79a`）第 6 条：服务端/协议 additive 暴露 `is_final`/显式映射并保持旧字段兼容；
> `broker_client`/消费方统一映射；mock/live 统一且不破坏既有测试/golden。M13 调研
> `docs/modules/M13-order-oms.md` §2.2/§4 M13-3。lead：plan@stock_broker_a_server（服务端 additive + 联合回归）。
> 执行者：`todo@broker_client`（red 由 `test@broker_client/M10` 先写）　验收：`plan@broker_client`
> 时间窗口：首跑优先——**08:30–09:40 CST 不跑 cargo/evidence**；代码/证据排 09:40 后、优先 13:30 后；
> 不触 ops/leaf 重 IO、不改 live/PAUSE/ARM、不 push/tag/publish。
> 发布边界：agent 只做本地改动 + 检查；**永不 push、不打 tag、不 `cargo publish`**——由用户执行。

## 0. 边界

**做什么**：
1. `a::Order`（`src/client/a/types.rs`）新增 additive `pub is_final: Option<bool>`（`#[serde(default,
   skip_serializing_if = "Option::is_none")]`；未知字段 `extra` 行为不变）；旧响应无该字段 → `None`。
2. 显式终态映射（`OrderState` / `Order::state` / `Order::is_terminal` / 新增 `Order::is_final()`）：
   - 若 `self.is_final == Some(v)`：`Order::is_final()` 直接返回 `v`（优先于状态串推断/中文文案）；
     `Order::is_terminal()` 与 `Order::is_final()` 一致（既有非 mock golden 结果不变）。
   - 否则按语义 fallback：英文 `Filled` 在非 mock（`!is_mock()`）下 → `OrderState::Working`（非终态）；
     在 mock（`is_mock()`）下 → `OrderState::Filled`（成交终态，wire `Filled` 不改写 `status` 原文）；
     `Confirmed` → `OrderState::Filled`（live/mock 均终态）；`Cancelled`/`Rejected`/`Failed` 终态不变；
     `Pending`/`Filling`/`NeedManualReview` 非终态不变；中文面板「已成/已撤/已废/待撤/部分成交/已报」语义不变。
   - `was_accepted()` 语义不变（非空 status 且非 Rejected/Failed）。
3. 统一模型 `types::OrderStatus` 新增 additive `pub is_final: Option<bool>`（`#[serde(default,
   skip_serializing_if = "Option::is_none")]`）；A `impl From<Order> for OrderStatus` 回填：优先 `order.is_final`，
   缺省按 `order.is_final()` 计算值（不改变既有 `status` 字段原文与其他统一字段）；既有结构体字面量构造点补
   `..Default::default()`（`OrderStatus: Default` 已有）或显式字段；既有 JSON golden 不含 `is_final: null`。
4. 文档：
   - 新增 `docs/m13-3-a-order-status-mapping.md`：A 股 wire（live/mock/中文面板）× `is_final` × 统一
     `OrderState`/`OrderStatus` 映射表、golden/负例、与 `trading_protocol` v1 `OrderStatus` 枚举及 `*_e8`
     的差异标注（只标注，不引入依赖、不做 e8 转换）、消费方（ex_monitor/ft_slicing/console/FM）语义提示。
   - `docs/a-client-api.md` 更新「订单状态语义」章节（`is_final` additive、mock `Filled` 终态、兼容 fallback）；
     `README.md`/`CHANGELOG.md` 由后续发布里程碑处理（本 M 不动版本号，不写 CHANGELOG 版本头）。
5. 测试（TDD red → green；wiremock/fixture 单测与回归）：
   - 映射矩阵：英文状态 × `mock`（true/false/缺省）× `is_final`（Some(true)/Some(false)/None）× 中文文案；
     负例：空/未知/缺失 status、非布尔 `is_final`（若反序列化失败需在 `extra`/缺省容错，按 serde 行为定并在
     文档注明）、`is_final=false` 覆盖 `Confirmed`、`is_final=true` 覆盖 `Filled`。
   - golden：既有 `tests/a_mock_readonly.rs` 的 `is_terminal`/`was_accepted` 断言与 0.5.0 全量测试保持通过
     （非 mock `Filled` 仍 false；`Confirmed` 仍 true）；新增 mock `Filled`（`mock: true, status: "Filled"`）
     → `is_terminal()==true`/`is_final()==true`/`state()==Some(Filled)`。
   - 消费方回归 fixture：
     - ex_monitor 语义：`find_order`/`get_order` 返回 live `Filled`（在途）不终态、`Confirmed` 终态；
       `was_accepted()` 对两者均为 true；
     - ft_slicing DCA mock：`submit_mock_order` 返回 `mock=true, status="Filled"` → 终态，不重发；
     - console 只读：`OrderStatus` 序列化含 `is_final`（Some 时）/缺省不输出 null，`status` 原文保留；
     - `trading_protocol` 差异 golden 文档化（不新增依赖）。
6. 与 a_server 契约对齐（不改 a_server）：wire 字段名/位置以 plan@stock_broker_a_server M13-3 契约为准；
   若字段名不是 `is_final`，在 `src/client/a/types.rs` 用 `serde(alias = "...")` 兼容并在文档登记（实现前如
   与候选问题不一致，先停下问 plan）。

**不做什么**：
- 不改 `stock_broker_a_server` / `trading_protocol` / `factor_maker` / `ex_monitor` / `ft_slicing` / `console`
  他仓代码或 pin；不新增 `trading_protocol` 依赖、不做 e8/f64 统一改造（M13-8 另议）。
- 不改 `Order::submit_order`/`cancel_order`/`replace_order` 的写语义、不碰真钱门禁/live/PAUSE/ARM；
  不改变 mock 撮合/幂等/错误映射既有行为。
- 不 bump 版本号、不改 `CHANGELOG.md` 版本头、不 tag/push/publish；不部署；不改 `ft_slicing` pin。

### 0.1 影响文件

- **影响文件**:
  - `src/client/a/types.rs`
  - `src/client/a/mod.rs`
  - `src/types.rs`
  - `tests/a_mock_readonly.rs`
  - `tests/unified.rs`
  - `tests/m13_3_order_status.rs`
  - `docs/m13-3-a-order-status-mapping.md`
  - `docs/a-client-api.md`

> 若需清单外文件先停下问 plan。`PLAN.md` / `TODO-M10.md` / `docs/evidence/M10.jsonl` 由 workflow 管理，不在此清单。
- **测试命令**：`cargo test --locked --all-features`
- **回归命令**：`cargo test --locked --all-features && cargo test --locked && cargo clippy --locked --all-targets --all-features -- -D warnings && cargo fmt --all -- --check`

## 1. 任务

### T1 — `a::Order` 与 `OrderState`/`Order::is_final` 显式映射

- [ ] `a::Order` 新增 additive `is_final: Option<bool>`（默认 `None`；旧 JSON 无字段不报错；`extra` 不含 `is_final`）。
- [ ] `Order::is_final(&self) -> bool`：`is_final == Some(v)` 直接返回 `v`；否则按状态语义 + `is_mock()` fallback
      （live `Filled` 非终态、mock `Filled` 终态、`Confirmed` 终态、中文文案不变、未知/缺失 false）。
- [ ] `Order::is_terminal()` 与 `Order::is_final()` 一致（既有 golden 不变）；`was_accepted()` 不变。
- [ ] `Order::state()` 对 mock `Filled` 返回 `Some(OrderState::Filled)`（非 mock 仍 `Some(OrderState::Working)`）；
      `status` 原文不改写；文档注释更新。

### T2 — 统一 `OrderStatus` additive `is_final` + A 转换回填

- [ ] `types::OrderStatus` 新增 `is_final: Option<bool>`（serde default + skip_serializing_if none）；
      `From<a::Order> for OrderStatus` 回填（`order.is_final` 优先，否则 `order.is_final()` 的确定值）。
- [ ] 既有 `OrderStatus` 构造点/测试不回归；TW/Ft 转换保持既有语义（`is_final: None` 或按各自明确映射，
      不编造；如需填值须在文档标注；本 M 只要求 A 回填、TW/Ft 不破坏 golden）。

### T3 — 测试（red 由 test@broker_client/M10 先写）

- [ ] 新增 `tests/m13_3_order_status.rs`：映射矩阵（英文/中文 × mock × is_final 三态、负例/未知/空）、
      `is_final` 优先覆盖、既有 golden 回归、统一 `OrderStatus` 序列化（Some 输出 / None 不输出 null）、
      消费方 fixture（ex_monitor live Filled/Confirmed、ft_slicing DCA mock Filled 终态、console 只读 JSON）。
- [ ] 既有 `tests/a_mock_readonly.rs` golden 断言不改语义（仅允许为新增字段补充断言/构造 `..Default::default()`）。

### T4 — 文档与契约对齐

- [ ] 新增 `docs/m13-3-a-order-status-mapping.md`（映射表、golden/负例、与 `trading_protocol` 差异标注、
      消费方提示、与 a_server additive 字段契约对齐记录）。
- [ ] `docs/a-client-api.md` 更新「订单状态语义」章：`is_final` additive、mock `Filled` 终态、兼容 fallback、
      不破坏既有字段/请求字节。
- [ ] 与 plan@stock_broker_a_server 对齐的 wire 字段名/语义记录在文档；如与候选问题不同，先停下问 plan。

## 验收标准

- [x] `a::Order` 可反序列化 `is_final: true/false` 与旧响应（缺省 `None`）；`extra` 不重复保留该键
- [x] `Order::is_final()`/`is_terminal()`/`state()` 满足映射矩阵：live `Filled` 非终态、live `Confirmed` 终态、
      mock `Filled` 终态、`is_final` 显式值优先、中文文案/未知/缺失语义不变
- [x] 统一 `OrderStatus` 含 `is_final: Option<bool>`；A 转换回填正确；TW/Ft 构建与 golden 不回归
- [x] `cargo test --locked --all-features` 全绿（含新增 `tests/m13_3_order_status.rs`）；`cargo test --locked` 全绿
- [x] `cargo clippy --locked --all-targets --all-features -- -D warnings` exit 0；`cargo fmt --all -- --check` exit 0
- [x] 既有 `tests/a_mock_readonly.rs` 0.5.0 golden 语义不变（除新增字段类型/构造兼容）
- [x] 文档：`docs/m13-3-a-order-status-mapping.md` + `docs/a-client-api.md` 更新；`trading_protocol` 差异已标注、未新增依赖
- [x] 未改清单外文件（`scope_check` PASS）；未改他仓/真钱门禁/live/版本号；未 tag/push/publish

## 4. 证据命令（`evidence_run(M10)`，09:40 CST 后/优先 13:30 后运行）

```bash
cargo test --locked --all-features
cargo test --locked
cargo clippy --locked --all-targets --all-features -- -D warnings
cargo fmt --all -- --check
git diff --stat HEAD   # 核对仅影响文件
```

## 5. 兼容性与回滚

- 兼容：新增字段/方法为 additive；旧 JSON 缺 `is_final` 走 fallback，非 mock 映射与 0.5.0 逐项一致；
  `status` 原文不改写；请求体/写接口零变化；无新依赖。
- 风险：mock `Filled` 从 `Working` 改判终态可能影响依赖旧语义的调用方；已核对 `is_terminal()/is_final()`
  在 crate 内仅测试/文档使用，消费方（ex_monitor/ft_slicing 旧 pin）行为在各自升级时复核；文档明确说明。
- 回滚：revert 本 M 提交；若已发版由用户按 yank/新 patch 流程处理（不在本 M）。

## 6. 提交与交付

- TDD：plan spawn `test` red（lane）→ todo green → test verify → plan 验收 →
  `commit_request(repo="broker_client", milestone="M10", ...)` → main/user 批准 → `commit`（不 push）。
- 与 a_server 联合：wire 字段名/语义以 plan@stock_broker_a_server M13-3 契约为准；本仓结果回执给 main 与
  a_server lead（`send_message`）。

## 验收记录

- 2026-12-23T13:52:14.500Z **通过** by plan — head 5abcdb2b (dirty)
  - 依据: git diff --stat HEAD (exit 0)
  - 说明: M10 验收通过（2026-12-23 22:0x CST）：E2–E11 全量证据 exit 0（test verify E7–E11）；scope_check PASS；接受 Q-M10-001/002 授权的测试文件 drift（tests/m13_3_order_status.rs 新 sha256 a00789075fc019193f16daef51432f6a7e0df899a70e4d1be00c7fa639b6d5ce 已在 verify spawn 用 handoff_note 重锁，仅 492-506 Some(...) 字面量类型修正 + 3 处 rustfmt 纯排版）；接受 src/client/a/mod.rs 中 A-only 路径段编码保留 RFC3986 unreserved `-._~` 的附带改动（修复 ex_monitor 两 fixture 404，TW/Ft/unified 编码不变，已写入 docs/a-client-api.md 与 docs/m13-3-a-order-status-mapping.md）；恢复留痕见 PLAN.md M10 与 Q-broker_client-003。

