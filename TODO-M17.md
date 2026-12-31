---
sha: 16b5835b279aa3aa8ff123e94725b2986a4dd29f
tdd: true
status: accepted
---

# TODO-M17: TwClient 只读 live gate / readiness typed（TW 01-08 live 前置；T4；additive）

> **SUPERSEDED（历史归档，2026-12-31 M20 标注）**：本里程碑已验收/已提交（merge `38ee702`）；本文件仅作历史记录（内容不删改），现行里程碑进展见 [PLAN.md](PLAN.md) 与 [docs/index.md](docs/index.md)。

> 对应 PLAN：`PLAN.md` §5/§6 M17　状态：**todo_ready（待实现；TDD：test red → todo green → test verify → plan accept）**
> 程序阶段：P1　事实基线：2026-12-31 canonical `ebdaae6b`（`release/v0.4.1`；M1–M14 已交付；crate 0.5.0；不 push/不部署）
> 决策依据：main@broker 2026-12-31 批准本批 T4（items #8）＋ **110 定稿口径**（main@broker → plan@broker_client，ft-main 核对真源 +
> risk-main 确认）：真源为 `stock_broker_tw_server` canonical（M8）`src/stock_broker_tw/api/http.py:1054-1079`、
> `src/stock_broker_tw/subaccounts.py:581-624`、`docs/api.md` §12.2；tw_server 归 tw-main，**只读，不得改其文件**。
> 背景：TW 01-08 live 前置；`TwClient` 目前无 subaccounts/readiness/live_gate typed 只读面。ft_slicing M94 当前用
> `TwClient::with_live_writes`/`with_live_approval` 本地门禁（`src/broker/tw_live.rs:462-489`），不读 tw_server readiness（只读确认）。
> 执行者：`todo@broker_client`（TDD red 由 `test@broker_client/M17` 先写）
> 验收：`plan@broker_client`
> 边界：仅本地 wiremock/fixture 单测与文档；**不网络/不连真实服务或券商/不打印凭证/不真钱/不部署/不 push/tag/publish**；
> 不改 tw_server/他仓/服务端；不改既有字段/枚举语义与请求体；不改版本/CHANGELOG/Cargo.toml/Cargo.lock/依赖/features；
> 不改 `src/error.rs`/`src/http.rs`/`src/client/a/**`/`src/client/ft/**`（若确需改动先 ask plan，超出影响文件）。

## 0. 契约事实（2026-12-31 只读核对；实现以本节为准）

### 0.1 端点（`stock_broker_tw_server` M8；Bearer token，401 无 token）

- `GET /api/v1/subaccounts` → `{code:0,message:"ok",data:{subaccounts:[...]}}`
- `GET /api/v1/subaccounts/{id}/readiness` → `{code:0,message:"ok",data:{subaccount_id, readiness:{...}, live_gate:<同 readiness.live_gate>, live_orders_blocked:bool}}`
- 未知 id → 404 `SUBACCOUNT_NOT_FOUND`（`Error::Api` 保留 code+status）；非 200/非 JSON 按既有 `TwClient` 错误映射。
- 只读 GET：**不**受 `TwClient` live write gate（`with_live_writes`）或 `mock_only` 限制；不发任何写请求。

### 0.2 列表项 / `readiness` 形状

- 列表项字段：`id`、`group_id`、`role`（`sim`/`live`）、`kind`（`paper`/`live`）、`market`、`symbols[]`、`route_keys[]`、
  `physical_account_masked`（脱敏，仅掩码）、`physical_env`、`ledger`、**`live_gate: bool`**（列表/详情顶层为
  `bool(subaccount.live_gate)`，**单独 bool 类型，不与三态枚举混用**）、`live_orders_blocked: bool`、`enabled: bool`、
  `allocation_twd: f64`、`readiness`（嵌套对象）。
- `readiness` 对象：`configured: bool`、`mapping_unique: bool`、`config_mode_600: bool`、`physical_env_matches_service: bool`、
  `live_gate`（见 §0.3）、`ready_for_real_orders: bool`（当前预期恒 `false`；**只在 readiness 内，顶层无此字段，typed 不从顶层读**）、
  `reasons: [string]`。
- `reasons` 固定枚举（按此顺序）：`CONFIG_MODE_NOT_600`、`LIVE_GATE_CLOSED`、`LIVE_GATE_NOT_APPROVED`、
  `PHYSICAL_ENV_MISMATCH_SERVICE`；**未知 reason 原样保留**（不解析失败）。

### 0.3 `readiness.live_gate` / readiness 端点顶层 `live_gate` 三态（+ sim bool）

| 子账户 | wire `live_gate` | 含义 | reasons 相关 |
|---|---|---|---|
| live | `"closed"` | 配置 `live_gate=false` | 含 `LIVE_GATE_CLOSED` |
| live | `"not_approved"` | 配置 `live_gate=true` 但 approval_id 为空 | 含 `LIVE_GATE_NOT_APPROVED` |
| live | `"open"` | `live_gate=true` 且 approval_id 非空 | — |
| sim | `false`（JSON bool） | 模拟子账户（**按不可用/fail-closed 处理，不当作枚举值**） | — |
| 任意 | 未知字符串 / 其它类型 / 缺失 | **fail-closed → Blocked**（不得解析为 open/ready） | — |

### 0.4 `live_orders_blocked` / `ready_for_real_orders` / `config_mode_600`

- `live_orders_blocked`：wire bool。live = `not(live_gate && approval_id 非空)`（`open` → `false`；`closed`/`not_approved` → `true`）；
  sim = `false`。**typed 不做二次推导，以 wire 为准**（负例校验 live 子账户规则一致）；字段缺失 → fail-closed 视为 blocked（`true`）。
- `ready_for_real_orders`：只在 `readiness` 内；当前预期恒 `false`；wire `true` → **异常告警信号**
  （typed 提供 `ready_for_real_orders_anomaly()`；告警动作在调用方）；缺失 → fail-closed 未就绪。
- `config_mode_600`：就绪条件；`false`/缺失 → 视为**未就绪**（且为告警信号；`reasons` 应含 `CONFIG_MODE_NOT_600`）。
- **未知 `live_gate` / 缺字段 / 解析失败 / 非 200 → fail-closed 不可用**（不得 open/ready；响应关键结构缺失 → `Error::Decode`）。

### 0.5 `route_key` / `subaccount_id` 请求字段确认（只读）

- tw_server §12.3 的 `POST /api/v1/orders/stock` 支持 optional `route_key` / `subaccount_id` additive；
- ft_slicing `TwLiveExecutor`（M94，`src/broker/tw_live.rs:808-818`）当前只传 `account`，不传 `route_key`/`subaccount_id`；
  ft-main 定稿只要求 readiness typed 只读面；
- **本 M 不新增 `route_key`/`subaccount_id` 请求字段**（保持 `TwOrderBody`/`OrderRequest` 逐字节不变；如后续 live 需要，
  另开 additive `Option` + `skip_serializing_if` 里程碑并加请求体逐字节一致回归测试）。本 M 在新测试里加一条 `POST /api/v1/orders/stock`
  请求体逐字节回归护栏。

## 0.6 影响文件

- **影响文件**:
  - `src/client/tw/types.rs`
  - `src/client/tw.rs`
  - `src/lib.rs`
  - `tests/tw_readiness.rs`
  - `docs/tw-client-api.md`
- **测试命令**：`cargo test --locked --test tw_readiness`
- **回归命令**：`cargo test --locked --all-features && cargo test --locked && cargo +1.89.0 clippy --locked --all-targets --all-features -- -D warnings && cargo fmt -p broker_client -- --check`
  > 注：clippy 用 `+1.89.0`（仓库历史验收工具链）；默认工具链 1.101.0 在预存 `src/client/ft/mod.rs:508` 有
  > `clippy::manual_range_patterns`（非本 M 引入；T1 已记入 `docs/release-0.5.0.md` §3）。不得为此改 `src/client/ft/**`。

## 1. 任务（TDD：test red → todo green → test verify）

- [ ] **T1 — typed 模型（`src/client/tw/types.rs`；全部 additive、未知字段保留 `extra`、`Option` + `skip_serializing_if`）**：
  - `TwLiveGateState { Closed, NotApproved, Open, Blocked }`：`parse(&serde_json::Value) -> Self`（`"closed"`→Closed、
    `"not_approved"`→NotApproved、`"open"`→Open；其它字符串/`false`/`null`/数字/缺失 → `Blocked`；**不得把 sim bool 当枚举值**）；
    `as_str()`（`closed`/`not_approved`/`open`/`blocked`）、`is_open()`。
  - `TwReadinessReason { ConfigModeNot600, LiveGateClosed, LiveGateNotApproved, PhysicalEnvMismatchService }` +
    `parse(&str) -> Option<Self>` + `as_str()`（未知 → `None`）。
  - `TwReadiness`：`configured/mapping_unique/config_mode_600/physical_env_matches_service: Option<bool>`、
    `live_gate: TwLiveGateState`（自定义 `deserialize_with` 调用 `TwLiveGateState::parse`；缺失/未知 → `Blocked`）、
    `ready_for_real_orders: Option<bool>`（**只从 readiness 读**）、`reasons: Vec<String>`（原样保留，含未知）、`extra: Value`；
    方法：`config_mode_600_ok() -> bool`（`Some(true)`）、`ready_for_real_orders() -> bool`（`ready_for_real_orders==Some(true) && config_mode_600==Some(true)`，缺失/非 600 → false）、
    `ready_for_real_orders_anomaly() -> bool`（raw `Some(true)` 即告警信号）、`live_gate_state() -> &TwLiveGateState`。
  - `TwSubaccountReadiness`（`/readiness` data）：`subaccount_id: String`（缺失 → `Decode`）、`readiness: TwReadiness`（缺失 → `Decode`）、
    `live_gate: TwLiveGateState`（顶层，同 readiness 值；缺失/未知 → `Blocked`）、`live_orders_blocked: Option<bool>`、`extra: Value`；
    方法：`live_orders_blocked_or_blocked() -> bool`（缺失 → `true` fail-closed）、`ready_for_real_orders()`/`ready_for_real_orders_anomaly()`
    委托 readiness。
  - `TwSubaccountList`（`/subaccounts` data）：`subaccounts: Vec<TwSubaccount>`、`extra: Value`。
  - `TwSubaccount`（列表项）：`id/group_id/role/kind/market/physical_account_masked/physical_env/ledger: String`、
    `symbols: Vec<String>`、`route_keys: Vec<String>`、`live_gate: bool`（**bool，独立类型**）、`live_orders_blocked: Option<bool>`、
    `enabled: bool`、`allocation_twd: f64`、`readiness: TwReadiness`、`extra: Value`；方法 `is_live_orders_blocked() -> bool`
    （缺失 → true fail-closed）。
- [ ] **T2 — `TwClient` 只读方法（`src/client/tw.rs`）**：
  - `list_subaccounts(&self) -> Result<TwSubaccountList>`：`GET /api/v1/subaccounts`（无 query，走既有 `tw_get` 信封）；
  - `subaccount_readiness(&self, subaccount_id: &str) -> Result<TwSubaccountReadiness>`：校验 id（trim 后非空、非 `.`/`..`、
    不含 `/`、仅 ASCII `[A-Za-z0-9_-]`，否则 `Error::InvalidRequest` **零 HTTP**）；`GET /api/v1/subaccounts/{encoded}/readiness`
    （hyphen 保留字面，复用既有 `encode_order_path_segment`）；只读 GET，不受 live write gate 限制、无任何写请求。
  - `src/lib.rs` `#[cfg(feature = "client-tw")]` 重导出 `TwLiveGateState`、`TwReadinessReason`、`TwReadiness`、
    `TwSubaccountReadiness`、`TwSubaccountList`、`TwSubaccount`。
- [ ] **T3 — 测试 `tests/tw_readiness.rs`**（`#![cfg(feature = "client-tw")]`，自动发现，**不改 Cargo.toml**，wiremock 离线）：
  - `list_subaccounts`：信封解析（sim+live 两项；搬字段；顶层 `live_gate` 为 bool；嵌套 `readiness.live_gate` 三态/`false`→Blocked；
    `live_orders_blocked`；`physical_account_masked` 仅掩码；未知键保留 `extra`）；Bearer 头；401 → 错误；信封 `code!=0` → `Error::Api`；
  - `subaccount_readiness` 三态 + 负例：`closed` / `not_approved` / `open`（含 `live_orders_blocked` true/false 与 `reasons[]` 已知枚举 +
    未知 reason `FUTURE_REASON` 原样保留）；`open` + `config_mode_600=false` → 未就绪且告警信号；`reasons` 缺 `CONFIG_MODE_NOT_600`
    不改变 typed 判定；
  - fail-closed 负例：未知字符串 `live_gate:"weird"` → `Blocked`；`live_gate` 缺失/`null`/数字/`true` → `Blocked`；
    sim 子账户 `live_gate:false`（bool）→ `Blocked`（非 open/ready）；顶层缺 `ready_for_real_orders` → 正常且 ready=false；
    readiness `ready_for_real_orders: true` → `ready_for_real_orders_anomaly()==true`（config 600 时 `ready_for_real_orders()==true`，
    config 非 600 时 false）；**顶层** `ready_for_real_orders: true`（readiness 内缺/为 false）→ **不被读取**（ready=false、anomaly=false，
    顶层键留 `extra`）；缺失 `readiness` 块 / 缺失 `subaccount_id` → `Error::Decode`；缺失 `live_orders_blocked` → fail-closed blocked；
  - 错误/边界：404 `SUBACCOUNT_NOT_FOUND` → `Error::Api` 保留 code+status；401/500 → 错误；非法 id（空、空白、`.`、`..`、`a/b`）→
    `Error::InvalidRequest` 零 HTTP；默认客户端（live write gate 关闭）可调用只读方法（GET 成功、无写请求）；
  - 请求体不变回归：`TwClient::submit_stock_order`（`mock=true` 或开 gate）请求体**逐字节**与当前一致（无 `route_key`/`subaccount_id`）；
  - 既有 `tests/live_readiness.rs`、`unified.rs` 等不改且全绿。
- [ ] **T4 — 文档 `docs/tw-client-api.md`**：新增只读子账户 readiness 章节（三端点/字段/三态枚举 + sim bool/`Blocked` fail-closed 规则、
  `reasons` 枚举与未知保留、`live_orders_blocked`/`ready_for_real_orders`/`config_mode_600` 语义与告警信号、未知 live_gate/缺字段/非 200
  处置、只读不受 live gate 限制、与 tw_server M8 §12.2 对齐表、`route_key`/`subaccount_id` 本 M 不加的说明）；不改 CHANGELOG/版本。

**不做什么**：
- 不改 `stock_broker_tw_server` / `ft_slicing` / 他仓；不改 `src/client/a/**`、`src/client/ft/**`、`src/error.rs`、`src/http.rs`、
  `src/types.rs`（不改 `OrderRequest`/`TwOrderBody` 字段，不加 `route_key`/`subaccount_id`）；不改既有测试/golden/请求字节；
  不改 `Cargo.toml`/`Cargo.lock`/版本/CHANGELOG/依赖/features；不网络/不真钱/不部署/不 push/tag/publish。

## 验收标准

- [x] `TwClient::list_subaccounts` 与 `subaccount_readiness(id)` 只读 typed 方法可用；默认客户端（live write gate 关闭）可调用；非法 id 零 HTTP；不动任何写入口/请求体
- [x] readiness `live_gate` 三态 `closed`/`not_approved`/`open` 解析正确；unknown/缺失/类型不符/`false`（sim）一律 fail-closed `Blocked`（绝不 open/ready）；列表/详情顶层 `live_gate` 为独立 `bool` 类型
- [x] `ready_for_real_orders` 只从 readiness 读、不读顶层；缺失/false → 未就绪；`true` → anomaly 信号且受 `config_mode_600` 约束；`config_mode_600=false`/缺失 → 未就绪
- [x] `reasons` 四枚举 + 未知原样保留；`live_orders_blocked` 以 wire 为准（缺失 fail-closed true）；非 200/缺关键结构 → fail-closed（`Api`/`Decode`）
- [x] wiremock 覆盖 closed/not_approved/open/unknown/缺字段/非 200/sim(bool false)/顶层缺 ready_for_real_orders/ready_for_real_orders=true 告警/config_mode_600=false 就绪判定 + 请求体逐字节回归
- [x] `cargo test --locked --test tw_readiness`、`cargo test --locked --all-features`、`cargo test --locked` 全绿；`cargo +1.89.0 clippy ... -D warnings` exit 0；`cargo fmt -p broker_client -- --check` exit 0
- [x] `docs/tw-client-api.md` 已更新；版本仍 0.5.0，未改 CHANGELOG/Cargo.toml/Cargo.lock/他仓/服务端；`scope_check` PASS；未 tag/push/publish/部署
- [x] 证据含用例名 + 真实 rc + 关键 diff 摘要，交 plan 汇总报 main@broker（item 110，转 risk-main）

## 4. 证据命令（`evidence_run(M17)`）

```bash
cargo test --locked --test tw_readiness
cargo test --locked --all-features
cargo test --locked
cargo +1.89.0 clippy --locked --all-targets --all-features -- -D warnings
cargo fmt -p broker_client -- --check
git diff --stat HEAD
```

## 5. 兼容性与回滚

- 兼容：全部 additive（新类型/新只读方法/新测试/文档）；既有 `OrderRequest`/`TwOrderBody`/写入口/请求字节/golden 不变；
  readiness 枚举未知值 fail-closed（不 panic、不误解码为 open）。
- 回滚：revert M17 提交；不改服务端/配置/数据；无部署。

## 6. 交付

- 流程：plan 写 PLAN/TODO → `commit_request` → main@broker 批准 → commit（plan docs）→ `test` red lane（冻结测试 hash）→
  `todo` green（`red_reviewed=true`）→ `test` verify → plan `milestone_accept` → `commit_request` → main@broker 批准 → commit（不 push）→ main 合并。
- 证据（用例名 + 真实 rc + 关键 diff）留 item 110 并发 risk-main（经 main@broker）。

## 验收记录

- 2026-12-31T08:56:16.945Z **通过** by plan — head 16b5835b (dirty)
  - 依据: LOCK=/Users/jasxu/Documents/trade_system/.workflow/runtime/tmp/build.lock; got=0; for i in $(seq 1 20); do if mkdir "$LOCK" 2>/dev/null; then got=1; break; fi; sleep 30; done; [ "$got" = 1 ] || { echo LOCK_TIMEOUT; exit 97; }; trap 'rmdir /Users/jasxu/Documents/trade_system/.workflow/runtime/tmp/build.lock 2>/dev/null' EXIT; df -h /System/Volumes/Data | tail -1; out=$(mktemp); CARGO_TARGET_DIR=/Users/jasxu/Documents/trade_system/target cargo test --locked >"$out" 2>&1; rc=$?; grep -E '^(     Running|   Doc-tests|test result:)' "$out"; echo "TOTAL_PASSED=$(grep -oE '[0-9]+ passed' "$out" | awk '{s+=$1} END {print s}')"; echo "TOTAL_FAILED=$(grep -oE '[0-9]+ failed' "$out" | awk '{s+=$1} END {print s}')"; rm -f "$out"; exit $rc (exit 0)
  - 说明: plan accept M17（T4）：red 冻结 hash 3177dbfa3a174ccec2a1af9cf011889f101a95f633f1e9a81cbd1ff6581e4926 未变；verify E9–E16 全 rc=0（tw_readiness 26/26、--all-features 471 passed、默认 384 passed、clippy +1.89.0 -D warnings、fmt --check）；diff 仅 5 影响文件（Cargo.toml/Cargo.lock/CHANGELOG/既有测试未改；version 0.5.0）；scope_check(todo) PASS。Linus 视角：品味 🟢（fail-closed 由类型默认值 Blocked + Option→unwrap_or(true) 自然表达，无散落特判）；Never break userspace：只读 GET 不受 live write gate 限制、OrderRequest/TwOrderBody 逐字节不变且有回归护栏；无致命问题。改进方向（非阻塞）：新增只读类型 Option 字段可补 skip_serializing_if 与 TODO 句式对齐（不影响 wire）；test 回执 22 个测试函数实际为 26。

