# M1 迭代会话记录（会话稳定性与多轮执行、错误/超时恢复、日志可观测）

MODE=EVENT @ 2026-12-18T17:50:00Z | machine=dev-machine-a | tier_c_client_gate=lightweight-3step (PLAN-002 v2.0.0)

> 本迭代以 `docs/13`（PLAN-002 v2.0.0）轻量 3 步流程为准：构建 + 真实客户端演示 + 冒烟回归（D-RPLAN-001 下六门全绿/独立 CR-QA-ClientVerifier/新 SHA 全量重跑条款在 M0–M3 暂停适用）。
> M1 排期由 M0-D10 冻结：`docs/12` §5.1、`M0-session.md` §7（2026-12-30 ~ 2027-01-05，M1-D1~D4）；MVP 基线 `65296be2`（schema 1.4.0 / 契约 1.7.0 / 命令表面 17）。

## 1. 当前状态一览

| 字段 | 值 |
|---|---|
| 迭代 | M1（当前唯一活跃迭代；看板 `rwNETI`） |
| 路线 | `PROJECT_BOOTSTRAP → I0.1 → M0 → M1 → M2 → M3 → V1.0 → I1.9 → I2.0` |
| 流程 | PLAN-002 v2.0.0 轻量 3 步（构建 / 真机演示 / 冒烟回归） |
| 当前日 | M1-D1（2026-12-30 计划量）—— **DONE**（12-18 本机提前：同一需求连续两轮分发、run_no 1→2、历史保留+逐轮回看+重启恢复 PASS） |
| 下一个 | M1-D2（2026-12-31）—— 错误/超时恢复：ACP 失败/超时明确终态、看板回落与可重试（看板 `rCs3lT`） |

## 2. M1 按天进度（`docs/12` §5.1）

| 日 | 日期 | 增量 | 状态 | 证据 |
|---|---|---|---|---|
| M1-D1 | 2026-12-30 | 多轮执行底座：同一需求可连续发起第二次分发，`run_no` 递增、历史 run 与日志保留不覆盖 | **DONE**（12-18 本机提前） | 本文件 §3；`scripts/m1_d1_demo.py` 真机两轮 PASS（§3.3），`evidence/m1-d1/gate.json` `real_client_operation: PASS`，5 张截图；冒烟回归 `m0_smoke.py` exit 0 |
| M1-D2 | 2026-12-31 | 错误/超时恢复：ACP 失败/超时明确失败终态与可读错误、看板回落「待开始」、可幂等重试 | TODO | 看板 `rCs3lT` |
| M1-D3 | 2027-01-04 | 长任务不阻塞：分发执行与 daemon IPC 解耦（异步/后台执行 + 状态查询） | TODO | 看板 `rMRYbO` |
| M1-D4 | 2027-01-05 | 日志可观测 + M1 验收 Demo：终态/耗时/错误/筛选，真实客户端 Demo + 录屏 + 冒烟回归 | TODO | 看板 `rnddbY` |

## 3. M1-D1 增量与证据（2026-12-18 本机）

M1-D1 验收：真实客户端连续两轮分发同一需求：会话记录 ≥2 行、各轮输出可回看、重启后仍在（`docs/12` §5.1；看板 `rFPj2Q`）。

### 3.1 验收标准核对

- [x] 同一 Work Item 可连续发起第二次分发（不需要重新建需求）
- [x] `workflow_runs.run_no` 1 → 2 递增，且每轮有独立 `workflow_run_id` / `execution_streams` 流
- [x] 两轮 `acp.prompt.completed` 调用日志独立保留，各轮 `assistant_text` / `prompt` 不覆盖
- [x] 需求工作台「会话记录（2）」显示两行（第 2 轮 / 第 1 轮），点击任一行「最近执行结果」卡片切到该轮（标题含 `第 N 轮`）
- [x] 全进程退出重启后：需求、看板「完成（1）」、会话记录（2）、两轮输出逐一点击仍可回收
- [x] 端到端冒烟回归 `scripts/m0_smoke.py` exit 0（§3.4）

### 3.2 实现（不改契约/不改 schema）

- **后端 `src-tauri/desktop/src/dispatch.rs`**：`execution.dispatchPrompt` 原先已按 `MAX(run_no)+1` 递增，但分配在写事务之外、run id 仅含毫秒盐值（同毫秒两轮会撞 id），且插入使用 `ON CONFLICT DO NOTHING`。改为**同一事务内**分配 `run_no` 并写 `workflow_runs` + `execution_streams`，run id 改为 `run-m0-{salt}-{run_no}`（同一毫秒连续两轮也唯一），`workflowRun.list` 排序改为 `created_at DESC, run_no DESC, workflow_run_id DESC`（最新轮在前）。未改命令表面（仍 17）、事件/契约（1.7.0）、schema（1.4.0）。
- **前端**：
  - `ipc.ts` 新增纯函数 `formatRunRound({ run_no }) → "第 N 轮"`；`WorkItemsPage.tsx` 会话表「轮次」列与「最近执行结果」卡片标题使用该函数，切换需求时清空上一需求残留的选中轮次/输出/日志；页面说明补 M1-D1 多轮提示。
  - 测试：前端 IPC 80（+1 M1-D1 轮次格式与 `asWorkflowRun` 正数校验）+ 组件 32 全绿；desktop `cargo test --lib` 87/87（+1 双轮事务/历史/事件测试），`cargo fmt`/`clippy -D warnings` 干净。
- **脚本**：新增 `scripts/m1_d1_demo.py`（隔离空库 + 真实 release GUI + 真实 ACP 两轮 + 重启恢复 + 5 张截图）；`scripts/m0_smoke.py` 的 `keyctl` 增加 `clear`（Cmd+A + Backspace，修复中文输入法下受控 textarea 无法替换文本）并修正无参子命令参数守卫；`scripts/m1_d1_demo.py` 自带 `rowctl` 点击最上方可见的「第 N 轮」表格单元格与分页滚动定位。均为 scripts 工具层，不改产品代码。
- **提交**：`6af2727a`（产品 + 初版脚本）→ `1c6a73ad`（脚本健壮性修复；本文件 §3.3/§3.4 的 release 二进制内嵌 commit 即此提交）。

### 3.3 真机两轮演示（真实 GUI + 真实已登录 CodeBuddy CN CLI / ACP）

- **一跑命令**：`python3 scripts/m1_d1_demo.py --skip-build --timeout 180`（本机最终实测 exit 0）。脚本先备份真实 DB、清空并重建隔离库（空库经 GUI `Create / Migrate` 迁到 schema 1.4.0），`finally` 原样还原真实 DB，可重复运行。
- **结果**：`evidence/m1-d1/gate.json`：`scenario=M1-D1-MULTI-ROUND`、`head=1c6a73ad`、`real_client_operation: PASS`、`verdict: PASS`，21 个步骤全 PASS；`evidence/m1-d1/report.json` 完整留档。
- **关键实测**：
  - 真表单创建需求：`wi-d072dcdfbbb190e1`（`M1-D1-MULTI-ROUND`）。
  - 第 1 轮 prompt `Reply with exactly: M1-ROUND-1-OK` → `state=DISPATCHED ... run_no=1`，DB：`run-m0-d072dcdfbbb1bc10-1` `run_no=1 completed`，日志 `assistant_text` 含 `M1-ROUND-1-OK` 且不含第 2 轮 token，`prompt` 精确为第 1 轮 prompt、`stop_reason=end_turn`；GUI 会话记录（1）并回收输出。
  - 第 2 轮（同一需求，清空 prompt 后）`Reply with exactly: M1-ROUND-2-OK` → `run_no=2`，DB：两轮 `run_no=[1,2]`、run id 不同、均 `completed`，第 1 轮日志原样保留、第 2 轮日志 `prompt` 精确为第 2 轮 prompt 且 `assistant_text` 含 `M1-ROUND-2-OK` 不含第 1 轮 token；GUI 会话记录（2）。
  - 逐轮回看：点击会话行 → 结果卡片 `workflow_run_id=...-1 stop_reason=end_turn`（第 1 轮）与 `...-2`（第 2 轮）切换正确，标题显示 `第 1 轮` / `第 2 轮`，旧轮输出被替换。
  - `Cmd+Q` 正常退出 `exit_code=0` → 全进程重启：需求标题、完成（1）、会话记录（2）读回；点击两行分别回收两轮输出，结果卡片随点击切换。
  - 截图（gitignored 本机留档）：`evidence/m1-d1/screenshots/d1-round1-done.png`、`d1-round2-done.png`、`d1-round1-recall.png`、`d1-round2-recall.png`、`d1-after-restart.png`；日志 `evidence/m1-d1/logs/`。

### 3.4 冒烟回归（D9 脚本）

- `python3 scripts/m0_smoke.py --skip-build --timeout 180` → exit 0（`evidence/smoke/gate.json`：`head=1c6a73ad`、`real_client_operation: PASS`，14 步全 PASS，隔离空库 `wi-ef803d8b07721f45` accepted，`finally` 还原真实 DB）。D9 冒烟覆盖单轮全链路 + 重启恢复，未回归。

### 3.5 门禁与发现

- 前端 `pnpm typecheck` / `pnpm test`（80 IPC + 32 组件）/ `pnpm lint` / `pnpm build` 全绿；desktop `cargo test --lib` 87/87、`cargo fmt --all -- --check`、`cargo clippy --all-targets -- -D warnings` 干净。
- 文档/契约守卫：`tests/test_document_contracts.py`（commands=148 events=62 schema_defs=246...）、`tests/test_doc_encoding.py` 全绿；`docs/SHA256SUMS.txt` 校验仅 `tasks/tasks.yaml` 基线既有失配。
- **事件去重语义发现（非缺陷，记录约束）**：事件 id 由冻结规则 `evt-sha256(event_type, aggregate_type, aggregate_id, previous_state, state)` 确定（`docs/10`）。同一 Work Item 第二轮 `running→accepted` 与第一轮 `(running→accepted)` 完全相同，按事件存储规则折叠为同一已提交事实（`ON CONFLICT(event_id) DO NOTHING`），`work_item.status.changed` 累计 3 条而非 4 条；逐轮状态事实由 `workflow.run.state.changed`（aggregate_id 为每轮唯一 run id）完整保留（两轮各一条 `completed`，单测 `m1_d1_second_dispatch_increments_run_no_and_keeps_history` 断言）。不修改冻结事件派生规则；M1-D4 日志可观测如需逐轮看板事件时间线，可另立 additive 事件/字段决策。

## 4. 决策记录（M1-D1，D0 可逆执行细节）

| 决策 ID | 级别 | 结论 | 依据 |
|---|---|---|---|
| M1-D1-RUNALLOC | D0（可逆实现细节） | `run_no` 分配与 run/stream 写入合并到同一事务；run id 加 run_no 后缀；`workflowRun.list` 同时间戳按 run_no 倒序 | 多轮场景下同毫秒连续分发不能撞 id，历史轮次必须各自独立且最新在前；不改契约/schema/命令表面 |
| M1-D1-UIROUND | D0（可逆 UI 细节） | 会话表与结果卡片显示「第 N 轮」；切换需求清空上一需求的选中轮次；纯函数 `formatRunRound` 纳入 IPC 单测 | M1-D1 要求「逐轮回看」；不改 IPC 返回字段（`WorkflowRun.run_no` 已冻结） |
| M1-D1-EVENTDEDUPE | D0（记录约束，不改） | 接受 `work_item.status.changed` 相同 (prev,state) 对折叠为同一事实；逐轮状态以 `workflow.run.state.changed` 为准 | 事件 id 由 `docs/10` 冻结的确定性预镜像派生，additive 事件派生变更超出 D1 范围 |
| M1-D1-TOOLS | D0（可逆脚本工具） | `keyctl` 增加 `clear` 并修正无参守卫；demo 自带 `rowctl` 按最上方可见「第 N 轮」点击 | 真机受控 textarea 需真实清空才能输入第二轮 prompt；结果卡片/outcome 重复 run id 会干扰按文本点击 |

## 5. 已知问题 / 下一日待办

- M1-D2（2026-12-31，看板 `rCs3lT`）：错误/超时恢复——ACP 失败/超时明确 failed 终态与可读错误、看板回落待开始、幂等重试。当前 dispatch 失败路径已写 `acp.prompt.failed` 日志 + run failed + 看板回 draft（D8/D6 既有），D2 需真机可重复验收与可读错误/重试补强。
- M0 带入的 6 项待办保持登记于看板 `rLGj90`（macOS 安装包、首次启动自动扫描、同步 ACP 阻塞 IPC、固定 M0 骨架、日志可观测有限、仓库基线债务），D3/D4 分别承接阻塞与日志项。
- 无新增阻断性缺陷。

## 6. 看板同步

- 固化规则：每个 Mn 在「提交推送 + 本文件登记」的同一轮内同步看板——开始执行置 `running`（进行中），验证通过并推送后置 `done`（完成）并附 commit/证据评论。
- M1 主线 `rwNETI`：2026-12-18 置 `running`（进行中），M1-D1~D4/BACKLOG 子任务挂其下。
- M1-D1（`rFPj2Q`）：2026-12-18 认领置 `running`；提交 `6af2727a` + `1c6a73ad` 推送 `origin/main`；真机两轮演示 PASS + 冒烟回归 exit 0；推送后转 `done`、附 commit 与证据评论。
