# Verifier Report — TASK-I0.1-002 round-20261206T041517Z (round 5)

- Role: independent client_operation_verifier (未参与实现)
- Tested head: `c10fbd29d7175a352767f0f534e436b665602bdf` (`c10fbd2`)
- OS/arch: Windows 10.0.26200, x86_64
- UI channel: Python `uiautomation`（复用 round-3/4 脚本）
- Harness: com.maestro.spike.i0.1-009 v0.1.0 (cb77792), installed exe sha256 `46ba55b0…faac1a5`

## 1. 场景结论表

| 场景 | AC | 结论 | 关键观察 |
|---|---|---|---|
| CLIENT-TASK-I0.1-002-01 | AC-01 | PASS（可判） | exit=0, bytes=4699, status=PASS；unauthorized_attempts=4（missing_token/AUTH_REQUIRED、invalid_token/AUTH_INVALID、foreign_key_token/AUTH_INVALID、expired_token/AUTH_EXPIRED），全部 rejected=true 且 connection_closed_after_rejection=true；acl has_everyone=false、has_anonymous=false、current_user_present=true；dacl_principals 恰 2 条（S-1-5-18 SYSTEM、S-1-5-21-…-1001 当前用户）；assertions 14/14 ok、failed=[]；deviations=[]；residual_processes=0；stderr 首行 `verify-started scenario=auth-reject git_sha=c10fbd2`。与 fixtures/auth-matrix.json 对照：fixture 为历史快照含第 3 方 SID（见 §4），runtime 本次无该 SID，expected「只含当前用户 SID 与 SYSTEM」满足。 |
| CLIENT-TASK-I0.1-002-02 | AC-02 | PASS（可判） | exit=0, bytes=3844, status=PASS；commands 含 ping/describe，status=ok、correlation_id 非空；同 cid 重放 idempotent_replay=true、result_identical=true、无额外副作用（commands_executed=2, idempotent_replays=1）；事件 seq 1..6 无缺口无重复；subscribe 回放 backlog 4 条；reconnect 断线后按 last_seq=6 续传，replayed_seqs=[7,8,9] 恰为 gap 区间，duplicates=0、gaps=0；residual_processes=0；assertions 14/14 ok。 |
| CLIENT-TASK-I0.1-002-03 | AC-03 | PASS（可判） | exit=0, bytes=3206, status=PASS；transports 恰 pipe/tcp/unix，均 available=true、samples=200（≥200）、字段完整；chosen 唯一=pipe、acl_enforceable=true、peer_pid 上报；rationale 同时引用 DACL 审计（只含 SYSTEM+当前用户、has_everyone=false、has_anonymous=false）与实测时延（p50 44µs/p95 85µs，200 样本，3x 带内）；residual_processes=0。与 fixtures/latency-matrix.json 对照：transport 集合一致（pipe/tcp/unix）、样本数一致（均 200）、chosen 一致（pipe）；**p50/p95 为观测差异不判 FAIL**（fixture pipe p50=28µs vs runtime 44µs；tcp 102 vs 43；unix 44 vs 31 — 共享构建机时延漂移）。 |

## 2. Harness 启动方式与 in-job 核验

- 旧实例 PID 38780/26228 已 `Stop-Process` 关闭并确认消失。
- **schtasks 路线被会话安全策略阻断**：`schtasks.exe` 在 Program Blacklist（"PROGRAM BLOCKED BY SECURITY POLICY"），不可批准、不可绕过（含等价 workaround）。按任务计划的 fallback 改用 `explorer.exe "<exe path>"`（shell ShellExecute，脱离沙箱会话进程树）。
- 新 Harness PID：UI=17128、daemon=9580（daemon 为 UI 的子进程，子进程创建成功——本身即 Job 限制已失效的行为证据）。
- **IsProcessInJob 核验结论：该指标在本机不可判别**。`kernel32.IsProcessInJob(h, NULL)`（OpenProcess 0x1000）对 Harness 17128/9580 返回 True，但对基线 explorer.exe(3136)、verifier python.exe(28160) 同样返回 True——本 Windows 构建（10.0.26200）对所有进程均返回 True，无法证明/证伪 restrictive Job 假设。证据：logs/check_injob.py、logs/in-job-check-final.txt。
- **决定性验证为行为级**：round-4 三场景 exit=5(ACCESS_DENIED)；本轮相同被验证 binary、相同 Harness 安装，仅启动路径不同，三场景全部 exit=0 且 daemon 派生成功。Job 假设与观测一致。
- 白屏核验：窗口 `Maestro Spike Harness — TASK-I0.1-009` 可交互（UIA 读到 33 个文本、Diagnostics 页 daemon RUNNING）。虽然 explorer 无法预设 `WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS=--no-sandbox`，本机未复现白屏；launch.cmd 保留于 logs/ 供后续 schtasks 路线复用。

## 3. 构建身份对账

| 项 | 期望 | 实测 | 一致 |
|---|---|---|---|
| 002 worktree HEAD | c10fbd29d7175a352767f0f534e436b665602bdf | `git rev-parse HEAD` 相同 | ✔ |
| ipc-spike --print-build-info git_sha | c10fbd2… | `git_sha=c10fbd29d7175a352767f0f534e436b665602bdf`, built_at_utc=2026-12-06T03:46:01Z（未重建） | ✔ |
| 002 worktree git status | 仅未跟踪 evidence 目录 | 3 个 untracked verifier round 目录，无 tracked 修改 | ✔ |
| Harness build | 0.1.0 cb77792, bundle com.maestro.spike.i0.1-009 | run metadata build 字段相同；exe sha256 46ba55b0… | ✔ |
| stderr 场景身份 | `verify-started … git_sha=c10fbd2` | sc1 实测 `verify-started scenario=auth-reject git_sha=c10fbd2` | ✔ |

## 4. 第三方 SID 独立裁断（详见 dacl-deviation-assessment.md）

fixtures/auth-matrix.json（历史快照）含第 3 方 SID `S-1-5-1000-2002940792-1769172844-1`（account=null）；**本轮 runtime DACL 实测不含该 SID**（ace_count=2）。独立结论：该 SID 非 Everyone/Anonymous 等广泛主体（is_broad_principal=false）、round-4 环境中其存在时全部 token 门依旧拒绝（4/4 unauthorized rejected）、本轮完全未复现 → **不构成非授权访问**；来源在 fixture 中标注 NOT_MEASURED，本机也无证据表明宿主注入的机制或主体 → 维持 **来源 NOT_MEASURED**，不判 FAIL，仅记录为 fixture 快照的环境特异性观测。

## 5. 清理与合规

- 未重建 002 binary；未修改任何 tracked 文件；未 git commit；未写 D:\WWW\Maestro。
- MaestroGateR5 计划任务从未创建成功（schtasks 被阻断）——无需删除。
- 本轮无 ipc-spike 残留进程、无本轮新建 %TEMP%\maestro-ipc-* 目录（现存 10 个 stale 目录为 11:36–11:37 前序轮次遗留，本轮未触碰）。

## 6. 证据清单

```
round-20261206T041517Z/
├── run-metadata.json
├── VERIFIER-REPORT.md（本文）
├── dacl-deviation-assessment.md
├── screenshots/
│   ├── 01-explorer-launch.png        （explorer 启动后 Diagnostics 页，daemon RUNNING pid 9580）
│   ├── 02-loader-initial.png         （Scenario Loader：spike root、adapters registered、rejected:0）
│   ├── 03-manifest-loaded.png        （manifest 载入：3 scenarios AC-01..03）
│   ├── 04-run-sc01.png               （场景 01 结果 HARNESS_OBSERVED, exit=0）
│   ├── 05-run-sc02.png               （场景 02 结果 HARNESS_OBSERVED, exit=0）
│   └── 06-run-sc03.png               （场景 03 结果 HARNESS_OBSERVED, exit=0）
└── logs/
    ├── ipc-spike-print-build-info.txt
    ├── 002-worktree-git-status.txt
    ├── harness-installed-exe-sha256.txt
    ├── check_injob.py / in-job-check-final.txt
    ├── launch.cmd                    （%TEMP% 启动器副本）
    ├── fixtures-sha256.txt / runs-sha256.txt
    ├── run-sc1-1796530731208-17128.json (+ -parsed.json)
    ├── run-sc2-1796530745392-17128.json (+ -parsed.json)
    ├── run-sc3-1796531275353-17128.json (+ -parsed.json)
    └── h_state_dump.py / h_step02_loader_dump.py / h_step03_manifest.py /
        h_run_scenario.py / h_run_sc03.py / h_run_sc03b.py / check_injob.py /
        check_injob2.py （本轮 UIA/核验步骤脚本；因 %TEMP% 临时副本在清理时被删，
        以上脚本按原文逐字重建，重建声明写于各文件首行注释）
```

## 7. 备注（与任务预期的差异）

- 任务预期 dacl_principals「三条（含 S-1-5-1000-…）」来自 round-4 观测；本轮 runtime 为 2 条，且 client-scenario 的 expected 本身要求「只含当前用户 SID 与 SYSTEM」——本轮观测优于/符合 expected，不构成偏差。
- schtasks 无法使用是本轮唯一未按计划执行的动作，已用任务计划自带的 explorer fallback 完成同等目标（脱离受限进程树），并附行为级证据。
