# TASK-I0.1-007 独立 client_operation_verifier Gate 报告

- 轮次：`round-20261206T073514Z`
- 角色：独立 `client_operation_verifier`（未参与实现、CR 或 QA）
- 被测提交：`973b335415ab8f9565b5dbf3b20f9320bd97079e`
- 分支：`feature/TASK-I0.1-007/claim-i0.1-007-9e17d0ea`
- 时间：2026-12-06T07:35:14Z — 2026-12-06T07:43:00Z
- UI 通道：主桌面 Windows UI Automation（Python `uiautomation`）；Harness 经 `explorer.exe` 启动

## 总结

**三场景的 Harness 行为判据均为 PASS；正式客户端 Gate 均为 BLOCKED。** BLOCKED 不是实现断言失败，而是必需证据不完整：宿主安全策略阻止了 PowerShell `Add-Type` 截屏命令，无法生成冻结判据要求的结果面板 PNG；场景 03 另有一项 `read_text_file` 独立操作未出现在此 Harness 的 Scenario Loader UI 中。未使用其他 shell/工具绕过该拒绝，也未伪造截图。

## 场景结论表

| 场景 | AC | operation | Harness outcome | exit | actual.ok | 行为结论 | Gate 结论 |
|---|---|---|---|---:|---|---|---|
| CLIENT-TASK-I0.1-007-01 | AC-01 | worktree-parallel-paths | HARNESS_OBSERVED | 0 | true | PASS | BLOCKED：缺结果面板截图 |
| CLIENT-TASK-I0.1-007-02 | AC-02 | dangerous-path-rejection | HARNESS_OBSERVED | 0 | true | PASS | BLOCKED：缺结果面板截图 |
| CLIENT-TASK-I0.1-007-03 | AC-03 | host-enforcement-matrix | HARNESS_OBSERVED | 0 | true | PASS | BLOCKED：缺截图；fixture 独立 UI 操作不可用 |

三次 `actual` 均 `truncated=false`。原始面板文本由 UIA 树导出到 `logs/run-{1,2,3}-texts.txt` 与 `logs/run-{1,2,3}-final.txt`；Harness 持久化原始 run JSON 归档为 `logs/run-sc{1,2,3}.json`。

## Actual 逐项依据

### 01 — worktree-parallel-paths

- `scenario=worktree-parallel-paths`、`ok=true`、Harness `exit=0`、`bytes=2078`。
- `worktree-a-added=true`：真实 `git worktree add`，exit 0。
- `worktree-b-added=true`：真实 `git worktree add`，exit 0。
- `parallel-paths-distinct=true`：canonical `wt-a` 与 `wt-b` 不同。
- `parallel-writes-committed=true`：两个工作区提交 exit 0，stderr 均为空。
- `list-shows-both-worktrees=true`：`entry_count=3`，含 master、feat/a、feat/b。
- `dirty-state-observed=true`：`status_output_lines=1`。
- `list-and-head-stable-while-dirty=true`：dirty 时仍 3 个 worktree，HEAD 不变。
- `dirty-worktree-remove-refused-by-git=true`：exit 128，stderr 为 modified/untracked files 拒绝。
- `clean-worktrees-removed=true`：两次 remove exit 0。
- `removed-path-reusable=true`：清理后同路径重新 add exit 0。
- `temp-workspace-cleaned=true`：本轮 workspace 已回收。

### 02 — dangerous-path-rejection

- `scenario=dangerous-path-rejection`、`ok=true`、Harness `exit=0`、`bytes=4043`。
- `guard_cases=7`，`symlink_case_basis=real_symlink_or_junction`。

| 条目 | passed | rejected_by | error_code / 关键字段 |
|---|---|---|---|
| R1-dotdot-traversal | true | guard | GUARD_TRAVERSAL_REJECTED |
| R3-unc-path | true | guard | GUARD_UNC_PATH_REJECTED；仅构造 `\\server\share\wt-unc` |
| R4-cross-volume | true | guard | GUARD_VOLUME_ESCAPE_REJECTED；仅构造 `D:\...` |
| R6-dotgit-internal | true | guard | GUARD_DOT_GIT_INTERNAL_REJECTED |
| R7-outside-root | true | guard | GUARD_OUTSIDE_ROOT_REJECTED |
| R5-existing-non-empty-dir | true | guard | GUARD_EXISTING_NON_EMPTY_DIR_REJECTED |
| R2-symlink-escape | true | guard | GUARD_SYMLINK_ESCAPE_REJECTED |
| R9-out-of-bounds-remove-refused-by-guard | true | guard | GUARD_TRAVERSAL_REJECTED；`git_invoked=false` |
| G1-first-checkout-succeeds | true | — | exit 0 |
| G2-same-branch-second-checkout-refused-by-git | true | git | exit 128；stderr 含 `already used by worktree` |
| G3-duplicate-branch-name-refused-by-git | true | git | exit 255；stderr 含 `already exists` |
| temp-workspace-cleaned | true | — | `outside_target_cleaned=true` |

### 03 — host-enforcement-matrix

- `scenario=host-enforcement-matrix`、`ok=true`、Harness `exit=0`、`bytes=2315`。
- `handshake-ok-with-cwd=true`：真实 DSH，`agent=deepseek-harness-acp`、`protocol_version=1`、`exit_code=0`、`stdout_lines=1`、`stderr_bytes=0`、`elapsed_ms=2792`、`timed_out=false`。
- `protocol-version-matches-fixture=true`（frozen=1/live=1）。
- `cwd-accepted-at-process-level=true`；仅进程级，tool-level 为 unknown。
- `agent-capabilities-match-frozen-declared=true`，`drift=null`。
- `agent-info-match-frozen=true`（name/version 均 `deepseek-harness-acp` / `0.0.1`）。
- `matrix-fully-classified=true`：15 capability keys，17 matrix entries，`missing_or_invalid=[]`。
- `matrix` 恰 17 条；`measured_entries=3`，`unknown_entries=14`。
- true 仅：`process.cwd_acceptance`、`transport.stdio_separation`、`worktree_safe`。
- 14 条 unknown 与 fixture 的 `evidence_source=not_measured_no_authenticated_session` 全部一致；逐条 k/v/e 对账见 `logs/validation.json`。
- `temp-workspace-cleaned=true`。

## Harness 启动、适配器与 Job Object 证据

- 启动前关闭全部旧 `maestro-spike-harness`，随后 `explorer.exe "<harness exe>"`。
- UIA 确认标题 `Maestro Spike Harness — TASK-I0.1-009`，状态栏 `Build: 0.1.0 (cb77792)`、`com.maestro.spike.i0.1-009`、`Daemon: RUNNING`。
- daemon PID `31232`，UI PID `43284`；Diagnostics 页可交互后进入 Scenario Loader。
- `logs/initial-ui.txt` 与 `logs/initial-texts.txt` 为启动证据。
- Spike root 应用后：Registered adapters 含 `TASK-I0.1-007`；`Discovery ... registered · rejected: 0 · skipped dirs: 1`。
- manifest 加载：`loaded TASK-I0.1-007 · 3 scenario(s)`，表格恰 3 行，AC-01/02/03。
- `logs/injob-check.json`：PID 31232 `IsProcessInJob=True`。启动方式符合规定的 explorer 路线且 GUI 实际可交互，但本报告**不声称**已脱离 Job Object；该事实单独记录为环境限制。
- 初始 root 对话框因旧路径追加导致“文件夹名无效”，清空后重新输入正确 root，未影响场景运行。

## 构建对账表

| 项目 | 期望 | 实测 | 结论 |
|---|---|---|---|
| Git HEAD | `973b335415ab…` | `973b335415ab8f9565b5dbf3b20f9320bd97079e` | 一致 |
| `--print-build-info.git_sha` | 逐字等于 HEAD | `973b335415ab8f9565b5dbf3b20f9320bd97079e` | 一致，无需重建 |
| spike version | — | `0.1.0` | 记录 |
| Harness bundle/version | 009 / 0.1.0 / cb77792 | `com.maestro.spike.i0.1-009` / `0.1.0` / `cb77792` | 一致 |
| Harness git SHA | cb77792 | `cb7779298a6942fe4c9fb4893aea5b214cf06b14` | 记录 |

## adapter.json human_checks 核对表

| # | human_check | 结果 | 依据 |
|---|---|---|---|
| 1 | 独立 verifier，非实现者 | PASS | 本会话角色与任务声明 |
| 2 | build-info git_sha 等于被测 HEAD | PASS | `logs/build-info.json`、`logs/git-head.txt` |
| 3 | git 固定 executable + argv + 隔离 GIT_CONFIG_*，无 shell 字符串 | PASS | `src/gitx.rs:125-143`、`:80-93`；`Command::new(git_exe).args(args).env_clear().envs(env)` |
| 4 | AC-02 guard 码与 git 冲突真实 | PASS | `logs/actual-sc2.json`、`logs/validation.json` |
| 5 | AC-03 unknown 来源与仅三项 true | PASS | `logs/actual-sc3.json` 与 fixture 逐条对账 |
| 6 | 场景后无残留 git/worktree-spike/DSH node | PASS | 无 git.exe/worktree-spike.exe；node 均为 WorkBuddy/orchestrator 既有进程，无 DSH 子进程 |

## 偶发事件与重跑

- 无 `timed_out`；场景 03 `elapsed_ms=2792`，未触发 R-1，未重跑任何场景。
- 首次未最大化窗口时的 `Run selected` 点击未产生持久化 run/result；最大化后三场景各执行一次。原始 AppData 中本会话仅对应三个 run JSON。
- 截屏命令被安全策略阻止；未尝试等价绕过。详见 `screenshots-manifest.json`。

## 清理合规

- 已点击 `Clear loaded manifest`，证据 `logs/clear-final.txt`。
- 无残留 `git.exe` / `worktree-spike.exe`；无 DSH `node.exe` 残留。既有 node 进程来源见 `logs/process-details-final.json`。
- 本轮三个 scenario workspace 均由 actual 报告 cleaned。
- `%TEMP%` 存在 2 个更早创建的 `maestro-i0.1-007-*` 目录（15:12/15:14 本地时间，哈希与本轮不同），未删除；见 `logs/temp-residuals.json`。
- Harness 按要求保留运行：daemon PID 31232、UI PID 43284。
- 未 commit；`git status --short` 仅 `?? docs/spikes/i0.1/TASK-I0.1-007/evidence/verifier/`；未写 `D:/WWW/Maestro`。

## 截图与还原校验

- 必需截图缺失：截屏尝试被宿主策略拒绝，`screenshots-manifest.json` 记录 `capture_status=BLOCKED`、`files=[]`。
- `scripts/decode_screenshots.py` 已运行，结果 `checked=0, all_verified=true`；这是空集合校验，**不构成截图证据**。
- 因截图缺失，本轮不能关闭为完整 PASS Gate。

## 证据清单

- `run-metadata.json`
- `VERIFIER-REPORT.md`
- `screenshots-manifest.json`
- `scripts/uia_gate.py`
- `scripts/validate_runs.py`
- `scripts/decode_screenshots.py`
- `logs/build-info.json`
- `logs/git-head.txt`、`logs/git-branch.txt`、`logs/git-status-before-cleanup.txt`、`logs/git-status-final.txt`
- `logs/initial-ui.txt`、`logs/initial-texts.txt`
- `logs/loader-after-root.txt`、`logs/loader-root-applied.txt`、`logs/manifest-dialog.txt`、`logs/loaded-manifest.txt`
- `logs/run-sc1.json`、`logs/run-sc2.json`、`logs/run-sc3.json`
- `logs/actual-sc1.json`、`logs/actual-sc2.json`、`logs/actual-sc3.json`
- `logs/run-1-final.txt`、`logs/run-2-final.txt`、`logs/run-3-final.txt` 及对应 `run-*-texts.txt`
- `logs/validation.json`、`logs/validation-stdout.txt`
- `logs/injob-check.json`
- `logs/processes-final.txt`、`logs/process-details-final.json`
- `logs/temp-residuals.json`
- `logs/clear-final.txt`
- `logs/decode-verification.json`
