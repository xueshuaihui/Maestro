# VERIFIER REPORT — TASK-I0.1-002 round-4 GUI Gate（独立 Client Operation Verifier）

- 测试 head：`c10fbd29d7175a352767f0f534e436b665602bdf`（`c10fbd2`，release 构建，built_at_utc 2026-12-06T03:46:01Z）
- 验证者会话：round-20261206T034852Z（未参与实现）
- 通道：uiautomation 主桌面，Harness GUI（Maestro Spike Harness — TASK-I0.1-009，build 0.1.0 cb77792）
- spike root：`\\?\C:\Users\xuesh\.maestro\worktrees\maestro-i0.1-002\docs\spikes\i0.1`
- manifest：TASK-I0.1-002 `client-scenario.yaml`（3 场景）
- 本轮结论：**AC-01 / AC-02 / AC-03 均无法判 PASS。Harness GUI 通道三条场景全部 FAIL（exit=5、stdout 空）**。控制实验将该失败定位于 Harness（009, cb77792）侧子进程观测通道，而非 002 二进制本身；但按 manifest 判据（exit!=0 → FAIL）与 DOC-044（resolution=OBSERVED 只能来自真实客户端通道），本轮不能给出 OBSERVED/PASS。

---

## 1. 预检（step01–step08）

- Harness 进程：验证开始时 PID 19576 在运行（round-3 遗留实例）。
- `--print-build-info` 原文（logs/ipc-spike-print-build-info.txt）：
  `{"built_at_utc":"2026-12-06T03:46:01Z","default_transport":"pipe","git_sha":"c10fbd29d7175a352767f0f534e436b665602bdf","git_sha_short":"c10fbd2","product":"ipc-spike","version":"0.1.0"}`
- 002 worktree `git status --porcelain`：仅未跟踪的历史 FAIL 轮 `round-20261206T031140Z/` 与本轮目录（logs/002-worktree-git-status.txt）。
- 截图：01-initial-state.png, 00-debug-current-page.png。

## 2. Adapter 注册与 manifest 载入（step09, step13）

两个 Harness 实例上均确认：
- Spike root 显示 `\\?\C:\Users\xuesh\.maestro\worktrees\maestro-i0.1-002\docs\spikes\i0.1`，resolution source: saved (last choice, app config dir)。
- Discovery：`TASK-I0.1-002, TASK-I0.1-004, TASK-I0.1-005, TASK-I0.1-009 registered · rejected: 0 · skipped dirs: 1` —— **TASK-I0.1-002 adapter 注册成功，无红条错误**（round-2 的 ADAPTER_DESCRIPTOR_INVALID_HUMAN_CHECK 已消失；三个 binary_fingerprint 均指 `target/release/ipc-spike.exe`）。
- Choose manifest… → 输入 `...\TASK-I0.1-002\client-scenario.yaml` → 打开成功：`loaded TASK-I0.1-002 · 3 scenario(s)`。
- 表格恰 3 行：CLIENT-TASK-I0.1-002-01/02/03，AC-01/02/03，diagnostics_path，status IDLE。
- 截图：03-manifest-dialog-typed.png, 04-manifest-loaded-table.png, 08-relaunch-manifest-loaded.png。

## 3. 场景 01（AC-01）— FAIL（观测通道）

- Run → ~64ms 后 FAIL（两次：05-scenario01-result.png、06-scenario01-retry.png；在新实例上再跑 09-scenario01-relaunch.png）。
- Result 面板 actual 原文（run json：logs/run-sc1-*.json）：
  `kind=binary_fingerprint | command=\\?\C:\Users\...\target\release\ipc-spike.exe verify --scenario auth-reject | exit=5 | bytes=0 | truncated=false | stdout=""`
- error：`TASK-I0.1-002/auth-reject exited 5`。
- **未取得任何 actual 载荷**（unauthorized_attempts / acl / deviations / residual_processes 均无从读取——子进程未产出 stdout）。
- 关键诊断：Harness 不记录子进程 stderr（harness.log 中无 verify-started；run json 无 stderr 字段）。exit=5 不属于 002 的任何代码路径（verify 只返回 0/2/3；panic=101；spawn 失败会报 OPERATION_SPAWN_FAILED 而非 exited 5）→ 子进程被创建后在初始化早期以退出码 5 死亡（ERROR_ACCESS_DENIED 数值）。

## 4. 场景 02（AC-02）— FAIL（观测通道）

- Run → FAIL（10-scenario02-result.png；run json logs/run-sc2-*.json）：
  `... verify --scenario command-rpc-event-stream | exit=5 | bytes=0 | stdout=""`

## 5. 场景 03（AC-03）— FAIL（观测通道）

- 选中行文本 → Run selected → FAIL（12-scenario03-result3.png；run json logs/run-sc3-1796530122984-38780.json，duration 68ms）：
  `... verify --scenario transport-decision | exit=5 | bytes=0 | stdout=""`
- 注：11-scenario03-result.png / 11-scenario03-result2.png 是窗口未最大化期间坐标错位导致的无效/误窗口截图，以 12-scenario03-result3.png 为准。

## 6. 控制实验（定界，非 PASS 依据）

在验证者 shell 中按 Harness 的 spawn 语义（`Command::new(规范 \\?\ 路径).args(argv).env_clear().stdin(null).stdout(piped).stderr(piped)`，见 009 源码 discovery.rs:404-412）逐一复刻：

| 变体 | exit |
|---|---|
| 普通 shell 环境 + 普通路径 | 0 |
| python `env={}` + 普通路径（V1） | 0 |
| python `env={}` + `\\?\` 路径（V2） | 0 |
| env={} + `\\?\` + stdin=DEVNULL + piped（V3） | 0 |
| V3 + cwd=TASK 目录（V4） | 0 |
| V3 + cwd=D:\WWW\Maestro（V5） | 0 |
| V3 继承环境（V6） | 0 |

三场景直接运行全部 exit 0 且载荷完整（logs/manual-run-normal.stdout、logs/direct-run-sc2.json、logs/direct-run-sc3.json；stderr 首行 `verify-started scenario=… git_sha=c10fbd2`）。

**结论：exit=5 只在 maestro-spike-harness.exe 作为父进程时复现**（两个 Harness 实例均复现：沙箱内启动的 19576、PowerShell Start-Process 启动的 38780）。缺陷在 009 Harness（cb77792）侧，002 的 env_clear 适配（入口自补 SystemRoot）本身有效。

## 7. 直接运行载荷的结构核对（记录用，非 GUI 通道 OBSERVED）

- AC-01（auth-reject）：unauthorized_attempts 4 条（missing→AUTH_REQUIRED、bad_signature→AUTH_INVALID、foreign_key→AUTH_INVALID、expired→AUTH_EXPIRED），全部 rejected=true、connection_closed=true；authorized 正控 ping ok；acl.has_everyone=false、has_anonymous=false、current_user_present=true、enforceable=true；dacl_principals 3 条（SYSTEM、XUESH\xuesh、S-1-5-1000-2002940792-1769172844-1）；deviations 1 条诚实记录 extra ACE，frozen_expectation_met=false；residual_processes=0；14/14 断言通过。
- AC-02：commands 4 条（ping/describe/ping/describe，全部 status=ok、correlation_id 非空）；同 cid 重放 idempotent_replay=true 且结果一致、commands_executed=2；events seq 1..6 无缺口无重复；reconnect：last_seq_before_disconnect=6，replayed_events=3 恰为 [7,8,9]，duplicates=0、gaps=0；residual=0；14/14 断言通过；无 token/key/用户路径泄漏（载荷仅含 transport/pid/时间戳）。
- AC-03：transports 恰含 pipe/tcp/unix，均 available=true、samples=200；chosen 唯一="pipe"，acl_enforceable=true，rationale 同时引用 DACL 回读（has_everyone/has_anonymous=false）与实测时延（p50 21us / p95 34us）；与 fixture（latency-matrix.json、transport-decision.json）对照：transport 集合一致、samples 均 200、chosen 一致（pipe）；p50/p95 有漂移（fixture pipe p50=28/p95=49 vs runtime 21/34）——按 CR R-1 记录为观测差异，不判 FAIL；10/10 断言通过；residual=0。
- fixtures 交叉核对：本轮通过直接读取 fixtures/*.json 完成（009 Harness UI 无 read_text_file 操作入口，4 个页面均未暴露 adapter op 运行界面——记录为 Harness 能力缺口）。fixture sha256 前后一致，未被运行修改。

## 8. 清理检查

- 无残留 ipc-spike 进程（tasklist 无匹配）。
- %TEMP% 下 10 个 `maestro-ipc-spike-*` 会话目录，全部归属验证者自己的直接控制运行（GUI Run 均在 64ms 内死亡，未创建会话）；予以记录、保留未删。
- fixtures / client-scenario.yaml / adapter.json sha256 未变化；未改动任何 tracked 文件；未 commit；未写 D:\WWW\Maestro（只读检查了 009 spawn 源码）。

## 9. 判定

| 场景 | AC | Harness GUI 结论 | 关键观察 |
|---|---|---|---|
| CLIENT-TASK-I0.1-002-01 | AC-01 | **FAIL** | exit=5，bytes=0，64ms；无 actual 可读 |
| CLIENT-TASK-I0.1-002-02 | AC-02 | **FAIL** | exit=5，bytes=0；无 actual 可读 |
| CLIENT-TASK-I0.1-002-03 | AC-03 | **FAIL** | exit=5，bytes=0，68ms；无 actual 可读 |

AC-01..AC-03 本轮均不可判 PASS。按 manifest "exit!=0 → FAIL" 属 FAIL；根因定界指向 009 Harness 子进程观测通道（exit=5=ACCESS_DENIED 数值，仅在 harness 父进程下复现），建议回交：修复 009 Harness 的 adapter spawn（或在 002/编排方侧提供新的观测路径）后重新全量 GUI Gate。002 二进制本身在等效 spawn 语义下的三场景直接运行全部通过（该证据为辅助记录，不构成 client PASS）。

## 10. Harness 终态

未卸载。结束时 Harness 在运行：窗口 PID 38780，daemon RUNNING pid 26228（2026-12-06T03:56:02Z 启动）。重启时宿主级 env `WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS=--no-sandbox`（诊断变通，已注明）。
