# TDD Handoff — M12

> 机器生成：mpt-workflow。red 阶段固定测试文件 hash；green/verify 交接时校验。

- milestone: M12
- repo: broker_client
- red evidence: E1
- verify command: `cargo test --locked --test live_readiness`
- created: 2026-12-28T06:35:00.338Z
- updated: 2026-12-28T06:48:28.918Z

## 验收项 → 测试

| 验收项 | test id | 测试文件 |
|---|---|---|
| A/TW 默认构造下 live/真实账户写全部 `Error::InvalidRequest` 且 wiremock 零请求；仅 `with_live_writes(true)` 或仅 approval 或空白 approval 仍拒绝；两者齐备放行 | M12-A1 | tests/a_mock_readonly.rs, tests/live_readiness.rs, tests/unified.rs |
| A mock/dry-run/`submit_mock_order` 与 TW `mock=true` 默认允许；`with_mock_only(true)` 旧行为保持 | M12-A2 | tests/a_mock_readonly.rs, tests/live_readiness.rs, tests/unified.rs |
| A/TW 部分成交/余量/增量 helper 对缺失/负/NaN/回退/filled>ordered 返回 `None`/false，不伪造；TW 状态矩阵未知 fail-closed | M12-A3 | tests/a_mock_readonly.rs, tests/live_readiness.rs, tests/unified.rs |
| `ErrorClass::class()/is_retryable()/is_ambiguous()/is_definite()` 对 400/401/403/404/409/422/429/5xx/Timeout/Transport/Decode/Unknown 映射正确 | M12-A4 | tests/a_mock_readonly.rs, tests/live_readiness.rs, tests/unified.rs |
| A/TW replace/cancel 请求体/路径/响应与错误映射 wiremock 通过；写 POST 不自动重试 | M12-A5 | tests/a_mock_readonly.rs, tests/live_readiness.rs, tests/unified.rs |
| A/TW panic/resume/health/health_live 演练入口 typed 调用测试通过；既有 golden 请求字节不变 | M12-A6 | tests/a_mock_readonly.rs, tests/live_readiness.rs, tests/unified.rs |
| `cargo test --locked --test live_readiness`、`cargo test --locked --all-features`、`cargo test --locked` 全绿 | M12-A7 | tests/a_mock_readonly.rs, tests/live_readiness.rs, tests/unified.rs |
| `cargo clippy --locked --all-targets --all-features -- -D warnings` exit 0；`cargo fmt --all -- --check` exit 0 | M12-A8 | tests/a_mock_readonly.rs, tests/live_readiness.rs, tests/unified.rs |
| `Cargo.toml` 仅新增 `[[test]] live_readiness`（无依赖/features/版本改动）；版本仍 0.5.0、CHANGELOG 未改 | M12-A9 | tests/a_mock_readonly.rs, tests/live_readiness.rs, tests/unified.rs |
| 文档 `docs/12-28-live-critical-path.md` + `docs/a-client-api.md` + `docs/tw-client-api.md` 更新；`scope_check` PASS；不改他仓/服务端 live gate/凭证/PAUSE/ARM；未 tag/push/publish/部署 | M12-A10 | tests/a_mock_readonly.rs, tests/live_readiness.rs, tests/unified.rs |

## 测试文件

| 路径 | sha256 |
|---|---|
| tests/a_mock_readonly.rs | 11db7ccdb4762822c86f20a0840132c8dd55882fdeb701b5777bb2634ef25c08 |
| tests/live_readiness.rs | 844df24c545f3f921a0b970af13212e8db7a6cfdcebb51cf79eb7bab51cd1fdb |
| tests/unified.rs | b4ad4a3bb341ae0df856ba5a92d2ea3693e900fa8eb68d798135f71e1f350dcb |

## 未决问题

- (none)

## 已接受的变更

### 2026-12-28T06:48:28.917Z by plan@broker_client
- 原因: TODO-M12 明确允许 todo green 对既有 tests/a_mock_readonly.rs 与 tests/unified.rs 做 live write gate opt-in 的客户端构造调整（请求体/路径/response golden 断言语义不变）；red 冻结测试 tests/live_readiness.rs 未改（sha256 844df24c…）。这是已批准的测试文件变更。
- 文件: tests/a_mock_readonly.rs, tests/unified.rs

