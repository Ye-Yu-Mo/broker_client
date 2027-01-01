# TDD Handoff — M15

> 机器生成：mpt-workflow。red 阶段固定测试文件 hash；green/verify 交接时校验。

- milestone: M15
- repo: broker_client
- red evidence: E1
- verify command: `LOCK=/Users/jasxu/Documents/trade_system/.workflow/runtime/tmp/build.lock; QUEUE=/Users/jasxu/Documents/trade_system/.workflow/runtime/tmp/build.lock.queue; avail=$(df -g /System/Volumes/Data | awk 'NR==2 {print $4}'); echo "available_gib=$avail"; [ "$avail" -ge 15 ] || { echo DISK_LOW; exit 96; }; ticket="$QUEUE/$(date +%s)-$$"; touch "$ticket"; trap 'rm -f "$ticket"; if [ -f "$LOCK/owner.pid" ] && [ "$(cat "$LOCK/owner.pid" 2>/dev/null)" = "$$" ]; then rm -rf "$LOCK"; fi' EXIT; got=0; for i in $(seq 1 60); do first=$(ls "$QUEUE" 2>/dev/null | sort | head -1); if [ "$first" = "$(basename "$ticket")" ]; then if mkdir "$LOCK" 2>/dev/null; then got=1; echo "$$" | tee "$LOCK/owner.pid" >/dev/null; break; fi; pid=$(cat "$LOCK/owner.pid" 2>/dev/null || true); if [ -n "$pid" ] && ! ps -p "$pid" >/dev/null 2>&1; then rm -rf "$LOCK"; continue; fi; fi; sleep 5; done; [ "$got" = 1 ] || { echo LOCK_TIMEOUT; exit 97; }; echo "lock_owner=$$"; df -h /System/Volumes/Data | tail -1; touch tests/a_mock_resting_scope.rs; NO_PROXY=127.0.0.1,localhost,::1 no_proxy=127.0.0.1,localhost,::1 CARGO_TARGET_DIR=/Users/jasxu/Documents/trade_system/target cargo test --locked --features client-a --test a_mock_resting_scope`
- created: 2027-01-01T07:41:09.042Z
- updated: 2027-01-01T07:50:43.567Z

## 验收项 → 测试

| 验收项 | test id | 测试文件 |
|---|---|---|
| `RestingMockScope` 序列化为精确 `{account, symbol?, parent_id?}`（None 省略、字段序 account→symbol→parent_id、 | M15-A1 | tests/a_mock_resting_scope.rs |
| `cancel_resting_mock_order`/`replace_resting_mock_order` 门禁顺序 mock_only → account → COID → scope → account | M15-A2 | tests/a_mock_resting_scope.rs |
| 成功路径只发 1 次单跳写（cancel/replace 路径与 body 字节精确、`-` 字面保留/特殊字符编码、不重定向/不重试/ | M15-A3 | tests/a_mock_resting_scope.rs |
| 错误映射：400 `*_scope_invalid` → `Error::Api` 保留 code+status（class Validation）；409 `*_scope_mismatch` | M15-A4 | tests/a_mock_resting_scope.rs |
| M13 三入口与 M12/既有全部测试零回归（不改既有测试断言）；泛用 cancel/replace 在 mock_only 下仍零 HTTP 拒绝 | M15-A5 | tests/a_mock_resting_scope.rs |
| `cargo test --locked --features client-a --test a_mock_resting_scope`、`cargo test --locked --all-features`、 | M15-A6 | tests/a_mock_resting_scope.rs |
| 版本仍 0.5.0；未改 `Cargo.toml`/`Cargo.lock`/`CHANGELOG`/`src/error.rs`/`src/http.rs`/他仓/服务端；未 | M15-A7 | tests/a_mock_resting_scope.rs |

## 测试文件

| 路径 | sha256 |
|---|---|
| tests/a_mock_resting_scope.rs | 49b673a22de3cd9c44db4ec9bce788ae6fc124ebed333c8e5b6f5570e5c11f51 |

## 未决问题

- (none)

## 已接受的变更

### 2027-01-01T07:50:43.567Z by plan@broker_client
- 原因: Q-broker_client-M15-001 裁定 A：冻结测试 tests/a_mock_resting_scope.rs:1542 最小 borrow 修正（matches!(&err, ...) + body.as_str()，不改断言语义/其它行）；plan 已审 green diff，接受 hash 漂移 ad3c943c…→49b673a2…
- 文件: tests/a_mock_resting_scope.rs

