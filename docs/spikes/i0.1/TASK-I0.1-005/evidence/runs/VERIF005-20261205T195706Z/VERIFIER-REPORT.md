# VERIFIER-REPORT — TASK-I0.1-005 (Client Operation Verification)

- verifier session id: **VERIF005-20261205T195706Z-a7bb**
- verifier role: independent `client_operation_verifier`（全新会话，未参与 TASK-I0.1-005 实现，未复用实现者结论；本报告全部判定由本会话在真实 Harness GUI 中逐条执行后独立做出）
- verified_at_utc: 2026-12-05T19:57:06Z – 2026-12-05T20:35Z（逐场景时间戳见下表）
- repo: ~/www/Maestro, branch `main`
- **tested_commit_sha = `b974337addaf68c6a4a4e3f1a8d6afab1d74bbe2`**（`git rev-parse HEAD` 实测，与 PR #27 合并后的 main 一致）

## 运行环境（实测）

| 项 | 值 | 来源 |
|---|---|---|
| OS | macOS 26.6.2 (25G83) | `sw_vers` |
| arch | x86_64 | `uname -m` |
| Harness app | Maestro Spike Harness I0.1-001.app（`~/Applications`，bundle id `com.maestro.spike.i0.1-001`，ad-hoc signed flags=0x10002） | `codesign -dv` |
| **client_build_id/version（GUI 状态栏实测）** | **Build: 0.1.0 (b542feb)**；daemon RUNNING pid=11961 | GUI status bar 截图 `00-manifest-table.png` |
| 探测二进制 | `docs/spikes/i0.1/TASK-I0.1-005/target/debug/acp-lifecycle-probe` | 实测 |
| **二进制 sha256** | `787ae3513a0f650a8d8c9fa35bf5024d1fedd89fbcb27db73c7d07e79a5ea30c`（与任务卡参考值一致，未重编译） | `shasum -a 256` |
| probe `--print-evidence` 确定性 | 连续运行两次 exit=0，输出逐字节一致（`cmp` IDENTICAL），输出 sha256 = `f772cbbcfd9714d784b127d07052566c0c8ffd04de646f958f19bc5f9993fb9f`（1244 字节）；其内 `capability_matrix_sha256=430dd628…`、counts 1/3/7 | 实测 |
| spike root | `/Users/xuesh/www/Maestro/docs/spikes/i0.1`（resolution source: saved (last choice, app config dir)） | GUI 实测 + `00b-spike-root-status.png` |
| manifest | `TASK-I0.1-005/client-scenario.yaml` 加载成功："loaded TASK-I0.1-005 · 10 scenario(s)" | GUI notice + `00-manifest-table.png` |
| discovery | TASK-I0.1-004, TASK-I0.1-005 registered · rejected: 1（TASK-I0.1-009 adapter.json `operations[1].executable: NOT_ALLOWED_FOR_READ`，与本任务无关，如实记录） · skipped dirs: 1 | GUI 实测 |
| manifest 表格 | 恰好 10 行 CLIENT-TASK-I0.1-005-01..10，acceptance_ref 全部 AC-01，scenario_mode 全部 diagnostics_path，adapter 显示 "Session lifecycle capability matrix" | AX 表格逐行读取 + 截图 |
| 防休眠 | 整个验证过程以 `caffeinate -dims` 包裹 | 实测 |

## 判定规则（冻结，来自任务卡）

每条 PASS 须同时满足：Harness 显示 resolution=HARNESS_OBSERVED、`exit=0`、actual 含 capability-matrix JSON、该场景对应 entry 的 status/error_code/evidence_ref 与冻结基准一致、auth 失败未被写成 Supported。判定由 verifier 将 actual 与 `fixtures/capability-matrix.json` 冻结内容逐字段对照后做出，机器结果不自动等同 PASS。

## 逐场景执行与判定

每条 Run 的机器检查均为 `read_text_file: fixtures/capability-matrix.json`（kind=read_text_file，exit=0，bytes=5192，truncated=false）。actual 原文逐字存于 `obs/result-01.txt`..`result-10.txt`（各自 sha256 见下），10 份 actual 逐字节相同（同一机器检查，符合冻结设计），内容与 fixture 文件语义等价（verifier 解析比对 mx == fixture）。fixture 文件 sha256 = `430dd6289f7a4db51486a490fad081fe2ac43835dc98a50e87a005a3f30014b9`。

verifier 独立对照结果（11 entry 全部与冻结基准一致，无漂移）：

| # | scenario_id | operation 摘要 | steps（GUI） | expected（冻结） | actual 要点（verifier 实读） | verdict | run 时间 (UTC) | obs sha256 (7 位) |
|---|---|---|---|---|---|---|---|---|
| 01 | CLIENT-TASK-I0.1-005-01 | session/new 判定与请求证据 | 选中→Run→对照 fixture/result.json | Unknown，-32000（Authentication required，data.category=auth；-32602 缺 mcpServers 对照） | `session_new Unknown/-32000`，obs 中 `session_new`(-32000 auth) 与 `session_new_missing_mcp_servers`(-32602) 均在；未写成 Supported | **PASS** | 20:19:33.352–20:19:33.384 | 7df4321 |
| 02 | CLIENT-TASK-I0.1-005-02 | session/prompt 判定 | 同上 | Unknown，-32603（Session not found: probe-missing-session） | `session_prompt Unknown/-32603`，obs `session_prompt` message/details 逐字一致 | **PASS** | 20:19:35.735–35.765 | 7df4321 |
| 03 | CLIENT-TASK-I0.1-005-03 | 完成事件 session/update/stopReason | 同上 | Unknown，NOT_OBSERVED | `completion_event_session_update Unknown/NOT_OBSERVED`，obs 无任何 session/update 通知条目 | **PASS** | 20:19:38.117–38.148 | 7df4321 |
| 04 | CLIENT-TASK-I0.1-005-04 | session/request_permission | 同上 | Unknown，NOT_OBSERVED | `permission_request Unknown/NOT_OBSERVED`，obs 无 grant/deny 事件，策略仅 "armed but never triggered" | **PASS** | 20:19:40.520–40.550 | 7df4321 |
| 05 | CLIENT-TASK-I0.1-005-05 | session/cancel | 同上 | Unsupported，-32601 | `session_cancel Unsupported/-32601`（Method not found），未被降级/升级 | **PASS** | 20:19:42.909–42.938 | 7df4321 |
| 06 | CLIENT-TASK-I0.1-005-06 | session/close | 同上 | Unsupported，-32601 | `session_close Unsupported/-32601` | **PASS** | 20:19:45.305–45.332 | 7df4321 |
| 07 | CLIENT-TASK-I0.1-005-07 | session/list（{} 与无 params 两次） | 同上 | Unsupported，-32601 | `session_list Unsupported/-32601`，obs 同时含 `session_list`(params {}) 与 `session_list_no_params` 两条 -32601 记录 | **PASS** | 20:19:47.687–47.715 | 7df4321 |
| 08 | CLIENT-TASK-I0.1-005-08 | session/resume（缺 cwd → auth） | 同上 | Unknown，-32602 → -32000 | `session_resume Unknown/-32602`，obs 含 `session_resume_missing_cwd`(-32602) 与 `session_resume_with_cwd`(-32000 auth) | **PASS** | 20:19:50.103–50.133 | 7df4321 |
| 09 | CLIENT-TASK-I0.1-005-09 | session/load | 同上 | Unknown，-32000 | `session_load Unknown/-32000`（auth），loadSession=true 仅 host-advertised | **PASS** | 20:19:52.488–52.516 | 7df4321 |
| 10 | CLIENT-TASK-I0.1-005-10 | initialize/restart 握手 + 聚合 | 同上 | initialize_and_restart_handshake=Supported/NONE；restart_continuity=Unknown/-32000；counts 1/3/7 | 两 entry 与预期一致；counts `supported=1, unsupported=3, unknown=7`，11 entries；每 entry 均有 failure_behavior 与 evidence_ref | **PASS** | 20:19:54.903–54.929 | 7df4321 |

GUI 结论徽标：10 条全部 `HARNESS_OBSERVED`（每条另标 `+HUMAN` / NEEDS_HUMAN×4，指明由独立 verifier 做 fixture 对照与人工判定——即本报告）；error 字段均为 `—`。run 时间戳来源：Harness 自行持久化的 run-metadata 记录（`~/Library/Application Support/com.maestro.spike.i0.1-001/runs/run-17965019*.json`，10 条，task_id/scenario_id/acceptance_ref 与本报告一致）。

### 证据漂移检查（GUI ↔ 文件）

- `fixtures/capability-matrix.json`：GUI actual（bytes=5192）与文件内容语义等价（verifier 解析后逐字段相等），文件 sha256 `430dd628…` 与 probe `--print-evidence` 报告的 `capability_matrix_sha256` 一致 → 无漂移。
- `fixtures/lifecycle-observations.json`：matrix 各 entry 的 evidence_ref 指向的 obs keys（session_new、session_new_missing_mcp_servers、session_list、session_list_no_params、session_load、session_resume_missing_cwd、session_resume_with_cwd、session_prompt、session_cancel、session_close、session_update_notification、request_permission_request、initialize_run1/2）全部存在且 error/message/failure_behavior 与 matrix 描述一致 → 无漂移。
- `evidence/result.json`：`status=NOT_TESTED`，10 个 client_scenarios 均 NOT_TESTED，capability_matrix_counts 1/3/7 → 与 GUI 状态一致，未被提前改成 PASS（合规）。
- `evidence/environment.json`：OS/arch/host.cli_version=2.189.0/acp_version=1 与任务前置一致。

## VERIFIER VERDICT

**`VERIFIER VERDICT: PASS`**（10/10 场景 PASS；本 verdict 仅针对 AC-01 的 client Gate 执行与判定，`evidence/result.json` 的状态修订属后续 state PR，本 verifier 未触碰）

## honest_gaps

1. **AX 模拟输入（无人工点击）**：所有 GUI 操作（选目录、加载 manifest、逐条 Run、行选中、滚动、截图）通过 macOS AXUIElement API（AXPress/AXSetAttributeValue/AXScrollToVisible）完成，无真人物理点击。D-12 先例允许 AX 模拟点击；键盘与鼠标事件注入（CGEventPost）在本会话不可用，文件选择面板的路径导航改用面板内搜索 + 列表视图 AXSelectedRows 完成，每次 Open 的结果均以 GUI "loaded TASK-I0.1-005 · 10 scenario(s)" notice 实证确认。
2. **静态截图，无录屏**：32 张 PNG（每场景 3 张：表格、result-actual、result-resolution，外加 manifest 全景与 spike root），无屏幕录制；与 result.json limitations 中 "No screen recording is planned" 一致。
3. **AX 桥接间歇性不稳定**：会话中 WKWebView AX 树出现数次瞬时异常（查询返回 0 窗口/本地 NSException，进程未崩溃）；受影响的仅是辅助截图步骤，重试后全部完成；Run 执行本身每条仅一次、结果未被重复执行污染。
4. **结果面板长文本分屏截图**：actual（5348 字符）超过单屏，逐场景以 result-actual / result-resolution 两张截图覆盖，完整原文以 obs/result-XX.txt 归档。
5. **无关 discovery 告警**：TASK-I0.1-009/adapter.json 被 discovery 拒绝（NOT_ALLOWED_FOR_READ），非本任务 adapter，未影响本判定。
6. 本机 harness 此前会话残留 TASK-I0.1-004 的 loaded manifest 与 3 条旧 run 记录；验证开始时已 "Clear loaded manifest" 重置并 Rescan adapters 后再加载 005 manifest。

## 产物清单（本目录，均新建，未改动任何已提交文件）

- `screenshots/`（32 PNG）+ `screenshots/manifest.json`（逐文件 bytes + sha256 实算）
- `obs/result-01.txt` .. `result-10.txt`
- `VERIFIER-REPORT.md`（本文件）

脱敏说明：本报告与产物不包含 token/密钥；用户路径统一写作 `~/`（Harness notice/截图内的绝对路径为 Harness 自身渲染，未复制进本报告正文）。
