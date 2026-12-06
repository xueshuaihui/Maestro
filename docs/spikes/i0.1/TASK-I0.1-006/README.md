# TASK-I0.1-006 — 多会话并发与事件路由隔离 probe

实现者（adapter_implementer，claim `claim-i0.1-006-a-b444973e`）的交付物。整体状态 **NOT_TESTED**：client Gate 未由独立 verifier 执行；实现者自测仅 `HARNESS_OBSERVED`，不构成 PASS。

## 目录结构

- `fixtures/concurrency-observations.json` — 真实 host 批量并发探测的冻结观测（DoR 阶段实测；探测脚本不入库）
- `fixtures/isolation-matrix.json` — 恰 3 条 entry（SC-01/SC-02/SC-03），聚合 `supported=0 / unsupported=0 / unknown=3`
- `Cargo.toml`、`Cargo.lock`、`src/lib.rs`、`src/main.rs` — `acp-concurrency-probe`，bin 名为 `acp-concurrency-probe`
- `evidence/environment.json`、`evidence/result.json`、`evidence/summary.md`
- `adapter.json`、`client-scenario.yaml`、`TASK-EXECUTION-PLAN.yaml` — DoR 冻结工件，原样提交，未修改内容

## 复现步骤

在仓库根目录执行：

```bash
cargo test --manifest-path spikes/i0.1/TASK-I0.1-006/Cargo.toml
cargo clippy --manifest-path spikes/i0.1/TASK-I0.1-006/Cargo.toml --all-targets -- -D warnings
cargo build --manifest-path spikes/i0.1/TASK-I0.1-006/Cargo.toml
spikes/i0.1/TASK-I0.1-006/target/debug/acp-concurrency-probe --print-evidence
```

`--print-evidence` 输出确定性 JSON（键排序、无时间戳）：`negotiated_protocol_version=1`、两份 fixture sha256、counts（0/0/3）、每条 entry 的 id/status/关键字段、`evidence_digest`（两份 fixture 拼接字节的 sha256）。fixture 解析失败、计数不符或诚实约束被破坏时非零退出。`target/` 已被忽略，不提交构建产物。

## 用 001 Harness 做独立验证

1. 启动 `spikes/i0.1/TASK-I0.1-001/client-harness/`（001 spike 的 GUI Harness），spike root 指向 `<repo>/docs/spikes/i0.1`，确认可发现 `TASK-I0.1-006/adapter.json`。
2. Scenario Loader → Choose manifest… → 选择本目录 `client-scenario.yaml`；确认恰有 3 行：`CLIENT-TASK-I0.1-006-01..03`，`acceptance_ref` 依次为 AC-01/AC-02/AC-03。
3. 逐条 Run，记录结果面板的 `kind`/`command`/`exit`/`stdout` 与 `HARNESS_OBSERVED` 徽标；每次都读取同一个 `fixtures/isolation-matrix.json`，但分别核对 SC-01/SC-02/SC-03。
4. 对照 `fixtures/concurrency-observations.json` 检查 A=[10,11,12]、B=[20,21,22,23]、C=[30,31,32]、D round2=[60,61,62]/round3=[70,71,72]，以及 `session_update=0`、`session_request_permission=0`、Phase F 重启记录。
5. 归档截图与脱敏 host 日志到 `evidence/runs/<verifier>/CLIENT-TASK-I0.1-006-XX/`。`adapter.json#operations[concurrency-evidence]` 运行 `target/debug/acp-concurrency-probe --print-evidence`，仅作本机二进制指纹，不替代 GUI 证据。

## 诚实注记

- 三条 AC 冻结结论全部 **Unknown**：SC-01 仅代理层 id 关联 `OBSERVED` 且 `session_update=NOT_OBSERVED`；SC-02 仅请求级隔离 `OBSERVED` 而真实 Session 层 `Unknown`；SC-03 `permission_events=NOT_OBSERVED`。
- auth 失败（`-32000`）、参数校验失败（`-32602`）、方法不存在（`-32601`）、内部错误（`-32603`）和 `NOT_OBSERVED` 一律不是 PASS/Supported。
- 未取得真实 sessionId；未发送任何真实 prompt；未伪造 session/update、stopReason、request_permission、grant/deny 或 Profile 写入事件。
- TC-014/TC-041 的实现者测试为 `HARNESS_OBSERVED`；三条 client 场景仍为 `NOT_TESTED`，整体状态 NOT_TESTED。
