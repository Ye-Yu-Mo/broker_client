---
status: accepted
tdd: false
---

# TODO-M2: A 股字段契约对齐（B6）+ 0.4.2 多账户归因回归

> **SUPERSEDED（历史归档，2026-12-31 M20 标注）**：本里程碑已验收/已提交；本文件仅作历史记录（内容不删改），现行里程碑进展见 [PLAN.md](PLAN.md) 与 [docs/index.md](docs/index.md)。

> 受验 SHA：f3e5c9e68f87fc175d4d40a1d48648824862fe58
> 对应 PLAN：`PLAN.md` §6 M2　状态：待实现
> 程序阶段：P1　事实基准：`stock_broker_a_server` 0.4.2（未打 tag，2026-12-10 读码）
> 决策引用：`Q-broker_client-001`（A）；`Q-broker_client-002`（**A，2026-12-10 main 已答复**：
> B6 契约先做，真钱另闸；完成前保持 mock）
> 执行者：`todo@broker_client`　验收：`plan@broker_client` / main
> 契约：`broker-http-v1` @ `stock_broker_a_server@v0.4.1`（v0.4.2 未打 tag；pin/tag 由 main/user 决定）
> 基线：M1（`f3e5c9e`）已交付 A 0.4.2 多账户归因（`Order.account`、统一 `init_mock_account`
> 尊重 `account`、trait `mock_account_for`）；**本 M 不重复实现，只做回归**。

## 0. 边界

**做什么**：只修 `broker_client` 对 `stock_broker_a_server` 当前 JSON 的**字段名/语义映射**（伞仓
`docs/08-issues.md` 的 **B6**，不是 console 的 B6/equity）：A 股资金、持仓、委托/成交、盈亏
反序列化类型；统一 `BrokerClient` 视图；订单状态语义化；parity 表；契约测试与文档。

**不做什么**：
- 不改 server / 协议 / TW schema（TW 0.1.10 仅回归）；不改任何**请求体**（本 M 只动响应类型）。
- 不改 `ex_monitor`、不动 live、不改 `mock`/`dry_run`/`live_enabled` 等任何开关；不部署。
- 不做全量 parity 审计；不类型化 M7 前向埋点字段（`decision_ms`/`quote_*`/`book_*` 等，保留 `extra`）。
- **不 bump 版本、不 `git tag`、不改根 `program.yaml` 的 `broker-http-v1` pin、不 push**——发布决策归 main/user。

**禁止改动**：版本号与依赖（`Cargo.toml` / `Cargo.lock` 不动）；工作流配置；伞仓文件；`src/client/tw.rs` 与 TW 类型（只回归）。

### 0.1 影响文件

- **影响文件**：
  - `src/client/a/types.rs`
  - `src/client/a/mod.rs`
  - `src/types.rs`
  - `tests/unified.rs`
  - `docs/a-client-api.md`
  - `CHANGELOG.md`

> 恰好 6 个文件；`scope_check(repo="broker_client", milestone="M2")` 必须 PASS。
> 若实现中发现必须改第 7 个文件（例如 server 契约歧义），先停下问 plan，不要自行扩表。

## 1. 现状（读码，2026-12-10）

B6 的机制：客户端响应结构用**语义名**（`quantity`/`cost_price`/`cash`/`order_no`…），server 用
**面板原名**（`total`/`cost`/`cash_balance`/`contract_id`…）。结构体全是 `#[serde(default)]`
+ `#[serde(flatten)] extra`，名字对不上时**不报错**，值静默进 `extra`，调用方读到 `None`。
mock 路径恰好字段对得上，所以 mock 一直正常，真实账户一接就空。

server 事实源（读码）：
- 资金：`stock_broker_a_server/src/broker/funds.rs`（`AccountFunds`）
- 持仓：`stock_broker_a_server/src/broker/positions.rs`（`Position`）
- 委托/成交面板：`stock_broker_a_server/src/broker/orders.rs`（`Order` / `Trade`）
- 本地订单记录：`stock_broker_a_server/src/engine/state.rs`（`OrderRecord`）
- 路由与包装：`stock_broker_a_server/src/api/http.rs`（`/v1/account`、`/v1/positions`、
  `/v1/orders`、`/v1/orders/{id}`、`/v1/pnl`）
- 真实 JSON 形状可直接对照 server 测试：`tests/api_read_test.rs::sample_snapshot`、
  `tests/order_query_test.rs`、`tests/mock_account_test.rs`（**不要**用 `tests/fixtures/*.json`，
  那是 AX 面板树，不是 HTTP JSON）。

## 2. Parity 表（server → client，本 M 的验收依据）

### 2.1 `GET /v1/account` → `a::AccountFunds` → 统一 `Account`

| server JSON | 语义 | client 现字段 | 现状 | M2 处理 |
|---|---|---|---|---|
| `total_asset` | 总资产 | `total_asset` | ✓ | 保持 |
| `total_market_value` | 持仓市值 | `market_value` | 名不符 → 恒 `None`，落 `extra` | `market_value` 加 `#[serde(alias = "total_market_value")]` |
| `cash_balance` | 现金余额 | `cash` | 恒 `None`，落 `extra` | `cash` 加 `#[serde(alias = "cash_balance")]` |
| `withdrawable` | 可取 | — | 落 `extra` | 新增 `withdrawable: Option<f64>` |
| `available` | 可用 | `available` | ✓ | 保持 |
| `frozen` | 冻结 | `frozen` | ✓ | 保持 |
| `total_pnl` | 累计盈亏 | — | 落 `extra` | 新增 `total_pnl: Option<f64>` |
| `day_pnl` | 当日盈亏 | — | 落 `extra` | 新增 `day_pnl: Option<f64>` |
| `raw` | 原始面板行 | — | 落 `extra` | 保留 `extra`（审计用，不类型化） |
| （server 不发 `account`/`currency`/`updated_at`） | — | 这三个字段 | 恒 `None` | 保留 Optional，文档标注“A 当前服务端不回显” |

### 2.2 `GET /v1/positions` → `a::Position` → 统一 `Position`

| server JSON | 语义 | client 现字段 | 现状 | M2 处理 |
|---|---|---|---|---|
| `total` | 股票余额 | `quantity` | 恒 `None` | `quantity` 加 `alias = "total"` |
| `available` | 可用余额 | `available_quantity` | 恒 `None` | `available_quantity` 加 `alias = "available"` |
| `cost` | 成本价 | `cost_price` | 恒 `None` | `cost_price` 加 `alias = "cost"` |
| `current_price` | 现价 | `last_price` / `market_price` | 恒 `None` | `last_price` 加 `alias = "current_price"`；`market_price` **不加 alias**，在统一转换里 `market_price.or(last_price)` |
| `market_value` | 市值 | `market_value` | ✓ | 保持 |
| `today_qty` / `yesterday_qty` | 今仓/昨仓 | 同名 | ✓ | 保持 |
| `symbol` / `name` | 代码/名称 | 同名 | ✓ | 保持 |
| `raw` | 原始行 | — | 落 `extra` | 保留 `extra` |
| （server 不发 `account`/`pnl`/`pnl_ratio`/`updated_at`） | — | 这些字段 | 恒 `None` | 保留 Optional，文档标注 |

### 2.3 委托/成交/本地订单

**2.3.1 `GET /v1/orders?type=order`（面板委托，server `broker/orders.rs::Order`）**

| server JSON | 语义 | client 现字段 | 现状 | M2 处理 |
|---|---|---|---|---|
| `order_date` / `order_time` | 委托日期/时间 | — | 落 `extra` | 新增 `order_date`/`order_time: Option<String>` |
| `contract_id` | 合同号 | `order_no` | 恒 `None` | `order_no` 加 `alias = "contract_id"`（A 的合同号统一进 `order_no`，与 TW 对齐；**不**再加独立 `contract_id` 字段，避免同一 wire key 被两个字段消费） |
| `filled_price` | 成交价 | `fill_price` | 恒 `None` | `fill_price` 加 `alias = "filled_price"` |
| `status` | 状态原文（中文，如 `已成`/`已报`） | `status` | ✓（原文） | 保持原文；语义见 §2.5 `Order::state()` |
| `quantity` / `filled_quantity` / `price` / `symbol` / `name` / `side` | — | 同名 | ✓ | 保持 |
| `raw` | 原始行 | — | 落 `extra` | 保留 `extra` |

**2.3.2 `GET /v1/orders/{id}`、`POST /v1/orders`、cancel/replace（本地记录 `OrderRecord`）**

| server JSON | 语义 | client 现字段 | 现状 | M2 处理 |
|---|---|---|---|---|
| `client_order_id` / `status` / `symbol` / `side` / `price` / `quantity` / `dry_run` / `mock` / `account` / `fill_price` / `filled_quantity` / `filled_at_ms` / `message` | — | 同名 | ✓（`account` 为 M1） | 保持 |
| `created_at_ms` / `updated_at_ms` | 创建/更新时间（epoch ms） | `created_at` / `updated_at`（String） | 名不符 → `None`，落 `extra` | 新增 `created_at_ms`/`updated_at_ms: Option<u64>`；**保留** `created_at`/`updated_at: Option<String>` 作兼容（server 不发，恒 `None`） |
| `trading_day` | 交易日 `YYYY-MM-DD` | — | 落 `extra` | 新增 `trading_day: Option<String>` |
| `contract_id` | THS 合同号 | `order_no` | 恒 `None` | 同 2.3.1：`order_no` 加 `alias = "contract_id"` |
| `cancel_*` / `replace_*` / `previous_*` / `decision_ms` / `request_ms` / `quote_*` / `submit_*` / `fill_ms` / `book_*` | 撤改单与 M7 前向埋点 | — | 落 `extra` | **保留 `extra`，不类型化**（M7 口径未冻结） |

**2.3.3 `GET /v1/orders?type=trade`（成交面板，server `Trade`）**

| server JSON | 语义 | client 现字段 | 现状 | M2 处理 |
|---|---|---|---|---|
| `contract_id` | 合同号 | `order_no` | 恒 `None` | `order_no` 加 `alias = "contract_id"` |
| `trade_date` / `trade_type` | 成交日期/类型 | — | 落 `extra` | 新增 `trade_date`/`trade_type: Option<String>` |
| `trade_id` / `trade_time` / `symbol` / `name` / `side` / `quantity` / `price` / `amount` | — | 同名 | ✓ | 保持 |
| `raw` | 原始行 | — | 落 `extra` | 保留 `extra` |

### 2.4 `GET /v1/pnl` → `a::Pnl`

| server JSON | 语义 | client 现字段 | 现状 | M2 处理 |
|---|---|---|---|---|
| `day_pnl` | 当日盈亏 | `today_pnl` | 名不符 → `None` | `today_pnl` 加 `alias = "day_pnl"` |
| `total_pnl` | 累计盈亏 | `total_pnl` | ✓ | 保持 |
| （server 不发 `realized_pnl`/`unrealized_pnl`/`total_asset`/`updated_at`） | — | 这些字段 | 恒 `None` | 保留 Optional，文档标注 |

### 2.5 订单状态语义（`Filled` vs `Confirmed`）

server 引擎的状态名与直觉**相反**（`src/broker/order.rs:221-233`、`src/engine/state.rs:17-26`）：

| server 状态串 | 真实含义 | THS 面板原文 |
|---|---|---|
| `Confirmed` | **已成交** | `已成`、`全部成交`、`完全成交` |
| `Filled` | **已报（未成或部成）** | `未成`、`未报`、`待报`、`已报`、`已申报`、`正常`、`部分成交`、`部成` |
| `Pending` / `Filling` | 待报 / 报单中 | — |
| `Cancelled` | 已撤 | `已撤`、`已撤销`；`已废`/`废单` 为 `Void` |
| `Rejected` / `Failed` / `NeedManualReview` | 拒绝 / 失败 / 需人工 | — |

`GET /v1/orders?type=order` 的 `status` 是**中文原文**，本地记录/提交响应是**英文枚举串**；
client 目前两者都原样透传。M2 增加**只读语义化**（不改 wire、不改 `status` 字段）：

- `a::types` 新增 `pub enum OrderState { Pending, Filling, Working, PartiallyFilled, Filled,
  PendingCancel, Cancelled, Void, Rejected, Failed, NeedManualReview }`
  - `Working` = 已报/未成（覆盖 server `Filled` 与面板“已报”；引擎把部成也并进 `Filled`，
    故英文 `Filled` 一律映射 `Working`）。
  - `Filled` = server `Confirmed` / 面板“已成”。
- `impl Order { pub fn state(&self) -> Option<OrderState> }`：同时接受英文枚举串与中文面板原文；
  未知/空 → `None`。逐条映射写入 `docs/a-client-api.md`。

### 2.6 缓存包装 `Cached<T>`

server 缓存降级响应为 `{ "data": ..., "from_cache": true, "stale": bool, "cached_at": ... }`
（`src/api/http.rs:865-871` 等）。client `Cached` 已解析 `from_cache`/`cached_at`，
**`stale` 被丢弃**。M2 增加 `pub stale: Option<bool>`（`None` = 响应未带该标记）。

## 3. 任务

### T1：资金与盈亏字段对齐（`src/client/a/types.rs`）

- `AccountFunds`：`market_value` 加 `alias = "total_market_value"`；`cash` 加 `alias = "cash_balance"`；
  新增 `withdrawable`、`total_pnl`、`day_pnl: Option<f64>`（均 `#[serde(default)]`）。
- `Pnl`：`today_pnl` 加 `alias = "day_pnl"`。
- 单测：用 §1 的真实 JSON 形状断言类型化值，且 `extra` 中**不再**出现这些 key。

### T2：持仓字段对齐（`src/client/a/types.rs`）

- `Position`：`quantity`←`total`、`available_quantity`←`available`、`cost_price`←`cost`、
  `last_price`←`current_price`（都走 `alias`）；`market_price` 不加 alias。
- 单测：真实持仓 JSON → 四个字段有值；`extra` 不再含 `total`/`available`/`cost`/`current_price`。

### T3：订单/成交字段对齐（`src/client/a/types.rs`）

- `Order`：`order_no` 加 `alias = "contract_id"`；`fill_price` 加 `alias = "filled_price"`；
  新增 `created_at_ms`/`updated_at_ms: Option<u64>`、`trading_day: Option<String>`、
  `order_date`/`order_time: Option<String>`。
- `Trade`：`order_no` 加 `alias = "contract_id"`；新增 `trade_date`/`trade_type: Option<String>`。
- 单测：面板委托 JSON（`filled_price`/`contract_id`/中文 status）、本地记录 JSON
  （`created_at_ms`/`trading_day`/`account`/`mock`）、成交 JSON 各一条；断言值正确、
  `extra` 不再含对应 key。

### T4：订单状态语义化（`src/client/a/types.rs`）

- 按 §2.5 新增 `OrderState` 与 `Order::state()`；不新增/不改任何 wire 字段。
- 单测：`Confirmed→Filled`、`Filled→Working`、`已成→Filled`、`已报→Working`、
  `部分成交→PartiallyFilled`、`已撤→Cancelled`、`已废→Void`、`待撤→PendingCancel`、
  未知串→`None`。

### T5：统一视图映射（`src/client/a/mod.rs` + `src/types.rs`）

- `src/types.rs` 统一 `Account` 新增 `total_pnl`/`day_pnl: Option<f64>`（`withdrawable` 已有）。
- `a/mod.rs::account`：回填 `withdrawable`/`total_pnl`/`day_pnl`；`market_value`/`cash` 随 T1 自动正确。
- `From<a::Position> for 统一 Position`：`market_price: position.market_price.or(position.last_price)`。
- `From<a::Order> for 统一 OrderStatus`：`order_no` 已由 alias 填好；把 T3 新类型化、但统一类型
  没有对应字段的值（`created_at_ms`、`updated_at_ms`、`trading_day`、`order_date`、`order_time`）
  **重新写回统一 `extra`**，保持现有“统一视图无损”的约定（与 `filled_at_ms` 的处理一致）。
- 单测/集成测试：见 §4。

### T6：`Cached<T>` 保留 `stale`（`src/client/a/types.rs`）

- 新增 `pub stale: Option<bool>`；`Deserialize` 从 `stale` 读取（wrapped/bare 两条路径都赋值，
  bare 无该键 → `None`）。
- 单测：`{"data": [...], "from_cache": true, "stale": true, "cached_at": 1}` → `stale == Some(true)`；
  bare 数组 → `None`。

### T7：文档、CHANGELOG 与多账户回归

- `docs/a-client-api.md`：贴 §2 的 parity 表；写清 §2.5 状态语义；写清“server 不回显的字段恒 `None`”。
- `CHANGELOG.md`：在 `## [Unreleased]` 增补；**不动版本号**；明确
  ① 改读 `extra["<key>"]` 的调用方应改用类型化字段；
  ② `Cached` 新增 `stale`（结构体字面量构造的下游需补字段）。
- 多账户回归（M1 已覆盖，不重复实现）：确认以下用例仍绿——
  A 命名账户 `init_mock_account` 透传 `account`、`None` 时 body 不含 `account`；
  trait `mock_account_for` 按名读；mock 单 `account` 到达统一 `OrderStatus`。
  若 T1–T5 改动触及这些断言，就地更新断言值（不得放宽语义）。

## 4. 测试计划

- **单元测试**（`src/client/a/types.rs`）：T1–T4、T6 的用例；JSON 形状取自 §1 的 server 测试。
- **集成测试**（`tests/unified.rs`，wiremock，`Box<dyn BrokerClient>`）：
  - `GET /v1/account` 返回 `{total_asset,total_market_value,cash_balance,withdrawable,available,frozen,total_pnl,day_pnl}`
    → 统一 `Account` 的 `market_value`/`cash`/`withdrawable`/`total_pnl`/`day_pnl` 全部有值。
  - `GET /v1/positions` 返回 `{total,available,cost,current_price,market_value,today_qty,yesterday_qty}`
    → 统一 `Position` 的 `quantity`/`available_quantity`/`cost_price`/`last_price`/`market_price` 有值。
  - `GET /v1/orders/{id}` 返回 `contract_id`/`created_at_ms`/`account`/`mock`
    → 统一 `OrderStatus.order_no` 有值、`extra` 保留 `created_at_ms`、`account` 正确（M1 回归）。
  - `GET /v1/pnl` 返回 `{day_pnl,total_pnl}` → `today_pnl` 有值。
- **回归**：TW 既有 wiremock 用例零改动全绿（TW 0.1.10 无 schema 变更）；M1 多账户用例全绿。
- **命令**（与 M1 一致，fmt 用 `-p`）：
  `cargo test --locked --all-features`；`cargo fmt -p broker_client -- --check`；
  `cargo clippy --locked --all-targets --all-features -- -D warnings`；
  `cargo doc --no-deps --all-features`。

## 5. 验收标准

- [x] §2.1–§2.4 的 PARITY 表逐行落地：真实 JSON 名 → 类型化字段；对应 key 不再落 `extra`。
- [x] 统一 `Account`/`Position`/`OrderStatus`/`Pnl` 读取正确（§4 集成用例）。
- [x] `Order::state()` 按 §2.5 映射；`status` 字段仍为服务端原文（无 breaking）。
- [x] `Cached.stale` 正确解析。
- [x] M1 多账户归因用例零回归；TW 0.1.10 零 wire 变更。
- [x] `cargo test --locked --all-features`、`cargo fmt -p broker_client -- --check`、
      `cargo clippy --locked --all-targets --all-features -- -D warnings`、
      `cargo doc --no-deps --all-features` 全绿。
- [x] `docs/a-client-api.md` 与 `CHANGELOG.md` 同步；版本/依赖/契约配置未改；改动恰好 6 个影响文件。

## 6. 证据要求

```text
evidence_run(repo="broker_client", milestone="M2", command="cargo test --locked --all-features")
evidence_run(repo="broker_client", milestone="M2", command="cargo fmt -p broker_client -- --check")
evidence_run(repo="broker_client", milestone="M2", command="cargo clippy --locked --all-targets --all-features -- -D warnings")
evidence_run(repo="broker_client", milestone="M2", command="cargo doc --no-deps --all-features")
```

## 7. 兼容性与回滚

- **非破坏**：alias 保留既有 Rust 字段名，A/TW 下游源码不用改；新增字段一律 `Option` +
  `#[serde(default)]`；请求体零改动（本 M 不碰请求类型）。
- **唯一行为差异**：这些 wire key 从 `extra` 移到类型化字段。读 `extra["total"]` /
  `extra["cash_balance"]` 等的代码需改用类型化字段（`CHANGELOG` 注明，仓内已确认无调用方）。
- **`Cached` 加 `stale`**：读取方向源码兼容；仅用结构体字面量构造 `Cached` 的下游需补字段
  （公共 API 的响应包装，属于 CHANGELOG 记录的 source-compat 变更）。
- **回滚**：revert 本 M 提交即可；无运行时、无 live、无数据影响。

## 8. 发布与真钱边界（已裁决）

- **不 bump 版本、不打 tag、不改 `program.yaml` 契约 pin、不 push**；发布由 main/user 决定。
- **`Q-broker_client-002` = A（2026-12-10 main 答复）**：M2 只做 B6 字段契约对齐 + parity 表 +
  契约测试；0.4.2 多账户归因只回归；**不放行真钱、不改 live 开关**。
- **真钱风险（审查 R2）**：B6 修好后 `a::Position` 的 `quantity`/`cost_price`/`available_quantity`
  会真正填值，`ex_monitor` 的 `missing_snapshot` 天然拒单条件随之消失。本 M **只交付客户端映射**，
  不改 `ex_monitor`；`ex_monitor` 侧另立里程碑加 live 硬闸（真实 JSON 契约测试 → 确认后错误人工
  复核 → 5 日 dry-run 影子 → 双开关/白名单/限额 → 撤单/心跳），**完成前保持 mock**。
- 本决策已回写 PLAN §6 M2，并 close `Q-broker_client-002`。

## 9. 提交与交付

- **TDD 模式**：本文件 frontmatter 为 `tdd: false`（经典流程）。原因：PLAN/TODO 尚未提交，
  workflow 的 lane 从 HEAD 创建、看不到本文件；仍按 **test 先写 red → todo 转 green → verify**
  的顺序执行，只是共用 canonical 工作区、不走 lane 交接。
- 实现前先 `milestone_claim(milestone="M2")`；完成后 `evidence_run` 记录 §6，再 `milestone_complete`。
- `scope_check(repo="broker_client", milestone="M2")` 必须 PASS（6 个影响文件内）。
- `plan` 验收通过 → `commit_request` 经用户批准后 `commit`；**不 push**。
- ETA：约 **1 人日**（3 个源码文件 + 集成测试 + 文档），不含评审等待。

## 验收记录

- 2026-12-10T22:31:53.482Z **通过** by plan — head f3e5c9e6 (dirty)
  - 依据: cargo doc --no-deps --all-features (exit 0)
  - 说明: plan 独立复跑 E1–E4 全绿（cargo test 178 unit + 14 integration、fmt --check、clippy -D warnings、doc），scope_check 恰好 6 文件 PASS，Cargo.toml/Cargo.lock 未改。逐项核对：T1 account/pnl alias 与 withdrawable/total_pnl/day_pnl；T2 position total/available/cost/current_price alias 且 market_price 统一回退；T3 order contract_id→order_no、filled_price→fill_price、created_at_ms/updated_at_ms/trading_day/order_date/order_time、trade_date/trade_type；T4 OrderState 中英文映射（Confirmed→Filled、Filled→Working）；T5 统一 Account 字段、Order 无槽位字段回写 extra；T6 Cached.stale；T7 docs parity 表/状态语义 + CHANGELOG。M1 多账户与 TW 用例零回归；Cached 仅 crate 内构造，ex_monitor 无结构体字面量下游。未改版本/依赖/server/TW schema/live/ex_monitor，未 push。

