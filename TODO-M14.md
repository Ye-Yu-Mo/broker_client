---
sha: 0c50df00a9011d7da14636e3350bcaa5b9d2a4a2
tdd: true
status: accepted
---

# TODO-M14: A 股 live typed 后续（`sync_order`/`fills[]`/`reconcile`/`health.live_gate` + 协议兼容）

> **SUPERSEDED（历史归档，2026-12-31 M20 标注）**：本里程碑已验收/已提交；本文件仅作历史记录（内容不删改），现行里程碑进展见 [PLAN.md](PLAN.md) 与 [docs/index.md](docs/index.md)。

> 对应 PLAN：`PLAN.md` §5/§6 M14　状态：**accepted/committed**（TODO 验收 sha `0c50df00`；实现 commit `ebdaae6b`；33 wiremock tests；E1–E5；a_server M18 契约已验收/合入；无 TDD lane（todo 共享工作区）；不 push/不部署）
> 程序阶段：P1　事实基准：2026-12-29（canonical `8ae1c06c`，M12 已合并 `9f1fc7b8`、M1–M13 已交付；crate 0.5.0）
> 决策依据：D111（不裸 HTTP，消费方经 typed client）；D206/D228 解除（用户 2026-12-28 14:52 CST 恢复 A/TW 定投准备）；
> main 2026-12-29 08:41Z 立项（`msg-20261229-482118-r50h`：「立即按 M94/M95 live 前置立项 M14：`AClient::sync_order` /
> `reconcile(day)` / `health.live_gate` typed，先写 PLAN/TODO/docs；ETA 1–2 工作日；与 plan@ft_slicing M95 对齐接口」）；
> 用户 2026-12-29 16:38 CST（`msg-20261229-533818-o0b6`）：接受 A 股 12-31 NO-GO，压缩关键路径目标 A 股 2027-01-04~06
> （若 12-30 闭环），M14 与 M94/M95/a_server/Air 并行、**压缩到 12-30 完成并合入**；
> 服务端契约：`stock_broker_a_server` M18（已验收 `eedd1db6`，合入 `eb023e7` / merge `3d82a40`，`feat/quote-unavailable`
> HEAD `90e92d5`）`docs/live-20261228-contract.md` §1/§4/§6/§7 + `docs/api.md`（`/health.live_gate`、
> `POST /v1/orders/{client_order_id}/sync`、`GET /v1/reconcile?day=YYYY-MM-DD`）；`docs/12-28-live-critical-path.md` BC-L8。
> 执行者：`todo@broker_client`（TDD：`test@broker_client/M14` 先写 red `tests/live_followup.rs` → todo green）
> 验收：`plan@broker_client`
> 边界：仅本地 wiremock/fixture 单测与文档；**不网络/不连真实账户或券商/不打印凭证/不真钱/不部署/**
> **不 push/tag/publish**；不改 a_server/他仓/服务端 live gate/`live_enabled`/凭证/`PAUSE`/`ARM`；
> 不改 M12 live 写门禁默认关；不改版本/CHANGELOG/`Cargo.lock`/依赖/features；不改 `src/error.rs`/`src/http.rs`
> （若确需改动先 ask plan，超出影响文件）。

## 0. 前置与契约（已满足；实现以本节为准）

- **a_server M18 已合并/验收**（不再等待）：`POST /v1/orders/{id}/sync`、`GET /v1/reconcile?day=`、
  `/health` + `/v1/health` 的 `live_gate` 均已落地；**M14 不依赖 a_server M20 / M19 部署**。
- **SyncOrderResponse**（`POST /v1/orders/{client_order_id}/sync`，200）：
  `{client_order_id: string, status: string, status_semantic: string, is_final: bool, symbol: string,
  mock: bool, contract_id: string|null, filled_quantity: number|null, fill_price: number|null,
  filled_at_ms: u64|null, fills?: [{seq: u64, price: f64, quantity: f64, filled_at_ms: u64}], message: string}`；
  `fills` 为空时**字段省略**（不是 `[]`/`null`）；`status_semantic` 取值固定为 `pending`/`filling`/`working`/
  `partially_filled`/`filled`/`rejected`/`failed`/`cancelled`/`need_manual_review`；`is_final == true`
  当且仅当 `status_semantic ∈ {filled, rejected, failed, cancelled}`（server `is_final_for_mock`）。
  状态映射：live `Filled` → `working`/非终态，`Confirmed` → `filled`/终态；`Filled` 是 mock 终态。
  错误：401（auth）；403 `live_disabled`（`live_enabled=false`）/`symbol_not_allowed`/`market_closed`；
  400（mock 订单/`dry_run` 订单/空 COID；服务端 `{error}` 或 `/v1` 包装 `{code,message,detail}`）；
  404（订单不存在）；502（执行失败）；503（Unavailable）；500。**写 POST 永不自动重试/不跟随重定向**。
- **Reconcile**（`GET /v1/reconcile?day=YYYY-MM-DD`，只读）：200
  `{day: "YYYY-MM-DD", ok: bool, diffs: [{kind: string, symbol: string, local: f64, account: f64}]}`；
  `kind` 现为 `position_quantity`/`cash_change`/`turnover`；`ok == diffs.is_empty()`；错误：400 `invalid_day`、
  409 `screen_locked`、503 `account_read_empty`、401、500。无写副作用。
- **Health**：`/health` 与 `/v1/health` additive
  `live_gate: {live_enabled: bool, live_ready: bool, blocking_reasons: [string]}`；`/v1/health/live` **不含** `live_gate`。
- 复用 M12：`ErrorClass`/`Error::{class,is_retryable,is_ambiguous,is_definite}`、`AClient` live write gate
  （`with_live_writes`/`with_live_approval`/`live_write_gate_open`）、`Order` 部分成交/余量/增量 helper、
  `validate_resting_order_id` 口径与单跳 HTTP 客户端（`resting_http()`；无重定向/无重试）。

## 0.1 边界

**做什么**：

1. **Typed 模型（`src/client/a/types.rs`；additive，不改既有 `Order` 字段布局）**：
   - `OrderStatusSemantic`（9 变体：`Pending`/`Filling`/`Working`/`PartiallyFilled`/`Filled`/`Rejected`/
     `Failed`/`Cancelled`/`NeedManualReview`）+ `parse(&str) -> Option<Self>`（精确 snake_case，大小写敏感，
     未知 → `None`）+ `as_str() -> &'static str` + `is_final() -> bool`（仅 `Filled`/`Rejected`/`Failed`/
     `Cancelled` 为 true）。
   - `Order::status_semantic_kind(&self) -> Option<OrderStatusSemantic>`：从 `extra["status_semantic"]`
     读取字符串并 `parse`；缺失/非字符串/未知 → `None`（不猜）。**不得**把 `status_semantic` 从 `extra`
     移出成 `Order` 字段（`tests/m13_3_order_status.rs` 断言 `extra["status_semantic"]`，M10/M13 golden 不变）。
   - `pub type OrderFill = RestingMockFill;`（复用既有 `{seq:u64, price:f64, quantity:f64, filled_at_ms:u64}`
     typed fill；不重复定义、不破坏 M13 类型/测试）。
   - `LiveGateStatus { live_enabled: Option<bool>, live_ready: Option<bool>, blocking_reasons: Vec<String>,
     extra: Value }`（逐字段 `#[serde(default)]`；`blocking_reasons` 缺省空；`extra` flatten 未知键；
     `pub fn is_ready(&self) -> bool { self.live_ready == Some(true) }`）。`Health` 新增
     `#[serde(default)] pub live_gate: Option<LiveGateStatus>`（缺省/`null` → `None`；类型非法 → 解码错误；
     旧 payload 无 `live_gate` 行为与原 golden 不变）。`HealthLive` **不变**（`/v1/health/live` 无该字段）。
   - `ReconcileReport { day: Option<String>, ok: Option<bool>, diffs: Option<Vec<ReconcileDiff>>, extra: Value }`；
     `ReconcileDiff { kind: String, symbol: String, local: f64, account: f64, extra: Value }`（字段必填，
     缺失/类型错 → 解码错误；`extra` 保留未知键）；`ReconcileDiffKind { PositionQuantity, CashChange,
     Turnover }` + `parse`/`as_str`（未知 kind 保留为原始 `kind: String`，不丢弃/不改名）。
     `ReconcileReport::diffs(&self) -> &[ReconcileDiff]`（`None` → 空切片）；
     `ReconcileReport::is_ok(&self) -> bool` **仅**当 `ok == Some(true)` 且 `diffs == Some([])` 时为 true
     （`ok` 缺失/`null`/`false`、`ok=true` 但 `diffs` 缺失或非空 → 一律 false，fail-closed）。
   - `src/lib.rs` 在 `#[cfg(feature = "client-a")]` 下重导出 `OrderFill`、`OrderStatusSemantic`、
     `LiveGateStatus`、`ReconcileReport`、`ReconcileDiff`、`ReconcileDiffKind`。

2. **`AClient::sync_order(&self, client_order_id: &str) -> Result<Order>`**（`src/client/a/mod.rs`）：
   - **零 HTTP 门禁顺序**（固定，测试按此断言）：① `with_mock_only(true)` → `Error::InvalidRequest`，
     消息含 `mock-only`（与 cancel/replace 同口径，即使 live gate 打开也拒绝；sync 只服务 live 订单，
     mock 走 `match_resting_mock_orders`）；② `!live_write_gate_open()` → `Error::InvalidRequest`
     （`live_write_gate_message("sync_order")`：消息含 `live write gate` 与 `approval`）；③ COID 校验
     （`validate_resting_order_id` 同口径：trim 后非空且非 `.`/`..`）→ `Error::InvalidRequest`；以上均零 HTTP。
   - **HTTP**：单跳客户端（不跟随重定向/不重试）`POST /v1/orders/{encode_path_segment(id)}/sync`，
     请求体 `{}`（`Content-Type: application/json`），路径保留 `-` 字面（不编码成 `%2D`）；`302/307`
     不得跟随（收到即 `Error`，wiremock 断言仅 1 次请求、目标未命中）；5xx/timeout 仅 1 次请求；
     不换键/不降级为 GET/不本地累加 fills。放行后只发一次 POST。
   - **响应解析与 fail-closed 回执校验**：反序列化为 `Order`，再逐项校验，任一不满足 → `Error::Decode`
     （统一 `sync_receipt_error` 风格，不伪造/不截断成交/不静默丢弃；**绝不返回未校验的 receipt**）：
     1. `client_order_id == Some(requested)`（精确一致，非空）；
     2. `is_final == Some(v)`（必须存在）且 `v == semantic.is_final()`；
     3. `status_semantic` 存在、为字符串、`OrderStatusSemantic::parse` 成功（缺失/未知 → 错误）；
     4. `mock == Some(false)`（sync 只可能是 real 单；`true`/缺失 → 错误）；`dry_run != Some(true)`；
        `symbol` 存在且 trim 非空；
     5. `fills`（位于 `extra["fills"]`，因为 `Order` 字段布局不变）：字段缺失 → 空 `Vec`（契约：空成交时省略）；
        存在但不是数组（含 `null`）→ 错误；每项必须同时具备 `seq`/`price`/`quantity`/`filled_at_ms` 且类型正确
        （`u64`/`f64`/`f64`/`u64`），`seq >= 1` 且数组内严格递增（重复/乱序 → 错误），`price`/`quantity`
        有限且 `> 0`；非法项不静默跳过；
     6. `filled_quantity`：`Some(q)` 须有限且 `>= 0`；与 `sum(fills.quantity)` 一致（容差参考 M13：
        `1e-6` 绝对值与 `1e-9` 相对量级取大；空 fills 时须为 `Some(0.0)` 或 `None`，`> 0` 或非空 fills 时缺失 → 错误）；
     7. `fill_price`：fills 为空时须为 `None`（或不存在）；fills 非空时须为 `Some(p)` 有限 `> 0`，
        且与加权均价 `Σ(price*qty)/Σqty` 在 `1e-6 * max(1.0, |p|)` 容差内一致；
     8. 合法顺序回执原样返回 `Order`；调用方用 `is_final()`/`state()`/`status_semantic_kind()`/
        `filled_quantity_value()`/`remaining_quantity()`/`filled_delta()`/`fills()`/`fill_price`。
        重复 sync 同一 fills 只解析服务端累计值，本地不重复累加（`fills()` 长度不因重复调用客户端增长）。
   - **错误映射**（保留服务端 `Error::Api{code,message,detail,status}`/`Error::Http` 原文；不改 `ErrorClass`）：
     403 `live_disabled` → `Api` + `ErrorClass::Permission`；403 `symbol_not_allowed`/`market_closed` → Permission；
     400（mock/dry-run/空 COID）→ `Validation`；404 → `NotFound`；409 → `IdempotencyConflict`；502/503/500 →
     `ServerError`；timeout → `Timeout`；transport → `Transport`；响应合法 JSON 但违反上述校验 → `Decode`。
   - **不改变**：M12 cancel/replace/submit 门禁与请求字节、`with_mock_only` 旧行为、`Order` 既有字段/
     方法/golden、`health()` 原始 `Value`。

3. **`AClient::reconcile(&self, day: &str) -> Result<ReconcileReport>`**（只读）：
   - **不做** live gate / mock-only 检查（只读；gate 关闭或 `with_mock_only(true)` 时照常可调用）。
   - **严格 `day` 校验（零 HTTP）**：必须精确 `YYYY-MM-DD`（长度 10、位置 4/7 为 `-`、其余 ASCII 数字；
     不 trim，前后空白/URL 编码/时间戳/`YYYYMMDD` 均拒）；公历真实日期（月 1..=12；日 1..=当月天数，
     闰年规则 `%4==0 && (%100!=0 || %400==0)`；年份 0001..=9999，0000 拒）；非法 →
     `Error::InvalidRequest`（消息含 `invalid day` / `YYYY-MM-DD`），零 HTTP；不得引入 `chrono` 等新依赖。
   - **HTTP**：`GET /v1/reconcile?day=<day>`（query 参数，经既有 GET 路径；仅 GET，无写请求/无副作用）。
   - **响应校验**：反序列化 `ReconcileReport`；`report.day` 若 `Some(d)` 必须等于请求 `day`（不一致 →
     `Error::Decode`）；`ok` 缺失/`null` → `None`（不当作 true），非布尔 → 解码错误；`diffs` 缺失 → `None`
     （`is_ok()` 为 false），非数组 → 解码错误；每个 diff 的 `kind`/`symbol`/`local`/`account` 必填且类型正确、
     `local`/`account` 有限；未知字段保留在 `extra`（report 与 diff 各自）。
   - **错误映射**：400 `invalid_day` → Validation；409 `screen_locked` → `Error::Api{code:"screen_locked",
     status:Some(409)}`（`class()` 沿用 M12 状态回退 `IdempotencyConflict`，不改 `error.rs`，文档写清按 code 判断）；
     503 `account_read_empty` → ServerError；401 → Authentication；500 → ServerError。

4. **Health `live_gate` typed**：`Health.live_gate: Option<LiveGateStatus>`（见 §0.1.1）；`health_info()` 返回含
   typed `live_gate`；`live_enabled`/`live_ready` 缺失/`null` → `None`（绝不默认 `false`/`true`）；
   `blocking_reasons` 缺失 → 空；条目非字符串/整体类型错 → 解码错误；未知键保留在 `live_gate.extra`；
   不合成/不打印任何 token/凭证值（fixture 断言只类型化已知键、不把未知敏感键提升为字段）。

5. **测试（`tests/live_followup.rs`，`#![cfg(feature = "client-a")]`，wiremock/fixture 离线；自动发现，
   **不改 Cargo.toml**）**：
   - **T1 sync**：门禁顺序真值表（默认关 / 仅 live_writes / 仅 approval / 空白 approval / mock_only 优先 /
     非法 COID 空、空白、`.`、`..`）全部 `InvalidRequest` 零 HTTP 且消息符合；放行仅 1 次 POST，路径/方法/
     `content-type`/认证头/`{}` 请求体；302 不跟随、5xx/timeout 不重试（请求计数 1）；状态序列
     `working`（fills 省略，filled_quantity 0，fill_price null）→ `partially_filled`（1 笔）→ `filled`（2 笔，
     `Confirmed`、`is_final=true`）typed 解析；重复 sync 相同 fills 幂等解析（不重复累加，filled_quantity 不变）；
     live `Filled` = `working` 非终态 vs `Confirmed` = `filled` 终态；`fills` 缺省 → 空（不伪造）；malformed
     fills（缺字段/类型错/`null`/负数/零价/seq 0/重复/乱序）→ `Decode`；sum 与 `filled_quantity` 不符、
     `fill_price` 不符、COID 不匹配、`is_final` 与 `status_semantic` 矛盾、`mock=true`、未知 semantic →
     `Decode`；403 `live_disabled`（`Api` code+status，class Permission）、400 mock（Validation）、404
     （NotFound）、502/503/500（ServerError）；
   - **T2 reconcile**：合法日期（含 `2024-02-29`、`2000-02-29`）发 1 次 GET 精确 query；非法日期零 HTTP
     （空、`2026-1-1`、`20261231`、`2026/12/31`、`2026-13-01`、`2026-02-30`、`2025-02-29`、`1900-02-29`、
     `0000-01-01`、前后空白、带时间）；gate 关闭与 `mock_only(true)` 下仍可用；`ok=true,diffs=[]` →
     `is_ok=true`；`ok=false` + 三类 diff typed 解析；`ok` 缺失/`null` → `None`、`is_ok=false`；`ok=true`
     但 diffs 非空/缺失 → `is_ok=false`；`ok` 非布尔/非数组 diffs/缺字段 diff/`day` 不一致 → `Decode`；
     report 与 diff 未知字段保留 `extra`；409 `screen_locked`、503 `account_read_empty`、400 `invalid_day` 保留
     code+status 且 class 符合 M12 映射；
   - **T3 health**：`live_gate` 全字段 / 旧 payload 无 `live_gate` → `None` / `live_gate` 缺字段 → `None`+空
     reasons 且 `is_ready=false` / `live_ready=true` → `is_ready=true` / 类型错 → `Decode` / 未知键保留
     `live_gate.extra`；`/v1/health/live` 既有 golden 不变（无 `live_gate` 字段）；`health()` 原始 Value 不变；
   - **T4 回归**：既有 `tests/a_mock_readonly.rs`、`tests/live_readiness.rs`、`tests/a_mock_resting.rs`、
     `tests/unified.rs`、`tests/m13_3_order_status.rs` 不改且全绿（尤其 `extra["status_semantic"]` 断言）。
   - **文档**：`docs/a-client-api.md` 新增 `sync_order`/`reconcile`/`health.live_gate` 章节（请求/门禁/单跳
     不重试/响应字段/校验规则/错误分级表/`is_ok` 语义/只读）；与 a_server M18 字段对齐表；消费方（ft_slicing
     M95）typed 用法示例；不改 CHANGELOG/版本。

**不做什么**：
- 不改 `stock_broker_a_server`/`stock_broker_tw_server`/`ft_slicing`/`ex_monitor`/`console` 等他仓代码/配置/pin；
  不改服务端 `live_enabled`/`live_gate`/token/白名单/交易日历；不真实下单/不真钱/不 live/不打印或提交凭证；
  不改 `PAUSE`/`ARM`；不 `ops_request`/不部署/不 push/tag/publish。
- 不做 M15 scoped 驻留 mock cancel/replace；不改 FtClient/TW；不改 `src/error.rs`/`src/http.rs`/`Cargo.toml`/
  `Cargo.lock`/版本/CHANGELOG/依赖/features；不做消费仓 pin 升级。

### 0.2 影响文件

- **影响文件**:
  - `src/client/a/mod.rs`
  - `src/client/a/types.rs`
  - `src/lib.rs`
  - `tests/live_followup.rs`
  - `docs/a-client-api.md`
- **测试命令**：`cargo test --locked --test live_followup`
- **回归命令**：`cargo test --locked --all-features && cargo test --locked && cargo clippy --locked --all-targets --all-features -- -D warnings && cargo fmt --all -- --check`

## 1. 任务（TDD：test red → todo green → test verify）

- [ ] **T1**：`OrderStatusSemantic`/`OrderFill` 别名/`Order::status_semantic_kind` + `AClient::sync_order`
  （门禁顺序、单跳 POST、回执 fail-closed 校验、错误映射）。
- [ ] **T2**：`ReconcileReport`/`ReconcileDiff`/`ReconcileDiffKind` + `AClient::reconcile(day)`（严格日期零 HTTP、
  只读、`is_ok` fail-closed、错误映射）。
- [ ] **T3**：`LiveGateStatus` + `Health.live_gate` additive typed + `src/lib.rs` 重导出。
- [ ] **T4**：`tests/live_followup.rs` 覆盖 T1–T3 全部正/负例与既有回归；`docs/a-client-api.md` 更新。

## 验收标准

- [x] `sync_order` 门禁顺序：`mock_only` → `live write gate`（消息含 `live write gate`+`approval`）→ 非法 COID，全部零 HTTP；放行仅 1 次单跳 POST（302 不跟随、5xx/timeout 不重试、不换键）
- [x] sync 回执 fail-closed：COID 匹配、`is_final` 必在与 semantic 一致、`status_semantic` 必在且已知、`mock==false`、`fills` 逐项 typed/正数/seq 严格递增、`filled_quantity` 与 fills 一致、`fill_price` 与加权均价一致；非法 → `Decode`；缺省 fills → 空不伪造；重复 sync 不重复累加
- [x] 403 `live_disabled` 等错误保留 `Error::Api` code+status 且 `ErrorClass` 符合 M12（403→Permission、400→Validation、404→NotFound、5xx→ServerError）
- [x] `reconcile(day)` 严格 `YYYY-MM-DD` 公历校验（非法零 HTTP、不 trim、无新依赖）；只读不受 gate/mock_only 限制；GET 1 次；`ok` 缺失/`null` → `None` 且 `is_ok()` 为 false；`ok=true` 但 diffs 非空/缺失 → `is_ok()` false；`day` 不一致 → `Decode`；未知字段保留 `extra`
- [x] `Health.live_gate` additive typed：旧 payload → `None`；缺字段 → `None`/空 reasons 且 `is_ready()` 仅 `Some(true)` 为 true；类型错 → `Decode`；`HealthLive` 不变；无凭证泄漏
- [x] 既有测试不改且全绿（`a_mock_readonly`/`live_readiness`/`a_mock_resting`/`unified`/`m13_3_order_status`）；`Order.extra["status_semantic"]`/`extra["fills"]` 语义不变
- [x] `cargo test --locked --test live_followup`、`cargo test --locked --all-features`、`cargo test --locked` 全绿
- [x] `cargo clippy --locked --all-targets --all-features -- -D warnings` exit 0；`cargo fmt --all -- --check` exit 0
- [x] 版本仍 0.5.0、CHANGELOG/Cargo.toml/Cargo.lock/依赖/features 未改；`src/error.rs`/`src/http.rs` 未改；`scope_check` PASS；未改他仓/服务端/凭证；未 tag/push/publish/部署
- [x] `docs/a-client-api.md` 已更新（sync/reconcile/live_gate、错误分级、与 M18 字段对齐、ft_slicing M95 用法）

## 4. 证据命令（`evidence_run(M14)`）

```bash
cargo test --locked --test live_followup
cargo test --locked --all-features
cargo test --locked
cargo clippy --locked --all-targets --all-features -- -D warnings
cargo fmt --all -- --check
git diff --stat HEAD
```

## 5. 兼容性与回滚

- 兼容：全部 additive（新方法/新类型/新可选字段/新测试/文档）；`Order` 字段布局、`extra` 透传、M12 门禁与
  既有 golden 不变。a_server M18 残留风险（fill `seq` 按面板成交列表顺序 index+1 分配）以「唯一、严格递增、
  正数」校验容忍，不要求 `seq == index+1`。
- 回滚：revert M14 commit；不改服务端/配置/数据；无部署。

## 6. 提交与交付

- 流程：plan 更新 TODO 为 `todo_ready` + `scope_check` → test red lane（`tests/live_followup.rs` 冻结 hash）→
  todo green → test verify → plan accept → `commit_request` → main/user 批准 → commit（**不 push**）。
- **压缩目标（用户 12-29 16:38 CST）**：12-29 09:30Z 前 TODO ready；12-29 10:30Z 前 red；12-29 15:00Z 前 green；
  12-29 17:00Z 前 verify+accept；12-30 上午 commit 合入（最晚 12-30 12:00Z），供 ft_slicing M95 接入并留出
  12-30 Air/ops 闭环窗口；任一时点滑期立即报 main。

## 验收记录

- 2026-12-29T09:06:41.212Z **通过** by plan — head 0c50df00 (dirty)
  - 依据: cargo fmt --all -- --check (exit 0)
  - 说明: plan 复核通过：5 文件均在影响文件（scope_check todo/plan PASS），无越界/无新依赖/未改 Cargo 版本或 CHANGELOG。证据 E1–E5 exit 0（tree b59edac0a34f）：E1 tests/live_followup 33 passed；E2 全特性；E3 默认；E4 clippy -D warnings；E5 fmt --check。复核要点：sync_order 门禁顺序 mock_only→live write gate→COID 零 HTTP，单跳 POST body {} 不重试不跟随重定向，回执 fail-closed（COID/is_final/status_semantic/mock=false/fills 严格递增正数/filled_quantity 与 sum/fill_price 加权均价），重复 sync 不本地累加；reconcile 严格公历 YYYY-MM-DD 零 HTTP、只读不受 gate/mock_only 限制、is_ok 仅 ok==Some(true)&&diffs==Some([])、day 回显不一致/非有限值→Decode；Health.live_gate additive typed（HealthLive 不变、旧 payload None）；Order 字段/extra 布局不变（M10/M13-3 golden 保持），新增 OrderStatusSemantic/Order::status_semantic_kind/OrderFill 别名/根重导出及 additive OrderState「PartiallyFilled」英文映射；docs/a-client-api.md 已更新（含 M18 对齐与 ft_slicing M95 用法）；无 TDD lane（todo 终端无 workflow MCP，直接共享工作区实现，TDD gate 按无 lane 跳过；red 测试未单独冻结）。未真钱/未部署/未 push。 注意：最新证据之后工作区又发生了变化，建议重新跑 evidence_run。

