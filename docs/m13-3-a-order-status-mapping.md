# M13-3（broker_client 侧）A 股订单状态映射与 `is_final`

> **SUPERSEDED（历史设计记录，2026-12-31 M20 标注）**：M10（2026-12-23）设计记录原文（保留供追溯，不删改）；后续 M14 已新增 typed `OrderStatusSemantic` / `Order::status_semantic_kind` 等。当前接口以 [`a-client-api.md`](a-client-api.md) 为准；索引见 [`docs/index.md`](index.md)。
> last_verified: 2026-12-31（代码基线 `142cc76`（其后仅 docs-only 提交，HEAD 以 `git log -1` 为准）；校验：`git log -1` + `PLAN.md` 状态；历史设计记录，未改写原文）
>
> 里程碑：M10（broker_client）｜ 决策依据：D172 第 6 条（服务端/协议 additive 暴露
> `is_final`/显式映射并保持旧字段兼容；`broker_client`/消费方统一映射）
> 服务端契约：`stock_broker_a_server` M16（`08a9c3a`，
> `docs/order-semantics-m13-3.md`）｜ 测试：`tests/m13_3_order_status.rs`
> 范围：只做本地 additive typed 字段与映射；不改写 `status` 原文、不改写接口、不新增依赖、
> 不做 `trading_protocol` 统一改造（e8/f64 另议）。

## 1. 客户端新增字段与方法

### 1.1 `a::Order`（`src/client/a/types.rs`）

- 新增 `pub is_final: Option<bool>`，serde 属性 `#[serde(default, skip_serializing_if = "Option::is_none")]`。
  - 服务端响应带 `is_final: true/false` → `Some(true)/Some(false)`；
  - 旧响应（0.5.0 以前）没有该字段 → `None`；
  - `#[serde(flatten)] extra` 不再重复保留 `is_final` 键（已类型化）；
  - `status` 原文逐字保留，任何路径都不改写。
- 新增 `Order::is_final(&self) -> bool`：显式字段优先，缺省走状态语义 fallback。
- `Order::is_terminal(&self)` 改为与 `Order::is_final()` 完全一致（二者恒等）。
- `Order::state()` 仅一处语义细化：wire `Filled` 且 `mock == Some(true)` → `OrderState::Filled`；
  非 mock / mock 缺省或 false 仍为 `OrderState::Working`。
- `Order::was_accepted()` 语义不变（非空 `status` 且不是 `Rejected`/`Failed`）。
- 注意：`status_semantic`（本地订单记录）与 `status_kind`（THS 面板行）本 M **不类型化**，
  继续透传在 `extra` 中（后续需要时再单独里程碑类型化）。

### 1.2 统一 `types::OrderStatus`（`src/types.rs`）

- 新增 `pub is_final: Option<bool>`（`serde(default, skip_serializing_if = "Option::is_none")`）。
- `From<a::Order> for OrderStatus` 始终回填为确定的 `Some(bool)`：
  `order.is_final.or(Some(order.is_final()))`（显式值优先，否则由 fallback 计算）。
- TW / Ft 转换保持 `None`，不编造；`None` 不序列化，因此既有 JSON golden 不出现
  `"is_final": null`，字节形状不变。
- `OrderStatus` 的 `status` 仍为原始 wire 文本；A 转换不改其它统一字段。

## 2. 映射矩阵

`Order::is_final()` / `Order::is_terminal()` 的判定顺序：

1. `self.is_final == Some(v)` → 直接返回 `v`（不管 `status`/`mock`/中文文案）。
2. 否则按状态语义 fallback：`is_final == is_terminal_state(state())`，其中终态集合为
   `Filled | Cancelled | Void | Rejected | Failed`；`Pending | Filling | Working |
   PartiallyFilled | PendingCancel | NeedManualReview` 及未知/空/缺失返回 `false`。

### 2.1 英文状态（本地订单记录 / 写接口响应）

| wire `status` | `mock` | `OrderState` | `is_final()` fallback | `was_accepted()` |
|---|---|---|---|---|
| `Pending` | 任意 | `Pending` | `false` | `true` |
| `Filling` | 任意 | `Filling` | `false` | `true` |
| `Filled`（大小写不敏感） | `false` / 缺省 | `Working` | **`false`**（live 在途） | `true` |
| `Filled` | `true` | `Filled` | **`true`**（mock 立即成交终态） | `true` |
| `Confirmed` | 任意 | `Filled` | `true` | `true` |
| `Cancelled` / `Canceled` | 任意 | `Cancelled` | `true` | `true` |
| `Rejected` | 任意 | `Rejected` | `true` | `false` |
| `Failed` | 任意 | `Failed` | `true` | `false` |
| `NeedManualReview` / `need_manual_review` | 任意 | `NeedManualReview` | `false` | `true` |
| 未知 / 空串 / 缺失 | 任意 | `None` | `false` | 非空未知 `true`；空/缺失 `false` |

显式 `is_final` 覆盖示例：`Confirmed + is_final=false` → `is_final()==false`；
`Filled + mock=false + is_final=true` → `true`；`Filled + mock=true + is_final=false` → `false`；
`已成 + is_final=false` → `false`；`Pending + is_final=true` → `true`。覆盖只影响
`is_final()`/`is_terminal()`，不改变 `state()`、`status` 原文与 `was_accepted()`。

### 2.2 中文面板文案（THS 委托面板行）

| wire `status` | `OrderState` | `is_final()` fallback |
|---|---|---|
| `已成` / `全部成交` / `完全成交` | `Filled` | `true` |
| `已撤` / `已撤销` | `Cancelled` | `true` |
| `已废` / `废单` | `Void` | `true` |
| `待撤` | `PendingCancel` | `false` |
| `部分成交` / `部成` | `PartiallyFilled` | `false` |
| `未成` / `未报` / `待报` / `已报` / `已申报` / `正常` | `Working` | `false` |
| 其它 / 空 | `None` | `false` |

面板行若带服务端 `is_final: bool`（a_server M16 `PanelOrderRow`）同样优先于上表 fallback；
`status_kind` 仍在 `extra` 中透传。

### 2.3 统一 `OrderStatus.is_final`（A 转换）

| `a::Order` 状态 | 转换后的 `OrderStatus.is_final` |
|---|---|
| 任意带显式 `is_final`（Some） | `Some(该值)`（原样回填，不经推断） |
| 无显式值，fallback 为终态 | `Some(true)` |
| 无显式值，fallback 为非终态 | `Some(false)` |
| TW / Ft 转换 | `None`（JSON 省略该键） |

## 3. Golden / 负例

- **0.5.0 golden 不回归**：旧 JSON（无 `is_final`）下，非 mock `Filled` 仍 `Working`/非终态，
  `Confirmed` 仍终态，中文文案与 `was_accepted()` 逐项不变；`tests/a_mock_readonly.rs` 既有断言
  原样通过。
- **新增 mock golden**：`mock=true, status="Filled"`（旧服务端无 `is_final`）→
  `state()==Some(Filled)`、`is_final()/is_terminal()==true`、`was_accepted()==true`、`status=="Filled"`。
- **负例**：
  - `status` 缺失 / 空串 / 空白 → `state()==None`、`is_final()==false`；显式 `is_final=true`
    时 `is_final()==true` 但 `state()` 仍为 `None`（不编造状态）。
  - 未知非空 `status`（如 `mystery-status` / `Submitted`）→ `state()==None`、
    `is_final()==false`；`was_accepted()==true`。
  - `was_accepted()` 边界：`Rejected + is_final=true` 仍 `false`；
    `Failed + is_final=false` 仍 `false`；`Confirmed + is_final=false` 仍 `true`。
- **非布尔 `is_final`（标准 serde 行为）**：字段类型为 `Option<bool>`，不做隐式转换、不落入
  `extra`：
  - JSON `null` → `None`（等同缺省）；
  - 字符串（`"true"`/`"false"`）、数字（`1`/`0`）、对象 `{}`、数组 `[]` → **反序列化返回错误**
    （`Order`/`OrderStatus` 解析失败）。消费方不要把非布尔值混入该字段；服务端契约保证为 bool。

## 4. 与 a_server M16 契约对齐记录

- **本地订单记录类响应**（`POST /v1/orders`、`cancel`、`replace`、`GET /v1/orders/{id}`、
  `GET /v1/orders?status=&start=&end=`）：a_server M16 追加
  `is_final: bool`（始终出现）与 `status_semantic: string`（`pending|filling|working|filled|
  cancelled|rejected|failed|need_manual_review`，不变量
  `is_final == status_semantic ∈ {filled, rejected, failed, cancelled}`）。
  - broker_client 本 M 只类型化 `is_final: Option<bool>`；`status_semantic` 原样留在 `extra["status_semantic"]`。
  - 字段名与本仓 `is_final` 一致，无需 `serde(alias)`。
- **THS 委托面板行**（`GET /v1/orders` 无本地筛选参数）：a_server M16 追加
  `status_kind: string | null`（`unfilled|partially_filled|filled|cancelled|void|pending_cancel`）
  与 `is_final: bool`（`status_kind.is_terminal()`，`null` 为 `false`）。
  - broker_client 类型化 `is_final`；`status_kind` 留在 `extra["status_kind"]`。
  - 面板行不产生 mock 单，`mock` 缺省。
- **旧服务端**：无新字段时客户端全部走 §2 fallback，与 0.5.0 行为一致（唯一有意差异：
  mock `Filled` 判终态，见 §6 风险）。
- **写接口请求体**：零变化；不新增/删除任何请求字段。

## 5. 与 `trading_protocol` v1 的差异（仅标注）

本 M **不引入** `trading_protocol` 依赖、**不做** proto/`*_e8`/f64 统一改造（M13-8 另议）；
以下仅记录差异，供后续统一时参考：

- 基线：`trading_protocol/proto/trading_protocol/v1/trading_protocol.proto` 的
  `enum OrderStatus` 是 `ORDER_STATUS_UNSPECIFIED/NEW/SUBMITTED/PARTIALLY_FILLED/FILLED/
  PENDING/REVIEW/REJECTED/CANCELLED/EXPIRED/FAILED`，**没有 `is_final` 字段**，语义按交易所
  生命周期命名（`FILLED` 直觉上即成交终态），与 A 股服务端“引擎名反直觉”
  （live `Filled` = 在途、`Confirmed` = 成交）不同。
- 本仓 A 客户端 `OrderState` 是 HTTP JSON 层的语义映射（`Filled` 线值 → `Working`、
  `Confirmed` → `Filled`、mock `Filled` → `Filled`），不是 proto 枚举的 1:1 转码。
- 后续若统一到 `trading_protocol`：需要先在 proto 层讨论 `is_final`（或
  `status_semantic`）的表示；`broker_client` 现有 `is_final: Option<bool>` 是 additive 兼容
  过渡，不承诺与 proto `ORDER_STATUS_*` 互转。

## 6. 消费方语义提示

| 消费方 | 建议/现状 | 说明 |
|---|---|---|
| `ex_monitor`（经 `broker_client`） | 用 `is_final()` / 统一 `OrderStatus.is_final` 判定终态 | live `Filled`（`is_final=false`/`status_semantic=working`）为在途，不当作已成交；live `Confirmed` 终态；两者 `was_accepted()` 均为 `true`。旧版 `Filled -> Submitted` 的保守分类仍兼容。 |
| `ft_slicing`（A 股 DCA mock 经 `broker_client`） | mock `Filled` 终态，不重发/不轮询 | `submit_mock_order` 返回 `mock=true, status="Filled"`：新服务端 `is_final=true`；旧服务端无 `is_final` 时由 `mock=true` fallback 仍判终态。**live 下单**勿用裸字符串 `Filled` 判终态，改用 `is_final()`；`dca/broker_a.rs` 当前 `matches!(status, "Filled" | "Confirmed")` 在 live 语义下有歧义，升级消费方时改读 `is_final`。 |
| `console`（只读展示） | 序列化 `OrderStatus` 即可 | `is_final` 为 `Some(true/false)` 时输出布尔键；`None`（TW/Ft 或未转换）不输出 `null`；`status` 原文保留，展示时不要用 `status` 猜终态。 |
| `factor_maker`（直发 HTTP） | 兼容、无需改动 | 旧字段/旧行为不变；后续可消费 `status_semantic == "filled"` 或 `is_final == true` 替代文本判断，当前不改。 |
| A 股 `client_order_id` 路径 | 客户端行为说明 | `client_order_id` 含 `-`/`.`/`_`/`~` 时不再百分号编码（如 `dca-1` 原样进路径；`/`、`?`、`#`、空格仍编码），符合 RFC 3986 unreserved 规则，避免 `%2D` 导致路由/对账匹配失败。TW/Ft 路径编码不变。 |

## 7. 兼容性与风险

- 兼容：`is_final` 字段与方法均为 additive；旧 JSON 走 fallback；`status` 原文不改写；
  请求体/写接口零变化；无新依赖。
- 风险：mock `Filled` 由旧 `Working` 改判 `Filled`/终态，依赖旧 mock 语义的调用方需复核
  （crate 内仅测试/文档使用；mock 单本就即时成交，符合 a_server M14 契约）；显式 `is_final`
  与服务端不一致时以服务端字段为准（服务端权威）。
- 回滚：revert 本 M 提交即可；无持久化格式变更。
