# TDD Handoff — M21

> 机器生成：mpt-workflow。red 阶段固定测试文件 hash；green/verify 交接时校验。

- milestone: M21
- repo: broker_client
- red evidence: E1
- verify command: `LOCK=/Users/jasxu/Documents/trade_system/.workflow/runtime/tmp/build.lock; got=0; for i in $(seq 1 100); do if mkdir "$LOCK" 2>/dev/null; then got=1; break; fi; sleep 5; done; [ "$got" = 1 ] || { echo LOCK_TIMEOUT; exit 97; }; trap 'rmdir /Users/jasxu/Documents/trade_system/.workflow/runtime/tmp/build.lock 2>/dev/null' EXIT; df -h /System/Volumes/Data | tail -1; touch tests/m21_p1_fixes.rs src/client/a/ws_test.rs src/client/tw/ws_test.rs; CARGO_TARGET_DIR=/Users/jasxu/Documents/trade_system/target cargo test --locked --all-features --test m21_p1_fixes`
- created: 2026-12-31T17:53:56.325Z
- updated: 2026-12-31T17:53:56.325Z

## 验收项 → 测试

| 验收项 | test id | 测试文件 |
|---|---|---|
| BC-1：`Cached.cached_at` 与 `AEvent::QueryCacheHit.cached_at` 同时接受 JSON number（u64/i64，归一十进制字符串）与 string（原样，含 ISO）；`null`/缺失 → `None`；字段类型仍 `Option<String>`；`live_account_view().as_of` 与统一 `Account.cached_at` 数值样本非 None；真实 a_server 样本回归用例通过 | M21-A1 | src/client/a/ws_test.rs, src/client/tw/ws_test.rs, tests/m21_p1_fixes.rs |
| BC-2 A：WS connect 用 `config.timeout` 超时返回 `Error::Timeout`（handshake 不回包不会挂死）；event_stream 在 handshake 挂起时发 `_connect_error` 并按 `ws_max_reconnect_attempts` 发 `_stream_terminated`；健康连接每 15s 发 text `"ping"`、pong 帧不转发且重置读空闲；30s 无任何帧发 `Unknown{type_name:"_idle_timeout"}` 并重连；既有事件名/类型/顺序不变 | M21-A2 | src/client/a/ws_test.rs, src/client/tw/ws_test.rs, tests/m21_p1_fixes.rs |
| BC-2 TW：WS connect 超时返回 `Error::Timeout`；读空闲 90s 发 `Unknown{type_name:"_idle_timeout"}` 并重连（heartbeat/welcome 帧重置空闲）；resubscribe 与既有事件名/类型不变 | M21-A3 | src/client/a/ws_test.rs, src/client/tw/ws_test.rs, tests/m21_p1_fixes.rs |
| BC-3：A/TW WS token 头按 `ClientConfig.auth_method` 发送（Bearer → `authorization: Bearer t`；XAuthToken → `x-auth-token: t` 且无 `authorization`）；HTTP 行为不变；TW 文档注明服务端只认 Bearer | M21-A4 | src/client/a/ws_test.rs, src/client/tw/ws_test.rs, tests/m21_p1_fixes.rs |
| BC-5：`HttpClient::new`/`single_hop` 均使用 `redirect::Policy::none()` + `retry::never()`（编译通过 + 代码审阅）；h1 无响应单次连接护栏用例与既有 POST/DELETE 不重试用例全绿；验收记录如实说明 h2-only 无法离线 red | M21-A5 | src/client/a/ws_test.rs, src/client/tw/ws_test.rs, tests/m21_p1_fixes.rs |
| BC-6：A live `submit_order`/`cancel_order`/`replace_order` 遇 307/308 不跟随、返回 `Error::Http`、目标 0 请求；GET 亦不跟随（统一 single-hop）；既有 resting/sync 不重定向回归全绿 | M21-A6 | src/client/a/ws_test.rs, src/client/tw/ws_test.rs, tests/m21_p1_fixes.rs |
| BC-7：live `submit_order` 非法 coid/symbol/price(NaN/Inf/≤0)/quantity(≤0) 零 HTTP 拒绝；`ReplaceRequest::validate` 拒绝非有限/≤0 的 `new_price`/`new_quantity`；合法请求体与既有测试不变 | M21-A7 | src/client/a/ws_test.rs, src/client/tw/ws_test.rs, tests/m21_p1_fixes.rs |
| 定向 `cargo test --locked --all-features --test m21_p1_fixes`、全量 `cargo test --locked --all-features`、默认 `cargo test --locked`、`cargo +1.89.0 clippy --locked --all-targets --all-features -- -D warnings`、`cargo fmt -p broker_client -- --check` 全绿（真实 rc；持 build.lock；touch lane 源防共享 target 串） | M21-A8 | src/client/a/ws_test.rs, src/client/tw/ws_test.rs, tests/m21_p1_fixes.rs |
| 版本仍 0.5.0；未改 Cargo.toml/Cargo.lock/CHANGELOG/他仓/服务端；未 push/tag/publish/部署；`scope_check` PASS | M21-A9 | src/client/a/ws_test.rs, src/client/tw/ws_test.rs, tests/m21_p1_fixes.rs |
| 证据含用例名 + 真实 rc + 关键 diff 摘要；P1 回执逐条含编号/severity/文件:行/失败场景/复核结论/commit sha+TDD 证据/是否影响现网与已发结论 | M21-A10 | src/client/a/ws_test.rs, src/client/tw/ws_test.rs, tests/m21_p1_fixes.rs |

## 测试文件

| 路径 | sha256 |
|---|---|
| src/client/a/ws_test.rs | 445a0231e411a817d884b62057f5d3aa57d5ea930a185d5f5876f24bb555938a |
| src/client/tw/ws_test.rs | 403ac82d27e6c91347faf4c26f6094599de7ed64da3e9cff7f5e2ddb194b120e |
| tests/m21_p1_fixes.rs | d580c4a29973ba62da5eef9ac4a5c1870b4431a822d3514f9e1369c9d732c8c1 |

## 未决问题

- (none)

## 已接受的变更

- (none)
