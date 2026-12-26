# TDD Handoff — M13

> 机器生成：mpt-workflow。red 阶段固定测试文件 hash；green/verify 交接时校验。

- milestone: M13
- repo: broker_client
- red evidence: E1
- verify command: `cargo test --offline --locked --features client-a --test a_mock_resting`
- created: 2026-12-26T13:34:35.658Z
- updated: 2026-12-26T13:34:35.658Z

## 验收项 → 测试

| 验收项 | test id | 测试文件 |
|---|---|---|
| mock-only gate 关闭以及非法/缺省 scope、空标的、非法可选数量上限、无效 parent/cap 均零 HTTP。泛用非模拟下单、撤单、改单原有 mock-only 拒绝回归全绿。 | M13-A1 | tests/a_mock_resting.rs |
| 真实 M17 受理/回读/撮合成功和错误 wire fixture 通过。受理严格 mock，回读仅 GET，撮合只为具名模拟账户＋显式标的，POST 不重试、不重定向；跨 scope 和 malformed 回执 fail closed。 | M13-A2 | tests/a_mock_resting.rs |
| 协议覆盖 Working、部分成交、成交终态及只读的撤单终态，核对累计量和逐笔成交序号。明确记录当前取消写接口阻塞。 | M13-A3 | tests/a_mock_resting.rs |
| red → green → verify 证据齐备；`scope_check` PASS；canonical 验证仍为原始源码 blob 及 M12 evidence。 | M13-A4 | tests/a_mock_resting.rs |
| 本地交付记录包含受批准的完整 Git SHA、crate 0.5.0、锁文件和复现命令。独立 checkout 可运行 `cargo test --offline --locked --features client-a --test a_mock_resting`。如需验证消费者，以隔离 fixture 的 path dependency 使用确切 checkout，独立 lock；0.5.0 无法替换 ft_slicing canonical 的 crates.io 0.4.2 semver 约束。 | M13-A5 | tests/a_mock_resting.rs |

## 测试文件

| 路径 | sha256 |
|---|---|
| tests/a_mock_resting.rs | 590e02742a96b58ebb2fc3826b599becc007e902742f5cbb8f597373ff245730 |

## 未决问题

- (none)

## 已接受的变更

- (none)
