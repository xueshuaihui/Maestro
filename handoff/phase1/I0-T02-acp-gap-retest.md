# I0-T02 ACP Resume / Permission / Cancel / 错误恢复缺口补测报告

- **实例**：`CV-I0T02-01`（Client Verifier，独立真机验证实例）
- **看板卡片**：`I0-T02`「ACP Resume / Permission / Cancel / 错误恢复缺口补测」（`todo_id: rggtJo`）
- **绑定 HEAD SHA**：`fe57c26b`（完整 `fe57c26bc36425558eb29783ad268edbfaa82316`；仓库 `/Users/xuesh/www/Maestro`，main，工作区干净，`git status --short` 空）
- **验证日期**：2026-12-29
- **口径来源**：线上「02 迭代规划与映射」§11.3（`MiC9dQW41oChI5xW9gwcZjmknWf`）、对齐稿 §2.1 / §3.1（`S2ZDwsma8ig2FGkXn4XcrdGJnpd`）、`BUILD.md` §3、`.rules/engineering.md` §3、`.rules/README.md`、`scripts/client_harness.py` / `scripts/gate_record.py` / `scripts/keyctl.swift`、`tests/scenarios/`
- **范围边界**：只补四项缺口，不重做 I0.1 九包证据；不写业务代码、不改契约/迁移/守卫/CI/规则/冻结场景、不提交 git、不写线上飞书文档、不操作看板状态；等待主 agent 另派独立 Reviewer 复核。

## 1. 场景覆盖与真机环境核验

| 检查项 | 结果 | 命令 / 依据 |
|-|-|-|
| `tests/scenarios/` 场景覆盖 | 仅 `CLIENT-SMOKE-01.json`（`mode: diagnostics_path`，仅 Dev/Diagnostics 读回+截图+press）；**四项缺口均无覆盖场景** | `ls tests/scenarios/`；`tests/scenarios/CLIENT-SMOKE-01.json:1-21` |
| 唯一场景 `--dry-run` | PASS（exit 0，不写文件/不起进程） | `python3 scripts/client_harness.py --scenario tests/scenarios/CLIENT-SMOKE-01.json --head fe57c26b --evidence-dir /Users/xuesh/www/Maestro/evidence/I0-T02 --dry-run` |
| 真机工具链 | 可用：`swiftc`、`screencapture`、`axctl`（由 `client_harness.AXCTL_SWIFT` 现场编译）、`keyctl`（`scripts/keyctl.swift` 编译）、`pnpm`、`cargo` | `/tmp/I0-T02-tools/axctl`、`/tmp/I0-T02-tools/keyctl` |
| 被测二进制身份 | 缓存 release 二进制内嵌 `fe57c26bc36425558eb29783ad268edbfaa82316`；真机 AX 读屏 `Commit` / `Data Source=TAURI_IPC_REAL` / `Mock Mode=DISABLED` 读回一致 | `strings /Users/xuesh/.maestro/cargo-target/release/maestro-desktop`；`/Users/xuesh/www/Maestro/evidence/I0-T02/probe/ax-dump-diagnostics.txt`；`probe/diagnostics.png` |
| `gate.json` 产出 | **未生成**。`client_harness.py` 仅允许 `press/dump_read/screenshot` 且无冻结场景覆盖四项；按口径不伪造 `gate.json`、不新增/改冻结场景，不以 CLIENT-SMOKE-01 PASS 顶替本卡证据 | `scripts/client_harness.py:73,309-353,1021-1057` |
| 前序 I0-T01 证据 | 仅作环境可用性参考；`evidence/I0-T01/gate.json` 绑定 `TASK-SMOKE` / `CLIENT-SMOKE-01`，未顶替本卡任何状态 | `/Users/xuesh/www/Maestro/evidence/I0-T01/gate.json` |

## 2. 四项逐项状态（真机实测口径）

| 缺口项 | 状态 | 实测命令 / 场景 | 依据（真机读屏 + 边界说明） | 证据绝对路径 |
|-|-|-|-|-|
| ACP Session Resume | **UNSUPPORTED** | 真机 GUI 启动 + `axctl dump <pid> 50`；进入「需求工作台」读回「真实分发（ACP）」完整控件树；无冻结场景 | 真机 AX 树仅有「分发需求 / 分发 CLI / 分发 prompt / 发起分发 / 刷新会话记录 / 会话状态筛选 / 日志筛选」，无 Resume / 恢复 / `session/load` 入口；源码边界 `src-tauri/desktop/src/acp.rs:424-514` 仅 `initialize → session/new → session/prompt`，无 `session/load`。协议级 Resume 与 OS×Host 矩阵因此亦为 NOT_TESTED；不作 Client PASS | `/Users/xuesh/www/Maestro/evidence/I0-T02/probe/ax-dump-workitems.txt`、`/Users/xuesh/www/Maestro/evidence/I0-T02/probe/ax-dump-kbd-prompt.txt`、`/Users/xuesh/www/Maestro/evidence/I0-T02/probe/workitems.png`、`/Users/xuesh/www/Maestro/evidence/I0-T02/probe/after-dispatch6.png`；源码 `src-tauri/desktop/src/acp.rs:424-514` |
| ACP Permission | **UNSUPPORTED** | 同上；全量 AX dump 检索 `Permission / 允许 / 拒绝 / request_permission` 无命中 | 真机界面无 ACP 权限请求/审批弹窗或按钮；`acp.rs` 未处理 `session/request_permission` 通知。**注意**：真机截图中央的 macOS TCC「WorkBuddy 想访问其他 App 的数据（不允许/允许）」属 OS 自动化授权弹窗，不是 ACP Permission，不得混同计入。不作 Client PASS | `/Users/xuesh/www/Maestro/evidence/I0-T02/probe/ax-dump-diagnostics.txt`、`/Users/xuesh/www/Maestro/evidence/I0-T02/probe/diagnostics.png`、`/Users/xuesh/www/Maestro/evidence/I0-T02/probe/ax-dump-workitems.txt`；源码 `src-tauri/desktop/src/acp.rs:424-514` |
| ACP Cancel | **UNSUPPORTED** | 同上；AX 树与截图确认无运行中会话取消按钮；`keyctl` 键盘注入填表与 `axctl press 发起分发` 实测 | 真机 GUI 无 `session/cancel` 入口，运行中仅禁用「发起分发」；`acp.rs` 无 `session/cancel`。`src/src/features/launch/LaunchWorkspacePage.tsx:656` 的「撤回」调用 `workflowRun.cancel`（`src-tauri/desktop/src/v2_launch.rs:1742-1995` 的 10s 开工窗口撤回），与 ACP 会话取消不是同一能力，不能顶替。不作 Client PASS | `/Users/xuesh/www/Maestro/evidence/I0-T02/probe/ax-dump-after-dispatch6.txt`、`/Users/xuesh/www/Maestro/evidence/I0-T02/probe/after-dispatch6.png`、`/Users/xuesh/www/Maestro/evidence/I0-T02/probe/probe6-log.json`；源码 `src-tauri/desktop/src/acp.rs:424-514`、`src-tauri/desktop/src/v2_launch.rs:1742-1995` |
| ACP 错误恢复 | **BLOCKED** | 真机 GUI 尝试完整表单操作：`axctl press 需求工作台` → `keyctl activate <pid>` → `axctl press 分发需求` + `keyctl key Down/Return` → `axctl press 分发 CLI` + `Down/Return` → `axctl press 分发 prompt` + `keyctl type '请仅回复 OK，不要调用任何工具或修改文件。'` → `axctl press 发起分发`，随后持续观察约 140s（`probe/logs/stdout6.log` 内有连续 `workflowRun.list` 且无 `execution.dispatchPrompt`；`ax-dump-form6.txt`(20:21:57) → `ax-dump-after-dispatch6.txt`(20:24:19) 两次 `axctl dump` 间隔约 142s、内容一致；`probe6-log.json` 仅逐步记录操作，未单列轮询步骤） | 表单三项读屏均就绪（`H=[对账页要支持差异导出（wi-eedd92cb9a49d9d5）]`、`H=[CodeBuddy CN 5.0.0 (logged-in)（codebuddy）]`、`V=[请仅回复 OK，不要调用任何工具或修改文件。]`），但「发起分发」按钮呈灰色禁用（`src/src/features/work-items/WorkItemsPage.tsx:656` `disabled={dispatchBusy \|\| activeRunId !== null}`）：本机 `~/Library/Application Support/local.maestro.desktop/maestro.db` 有 **12 条 `created` 状态历史 workflow_runs**，使 `activeRunId` 恒非空；`axctl press` 返回 0，但 daemon 日志无 `execution.dispatchPrompt`，无法经真实 GUI 触发 ACP 成功/失败或观察 `acp.prompt.failed` → 失败告警 → 重新分发恢复链路。错误恢复实现边界见 `acp.rs:26-43`、`dispatch.rs:568-670`、`WorkItemsPage.tsx:310-338,740-766`（仅作缺口边界说明，不作为 Client PASS） | `/Users/xuesh/www/Maestro/evidence/I0-T02/probe/ax-dump-form6.txt`、`/Users/xuesh/www/Maestro/evidence/I0-T02/probe/ax-dump-after-dispatch6.txt`、`/Users/xuesh/www/Maestro/evidence/I0-T02/probe/after-dispatch6.png`、`/Users/xuesh/www/Maestro/evidence/I0-T02/probe/probe6-log.json`、`/Users/xuesh/www/Maestro/evidence/I0-T02/probe/logs/stdout6.log` |

> 状态说明：本卡四项均**无**真机 `PASS`；无 `FAIL`（未观察到产品在可操作条件下的功能失败）；`UNSUPPORTED` 三项依据「真机 AX 树无对应入口 + 实现边界无对应协议方法」；`BLOCKED` 一项为本地数据状态阻塞，非产品缺陷定论。

## 3. 实测命令复现清单

```bash
# 1) 场景覆盖校验（dry-run，不落盘）
cd /Users/xuesh/www/Maestro
python3 scripts/client_harness.py --scenario tests/scenarios/CLIENT-SMOKE-01.json \
  --head fe57c26b --evidence-dir /Users/xuesh/www/Maestro/evidence/I0-T02 --dry-run

# 2) 现场编译 AX 读屏与键盘注入驱动（与 harness/keyctl.swift 同源码）
python3 -c "import sys; sys.path.insert(0,'scripts'); import client_harness; open('/tmp/I0-T02-tools/axctl.swift','w').write(client_harness.AXCTL_SWIFT)"
swiftc -O /tmp/I0-T02-tools/axctl.swift -o /tmp/I0-T02-tools/axctl
swiftc scripts/keyctl.swift -o /tmp/I0-T02-tools/keyctl

# 3) 真机启动被测 release 二进制（fe57c26b），身份/控件读屏、键盘填表、分发尝试
#    完整驱动与逐步 exit/stdout 记录见 evidence/I0-T02/probe/probe6-log.json 与 probe/logs/stdout6.log
#    核心序列：
/tmp/I0-T02-tools/axctl front <pid>
/tmp/I0-T02-tools/axctl press <pid> 需求工作台
/tmp/I0-T02-tools/keyctl activate <pid>
/tmp/I0-T02-tools/axctl press <pid> 分发需求 && /tmp/I0-T02-tools/keyctl key Down && /tmp/I0-T02-tools/keyctl key Return
/tmp/I0-T02-tools/axctl press <pid> '分发 CLI' && /tmp/I0-T02-tools/keyctl key Down && /tmp/I0-T02-tools/keyctl key Return
/tmp/I0-T02-tools/axctl press <pid> '分发 prompt'
/tmp/I0-T02-tools/keyctl type '请仅回复 OK，不要调用任何工具或修改文件。'
/tmp/I0-T02-tools/axctl dump <pid> 50
/tmp/I0-T02-tools/axctl press <pid> 发起分发
```

## 4. 与线上「00 现状盘点」三态回填建议（仅建议，不执行线上写入）

| 线上位置 | 当前表述 | 建议（待主 agent / Reviewer 裁决后执行） |
|-|-|-|
| 「00」§2 `NOT_TESTED` 行 | 「ACP Resume/Permission/Cancel 缺口」 | 建议改写为「ACP Resume/Permission/Cancel：UNSUPPORTED（本 HEAD `fe57c26b` 真机 AX 读屏无入口、`acp.rs` 无对应协议方法）；ACP 错误恢复：BLOCKED（本机 12 条 `created` 运行禁用唯一分发入口，待干净数据目录复测）」，绑定本报告 `I0-T02-acp-gap-retest.md` 与 `evidence/I0-T02/probe/`；**不得改写为 PASS** |
| 「00」§3 `ACP Adapter 真实执行` 行 | `[已实现]（有缺口）`；`acp.rs:131` spawn 本机 CLI 走 stdio，M0–M3 真实接单；Resume/Permission/Cancel/OS×Host 矩阵 NOT_TESTED | 建议保留 `[已实现]（有缺口）`，「差在哪」列将 Resume/Permission/Cancel 细化为「当前产品 UNSUPPORTED（无协议方法与 GUI 入口）」，错误恢复补「真机 GUI BLOCKED，待干净环境复测」，OS×Host 矩阵仍 NOT_TESTED；不新增 `[已实现]` 断言 |
| 「02」§11.3 / 对齐稿 §3.1 `I0-T02` | `NOT_TESTED`，出口条件「逐项标 PASS/FAIL/BLOCKED/NOT_TESTED/UNSUPPORTED」 | 建议卡片保持未完成（无 Client PASS），验收备注登记三项 `UNSUPPORTED` + 错误恢复 `BLOCKED`，作为 `I5-T04`「Resume / Permission / Cancel 与人工干预」的输入缺口清单 |

## 5. 阻塞、风险与所需条件

1. **错误恢复 BLOCKED 根因**：本机用户数据目录 `~/Library/Application Support/local.maestro.desktop/maestro.db` 含 12 条 2026-12-27 `created` 状态 workflow_runs，触发前端 `activeRunId !== null` 禁用「发起分发」。解除需干净数据目录或经授权清理非终态 created 运行；Verifier 未修改用户数据（硬边界），亦不得用 IPC/API 直接调 `execution.dispatchPrompt` 顶替 GUI。
2. **缺少冻结场景**：`tests/scenarios/` 仅 `CLIENT-SMOKE-01.json`，harness 仅支持 `press/dump_read/screenshot` 三步，不支持表单键盘注入；四项缺口需另由方案/实现侧补齐可复现 GUI 场景与键盘/读屏口径后再跑 `client_harness.py` 生成绑定 `fe57c26b`（或新 SHA）的 `gate.json`。
3. **OS 级授权干扰**：真机截图出现 macOS TCC「WorkBuddy 想访问其他 App 的数据」弹窗，属 OS 自动化授权，需与 ACP Permission 严格区分；可能影响键盘注入稳定性（probe5 曾出现一次 prompt 未落盘，probe6 加读屏就绪校验后成功）。
4. **不作缺陷定论**：三项 UNSUPPORTED 与一项 BLOCKED 均待主 agent 另派独立 Reviewer 复核；历史 I0.1 九包证据归档于 `baseline-reset-pre`，本轮未重做、未引用其作为 PASS。
