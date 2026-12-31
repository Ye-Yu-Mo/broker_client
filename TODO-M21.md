---
sha: 142cc76a5bb0433a72ca2d2c70aaed63f3834605
tdd: true
status: accepted
---

# TODO-M21: 第二波代码自查 P1 最小修复（BC-1/BC-2/BC-3/BC-5/BC-6/BC-7；broker_client）

> 对应 PLAN：`PLAN.md` §5/§6 M21　状态：**已验收/已提交**（lane commit `6db2e19` → merge `9f31c1a`；approval `ap-mybwirhe-d9a871`；TDD red E1 → green E2–E7 → verify E8–E16 全 rc=0；Linus 🟢；详见 §收口记录）
> 流程（TDD，已完成）：test red → plan 审 red → todo green → test verify → plan accept → commit
> 程序阶段：P1　事实基准：2027-01-01 canonical `66c33c5`（`release/v0.4.1`；crate 0.5.0 已发布，M1–M20 已验收/已提交）
> 决策依据：Proxy 2027-01-01 01:2x CST 裁定（BC-5/BC-6 升 P1 并入本批；BC-3 顺手修；BC-7 小则并入；只合源码不发布 0.5.1；BC-12/13 CI 门禁另立小 M 排后）+ broker-main 同意（回复 msg_c9ec31557eca）。
> 依据文件：只读审查报告 `/tmp/broker-code-review-20270101/broker_client_protocols.md`（BC-1..BC-7；每项已经 plan 对源码/服务端只读复核，结论见 §0）。
> 执行者：TDD lane `test@broker_client/M21`（red）→ `todo@broker_client/M21`（green）；验收：`plan@broker_client`
> 边界：仅本仓源码/测试/文档；**不改 `stock_broker_a_server` / `stock_broker_tw_server` / 他仓**；不改版本（仍 0.5.0）/CHANGELOG/Cargo.toml/Cargo.lock/依赖/features；
> 不发布 crates.io / 不 tag / 不 push / 不部署 / 不 ssh / 不接真钱 / 不打印凭证；编辑只用 Edit/apply_patch（根 `CLAUDE.md` §6.15）；
> cargo 前持 `/Users/jasxu/Documents/trade_system/.workflow/runtime/tmp/build.lock`（mkdir+trap），df ≥ 15Gi，非 release，不新建 target，
> 共享 `CARGO_TARGET_DIR=/Users/jasxu/Documents/trade_system/target`；**编译/测试前先 `touch` 本 lane 的改动源文件**（防共享 target 串旧产物）；所有检查保留真实 rc。

## 0. 复核结论（plan 2027-01-01 只读核对；实现以本节事实为准）

| 编号 | 原判 | plan 复核 | 证据（文件:行） | 是否影响已发 0.5.0 / 现网 |
|---|---|---|---|---|
| BC-1 | P1 | **成立（确证缺陷）** | `src/client/a/types.rs:28`（`Cached.cached_at: Option<String>`）、`:57-60`（只 `as_str()`）、`:2016`、`:2117-2120`（`AEvent::QueryCacheHit` 同）；服务端发数值：`stock_broker_a_server/src/api/http.rs:1086-1089`（`json!(cached_at)`，`cached_at: Option<u64>`）、`:1131-1137`（positions）、`:1337-1344`（orders）、`src/engine/events.rs:145-155`（`query_cache_hit` 的 `"cached_at": cached_at`）；服务端单测 `tests/ws_event_test.rs:32` 断言 `cached_at == 123` | 0.5.0 已发：真实降级缓存响应 `from_cache=true` 但 `cached_at` 恒 `None`；`BrokerAAccountView.as_of`（`a/mod.rs:749`）与 `QueryCacheHit.cached_at` 同；`from_cache` 仍 true，不误判新鲜，只是元数据丢失。下游 `ft_slicing/src/broker/adapter.rs:481-510`、`ex_monitor/tests/contract_broker_responses_test.rs:161` 用 `.as_deref()` 且 `ft_slicing/src/broker/types.rs:225` 为 `Option<String>` → **类型保持 `Option<String>`**，数值按十进制字符串归一 |
| BC-2 | P1 风险 | **成立** | `src/client/a/ws.rs:96-98` `connect_async` 无 timeout；`:124-166` 读循环无 idle 判定；`a_server/src/api/ws.rs:59-98` 只在广播事件时 `send`，仅应答 text `"ping"` → text `"pong"`（`:84-90`），无主动心跳；`stock_broker_tw_server/src/stock_broker_tw/api/ws.py:118` 连接后发 `welcome`、`:124-128` `_heartbeat` 每 30s `{"type":"heartbeat","message":"pong"}`、`:131-145` 服务端只 `receive_text` 忽略客户端消息；`src/client/tw/ws.rs:95-97`、`:126-186` 同样无 connect timeout/read idle | 0.5.0 已发：半开隧道（无 FIN/RST）时 `connect_async` 或 `ws.next()` 永久 `Pending`，`AEventStream`/`TwEventStream` 永不产生 `_connect_error`/`_stream_terminated`、永不重连；A 股链经 leaf 反向隧道暴露，静默失聪。TW 30s 心跳只在客户端有读超时才能兜底，当前也没有。本轮只改 broker_client；a_server 服务端心跳如需要另立小 M 报 broker-main |
| BC-3 | P2→顺手修 | **部分成立（降级为一致性缺陷）** | `a/ws.rs:88-94`、`tw/ws.rs:87-93` 硬编码 `Authorization: Bearer` 忽略 `config.auth_method`；`config.rs:20-23`、`auth.rs:15-30` 已有 `auth_method` + `header_name()/header_value()`；`http.rs:189-194` HTTP 已按 `auth_method` 发送。**A 服务端 `src/api/ws.rs:43-57` `ws_authorized` 同时接受 `Authorization: Bearer` 与 `x-auth-token`**（还有 query token）→ 报告「XAuthToken 配置下 WS 仍发 Bearer → 401」对 A 服务端**不成立**；TW 服务端 `ws.py:131-140` 与 `http.py:303-317`（`HTTPBearer`）**只认 `Authorization: Bearer`** | 现网无 401 故障；属配置一致性缺口（WS 忽略 `ClientConfig.auth_method`，与其他 HTTP 路径不同源）。修后 A/TW WS 统一 `config.auth_method`；TW 文档注明服务端只认 Bearer（XAuthToken 对 TW 无效，与 HTTP 层一致） |
| BC-5 | P2→**升 P1** | **成立（契约矛盾；现网未触发）** | `src/http.rs:26-31` 用 `reqwest::Client::new()`；reqwest 0.12.28 默认 retry 策略：`~/.cargo/registry/src/*/reqwest-0.12.28/src/retry.rs:196-197`（`Classifier::ProtocolNacks`, `max_retries_per_request: 2`）；`retry.rs:270-315` `is_retryable_error` 仅在启用 `http2`/`http3` feature 时对 h2 `GOAWAY(NO_ERROR)`/`REFUSED_STREAM` 返回 true（HTTP/1.1 恒 false）；`src/http.rs:36-41` `single_hop` 已显式 `.retry(retry::never())` | 0.5.0 已发：写 POST 在 HTTP/2（HTTPS/网关）遇到协议 NACK 时可能被 reqwest 内部重放（最多 2 次），与 `HttpClient`「writes never retried」契约矛盾；当前 A/TW/FT 生产端点均为明文 HTTP/1.1 → **未观察到重放**，属潜在重复下单风险口。修复：共享 client 统一 `.retry(reqwest::retry::never())` |
| BC-6 | P2→**升 P1** | **成立** | `src/http.rs:26-31` 用默认 redirect 策略（reqwest `redirect.rs:160-163` `Policy::limited(10)`，307/308 保留方法与 body）；`a/mod.rs:180-186` `a_post` → `self.http`；live 写 `submit_order`（`:368-385`）、`cancel_order`（`:575-590`）、`replace_order`（`:599-625`）均走 `a_post`，只有 resting/sync 用 `resting_http()`（`:188-190`，`single_hop`） | 0.5.0 已发：若 `base_url` 指向的端点被中间人/代理返回 307/308，带真实订单的 POST body 会被原样重放到 `Location`；当前本地直连不回 307 → 未观察到，属潜在重复下单风险口。修复：`HttpClient::new` 与 `single_hop` 共用同一 single-hop builder（`redirect::Policy::none()` + `retry::never()`），所有读写请求不跟随重定向 |
| BC-7 | P2 | **成立** | `a/types.rs:1738-1747` `ReplaceRequest::validate` 只查 `is_some()`；`a/mod.rs:368-385` live `submit_order` 只查 mock+dry 互斥 / mock_only / live gate，无 price/quantity/id/symbol 校验；`a/mod.rs:529-568` `validated_mock_request` 已校验 coid/symbol 非空、price finite>0、quantity>0 | 0.5.0 已发：`ReplaceRequest::price(id, f64::NAN, ..)` / 负价 / 负量、live `submit_order` 的 NaN/负价/零量会发到服务端（serde_json 把非有限 f64 写成 `null`）；服务端会拒绝但客户端未在零 HTTP 前拦截。修复：抽共享 helper，mock/live submit 与 replace 同源校验；不改既有合法请求字节 |

不影响 P2 backlog（本 M **不做**、不改不排期，只在 PLAN/收口备注列清单）：BC-4（TW ws resubscribe 首个失败即 break + 毒化锁）、BC-8（FT typed 校验）、BC-9（FT 统一层丢 quantity_e8）、BC-10（TW→BrokerEvent 重新序列化改写 wire 负载）、BC-11（统一层无 UnifiedOrderState / TW/FT `is_final` 恒 None）、BC-14（错误码大小写/下划线归一 & TW 200 信封 code）；BC-12/BC-13 属 `trading_protocol` CI 门禁，Proxy 另派小 M。

## 0.1 影响文件

- **影响文件**:
  - `src/client/a/types.rs`
  - `src/client/a/mod.rs`
  - `src/client/a/ws.rs`
  - `src/client/a/ws_test.rs`
  - `src/client/tw/ws.rs`
  - `src/client/tw/ws_test.rs`
  - `src/http.rs`
  - `tests/m21_p1_fixes.rs`
  - `docs/a-client-api.md`
  - `docs/tw-client-api.md`
  - `docs/index.md`
  - `PLAN.md`
  - `TODO-M21.md`
- **测试命令**：`cargo test --locked --all-features --test m21_p1_fixes`
- **回归命令**（持 build.lock，真实 rc；clippy 用 `+1.89.0`，默认 1.101.0 在预存 `src/client/ft/mod.rs:508` 有 `clippy::manual_range_patterns`，不得为此改 `src/client/ft/**`）：
  `cargo test --locked --all-features && cargo test --locked && cargo +1.89.0 clippy --locked --all-targets --all-features -- -D warnings && cargo fmt -p broker_client -- --check`
- **新增测试文件说明**：
  - `tests/m21_p1_fixes.rs`：集成测试（公开 API 可得的部分：BC-1、BC-2 connect timeout/`_connect_error`（原始 TCP accept 后不回包，不需 tungstenite）、BC-5 h1 单次连接护栏、BC-6、BC-7）；其中 WS 用例以 `#![cfg(feature = "ws")]` 或模块级 `#[cfg(feature = "ws")]` 门控（默认 features 不含 `ws`，`cargo test --locked` 下为 0 用例；`--all-features` 全跑）。
  - `src/client/a/ws_test.rs` / `src/client/tw/ws_test.rs`：单元测试（需访问私有 `connect`、`run_event_loop_with_timings` 与 `tokio_tungstenite::accept_hdr_async`），由 test 角色在 red 阶段写（ACL 允许 `**/*_test.*`），由 todo 在 green 阶段在 `ws.rs` 加 `#[cfg(test)] #[path = "ws_test.rs"] mod ws_test;` 接入（不修改测试文件内容）；测试文件 hash 进 handoff。

## 1. 任务（TDD：test red → plan 审 red → todo green → test verify）

### T1 — BC-1：`cached_at` 兼容数值 + 字符串（`src/client/a/types.rs`）

- 新增私有 helper（`types.rs` 内）：
  - `fn parse_cached_at(value: Option<&Value>) -> Option<String>`：
    - `Value::String(s)` → `Some(s.clone())`（旧/异常格式原样保留，含 ISO-8601 字符串，不改既有契约）；
    - `Value::Number(n)` → `n.as_u64().map(|v| v.to_string()).or_else(|| n.as_i64().map(|v| v.to_string()))`（epoch-ms 数值归一为十进制字符串；非整数/浮点 → `None`）；
    - 其它（`null`/缺失/bool/对象/数组）→ `None`。
- `Cached<T>::deserialize`（`:57-60`）改用 `parse_cached_at(value.get("cached_at"))`；`AEvent::QueryCacheHit`（`:2117-2120`）改用 `parse_cached_at(data.get("cached_at"))`。
- **类型保持 `Option<String>` 不变**（`Cached.cached_at`、`AEvent::QueryCacheHit.cached_at`、`types::Account.cached_at`、`BrokerEvent::QueryCacheHit.cached_at`、`BrokerAAccountView.as_of`）——不破 0.5.0 已发 API 与下游 `.as_deref()`。
- 更新 `Cached.cached_at` / `AEvent::QueryCacheHit.cached_at` 文档注释：服务端发 epoch-ms JSON number，客户端归一为十进制字符串；字符串原样保留。
- 回归测试（写入 `tests/m21_p1_fixes.rs`，真实 a_server 响应样本）：
  - `/v1/account` 平铺降级样本 `{"account":"A1","total_asset":100000.0,"cash_balance":5000.0,"total_market_value":95000.0,"from_cache":true,"cached_at":1766400000000}` → `Cached<AccountFunds>`：`from_cache==true`、`cached_at==Some("1766400000000")`、`data.account==Some("A1")`；`"cached_at":null` → `None`；
  - `/v1/positions` 包装降级样本 `{"data":[{"symbol":"512100","total":100.0,"available":100.0,"cost":3.3,"current_price":3.4}],"from_cache":true,"stale":false,"cached_at":1766400000000}` → `Cached<Vec<Position>>`：`cached_at==Some("1766400000000")`、`stale==Some(false)`、行解析正常；
  - `/v1/orders` 包装降级样本 `{"data":[{"client_order_id":"C1","status":"Working"}],"from_cache":true,"stale":true,"cached_at":1766400000000}` → `Cached<Vec<Order>>`：`cached_at==Some("1766400000000")`、`stale==Some(true)`；
  - 旧字符串格式仍可解析：`"cached_at":"1766400000000"` → `Some("1766400000000")`；`"cached_at":"2026-08-28T10:00:00Z"` → 原样 `Some("2026-08-28T10:00:00Z")`；
  - `AEvent`（WS 真实 `query.cache_hit` 事件样本）：`{"type":"query.cache_hit","timestamp_ms":1766400000123,"data":{"path":"/v1/account","request_id":null,"cached_at":1766400000000,"reason":"live_query_failed"}}` → `AEvent::QueryCacheHit { from_cache:false, cached_at: Some("1766400000000"), data, timestamp_ms: Some(1766400000123) }`，且 `data["cached_at"]==1766400000000`（raw 保留）；转 `BrokerEvent::QueryCacheHit` 同值；旧字符串样本仍可解析；
  - wiremock 端到端：`GET /v1/account` + `GET /v1/positions` 返回数值 `cached_at` → `AClient::live_account_view()` 的 `as_of==Some("1766400000000")`；`BrokerClient::account(&a)` 的统一 `Account.cached_at==Some("1766400000000")`。
- 既有单测 `cached_preserves_stale_flag`（`a/types.rs:3033-3040` 用 `"cached_at": 1` 未断言）可补断言 `Some("1")`（可选，不强制）。

### T2 — BC-2：A 侧 WS 建连超时 + text ping keepalive + 读空闲超时（`src/client/a/ws.rs`）

- 常量（模块私有，单元测试可见）：`const WS_PING_INTERVAL: Duration = Duration::from_secs(15);`、`const WS_READ_IDLE_TIMEOUT: Duration = Duration::from_secs(30);`（= 2 × ping 周期；报告口径「连续 2 个周期无任何帧」）。
- `connect()`（`:83-100`）：
  - `connect_async(request)` 外包 `tokio::time::timeout(client.config().timeout, ...)`：超时 → `Err(Error::Timeout)`（复用既有 `Error::Timeout`，`Display == "request timed out"`）；内层 tungstenite error 仍 `Error::WebSocket(e.to_string())`。
  - BC-3 同文件改（见 T4）。
- `AWebSocket` 增加内部活性字段：`last_frame_at: std::time::Instant`（connect 成功时 `Instant::now()`）与 `frames_received: u64`（初值 0）。`impl Stream for AWebSocket` 的 `poll_next`：
  - 任何 `Poll::Ready(Some(Ok(_)))` 帧（Text / Ping / Pong / Binary / Close 除外 Close 直接走 None 语义）先更新 `last_frame_at = Instant::now()` 并 `frames_received += 1`；
  - **Text 内容恰为 `"pong"` 时 `continue`**（服务端对 text `"ping"` 的应答，不是业务事件；不得作为 `_malformed` 转发给下游）；
  - 其它行为不变（Text → `parse_event`；Ping/Pong/其它帧 continue；Close/Err/None → `None`）。
  - 提供 `pub(crate) fn last_frame_at(&self) -> std::time::Instant` 与 `pub(crate) fn frames_received(&self) -> u64`（供事件循环/测试）。
- 事件循环：`run_event_loop(client, tx)` 保留签名，调用 `run_event_loop_with_timings(client, tx, WS_PING_INTERVAL, WS_READ_IDLE_TIMEOUT)`；新增 `pub(crate) async fn run_event_loop_with_timings(client: AClient, tx: mpsc::Sender<AEvent>, ping_interval: Duration, read_idle_timeout: Duration)`（单元测试可注入毫秒级时间）：
  - 外层重连循环保持既有语义：`connect` 失败 → `_connect_error`（Unknown，data=err.to_string()）；`max_attempts > 0 && attempt >= max_attempts` → `_stream_terminated` + return；`attempt += 1`；每次重连前 `sleep(base_backoff_ms * attempt)`；`tx.send` 失败 → return。
  - 连接成功后进入 `tokio::select!` 内层循环（三支）：
    1. `ws.next()`：`Some(event)` → `attempt = 0`；把 idle deadline 重置为 `ws.last_frame_at() + read_idle_timeout`；`tx.send(event)` 失败 → return；`None` → break 内层（触发重连，行为同旧）。
    2. ping tick：`tokio::time::interval_at(Instant::now() + ping_interval, ping_interval)` + `MissedTickBehavior::Delay`；每次发 text `"ping"`（`ws.send_text("ping")`，外包 `tokio::time::timeout(read_idle_timeout, ...)` 防写阻塞）；发送失败或超时 → 发 `_connect_error`（Unknown，data=err.to_string() 或超时说明）→ break 内层（重连）。
    3. read-idle deadline：`tokio::time::sleep(read_idle_timeout)` 初始值，被分支 1/2 的帧活动更新；deadline 到点时计算 `next = ws.last_frame_at() + read_idle_timeout`，若 `next > now` 则 `reset(next)`（说明期间收到过帧，如 pong）并（若 `frames_received` 增加）`attempt = 0`；否则发 **`AEvent::Unknown { type_name: "_idle_timeout", data: Value::String(format!("no WebSocket frame received for {} ms", read_idle_timeout.as_millis())), timestamp_ms: None }`** → break 内层（走外层重连/attempt/backoff）。
  - 新增事件名 `_idle_timeout` 为 `AEvent::Unknown` / `BrokerEvent::Unknown` 的 `type_name`（additive，不改枚举/既有事件名/类型；A 事件转统一 `BrokerEvent` 原样保留 `type_name`）；文档化到 `docs/a-client-api.md`（T8/plan docs 已写，todo 不改文档除非发现不一致先问 plan）。
  - 不改 `max_attempts == 0` 无限重连语义、不改 `attempt` 仅在有证据时归零的精神（收到任何帧含 pong 即证明连接可用 → 允许归零）。
  - `AWebSocket` 公开行为（`connect_ws()` 单连接 Stream）：仅增 pong 过滤与活性字段；不主动发 ping（keepalive 只在 `event_stream` 循环）。
- 测试：
  - `tests/m21_p1_fixes.rs`（公开 API，`#[cfg(feature = "ws")]`）：
    - `a_connect_ws_times_out_when_server_never_answers_handshake`：`TcpListener` accept 后持有连接不回任何字节；client `ClientConfig::new(format!("http://{addr}")).timeout(Duration::from_millis(80))`；`tokio::time::timeout(Duration::from_secs(2), client.connect_ws()).await` → `Ok(Err(Error::Timeout))`（修复前永久挂 → 外层 2s 超时 panic → red）；
    - `a_event_stream_emits_connect_error_and_terminates_when_handshake_hangs`：同上 config `timeout(80ms).ws_max_reconnect_attempts(1).ws_base_backoff_ms(1)`；`event_stream()` 前两个事件依次为 `Unknown{type_name:"_connect_error"}`（data 为 `"request timed out"`）、`Unknown{type_name:"_stream_terminated"}`（修复前挂死 → red）。
  - `src/client/a/ws_test.rs`（单元测试，`#[cfg(feature = "ws")]` 由模块挂载处决定；时间注入用 `run_event_loop_with_timings`）：
    - `pong_replies_keep_connection_alive_and_are_not_forwarded`：mock 服务（`accept_async`）循环读客户端帧，收到 text `"ping"` 回 text `"pong"`；连续应答 6 次（每 ~20ms 一次）后推送 `{"type":"order.updated","data":{"seq":1}}`；`ping_interval=20ms, read_idle_timeout=80ms`；断言收到事件首条为 `OrderUpdated`（无 `_malformed`、无 `_idle_timeout`），且服务端收到 ≥2 次 `"ping"`（修复前无 ping/无 idle 逻辑 → 服务端收不到 ping → red）；
    - `idle_timeout_emits_event_and_reconnects`：mock 服务第 1 条连接握手后不再回任何帧（不问 ping）；第 2 条连接握手后发 `order.updated{seq:2}`；client `max_attempts(5).base_backoff(1)` + `run_event_loop_with_timings(..., 20ms, 80ms)`；断言事件序列先 `Unknown{type_name:"_idle_timeout"}`（data 含 `"no WebSocket frame received"`）再 `OrderUpdated{seq:2}`。

### T3 — BC-2：TW 侧 WS 建连超时 + 读空闲超时（`src/client/tw/ws.rs`）

- 常量：`const WS_READ_IDLE_TIMEOUT: Duration = Duration::from_secs(90);`（> 2 × 服务端 30s heartbeat；`ws.py:124-128`）。
- `connect()`：`connect_async` 包 `tokio::time::timeout(client.config().timeout, ...)` → 超时 `Error::Timeout`；BC-3 同文件改（T4）。
- `TwWebSocket` 增加 `last_frame_at` / `frames_received` 同 T2；`poll_next` 对任何 `Ok(_)` 帧（Text/Ping/Pong 等，含 `heartbeat`）更新活性；事件解析/转发行为不变（`heartbeat` 仍作为 `TwEvent::Heartbeat` 事件转发，既有测试 `single_ws_connection_receives_events_in_order` 必须保持通过）。
- TW 不主动发 ping（服务端 `ws.py:131-145` 忽略客户端文本，且已有 30s 心跳）；仅靠读空闲判定。
- 事件循环：`run_event_loop(client, tx)` 调用 `run_event_loop_with_timings(client, tx, WS_READ_IDLE_TIMEOUT)`；新增 `pub(crate) async fn run_event_loop_with_timings(client: TwClient, tx: mpsc::Sender<TwEvent>, read_idle_timeout: Duration)`：
  - 连接成功后的 HTTP resubscribe 逻辑（`subscriptions` 锁/`subscribe_quotes_http`/`_resubscribe_error`）保持原样不动（BC-4 不在本 M）。
  - 内层 `tokio::select!`：`ws.next()` 事件（`attempt=0`、重置 idle deadline、转发）与 idle deadline（到点若 `last_frame_at + idle > now` reset，否则发 **`TwEvent::Unknown { type_name: "_idle_timeout", data: Value::String(format!("no WebSocket frame received for {} ms", read_idle_timeout.as_millis())) }`** → break 内层 → 外层重连/backoff/attempt）。
  - 既有 `_connect_error` / `_stream_terminated` / `_resubscribe_error` 名与语义不变。
- 测试：
  - `tests/m21_p1_fixes.rs`（公开 API，`#[cfg(feature = "ws")]`）：`tw_connect_ws_times_out_when_server_never_answers_handshake`、`tw_event_stream_emits_connect_error_and_terminates_when_handshake_hangs`（同 T2 口径，`TwClient`）。
  - `src/client/tw/ws_test.rs`（单元测试，`run_event_loop_with_timings`）：
    - `heartbeat_frames_reset_idle_timeout`：mock 服务握手后先发 `{"type":"welcome",...}`，之后每 30ms 发 `{"type":"heartbeat","message":"pong"}` 共 3 次，再发 `{"type":"order.updated","data":{"seq":7}}`；`read_idle_timeout=80ms`；断言收到 `OrderUpdated` 且过程中无 `_idle_timeout`（修复前无 idle 概念/或错误实现会误超时 → 可红）；
    - `idle_timeout_emits_event_and_reconnects`：mock 第 1 条连接握手后不回任何帧；第 2 条连接握手后发 `order.updated{seq:8}`；client `max_attempts(5).base_backoff(1)` + `run_event_loop_with_timings(..., 80ms)`；事件序列先 `Unknown{type_name:"_idle_timeout"}` 再 `OrderUpdated{seq:8}`（修复前第 1 条连接永不超时 → red）。

### T4 — BC-3：A/TW WS 鉴权复用 `ClientConfig.auth_method`

- `src/client/a/ws.rs:88-94` 与 `src/client/tw/ws.rs:87-93`：token 非空时改为
  `let method = client.config().auth_method;` → `HeaderValue::from_str(&method.header_value(token))` → `request.headers_mut().insert(method.header_name(), value)`（与 `http.rs:189-194` 同源；`auth.rs:15-30` 既有 `header_name()/header_value()`）。
- 测试（写入 `src/client/{a,tw}/ws_test.rs`）：
  - `x_auth_token_config_sends_x_auth_token_header_on_ws`：mock 服务用 `tokio_tungstenite::accept_hdr_async` 捕获请求头（`Callback::on_request(&Request, Response)` 签名见 tungstenite 0.28 `handshake/server.rs:156-165`）；client `token("tok").auth_method(AuthMethod::XAuthToken)` → `connect_ws()`；断言请求头 `x-auth-token == "tok"` 且**无** `authorization`；
  - `default_bearer_config_sends_authorization_header_on_ws`：默认 `AuthMethod::Bearer` → `authorization == "Bearer tok"` 且无 `x-auth-token`（A、TW 各一份；修复前 XAuthToken 用例收到 Bearer → red）。

### T5 — BC-5：共享 `HttpClient` 关闭 reqwest 内部重试（`src/http.rs`）

- `HttpClient::new`（`:26-31`）与 `single_hop`（`:34-41`）改为共用私有 builder：
  `fn build_single_hop_client() -> reqwest::Result<reqwest::Client>`，配置 `.redirect(reqwest::redirect::Policy::none())` + `.retry(reqwest::retry::never())`；
  `new`：`Self { config, client: Self::build_single_hop_client().expect("build reqwest client") }`（与 `reqwest::Client::new()` 的 `expect` 行为一致，见 reqwest `async_impl/client.rs:2482-2484`）；
  `single_hop`：`Ok(Self { config, client: Self::build_single_hop_client()? })`（保留 `#[cfg(feature = "client-a")]` 与 `Result` 签名）。
- 文档注释更新：`HttpClient` 是 single-hop、从不跟随重定向、从不做传输层自动重试；GET 的线性重试仅由 `send_raw_inner` 自己执行（`config.retry`）；写 POST/DELETE 仅 1 次尝试。
- 测试（`tests/m21_p1_fixes.rs`）：
  - 护栏用例 `post_is_sent_once_when_server_closes_without_response`：原始 `TcpListener` 接受连接、读取请求后直接关闭不回包；`broker_client::http::HttpClient::new(ClientConfig::new(format!("http://{addr}")).retry(3))` 调用 `post_json::<Value,_>("/v1/orders", &json!({"x":1}))` → `Err`，断言服务端**只收到 1 个 TCP 连接/1 个请求**（覆盖我方重试循环；HTTP/1.1 下 reqwest 默认策略本来也不重试，故该用例非 red，仅作回归护栏）；
  - **BC-5 的 red 说明（如实记录）**：reqwest 0.12.28 的默认 `ProtocolNacks` 仅对 HTTP/2 `GOAWAY(NO_ERROR)`/`REFUSED_STREAM` 触发（`retry.rs:270-315`），离线测试无 h2/TLS dev 依赖、`HttpClient` 也不支持注入自定义 CA，无法在 wire 层构造默认策略会重放而修复后不重放的场景；BC-5 以 `cargo test/clippy` 编译验证 `.retry(reqwest::retry::never())` API + 代码审阅 + 上述护栏/既有 `post_requests_are_not_retried_on_5xx` / `delete_requests_are_not_retried_on_5xx` 为准。计划/验收记录必须如实写明该用例不是 red 驱动。

### T6 — BC-6：写端点禁重定向（统一 single-hop `HttpClient`）

- 因 T5 已把 `HttpClient::new` 与 `single_hop` 统一为 `Policy::none()` + `retry::never()`，A live 写 `submit_order`/`cancel_order`/`replace_order`（走 `a_post`→`self.http`）、mock 写、控制端点以及 TW/FT 所有端点自动不再跟随重定向；无需逐端点改调用点（`resting_http()` 保持原样）。所有 `301/302/303/307/308` 响应以 `Error::Http { status, body }` 返回。
- 文档（plan docs commit 已更新 `docs/a-client-api.md` 的 HTTP/WS 说明；todo 核对无漂移）。
- 测试（`tests/m21_p1_fixes.rs`，wiremock）：
  - `a_live_writes_never_follow_redirects`：`AClient::new(ClientConfig::new(uri).retry(0).token("t")).with_live_writes(true).with_live_approval("test-approval")`；对 `submit_order`（`POST /v1/orders`）、`cancel_order("C1", Some("x"))`（`POST /v1/orders/C1/cancel`）、`replace_order("C1", &ReplaceRequest::price("H1", 3.3, false))`（`POST /v1/orders/C1/replace`）各用 307（及 308）返回 `Location: /redirect-target`；同时 mount `/redirect-target`（POST 与 GET）返回 200 合法订单 JSON（`{"client_order_id":"C000","status":"SUBMITTED"}`）；断言调用返回 `Err(Error::Http { status, .. })`（status==307/308）且 wiremock `received_requests` 中**源路径各恰好 1 次、`/redirect-target` 0 次**（修复前 reqwest 跟随 307/308 重放 POST → 返回 Ok → red）；
  - `http_client_get_does_not_follow_redirects`：`HttpClient::new(ClientConfig::new(uri).retry(0))` `get_text("/x")` 遇 302 → `Err(Error::Http{status:302,..})` 且目标路径 0 次（锁定统一 single-hop 读行为）。

### T7 — BC-7：live 写客户端侧校验（`src/client/a/mod.rs` + `src/client/a/types.rs`）

- 抽共享 helper（`a/mod.rs` 内私有）：
  - `fn validate_order_fields(request: &OrderRequest) -> Result<()>`：依次校验（错误消息与 `validated_mock_request` 现有文案一致，避免破坏既有测试）：`client_order_id` trim 非空 → `"client_order_id must not be empty"`；`symbol` trim 非空 → `"symbol must not be empty"`；`price.is_finite() && price > 0.0` → `"price must be a finite positive number"`；`quantity > 0` → `"quantity must be positive"`。
  - `validated_mock_request`（`:529-568`）删除重复校验改为调用 `validate_order_fields(request)?`（保持 `dry_run` 拒绝与 account 校验/覆盖逻辑不变，错误顺序：coid→symbol→dry_run→price→quantity 还是 coid→symbol→price→quantity→dry_run？**保持既有测试期望**：先看 `tests/a_mock_readonly.rs` 现有用例只断言 `Err(InvalidRequest)`；但为最小行为变化，保持原顺序：coid→symbol→dry_run→price→quantity，即 helper 拆成 `validate_order_identifiers` + `validate_order_price_quantity` 或 helper 接受 dry_run 参数？简单做法：helper 校验 coid/symbol/price/quantity，`validated_mock_request` 在 helper 之前保留 `if request.dry_run` 检查——原顺序是先 coid/symbol 再 dry_run；若 dry_run 错误用例同时有合法 coid/symbol，两种顺序结果相同；保留 dry_run 检查在 helper 前也不影响现有用例。验收以既有测试全绿 + 新用例为准）。
  - `submit_order`（`:368-385`）：在既有门禁（mock+dry_run 互斥 → mock_only → live write gate）之后、发 HTTP 之前调用校验（`validate_order_fields(request)?`），对 live/mock/dry_run 统一生效，零 HTTP。
- `ReplaceRequest::validate`（`a/types.rs:1738-1747`）：保留「至少一个字段」校验（消息不变），再校验：`new_price` 为 `Some(p)` 时 `p.is_finite() && p > 0.0`，否则 `InvalidRequest("new_price must be a finite positive number")`；`new_quantity` 为 `Some(q)` 时 `q > 0`，否则 `InvalidRequest("new_quantity must be positive")`。`replace_order` 已调用 `request.validate()?`（`a/mod.rs:619` 附近）→ 零 HTTP。
- 不改 `cancel_order`（无数值字段）；不改 `OrderRequest`/`ReplaceRequest` 序列化字段（合法请求体逐字节不变，既有 1604/1655/2290 等测试保持通过）。
- 测试（`tests/m21_p1_fixes.rs`）：
  - `live_submit_order_rejects_invalid_fields_with_zero_http`：`with_live_writes(true)+with_live_approval("test-approval")` 客户端，wiremock 不挂任何 mock；逐项调用 `submit_order`：空/空白 coid、空/空白 symbol、price `0.0`/`-1.0`/`NAN`/`INFINITY`、quantity `0`/`-100` → 全部 `Err(Error::InvalidRequest(_))` 且 `server.received_requests()` 为空（修复前会发 HTTP → 得到 404 错误或挂起 → red）；
  - `replace_request_validate_rejects_non_finite_or_positive_violations`（直接 `ReplaceRequest::validate()`）：`price NAN/INFINITY/0/-1`、`quantity 0/-5` → `Err(InvalidRequest)`；合法 `price 3.3` / `quantity 200` → `Ok`；
  - `live_replace_order_rejects_invalid_price_with_zero_http`：`replace_order("C1", &ReplaceRequest::price("H1", f64::NAN, false))` 与负数量 → `Err(InvalidRequest)`，零 HTTP（修复前请求会发出且 body `new_price:null` → red）；
  - 合法回归：既有 `tests/a_mock_readonly.rs`、`tests/live_readiness.rs`、`tests/live_followup.rs`、`tests/a_mock_resting.rs` 全绿（不得放宽断言）。

### T8 — 文档与收口（plan 已在 docs commit 更新；todo/verify 核对）

- `docs/a-client-api.md`：`cached_at` 数值归一说明；HTTP 共享客户端 single-hop/禁重定向/无传输层重试；A WS connect timeout（`ClientConfig.timeout`，超时 `Error::Timeout`）、text ping 15s / 读空闲 30s、`_idle_timeout`（Unknown additive 事件）与既有 `_connect_error`/`_stream_terminated` 说明、pong 帧不透传、auth_method 复用。
- `docs/tw-client-api.md`：TW WS connect timeout、读空闲 90s（>2×30s heartbeat）、`_idle_timeout`、auth_method 复用（注明服务端只认 Bearer）、共享 HttpClient 单跳/不重试。
- `docs/index.md`：补 `TODO-M21.md` 行与 `last_verified` 更新。
- `PLAN.md`：§5 M21 行 + §6 M21 详情；P2 backlog 清单（BC-4/8/9/10/11/14；BC-12/13 属 trading_protocol 另立小 M）记入 M21 行/§6 备注，不排期。
- 若 todo 实现中发现文档与代码不一致，先 ask plan，不自行大改文档。

**不做什么**：不改 `stock_broker_a_server` / `stock_broker_tw_server` 服务端；不改版本（仍 0.5.0）/CHANGELOG/Cargo.toml/Cargo.lock/依赖/features；不发布/不 tag/不 push/不部署/不 ssh/不接真钱；不做 BC-4/8/9/10/11/12/13/14；不改既有事件名/枚举/字段类型/合法请求体字节；不改 `src/client/ft/**`、`src/error.rs`、`src/config.rs`、`src/auth.rs`（若确需改动先 ask plan 更新影响文件）。

## 验收标准

- [x] BC-1：`Cached.cached_at` 与 `AEvent::QueryCacheHit.cached_at` 同时接受 JSON number（u64/i64，归一十进制字符串）与 string（原样，含 ISO）；`null`/缺失 → `None`；字段类型仍 `Option<String>`；`live_account_view().as_of` 与统一 `Account.cached_at` 数值样本非 None；真实 a_server 样本回归用例通过
- [x] BC-2 A：WS connect 用 `config.timeout` 超时返回 `Error::Timeout`（handshake 不回包不会挂死）；event_stream 在 handshake 挂起时发 `_connect_error` 并按 `ws_max_reconnect_attempts` 发 `_stream_terminated`；健康连接每 15s 发 text `"ping"`、pong 帧不转发且重置读空闲；30s 无任何帧发 `Unknown{type_name:"_idle_timeout"}` 并重连；既有事件名/类型/顺序不变
- [x] BC-2 TW：WS connect 超时返回 `Error::Timeout`；读空闲 90s 发 `Unknown{type_name:"_idle_timeout"}` 并重连（heartbeat/welcome 帧重置空闲）；resubscribe 与既有事件名/类型不变
- [x] BC-3：A/TW WS token 头按 `ClientConfig.auth_method` 发送（Bearer → `authorization: Bearer t`；XAuthToken → `x-auth-token: t` 且无 `authorization`）；HTTP 行为不变；TW 文档注明服务端只认 Bearer
- [x] BC-5：`HttpClient::new`/`single_hop` 均使用 `redirect::Policy::none()` + `retry::never()`（编译通过 + 代码审阅）；h1 无响应单次连接护栏用例与既有 POST/DELETE 不重试用例全绿；验收记录如实说明 h2-only 无法离线 red
- [x] BC-6：A live `submit_order`/`cancel_order`/`replace_order` 遇 307/308 不跟随、返回 `Error::Http`、目标 0 请求；GET 亦不跟随（统一 single-hop）；既有 resting/sync 不重定向回归全绿
- [x] BC-7：live `submit_order` 非法 coid/symbol/price(NaN/Inf/≤0)/quantity(≤0) 零 HTTP 拒绝；`ReplaceRequest::validate` 拒绝非有限/≤0 的 `new_price`/`new_quantity`；合法请求体与既有测试不变
- [x] 定向 `cargo test --locked --all-features --test m21_p1_fixes`、全量 `cargo test --locked --all-features`、默认 `cargo test --locked`、`cargo +1.89.0 clippy --locked --all-targets --all-features -- -D warnings`、`cargo fmt -p broker_client -- --check` 全绿（真实 rc；持 build.lock；touch lane 源防共享 target 串）
- [x] 版本仍 0.5.0；未改 Cargo.toml/Cargo.lock/CHANGELOG/他仓/服务端；未 push/tag/publish/部署；`scope_check` PASS
- [x] 证据含用例名 + 真实 rc + 关键 diff 摘要；P1 回执逐条含编号/severity/文件:行/失败场景/复核结论/commit sha+TDD 证据/是否影响现网与已发结论

## 2. 证据命令（`evidence_run(M21)`）

```bash
LOCK=/Users/jasxu/Documents/trade_system/.workflow/runtime/tmp/build.lock
# 持锁 + trap + df 检查（见 PLAN §5 M21 回归命令）；编译前 touch 本 lane 改动源文件
cargo test --locked --all-features --test m21_p1_fixes
cargo test --locked --all-features
cargo test --locked
cargo +1.89.0 clippy --locked --all-targets --all-features -- -D warnings
cargo fmt -p broker_client -- --check
git diff --stat HEAD
```

## 3. 兼容性与回滚

- 兼容：BC-1 字段类型不变（`Option<String>`），仅反序列化更宽容 + 数值归一为十进制字符串；旧字符串/ISO 契约保留。BC-2 新增 `_idle_timeout` 为 `Unknown` 事件 `type_name`（additive，不改枚举/既有事件名）；connect 超时复用 `Error::Timeout`。BC-3 默认 `Bearer` 行为不变；仅 XAuthToken 配置下改为发送 `x-auth-token`。BC-5/6 读 GET 不再跟随重定向（此前无文档/测试承诺，生产端点直接服务无重定向）；写端点永不重放/重定向（安全增强）。BC-7 只拒绝此前会发出畸形/非法值的请求；合法请求字节不变。
- 回滚：revert 本 M 提交（源码/测试/文档）；不改服务端/数据/配置；无部署；0.5.0 已发布包不受影响（不发布 0.5.1，是否发布由用户/Proxy 另批）。

## 4. 交付

- 流程：plan 写 PLAN/TODO-M21 + docs → `commit_request` → broker-main 批准 → commit（plan docs）→ `test` red lane（冻结 `tests/m21_p1_fixes.rs` + `src/client/{a,tw}/ws_test.rs` hash）→ plan 审 red → `todo` green（`red_reviewed=true`；在 ws.rs 接入 `#[cfg(test)] #[path = "ws_test.rs"] mod ws_test;`）→ `test` verify → plan `milestone_accept` → `commit_request` → broker-main 批准 → commit（不 push）→ lane merge/release（由 main/plan 按流程）→ 收口回填。
- 回执：一行一条 P1（BC-1/BC-2/BC-3/BC-5/BC-6/BC-7）：编号 / severity / 文件:行 / 失败场景 / 复核结论 / 修复 commit sha + TDD 证据 / 影响面（含 0.5.0 已发影响与现网是否触发）。

## 验收记录

- 2026-12-31T18:32:26.545Z **通过** by plan — head 142cc76a (dirty)
  - 依据: LOCK=/Users/jasxu/Documents/trade_system/.workflow/runtime/tmp/build.lock; got=0; for i in $(seq 1 60); do if mkdir "$LOCK" 2>/dev/null; then got=1; break; fi; sleep 5; done; [ "$got" = 1 ] || { echo LOCK_TIMEOUT; exit 97; }; trap 'rmdir /Users/jasxu/Documents/trade_system/.workflow/runtime/tmp/build.lock 2>/dev/null' EXIT; df -h /System/Volumes/Data | tail -1; touch src/client/a/types.rs src/client/a/mod.rs src/client/a/ws.rs src/client/tw/ws.rs src/http.rs src/client/a/ws_test.rs src/client/tw/ws_test.rs tests/m21_p1_fixes.rs; CARGO_TARGET_DIR=/Users/jasxu/Documents/trade_system/target cargo test --locked --all-features --lib -- ws_test (exit 0)
  - 说明: plan 验收 M21（P1 BC-1/2/3/5/6/7）：verify E8–E16（test@broker_client/M21）全绿——E8 定向 m21_p1_fixes 19 passed；E9 --all-features 全量 lib 218（含 8 个 ws_test：A/TW auth_method、A pong keepalive、A/TW idle timeout+reconnect、TW heartbeat reset）+ 全部集成测试；E10 默认 features 全量 185 lib + m21 15 passed；E11 clippy +1.89.0 -D warnings exit 0；E12 fmt --check exit 0；E13 git diff --check exit 0；E15 默认 m21 15 passed；E16 ws_test 8 passed；E14 exit 124 为等 build.lock 的外层 300s 超时（非测试失败，E16 重跑 exit 0）。冻结 red 测试 hash 三文件与 handoff 一致未改；改动仅 5 源码 + 3 新测试 + TODO-M21 机器状态行 + 机器证据/handoff；未改文档/README/Cargo/版本(0.5.0)/CHANGELOG/他仓；scope_check PASS。Linus 视角：品味 🟢（parse_cached_at 单点归一、共享 single-hop reqwest builder 消除单跳特例、校验 helper 共享、keepalive/idle 以 last_frame_at+frames_received 表达轮询无散落特殊分支）；致命问题 无；改进方向/备注（非阻塞）：① BC-5 reqwest ProtocolNacks 仅在 HTTP/2 GOAWAY/REFUSED_STREAM 触发，离线无 h2/TLS 依赖无法构造 red，以编译+审阅+既有不重试/h1 单次连接护栏为准（已在 TODO/文档如实记录）；② 读 GET 现也不跟随重定向（统一 single-hop，生产直连端点无重定向，已文档化+测试锁定）；③ A ping 发送失败复用 _connect_error 事件名（data 说明原因，未新增事件类型）；④ BC-4/8/9/10/11/14 为 P2 backlog 未做（PLAN/TODO 已记清单）；BC-12/13 属 trading_protocol 另立小 M；⑤ ReplaceRequest order_no 空值校验未加（BC-7 范围外，记改进）。

## 收口记录（2027-01-01，plan@broker_client）

- **结论**：M21 已验收 / 已提交 / 已合入 canonical（TDD；不发布 0.5.1、不 tag、不 push、不部署、不接真钱）；仅 broker_client 源码/测试/文档；未改版本（仍 0.5.0）/CHANGELOG/Cargo.toml/Cargo.lock/他仓/服务端。
- **提交**：lane commit `6db2e199d74d03f2bd08e42899057d5d7bc8c5fa`（11 文件 +1757/-78；approval `ap-mybwirhe-d9a871`）→ canonical merge `9f31c1a88a20803f00fb96f527e0bf963d6e9078`（Merge lane broker_client-M21-a1c138）；前置 docs 立项 `142cc76`。lane `broker_client-M21-a1c138` 已 released。
- **TDD 证据**：red E1（tests/m21_p1_fixes.rs 19 tests：5 passed / 14 expected-fail，exit 101；三测试文件 hash 冻结：ws_test a `445a0231…`、tw `403ac82d…`、m21 `d580c4a2…` 全程未改）；green E2–E7 全 exit 0（E2 定向 all-features 19 passed；E3 `--all-features` 全量 lib 218 含 8 个 ws_test + 全部集成 + doc；E4 默认 features 全量 lib 185 + m21 15；E5 `+1.89.0 clippy --all-targets --all-features -- -D warnings`；E6 `fmt --check`；E7 只读核对 version 0.5.0）；verify E8–E16 全 rc=0（E8 19 passed、E9 全量 218 lib、E10 默认 185 lib、E11 clippy 0、E12 fmt 0、E13 `git diff --check` 0、E15 默认 m21 15 passed、E16 ws_test 8 passed；E14 exit 124 为等待共享 build.lock 的外层 300s 超时、非测试失败，E16 重跑 0）。
- **逐项回执**（编号 / severity / 文件:行 / 失败场景 / 复核结论 / 修复与测试 / 影响面）：
  - **BC-1** / P1 / `src/client/a/types.rs:28,57-60,2016,2117-2120`（服务端真源 `stock_broker_a_server/src/api/http.rs:1086-1089,1131-1137,1337-1344`、`src/engine/events.rs:145-155`）/ 真实 `/v1/account`、`/v1/positions`、`/v1/orders` 降级缓存响应 `cached_at` 为 epoch-ms JSON number（`Option<u64>`）→ 客户端只 `as_str` 恒 `None`，`BrokerAAccountView.as_of` 与 WS `query.cache_hit.cached_at` 同为 None / **复核成立（确证缺陷）** / 修复：`parse_cached_at`（number 整数 u64/i64→十进制串；string 原样含 ISO；float/bool/null/缺失→None），`Cached` 与 `AEvent::QueryCacheHit` 同改，类型保持 `Option<String>` 不破 0.5.0 API；测试 `t1_*` 6 用例（真实 a_server flat/wrapped/WS 样本 + legacy string/ISO + wiremock `live_account_view.as_of`/统一 `Account.cached_at`）/ 影响：0.5.0 已发仅缓存降级时 `cached_at`/`as_of` 恒 None（`from_cache` 仍 true，不误判新鲜）；现网受影响仅元数据丢失。
  - **BC-2** / P1 风险 / `src/client/a/ws.rs:96-98,124-166`、`src/client/tw/ws.rs:95-97,126-186`（A 服务端 `stock_broker_a_server/src/api/ws.rs:59-98` 无主动帧、仅 text ping→pong；TW `stock_broker_tw_server/src/stock_broker_tw/api/ws.py:118,124-145` 30s heartbeat）/ 半开隧道（无 FIN/RST）→ `connect_async` 或 `ws.next()` 永久 Pending，永不 `_connect_error`/`_stream_terminated`、永不重连 / **复核成立** / 修复：connect 包 `tokio::time::timeout(config.timeout)`→`Error::Timeout`；A `WS_PING_INTERVAL=15s`/`WS_READ_IDLE_TIMEOUT=30s`（text `"ping"`，过滤 text `"pong"` 不转发，任何帧刷新 `last_frame_at`）；TW `WS_READ_IDLE_TIMEOUT=90s`（>2×30s 心跳，不主动 ping）；超时发 additive `Unknown{type_name:"_idle_timeout", data:"no WebSocket frame received for N ms"}` 并走既有重连/backoff；新增 `run_event_loop_with_timings` 可注入毫秒级时间；test：集成 4 用例（A/TW connect 超时、event_stream `_connect_error`→`_stream_terminated`）+ 单元 4 用例（A pong keepalive 不转发、A/TW idle_timeout+reconnect、TW heartbeat 重置）；不改 a_server / 影响：0.5.0 已发静默失聪风险；现网 A 股链经 leaf 隧道，未观察到挂死事件记录；事件名/枚举兼容（仅新增 `_idle_timeout` Unknown type_name，已文档化）。
  - **BC-3** / P2→顺手修 / `src/client/a/ws.rs:88-94`、`src/client/tw/ws.rs:87-93`（`config.rs:20-23`、`auth.rs:15-30`、`http.rs:189-194`；A 服务端 `ws.rs:43-57` 同时接受 Bearer 与 x-auth-token；TW 服务端 `ws.py:131-140` + `http.py:303-317` 只认 Bearer）/ XAuthToken 配置下 WS 仍发 Bearer / **部分成立（降级为配置一致性缺陷；报告「A 发 Bearer → 401」对 A 服务端不成立）** / 修复：A/TW WS 头改由 `config.auth_method.header_name()/header_value(token)` 生成；TW 文档注明服务端只认 Bearer（XAuthToken 对 TW 无效与 HTTP 层一致）；测试 a/tw `x_auth_token_config_sends_x_auth_token_header_on_ws` + `default_bearer_config_sends_authorization_header_on_ws` / 影响：现网无 401；默认 Bearer 行为不变。
  - **BC-5** / P2→**升 P1** / `src/http.rs:26-31`（reqwest 0.12.28 `retry.rs:196-197` 默认 `ProtocolNacks` max 2；`retry.rs:270-315` 仅 h2 `GOAWAY(NO_ERROR)`/`REFUSED_STREAM` 可重试；`http.rs:36-41` single_hop 原已 never）/ 写 POST/DELETE 在 HTTP/2 协议 NACK 时可能被 reqwest 内部重放（≤2 次），与「writes never retried」契约矛盾 / **复核成立（契约矛盾；现网未触发）** / 修复：`build_single_hop_client()` `.retry(reqwest::retry::never())` 被 `HttpClient::new` 与 `single_hop` 共用；test：h1 无响应单次连接护栏 `post_is_sent_once_when_server_closes_without_response` + 既有 `post_requests_are_not_retried_on_5xx`/`delete_requests_are_not_retried_on_5xx`；**h2-only 离线无法 red**（无 h2/TLS 依赖、无法注入 CA），以编译+审阅+护栏为准 / 影响：0.5.0 已发潜在重复下单风险需 HTTP/2 网关条件；当前 A/TW/FT 生产端点均明文 HTTP/1.1 → 未观察到重放；已知取舍：`build_single_hop_client().expect(...)` 保留构建期 panic 点（与 `Client::new` 同；broker-main nit，已记 PLAN §6）。
  - **BC-6** / P2→**升 P1** / `src/http.rs:26-31`、`src/client/a/mod.rs:180-186,368-385,575-590,599-625`（reqwest `redirect.rs:160-163` 默认 `limited(10)`；仅 resting/sync 用 single_hop）/ live `submit_order`/`cancel_order`/`replace_order` 走默认 client，若 `base_url` 被中间人/代理返回 307/308 会携带真实订单 body 重放到 `Location` / **复核成立** / 修复：`HttpClient::new` 与 `single_hop` 共用 `redirect::Policy::none()` + `retry::never()`（统一 single-hop，所有读写 3xx → `Error::Http`）；test：`a_live_writes_never_follow_redirects`（3 写端点 × 307/308，源路径各 1 次、目标 0 次）+ `http_client_get_does_not_follow_redirects`（302）+ 既有 resting/sync 不重定向回归 / 影响：0.5.0 已发潜在重复下单风险（需 307/308 条件，现网直连未见）；读 GET 不再跟随重定向（行为收紧，已文档化）；写请求永不重放/重定向。
  - **BC-7** / P2（小并入）/ `src/client/a/types.rs:1738-1747`、`src/client/a/mod.rs:368-385,529-568` / live `submit_order` 零字段校验（NaN/负价/零量会发到服务端，serde_json 把非有限 f64 写成 null）、`ReplaceRequest::validate` 仅 `is_some()` / **复核成立** / 修复：抽 `validate_order_identifiers`（coid/symbol 非空）+ `validate_order_price_quantity`（price finite>0、quantity>0）供 `validated_mock_request` 与 `submit_order`（live/mock/dry 在既有门禁后）复用；`ReplaceRequest::validate` 校验 `new_price` finite>0、`new_quantity`>0；全部 `Error::InvalidRequest` 零 HTTP；test：live submit 10 类非法输入零 HTTP、`ReplaceRequest::validate` 8 类非法 + 合法、live replace 非法零 HTTP + 既有合法请求体回归全绿 / 影响：0.5.0 已发此前非法值会发 HTTP 由服务端拒；修复后客户端零 HTTP 拒绝；合法请求字节不变。
- **文档**：`docs/a-client-api.md`、`docs/tw-client-api.md`、`docs/index.md` 已同步（M21 立项 docs `142cc76`；本收口仅更新 PLAN/TODO-M21/docs/index 与 a/tw 头部代码基线 `9f31c1a`）；README 状态行由 broker-main Edit+commit。
- **验收**：plan `milestone_accept(repo="broker_client", milestone="M21")` 通过（verify E8–E16 全绿后）；Linus 视角：品味 🟢；致命问题 无；改进方向见 PLAN §6 M21 验收/收口备注（build_single_hop_client expect 取舍、GET 不跟随重定向口径、P2 backlog、`_connect_error` 复用、order_no 校验）。
- **回执**：已随本收口 commit 报 broker-main（转 Proxy + audit-main；audit draw `20261231T174537Z-162486` 待 M21 合入后一次性 resolve）。

