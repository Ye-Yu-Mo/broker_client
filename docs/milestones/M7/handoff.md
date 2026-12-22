# TDD Handoff — M7

> 机器生成：mpt-workflow。red 阶段固定测试文件 hash；green/verify 交接时校验。

- milestone: M7
- repo: broker_client
- red evidence: E1
- verify command: `cargo test --locked --all-features`
- created: 2026-12-22T13:12:20.927Z
- updated: 2026-12-22T13:17:03.169Z

## 验收项 → 测试

| 验收项 | test id | 测试文件 |
|---|---|---|
| `cargo test --locked --all-features` 全绿（含新增 route_key/幂等/错误映射用例） | M7-A1 | tests/ft_client.rs, tests/ft_route_key.rs |
| `cargo test --locked` 全绿 | M7-A2 | tests/ft_client.rs, tests/ft_route_key.rs |
| `cargo clippy --locked --all-targets --all-features -- -D warnings` exit 0 | M7-A3 | tests/ft_client.rs, tests/ft_route_key.rs |
| `cargo fmt --all -- --check` exit 0 | M7-A4 | tests/ft_client.rs, tests/ft_route_key.rs |
| `submit_order_routed`：空 route_key/只读写门零 HTTP；请求发 `?route_key=` 不发 `account`；既有 `submit_order` 请求字节不变 | M7-A5 | tests/ft_client.rs, tests/ft_route_key.rs |
| `replayed:true` 与 409/422/403 错误映射测试通过 | M7-A6 | tests/ft_client.rs, tests/ft_route_key.rs |
| `Cargo.toml`/`Cargo.lock` 版本 0.5.0（仅 broker_client）；`CHANGELOG` `[0.5.0] - 2026-12-22` 含 M8+M7；无新依赖 | M7-A7 | tests/ft_client.rs, tests/ft_route_key.rs |
| `cargo package --list` 不含 `.claude/`、`.mcp.json`、`.mpt-root`、`.mpt-lane.json`；`cargo publish --dry-run` 成功（未真发） | M7-A8 | tests/ft_client.rs, tests/ft_route_key.rs |
| 未改清单外文件（`scope_check` PASS）；未 tag/push/publish | M7-A9 | tests/ft_client.rs, tests/ft_route_key.rs |

## 测试文件

| 路径 | sha256 |
|---|---|
| tests/ft_client.rs | 2bbf2710f2436f8c2f159d6711160419ccb412df7bd1c24d7cd7f36f68f24a69 |
| tests/ft_route_key.rs | ac6f57270050181609822d55a3e1e673b8efb996feb2171a2fd36ff5a3c94840 |

## 未决问题

- (none)

## 已接受的变更

### 2026-12-22T13:17:03.168Z by plan@broker_client
- 原因: 按 Q-broker_client-M7-001 选项 A：plan 授权 todo 仅用 cargo fmt 对冻结 red 测试 tests/ft_route_key.rs 做纯 rustfmt 排版格式化（3 处换行，断言语义/测试名/辅助函数未变，tests/ft_client.rs 未改），无任何测试逻辑语义变更。
- 文件: tests/ft_route_key.rs

