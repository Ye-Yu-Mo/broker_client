# TODO-M1: broker_client 适配 A / TW server 最新一轮更新

> **SUPERSEDED（历史归档，2026-12-31 M20 标注）**：本里程碑已验收/已提交；本文件仅作历史记录（内容不删改），现行里程碑进展见 [PLAN.md](PLAN.md) 与 [docs/index.md](docs/index.md)。

> 受验 SHA：f6cfd8cb387fc7f54f824960659496f2aeecc068

> 状态：已验收
> 对应 PLAN：`PLAN.md` §6 M1　程序阶段：P1　事实基准：2026-12-08
> 决策引用：`Q-broker_client-001`（main 选 A）；main `msg-20261208-890085-f383`
> 执行者：`todo@broker_client`　验收：`plan@broker_client` / main
> 契约：`broker-http-v1` @ `stock_broker_a_server@v0.4.1`（A 现为 0.4.2，**未打 tag**；pin/tag 由 main/user 决定）
> 说明：2026-09 那轮已交付（0.4.1），原文归档在 `docs/archive/m1-delivered-2026-09-mock-adaptation.md`；本文件是**新一轮**。

## 0. 边界

**做什么**：只补 A server 0.4.2「多模拟账户归因」剩余的三处客户端缺口，并补测试/文档。

**不做什么**：
- 不做全量 parity 审计；不改行情/策略；不动 live；不部署。
- **不 bump 版本、不 `git tag`、不改 root `program.yaml` 的 `broker-http-v1` pin**——这些是 main/user 的发布决策。
- TW server 0.1.10 只做回归核对，**不引入新 schema**；TW 文档不改。

**禁止改动**：版本号与依赖（Cargo 清单与锁不动）；工作流配置；伞仓任何文件。

### 0.1 影响文件

- **影响文件**：
  - `src/client/a/types.rs`
  - `src/client/a/mod.rs`
  - `src/client/broker.rs`
  - `src/client/tw.rs`
  - `src/types.rs`
  - `tests/unified.rs`
  - `docs/a-client-api.md`
  - `CHANGELOG.md`

## 1. 任务

### T1：A 股 `Order` 增加类型化 `account`

- **改什么**：A 股 `Order` 结构（`src/client/a/types.rs`）增加 `#[serde(default)] pub account: Option<String>`（对应 server `OrderRecord.account`）。字段加在 `mock` 附近并写注释「这笔 mock 单落在哪个模拟账户；实盘/缺省为 `None`」。
- **为什么**：A server 0.4.2 的 `OrderRecord` 新增 `account`；当前客户端靠 `#[serde(flatten)] extra` 兜底，调用方拿不到类型化字段。
- **测试**：`Order` 反序列化含 `"account":"factor_maker"` → `Some("factor_maker")`；缺省字段 → `None`。
- **DoD**：`account` 不再只存在于 `extra`；`extra` 中不再重复出现 `account`（反序列化后 `order.extra.get("account")` 为 `None`）。

### T2：A `Order` → 统一 `OrderStatus.account`

- **改什么**：`From<Order>` 转换（`src/client/a/mod.rs`）里把 `account: order.account` 填上（当前走 `..Default::default()`，恒为 `None`）。
- **为什么**：统一 `OrderStatus` 已有 `account: Option<String>` 字段；不填就丢失归因。
- **测试**：mock 查单返回 `account` 时，`Box<dyn BrokerClient>::get_order` 得到的 `OrderStatus.account` 有值。
- **DoD**：统一视图能读到账户名。

### T3：统一 `init_mock_account` 的 A 实现尊重 `request.account`

- **改什么**：`src/client/a/mod.rs` 的 `BrokerClient::init_mock_account`（A 实现）把
  `account: String::new()` 改为 `account: request.account.clone().unwrap_or_default()`。
- **为什么**：A server `InitMockAccountRequest` 早已支持 `account`（空=默认账户，`[A-Za-z0-9_-]{1,32}`），
  但统一实现硬编码空串，导致统一抽象无法初始化**命名** A 模拟账户。
- **附带**：修正 `src/types.rs` 中 `MockAccountInitRequest.account` 的过时注释
  「required by TW and ignored by A-share」→ 写清：TW 要求 `MOCK-` 前缀；A 用服务端字符集
  `[A-Za-z0-9_-]{1,32}`，空 = 默认账户；`None` 时请求体与旧版一致。
- **测试**：`request.account = Some("MOCK-TEST")` 时 A 的 init 请求体包含 `"account":"MOCK-TEST"`；
  `account = None` 时请求体**不含** `account` 字段（逐字节兼容）。
- **DoD**：`tests/unified.rs` 的 A mock init 断言同步更新（原来断言无 `account`）。

### T4：`BrokerClient` trait 增加“按账户名读模拟账户”

- **改什么**：
  - `BrokerClient` trait（`src/client/broker.rs`）增加默认方法
    `async fn mock_account_for(&self, account: &str) -> Result<MockAccount>`，默认返回
    `Err(Error::InvalidRequest("named mock account is not supported"))`（保持第三方实现源码兼容）。
  - `src/client/a/mod.rs`：A 实现委托 `AClient::mock_account_for(account)` 再 `.into()`。
  - `src/client/tw.rs`：TW 实现委托 `TwClient::mock_account(account)` 再 `tw_mock_account_to_unified`。
- **为什么**：A 已有 `mock_account_for`、TW 已有 `mock_account(account)`，但统一 trait 只能读“默认/已选中”账户，
  与「多账户」能力不对齐。
- **测试**：
  - 默认实现：`ThirdPartyClient` 调 `mock_account_for` 返回 `InvalidRequest`（补进 `broker.rs` 现有默认错误测试）。
  - A：trait `mock_account_for("MOCK-TEST")` 命中 `GET /v1/mock/account?account=MOCK-TEST`。
  - TW：trait `mock_account_for("MOCK-TEST")` 命中 `GET /api/v1/mock/accounts/MOCK%2DTEST`。
- **DoD**：`Box<dyn BrokerClient>` 用同一份代码可按名读 A / TW 模拟账户。

### T5：文档与变更记录

- **改什么**：
  - `docs/a-client-api.md`：补 `Order.account`；补 `AClient::mock_account_for(account)` 与按名查询路由（query 参数）；补行为说明：**mock 成交价取委托价**、**下单执行脱离 HTTP 请求**
    （请求超时/断开不再取消撮合）、**启动对账把残留的非终态 mock 单判为 Failed**、**单边盘口（涨停/跌停/停牌）可交易**。
  - `CHANGELOG.md`：新增 `## [Unreleased]` 段，按 Added/Changed 记录；**不动版本号**，Cargo 清单不改。
- **DoD**：文档与实现一致；`CHANGELOG` 的 breaking/source-compat 说明到位（`a::Order` 加字段、`extra` 不再含 `account`）。

## 2. 测试计划

- **单元测试**（`src/client/a/types.rs`、`src/client/broker.rs`）：
  - `a::Order` 含/不含 `account` 的反序列化。
  - `BrokerClient::mock_account_for` 默认实现返回 `InvalidRequest`。
- **集成测试**（`tests/unified.rs`，wiremock）：
  - A：`init_mock_account` 携带 `account`；不携带时请求体无该字段。
  - A：trait `mock_account_for` 的 path + query 正确。
  - A：mock 下单/查单返回 `account` → 统一 `OrderStatus.account` 有值（多账户归因）。
  - TW：trait `mock_account_for("MOCK-TEST")` 的编码路径正确。
  - 既有 A/TW mock 全流程仍绿（按 T3 更新 A init 的 body 断言）。
- **回归**：`cargo test --locked --all-features` 全绿；`fmt` / `clippy -D warnings` / `doc` 全绿。

## 3. 验收标准

- [x] `a::Order` 反序列化出类型化 `account`，且不再落在 `extra`。
- [x] 统一 `OrderStatus.account` 能读到 mock 单所属账户。
- [x] 统一 `BrokerClient::init_mock_account` 的 A 实现会发送 `request.account`；`None` 时请求体不含 `account`（逐字节兼容）。
- [x] `BrokerClient::mock_account_for` 对 A、TW 均可用；第三方实现继承默认错误。
- [x] TW 0.1.10 无 wire 变更（无新 schema）；A/TW 既有测试零回归。
- [x] `cargo test --locked --all-features`、`cargo fmt -p broker_client -- --check`、`cargo clippy --locked --all-targets --all-features -- -D warnings`、`cargo doc --no-deps --all-features` 全绿。（fmt 用 `-p broker_client`：伞仓根是 7 成员跨仓 workspace，`--all` 会校验 `ex_monitor` 等仓的预存 rustfmt 漂移，非本 M 范围。）
- [x] `docs/a-client-api.md` 与 `CHANGELOG.md` 同步；版本/依赖清单与契约配置未改；无越界文件。

## 4. 证据要求

```text
evidence_run(repo="broker_client", milestone="M1", command="cargo test --locked --all-features")
evidence_run(repo="broker_client", milestone="M1", command="cargo fmt -p broker_client -- --check")
evidence_run(repo="broker_client", milestone="M1", command="cargo clippy --locked --all-targets --all-features -- -D warnings")
evidence_run(repo="broker_client", milestone="M1", command="cargo doc --no-deps --all-features")
```

## 5. 兼容性与回滚

- **向后兼容**：
  - trait 新方法带默认实现 → 第三方 `impl BrokerClient` 不需要改。
  - `a::Order` 加 `account: Option<String>`：`Order` 是**响应类型**（仅 `Deserialize`），加字段只影响外部用结构体字面量构造它的极少数代码；在 `CHANGELOG` 记为 source-compat 变更。
  - `extra` 不再包含 `account`：若有调用方读 `extra["account"]`，应改用 `order.account`；`CHANGELOG` 注明。
  - `account` 为 `None` 时请求体与 0.4.1 逐字节一致（`skip_serializing_if`）。
- **回滚**：全部为增量字段/默认方法/文档；回滚 = revert 本 M 的提交，无运行时、无 live 影响。
- **发布边界**：本 M **不打 tag、不改版本、不改 program.yaml 契约 pin**；发布由 main/user 决定。

## 6. 提交与交付

- `scope_check(repo="broker_client", milestone="M1")` 必须 PASS（8 个影响文件内）。
- 实现完成 → `evidence_run` 记录 → `milestone_complete` → `plan` 验收 → `commit_request` 经用户批准后 `commit`；**不 push**。
- ETA：约 **0.5 人日**（实现 4 个文件 + 测试 + 文档），不含评审等待。

## 验收记录

- 2026-12-08T09:42:33.435Z **通过** by plan — head f6cfd8cb (dirty)
  - 依据: cargo doc --no-deps --all-features (exit 0)
  - 说明: 验收通过。已逐条核对：T1 `a::Order.account` 类型化 + 单测断言 `extra["account"]` 消失；T2 `From<Order>` 回填统一 `OrderStatus.account`；T3 A 统一 `init_mock_account` 尊重 `request.account` 且 `None` 时逐字节兼容；T4 `BrokerClient::mock_account_for` 默认方法 + A/TW 委托 + 第三方默认错误测试；T5 docs/CHANGELOG 准确，版本仍 0.4.1，Cargo.toml/Cargo.lock 未改。证据 E1–E4 exit=0（171 unit + 8 integration）。scope_check(todo)=PASS，恰好 8 文件。fmt 偏差已接受：原 TODO 写 `--all` 是错的（伞仓根跨仓 workspace 会带上 ex_monitor 预存漂移），已把验收改为 `cargo fmt -p broker_client -- --check` 并说明理由。TW 0.1.10 无 wire 变更。未 push/部署/动 live/改 program.yaml。下一步交 todo 发起 commit_request。 注意：最新证据之后工作区又发生了变化，建议重新跑 evidence_run。

