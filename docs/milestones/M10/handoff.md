# TDD Handoff — M10

> 机器生成：mpt-workflow。red 阶段固定测试文件 hash；green/verify 交接时校验。

- milestone: M10
- repo: broker_client
- red evidence: E1
- verify command: `cargo test --locked --all-features`
- created: 2026-12-23T09:49:22.442Z
- updated: 2026-12-23T13:50:53.010Z

## 验收项 → 测试

| 验收项 | test id | 测试文件 |
|---|---|---|
| `a::Order` 可反序列化 `is_final: true/false` 与旧响应（缺省 `None`）；`extra` 不重复保留该键 | M10-A1 | tests/a_mock_readonly.rs, tests/m13_3_order_status.rs, tests/unified.rs |
| `Order::is_final()`/`is_terminal()`/`state()` 满足映射矩阵：live `Filled` 非终态、live `Confirmed` 终态、 | M10-A2 | tests/a_mock_readonly.rs, tests/m13_3_order_status.rs, tests/unified.rs |
| 统一 `OrderStatus` 含 `is_final: Option<bool>`；A 转换回填正确；TW/Ft 构建与 golden 不回归 | M10-A3 | tests/a_mock_readonly.rs, tests/m13_3_order_status.rs, tests/unified.rs |
| `cargo test --locked --all-features` 全绿（含新增 `tests/m13_3_order_status.rs`）；`cargo test --locked` 全绿 | M10-A4 | tests/a_mock_readonly.rs, tests/m13_3_order_status.rs, tests/unified.rs |
| `cargo clippy --locked --all-targets --all-features -- -D warnings` exit 0；`cargo fmt --all -- --check` exit 0 | M10-A5 | tests/a_mock_readonly.rs, tests/m13_3_order_status.rs, tests/unified.rs |
| 既有 `tests/a_mock_readonly.rs` 0.5.0 golden 语义不变（除新增字段类型/构造兼容） | M10-A6 | tests/a_mock_readonly.rs, tests/m13_3_order_status.rs, tests/unified.rs |
| 文档：`docs/m13-3-a-order-status-mapping.md` + `docs/a-client-api.md` 更新；`trading_protocol` 差异已标注、未新增依赖 | M10-A7 | tests/a_mock_readonly.rs, tests/m13_3_order_status.rs, tests/unified.rs |
| 未改清单外文件（`scope_check` PASS）；未改他仓/真钱门禁/live/版本号；未 tag/push/publish | M10-A8 | tests/a_mock_readonly.rs, tests/m13_3_order_status.rs, tests/unified.rs |

## 测试文件

| 路径 | sha256 |
|---|---|
| tests/a_mock_readonly.rs | 9ae64738cee823e02c7c1e178bb320c8708da76e8256b5c9b9fed30bc2061632 |
| tests/m13_3_order_status.rs | a00789075fc019193f16daef51432f6a7e0df899a70e4d1be00c7fa639b6d5ce |
| tests/unified.rs | 3565d814d4a536b6ecb3d4c04b44386aca31d02c7a6c7c4afba15491990eb1ed |

## 未决问题

- (none)

## 已接受的变更

### 2026-12-23T13:50:53.009Z by plan@broker_client
- 原因: Q-broker_client-M10-001 + Q-broker_client-M10-002（plan 授权，均在 main/问题板留痕）：red 测试 tests/m13_3_order_status.rs 仅做两类无断言语义变更——(1) 492-506 行 cases 首元素由裸字符串改为 Some("...") 修正 Rust 类型（Option<&str>，507 行 (None, None, None, false) 不变）；(2) cargo fmt 纯排版 3 处（143/386/771 行）。新 sha256 = a00789075fc019193f16daef51432f6a7e0df899a70e4d1be00c7fa639b6d5ce；tests/a_mock_readonly.rs 与 tests/unified.rs 未变。plan 接受该 drift 并在此重锁 handoff。
- 文件: tests/m13_3_order_status.rs

