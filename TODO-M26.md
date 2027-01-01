---
sha: b9be37999c896169996029481f136fa2a240f520
tdd: true
status: accepted
---

# TODO-M26: 代码审计 P2 修复 —— ClientConfig Debug 脱敏（BC-15）+ default_headers 保留键优先级（BC-16）（audit draw `20270101T073531Z-8607f7`；离线 TDD）

> 对应 PLAN：`PLAN.md` §5/§6 M26　状态：**已验收/已提交**（docs 立项 `b9be3799`（approval `ap-mycp1683-9e2400`）；受验 SHA `b9be3799` → lane commit `819c06be` → merge `78d2a066`；approval `ap-myctswfi-101c7f`；TDD red E1 exit101 → green E4 exit0 → verify E6–E10 全 rc=0；Linus 🟢；详见 §收口记录）
> 流程（TDD，已完成）：test red → plan 审 red → todo green → test verify → plan accept → commit → lane merge
> 程序阶段：P1　事实基准：2027-01-01 canonical `78d2a066`（`release/v0.4.1`；crate 0.5.0 已发布，M1–M26 已验收/已提交（26/26）；M15 已收口 `639dd669`；HEAD 以 `git log -1` 为准）
> 决策依据：audit draw `20270101T073531Z-8607f7`（algo-main；HEAD `3981ab0` clean；item 470；Proxy handoff msg_ecdf292e9fd3；broker-main 派单 M26）：2 项代码级 FAIL（BC-15/BC-16）。与在途 M15 lane 文件不重叠（M15 只动 `src/client/a/mod.rs`、`src/client/a/types.rs`、`tests/a_mock_resting_scope.rs`、`docs/a-client-api.md`、`docs/index.md` 的 M15 小节；不动 `src/config.rs`/`src/http.rs`/`src/client/tw/types.rs`）。
> 执行者：TDD lane `test@broker_client/M26`（red）→ `todo@broker_client/M26`（green）→ `test@broker_client/M26`（verify）；验收：`plan@broker_client`
> 边界：仅本仓源码/测试/文档；**不改 `token` 字段类型、不加新依赖（Cargo.toml/Cargo.lock 不改）**；不改版本（仍 0.5.0）/CHANGELOG/features；不改 M15 lane 文件；不网络（wiremock loopback 除外）/不接真钱/不打印凭证/不部署/不 ssh/不 push；编辑只用 Edit/apply_patch（根 `CLAUDE.md` §6.15）；
> cargo 前持 `/Users/jasxu/Documents/trade_system/.workflow/runtime/tmp/build.lock`（FIFO ticket + owner.pid + 单命令超时 + 退出释放），df ≥ 15Gi，非 release，不新建 target，共享 `CARGO_TARGET_DIR=/Users/jasxu/Documents/trade_system/target`；**禁用 `cargo clean -p`**，编译/测试前先 `touch src/lib.rs` 等本 lane 改动源文件（防共享 target 串旧产物）并确认输出含 `Compiling broker_client`；所有检查保留真实 rc。

## 0. 复核结论（plan 2027-01-01 只读核对；实现以本节事实为准）

| 编号 | 原判 | plan 复核 | 证据（文件:行） | 是否影响已发 0.5.0 / 现网 |
|---|---|---|---|---|
| BC-15 | P2（建议视使用面升 P1） | **成立（确证缺陷）** | `src/config.rs:14` `#[derive(Debug, Clone, PartialEq, Eq)]`、`:19` `pub token: Option<String>`；内嵌 `HttpClient`（`src/http.rs:23-27` derive(Debug)，字段 `config: ClientConfig`）、`AClient`（`src/client/a/mod.rs:125-127`）、`TwClient`（`src/client/tw.rs:98-100`）、`FtClient`（`src/client/ft/mod.rs:68-70`）均 derive(Debug) → 任何 `{:?}` 输出 `token: Some("<明文>")` | 0.5.0 已发：公共库 Debug 是使用方日志/错误上报最常见入口，实盘/模拟盘 token 明文外泄；与 M8「不暴露 token」口径冲突。仓库自身 `src/` 无 println/日志打印 token（grep 已核） |
| BC-15-sweep | 顺查 | **发现同源出口：`LoginRequest`** | `src/client/tw/types.rs:11` `#[derive(Debug, Clone, Default, PartialEq, Serialize)]` + `:18` `pub password: Option<String>` + `:24` `pub pfx_pass: Option<String>` | 0.5.0 已发：TW 登录请求 Debug 会明文输出账户密码与 PFX 口令。其余 derive(Debug) 类型（`a/types.rs`、`ft/types.rs`、`types.rs`、`error.rs`、`response.rs`、`auth.rs`）只读扫描无 token/secret/password 字段（`AEvent`/账户视图口径本身不含凭证） |
| BC-16 | P2 逻辑/契约 | **成立（确证缺陷）** | `src/http.rs:192-208` 先用 `builder.header(key, value)` 逐个 append `default_headers`，再 append `USER_AGENT`、`x-request-id`、auth 头、有 body 时 `CONTENT_TYPE`；reqwest 0.12.28 `RequestBuilder::header` → `header_sensitive` → `req.headers_mut().append(key, value)`（本地 registry `reqwest-0.12.28/src/async_impl/request.rs:194-233`）是 **append** 不是 replace → 与 `:192-194` 注释「built-in cannot be overridden」相反，同名键出现 2 条（用户值在前） | 0.5.0 已发：用户 `default_header("authorization", old)` + `token(new)` 时实际发出两条 authorization（用户旧值在前，服务端按首值即用户值胜出 → 可能错账号/鉴权失败）；`user-agent`/`x-request-id`/`content-type` 同理可重复。属契约与实现不符的既有缺陷（非 M21 引入） |
| WS 握手顺查 | 顺查 | **无 append 问题（已核，不改）** | `src/client/a/ws.rs:117-129`、`src/client/tw/ws.rs:109-121` 用 `request.headers_mut().insert(method.header_name(), value)`（HeaderMap insert=replace），不会重复 auth 头；且既有实现**不把 `default_headers` 应用到 WS 握手**（只发 auth 头） | 无重复头缺陷；WS 不应用 `default_headers` 为既有行为，本 M 不改（如消费方需要 WS 自定义头另立小 M），文档注明 |

## 0.1 影响文件

- **影响文件**:
  - `src/config.rs`
  - `src/http.rs`
  - `src/client/tw/types.rs`
  - `tests/m26_redaction_headers.rs`
  - `docs/a-client-api.md`
  - `docs/tw-client-api.md`
  - `docs/ft-client-api.md`
  - `docs/index.md`
  - `PLAN.md`
  - `TODO-M26.md`
  - `README.md`（仅 broker-main 按 M25 规则 Edit 状态行；plan/todo 不改）
- **测试命令**：`cargo test --locked --all-features -p broker_client --test m26_redaction_headers`（默认 features 子集可跑 `cargo test --locked -p broker_client --test m26_redaction_headers`；`FtClient` 用例 `#[cfg(feature = "client-ft")]`，`AClient`/`TwClient`/`LoginRequest` 用例分别 `#[cfg(feature = "client-a")]`/`#[cfg(feature = "client-tw")]`）
- **回归命令**（持 build.lock，真实 rc；clippy `+1.89.0` 避免默认 1.101 在预存 `src/client/ft/mod.rs:508` 的 `clippy::manual_range_patterns`）：
  `cargo test --locked --all-features -p broker_client && cargo test --locked -p broker_client && cargo +1.89.0 clippy --locked -p broker_client --all-targets --all-features -- -D warnings && cargo fmt -p broker_client -- --check`
- **新增测试文件说明**：`tests/m26_redaction_headers.rs`（Cargo 自动发现，**不改 `Cargo.toml`**；全部用公开 API：`ClientConfig`、`HttpClient`、`AClient`、`TwClient`、`FtClient`、`LoginRequest`、`AuthMethod`、`Error` + wiremock 捕获 `server.received_requests()`）。由 test 角色在 red 阶段写并冻结 sha，todo 不得改写该测试文件。

## 1. 修复契约（TDD：test red → plan 审 red → todo green → test verify）

### T1 — BC-15：`ClientConfig` 手写 `Debug` 脱敏（`src/config.rs`）

- 去掉 `derive(Debug)`（保留 `#[derive(Clone, PartialEq, Eq)]`），手写 `impl std::fmt::Debug for ClientConfig`：
  - `token` 字段输出 `self.token.as_ref().map(|_| "***")` → `Some("***")`（任意 `Some(_)`，含空串）或 `None`；
  - 其余字段按原字段名正常输出：`base_url`、`auth_method`、`timeout`、`retry`、`ws_max_reconnect_attempts`、`ws_base_backoff_ms`、`ws_base_url`、`user_agent`、`default_headers`（`debug_struct("ClientConfig")` 顺序与字段声明一致）；
  - **不改 `token: Option<String>` 公共类型**、不加 `secrecy` 等新依赖；`PartialEq`/`Eq`/`Clone` 语义不变；
  - 注释说明：`Debug` 只脱敏 `token`；`default_headers` 值按原样输出，调用方勿在 `default_headers` 放敏感凭据（认证用 `token`）。
- 内嵌类型无需改动即随之脱敏：`HttpClient`（`config: ClientConfig`）、`AClient`、`TwClient`、`FtClient` 的 derive(Debug) 输出嵌套 `ClientConfig` 时 `token` 为 `Some("***")`/`None`。
- 回归测试（`tests/m26_redaction_headers.rs`）：
  - `format!("{:?}", ClientConfig::new("http://127.0.0.1:8787").token("SECRET"))` **不含** `SECRET`、**含** `Some("***")`、含 `base_url`/`timeout`/`user_agent`/`default_headers` 等正常字段值；
  - 无 token：`format!("{:?}", ClientConfig::new("http://x"))` 含 `token: None`；
  - 空 token（`.token("")`）：不含明文（空串无法区分，但断言 `Some("***")` 且不含 `""` 形态的 token 明文——用非空 `SECRET` 覆盖即可；补断言空 token 显示 `Some("***")`）；
  - `Debug` 与 `Clone`/`PartialEq` 不变（`clone() == original`）。

### T2 — BC-15-sweep：TW `LoginRequest` 手写 `Debug` 脱敏（`src/client/tw/types.rs`）

- 去掉 `LoginRequest` 的 `derive(Debug)`（保留 `#[derive(Clone, Default, PartialEq, Serialize)]`），手写 `impl std::fmt::Debug for LoginRequest`：
  - `account`、`pfx_path` 正常输出；
  - `password`、`pfx_pass` 各输出 `self.<field>.as_ref().map(|_| "***")` → `Some("***")`/`None`；
  - 字段类型不变、序列化（`Serialize`）不变（请求体字节不受影响）。
- 回归测试（`tests/m26_redaction_headers.rs`，`#[cfg(feature = "client-tw")]`）：
  - `LoginRequest::new("acct-1", "PW-SECRET", "/tmp/cert.pfx", "PFX-SECRET")` 的 `{:?}` 不含 `PW-SECRET`/`PFX-SECRET`，含 `password: Some("***")`、`pfx_pass: Some("***")`，仍可读 `acct-1` 与 `/tmp/cert.pfx`；
  - `LoginRequest::empty()` 的 `{:?}` 含 `password: None`、`pfx_pass: None`。

### T3 — BC-15：客户端 `Debug` 内嵌脱敏回归（`tests/m26_redaction_headers.rs`）

- `HttpClient::new(ClientConfig::new("http://127.0.0.1:8787").token("SECRET"))` 的 `{:?}` 不含 `SECRET`、含 `Some("***")`；
- `AClient::new(...)`（`cfg(feature = "client-a")`）、`TwClient::new(...)`（`cfg(feature = "client-tw")`）、`FtClient::new(...)`（`cfg(feature = "client-ft")`）同断言；
- 顺查断言（只读 evidence）：`rg` 确认无其它 derive(Debug) 类型含 token/secret/password 字段；WS 握手不重复头（见 §0 表）。

### T4 — BC-16：`HttpClient` 请求头改 `HeaderMap`，内置头覆盖用户同名 default header（`src/http.rs`）

- `execute_attempt`（`src/http.rs:178-227`）改为先构造 `reqwest::header::HeaderMap`：
  1. 遍历 `self.config.default_headers`，把 key 解析为 `HeaderName::from_bytes(key.as_bytes())`（大小写归一小写）、value 解析为 `HeaderValue::from_str(value)`，`headers.insert(name, value)`；解析失败返回 `Error::Transport`（消息只含 header 名、**不含 value**；不 panic，零 HTTP 发送）；
  2. 再 `headers.insert` 内置头（HeaderMap insert=replace，**内置胜出**，每个保留键恰 1 条）：
     - `USER_AGENT` → `self.config.user_agent`；
     - `x-request-id`（`HeaderName::from_static("x-request-id")`）→ `request_id.unwrap_or(&Uuid::new_v4().to_string())`；
     - 当 `token` 为 `Some(t)` 且 `!t.is_empty()`：`auth_method.header_name()`（`Bearer` → `authorization`；`XAuthToken` → `x-auth-token`）→ `auth_method.header_value(t)`；
     - 当 `body.is_some()`：`CONTENT_TYPE` → `application/json`；
  3. `builder = builder.headers(headers)`（reqwest `headers()` 合并/覆盖进请求；请求此时无其它 header），有 body 再 `.body(body)`；`.query(query)`/`.timeout(...)` 语义不变；
- 语义：
  - 保留键 = 本次请求实际发出的内置头名（大小写不敏感）：`user-agent`、`x-request-id`、`authorization`（Bearer）或 `x-auth-token`（XAuthToken）、有 body 时 `content-type`；用户 `default_headers` 中与保留键同名（任意大小写）的值被内置值覆盖，不发重复头；
  - 非冲突自定义头（如 `X-Custom`）正常保留；
  - `token` 为 `None`/空串时不发内置 auth 头（用户若显式配置同名 default header 则按用户值发送）；
  - 无 body 时不发内置 `content-type`（用户未配置 `content-type` 默认头时请求无 content-type）；
  - 同名 header 在 `default_headers` 中大小写变体（如 `X-Custom` 与 `x-custom`）按 `HeaderMap` 归并，最终值不确定（HashMap 迭代顺序；`default_headers` 结构不变，文档注明）；
  - 不改变既有单跳/不重试/重定向/超时/错误映射行为。
- 回归测试（`tests/m26_redaction_headers.rs`，wiremock 捕获 `server.received_requests()` 断言 header 条数与值）：
  - **M26-A4 auth 覆盖**：`default_header("Authorization", "old")` + `.token("new")`（Bearer）→ 请求恰 1 条 `authorization`，值 `Bearer new`；大小写变体 `authorization`/`AUTHORIZATION`/`AuThOrIzAtIoN` 同验；
  - XAuthToken：`auth_method(AuthMethod::XAuthToken)` + `default_header("X-Auth-Token", "old")` + `.token("new")` → 恰 1 条 `x-auth-token`，值 `new`；且无 `authorization`；
  - `default_header("X-Custom", "yes")` 正常发送恰 1 条且值不变；
  - **M26-A5 内置头**：`default_header("X-Request-Id", "old")` + `send_raw(..., Some("custom-id"))` → 恰 1 条 `x-request-id`，值 `custom-id`；`default_header("User-Agent", "old")` + `.user_agent("test-agent")` → 恰 1 条 `user-agent`，值 `test-agent`；`default_header("Content-Type", "text/plain")` + `post_json` → 恰 1 条 `content-type`，值 `application/json`；无 body（`get_text`）且未配置 user content-type → 请求**无** `content-type`；
  - 未配置 custom 时各保留键仍恰 1 条（`authorization`/`x-request-id`/`user-agent`）；
  - **M26-A6 非法 header**：`default_header("bad header", "SECRETVAL")` 发 GET → `Err(Error::Transport(msg))`，`msg` 不含 `SECRETVAL`，服务端 `received_requests()` 为空（零 HTTP，不 panic）。

## 2. 证据命令（`evidence_run(M26)`；持 build.lock，真实 rc）

```bash
# 通用前缀（lane 内执行；FIFO ticket + owner.pid + 900s 单命令超时 + 退出释放；df>=15Gi；touch 源防共享 target 串）
LOCK=/Users/jasxu/Documents/trade_system/.workflow/runtime/tmp/build.lock
QUEUE=/Users/jasxu/Documents/trade_system/.workflow/runtime/tmp/build.lock.queue
avail=$(df -g /System/Volumes/Data | awk 'NR==2 {print $4}'); echo "available_gib=$avail"; [ "$avail" -ge 15 ] || { echo DISK_LOW; exit 96; }
ticket="$QUEUE/$(date +%s)-$$"; touch "$ticket"
trap 'rm -f "$ticket"; if [ -f "$LOCK/owner.pid" ] && [ "$(cat "$LOCK/owner.pid" 2>/dev/null)" = "$$" ]; then rm -rf "$LOCK"; fi' EXIT
got=0
for i in $(seq 1 60); do
  first=$(ls "$QUEUE" 2>/dev/null | sort | head -1)
  if [ "$first" = "$(basename "$ticket")" ]; then
    if mkdir "$LOCK" 2>/dev/null; then got=1; echo "$$" | tee "$LOCK/owner.pid" >/dev/null; echo "cmd=... start=$(date -u +%FT%TZ)" > "$LOCK/owner.info"; break; fi
    pid=$(cat "$LOCK/owner.pid" 2>/dev/null || true)
    if [ -n "$pid" ] && ! ps -p "$pid" >/dev/null 2>&1; then rm -rf "$LOCK"; continue; fi
  fi
  sleep 5
done
[ "$got" = 1 ] || { echo LOCK_TIMEOUT; exit 97; }
timeout_run() { python3 -c 'import subprocess,sys; sys.exit(subprocess.call(sys.argv[2:], timeout=int(sys.argv[1])))' "$@"; }
touch src/lib.rs src/config.rs src/http.rs src/client/tw/types.rs tests/m26_redaction_headers.rs
NO_PROXY=127.0.0.1,localhost,::1 no_proxy=127.0.0.1,localhost,::1 CARGO_TARGET_DIR=/Users/jasxu/Documents/trade_system/target \
  timeout_run 900 cargo test --locked --all-features -p broker_client --test m26_redaction_headers ; rc=$?; echo "rc=$rc"; exit $rc
```

- red（test 角色）：上述命令首跑预期 **FAIL（exit 101：断言失败/编译错误均可，须为测试断言失败而非环境问题）**，记录 `evidence_run(M26)` 期望失败证据；`tests/m26_redaction_headers.rs` sha256 进 handoff 冻结。
- green（todo 角色）：改 `src/config.rs`、`src/client/tw/types.rs`、`src/http.rs`；不得修改冻结的测试文件；定向测试 exit 0；输出确认含 `Compiling broker_client`。
- verify（test 角色）：定向测试 + 回归命令全 exit 0（真实 rc；分条 `evidence_run` 记录）：

```bash
timeout_run 900 cargo test --locked --all-features -p broker_client --test m26_redaction_headers
timeout_run 1800 cargo test --locked --all-features -p broker_client
timeout_run 1800 cargo test --locked -p broker_client
timeout_run 1800 cargo +1.89.0 clippy --locked -p broker_client --all-targets --all-features -- -D warnings
cargo fmt -p broker_client -- --check
```

- 只读断言（收口/verify evidence）：
  - `git diff --stat` 仅本 M 影响文件；`git diff --check` exit 0；`grep -n '^version' Cargo.toml` 仍 `0.5.0`；`git diff -- Cargo.toml Cargo.lock CHANGELOG.md` 为空；
  - `rg -n "#\[derive\([^)]*Debug" src/` + `rg -n -i "token|password|secret" src/` 核对无其它明文 Debug 出口；
  - `scope_check(repo=broker_client, milestone=M26)` PASS。

## 3. 验收标准

- [x] **M26-A1（BC-15 ClientConfig）**：`ClientConfig` 手写 `Debug`：有 token 输出 `token: Some("***")` 且不含明文；无 token 输出 `token: None`；空 token 输出 `Some("***")`；其它字段（`base_url`/`auth_method`/`timeout`/`retry`/`ws_*`/`user_agent`/`default_headers`）正常可读；`token: Option<String>` 类型不变、无新增依赖、`Clone`/`PartialEq` 不变
- [x] **M26-A2（BC-15 客户端内嵌）**：`HttpClient`/`AClient`/`TwClient`/`FtClient` 的 `Debug` 不含 `SECRET`、含 `Some("***")`（Ft 用例 `cfg(feature = "client-ft")`）
- [x] **M26-A3（BC-15-sweep LoginRequest）**：`LoginRequest` 手写 `Debug`：`password`/`pfx_pass` 输出 `Some("***")`/`None`，不含明文；`account`/`pfx_path` 仍可读；`Serialize` 不变
- [x] **M26-A4（BC-16 auth）**：`default_header` 与内置 auth 头同名（大小写不敏感，含 `Authorization`/`authorization`/`AUTHORIZATION`/混写）时内置胜出，请求恰 1 条且值为 `Bearer new`；`XAuthToken` 同理恰 1 条 `x-auth-token` 且无 `authorization`
- [x] **M26-A5（BC-16 其它内置头）**：`x-custom` 正常；`x-request-id` 恰 1 条且显式传入值胜出；`user-agent` 恰 1 条且用 `config.user_agent`；有 body 时 `content-type` 恰 1 条 `application/json` 且覆盖用户默认值；无 body 时不发内置 `content-type`
- [x] **M26-A6（BC-16 非法 header）**：非法 default header name/value → `Error::Transport`（零 HTTP，不 panic，错误消息不含 value）
- [x] **M26-A7（顺查）**：WS 握手已核用 `HeaderMap::insert` 无 append 重复（不改代码，TODO/文档注明）；`src/` 无其它 derive(Debug) 含 token/secret/password 的明文出口
- [x] **M26-A8（验证与边界）**：定向 `--test m26_redaction_headers`、`--all-features` 全量、默认全量、`cargo +1.89.0 clippy --locked -p broker_client --all-targets --all-features -- -D warnings`、`cargo fmt -p broker_client -- --check` 全 exit 0（真实 rc；持 build.lock；touch 源并见 `Compiling broker_client`）；版本仍 0.5.0；未改 Cargo.toml/Cargo.lock/CHANGELOG/features/M15 lane 文件/他仓；不 push/不部署；`scope_check` PASS
- [x] **M26-A9（文档）**：`docs/a-client-api.md`、`docs/tw-client-api.md`、`docs/ft-client-api.md` 说明 Debug 脱敏与 `default_headers` 保留键优先级（内置胜出、大小写不敏感、非法 header → `Error::Transport`、无 body 不发 content-type、WS 握手不应用 default_headers）；`docs/index.md` 同步 M26 行/证据范围；PLAN M26 行/§6 完整

## 4. 兼容性与回滚

- Debug 输出是诊断文本（非序列化契约）：脱敏后字段名/顺序不变，仅 token/password/pfx_pass 值变 `"***"`；不破 0.5.0 公共类型与方法签名（`token: Option<String>` 保留，下游 `.token()`/字段读取不变）。
- 请求头语义变化：从「用户 default header 与内置头重复 append」改为「内置头覆盖同名 default header（恰 1 条）」——与 `http.rs` 原注释契约一致；非冲突默认头不变；此前依赖重复头发送两个值的用法属于缺陷本身（无已知消费方）。
- 回滚 = revert 本 M 提交；无服务端/数据/部署影响。

## 验收记录

（待 plan 验收后由 mpt-workflow 写入）

- 2027-01-01T10:03:42.541Z **通过** by plan — head b9be3799 (dirty) (force)
  - 依据: echo "=== V3b derive(Debug) compact sweep ==="
echo "derive_debug_count=$(grep -rnE '#\[derive\([^)]*Debug' src/ | wc -l | tr -d ' ')"
grep -rlE '#\[derive\([^)]*Debug' src/ | sort
echo "=== credential-named pub fields in src/ ==="
grep -rnE 'pub (token|password|pfx_pass|secret)[[:space:]]*:' src/; echo "cred_field_grep_rc=$?"
echo "=== hand-written Debug impls in src/ ==="
grep -rnE 'impl (std::fmt|fmt|core::fmt)::Debug' src/; echo "manual_debug_impl_grep_rc=$?"
echo "=== ws insert check ==="
grep -rn "headers_mut().insert" src/client/a/ws.rs src/client/tw/ws.rs; echo "ws_insert_grep_rc=$?" (exit 0)
  - 说明: plan 验收 M26（BC-15 Debug 脱敏 / BC-16 default_headers 内置头优先级）：TDD red E1 exit101（21 tests 6 passed/15 failed 预期断言）→ green E4 exit0（21/21 passed）→ verify E6 exit0（V1 定向 21/21 + --all-features 全量 + 默认全量）、E7 exit0（V2 锁内 clippy +1.89.0 --all-targets --all-features -D warnings / 默认 clippy / cargo fmt --check 全 0）、E8–E10 exit0（V3 只读 diff --check、version 0.5.0、Cargo/Cargo.lock/CHANGELOG 无 diff、122 derive(Debug) 顺查仅 ClientConfig.token 与 LoginRequest.password/pfx_pass 均已手写 Debug、WS insert 无 append）。force 原因：plan 在 verify spawn 明确授权 test 角色仅对冻结测试 tests/m26_redaction_headers.rs 做 rustfmt 格式化（3 处纯换行，无断言语义/值变更），新 sha256 9f38b329e649e09ea31c50e0e68482373340c0710d537a9191f3331582fddef5（旧 d8ff509e…）；handoff.md 收口时回填新 sha/已接受变更。E5 exit1 为旧文件票等待被 17:04 规范中止，非代码失败。Linus：品味 🟢（零依赖手写 Debug 不改 token 类型；HeaderMap 单结构 insert 内置胜出）；致命问题 无；改进方向：default_headers 值原样输出（文档注明勿放凭据）、WS 不应用 default_headers 另立小 M。
  - force: true（跳过状态/证据检查；原因见说明）

## 收口记录（2027-01-01，plan@broker_client）

- **结论**：M26 已验收 / 已提交 / 已合入 canonical（TDD；仅 broker_client 源码/测试/文档/证据；不改版本（仍 0.5.0）/CHANGELOG/`Cargo.toml`/`Cargo.lock`/他仓/服务端；不部署/不 push/tag/publish）。
- **提交**：docs 立项 `b9be3799`（6 files：PLAN.md、TODO-M26.md、docs/a-client-api.md、docs/tw-client-api.md、docs/ft-client-api.md、docs/index.md；approval `ap-mycp1683-9e2400`）；lane commit `819c06bed5795784458f02ce4067ef959cc918c4`（7 files：TODO-M26.md、src/config.rs、src/http.rs、src/client/tw/types.rs、tests/m26_redaction_headers.rs、docs/evidence/M26.jsonl、docs/milestones/M26/handoff.md；approval `ap-myctswfi-101c7f`）；canonical merge `78d2a0667fe11b40ab3f0c6c54df1c9131e09438`（Merge lane `broker_client-M26-056036`；broker-main local 回归 rc=0；lane 已释放）。
- **修复回执**：
  - **BC-15（客户端 Debug 明文 token，audit P2→安全）**：`ClientConfig` 去 derive(Debug)，手写 `impl fmt::Debug`——`token` 恒输出 `Some("***")`/`None`（零依赖、不改 `token: Option<String>` 类型）；`HttpClient`/`AClient`/`TwClient`/`FtClient` 的 derive(Debug) 内嵌 `ClientConfig` 随之内嵌脱敏；`account`/`base_url`/`timeout`/`retry`/`ws_*`/`user_agent`/`default_headers` 等字段仍可读（`default_headers` 值原样输出，文档注明勿放凭据）。
  - **BC-15-sweep（顺查同源出口）**：TW `LoginRequest`（`src/client/tw/types.rs`）去 derive(Debug)，手写 `Debug`：`password`/`pfx_pass` → `Some("***")`/`None`，`account`/`pfx_path` 正常；`Serialize` 请求体不变。只读顺查 `src/` 122 个 derive(Debug) 仅此 3 个凭据命名 pub 字段（`ClientConfig.token`、`LoginRequest.password`、`LoginRequest.pfx_pass`），均已手写 Debug 脱敏；无其它明文出口。
  - **BC-16（default_headers 与内置头 append 重复，audit P2）**：`HttpClient::execute_attempt` 改 `reqwest::header::HeaderMap`——先按名（`HeaderName` 归一小写，大小写不敏感）`insert` 用户 `default_headers`，再 `insert` 内置头（`USER_AGENT`、`x-request-id`（显式或生成 UUID）、按 `auth_method` 的 auth 头、有 body 时 `CONTENT_TYPE: application/json`）→ `insert`=replace，内置胜出、每保留键恰 1 条；非冲突自定义头保留；`token` 为空时不发内置 auth 头（用户同名默认头保留）；无 body 不发内置 `content-type`；非法 header name/value 返回 `Error::Transport`（消息只含 header 名、不含 value；零 HTTP、不 panic）；单跳/不重试/不重定向/超时语义不变。
  - **WS 握手顺查（已核，不改）**：`src/client/a/ws.rs:127`、`src/client/tw/ws.rs:119` 用 `headers_mut().insert`（replace）写 auth 头，无 append 重复；既有实现不把 `default_headers` 应用到 WS 握手（文档注明；如需另立小 M）。
- **TDD 证据**（`docs/evidence/M26.jsonl` E1–E10 实现/verify + E11 起收口只读断言，均真实 rc）：red E1 exit 101（21 tests：6 passed / 15 failed 预期断言，编译通过）；绿测试 `tests/m26_redaction_headers.rs`（自动发现，不改 Cargo.toml；21 用例）red 冻结 sha `d8ff509e…`；green E4 exit 0（21/21 passed，`Compiling broker_client v0.5.0`）；verify E6 exit 0（V1 持锁：定向 21/21 + `--all-features` 全量 + 默认 features 全量）、E7 exit 0（V2 持锁：`cargo +1.89.0 clippy --locked -p broker_client --all-targets --all-features -- -D warnings` rc0、默认 `cargo clippy --all-targets -- -D warnings` rc0、`cargo fmt -p broker_client -- --check` rc0）、E8–E10 exit 0（V3 只读：`git diff --check` rc0、version 0.5.0、`Cargo.toml`/`Cargo.lock`/`CHANGELOG.md` 无 diff、122 derive(Debug) 顺查仅 3 凭据字段均手写 Debug、WS insert 无 append）。E2/E3 exit 97 为 early build.lock 等待脚本问题（缺 `touch ticket`/旧文件票），E5 exit 1 为旧 0 字节文件票等待被 17:04 票规范中止——均非代码失败，如实留痕；后续 E6–E10 用标准 mkdir 目录票持锁完成。冻结测试按 plan 授权仅 rustfmt 格式化 3 处换行（sha `d8ff509e…` → `9f38b329e649e09ea31c50e0e68482373340c0710d537a9191f3331582fddef5`，语义未变；handoff 已登记 accepted change；`milestone_accept(force)` 原因已记录）。收口只读断言见 E11 起。
- **merge 后 canonical 全量复核（broker-main 2027-01-01T10:51:02Z–10:52:47Z，build.lock 标准目录票，HEAD `78d2a066`，touch 自有源）**：V1 `cargo fmt -p broker_client -- --check` rc0；V2 `cargo test --locked --all-features -p broker_client` rc0；V3 `cargo test --locked -p broker_client` rc0；V4 `cargo +1.89.0 clippy --locked -p broker_client --all-targets --all-features -- -D warnings` rc0（43.10s）；V5 `cargo +1.89.0 clippy --locked -p broker_client --all-targets -- -D warnings` rc0（40.78s）；`git status --short src tests` 空。注：10:32 首跑因 macOS 无 `timeout` 命令 rc=127（命令未执行，非代码失败）已弃用，以 10:51 重跑全绿为准。
- **验收**：plan `milestone_accept` 通过（2027-01-01T10:03:42.541Z，受验 `b9be3799`，force 原因见上）；Linus 视角：品味 🟢（零依赖手写 Debug 脱敏且不改 `token` 公共类型；`HeaderMap` 单结构一次 insert 消除 append 分支，内置胜出语义自然；非法 header fail-closed 且不泄值）；致命问题 无；改进方向（非阻塞）：① `default_headers` 值 Debug 原样输出（文档注明勿放凭据）；② WS 握手仍不应用 `default_headers`（既有行为，另立小 M）；③ `default_headers` 大小写变体重复键归并结果受 HashMap 迭代顺序影响（契约已注明）。
- **回执**：commit 链（docs 立项 `b9be3799` → lane `819c06be` → merge `78d2a066`）、TDD 证据 rc、BC-15/BC-15-sweep/BC-16 修复与顺查结论、遗留（无阻塞）随本收口 commit 报 broker-main；不 push。

