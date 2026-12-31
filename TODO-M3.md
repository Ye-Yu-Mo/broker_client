---
sha: f792a5fcdd078c780f524cf9739909a13d317ef2
status: accepted
tdd: false
---

# TODO-M3: A 客户端全量接入补齐（health/live + M12 诊断 + 流水 + 订单失败分类）

> **SUPERSEDED（历史归档，2026-12-31 M20 标注）**：本里程碑已验收/已提交；本文件仅作历史记录（内容不删改），现行里程碑进展见 [PLAN.md](PLAN.md) 与 [docs/index.md](docs/index.md)。

> 对应 PLAN：`PLAN.md` §6 M3　状态：待实现
> 程序阶段：P1　事实基准：`stock_broker_a_server/docs/api.md` + server 源码（2026-12-11 读码）
> 审计依据：`docs/a-client-coverage-audit.md`（2026-12-11）
> 执行者：`todo@broker_client`　验收：`plan@broker_client` / main
> 契约：`broker-http-v1` @ `stock_broker_a_server@v0.4.1`（v0.4.2 未打 tag；pin/tag 由 main/user 决定）
> 基线：M1（多账户归因）、M2（B6 字段契约）均已验收/提交。**本 M 不重复实现它们。**

## 0. 边界

**做什么**：只补 `broker_client` 对 `stock_broker_a_server` **只读响应**的覆盖缺口：
`GET /v1/health/live`、M12 health 分层诊断字段、`GET /v1/account/transactions` 字段名、
本地订单记录的 `failure` 分类与 cancel/replace 生命周期稳定字段；补 wiremock/契约测试、
README mock 配置示例与 parity 文档。

**不做什么**：
- 不改 server / 协议 / TW schema（`stock_broker_tw_server` 只回归）；不改任何**请求体**字节。
- 不改 `BrokerClient` trait 的已有签名；`health_live` 只做 `AClient` 固有方法。
- 不类型化 M7 provisional 前向埋点（`decision_ms`/`request_ms`/`quote_*`/`submit_*`/`fill_ms`/
  `book_bid1`/`book_ask1`/`price_delta`），继续留在 `extra`。
- 不做未写入 `docs/api.md` 的 `GET /v1/config`、`GET /v1/orders?start/end`。
- 不支持每单 `X-Decision-Ms` 头（provisional；客户端 HTTP 层无 per-request header 入口）。
- 不改 `mock`/`dry_run`/`live_enabled` 等开关；不连真实服务、不下单、不部署。
- **不 bump 版本、不打 tag、不改根 `program.yaml`、不 push**。

**禁止改动**：`Cargo.toml` / `Cargo.lock`；TW 客户端与类型；工作流配置；伞仓文件。

### 0.1 影响文件

- **影响文件**：
  - `src/client/a/types.rs`
  - `src/client/a/mod.rs`
  - `src/types.rs`
  - `tests/unified.rs`
  - `docs/a-client-api.md`
  - `README.md`
  - `CHANGELOG.md`

> 恰好 7 个文件；`scope_check(repo="broker_client", milestone="M3")` 必须 PASS。
> 若实现中必须改第 8 个文件（例如发现 server 契约歧义），先停下问 plan，不要自行扩表。

## 1. 任务

### T1 — `GET /v1/health/live` + `HealthLive`

- `src/client/a/types.rs` 新增 `HealthLive`（全部 `Option` + `#[serde(default)]` + `extra`）：
  `status: Option<String>`、`pid: Option<u32>`、`version: Option<String>`、
  `started_at_ms: Option<u64>`、`uptime_ms: Option<u64>`、
  `config_generation: Option<u64>`、`screen_locked: Option<bool>`、
  `last_deep_probe_ok_ms: Option<u64>`、`timestamp_ms: Option<u64>`。
- `src/client/a/mod.rs` 新增 `pub async fn health_live(&self) -> Result<HealthLive>`，
  `GET /v1/health/live`。
- `src/lib.rs` 不新增（lib 不在影响文件里）；若现有 `pub use client::a::{...}` 列表需要
  导出 `HealthLive`，**把 `src/lib.rs` 列入影响文件并重新 `scope_check` 前先问 plan**。
  （优先在 `client::a::types` 内 `pub`，`AClient` 方法返回值可用完整路径；README 示例可
  使用 `broker_client::client::a::HealthLive`。若验收要求根导出，按扩展流程处理。）
- 测试：wiremock `GET /v1/health/live` 返回完整 9 字段 + 一个未知字段，断言字段值与
  `extra` 保留；404 映射为 `Error::Api`（沿用现有错误映射，不单独改 HTTP 层）。
- DoD：客户端可毫秒级读存活探针；不触碰 AX（server 侧保证）。

### T2 — M12 health 分层诊断类型化

- 在 `src/types.rs` 新增共享子类型（`Deserialize`，全部带默认）：
  - `HealthProbe { state: Option<String>, inflight_ms: Option<u64>, last_ok_ms: Option<i64> }`
  - `RefreshError { code: Option<String>, at_ms: Option<u64> }`
  - `MarketFeedHealth { ok: Option<bool>, reason: Option<String>, since_ms: Option<u64>,
    last_checked_ms: Option<u64>, samples: Option<u64> }`
  - `OrderFailure { code: Option<String>, message: Option<String>, retryable: Option<bool>,
    retry_after_ms: Option<u64>, detail: Value }`（T4 共用）
- `src/client/a/types.rs::Health` 增加（全部 `Option`/`Vec` + `#[serde(default)]`）：
  `reason: Option<String>`、`reasons: Vec<String>`、`retryable: Option<bool>`、
  `recommended_action: Option<String>`、`screen_locked: Option<bool>`、
  `probe_timeout: Option<bool>`、`probe: Option<HealthProbe>`、
  `last_refresh_error: Option<RefreshError>`、`gui_idle_ms: Option<u64>`、
  `snapshot_age_ms: Option<u64>`、`uptime_ms: Option<u64>`、
  `market_feed: Option<MarketFeedHealth>`、`live_enabled: Option<bool>`、
  `last_gui_ok_ms: Option<i64>`、`config_generation: Option<u64>`。
- 统一 `src/types.rs::Health` 增加同名可选字段（`probe`/`last_refresh_error`/`market_feed`
  用共享子类型），`From`/映射处（`AClient` 的 `BrokerClient::health`）逐字段透传；
  未新增的旧字段保持原样。
- 文档注释明确：`ax_probe_timeout` 时 `ths_online`/`ax_permission` 为 `None`，
  必须先读 `reason`，不要 `bool(None)`（`docs/api.md` §健康分层诊断）。
- 测试：wiremock 返回 §3.1 审计表中的完整 health JSON，断言 `reason`/`reasons`/
  `probe.state`/`last_refresh_error.code`/`market_feed.ok`/`live_enabled` 等；
  `serde_json` 单元测试断言这些键**不再**出现在 `extra`。
  统一测试：`BrokerClient::health()` 映射后 `reason` 等可见。

### T3 — `Transaction` 按 server 真实 JSON 对齐

- `src/client/a/types.rs::Transaction`：
  - `transaction_type` 增加 `#[serde(alias = "operation")]`；
  - 新增 `date: Option<String>`、`time: Option<String>`、`name: Option<String>`、
    `quantity: Option<f64>`、`price: Option<f64>`；
  - 保留 `transaction_id`/`remark`/`created_at` 字段以保持源码兼容，文档注释标注
    **A server 当前不发送，恒 `None`**；`symbol`/`amount`/`balance` 不变。
- 测试：用 server 真实形状
  `{"date":"20260826","time":"09:00:00","symbol":"600000","name":"浦发银行",
  "operation":"买入","quantity":100,"price":10,"amount":1000,"balance":5000,"raw":[]}`
  断言 `transaction_type == "买入"`、`date/time/name/quantity/price` 类型化、
  `extra` 不含这些键；同时保留一个旧字段形状用例证明不 panic。

### T4 — 订单 `failure` 类型化

- `src/client/a/types.rs::Order` 增加 `failure: Option<OrderFailure>`。
- 统一 `src/types.rs::OrderStatus` 增加 `failure: Option<OrderFailure>`；
  `From<Order> for OrderStatus`（`src/client/a/mod.rs`）透传。
- 测试：
  - `GET /v1/orders/{id}`（或 submit）返回 `failure{code,message,retryable,retry_after_ms,detail}`
    时 `order.failure.code` 等可见，`extra` 不含 `failure`；
  - 无 `failure` 的旧记录为 `None`；
  - 统一视图保留 `failure`。

### T5 — cancel/replace 生命周期稳定字段类型化

- `src/client/a/types.rs::Order` 增加（全部 `Option`，`#[serde(default)]`）：
  `cancel_requested_at_ms: Option<u64>`、`cancel_status: Option<String>`、
  `cancel_message: Option<String>`、`cancel_attempt_count: Option<u32>`、
  `replace_requested_at_ms: Option<u64>`、`replace_status: Option<String>`、
  `replace_message: Option<String>`、`replace_attempt_count: Option<u32>`、
  `previous_price: Option<f64>`、`previous_quantity: Option<f64>`、
  `reason: Option<String>`（`CancelOrderResponse.reason`）。
- `From<Order> for OrderStatus` 把上述字段（以及已有 `created_at_ms`/`updated_at_ms`/
  `trading_day`/`order_date`/`order_time` 的既有做法）继续**写回统一 `extra`**，
  保证统一视图无损；不新增统一字段。
- 测试：`get_order` 返回带 cancel/replace 字段的 `OrderRecord`，断言类型化且
  `extra` 不重复；`cancel_order` 响应带 `reason` 时 `order.reason` 可见。

### T6 — 文档与 mock 配置示例

- `README.md` 增加「A 股 mock 配置」代码块（可编译）：
  ```rust
  use broker_client::{AClient, ClientConfig, InitMockAccountRequest, OrderRequest};

  let client = AClient::new(
      ClientConfig::new("http://127.0.0.1:8787")
          .token("test-token"),
  );
  client.init_mock_account(&InitMockAccountRequest {
      account: "factor_maker".to_owned(),
      cash: 100_000.0,
      reset: true,
      ..Default::default()
  }).await?;
  let order = client.submit_order(
      &OrderRequest::mock("c1", "512100", "buy", 3.305, 100)
          .with_account("factor_maker"),
  ).await?;
  ```
  并写清：mock 不提交真实委托；`mock` 与 `dry_run` 互斥；账户已存在需 `reset=true`；
  `base_url`/`token`/`account` 各自作用；`mock=false` 时请求体与旧版逐字节一致。
- `docs/a-client-api.md`：
  - 新增 `GET /v1/health/live` 一节与 `HealthLive` 字段表；
  - `Health` 增加 M12 字段表，注明 `reason` 优先于布尔判据；
  - 新增 `GET /v1/account/transactions` → `Transaction` parity 表（含 `operation`→
    `transaction_type` alias、`date/time` 新增、旧字段恒 `None`）；
  - 订单一节增加 `failure` 与 cancel/replace 生命周期字段已类型化、M7 前向埋点仍在 `extra`。
- `CHANGELOG.md` 在 `Unreleased` 下加一行：A 客户端补 health/live、M12 诊断、流水字段、
  `failure`/生命周期字段（非破坏增量）。
- DoD：文档与代码一致；README 示例与现有 API 签名匹配（todo 可用 `rustdoc` 或
  `cargo test --doc` 验证；若 README 代码块不参与 doctest，至少人工编译一次）。

### T7 — 回归与边界

- 现有 M1/M2 用例全部保持通过；请求体序列化断言（`order_request_without_mock_keeps_the_030_wire_bytes`
  等）不得修改期望值。
- `cargo fmt` / `clippy -D warnings` / `doc` 全绿。
- 不新增依赖；`Cargo.lock` 不变。

## 2. 测试计划

- **测试命令**：`cargo test --locked --all-features`
- **格式**：`cargo fmt -p broker_client -- --check`
- **静态检查**：`cargo clippy --locked --all-targets --all-features -- -D warnings`
- **文档**：`cargo doc --no-deps --all-features`
- 新增用例至少覆盖：`health_live` 路径与字段、完整 M12 health JSON、事务真实形状、
  `failure` 与 cancel/replace 字段、统一 Health/OrderStatus 映射、`extra` 不重复键。
- 全部使用 wiremock/内存 JSON；**不连真实 server、不下单**。

## 3. 验收标准

- [x] `cargo test --locked --all-features` 全绿（含新增用例）。
- [x] `cargo fmt -p broker_client -- --check`、`cargo clippy --locked --all-targets --all-features -- -D warnings`、`cargo doc --no-deps --all-features` 全绿。
- [x] `AClient::health_live()` 命中 `/v1/health/live` 并解析全部字段。
- [x] `a::Health` / 统一 `Health` 可类型化读取 `reason`/`reasons`/`retryable`/`recommended_action`/`screen_locked`/`probe`/`last_refresh_error`/`market_feed`/诊断数值。
- [x] `Transaction` 能从 server 真实字段读取 `operation`/`date`/`time`/`name`/`quantity`/`price`。
- [x] `a::Order`/统一 `OrderStatus` 有类型化 `failure`；cancel/replace 生命周期字段类型化且统一视图无损。
- [x] 请求体序列化与 M2 基线逐字节一致（不新增/不删字段）。
- [x] README 有 mock base_url/token/account 示例；`docs/a-client-api.md` parity 表已更新。
- [x] 无越界文件（仅 §0.1 列出 7 个）；`Cargo.toml`/`Cargo.lock`/TW 未改。

## 4. 证据要求

```text
evidence_run(repo="broker_client", milestone="M3", command="cargo test --locked --all-features")
evidence_run(repo="broker_client", milestone="M3", command="cargo fmt -p broker_client -- --check")
evidence_run(repo="broker_client", milestone="M3", command="cargo clippy --locked --all-targets --all-features -- -D warnings")
evidence_run(repo="broker_client", milestone="M3", command="cargo doc --no-deps --all-features")
```

`milestone_accept` 只认最新一轮全绿证据；任一失败先修再重跑。

## 5. 兼容性与回滚

- **兼容性**：新增方法、新增 `Option`/`Vec` 字段、`serde(alias)` 均为反序列化/调用面增量；
  现有方法签名、请求体字节、trait 必需项不变。`Transaction` 旧字段保留（恒 `None`），
  读旧字段的代码不会编译失败。
- **回滚**：revert 本 M 提交即可；无运行时/live/部署影响。
- **风险**：`Health` 新增字段名若与 server 未来重命名冲突会落回 `extra`（不报错）；
  文档需注明以 `docs/api.md` 为准。

## 6. 提交与交付

- 实现完成后由 `todo@broker_client` `milestone_complete(M3)` → `plan` 验收 →
  `commit_request`，用户/main 批准后提交。**不 push、不打 tag、不部署。**
- 提交信息建议：`feat(M3): 补齐 A 客户端 health/live、M12 诊断、流水与订单失败分类（非破坏）`。
- 交付后由 main 决定是否 bump 版本/打 tag；本 M 不做。

## 验收记录

- 2026-12-11T07:41:18.885Z **通过** by plan — head f792a5fc (dirty)
  - 依据: cargo doc --no-deps --all-features (exit 0)
  - 说明: plan 复核：7 个影响文件内（另 M3 证据文件），scope_check PASS；lane 内实测 cargo test 189+16 全绿、fmt/clippy/doc 全绿；health_live/M12/Transaction/failure/生命周期/README mock 示例全部符合 TODO-M3 §3；请求体字节断言未改，Cargo.toml/Cargo.lock/TW 未动。 注意：最新证据之后工作区又发生了变化，建议重新跑 evidence_run。

