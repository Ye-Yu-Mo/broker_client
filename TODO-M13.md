---
sha: 7258edad6c29f279e1c791c79dc29175cd478357
status: accepted
tdd: true
---

# TODO-M13 A 股 DCA M88 模拟驻留订单客户端

> **SUPERSEDED（历史归档，2026-12-31 M20 标注）**：本里程碑已验收/已提交；本文件仅作历史记录（内容不删改），现行里程碑进展见 [PLAN.md](PLAN.md) 与 [docs/index.md](docs/index.md)。

> 对应 PLAN M13。实现基线 `7258edad6c29f279e1c791c79dc29175cd478357`，crate 0.5.0。
> 契约基线 stock_broker_a_server M17 `3029b0f645435f56a1d584d6822b0df310ecc1ce`，合入 `534871f7a7cdfc7abf9eadba4b020bd539ae2496`。
> 本地 wiremock/fixture，验收由 plan 负责。canonical 未提交源码和 M12 E1 由原所有者保留。

## 0. 范围

- 保留 M12 E1 已验证的 `AClient::submit_resting_mock_order(account, request, parent_id, daily_max_quantity) -> Result<Order>`。green worker 仅在隔离 lane 重放 canonical 的 `src/client/a/mod.rs` diff，核对 HEAD 及补丁结果的 Git blob `b76848860dce12ce5933f39f2534232dcc38542f`，再作 M13 增量。E1 是 dirty 基线证据，M13 独立重验。canonical 源码、index 和 `docs/evidence/M12.jsonl` 保留原样。
- 三个 M13 入口都要求 `with_mock_only(true)` 及显式有效账户名，以零 HTTP 拒绝无门禁、空白、格式无效的账户。M88 采用专用模拟账户，例如 `dca`，并拒绝服务端保留名 `default`。既有 AClient 入口的默认账户、HTTP 格式、状态和门禁语义沿用原有行为。
- 沿用 `POST /v1/orders` 的 M17 请求。沿用 E1 将出站请求固定为 `mock=true, dry_run=false, mock_execution=resting`，以显式账户覆盖泛用订单输入的账户，校验 COID、标的、正价正量、parent 和 cap。服务端查重回放可返回已有订单，测试覆盖响应为 real/dry-run、非驻留或 COID/标的/parent 不符时拒收；M17 submit 回执省略 account，账户归属由服务端同键校验，并可经显式账户 typed GET 确认。给既有 `Order` 增加类型化状态/成交 accessor 时保留旧 wire 解析、公开字段和 `extra`。
- 新增 `AClient::get_resting_mock_order(account, client_order_id) -> Result<RestingMockOrder>`。复用 `GET /v1/orders/{encoded_id}`，只读，无写请求。要求精确匹配 COID、显式账户、`mock=true`、`dry_run=false`、`mock_execution=resting`。拒绝缺失 scope、real、legacy immediate、其他账户和未知状态；保留 404 及 HTTP/API/解码错误语义。拒绝空 COID、可能造成路径归一化的特殊段。
- 新增 `AClient::match_resting_mock_orders(account, symbol, max_fill_quantity: Option<f64>) -> Result<Vec<RestingMockOrder>>`。只调用 `POST /v1/mock/match`，总是发送显式具名账户和非空标的，数量上限可选，指定时必须为有限正数。M17 按账户＋标的挂单集合撮合，每单每 pass 应用上限。合法空 `orders` 是零变更。拒绝响应中的跨账户/标的、real、非驻留或字段不完整订单。保持 POST 单次发送，禁止 M13 请求跟随重定向，尤其不能让 POST 跳到泛用写端点。
- 类型覆盖 `Working`、`PartiallyFilled`、`Confirmed`、`Cancelled`、终态标志、累计量、parent、逐笔 `seq/price/quantity/filled_at_ms`。核对真实 M17 省略空 fills 的格式，按 wire 数值类型解码，单次 scope 错误不暴露错误归因的订单。
- 撤单依赖服务端在同一订单锁内先验证目标 COID 的 `mock=true`、`mock_execution=resting` 和期望账户，再执行撤单。M17 共用 `POST /v1/orders/{id}/cancel` 没有此契约。保留泛用 cancel 在 mock-only 门下零 HTTP 拒绝，不添加先 GET 再调用该写端点的路径。此阻塞和所需服务端契约纳入交付说明。
- 范围限于本库 A 股模拟入口、测试、API 文档；Cargo 版本/依赖/lock、A/TW/Ft 旧入口、他仓文件、服务端、ft_slicing 0.4.2 pin 均保持现状。交付停在本地 lane，合并与下游由 main 审阅，禁止 push/tag/publish/部署。

### 0.1 影响文件

- **影响文件**:
  - `src/client/a/mod.rs`
  - `src/client/a/types.rs`
  - `src/http.rs`
  - `tests/a_mock_resting.rs`
  - `docs/a-client-api.md`

`tests/a_mock_resting.rs` 以 `#![cfg(feature = "client-a")]` 限定，Cargo 自动发现，无需改 manifest。PLAN、TODO 与里程碑证据按工作流维护。

## 1. 任务

- [x] red 在原 lane 核对并保留 13 个 M17 用例。E1 因缺少三个 M13 API 退出 101，测试快照见 `docs/milestones/M13/handoff.md`。
- [x] green 核验并重放 M12 E1，落地三个 M13 入口。E5 专项 13/13，E6–E10 记录完整回归、静态检查和工作区边界。E4 中旧 Ft 回环用例收到代理 502，E6 设置 `NO_PROXY` 和 `no_proxy` 为 `127.0.0.1,localhost,::1` 后通过。
- [x] verify 独立复验见 E11–E14。E14 专项 13/13、全特性 356/356，Clippy、格式及 diff 检查均通过。E12 的 Python 缺少 `tomllib`，E13 用现有命令复核了同一批指纹、证据和版本约束。

## 验收标准

- [x] mock-only gate 关闭以及非法/缺省 scope、空标的、非法可选数量上限、无效 parent/cap 均零 HTTP。泛用非模拟下单、撤单、改单原有 mock-only 拒绝回归全绿。
- [x] 真实 M17 受理/回读/撮合成功和错误 wire fixture 通过。受理严格 mock，回读仅 GET，撮合只为具名模拟账户＋显式标的，POST 不重试、不重定向；跨 scope 和 malformed 回执 fail closed。
- [x] 协议覆盖 Working、部分成交、成交终态及只读的撤单终态，核对累计量和逐笔成交序号。明确记录当前取消写接口阻塞。
- [x] red → green → verify 证据齐备；`scope_check` PASS；canonical 验证仍为原始源码 blob 及 M12 evidence。
- [x] 校验 crate 0.5.0、锁文件和独立 checkout 的复现命令 `cargo test --offline --locked --features client-a --test a_mock_resting`。

## 本地交付

用户批准提交后，从原 lane 报告完整提交 SHA。消费者如需试用，可在隔离 fixture 中以确切 checkout 为 path dependency，并使用独立 lock。ft_slicing canonical 保留 crates.io 0.4.2 版本约束。

## 4. 证据命令

```sh
cargo test --offline --locked --features client-a --test a_mock_resting
cargo test --offline --locked --all-features
cargo clippy --offline --locked --all-targets --all-features -- -D warnings
cargo fmt --all -- --check
git diff --check
```

工作流记录 red/green/verify 证据。若离线依赖缓存、独立 workspace 或基线 lint 有问题，先记录实际失败及影响，与 plan 确认恢复方式。

## 验收记录

- 2026-12-26T13:45:55.902Z **通过** by plan — head 7258edad (dirty)
  - 依据: export NO_PROXY=127.0.0.1,localhost,::1 no_proxy=127.0.0.1,localhost,::1; result=0; for check in 'cargo test --quiet --offline --locked --features client-a --test a_mock_resting' 'cargo test --quiet --offline --locked --all-features' 'cargo clippy --offline --locked --all-targets --all-features -- -D warnings' 'cargo fmt --all -- --check' 'git diff --check' 'git diff --cached --check'; do printf '\n>>> %s\n' "$check"; sh -c "$check"; code=$?; printf 'exit=%s\n' "$code"; if [ "$code" -ne 0 ]; then result=1; fi; done; exit "$result" (exit 0)
  - 说明: 原 lane broker_client-M13-fb1bc7 通过。E1 为预期缺 API 红灯；E5–E10 为实现与回归；E13 核对 canonical 补丁/M12 证据、冻结测试、Cargo 与下游 0.4.2 pin；E14 独立复验专项 13/13、全特性 356/356，Clippy、fmt、diff 均通过。E4 为本地代理干扰，E6/E14 设置本地绕过后通过；E12 为核验工具缺少 tomllib，E13 已完成核对。安全取消仍需服务端原子 scope 保护。只接受 named mock submit、typed GET 与 scoped match。提交须用户批准，留原 lane。

