# TDD Handoff — M26

> 机器生成：mpt-workflow。red 阶段固定测试文件 hash；green/verify 交接时校验。

- milestone: M26
- repo: broker_client
- red evidence: E1
- verify command: `LOCK=/Users/jasxu/Documents/trade_system/.workflow/runtime/tmp/build.lock`
- created: 2027-01-01T08:16:55.521Z
- updated: 2027-01-01T10:03:42.316Z

## 验收项 → 测试

| 验收项 | test id | 测试文件 |
|---|---|---|
| **M26-A1（BC-15 ClientConfig）**：`ClientConfig` 手写 `Debug`：有 token 输出 `token: Some("***")` 且不含明文；无 token 输出 `token: None`；空 token 输出 `Some("***")`；其它字段（`base_url`/`auth_method`/`timeout`/`retry`/`ws_*`/`user_agent`/`default_headers`）正常可读；`token: Option<String>` 类型不变、无新增依赖、`Clone`/`PartialEq` 不变 | M26-A1 | tests/m26_redaction_headers.rs |
| **M26-A2（BC-15 客户端内嵌）**：`HttpClient`/`AClient`/`TwClient`/`FtClient` 的 `Debug` 不含 `SECRET`、含 `Some("***")`（Ft 用例 `cfg(feature = "client-ft")`） | M26-A2 | tests/m26_redaction_headers.rs |
| **M26-A3（BC-15-sweep LoginRequest）**：`LoginRequest` 手写 `Debug`：`password`/`pfx_pass` 输出 `Some("***")`/`None`，不含明文；`account`/`pfx_path` 仍可读；`Serialize` 不变 | M26-A3 | tests/m26_redaction_headers.rs |
| **M26-A4（BC-16 auth）**：`default_header` 与内置 auth 头同名（大小写不敏感，含 `Authorization`/`authorization`/`AUTHORIZATION`/混写）时内置胜出，请求恰 1 条且值为 `Bearer new`；`XAuthToken` 同理恰 1 条 `x-auth-token` 且无 `authorization` | M26-A4 | tests/m26_redaction_headers.rs |
| **M26-A5（BC-16 其它内置头）**：`x-custom` 正常；`x-request-id` 恰 1 条且显式传入值胜出；`user-agent` 恰 1 条且用 `config.user_agent`；有 body 时 `content-type` 恰 1 条 `application/json` 且覆盖用户默认值；无 body 时不发内置 `content-type` | M26-A5 | tests/m26_redaction_headers.rs |
| **M26-A6（BC-16 非法 header）**：非法 default header name/value → `Error::Transport`（零 HTTP，不 panic，错误消息不含 value） | M26-A6 | tests/m26_redaction_headers.rs |
| **M26-A7（顺查）**：WS 握手已核用 `HeaderMap::insert` 无 append 重复（不改代码，TODO/文档注明）；`src/` 无其它 derive(Debug) 含 token/secret/password 的明文出口 | M26-A7 | tests/m26_redaction_headers.rs |
| **M26-A8（验证与边界）**：定向 `--test m26_redaction_headers`、`--all-features` 全量、默认全量、`cargo +1.89.0 clippy --locked -p broker_client --all-targets --all-features -- -D warnings`、`cargo fmt -p broker_client -- --check` 全 exit 0（真实 rc；持 build.lock；touch 源并见 `Compiling broker_client`）；版本仍 0.5.0；未改 Cargo.toml/Cargo.lock/CHANGELOG/features/M15 lane 文件/他仓；不 push/不部署；`scope_check` PASS | M26-A8 | tests/m26_redaction_headers.rs |
| **M26-A9（文档）**：`docs/a-client-api.md`、`docs/tw-client-api.md`、`docs/ft-client-api.md` 说明 Debug 脱敏与 `default_headers` 保留键优先级（内置胜出、大小写不敏感、非法 header → `Error::Transport`、无 body 不发 content-type、WS 握手不应用 default_headers）；`docs/index.md` 同步 M26 行/证据范围；PLAN M26 行/§6 完整 | M26-A9 | tests/m26_redaction_headers.rs |

## 测试文件

| 路径 | sha256 |
|---|---|
| tests/m26_redaction_headers.rs | 9f38b329e649e09ea31c50e0e68482373340c0710d537a9191f3331582fddef5 |

## 未决问题

- (none)

## 已接受的变更

### 2027-01-01T10:03:42.315Z by plan@broker_client
- 原因: plan 验收 M26（BC-15 Debug 脱敏 / BC-16 default_headers 内置头优先级）：TDD red E1 exit101（21 tests 6 passed/15 failed 预期断言）→ green E4 exit0（21/21 passed）→ verify E6 exit0（V1 定向 21/21 + --all-features 全量 + 默认全量）、E7 exit0（V2 锁内 clippy +1.89.0 --all-targets --all-features -D warnings / 默认 clippy / cargo fmt --check 全 0）、E8–E10 exit0（V3 只读 diff --check、version 0.5.0、Cargo/Cargo.lock/CHANGELOG 无 diff、122 derive(Debug) 顺查仅 ClientConfig.token 与 LoginRequest.password/pfx_pass 均已手写 Debug、WS insert 无 append）。force 原因：plan 在 verify spawn 明确授权 test 角色仅对冻结测试 tests/m26_redaction_headers.rs 做 rustfmt 格式化（3 处纯换行，无断言语义/值变更），新 sha256 9f38b329e649e09ea31c50e0e68482373340c0710d537a9191f3331582fddef5（旧 d8ff509e…）；handoff.md 收口时回填新 sha/已接受变更。E5 exit1 为旧文件票等待被 17:04 规范中止，非代码失败。Linus：品味 🟢（零依赖手写 Debug 不改 token 类型；HeaderMap 单结构 insert 内置胜出）；致命问题 无；改进方向：default_headers 值原样输出（文档注明勿放凭据）、WS 不应用 default_headers 另立小 M。
- 文件: tests/m26_redaction_headers.rs

