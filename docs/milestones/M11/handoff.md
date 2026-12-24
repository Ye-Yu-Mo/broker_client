# TDD Handoff — M11

> 机器生成：mpt-workflow。red 阶段固定测试文件 hash；green/verify 交接时校验。

- milestone: M11
- repo: broker_client
- red evidence: E1
- verify command: `cargo test --locked --no-default-features --features client-ft`
- created: 2026-12-24T01:45:30.556Z
- updated: 2026-12-24T02:23:56.671Z

## 验收项 → 测试

| 验收项 | test id | 测试文件 |
|---|---|---|
| `FtOrderState::parse` 与 `is_final`/`is_partially_filled` 矩阵正确；未知/`UNSPECIFIED`/空不判终态（fail-closed） | M11-A1 | tests/ft_lifecycle.rs |
| `OrderUpdate`/`QueryOrderResponse` helper 对缺失/负值/回退/`filled>ordered` 返回 `None` 或 `false`，不伪造余量/增量 | M11-A2 | tests/ft_lifecycle.rs |
| `allow_writes=false` 下 `replace_order`/`replace_order_routed`/`cancel_order_routed` 返回 `Error::InvalidRequest` 且零 HTTP | M11-A3 | tests/ft_lifecycle.rs |
| 请求校验负例零 HTTP；正例 wiremock 校验 method/path/query/body；`replayed:true`/`accepted:false` 解析正确 | M11-A4 | tests/ft_lifecycle.rs |
| 409 `idempotency_conflict`/403 `write_not_approved`/422 `route_error` 映射正确；5xx 不自动重试；无自动降级/换键 | M11-A5 | tests/ft_lifecycle.rs |
| S1-C fixture 覆盖部分成交增量/撤改同步（`-r<n>`）/幂等回放/未知状态 fail-closed | M11-A6 | tests/ft_lifecycle.rs |
| `cargo test --locked --no-default-features --features client-ft`、`cargo test --locked --all-features`、`cargo test --locked` 全绿 | M11-A7 | tests/ft_lifecycle.rs |
| `cargo clippy --locked --all-targets --all-features -- -D warnings` exit 0；`cargo fmt --all -- --check` exit 0 | M11-A8 | tests/ft_lifecycle.rs |
| 既有 ft/unified golden 不变；`Cargo.toml` 仅新增 `[[test]] ft_lifecycle`（无依赖/features/版本改动） | M11-A9 | tests/ft_lifecycle.rs |
| 文档 `docs/ft-client-contract.md` + `docs/ft-client-api.md` 更新；未改清单外文件（`scope_check` PASS）；未改他仓/live/PAUSE/ARM；未 tag/push/publish/部署 | M11-A10 | tests/ft_lifecycle.rs |

## 测试文件

| 路径 | sha256 |
|---|---|
| tests/ft_lifecycle.rs | 626d3ecdde208a9651c96ca18abc2a7b7714b6666d0f066ebc014dfbfafdfa3e |

## 未决问题

- (none)

## 已接受的变更

### 2026-12-24T02:23:56.670Z by plan@broker_client
- 原因: Q-broker_client-M11-001 = A（plan 裁决并授权，已在问题板 close）：保持 strict encode_path_segment（-→%2D、/→%2F）与 replace path 使用原单 client_order_id；仅修正 tests/ft_lifecycle.rs 的路径字面量（L802/L832、L1549/L1622、L1811/L1895、L1919、L2000/L2046、L2062/L2103、L2145，共 12 处字面量）为 %2D/原单形式，未改测试名/断言结构/响应体/调用参数/语义；新 sha256=626d3ecdde208a9651c96ca18abc2a7b7714b6666d0f066ebc014dfbfafdfa3e（相对 red 冻结 e9df931f… 仅路径字面量差异）。plan 接受该 drift 并在此 verify spawn 重锁 handoff hash。
- 文件: tests/ft_lifecycle.rs

