# PCR-002 — 真实客户端门的 Harness adapter 注册域边界（D-K3 修正）

| 字段 | 记录 |
|---|---|
| PCR ID | `PCR-I1.1-001-002` |
| 任务 | `TASK-I1.1-001` |
| 决策编号 | `D-07`（计划 `decision_briefs`）/ 卡片 `D-K10` |
| 决策级别 | **D2（计划/契约变更）** —— `docs/42_任务细化决策分级与人类审批边界.md:66` |
| 提出 | Project Orchestrator（在执行 G-CLIENT 时实测发现，非推断） |
| 审批人 | 项目维护者（dev-machine-a 人类维护者） |
| 审批日期 | 2026-12-06 |
| 批准记录载体 | `iterations/I1.1-session.md` 的「执行期计划变更（D2，已批准）」节 |
| 审批结论 | **批准**：按其边界修正两条客户端场景的 `expected_result` / `ui_steps` / `failure_or_recovery`，并在证据中逐字记录 `ADAPTER_UNAVAILABLE` |
| 冻结基线 | `client-scenario.yaml` 与 `TASK-EXECUTION-PLAN.yaml` 由 claim PR `d60e8fc` 冻结于 `594b45c` |
| 状态 | `APPROVED` / `APPLIED` |

## 1. 原假设（D-K3，已被实测推翻）

D-K3 与两条场景的冻结文案假设：在 I0.1 已交付的真实 Tauri Spike Client Harness 上加载 `TASK-I1.1-001/adapter.json`，点 Run 后结果面板显示 `HARNESS_OBSERVED`，并展示 `toolchain-versions.json` 与 `ci-plan.json` 供 verifier 逐项比对。

## 2. 实测事实（在真实客户端上复现，非代码推断）

在按 PR Head SHA `a8e04dae9148e29d4d482bfcd9b799812d8f1b90` 构建并安装的 Harness（`Build: 0.1.0 (a8e04da)`，`build_fingerprint.git_sha` 与 Head 一致）上执行：

1. 通过 Scenario Loader 载入 `docs/iterations/i1.1/TASK-I1.1-001/client-scenario.yaml` → 横幅 `loaded TASK-I1.1-001 · 2 scenario(s)`，表格恰 2 行，ID 为 `CLIENT-TASK-I1.1-001-01/-02`，`acceptance_ref` 依次 `AC-01/AC-02`。**manifest 解析正确。**
2. 点击 `Run all scenarios` → 结果面板返回：

   ```
   ADAPTER_UNAVAILABLE: TASK-I1.1-001 — no scenario adapter is registered in this
   Harness build for TASK-I1.1-001. The scenario was not executed.
   ```

3. 根因（代码级）：`spikes/i0.1/TASK-I0.1-001/src-tauri/src/discovery.rs` 的 `is_task_dir_name` 用
   `name.strip_prefix("TASK-I0.1-")` 判定任务目录，`scan()` 对不匹配者记
   `"<name>: not a TASK-I0.1-### directory"` 并跳过。日志侧证据：
   `ui adapter discovery root=<...>/iterations/i1.1 registered=none rejected=0 skipped=1`。
   因此 `TASK-I1.1-###` 目录**在结构上无法注册**，`ADAPTER_UNAVAILABLE` 是确定性结果，换 spike root、重开应用、重装客户端都不会改变。

截图（相对本文件；provenance 与各图 sha256 见 [该目录 README](evidence/runs/VERIF-I1.1-001-01/README.md)；
这 4 张是 `a8e04da` 树上的**边界观察证据，不是客户端验证结论**，Head 上的等价观测由独立 verifier 另存）：

1. [01-manifest-loaded.png](evidence/runs/VERIF-I1.1-001-01/screens/01-manifest-loaded.png) —— 横幅 2 行场景、ID 与 AC 映射
2. [02-run-adapter-unavailable.png](evidence/runs/VERIF-I1.1-001-01/screens/02-run-adapter-unavailable.png) —— 两行 `ADAPTER_UNAVAILABLE` 与 discovery 日志
3. [03-diagnostics-daemon-running.png](evidence/runs/VERIF-I1.1-001-01/screens/03-diagnostics-daemon-running.png) —— `Daemon: RUNNING` 与 heartbeat
4. [04-platform-limitations.png](evidence/runs/VERIF-I1.1-001-01/screens/04-platform-limitations.png) —— 平台范围与已知限制

## 3. 变更内容

| 项 | 变更前（冻结文案） | 变更后（已批准） |
|---|---|---|
| 01 的 `expected_result` | 结果面板显示 `HARNESS_OBSERVED`；版本/指纹与实测一致；6 条命令 exit 0 | 客户端在 Head SHA 真实启动且 `git_sha` 一致；manifest 恰 2 行且 AC 映射正确；Daemon 运行且 heartbeat 新鲜；6 条命令 exit 0 且与 `toolchain-versions.json` 一致；`ADAPTER_UNAVAILABLE` 作为注册域边界**逐字记录**（既不构成 adapter 执行 PASS，也不构成 FAIL） |
| 02 的 `expected_result` | adapter 展示内容与实际执行一一对应 | ci-plan 五类检查独立复现且 exit code 与 `expected_exit` 一致；`ci_plan_sync` 通过；远端 Actions 如实记录；`ADAPTER_UNAVAILABLE` 逐字记录 |
| `ui_steps` | 选行 → Run → 读面板工件 | 载入 manifest 核 2 行 → Diagnostics 核 Daemon → Run all scenarios 记录边界 → 由 verifier 从仓库直读工件并独立执行命令 |
| `failure_or_recovery` | `ADAPTER_UNAVAILABLE → BLOCKED` | `ADAPTER_UNAVAILABLE` 属已批准边界，**不得判 FAIL，也不得冒充 adapter 执行 PASS**；命令 nonzero / 指纹不符 / 场景行数或映射错误仍为 FAIL |

## 4. 为什么不选另外两条路

| 方案 | 结论 | 理由 |
|---|---|---|
| A. 改 I0.1 Harness 的 discovery 使其接受 `TASK-I1.1-###` | 否 | 属跨迭代修改已验收的 I0.1 工件，需重建 I0.1 证据链（含已归档的 `VERIF008` 轮），代价远大于收益；且 001 并不依赖 adapter 绑定执行 |
| B. 判 001 的 G-CLIENT 为 FAIL/BLOCKED，等 002 真客户端 | 否 | 会让 I1.1 全池被 001 堵死（001 是唯一 L1 任务），且 001 的受影响流程本身是可验证的 |
| C. 按注册域边界取证（**采纳**） | 是 | 仍是真实客户端真实操作（启动 / 导航 / 载入 / 读面板 / 真实 Daemon），只是不再声称 adapter 绑定执行；边界逐字留证，不冒充 PASS |

## 5. 影响、残余风险与可逆性

- **不降级的部分**：客户端门依旧是「真实客户端真实操作」，不是 Mock、不是直接调 API、不是只看截图。`ADAPTER_UNAVAILABLE` 被逐字记录而非抹去。
- **残余风险 R-08**：本任务不再验证「adapter 绑定执行」这一层。该层在 `TASK-I1.1-002` 交付真客户端（`client_kind: maestro_desktop_client`）后必须重新覆盖；在此之前不得声称「客户端全链路已验」。
- **可逆性**：恢复原 `expected_result` 一行即可回到旧口径（但会重新阻塞 001），无数据、契约或运行时影响。

## 6. 边界声明

本文件是**决策记录**，不构成任何 Gate 结论。`CLIENT-TASK-I1.1-001-01/02` 的最终判定权在独立 `client_operation_verifier`；`evidence/result.json` 的 `status` 在本轮重验前保持 `NOT_TESTED`。
