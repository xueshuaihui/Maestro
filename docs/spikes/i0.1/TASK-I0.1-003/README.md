# TASK-I0.1-003 — DSH CLI 安装与启动命令探测

机 B（Windows 10.0.26200 x86_64，装有 DSH）上的 DSH Host Profile 探测 spike。
机 A 无 DSH：在此之外的机器上运行探测只会得到显式的 `available=false`
（`DSH_NOT_FOUND`），不得在任何机器上伪造 DSH 证据（D-6）。

本任务**不探测** WorkBuddy Code CLI（codebuddy）；WorkBuddy 侧证据属于机 A 的
TASK-I0.1-004。

## 目录结构

| 路径 | 说明 |
|---|---|
| `probe.py` | Python 探测程序（仅标准库）：`record` / `verify --scenario` / `--self-check` |
| `tests/` | unittest（TC-001 / TC-015 成功、失败、边界、恢复路径；DSH 不可用显式 skip） |
| `Cargo.toml` `build.rs` `src/main.rs` | Rust 薄执行器 `dsh-probe`（bin 同名），release strip=true |
| `fixtures/host-profile.json` | DSH 安装/启动/退出码/环境变量/安装 fingerprint 的脱敏快照（由 record 生成） |
| `fixtures/stdio-matrix.json` | 三次独立 ACP stdio 会话的脱敏快照（由 record 生成） |
| `adapter.json` | 009 Harness 描述符：3 个 binary_fingerprint 操作 + host-profile read_text_file |
| `client-scenario.yaml` | 三条客户端场景（绑定 AC-01..03），由独立 verifier 在真实 Harness 中执行 |
| `TASK-EXECUTION-PLAN.yaml` | schema V2 冻结计划（WP-001 + 三条冻结场景 + 风险 R-1..R-4） |
| `evidence/` | environment.json / result.json（NOT_TESTED 初始态）/ SUMMARY.md |

## 依赖

- 机 B：WorkBuddy 内嵌 Node（`~/.workbuddy/binaries/node/versions/*/node.exe`）
  与全局包 `@deepseek-ai/dsh`（本机 0.2.2-rc.5）；`%USERPROFILE%\.dsh` 存在
  acp profile。
- Rust stable（MSVC）与 Python 3.10+（本机 3.13.14）。
- 无管理员权限要求。

## 复现步骤

```bash
# 0) 刷新 fixtures（真实探测本机 DSH；会覆盖 fixtures/*.json）
cd <repo>/docs
python spikes/i0.1/TASK-I0.1-003/probe.py record

# 1) Python 测试（TC-001/TC-015 覆盖）
python -m unittest discover -s spikes/i0.1/TASK-I0.1-003/tests   # 期望 exit 0

# 2) 自检（fixtures 与当前环境一致性 + 执行器构建状态摘要）
python spikes/i0.1/TASK-I0.1-003/probe.py --self-check           # 期望 exit 0

# 3) Rust 执行器
cargo test --manifest-path spikes/i0.1/TASK-I0.1-003/Cargo.toml  # 期望 exit 0
cargo clippy --manifest-path spikes/i0.1/TASK-I0.1-003/Cargo.toml --all-targets -- -D warnings
cargo build --release

# 4) 三个验收场景（每个场景并行拉起 2 个真实 DSH 实例，约 3.5s）
spikes/i0.1/TASK-I0.1-003/target/release/dsh-probe.exe --print-build-info
spikes/i0.1/TASK-I0.1-003/target/release/dsh-probe.exe verify --scenario repeatable-startup   # exit 0
spikes/i0.1/TASK-I0.1-003/target/release/dsh-probe.exe verify --scenario stdio-separation     # exit 0
spikes/i0.1/TASK-I0.1-003/target/release/dsh-probe.exe verify --scenario env-leak-sanitation  # exit 0
```

## 预期输出

每个 `verify` 场景在 stdout 输出**恰好一行** JSON：

- `repeatable-startup`：`ok=true`、`repeatable=true`、`attempts` 2 条
  （`agent=deepseek-harness-acp`、`protocol_version=1`、`exit_code=0`）。
- `stdio-separation`：`success_path`（`stdout_lines=1`、`valid_ndjson=true`、
  `stderr_bytes=0`）+ `failure_path`（`exit_code=1`、`stdout_bytes=0`、
  `stderr_bytes>0`）。
- `env-leak-sanitation`：`canary_found=false`、`attempts` 2 条全部 ok。
- `--print-build-info`：JSON 含 `git_sha`（等于构建时 HEAD）。

## 关键设计约束

- Harness（TASK-I0.1-009）以 `env_clear()` 与 5s 操作超时运行适配器：exe 最早处
  用 `GetSystemDirectoryW`/`SHGetFolderPathW` 自补最小环境，node 子进程只注入
  最小变量集；每个场景并行双实例（单实例 DSH 启动 ~3.4s）。
- `verify` 默认只读不写任何文件；fixtures 只由显式 `record` 刷新。
- fixtures 无 `git_sha`/自引用 sha 字段；无密钥、token 或完整 env dump
  （路径含用户名按 TASK-I0.1-002 先例允许）。
- `verify --node <node.exe> --dsh-bin <bin.js>` 可显式覆盖探测结果；探测失败时
  输出 `available=false` + `error_code=DSH_NOT_FOUND`（exit 1），绝不伪造。
