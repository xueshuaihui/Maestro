# Verifier Report — TASK-I0.1-002 · round-20261206T031140Z

## 结论：**AC-01 / AC-02 / AC-03 均不能判 PASS。** adapter 已注册成功，但三个 GUI 场景 Run 全部 `exit=5`、`stdout=""`；判定为 Harness 侧执行缺陷，而非 002 spike 产品缺陷。

---

## 0. 预检

- Harness 窗口存在，`Tauri Window`，PID 19576，daemon PID 41136。
- `ipc-spike.exe --print-build-info` 实测原文：
  `{"built_at_utc":"2026-12-06T03:10:19Z","default_transport":"pipe","git_sha":"70c3b358fa9e419936bbc6625331ecf6f7473f99","git_sha_short":"70c3b35","product":"ipc-spike","version":"0.1.0"}`
- 002 worktree `git status --porcelain` 最终仅 `?? docs/spikes/i0.1/TASK-I0.1-002/evidence/verifier/round-20261206T031140Z/`。
- 未重建 002 binary；fixtures 未被修改。

## 1. adapter 注册状态

- 重启 Harness 后（因旧进程仍在旧 descriptor 状态）在 Scenario Loader 页看到：
  `Discovery: TASK-I0.1-002, TASK-I0.1-004, TASK-I0.1-005, TASK-I0.1-009 registered · rejected: 0 · skipped dirs: 1`
- **没有** `ADAPTER_UNAVAILABLE`，**没有** `ADAPTER_DESCRIPTOR_INVALID_*` 红条。
- manifest 表恰 3 行：`CLIENT-TASK-I0.1-002-01..03 / AC-01..03 / diagnostics_path / IDLE`。
- 截图：`06-loader-after-restart.png`, `08-manifest-loaded-table.png`

## 2. 构建身份对账

| 项 | 值 | 是否一致 |
| --- | --- | --- |
| 002 git HEAD | `70c3b358fa9e419936bbc6625331ecf6f7473f99` | MATCH |
| ipc-spike build info git_sha | `70c3b358fa9e419936bbc6625331ecf6f7473f99` | MATCH |
| Harness build badge | `Build: 0.1.0 (cb77792)` | 009 Harness 自身构建号 |
| installer sha256 (claim) | `59b1e4fbff20d0b008b62368d91c1cf211d7f1301c8e55cc19279a729d638ab4` | 引用 round-1 |
| installed harness exe sha256 | `46ba55b0ae1bf240ee1fe8319d60bb82218509907cc105de9b6171677faac1a5` | 记录在案 |

## 3. 逐场景 GUI 结果

### 3.1 AC-01 — FAIL
- UI 状态：`FAIL`
- Harness actual：
  `kind=binary_fingerprint | command=\\?\C:\Users\...\ipc-spike.exe verify --scenario auth-reject | exit=5 | bytes=0 | truncated=false | stdout=""`
- 无 `actual` JSON、无 `unauthorized_attempts`、无 `acl`、无 `deviations`。
- 截图：`09-scenario01-result.png`

### 3.2 AC-02 — FAIL
- UI 状态：`FAIL`
- Harness actual：
  `kind=binary_fingerprint | command=... verify --scenario command-rpc-event-stream | exit=5 | bytes=0 | truncated=false | stdout=""`
- 截图：`10-scenario02-result.png`

### 3.3 AC-03 — FAIL
- UI 状态：`FAIL`
- Harness actual：
  `kind=binary_fingerprint | command=... verify --scenario transport-decision | exit=5 | bytes=0 | truncated=false | stdout=""`
- 截图：`19-scenario03-result.png`

## 4. 独立 CLI 对照（同一 head，非 GUI 证据）

### AC-01
- `unauthorized_attempts` 4 条，全部 `rejected=true`：
  `missing_token/AUTH_REQUIRED`, `invalid_token/AUTH_INVALID`, `foreign_key_token/AUTH_INVALID`, `expired_token/AUTH_EXPIRED`
- 每条 `connection_closed_after_rejection=true`
- `acl`: `has_everyone=false`, `has_anonymous=false`, `current_user_present=true`
- `dacl_principals`: `S-1-5-18`, `S-1-5-21-...-1001`, `S-1-5-1000-2002940792-1769172844-1`
- `deviations[]` 存在，`frozen_expectation_met=false`
- `residual_processes=0`

### AC-02
- commands 含 ping/describe，`status=ok`，correlation_id 非空
- 同 cid 重放 `idempotent_replay=true`、`result_identical=true`
- events 严格递增、无缺口、无重复
- reconnect: `gap_first_seq=7`, `gap_last_seq=9`, `replayed_events=3`, `duplicates=0`, `gaps=0`
- `residual_processes=0`

### AC-03
- transports 恰含 `pipe/tcp/unix`，均 `available=true`，`samples=200`
- `chosen="pipe"`，`rationale` 同时引用 ACL 审计和实测时延
- runtime 与 fixture 的 transport 集合、chosen、samples 均一致；p50/p95 有观测差异，按 CR R-1 不判 FAIL
- `residual_processes=0`

## 5. read_text_file 对照

- Harness UI **未提供** auth-matrix / latency-matrix 的 read_text_file 操作触发点（UI 文本仅作为 UI step 提示，无按钮）。
- verifier 直接读取 fixtures 与 CLI actual 对照：
  - `auth-matrix.json`：attempt/rejected/error_code 与 CLI actual 一致。
  - `latency-matrix.json`：transport 集合、samples、chosen 与 CLI actual 一致；p50/p95 差异按观测差异记录。
  - `transport-decision.json`：`chosen="pipe"`，与 runtime 一致。

## 6. 第三方 SID 独立裁断

见 `dacl-deviation-assessment.md`：**不构成非授权访问漏洞；作为环境偏差保留。**

## 7. 产品缺陷定位（供编排方）

- 002 binary 直接执行（含 `env -i` 清空环境）返回 exit 0 且 stdout 完整 JSON。
- Harness 通过 `Command::new(canonicalized_path).env_clear()` 执行时返回 exit 5、stdout 空。
- 建议 009 Harness 检查：
  1. `\\?\` 前缀的 canonicalized executable path 在 `Command::new` 下的可执行性；
  2. `env_clear()` 后 Windows 子进程对 `SystemRoot`/`TEMP` 等隐式依赖；
  3. 子进程 stderr 未进入 UI 观察串，导致 exit=5 不可诊断。

## 8. 证据清单

- `screenshots/`：20 张 PNG（01-19 + preflight/loader/dialog/table/results）
- `logs/`：63 项，含 print-build-info、git status、3 份 run-*.json、3 份 CLI actual、操作脚本、harness log、hash 文件
- `run-metadata.json`
- `dacl-deviation-assessment.md`

## 9. 最终判定

- **AC-01: FAIL**（GUI 层 exit=5，无 actual）
- **AC-02: FAIL**（同上）
- **AC-03: FAIL**（同上）

不判 BLOCKED；这是可复现的执行层缺陷，需要 009 Harness 修复后重验。