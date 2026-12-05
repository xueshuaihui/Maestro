# TASK-I0.1-005 — Session 生命周期能力矩阵 spike

实现者（adapter_implementer，claim `claim-i0.1-005-a-6efa37b5`）的交付物。整体状态 **NOT_TESTED**：client Gate 未跑，实现者自测仅 HARNESS_OBSERVED。

## 目录结构

- `fixtures/lifecycle-observations.json` — 真实探测观测（DoR 阶段对真实 host 实测固化；探测脚本本身不入库）
- `fixtures/capability-matrix.json` — 11 条 capability entry，聚合 Supported=1 / Unsupported=3 / Unknown=7
- `src/lib.rs`、`src/main.rs`、`Cargo.toml` — `acp-lifecycle-probe`（bin 名即 `acp-lifecycle-probe`）
- `evidence/environment.json`、`evidence/result.json`、`evidence/summary.md`
- `adapter.json`、`client-scenario.yaml`、`TASK-EXECUTION-PLAN.yaml` — DoR 冻结工件（原样提交，未修改内容）

## 复现步骤

在仓库 `docs/` 目录下执行：

```bash
cargo test --manifest-path spikes/i0.1/TASK-I0.1-005/Cargo.toml
cargo clippy --manifest-path spikes/i0.1/TASK-I0.1-005/Cargo.toml --all-targets -- -D warnings
cargo build --manifest-path spikes/i0.1/TASK-I0.1-005/Cargo.toml
spikes/i0.1/TASK-I0.1-005/target/debug/acp-lifecycle-probe --print-evidence
```

`--print-evidence` 输出确定性 JSON（键排序、无时间戳）：negotiated_protocol_version=1、两份 fixture 的 sha256、counts（1/3/7）、每条 entry 的 id+status+error_code、evidence_digest（两份 fixture 拼接字节的 sha256）。fixture 解析失败或计数不符时非零退出。

## 用 001 Harness 做独立验证

1. 启动 `spikes/i0.1/TASK-I0.1-001/client-harness/`（001 spike 的 GUI Harness）。
2. Scenario Loader → Choose manifest… → 选择本目录 `client-scenario.yaml`；确认 10 行场景（CLIENT-TASK-I0.1-005-01..10，全部 AC-01）。
3. 逐条 Run，把结果面板输出与 `fixtures/capability-matrix.json`、`fixtures/lifecycle-observations.json`、`evidence/result.json` 逐字段对照，归档截图/sanitized log 到 `evidence/runs/<verifier>/CLIENT-TASK-I0.1-005-XX/`。
4. adapter.json 的 `lifecycle-evidence` 操作即运行上面构建出的二进制 `--print-evidence`（binary_fingerprint）。

## 诚实注记

- auth 端到端阻断：session/new / load / resume 均 -32000 Authentication required，未取得真实 sessionId，未发送任何真实 prompt。
- session/cancel、session/close、session/list 实测 -32601 Method not found（Unsupported 是直接观测）。
- session/update 与 session/request_permission 整个探测期间 NOT_OBSERVED，未伪造任何事件。
- `initialize_and_restart_handshake` 是唯一 Supported 条目；host 通告的 loadSession=true 仅是 advertisement，不是 verification（沿用 004 语义）。
- 本目录所有测试状态为 HARNESS_OBSERVED，不构成 PASS；10 条 client 场景全部 NOT_TESTED，待独立 verifier。
