# G-E2E 证据 — TASK-I1.1-004（本地 IPC Gateway 与调用方鉴权 · OS/主机层级验证）

- 日期: 2026-12-13（UTC 时间戳 2026-12-12T20:51Z—20:53Z）
- Verifier: 独立 E2E Verifier（G-E2E, e2e_os_host）
- Worktree: `/Users/xuesh/www/Maestro-worktrees/TASK-I1.1-004-feature`
- 分支: `feature/TASK-I1.1-004/feat-claim-i1.1-004-fe65e55a9dcc4768a2281145678fc957`
- HEAD: `59900d99b3ea833df346cea356409d006e751aee`
  - **注意**: 任务卡片切割时的 Head 是 `a03c86f8…`（feat: local IPC gateway library and handshake）。验证会话进行中，Implementer 将 SEC 修复（`fix(i1.1-004): cap JSON recursion depth to 128 before authentication`，即 `src-tauri/crates/maestro-ipc/src/json.rs` 深度上限）追加为 `a03c86f8` 的子提交并推送。本证据在**新 HEAD `59900d99`** 上重新构建并重跑了完整矩阵；按 DOC-044 修复闭环规则（新 SHA → 重跑全部必需验证），本报告即新 HEAD 的完整 G-E2E 证据。
- 方法: 真实 release 二进制 `maestro-desktop --daemon`（loopback TCP 认证 JSON-RPC 帧，迁移后由 `src-tauri/crates/maestro-ipc` 承载帧编解码/鉴权/信封校验，desktop 仅复用）+ 真实原始 wire 字节捕获（`logs/frames.ndjson`）+ 真实 SQLite 文件读取（sqlite3 CLI）。无 mock / 内存假数据。探针未修改任何仓库源码。
- 探针脚本: `e2e_probe_004.py`（本目录）；运行时数据: `run-20261213/`（daemon 日志 `logs/daemon-main.log`、原始 IPC 帧日志 `logs/frames.ndjson`、请求日志 `logs/requests.ndjson`、每断言 sqlite3 原始输出 `sqlite3/`、结构化断言 `state/results.json`、真实 DB `main/data/maestro.db`）。

## 1. 身份（V0）

| 项 | 值 |
|---|---|
| OS | macOS 26.6.2 (Build 25G83), Darwin 25.6.0 **x86_64**（macos_host_matrix / os_version_architecture 证据见 `state/identity.json`） |
| 工具链 | rustc 1.98.1 (48a229cea), cargo 1.98.1, sqlite3 3.50.6 |
| 二进制 | `src-tauri/desktop/target/release/maestro-desktop`（worktree 内 `cargo build --release`，HEAD=`59900d99`） |
| sha256 | `b13b47de87f8c8265660882084dbb4920c55db291a2224e56d1151e57cedf4a9` |
| 大小 | 14,690,448 bytes |
| 嵌入 Commit | `59900d99…` 命中 1 次（strings） |
| 嵌入 Build ID | `6b1db391-59900d9` |
| 嵌入契约版本 | `1.6.0` 命中 12 次 |
| 工作树 | 干净（唯一未跟踪路径为 `tests/evidence/TASK-I1.1-004/` 本证据），二进制为纯 HEAD 构建（无未提交源码混入，`modified_src=[]`） |

**Windows 主机矩阵（not_tested_declaration_when_host_missing）**: 本验证主机仅 macOS（Darwin x86_64）。Windows 10/11 x64 真实主机不可用，Windows 层传输验证记为 **NOT_TESTED**（未执行、无模拟数据）。传输外壳（loopback TCP / 行分帧 / 64 KiB / UTF-8 / token 鉴权）均为 std 跨平台实现，Windows 层待后续有真实主机时补测。

## 2. 断言结果（33 项，全部 PASS；summary 见 run-20261213/state/results.json）

### V0 身份（8/8 PASS）
HEAD==live git HEAD；HEAD 与任务卡片切割值差异已如实记录（见上）；worktree 无验证者源码改动；二进制嵌入 HEAD commit / build id / contract_version；OS/arch 已记录。

### V1 真实 daemon 链路（4/4 PASS）
`maestro-desktop --daemon` 真实进程（pid=…，loopback 端口 ephemeral）：
- `db.migrate {idempotency_key,…}` → `state=MIGRATED`（state/V1-migrate.json）；SQLite 真实文件 `schema_meta.schema_version=1.4.0`（sqlite3/V1-schema-version.txt）。
- `system.getStatus` → 响应信封 `contract_version="1.6.0"`、`daemon_state="RUNNING"`（state/V1-system-getStatus.json）。迁移未改变行为：信封字段集与迁移前冻结形状逐字一致（V2 原始字节证明）。

### V2 外壳字段集证明 shell_field_set_proof（3/3 PASS）
原始 wire 字节（`logs/frames.ndjson`，非构造对象）逐帧断言：
- 请求外壳字段集**恰为** `{"auth","request"}`，request 信封无未声明字段。
- 响应外壳字段集**恰为** `{"auth","response"}`（成功路径，auth 回显）。
- response 信封内字段集恰为 `{"jsonrpc","id","result","contract_version"}`，`contract_version=="1.6.0"`；错误响应信封为 `{"jsonrpc","id","error"}` 且 error 成员字段 ⊆ `{code,message,retryable,details,correlation_id}`。
- 证明协议 payload（信封）与 transport（外壳）解耦：外壳字段从未泄漏进 result（AC-03 传输侧证据）。

### V3 鉴权拒绝（4/4 PASS）
等长错误 token 直连 daemon 端口（真实 loopback TCP）：
- 错误码 `IPC_UNAUTHORIZED`（"transport token rejected"），id 正确回显。
- 响应外壳**不含 auth 字段**（`{"response":…}`），原始 wire 字节中正确 token 字节串出现 0 次 —— 不回显正确 token（state/V3-unauthorized.json）。

### V4 64 KiB 帧上限（3/3 PASS）
- 65,537 字节行（content 65536 + `\n`，超出冻结上限 1 字节）→ `IPC_FRAME_TOO_LARGE`（"frame exceeds 64 KiB"）。
- **同一 socket** 上随后 read → EOF（0 字节）：超限拒绝后连接被丢弃（PCR-002 §3.1），且上限不可被调用方放宽（`maestro-ipc/src/shell.rs` `MAX_FRAME_BYTES` 为常量）。
- 冻结边界精确性：65,536 字节总长行（content 65535 + `\n`）**不**触发上限拒绝（返回 `IPC_INVALID_FRAME`，因内容非 JSON）—— 上限恰好卡在 64 KiB 含终止符。

### V5 无效 UTF-8 帧（2/2 PASS）
- `{"auth":"\xff\xfe\x80",…}\n` → `IPC_INVALID_FRAME`（冻结 message "frame is not valid JSON"）。
- 同连接后续合法请求正常往返 —— 连接保持可用，与冻结 daemon 行为一致。

### V6 业务不回归（6/6 PASS）
- `db.getStatus` / `event.replay {after_cursor:0,limit:5}` 真实往返正常（result 含 `events`+`next_cursor`，state/V6-*.json）。
- 真实 `cli.scan {mode:"full"}`：`discovered_count=85` == SQLite 真实行数（cli_installations 0 + agent_client_apps 85）== `cli.scan.completed` 事件 == `cli_scan_runs.discovered_count`；`failed_count=2` == provider_failures == run 行（sqlite3/V6-*.txt）。
- **与 TASK-I1.1-013 既有计数对账**: 013 基线（同主机、迁移前）`discovered_count=85`、`failed_count=2`；本次迁移后 `85/2`，**drift=0** —— 迁移未改变业务行为。
- 观察项（记录用）：`event.replay` 第二页（after_cursor=5）为空页（事件总数 < 5），分页单调性由 `next_cursor` 与 V6-1 的 cursor=1 佐证。

### V7 清理（3/3 PASS）
- `system.shutdown {mode:"graceful"}` 响应正常，daemon 进程退出码 **0**。
- 脱敏检查：daemon 真实日志（5,417 字节）中 token 出现 0 次。

## 3. 结论

**Verdict: PASS（macOS 主机；33/33 断言 PASS）**。迁移至 `maestro-ipc` 后，传输外壳字段集、64 KiB 上限（精确到字节边界）、UTF-8 严格校验、鉴权拒绝不回显、连接丢弃行为与业务计数（含 013 对账 drift=0）全部在真实进程链路上成立。Windows 主机 NOT_TESTED（无真实主机，见第 1 节声明）。

需主代理注意的事项（非本 gate 失败）：
1. PR Head 已从任务卡片的 `a03c86f8` 前移至 `59900d99`（Implementer 的 SEC 修复提交）。按 DOC-044 修复闭环，其他 gate 的证据如基于旧 SHA 需在新 SHA 上重跑。
2. 本 G-E2E 证据已在新 HEAD `59900d99` 上完整重跑，身份（sha256/Build ID）与该 SHA 一致。

清理：daemon 已 graceful shutdown（rc=0）；运行数据归档于 `run-20261213/`；探针未创建 /tmp 夹具，无残留。
