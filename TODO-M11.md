---
sha: 5a258b332c0e3033695a43a0e3d5c8394a68dc0f
status: accepted
tdd: true
---

# TODO-M11: `FtClient` typed 撤改/部分成交/查询 + 写门/幂等 fail-closed（D188/D176 S1-C 配套；wiremock/fixture）

> **SUPERSEDED（历史归档，2026-12-31 M20 标注）**：本里程碑已验收/已提交；本文件仅作历史记录（内容不删改），现行里程碑进展见 [PLAN.md](PLAN.md) 与 [docs/index.md](docs/index.md)。

> 对应 PLAN：`PLAN.md` §5/§6 M11　状态：**accepted/committed**（TODO 验收 sha `5a258b33`；实现 lane commit `00002c16` → merge canonical `7ded5b33`；不 push/不部署）
> 程序阶段：P1　事实基准：2026-12-24（HEAD `e1ef7b1`，broker_client 0.5.0；M1–M10 已交付）
> 决策依据：D188（root `528dbff`）第 2 项：`broker_client` typed FtClient cancel/replace/部分成交（并行服务端
> lane 解耦）；D176/Q-root-132=A 方案 1 + ft_slicing `docs/research/dca-plan1-execution-contract.md` §9.1
> （所有 broker 调用经 broker_client；部分成交/撤改同步/幂等 fail-closed；D111 `FtClient` 写路径）。
> 执行者：`todo@broker_client`（red 由 `test@broker_client/M11` 先写）　验收：`plan@broker_client`
> 时间窗口：首跑优先——**08:30–09:40 CST 不跑 cargo/evidence**；先写 red tests/fixture，09:40 后跑 cargo/evidence；
> 不改 live/PAUSE/ARM，不网络/不真钱/不部署、不 push/tag/publish。

## 0. 边界

**做什么**：
1. `src/client/ft/types.rs` typed 状态/部分成交/查询模型（`client-ft` feature）：
   - 新增 `FtOrderState`（`Submitted` / `PartiallyFilled` / `Filled` / `Cancelled` / `Rejected` / `Unspecified`）
     与 `FtOrderState::parse(&str) -> Option<Self>`（去空白、大小写不敏感，接受 `ORDER_STATUS_*`；未知 → `None`）；
     `is_final()`（仅 `Filled`/`Cancelled`/`Rejected` 为终态）、`is_partially_filled()`、`is_working()`；
   - `OrderUpdate` 与 `QueryOrderResponse` 增加 typed helper：`state() -> Option<FtOrderState>`、
     `is_final() -> bool`（未知/`Unspecified`/空一律 `false`，fail-closed，不误判终态）、
     `is_partially_filled() -> bool`、`filled_quantity_e8()`（`QueryOrderResponse` 缺省/负值按 `Option` 语义）、
     `remaining_quantity_e8(ordered_quantity_e8: i64) -> Option<i64>`（`ordered` 非正、`filled` 为负或
     `filled > ordered` 或缺失 → `None`，不伪造余量）、`filled_delta_e8(previous_filled_e8: i64) -> Option<i64>`
     （回退/负值 → `None`，供 S1-C 增量水位 fail-closed）；
   - additive 可选字段（serde default + skip_serializing_if none，不破坏既有 JSON/golden）：`OrderUpdate` /
     `QueryOrderResponse` 增加 `quantity_e8: Option<i64>`、`remaining_quantity_e8: Option<i64>`（旧响应缺省
     `None`；`extra` 不重复保留）；两结构的既有字段/名称/类型不变。
2. `src/client/ft/types.rs` + `src/client/ft/mod.rs` typed 撤改/路由查询写面：
   - 新增 `ReplaceOrderRequest`（`client_order_id`：新确定性替换键 `-r<n>`，必填；`new_price_e8` / `new_quantity_e8`
     至少一个且 >0；`attempt: Option<u32>` 0..=4；`reason: Option<String>`）与 `ReplaceOrderResponse`
     （`client_order_id`、`replaced_client_order_id: Option<String>`、`accepted: bool`、`replayed: bool`(默认
     false)、`status`、`status_text`、`filled_quantity_e8`、`filled_avg_price_e8`、`order_no`、`http_status`、
     `code`、`message`、`ts_ms`、`currency`、`extra` flatten；可选字段 default）；
   - 新增 `FtClient::replace_order(account: Option<&str>, client_order_id: &str, request: &ReplaceOrderRequest) -> Result<ReplaceOrderResponse>`：
     `POST /v1/orders/{client_order_id}/replace?account=<label>`（path 段沿用既有 `encode_path_segment`）；
   - 新增 `FtClient::replace_order_routed(route_key: &str, client_order_id: &str, request: &ReplaceOrderRequest) -> Result<ReplaceOrderResponse>`：
     `POST /v1/orders/{client_order_id}/replace?route_key=<encoded>`（trim 后空/空白 → `Error::InvalidRequest` 零 HTTP；不发 account）；
   - 新增 `FtClient::cancel_order_routed(route_key: &str, client_order_id: &str, request: &CancelOrderRequest) -> Result<CancelOrderResponse>`：
     `POST /v1/orders/{client_order_id}/cancel?route_key=<encoded>`（同上校验；既有 `cancel_order` 签名/请求字节不变）；
   - **写门 fail-closed**：所有写方法（既有 `submit_order`/`submit_order_routed`/`cancel_order` 与新
     `replace_order`/`replace_order_routed`/`cancel_order_routed`）在 `allow_writes=false` 时返回
     `Error::InvalidRequest` 且**零 HTTP**（replace/cancel 新增类恒需 `allow_writes=true`，无 dry-run 例外）；
   - **请求校验 fail-closed**（零 HTTP）：空/空白 `client_order_id`（原单 ID 或 replace 新键）、空/空白
     `route_key`、`ReplaceOrderRequest` 无有效变更（price/qty 均缺或 ≤0）或 `attempt > 4` 或新键等于原单 ID；
   - **幂等/未知 fail-closed**：POST 不自动重试；`409 idempotency_conflict`、`403 write_not_approved`、
     `422 route_error`/`limit_exceeded` 走既有 `Error::Api` 映射；`replayed: true` 原样解析供调用方判别；
     客户端不自动降级为 cancel+submit 另一键、不自动换键重试；`accepted=false`/未知状态明确返回给调用方。
3. 测试（TDD red → green；wiremock/fixture；不网络/无真实凭证/不真钱）：
   - 新增 `tests/ft_lifecycle.rs`（`[[test]]` gated `client-ft`）：
     - `FtOrderState` 解析/终态/部分成交矩阵（含 `UNSPECIFIED`、空、未知、大小写/空白、原始码 `status_text` 保留）；
     - `remaining_quantity_e8` / `filled_delta_e8` 边界（缺失、负、回退、filled>ordered、正常）；
     - `get_order` / `list_orders` fixture：`PARTIALLY_FILLED` 多次增量 `filled_quantity_e8`/`filled_avg_price_e8`、
       `FILLED`/`CANCELLED`/`REJECTED` 终态、`SUBMITTED` 在途、未知/UNSPECIFIED 非终态；旧响应缺省
       `quantity_e8`/`remaining_quantity_e8` → `None` 且 `extra` 干净；
     - write gate 负例：`allow_writes=false` 下 `replace_order`/`replace_order_routed`/`cancel_order_routed`
       → `Error::InvalidRequest` 且 wiremock 零请求；请求校验负例零 HTTP；
     - replace/cancel wiremock 正例：method/path/query（account 与 route_key 百分号编码）、body 字段、
       响应 typed 解析、`replayed:true`、`accepted:false`；
     - 错误映射：409 `idempotency_conflict`、403 `write_not_approved`、422 `route_error`；5xx/传输失败
       不自动重试（wiremock 期望恰好 1 次请求）；
     - S1-C 消费方 fixture：mock 腿订单 working→partial→filled/cancelled 的增量水位、撤改同步（`-r<n>` 新键）
       与幂等回放 fail-closed、未知状态不当作终态；
   - 既有 `tests/ft_client.rs`、`tests/ft_route_key.rs`、`tests/unified.rs` 等 golden 语义/请求字节不变。
4. 文档：
   - `docs/ft-client-contract.md` 增补 §3.9 `POST /v1/orders/{client_order_id}/replace`（account/route_key）、
     §3.10 `cancel?route_key=` 与部分成交/终态语义、幂等/错误（409/403/422/5xx 不重试）、字段表；
     标注为**客户端契约提案/fixture 对齐**（`stock_broker_ft_server` 对应端点/服务端实现由并行 lane 另行落，
     本 M 不依赖真服务/不联网/不部署）；
   - `docs/ft-client-api.md` 方法表/写门/状态与部分成交 helper/消费方（ft_slicing S1-C S1-B2）说明；
     `CHANGELOG.md`/版本号本 M 不动（由后续发布里程碑处理）。

**不做什么**：
- 不改 `stock_broker_ft_server`/`stock_broker_a_server`/`stock_broker_tw_server`/`ft_slicing`/`trading_protocol`
  他仓代码或 pin；不新增依赖/不 bump 版本/不改 `CHANGELOG` 版本头；不 tag/push/publish；不部署。
- 不真钱、不 live、不连真实非凸 H5/券商/网络；不碰 live/PAUSE/ARM；不改既有 `submit_order`/`submit_order_routed`/
  `cancel_order`/`get_order`/`list_orders` 的签名/请求字节/错误映射语义。
- 不做统一 `BrokerClient` trait 的 replace/A-TW 统一抽象改造（另立里程碑）；不改 A/TW 客户端与 `src/types.rs`
  统一模型；本 M 只做 `FtClient`（feature `client-ft`）与测试/文档。
- 不自动 cancel+submit 替代 replace、不自动重试写请求、不自动换键。

### 0.1 影响文件

- **影响文件**:
  - `src/client/ft/types.rs`
  - `src/client/ft/mod.rs`
  - `tests/ft_lifecycle.rs`
  - `Cargo.toml`
  - `docs/ft-client-contract.md`
  - `docs/ft-client-api.md`

> `Cargo.toml` 仅允许新增 `[[test]] name = "ft_lifecycle"` / `path = "tests/ft_lifecycle.rs"` /
> `required-features = ["client-ft"]`；不改依赖/features/版本。若需清单外文件先停下问 plan。
> `PLAN.md` / `TODO-M11.md` / `docs/evidence/M11.jsonl` 由 workflow 管理，不在此清单。
- **测试命令**：`cargo test --locked --no-default-features --features client-ft`
- **回归命令**：`cargo test --locked --all-features && cargo test --locked && cargo test --locked --no-default-features --features client-ft && cargo clippy --locked --all-targets --all-features -- -D warnings && cargo fmt --all -- --check`

## 1. 任务

### T1 — typed 状态/部分成交/查询模型（`src/client/ft/types.rs`）

- [ ] `FtOrderState` + `parse`（`ORDER_STATUS_*`，大小写/空白容错，未知 `None`）+ `is_final`/`is_partially_filled`/`is_working`。
- [ ] `OrderUpdate`/`QueryOrderResponse` helper：`state`/`is_final`（未知/Unspecified/空 → false）/
      `is_partially_filled`/`remaining_quantity_e8(ordered)`/`filled_delta_e8(previous)`（非法/回退 → None）。
- [ ] additive 可选字段 `quantity_e8`/`remaining_quantity_e8`（`Option<i64>`，serde default + skip none；
      旧响应缺省 None；`extra` 不重复）；既有字段/golden 不变。

### T2 — `FtClient` typed replace / cancel_routed + 写门与幂等 fail-closed（`src/client/ft/types.rs`、`mod.rs`）

- [ ] `ReplaceOrderRequest`/`ReplaceOrderResponse` typed 模型（`extra` flatten；可选字段 default）。
- [ ] `replace_order` / `replace_order_routed` / `cancel_order_routed`：路径/query 编码、account/route_key 解析与
      空白 fail-closed、`allow_writes=false` 零 HTTP `Error::InvalidRequest`。
- [ ] 请求校验零 HTTP（空/空白 id、无有效 price/qty、attempt 越界、新键==原单 ID 等）；POST 不自动重试、
      不自动降级/换键；409/403/422 走既有 `Error::Api` 映射；`replayed`/`accepted` 原样解析。
- [ ] 既有 `submit_order`/`submit_order_routed`/`cancel_order`/`get_order`/`list_orders` 签名与请求字节不变。

### T3 — 测试（red 由 test@broker_client/M11 先写；`tests/ft_lifecycle.rs`）

- [ ] 测试覆盖 §0 第 3 项全部矩阵/负例/正例/错误映射/S1-C 消费方 fixture；wiremock 零网络/无真实凭证。
- [ ] 既有 `tests/ft_client.rs`/`tests/ft_route_key.rs`/`tests/unified.rs` golden 不回归（仅允许按 TODO 补充断言或构造兼容）。

### T4 — 文档与契约对齐

- [ ] `docs/ft-client-contract.md` 增补 replace/cancel_routed/部分成交/幂等语义与字段表，标注 fixture 对齐/
      ft_server 端点为并行依赖（不联网/不部署）。
- [ ] `docs/ft-client-api.md` 方法表/写门/helper/消费方（ft_slicing S1-C）说明；不改版本号/CHANGELOG 版本头。

## 验收标准

- [x] `FtOrderState::parse` 与 `is_final`/`is_partially_filled` 矩阵正确；未知/`UNSPECIFIED`/空不判终态（fail-closed）
- [x] `OrderUpdate`/`QueryOrderResponse` helper 对缺失/负值/回退/`filled>ordered` 返回 `None` 或 `false`，不伪造余量/增量
- [x] `allow_writes=false` 下 `replace_order`/`replace_order_routed`/`cancel_order_routed` 返回 `Error::InvalidRequest` 且零 HTTP
- [x] 请求校验负例零 HTTP；正例 wiremock 校验 method/path/query/body；`replayed:true`/`accepted:false` 解析正确
- [x] 409 `idempotency_conflict`/403 `write_not_approved`/422 `route_error` 映射正确；5xx 不自动重试；无自动降级/换键
- [x] S1-C fixture 覆盖部分成交增量/撤改同步（`-r<n>`）/幂等回放/未知状态 fail-closed
- [x] `cargo test --locked --no-default-features --features client-ft`、`cargo test --locked --all-features`、`cargo test --locked` 全绿
- [x] `cargo clippy --locked --all-targets --all-features -- -D warnings` exit 0；`cargo fmt --all -- --check` exit 0
- [x] 既有 ft/unified golden 不变；`Cargo.toml` 仅新增 `[[test]] ft_lifecycle`（无依赖/features/版本改动）
- [x] 文档 `docs/ft-client-contract.md` + `docs/ft-client-api.md` 更新；未改清单外文件（`scope_check` PASS）；未改他仓/live/PAUSE/ARM；未 tag/push/publish/部署

## 4. 证据命令（`evidence_run(M11)`，09:40 CST 后运行）

```bash
cargo test --locked --no-default-features --features client-ft
cargo test --locked --all-features
cargo test --locked
cargo clippy --locked --all-targets --all-features -- -D warnings
cargo fmt --all -- --check
git diff --stat HEAD   # 核对仅影响文件
```

## 5. 兼容性与回滚

- 兼容：新增类型/字段/方法/additive `Option`；旧响应缺省走 `None`/非终态 fallback；既有方法签名与请求字节不变；
  无新依赖/不 bump 版本。
- 风险：replace/cancel_routed 端点为客户端契约提案（ft_server 并行实现）；在服务端就绪前仅 wiremock/fixture 验证，
  调用方不得据 fixture 视为生产可用；`quantity_e8`/`remaining_quantity_e8` additive 字段旧响应缺省 None。
- 回滚：revert 本 M 提交；不涉及部署或数据迁移。

## 6. 提交与交付

- TDD：plan spawn `test` red（lane）→ todo green → test verify → plan 验收 →
  `commit_request(repo="broker_client", milestone="M11", ...)` → main/user 批准 → `commit`（不 push）。
- 与 ft_slicing/并行 broker 服务解耦：接口契约以本文与 `docs/ft-client-contract.md` 为准；消费仓升级 pin/接线另立。

## 验收记录

- 2026-12-24T02:27:43.128Z **通过** by plan — head 5a258b33 (dirty)
  - 依据: git diff --stat HEAD (exit 0)
  - 说明: M11 验收通过（2026-12-24 10:27 CST）：E2–E13 全量证据 exit 0（todo green E2–E7 + test verify E8–E13）；scope_check PASS；接受 Q-broker_client-M11-001=A 授权下的 tests/ft_lifecycle.rs 路径字面量 drift（新 sha256 626d3ecdde208a9651c96ca18abc2a7b7714b6666d0f066ebc014dfbfafdfa3e，verify spawn 已用 handoff_note 重锁；仅路径 %2D/原单形式，断言语义未变）；FtClient replace/cancel_routed/部分成交/查询 + 写门/幂等 fail-closed 全部按 TODO-M11 验收；replace/cancel_routed 为客户端契约提案（ft_server 并行实现），本 M fixture-only 不联网/不部署/不真钱；未改版本/CHANGELOG/既有测试/他仓。

