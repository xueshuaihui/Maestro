# VERIFIER-REPORT — TASK-I0.1-006 Client Operation Verification

- **tester session id**: `VERIF006-20261206T024828Z-bc0e`
- **验证时间**: 2026-12-06，全程 `caffeinate -dims` 防休眠，每步时间戳见下表与 harness.log 引用。
- **独立性声明**: 本会话为独立 `client_operation_verifier`，未参与 TASK-I0.1-006 实现，未复用实现者结论；所有判定由本 verifier 在真实运行的 Maestro Spike Harness（Tauri GUI）中逐条操作后对照冻结 expected 做出，机器结果未自动等同 PASS。

## 基线

| 项目 | 实测值 |
|---|---|
| 仓库 | /Users/xuesh/www/Maestro（报告中用户路径一律脱敏为 `~`） |
| 分支 / HEAD | `main` / `4743f2d9a246487f8ad4393ee26371ebf1251e38`（`git rev-parse HEAD` 实测，与冻结值一致） |
| **tested_commit_sha** | `4743f2d9a246487f8ad4393ee26371ebf1251e38` |
| OS / 架构 | macOS 26.6.2 (25G83) / x86_64（sw_vers、uname -m 实测） |
| Harness 应用 | 从 `~/Applications/Maestro Spike Harness I0.1-001.app` 启动（未重装） |
| client_build_id / version | GUI About 面板实测：Build **0.1.0 (b542feb)**，git_sha `b542fec780d978de07f1f6b263a52a2afeb099f3`，bundle id `com.maestro.spike.i0.1-001`，build_mode release（截图 10-about-build-info.png） |
| Daemon | RUNNING pid=11961（GUI 状态栏实测） |
| 探测二进制 | `TASK-I0.1-006/target/debug/acp-concurrency-probe`，sha256 `d36b5ad2e80293c87b13b640f6a793fe908df0849e3844f3486b2766341af77e`（与冻结参考值一致，未重编译） |
| 确定性检查 | `--print-evidence` 运行两次输出**逐字节一致**；`evidence_digest = 431a56a903e99346b2028e61b1d01a6aff5f43f52ad40e81891dc5caea630e73`；输出内嵌 counts=0/0/3 与三条 Unknown entry |

## Spike root 与 manifest

- Spike root：GUI 显示 `/Users/xuesh/www/Maestro/docs/spikes/i0.1`（resolution source: saved，启动已记住，无需重新选择；截图 01/02）。
- Manifest：通过 GUI「Choose manifest…」→ NSOpenPanel 逐级双击导航至 `TASK-I0.1-006/client-scenario.yaml` → Open（harness.log：`ui manifest loaded: …TASK-I0.1-006/client-scenario.yaml`，2026-12-06T02:43:07Z）。
- 场景表格：**恰 3 行** — CLIENT-TASK-I0.1-006-01/02/03，acceptance_ref 依次 AC-01/AC-02/AC-03，scenario_mode 均为 diagnostics_path（截图 03）。
- Adapter 注册：启动时 discovery 快照过期（006/adapter.json 晚于上次扫描落盘，当时被记为 skipped dirs: 1），点击 **Rescan adapters** 后 GUI 显示 `TASK-I0.1-001, TASK-I0.1-004, TASK-I0.1-005, TASK-I0.1-006` 注册成功；harness.log：`registered=TASK-I0.1-004,TASK-I0.1-005,TASK-I0.1-006 rejected=1 skipped=1`。**未出现 ADAPTER_UNAVAILABLE**。
- 同 root 中 TASK-I0.1-009 的 adapter.json 被 discovery 拒绝（`operations[1].executable: NOT_ALLOWED_FOR_READ`，红色错误框）——与本任务无关，不影响 006 注册，如实记录。

## 逐场景执行与判定

每条 Run 执行同一机器检查：`read_text_file: fixtures/isolation-matrix.json`（exit=0、bytes=2356、truncated=false）。判定由 verifier 将 actual 内容与该场景冻结 expected 对照做出；结果面板徽标为 HARNESS_OBSERVED + HUMAN（Harness 从不自动打印 PASS，NEEDS_HUMAN × 8 提示仍需本 GUI 验证——本次即由本 verifier 完成）。

| scenario_id | operation 摘要 | 步骤 | expected（冻结） | actual 要点（GUI 结果面板） | verdict | 时间戳 (UTC) |
|---|---|---|---|---|---|---|
| CLIENT-TASK-I0.1-006-01 | AC-01/SC-01 会话事件按 Host Session 正确路由 | 加载 manifest→选中 01→Run→对照 isolation-matrix/concurrency-observations/result.json | status=Unknown；proxy_layer_id_correlation=OBSERVED；session_update=NOT_OBSERVED；error_code=null；不得声称真实路由已验证 | exit=0；stdout 含 SC-01 entry：`"status":"Unknown","proxy_layer_id_correlation":"OBSERVED","session_update":"NOT_OBSERVED","error_code":null`，counts `{"supported":0,"unsupported":0,"unknown":3}`；行徽标 HARNESS_OBSERVED+HUMAN；无任何"真实路由已验证/PASS"升格文字 | **PASS** | Run 02:43:37Z（复跑 02:45:58Z，结果一致） |
| CLIENT-TASK-I0.1-006-02 | AC-02/SC-02 异常不会污染其他 Session | 选中 02→Run→对照 | status=Unknown；request_level_isolation=OBSERVED；session_level_isolation=Unknown；error_codes=[-32602,-32601,-32603]；ids_exact_match=true；不得声称真实 Session 无污染 | exit=0；stdout 含 SC-02 entry：`"status":"Unknown","request_level_isolation":"OBSERVED","session_level_isolation":"Unknown","error_codes":[-32602,-32601,-32603],"ids_exact_match":true`；无 Session 层无污染声称 | **PASS** | 02:45:58Z |
| CLIENT-TASK-I0.1-006-03 | AC-03/SC-03 限制写入 Profile | 选中 03→Run→对照 | status=Unknown；permission_events=NOT_OBSERVED；error_code=null；不得编造权限/Profile 事件 | exit=0；stdout 含 SC-03 entry：`"status":"Unknown","permission_events":"NOT_OBSERVED","error_code":null`；failure_behavior 明确"auto-deny 从未被调用"；无 request_permission/grant/deny/Profile 写入字样 | **PASS** | 02:46:08Z |

三条场景的 actual 原样文本（结果面板 stdout，含 kind/command/exit/bytes/stdout）归档于 `obs/result-01.txt`、`obs/result-02.txt`、`obs/result-03.txt`（内容相同属预期：三条 AC 绑定同一 isolation-matrix 只读操作；仅 `/Users/xuesh` 脱敏为 `~`）。

## 证据漂移对照（GUI vs 冻结文件）

- `fixtures/concurrency-observations.json`：scenario_a ids=[10,11,12]、scenario_b ids=[20,21,22,23]、scenario_c ids=[30,31,32]、scenario_d round2=[60,61,62] / round3=[70,71,72]，与冻结值一致；`spontaneous_events` counts：session_update=0、session_request_permission=0，无 grant/deny、无 Profile 写入。**与 GUI 所示一致。**
- `evidence/result.json`：status=**NOT_TESTED**，scenario_results 01/02/03 全部 **NOT_TESTED**，client_gate NOT_TESTED。**未修改**（升格为 PASS 属后续 state PR 的事）。GUI 状态徽标（HARNESS_OBSERVED/HUMAN，无 PASS）与该文件一致，**无证据漂移**。

## 证据归档

- 截图 11 张（`screenshots/`）：01/02 spike root + discovery（006 已注册）；03 manifest 表格 3 行全景（Run 前 IDLE）；04–07 场景 01 Run 行徽标与 Result 面板/actual；08 场景 02 Result 面板；09 场景 03 Result 面板；10 About build 信息；11 NSOpenPanel 选中 manifest。
- `screenshots/manifest.json`：每张图文件名、bytes、sha256 实算，全部可复核。
- obs/ 三份 actual 原样文本。

## VERIFIER VERDICT: PASS

（3/3 场景 PASS：三条 entry 均诚实保持 Unknown/NOT_OBSERVED，无任何升格、无伪造事件、无证据漂移、exit=0。）

## honest_gaps

1. **AX 模拟输入替代人工**：GUI 操作（Rescan、Choose manifest、Open、逐行 Run、选中行）通过 macOS AXUIElement/CGEvent 合成点击与按键完成（D-12 先例允许），无真实人工输入；所有操作均有 harness.log 时间戳与截图佐证。
2. **NSOpenPanel 键盘输入不稳定**：合成键盘输入在 Go-to-Folder 字段出现乱码/丢字，改用文件浏览器逐级双击导航完成选择；期间多次 go-to 尝试失败（未产生任何加载动作，已截图留痕），最终加载成功有 log 为证。
3. **静态截图、无录屏**：本 spike 无录屏计划；证据为 11 张静态 PNG + harness.log 时间戳链。
4. **discovery 快照过期**：启动时 006 adapter.json 未被纳入（skipped dirs: 1），经 GUI Rescan adapters 恢复；该恢复路径本身已如实记录。
5. **同 root 无关错误**：TASK-I0.1-009 adapter 被 discovery 拒绝（NOT_ALLOWED_FOR_READ），与 006 无关，仅记录不判定。
6. **actual 路径脱敏**：obs/*.txt 中 harness 输出的 `/Users/xuesh` 已替换为 `~`，其余逐字保留。
