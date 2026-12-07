# PCR-I1.1-015-001 — Write scope 扩容（D2）

| 字段 | 记录 |
|---|---|
| PCR ID | `PCR-I1.1-015-001` |
| 任务 | `TASK-I1.1-015` |
| 决策级别 | **D2（计划/契约变更）** |
| 提出 | Planner（DoR 检查发现交付物必然溢出契约写范围，2026-12-08 01:2x GMT+8） |
| 审批人 | 项目维护者（WorkBuddy 会话选择「精确扩容四条」，2026-12-08） |
| 审批结论 | **批准**：按交付物精确追加四个写范围，不做整树宽口径 |
| 状态 | `APPROVED` / `APPLIED` |

## 1. 变更内容

| 项 | 变更前 | 变更后（已批准） |
|---|---|---|
| `write_scopes` | `src-tauri/desktop/`、`src/src/features/diagnostics/`、`src/src/shared/api/ipc.ts` | 追加 `src/src/app/`、`src/src/ipc.test.ts`、`src/src/state-machine.test.ts`、`docs/` |

四条追加的**逐条必要性**（均为「不改就无法交付」而非顺手扩边界）：

1. **`src/src/app/`**：`App.tsx` 是唯一持有 `IpcClient`、`useReducer(pageReducer)`、`lastStatus`/`rawResponse` 的地方。
   AC-01 要求 Diagnostics 显示真实回包，AC-02 要求 Daemon 终止后**状态翻转**（必须有不依赖用户点击的轮询），
   AC-03 要求关闭入口对账 `correlation_id`。三者都要在 `App.tsx` 增加轮询、关闭调用与健康时间线的状态源。
   若把轮询塞进 `DiagnosticsPage`，`App.tsx` 仍必须多传一个 `client` prop，一样越界，却会破坏 002 已 Gate 的
   「页面只接收快照、不自己发 IPC」的分层。
2. **`src/src/ipc.test.ts`**：第 33 行断言 `ALLOWED_COMMANDS` **恰好**是
   `["system.getStatus", "system.getVersion"]`。`system.shutdown` 一放行，该断言必然失败；
   它正是 002 留下的「命令白名单不得漂移」守护，必须在本任务内被改成三条，而不是删掉或放宽。
3. **`src/src/state-machine.test.ts`**：TC-043 的 7 条用例住在这里。健康轮询会新增一条状态迁移
   （`ready ↔ offline` 由真实 Daemon 存活驱动），必须在同一批用例里补成功/失败/边界/恢复，
   否则 TC-043 的覆盖会在没人察觉的情况下变窄。
4. **`docs/`**：本仓库的证据（`result.json`、`SUMMARY.md`、六类 Gate 报告、客户端取证）与 ADR 均落在 `docs/` 下，
   且 `docs/SHA256SUMS.txt` 是受守卫的清单；不写 `docs/` 等于无法提交任何证据。

## 2. 未纳入的范围（明确不做）

| 路径 | 不做理由 |
|---|---|
| `contracts/` | 卡片与 D2 口径均要求复用 `system.getStatus`/`system.shutdown` 与 `daemon.health.changed`，**不新增 command/event/schema**。本任务对契约零改动 |
| `src-tauri/crates/` | 003 才在 `maestro-daemon` 上实现单实例锁与进程监督；015 的最小 Daemon 建在 `desktop/` 内 |
| `.github/workflows/` | 本任务无新增 CI 步骤需求；014 已确立「不碰 workflow」的口径（token 无 `workflow` scope） |
| `src/src/features/navigation/` | 不得新增一级导航项；Diagnostics 仍是既有入口，健康区块挂在页内 |
| `migrations/` | 无数据模型变更 |

## 3. 影响与残余风险

- **影响**：CR 的「越界文件数 = 0」判据仍成立且可审计——四条新范围都是具体文件或具体目录，
  不是整棵 `src/src/`。`tests/test_task_readiness.py` 要求卡片逐个写全写范围，故卡片
  `Implementation Contract` 的 Write Scopes 段同步追加四条。
- **残余风险 R-1**：`src/src/app/` 是目录级范围，理论上可容纳与本任务无关的改动。
  缓解：计划 WP-002 要求 CR 在 `diff_vs_pcr_write_scopes` 里**逐个列出** `src/src/app/` 下的改动文件并说明与哪条 AC 相关。
- **可逆性**：四条均为追加，回退即删除对应行；不引入任何契约或产物变更。
