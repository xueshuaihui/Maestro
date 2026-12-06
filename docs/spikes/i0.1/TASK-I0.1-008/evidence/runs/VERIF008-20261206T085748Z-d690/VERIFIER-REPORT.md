# VERIFIER REPORT — TASK-I0.1-008（独立 Client Operation Verifier）

## 0. 独立性声明

- 角色：`client_operation_verifier`（独立会话，未参与 TASK-I0.1-008 实现，未复用实现者结论）。
- 实现者 `adapter_implementer` 的 `HARNESS_OBSERVED`、`scripts/check_conclusions_matrix.py` 自检、静态文档核对**不**作为本报告的判定依据；所有判定均来自本会话在真实 Harness 中的操作 + 本会话对冻结文件（`read_text_file`）的独立核对。
- 未修改任何已提交文件：本 run 目录全部为新建文件；`fixtures/`、`evidence/result.json`、`evidence/summary.md`、`environment.json`、`TASK-EXECUTION-PLAN.yaml`、`client-scenario.yaml`、`adapter.json`、ADR、`docs/17`、`docs/18`、`iterations`、`tasks.yaml`、任务卡、Ledger 均未改动；无 commit / push。
- GUI 输入全部由 AXUIElement + CGEvent 模拟（无人工点击），见 §8 honest_gaps。

## 1. 基线与身份（实测）

| 项 | 实测值 | 来源 |
|---|---|---|
| 仓库 | `~/www/Maestro` | `pwd` |
| 分支 | `main` | `git branch --show-current` |
| `tested_commit_sha` | `b129746e60bf5b7b4ae94d259efe0ef0bc370175` | `git rev-parse HEAD`（与冻结基线一致，工作区无未提交改动） |
| client_build_id / version | `com.maestro.spike.i0.1-001` / `0.1.0` | GUI About 面板（截图 `07-about-build.png`），非代码推断 |
| Harness build_sha | `b542feb3860b78a6c7f1fd625b5d252d2b0b9bf3`（短 `b542feb`） | GUI About 面板；状态栏 `Build: 0.1.0 (b542feb)` |
| Harness built_at_utc | `2026-12-05T10:48:30Z` | GUI About 面板 |
| Daemon | RUNNING, pid=11961 | 状态栏 + About `data_dir` |
| OS / 架构 | macOS 26.6.2 (25G83), `x86_64` | `sw_vers`、`uname -m` |
| tester session id | `VERIF008-20261206T085748Z-d690` | 本会话自造唯一 ID |
| 验证时间窗 | 2026-12-06T08:57:48Z – 2026-12-06T09:11Z (UTC) | 见各步时间戳 |

说明：Harness 二进制构建于 008 工件之前，008 的 `adapter.json` 由 spike root 在运行时发现并注册（见 §3 步骤 1），因此 build_sha 与 `tested_commit_sha` 不同，二者含义不同（前者=客户端构建身份，后者=被测工件所在仓库 Head）。

## 2. 真实客户端操作步骤（关键时间戳）

| # | 时刻 (UTC) | 操作 | 观测 |
|---|---|---|---|
| 1 | 08:59:28Z | 打开 Scenario Loader，读 spike root 面板 | Spike root = `~/www/Maestro/docs/spikes/i0.1`；resolution source = `saved (last choice, app config dir)`；Discovery 仅 004/005/006 registered → 008 尚未发现（截图 `00`） |
| 2 | 09:00:14Z | 点击 **Rescan adapters** | `Discovery: TASK-I0.1-004, TASK-I0.1-005, TASK-I0.1-006, TASK-I0.1-008 registered · rejected: 4 · skipped dirs: 1`；`Registered adapters: TASK-I0.1-001, 004, 005, 006, 008`（截图 `01`） |
| 3 | 09:03:59Z | **Choose manifest…** → 进入 `TASK-I0.1-008/` → 选 `client-scenario.yaml`（截图 `02`） | 面板标题 "Choose a Scenario Manifest"，目录 TASK-I0.1-008，文件选中 |
| 4 | 09:04:0xZ | Open | 通知栏：`loaded TASK-I0.1-008 · 3 scenario(s) · .../TASK-I0.1-008/client-scenario.yaml`；表头 `acceptance refs AC-01, AC-02, AC-03` |
| 5 | 09:05:52Z | 核对 manifest 表格 | 恰 3 行：`CLIENT-TASK-I0.1-008-01/02/03` ↔ `AC-01/AC-02/AC-03`，scenario_mode 均 `diagnostics_path`（截图 `03`） |
| 6 | 09:06:0x–09:06:12Z | 选中 01 → Run selected | 行 01 = `HARNESS_OBSERVED`；actual `kind=read_text_file / command=read .../fixtures/conclusions-matrix.json / exit=0 / bytes=27853 / truncated=true`（截图 `04`，原文 `obs/result-01.txt`） |
| 7 | 09:07:1x–09:07:20Z | 选中 02 → Run selected | 行 02 = `HARNESS_OBSERVED`；同一矩阵文件 exit=0 bytes=27853（截图 `05`，原文 `obs/result-02.txt`） |
| 8 | 09:09:4x–09:09:50Z | 选中 03 → Run selected | 行 03 = `HARNESS_OBSERVED`；actual `read .../adr/ADR-008-i0.1-conclusions.md / exit=0 / bytes=15818 / truncated=true`（截图 `06`，原文 `obs/result-03.txt`） |
| 9 | 09:10:xxZ | About 面板 | `0.1.0`、build_sha、bundle id、路径（截图 `07`） |

32 位 `bytes` 与磁盘实测一致（矩阵 27853 字节、ADR 15818 字节），说明 actual 读取的是真实文件本体而非占位文本。

## 3. 逐场景判定

### SC-01 / AC-01 — 所有 I0.1 风险都有结论/回退

- **Expected（冻结）**：矩阵与 ADR 覆盖 RISK-001..RISK-015，每项有 conclusion 与 evidence_ref，Unknown/Unsupported 均有回退；24 条能力 + 6 条 I1.1 入口条件；counts 与条目一致。
- **Actual（本会话实测 + 独立核对文件）**：
  - GUI：`HARNESS_OBSERVED`，`exit=0`，`bytes=27853`，actual 含矩阵 JSON 正文（截断到捕获上限，见 honest_gaps）。
  - 独立核对 `fixtures/conclusions-matrix.json`：能力条目 **24**（Supported 2 / PASS 6 / Unsupported 2 / UNSUPPORTED 1 / Unknown 13，合计 24，与 `counts` 逐项相符）；风险 **15**（RISK-001..015，PASS 5 / Unknown 10，合计 15）。
  - 每条能力条目 conclusion 非空；每条 Unknown/Unsupported/UNSUPPORTED 条目 fallback 非空；每条 PASS/Supported 条目有 note 说明其证据与限制。15 条风险全部有 conclusion 与 fallback。
  - `i1_1_entry_conditions` **6** 条，与 ADR §4 六条逐条一致。
  - `evidence_ref` 共 18 个唯一路径（相对 `docs/`），**全部存在**（001/004 为 `evidence/summary.md`，002/003/007/009 为 `evidence/SUMMARY.md`）。
- **判定：PASS**（expect 与 actual 一致；无缺失风险结论/回退，无 counts 不符）。

### SC-02 / AC-02 — 不把未知写成已支持

- **Expected（冻结）**：不存在任何 `source_status ∈ {Unknown, NOT_OBSERVED, NOT_TESTED, NOT_MEASURED}` 被写成 `Supported`/`PASS`；-32000/-32601/-32602/-32603 不得当作能力成功；13 条 Unknown 保持 Unknown。
- **Actual**：GUI `HARNESS_OBSERVED`、exit=0、同一矩阵内容。独立逐条核对：
  - 命中禁升格集合的 9 条（`os_apple_silicon_support` NOT_TESTED、`ipc_cross_os_user_acl_enforcement` NOT_MEASURED、`host_profile_desktop_observation` NOT_MEASURED、`acp_v2_only_semantics` NOT_TESTED、`concurrency_profile_write_boundary` NOT_OBSERVED、RISK-001 NOT_TESTED、RISK-003 NOT_OBSERVED、RISK-008 NOT_MEASURED、RISK-014 NOT_MEASURED）结论**全部为 `Unknown`**，无一条被写成 Supported/PASS。
  - Unknown 条目数 = **13**（能力侧），与 counts 与 ADR 表一致；005 侧 session_new/prompt-completion/permission/resume-load-continuity 保持 Unknown、cancel/close/list 保持 Unsupported(-32601)；006 三条 Unknown（counts 0/0/3，仅 request_level_isolation=OBSERVED）。
  - `-32000`/`-32601`/`-32602`/`-32603` 仅出现在 note/fallback 中描述被阻断路径（如 session/new、prompt、resume、cancel），没有任何一处被表述为能力成功或 PASS。
- **判定：PASS**。

### SC-03 / AC-03 — I1.1 入口条件与签署

- **Expected（冻结）**：actual 含 ADR 内容，且含 `APPROVED`、`2026-12-06`、`正式签字位：待人工补签`；不得出现虚构人名/人已签字；I1.1 入口条件与矩阵一致（6 条）。
- **Actual**：GUI `HARNESS_OBSERVED`、exit=0、bytes=15818、actual 首段为 ADR 正文；其中含 `状态 | Accepted（汇总层 APPROVED；正式签字位待人工补签）` 与 `日期 | 2026-12-06`（截图 `06` 可见）。
  - 独立通读 `adr/ADR-008-i0.1-conclusions.md`：§4 列出 6 条 I1.1 入口条件并逐条引用矩阵条目/证据；§7 签署记录含 `签署判定：APPROVED`、`签署日期：2026-12-06`、`签署主体：Orchestrator（代理汇总…）`、`Tech Lead / Product 正式签字位：待人工补签`，签字位为空行占位；§7 明确"本次签署是代理汇总记录，不是人工签名；未虚构任何自然人姓名"。全文未出现任何自然人姓名，也未宣称已有真人签署。
  - 与矩阵一致性：ADR §3 Unknown/Unsupported 清单 13 行覆盖与 `i1_1_must_not_claim`（12 条）一致。
- **判定：PASS**。

## 4. 证据一致性（漂移检查）

| 检查 | 结果 |
|---|---|
| `evidence/result.json` 的 `status` | 仍为 `NOT_TESTED`（未改动） |
| `client_scenarios` 三条 | 均 `NOT_TESTED`，`actual=null`（未改动） |
| GUI vs 文件 | GUI 徽标是 `HARNESS_OBSERVED`（harness 词表，**不是** PASS），与文件 `NOT_TESTED` **不冲突**，无证据漂移 |
| `evidence/summary.md` | 声明"客户端 Gate 未执行 / result 保持 NOT_TESTED"，与 GUI 观测一致 |
| 矩阵 counts vs `result.json.conclusion_summary` | 24/15/6、分别 2/6/2/1/13 与 5/10 全部一致 |

## 5. `docs/iterations/I0.1-session.md` PR 号抽查（对照真实 PR）

| Task | 记录（机 A / 机 B） | `gh pr view/list` 实测 | 一致 |
|---|---|---|---|
| 001 | #9 实现 / #10 状态 | 9 feat(TASK-I0.1-001) Tauri 客户端；10 state(...completed) | 是 |
| 004 | #20 / #22 | 20 ACP initialize probe；22 client gate PASS | 是 |
| 005 | #27 / #29 | 27 session lifecycle probe；29 completed | 是 |
| 006 | #31 / #32 | 31 concurrency isolation；32 completed | 是 |
| 002 | #33 / #34 | 33 IPC transport spike；34 completed (verified head c10fbd2) | 是 |
| 003 | #36 / #37 | 36 DSH CLI probe；37 completed | 是 |
| 007 | #41 / #42 | 41 实现（re-merge，含 #39 早合入 → #40 revert）；42 completed | 是（含 revert 链条属实） |
| 009 | #25 / #26 | 25 跨平台 Windows Harness；26 completed (verified head cb77792) | 是 |

## 6. 截图证据

`screenshots/` 共 **8** 张 PNG，`screenshots/manifest.json` 记录每张的 file / bytes / sha256（实算）/ captured_at_utc。

| 文件 | 内容 |
|---|---|
| `00-spike-root-before-rescan.png` | 初始状态：spike root 已解析，008 未注册 |
| `01-spike-root-rescan.png` | Rescan 后：008 注册；rejected 4（002/003/007/009 的 executable 操作被拒，符合声明式 describe 的只读限制） |
| `02-manifest-picker.png` | Choose manifest… 面板，TASK-I0.1-008 目录，`client-scenario.yaml` 选中 |
| `03-manifest-table.png` | 3 行 manifest 表格（ID / acceptance_ref / mode / status） |
| `04-result-01.png` | SC-01 结果面板（HARNESS_OBSERVED / exit=0 / bytes=27853 / actual 正文） |
| `05-result-02.png` | SC-02 结果面板 |
| `06-result-03.png` | SC-03 结果面板（行 03 HARNESS_OBSERVED，actual 为 ADR 正文，含 APPROVED / 2026-12-06 / 待人工补签） |
| `07-about-build.png` | About 面板：0.1.0 (b542feb)、bundle id、build_sha、路径 |

## 7. 结论

```
VERIFIER VERDICT: PASS
```

三条冻结场景 SC-01/SC-02/SC-03 全部 PASS（3/3）。任务级 PASS 只表示客户端验证闭环完成：矩阵与 ADR 的能力面仍为 13 `Unknown` / 2 `Unsupported` / 1 `UNSUPPORTED`，未被本报告升格。`evidence/result.json` 按规则未改动，仍为 `NOT_TESTED`。

## 8. honest_gaps

1. **GUI 输入为 AX 模拟**：TCC 拒绝 AppleScript/System Events（`-10004`，与 RISK-009 记录的 Automation 限制一致），本会话改用 `AXUIElement`（AXPress / 设置 AXValue / AXConfirm）+ CGEvent 鼠标与滚轮驱动，**无人工点击**。因此本报告不能声称"人眼在真实窗口点击"这一项；截图与 AX 文本是唯一观测面。
2. **actual 在 GUI 中被截断**：`truncated=true`，`stdout` 只保留约 8 KB（矩阵 27 853 / ADR 15 818 字节）。`obs/result-01..03.txt` 即 GUI 中 actual 原文；完整内容由本会话直接读取文件核对，二者 bytes 一致。03 的 `正式签字位：待人工补签` 位于 ADR §7（超出截断），该条以"文件通读 + GUI 头部记录（状态行同名表述）"双重核对。
3. **窗口多次自动隐藏**：验证过程中 Harness 窗口数次消失（需 `open -b` 重新唤起），已加载的 manifest 与结果状态保留、未重跑，对判定无影响；但"窗口为何隐藏"未定位（疑似失焦/托盘行为）。
4. **数据目录中的运行元数据**：Harness 自动写入 `~/Library/Application Support/com.maestro.spike.i0.1-001/runs/run-*.json`（21 个，含历史会话）。本 run 未复制这些文件（保持只读），仅在通知栏观测到写入回执。
5. **`ipc_transport_named_pipe` 的判断口径**：其 `source_status=SELF_RUN_OBSERVED`、`conclusion=Supported`。它不是冻结禁升格集合中的值，且矩阵/ADR 均注明"fixture 记录的真实测量，非客户端验收"，故不判 FAIL；但这是唯一一条 `Supported` 来自实现者自测而非独立观测的能力条目，建议 I1.1 复核时按同等口径重测。
6. **caffeinate**：第一次 `caffeinate -dims` 因父 shell 结束被终止（未生效）；随后以受管后台方式重启（PID 38767），覆盖了后续验证与归档阶段，结束时已 `kill`，见 §9。
7. **未执行**：CR / QA / E2E / 安全 Gate 不在本角色范围；`python tests/test_i0_1_evidence.py` 未运行（其期望 exit 1 依赖 result.json 状态，本角色不改 result.json）。

## 9. 清理

- caffeinate：PID 38767 已终止（`kill`），确认无残留。
- Harness：保持运行（未卸载、未清数据），供后续 Gate 复用。
