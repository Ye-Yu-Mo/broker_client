---
sha: 3981ab0829f840ad4760d3984f37c3d96543ad36
tdd: true
status: accepted
---

# TODO-M15: A 股驻留 mock scoped cancel/replace（a_server M20 已收口）

> 对应 PLAN：`PLAN.md` §5/§6 M15　状态：**已验收/已提交**（docs 立项 `3981ab08`；受验 SHA `3981ab08` → lane commit `6572b35` → merge `639dd669`；approval `ap-mycpz6ya-ce589a`；TDD red E1 → green E2–E13 → verify E14–E21 全 rc=0；Linus 🟢；详见 §收口记录）
> 流程（TDD，已完成）：test red → plan 审 red → todo green → test verify → plan accept → commit → lane merge
> 程序阶段：P1　事实基准：2027-01-01 canonical `639dd669`（`release/v0.4.1`；crate 0.5.0 已发布；M15 已收口：受验 `3981ab08` → lane `6572b35` → merge `639dd669`；最新 M26 已收口 `78d2a066`/`054786d`（M1–M26 已验收/已提交，26/26）；a_server M20 已收口 `48ff7ff`；HEAD 以 `git log -1` 为准）
> 决策依据：broker-main 2027-01-01 item 456 派单（M20 收口解除阻塞）＋ a_server M20 定稿契约（选 A，受验 `e402e9a9` → lane `3230145c` → merge `11b1a4d8` → 收口 `48ff7ff`）
> 技术决定：a_server M20 原子 scope cancel/replace 契约（D33）；M13 交付说明（M17 通用 cancel/replace 缺原子 mock/account/resting scope 校验，broker_client 保留 mock-only 零 HTTP 拒绝）
> 执行者：`todo@broker_client`（TDD red 由 `test@broker_client/M15`；验收：`plan@broker_client`）
> 边界：仅本地离线 wiremock/fixture 单测与文档；**不网络/不连真实账户或券商/不打印凭证/不真钱/不部署/不 ssh/**
> **不 push/tag/publish crates.io**；不改 a_server/他仓/服务端 live gate/`live_enabled`/`PAUSE`/`ARM`/program.yaml/根 `.gitignore`；
> 不改 M12 live 写门禁默认关；不改 M13 已合入三入口语义；不改版本（仍 0.5.0）/CHANGELOG/`Cargo.lock`/依赖/features；
> 编辑只用 Edit/apply_patch（根 `CLAUDE.md` §6.15）；cargo 前持共享 `build.lock`、scoped `-p broker_client`、非 release、不新建 target、
> `CARGO_TARGET_DIR=/Users/jasxu/Documents/trade_system/target`、编译前 touch 本 lane 源文件并确认 `Compiling broker_client`。

## 0. 事实基准（2027-01-01 plan 只读复核；实现以本节为准）

### 0.1 a_server M20 定稿契约（代码真源）

- 契约文档：`stock_broker_a_server/docs/mock-resting-scope-contract.md`（canonical HEAD `48ff7ff`；M20 已收口）。
- 代码真源：`stock_broker_a_server/src/engine/order.rs`（`RestingMockScope::parse` / `ensure_matches`、
  `cancel_order_with_scope`、`replace_order`、`cancel_resting_order`、`replace_resting_order`、
  `CancelOrderResponse` / `ReplaceOrderResponse`）＋ `src/api/http.rs`（`cancel_order_route` / `replace_order_route` /
  `v1_error_middleware`）＋ 冻结测试 `tests/mock_resting_scope_test.rs`。
- 请求形状（additive；`scope` 键缺席 = legacy 无 scope 路径逐字不变）：
  - `POST /v1/orders/{client_order_id}/cancel`：`{ "reason"?: string, "scope": { "account": string, "symbol"?: string, "parent_id"?: string } }`
  - `POST /v1/orders/{client_order_id}/replace`：`{ "new_price"?: number, "new_quantity"?: number, "scope": { ... } }`
    （服务端 `ReplaceOrderRequest` 的 `action`/`order_no`/`dry_run`/`client_order_id` 对 resting 路径均可选/不使用；
    客户端 scoped 请求体只发送 `new_price`/`new_quantity`/`scope`，不发送 `action`/`order_no`/`dry_run`。）
  - `scope` 出现（含 `null`/非对象/未知字段/空白/非字符串）→ 400 `cancel_scope_invalid` / `replace_scope_invalid`；
    校验顺序：空 COID → scope 语法 400 → replace 既有校验 → panic 门 → `order_gate` → `find_order`
    （**scoped** 404 `not_found`；legacy 无 scope 404 仍 `code="error"`）→ 目标前置条件+精确匹配
    （`mock=true`、`dry_run=false`、`mock_execution="resting"`、account/symbol/parent_id 精确匹配）→ 409
    `cancel_scope_mismatch` / `replace_scope_mismatch`（零变更、通用脱敏 message）→ M17 驻留路径；
    校验+写在同一 `order_gate` 临界区（无 TOCTOU）。
- 错误响应（`/v1` 中间件信封 `{"code","message","detail"}`，`detail={}`；message 通用文案不回显字段值）：
  - 400 `cancel_scope_invalid` / `replace_scope_invalid`（message「scope 格式非法」）
  - 404 `not_found`（message「订单不存在」；**仅 scoped**）
  - 409 `cancel_scope_mismatch` / `replace_scope_mismatch`（message「scope 与目标订单不匹配」）
  - 其它既有错误不变（400 `code="error"`、400 `risk_rejected`/`daily_cap_exceeded`/`insufficient_cash`/
    `insufficient_position`、403 `live_disabled` 等）。
- **M20 成功响应形状（实测代码，必须以此为准；契约 §8 第 2 列「成功走既有 M17 响应」）**：
  - cancel 200 = `CancelOrderResponse`：`{ client_order_id, status, message, reason, contract_id, is_final,
    status_semantic, fills? }`
  - replace 200 = `ReplaceOrderResponse`：`{ client_order_id, status, price, quantity, previous_price,
    previous_quantity, message, replace_status, contract_id, is_final, status_semantic, fills? }`
  - `status` ∈ `Working` / `PartiallyFilled` / `Confirmed` / `Cancelled`；`status_semantic` ∈
    `working` / `partially_filled` / `filled` / `cancelled`；`is_final` 与语义一致（`Confirmed`/`Cancelled` 为 true）。
  - **成功响应不携带** `mock` / `dry_run` / `mock_execution` / `symbol` / `account` / `parent_id` /
    `filled_quantity`（这些字段只在 M17 的 Order-record 视图 GET/match/submit 响应里）。因此客户端响应校验只能
    校验实际返回字段（见 §0.2）；草案旧文「响应 fail-closed 校验 mock=true/dry_run=false/resting」在 M20 定稿
    响应形状下不可实现，**以本节为准**。**事实校正（broker-main 2027-01-01 回复确认）**：不要求 a_server 加
    字段（不改已收口 M20/GO pin）；契约 §8 第 3 列按代码事实对齐——**客户端不可自证 mock/resting，服务端同一
    `order_gate` 临界区内的 scope 校验为准**（唯一安全边界）；客户端 fail-closed 校验实际响应字段即可，验收/审计
    不得按旧草案判「漏实现」。
- 兼容：`cancel_order`（无 scope）旧签名/行为不变；legacy `/orders/{id}/cancel` 响应形状不变；M17 撮合/成交价/fills
  单一真源不变；`live_enabled=false` 默认不变。

### 0.2 本仓现状（实现落点）

- `AClient`：`with_mock_only(true)` 必需（`resting_account`：`[A-Za-z0-9_-]{1,32}`、trim 规范化、拒绝空白与保留名
  `default`）；`resting_http()` 独立单跳客户端（`HttpClient::single_hop`，不重定向/不重试）；泛用
  `cancel_order`/`replace_order` 在 `mock_only` 下仍零 HTTP 拒绝（M13；不得改）。
- M13 三入口（`submit_resting_mock_order` / `get_resting_mock_order` / `match_resting_mock_orders`）语义与
  `Order::validate_resting_scope` / `Order::resting_execution` 既有实现不变；新入口不复用 `validate_resting_scope`
  （它要求 `mock`/`dry_run`/`mock_execution` 字段，M20 cancel/replace 响应不含）。
- 既有 `CancelRequest`/`ReplaceRequest` 序列化 golden 不变；`ReplaceRequest::validate` 校验规则不变（可供复用）。
- `Error::Api{code,message,detail,status}` 保留服务端 code/status（`src/response.rs::http_error` + `parse_a_error_body`）；
  `Error::class()` 无需改动：400 → `Validation`、409 → `IdempotencyConflict`、404 `not_found` → `NotFound`。

## 0.3 影响文件

- **影响文件**:
  - `src/client/a/mod.rs`
  - `src/client/a/types.rs`
  - `tests/a_mock_resting_scope.rs`
  - `docs/a-client-api.md`
  - `docs/index.md`
  - `README.md`（仅 broker-main 按 M25 规则 Edit 状态行；plan/todo 不改）
- **测试命令**：`cargo test --locked --features client-a --test a_mock_resting_scope`
- **回归命令**：`cargo test --locked --all-features && cargo test --locked && cargo +1.89.0 clippy -p broker_client --locked --all-targets --all-features -- -D warnings && cargo fmt -p broker_client -- --check`
  （clippy 用 `+1.89.0`：默认 1.101.0 在预存 `src/client/ft/mod.rs:508` 有 `clippy::manual_range_patterns`，非 M15 范围；
  不得为此改 `src/client/ft/**`。`tests/a_mock_resting_scope.rs` 用 `#![cfg(feature = "client-a")]` 自动发现，**不改
  `Cargo.toml`**。）

## 1. 任务（TDD：test red → plan 审 red → todo green → test verify）

### T1 — typed scope 与 scoped 请求体（`src/client/a/types.rs`）

- `RestingMockScope`（`Debug, Clone, PartialEq, Eq, Serialize`）：
  - 字段 `account: String`、`symbol: Option<String>`、`parent_id: Option<String>`；序列化为
    `{"account":...,"symbol":...,"parent_id":...}`（字段序固定 account → symbol → parent_id；`None` 省略，
    未知字段不序列化，无多余键）。
  - 便捷构造：`RestingMockScope::from_account(account)`、`.with_symbol(symbol)`、`.with_parent_id(parent_id)`
    （builder 无 Result，校验在 `validate()`/发送前）。
  - `pub fn validate(&self) -> Result<()>`（`InvalidRequest`，零 HTTP）：`account` 须为合法具名 mock 账户
    （trim 后 `[A-Za-z0-9_-]{1,32}`、禁止保留名 `default`、且**原值等于 trim 后值**，因服务端精确比较原值）；
    `symbol`/`parent_id` 若为 `Some` 须非空、非空白且**无首尾空白**（`value.trim() == value`）。
- `ScopedCancelRequest`（`Debug, Clone, PartialEq, Eq, Serialize`）：`{ reason: Option<String>, scope:
  RestingMockScope }`；`reason` 为 `None` 时省略键；`new(scope)` / `with_reason(reason)`；字段序 reason → scope。
- `ScopedReplaceRequest`（`Debug, Clone, PartialEq, Serialize`）：`{ new_price: Option<f64>, new_quantity:
  Option<i64>, scope: RestingMockScope }`；两个数值字段 `None` 省略，字段序 new_price → new_quantity → scope；
  `validate()` 复用与 `ReplaceRequest::validate` 相同规则与文案（至少一个字段；`new_price` 有限 `> 0`；
  `new_quantity > 0`；`InvalidRequest`）。
- **不改** `CancelRequest` / `ReplaceRequest` 字段与序列化；不改 `Order` 布局。

### T2 — `AClient::cancel_resting_mock_order` / `replace_resting_mock_order`（`src/client/a/mod.rs` + `types.rs`）

- 签名：
  - `pub async fn cancel_resting_mock_order(&self, account: &str, client_order_id: &str, scope: &RestingMockScope, reason: Option<&str>) -> Result<Order>`
  - `pub async fn replace_resting_mock_order(&self, account: &str, client_order_id: &str, request: &ReplaceRequest, scope: &RestingMockScope) -> Result<Order>`
- 本地门禁（固定顺序，全部 `Error::InvalidRequest`、零 HTTP）：
  1. `self.resting_account(account)?`（未 `with_mock_only(true)` → 消息含 `mock-only`；账户空/空白/`default`/非法字符/>32 → 拒绝；
     返回值是 trim 规范化后的具名账户）；
  2. `validate_resting_order_id(client_order_id)?`（trim 非空且非 `.` / `..`）；
  3. `scope.validate()?`；
  4. `scope.account == 规范化后的 account`，否则 `InvalidRequest`（不匹配零 HTTP，不降级为无 scope）；
  5. 仅 replace：`request.validate()?`；`request.dry_run == true` → `InvalidRequest`
     （mock 驻留改单不支持 dry_run；服务端 resting 路径会忽略 dry_run，客户端 fail-closed 拒绝）。
     `request.action` / `request.order_no` 仅客户端占位，不进 wire body。
- 写请求：仅 1 次 `self.resting_http()?.post_json(&path, &body)`（单跳：不跟随重定向、不自动重试、不换键、
  不先 GET 再写、不降级无 scope）：
  - cancel 路径 `/v1/orders/{encode_path_segment(client_order_id)}/cancel`，body `ScopedCancelRequest`
    （例：`{"reason":"manual","scope":{"account":"dca","symbol":"512690","parent_id":"dca-20270104-512690"}}`；
    无 reason：`{"scope":{"account":"dca"}}`）；
  - replace 路径 `/v1/orders/{encode_path_segment(client_order_id)}/replace`，body `ScopedReplaceRequest`
    （例：`{"new_price":1.001,"scope":{"account":"dca","symbol":"512690"}}`；仅数量：
    `{"new_quantity":200,"scope":{"account":"dca"}}`）。
  - 路径编码同 M13（`-`/`.`/`_`/`~` 字面保留，其它百分号编码）。
- 响应解析为 `Order` 并 **fail-closed 校验**（任一不满足 → `Error::Decode{body:"", source:"invalid resting mock
  receipt: ..."}`，绝不返回未校验回执；复用 `resting_receipt_error`）：
  - 公共：`client_order_id == Some(请求 COID)` 精确；`status` 必须是 `Working`/`PartiallyFilled`/`Confirmed`/
    `Cancelled` 之一；`extra["status_semantic"]` 必须是字符串且与 `status` 一一对应
    （`Working↔working`、`PartiallyFilled↔partially_filled`、`Confirmed↔filled`、`Cancelled↔cancelled`）；
    `is_final == Some(语义是否终态)`（`Confirmed`/`Cancelled` 为 true，`Working`/`PartiallyFilled` 为 false）；
    `fills`（`extra["fills"]`）：缺席 → 空；出现必须是数组，每项 `{seq:u64, price:f64, quantity:f64,
    filled_at_ms:u64}` 严格解析、`seq == 1..n` 连续从 1 递增、`price`/`quantity` 有限 `> 0`，畸形 → 拒收。
  - cancel 额外：`status` 必须是 `Cancelled` 或 `Confirmed`（cancel 成功路径只可能是「本次撤销 → Cancelled」或
    「已终态幂等返回 → Confirmed/Cancelled」；`Working`/`PartiallyFilled` → 拒收）。
  - replace 额外：`status` 允许四种（正常改单 → Working/PartiallyFilled；同 payload 终态幂等回放 → Confirmed/Cancelled）；
    `price`/`quantity` 必须存在且有限 `> 0`；`replace_status == Some("confirmed")`；`request.new_price` 为 `Some(p)`
    时响应 `price == Some(p)`；`request.new_quantity` 为 `Some(q)` 时响应 `quantity == Some(q as f64)`。
  - 不要求成功响应含 `mock`/`dry_run`/`mock_execution`/`symbol`/`account`/`parent_id`/`filled_quantity`
    （见 §0.1；服务端不返回）。
- 服务端错误：整条 `Error::Api{code,message,detail,status}` 原样保留（不得吞 code、不得伪装成 `InvalidRequest`、
  不得重试/降级）；典型映射：400 `cancel_scope_invalid`/`replace_scope_invalid` → `class()==Validation`；
  409 `cancel_scope_mismatch`/`replace_scope_mismatch` → `IdempotencyConflict`；404 `not_found` → `NotFound`；
  5xx/超时/重定向仅 1 次请求。
- 保留 M13 三入口、M12 门禁与泛用 `cancel_order`/`replace_order` mock-only 零 HTTP 拒绝不变；新入口不要求
  `with_live_writes`（mock 路径不受 live gate 影响）。

### T3 — 测试与文档

- 新增 `tests/a_mock_resting_scope.rs`（`#![cfg(feature = "client-a")]`，自动发现；不改既有测试断言）：
  - 成功：cancel（完整 scope + reason；仅 account scope 无 reason；字段序/无多余键/无反斜杠，可用 wiremock
    `body_string` 精确断言字节；返回 `Order` status=Cancelled/is_final/status_semantic/fills 保留）；
    replace（仅 new_price、仅 new_quantity、两者兼具；body 精确；Working/PartiallyFilled 与同 payload 终态
    Confirmed/Cancelled 幂等 200 接受；未知响应字段保留在 `Order.extra`）；序列化单测 `RestingMockScope`
    （None 省略、字段序）/`ScopedCancelRequest`/`ScopedReplaceRequest`。
  - 零 HTTP 负例：未 mock_only（cancel/replace）；account 空/空白/`default`/` default `/非法字符/>32；
    scope.account 空/空白/`default`/含首尾空白/非法字符/>32/与显式 account 不一致；COID 空/空白/`.`/`..`；
    scope.symbol 或 parent_id 为 `Some("")`/`Some("  ")`/`Some(" 512690")`；replace 无新价量 / new_price
    NaN/∞/0/-1 / new_quantity 0/-1 / dry_run=true；全部 `InvalidRequest` 且 `received_requests()` 为空。
  - 错误映射（cancel + replace 各覆盖）：400 `cancel_scope_invalid`/`replace_scope_invalid`（code/message/
    detail={}/status=400 保留，class Validation）、404 `not_found`（class NotFound）、409
    `cancel_scope_mismatch`/`replace_scope_mismatch`（class IdempotencyConflict；且无后续 GET，总请求 1 次）、
    400 通用 `code="error"`、400 `daily_cap_exceeded`/`risk_rejected`/`insufficient_cash` 保留 code、401/403、
    503（`client(...retry(2))` 下 POST 仍只发 1 次）、302/307 不跟随（目标路径 0 请求，`Error::Http{status}`）。
  - 响应 fail-closed（逐字段变异 → `Error::Decode`，各恰好 1 次 HTTP）：cancel：COID 缺失/不符、status
    缺失/未知/Working/PartiallyFilled、status_semantic 缺失/未知/与 status 矛盾、is_final 缺失/矛盾、fills
    非数组/缺字段/seq 不从 1 连续/price 或 quantity 非正；replace：上述公共项 + price/quantity 缺失/≤0/
    与请求不符、replace_status 缺失/非 `confirmed`、语义矛盾。
  - 回归：既有 `tests/a_mock_resting.rs`、`tests/live_readiness.rs`、`tests/a_mock_readonly.rs`、`tests/unified.rs`
    等全部既有测试不改断言、全绿。
- 文档 `docs/a-client-api.md`：新增 M15 scoped cancel/replace 小节（typed scope/请求体/两入口/门禁顺序/响应
  fail-closed 校验表/错误码与 ErrorClass/M20 对齐/「成功响应不含 mock/dry_run/mock_execution 等，服务端同临界区
  scope 校验是安全边界」/single-hop 不重试不重定向不先 GET/legacy 兼容），并更新旧「安全撤单仍需服务端契约」段。

**不做什么**：不改 `stock_broker_a_server`（含 M17/M20）及其他仓；不改版本/CHANGELOG/`Cargo.toml`/`Cargo.lock`/
依赖/features/`src/client/ft/**`/`src/client/tw/**`/`src/error.rs`/`src/http.rs`；不改 M13 三入口语义、M12 live 门禁
默认值、泛用 `cancel_order`/`replace_order` 语义；不改既有 `CancelRequest`/`ReplaceRequest`/`Order` 序列化或字段布局；
不真实下单/不真钱/不 live/不打印凭证/不部署/不 ssh/不 push/tag/publish。

## 验收标准

- [x] `RestingMockScope` 序列化为精确 `{account, symbol?, parent_id?}`（None 省略、字段序 account→symbol→parent_id、
      无未知键/反斜杠）；`ScopedCancelRequest` `{reason?, scope}`；`ScopedReplaceRequest` `{new_price?,
      new_quantity?, scope}`；`validate()` 拒绝非法 account/空白或带首尾空白的 symbol/parent_id（`InvalidRequest` 零 HTTP）
- [x] `cancel_resting_mock_order`/`replace_resting_mock_order` 门禁顺序 mock_only → account → COID → scope → account
      一致 → replace 校验/dry_run；违规全部 `InvalidRequest` 零 HTTP
- [x] 成功路径只发 1 次单跳写（cancel/replace 路径与 body 字节精确、`-` 字面保留/特殊字符编码、不重定向/不重试/
      不先 GET/不降级）；响应类型为 `Order` 且 fail-closed 校验 COID/status/status_semantic/is_final/fills
      （cancel 仅终态；replace 校验 price/quantity/replace_status 与请求一致），畸形 → `Error::Decode`
- [x] 错误映射：400 `*_scope_invalid` → `Error::Api` 保留 code+status（class Validation）；409 `*_scope_mismatch`
      → IdempotencyConflict；404 `not_found` → NotFound；5xx/302 不重试不跟随；legacy 无 scope 行为不变
- [x] M13 三入口与 M12/既有全部测试零回归（不改既有测试断言）；泛用 cancel/replace 在 mock_only 下仍零 HTTP 拒绝
- [x] `cargo test --locked --features client-a --test a_mock_resting_scope`、`cargo test --locked --all-features`、
      `cargo test --locked`、`cargo +1.89.0 clippy -p broker_client --locked --all-targets --all-features -- -D warnings`、
      `cargo fmt -p broker_client -- --check` 全部 exit 0（真实 rc；持 build.lock；touch lane 源且输出含
      `Compiling broker_client`）
- [x] 版本仍 0.5.0；未改 `Cargo.toml`/`Cargo.lock`/`CHANGELOG`/`src/error.rs`/`src/http.rs`/他仓/服务端；未
      push/tag/publish/部署；`scope_check` PASS；`docs/a-client-api.md` 已更新且与 M20 定稿事实一致

## 2. 证据命令（`evidence_run(M15)`）

```bash
LOCK=/Users/jasxu/Documents/trade_system/.workflow/runtime/tmp/build.lock
# 持锁 + trap + df≥15Gi；编译前 touch 本 lane 改动源/测试；确认输出含 Compiling broker_client
cargo test --locked --features client-a --test a_mock_resting_scope
cargo test --locked --all-features
cargo test --locked
cargo +1.89.0 clippy -p broker_client --locked --all-targets --all-features -- -D warnings
cargo fmt -p broker_client -- --check
git diff --stat HEAD
```

## 3. 兼容性与回滚

- 兼容：全部 additive（新类型/新入口/新测试/文档）；既有 `CancelRequest`/`ReplaceRequest`、M13 三入口、泛用
  `cancel_order`/`replace_order`、M12 live gate 默认值与既有测试均不变；legacy 无 scope 路径由服务端保持逐字不变。
- 风险：若 a_server 响应形状与 §0.1 不符，以代码真源为准并先 ask plan；客户端不做先 GET 再写或重试；服务端原子
  scope 校验是唯一安全边界，客户端 fail-closed 只校验实际返回字段。
- 回滚：revert M15 lane 提交（源码/测试/文档）；不改服务端/配置/数据；无部署。

## 4. 交付

- 流程：plan 写 PLAN/TODO-M15/docs（docs-only commit）→ `scope_check` → `agent_spawn(test, tdd_phase="red",
  worktree="lane")`（冻结 `tests/a_mock_resting_scope.rs` hash）→ plan 审 red handoff → `agent_spawn(todo,
  tdd_phase="green", red_reviewed=true)` → todo 实现至全绿 + evidence → `agent_spawn(test, tdd_phase="verify")`
  → plan `milestone_accept` → `commit_request`（lane）→ broker-main 批准 → lane `commit`（不 push）→ main
  `lane_merge`（local 回归）→ closure docs（PLAN/TODO/index/evidence）→ 回执。
- 回执：commit 链（lane commit → merge）、测试/证据真实 rc、遗留/备注（含 §0.1 M20 成功响应形状与草案差异）。

## 验收记录

- 2027-01-01T08:13:48.211Z **通过** by plan — head 3981ab08 (dirty)
  - 依据: set -o pipefail; LOCK=/Users/jasxu/Documents/trade_system/.workflow/runtime/tmp/build.lock; QUEUE=/Users/jasxu/Documents/trade_system/.workflow/runtime/tmp/build.lock.queue; avail=$(df -g /System/Volumes/Data | awk 'NR==2 {print $4}'); echo "available_gib=$avail"; [ "$avail" -ge 15 ] || { echo DISK_LOW; exit 96; }; ticket="$QUEUE/$(date +%s)-$$"; touch "$ticket"; trap 'rm -f "$ticket"; if [ -f "$LOCK/owner.pid" ] && [ "$(cat "$LOCK/owner.pid" 2>/dev/null)" = "$$" ]; then rm -rf "$LOCK"; fi' EXIT; got=0; for i in $(seq 1 60); do first=$(ls "$QUEUE" 2>/dev/null | sort | head -1); if [ "$first" = "$(basename "$ticket")" ]; then if mkdir "$LOCK" 2>/dev/null; then got=1; echo "$$" | tee "$LOCK/owner.pid" >/dev/null; break; fi; pid=$(cat "$LOCK/owner.pid" 2>/dev/null || true); if [ -n "$pid" ] && ! ps -p "$pid" >/dev/null 2>&1; then rm -rf "$LOCK"; continue; fi; fi; sleep 5; done; [ "$got" = 1 ] || { echo LOCK_TIMEOUT; exit 97; }; echo "lock_owner=$$"; touch src/client/a/types.rs src/client/a/mod.rs tests/a_mock_resting_scope.rs; NO_PROXY=127.0.0.1,localhost,::1 no_proxy=127.0.0.1,localhost,::1 CARGO_TARGET_DIR=/Users/jasxu/Documents/trade_system/target cargo test --locked 2>&1 | grep -E 'Compiling broker_client|Finished |Running |test result:|FAILED|^error'; rc=${PIPESTATUS[0]}; echo "cargo_rc=$rc"; exit $rc (exit 0)
  - 说明: plan 验收 M15（Linus 完整版）：品味 🟢 好品味（RestingMockScope/Scoped*Request 单一数据结构承载线形 wire 形状与校验；两入口 gate 线性顺序无嵌套；回执校验抽共用 common 按 M20 实测响应字段 fail-closed（COID/status↔status_semantic↔is_final/fills/终态/replace price×quantity×replace_status）；M20 响应形状事实校正经 broker-main 确认写入 TODO/docs）；致命问题 无；改进方向（非阻塞）：ScopedReplaceRequest::validate 与 ReplaceRequest::validate 规则/文案重复，可共用 helper。verify E14–E21 全 exit 0（定向 14/14、--all-features 218+、默认 185+、+1.89.0 clippy -D warnings、fmt --check、git diff --check）；冻结测试仅 Q-broker_client-M15-001 裁定 A 一行 borrow 修正（hash 49b673a2…，handoff_note 已接受）；改动仅 src/client/a/mod.rs(+93)、src/client/a/types.rs(+252)、tests/a_mock_resting_scope.rs、TODO 机器行、evidence/handoff；未改既有语义/版本 0.5.0/Cargo/CHANGELOG/error.rs/http.rs/docs；不 push。

## 收口记录（2027-01-01，plan@broker_client）

- **结论**：M15 已验收 / 已提交 / 已合入 canonical（TDD；仅 broker_client 源码/测试/文档/证据；不改版本（仍 0.5.0）/CHANGELOG/`Cargo.toml`/`Cargo.lock`/他仓/服务端；不部署/不 push/tag/publish）。
- **提交**：docs 立项 `3981ab0829f840ad4760d3984f37c3d96543ad36`（5 files：PLAN.md、README.md、TODO-M15.md、docs/a-client-api.md、docs/index.md；approval `ap-myco6q5h-6136a3`；README.md:3 为 broker-main Edit 原文）；lane commit `6572b352e92b6ef1ddfabd76b87db028aaa67506`（6 files +2194/-8：TODO-M15.md、src/client/a/mod.rs +93、src/client/a/types.rs +252、tests/a_mock_resting_scope.rs、docs/evidence/M15.jsonl、docs/milestones/M15/handoff.md；approval `ap-mycpz6ya-ce589a`）；canonical merge `639dd6695db24dc99702a5ad45e223cd5d6e3067`（Merge lane `broker_client-M15-0eac05`；local 回归命令逐字执行 rc=0；lane 已释放）；流程记录 canonical-only `5606690`（Q-broker_client-M15-001 closed）。
- **TDD 证据**（`docs/evidence/M15.jsonl` E1–E22，均真实 rc）：red E1 exit 101（仅缺新 API 编译错：`RestingMockScope`/`ScopedCancelRequest`/`ScopedReplaceRequest`、两入口 E0432/E0599）；绿测试 `tests/a_mock_resting_scope.rs`（`#![cfg(feature = "client-a")]` 自动发现；14 用例）red 冻结 sha `ad3c943c…`；Q-broker_client-M15-001 裁定 A 一行 borrow 修正后 sha `49b673a22de3cd9c44db4ec9bce788ae6fc124ebed333c8e5b6f5570e5c11f51`（handoff_note 接受）；green E2–E5 + E8–E13（E6/E7 fmt 失败→E8 fmt 后 exit 0；最终树 E9 定向 14 passed、E10 `--all-features` 218+、E11 默认 185+、E12 `+1.89.0 clippy -D warnings`、E13 版本/范围）；verify E14–E21 全 exit 0（定向 14/14、`--all-features`、默认、clippy、fmt、`git diff --check`、受保护路径零 diff、E20/E21 全量 cargo_rc=0）；E22 为收口只读断言。
- **事实校正（broker-main 2027-01-01 确认）**：a_server M20 成功响应（`CancelOrderResponse`/`ReplaceOrderResponse`）不含 `mock`/`dry_run`/`mock_execution`/`symbol`/`account`/`parent_id`/`filled_quantity`；契约 §8 第 3 列按代码事实对齐——客户端 fail-closed 仅校验实际返回字段（COID 精确、status↔status_semantic↔is_final、fills 结构、cancel 仅终态、replace price×quantity×replace_status 与请求一致）；**客户端不可自证 mock/resting，服务端同一 `order_gate` 内 scope 校验为准**（不要求 a_server 加字段）。
- **验收**：plan `milestone_accept` 通过（2027-01-01T08:13:48.211Z，受验 `3981ab08`）；verify E14–E21 全绿后；Linus 视角：品味 🟢；致命问题 无；改进方向（非阻塞）：`ScopedReplaceRequest::validate` 与 `ReplaceRequest::validate` 规则/文案重复，可共用 helper。
- **回执**：commit 链（docs `3981ab08` → lane `6572b35` → merge `639dd669`）、测试/证据 rc、M20 响应形状事实校正与遗留（无阻塞；M15 已解阻收口）随本收口 commit 报 broker-main。