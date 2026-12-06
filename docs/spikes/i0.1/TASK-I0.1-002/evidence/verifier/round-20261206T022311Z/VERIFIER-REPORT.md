# Verifier Report — TASK-I0.1-002（独立 Client Operation Verifier）

- Run ID: `verifier-round-20261206T022311Z`
- Tested head: `93ed700633c9276a688e9485d62ec7336895cf74`（`93ed700`）
- Tester: 独立 client_operation_verifier 会话，未参与 TASK-I0.1-002 实现
- D-10 fail-closed 已遵守：所有未在真实客户端 GUI 里执行的项一律记 BLOCKED，未伪造任何 PASS/截图/退出码。

## 0. 总结论

**三条场景全部 BLOCKED（客户端 GUI 通道在本会话不可用），不能出具客户端 PASS。**
作为补充诊断（明确标注为 **非客户端 GUI 证据**，按 DOC-044 §8/D-10 不具备 resolution=OBSERVED 资格），
验证者以 Harness adapter 完全相同的操作（`ipc-spike verify --scenario …`，默认只读、不写 fixtures）
在命令行真实运行了三个场景，均 exit=0 且全部断言通过；这些结果仅作为给 Fix Implementer / 仲裁的参考材料。

## 1. 预检结果（全部真实执行）

| 步骤 | 结果 | 证据 |
|---|---|---|
| 卸载预检（009 uninstall.ps1） | `not installed (no HKCU Uninstall entry for Maestro Spike Harness I0.1-009)`，exit=0 | `logs/uninstall-precheck.log` |
| 安装包 sha256 | `59b1e4fbff20d0b008b62368d91c1cf211d7f1301c8e55cc19279a729d638ab4`，3 373 720 B，**MATCH** | sha256sum 输出 + `logs/install.log` |
| 静默安装（install.ps1） | exit=0，install_root=`%LOCALAPPDATA%\Maestro Spike Harness I0.1-009`，HKCU InstallLocation 一致；smoke `--print-build-info` 返回 harness 指纹 | `logs/install.log` |
| Harness 启动（带 `WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS=--no-sandbox` 宿主级环境变量——VERIFY.md 记录的诊断变通，非产品默认） | 主进程 PID 13544，`MainWindowTitle = "Maestro Spike Harness — TASK-I0.1-009"`，Responding=True；WebView2 宿主与 renderer 进程存活且带 `--no-sandbox`（变通生效） | `logs/harness-process-tree.json` |
| 002 binary `--print-build-info` | exit=0，原文：`{"built_at_utc":"2026-12-06T02:19:03Z","default_transport":"pipe","git_sha":"93ed700633c9276a688e9485d62ec7336895cf74","git_sha_short":"93ed700","product":"ipc-spike","version":"0.1.0"}` — git_sha 与被验证 head **MATCH** | `logs/ipc-spike-print-build-info.log` |

## 2. BLOCKED 原因与已尝试操作（逐项）

BLOCKED 的唯一直接原因：**没有任何被许可的通道能对 Harness GUI 执行点击/读取/截图。**

1. WorkBuddy computer-use 隔离桌面（child_session）：首次 `get_app_state` 返回 `credential_required`（需用户在授权卡片输入电脑登录密码）。已调用 `gui_setup_permission` 4+ 次并累计轮询约 6 分钟（含 45s/90s/120s 等待），授权始终未完成；按技能规则不允许降级到主桌面 `screen` 目标。
2. 主桌面窗口截图（PowerShell .NET `CopyFromScreen` + `Add-Type`）：被安全策略拦截（"Add-Type compiles and loads .NET code at runtime"），尝试 1 次即止，未绕过。
3. 因此：manifest 加载（3 行表格确认）、场景 01/02/03 的 Run 按钮、结果面板读取、auth-matrix/latency-matrix 面板对照、以及全部 GUI 截图，均**未真实执行**，对应结论记 BLOCKED。
4. Harness 确认真实运行在主桌面（进程树 + 窗口标题证据见 §1），但无人能操作它；结束时验证者未关闭该应用（属用户桌面，避免干扰）。

## 3. 场景结论表

| 场景 ID | AC | 结论 | 关键观察 |
|---|---|---|---|
| CLIENT-TASK-I0.1-002-01 | AC-01 | **BLOCKED**（GUI 未执行；CLI 补充运行全部通过） | CLI 补充：4 条 unauthorized attempts 全部 rejected=true，错误码 AUTH_REQUIRED/AUTH_INVALID/AUTH_INVALID/AUTH_EXPIRED，断言 14/14 ok，residual_processes=0；DACL 含宿主注入第三方 SID（见 dacl-deviation-assessment.md） |
| CLIENT-TASK-I0.1-002-02 | AC-02 | **BLOCKED**（同上） | CLI 补充：ping/describe status=ok、correlation_id 非空；同 cid 重放 idempotent_replay=true 且 result_identical；events seq 1..6 严格递增无缺口无重复；reconnect last_seq_before_disconnect=6、缺口 7..9、replayed_events=3、duplicates=0、gaps=0；断言 14/14 ok，residual=0 |
| CLIENT-TASK-I0.1-002-03 | AC-03 | **BLOCKED**（同上） | CLI 补充：transports 恰含 pipe/tcp/unix，各 MEASURED samples=200；chosen 唯一值 "pipe" 且 acl_enforceable=true；rationale 同时引用 DACL 审计（has_everyone/has_anonymous=false、GetNamedPipeClientProcessId 绑定）与时延实测（p50=48µs/p95=84µs）；断言 10/10 ok，residual=0，fixtures.written=false（未覆盖 fixtures） |

## 4. CLI 补充诊断 vs fixtures 交叉核对（非 GUI 证据，仅记录）

来源：`logs/cli-verify-supplementary.log`（三行 NDJSON，exit 均 0）。

- **AC-01 auth-matrix 对照**：actual.acl.dacl_principals 与 `fixtures/auth-matrix.json` 的三条完全一致（SYSTEM `S-1-5-18`、当前用户 `S-1-5-21-…-1001`、第三方 `S-1-5-1000-2002940792-1769172844-1`）；has_everyone=false、has_anonymous=false、has_authenticated_users=false、has_interactive=false、has_builtin_users=false、current_user_present=true、enforceable=true。actual 里 `connection_closed_after_rejection` 字段名未出现，但断言 `every rejected connection was closed → [true,true,true,true]` 覆盖同一性质。actual 自带 `deviations[]`（诚实记录）且 `frozen_expectation_met=false`——实现方如实披露，符合 D-10。
- **AC-03 latency-matrix 对照**：transport 集合 {pipe,tcp,unix} 一致；样本数均 200 一致；chosen 一致（actual="pipe"，`fixtures/transport-decision.json` chosen="pipe"）；`fixtures/latency-matrix.json` 三条均 MEASURED samples=200 字段完整。p50/p95 存在差异（actual pipe p50=48/p95=84 vs fixture 48/159；tcp 82/227 vs 67/142；unix 93/245 vs 58/264）——按 2026-12-06 CR R-1 修订判据仅记为**观测差异，不判 FAIL**。无结构缺失/样本不足/决策矛盾。
- **泄露检查**：三条 CLI 输出与 `fixtures/auth-matrix.json` 中只有字段名/格式描述（`in_current_token`、`token_format` 模板串、`key_channel` 描述），**无任何真实 token 值、HMAC key 或完整用户路径泄露**（用户路径仅出现 `%TEMP%` 措辞与 SID 形式的账户名）。

## 5. 截图

`screenshots/` 目录为空 —— 全部 GUI 截图因 §2 的通道封锁 **BLOCKED**（原因与尝试次数见 §2）。`screenshots/BLOCKED-NOTE.txt` 有书面说明。未伪造任何截图。

## 6. 遗留状态

- 009 Harness：已安装在 `%LOCALAPPDATA%\Maestro Spike Harness I0.1-009`，并在主桌面运行中（PID 13544）。验证者不卸载、不关闭（属用户桌面；如需清理请用 009 `uninstall.ps1`）。
- 无 ipc-spike 残留进程；无 `%TEMP%\maestro-ipc-*` 残留文件（已实际检查）。
- 未修改任何 tracked 文件；fixtures 未被运行覆盖（transport-decision 输出 `fixtures.written=false`）。
- 未执行任何 git commit。
