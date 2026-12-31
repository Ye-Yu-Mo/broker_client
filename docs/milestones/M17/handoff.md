# TDD Handoff — M17

> 机器生成：mpt-workflow。red 阶段固定测试文件 hash；green/verify 交接时校验。

- milestone: M17
- repo: broker_client
- red evidence: E1
- verify command: `LOCK=/Users/jasxu/Documents/trade_system/.workflow/runtime/tmp/build.lock; got=0; for i in $(seq 1 20); do if mkdir "$LOCK" 2>/dev/null; then got=1; break; fi; sleep 30; done; [ "$got" = 1 ] || { echo LOCK_TIMEOUT; exit 97; }; trap 'rmdir /Users/jasxu/Documents/trade_system/.workflow/runtime/tmp/build.lock 2>/dev/null' EXIT; df -h /System/Volumes/Data | tail -1; CARGO_TARGET_DIR=/Users/jasxu/Documents/trade_system/target cargo test --locked --test tw_readiness`
- created: 2026-12-31T08:46:07.687Z
- updated: 2026-12-31T08:46:07.687Z

## 验收项 → 测试

| 验收项 | test id | 测试文件 |
|---|---|---|
| `TwClient::list_subaccounts` 与 `subaccount_readiness(id)` 只读 typed 方法可用；默认客户端（live write gate 关闭）可调用；非法 id 零 HTTP；不动任何写入口/请求体 | M17-A1 | tests/tw_readiness.rs |
| readiness `live_gate` 三态 `closed`/`not_approved`/`open` 解析正确；unknown/缺失/类型不符/`false`（sim）一律 fail-closed `Blocked`（绝不 open/ready）；列表/详情顶层 `live_gate` 为独立 `bool` 类型 | M17-A2 | tests/tw_readiness.rs |
| `ready_for_real_orders` 只从 readiness 读、不读顶层；缺失/false → 未就绪；`true` → anomaly 信号且受 `config_mode_600` 约束；`config_mode_600=false`/缺失 → 未就绪 | M17-A3 | tests/tw_readiness.rs |
| `reasons` 四枚举 + 未知原样保留；`live_orders_blocked` 以 wire 为准（缺失 fail-closed true）；非 200/缺关键结构 → fail-closed（`Api`/`Decode`） | M17-A4 | tests/tw_readiness.rs |
| wiremock 覆盖 closed/not_approved/open/unknown/缺字段/非 200/sim(bool false)/顶层缺 ready_for_real_orders/ready_for_real_orders=true 告警/config_mode_600=false 就绪判定 + 请求体逐字节回归 | M17-A5 | tests/tw_readiness.rs |
| `cargo test --locked --test tw_readiness`、`cargo test --locked --all-features`、`cargo test --locked` 全绿；`cargo +1.89.0 clippy ... -D warnings` exit 0；`cargo fmt -p broker_client -- --check` exit 0 | M17-A6 | tests/tw_readiness.rs |
| `docs/tw-client-api.md` 已更新；版本仍 0.5.0，未改 CHANGELOG/Cargo.toml/Cargo.lock/他仓/服务端；`scope_check` PASS；未 tag/push/publish/部署 | M17-A7 | tests/tw_readiness.rs |
| 证据含用例名 + 真实 rc + 关键 diff 摘要，交 plan 汇总报 main@broker（item 110，转 risk-main） | M17-A8 | tests/tw_readiness.rs |

## 测试文件

| 路径 | sha256 |
|---|---|
| tests/tw_readiness.rs | 3177dbfa3a174ccec2a1af9cf011889f101a95f633f1e9a81cbd1ff6581e4926 |

## 未决问题

- (none)

## 已接受的变更

- (none)
