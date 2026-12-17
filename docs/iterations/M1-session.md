# M1 迭代会话记录（会话稳定性与多轮执行、错误/超时恢复、日志可观测）

MODE=EVENT @ 2026-12-18T19:25:00Z | machine=dev-machine-a | tier_c_client_gate=lightweight-3step (PLAN-002 v2.0.0)

> 本迭代以 `docs/13`（PLAN-002 v2.0.0）轻量 3 步流程为准：构建 + 真实客户端演示 + 冒烟回归（D-RPLAN-001 下六门全绿/独立 CR-QA-ClientVerifier/新 SHA 全量重跑条款在 M0–M3 暂停适用）。
> M1 排期由 M0-D10 冻结：`docs/12` §5.1、`M0-session.md` §7（2026-12-30 ~ 2027-01-05，M1-D1~D4）；MVP 基线 `65296be2`（schema 1.4.0 / 契约 1.7.0 / 命令表面 17）。

## 1. 当前状态一览

| 字段 | 值 |
|---|---|
| 迭代 | M1（当前唯一活跃迭代；看板 `rwNETI`） |
| 路线 | `PROJECT_BOOTSTRAP → I0.1 → M0 → M1 → M2 → M3 → V1.0 → I1.9 → I2.0` |
| 流程 | PLAN-002 v2.0.0 轻量 3 步（构建 / 真机演示 / 冒烟回归） |
| 当前日 | M1-D4（2027-01-05 计划量）—— **DONE**（12-18 本机提前：日志展示终态/耗时/错误并可筛选，全链路真实客户端 Demo + 录屏，M1 退出条件核对通过） |
| 下一个 | 迭代收尾——M1-BACKLOG 登记处理、M1 主线 `rwNETI` 退出条件评估与关闭 |

## 2. M1 按天进度（`docs/12` §5.1）

| 日 | 日期 | 增量 | 状态 | 证据 |
|---|---|---|---|---|
| M1-D1 | 2026-12-30 | 多轮执行底座：同一需求可连续发起第二次分发，`run_no` 递增、历史 run 与日志保留不覆盖 | **DONE**（12-18 本机提前） | 本文件 §3；`scripts/m1_d1_demo.py` 真机两轮 PASS（§3.3），`evidence/m1-d1/gate.json` `real_client_operation: PASS`，5 张截图；冒烟回归 `m0_smoke.py` exit 0 |
| M1-D2 | 2026-12-31 | 错误/超时恢复：ACP 失败/超时明确失败终态与可读错误、看板回落「待开始」、可幂等重试 | **DONE**（12-18 本机提前） | 本文件 §3b；`scripts/m1_d2_demo.py` 真机失败→回落→重试→重启 PASS（§3b.3），`evidence/m1-d2/gate.json` `failure_visible/board_fallback_draft/retry_success: PASS`，5 张截图；冒烟回归 exit 0 |
| M1-D3 | 2027-01-04 | 长任务不阻塞：分发执行与 daemon IPC 解耦（异步/后台执行 + 状态查询） | **DONE**（12-18 本机提前） | 本文件 §3c；`scripts/m1_d3_demo.py` 真机 16s 慢 ACP 期间直连 IPC 7.4–20.4ms、看板/诊断响应并完成回收（§3c.3），`evidence/m1-d3/gate.json` 全 PASS，3 张截图 + 录屏；冒烟回归 exit 0 |
| M1-D4 | 2027-01-05 | 日志可观测 + M1 验收 Demo：终态/耗时/错误/筛选，真实客户端 Demo + 录屏 + 冒烟回归 | **DONE**（12-18 本机提前） | 本文件 §3d；`scripts/m1_d4_demo.py` 真机三轮全链路（失败/重试/慢异步）+ 筛选 + 重启 PASS，`evidence/m1-d4/gate.json` 全 PASS，5 张截图 + 录屏；冒烟与 D1~D3 回归 exit 0 |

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

## 3b. M1-D2 增量与证据（2026-12-18 本机）

M1-D2 验收：真实客户端模拟失败/超时：错误可见、需求回到待开始、再次分发成功（`docs/12` §5.1；看板 `rCs3lT`）。

### 3b.1 验收标准核对

- [x] ACP 失败写回明确 `failed` 终态：失败轮 `workflow_runs.state=failed`（run_no=1），`execution_log_records` 写 `acp.prompt.failed`，无非法的完成日志
- [x] 可读错误：失败日志 `payload.error` 与 GUI 卡片展示真实错误文本（演示为 `ACP server error -32000: simulated M1-D2 ACP failure`）；超时错误携带实际 `timeout_ms`（不再硬编码 120000ms）
- [x] 看板回落「待开始」：失败后 `work_items.status=draft`，界面显示 `待开始（1）`
- [x] 幂等/不产生脏数据：失败使用同一 idempotency key 重放不会再次执行、不新增 run/日志，返回明确提示「same idempotency_key previously failed; use a new key to retry」；UI 失败后重置 key
- [x] 重试成功：同一需求换用真实已登录 CLI 与新的 key → 新 run（run_no=2）completed、输出落库并回收，失败轮（run_no=1）历史与错误日志保留；看板自动推进「完成（1）」，会话记录（2）
- [x] 失败轮可在 GUI 逐轮回看：点击第 1 轮显示标题「第 1 轮 · 失败」+ 红色「执行失败：…」卡片；点击第 2 轮显示成功输出
- [x] 全进程重启后两轮状态、失败错误、重试输出全部仍在
- [x] 端到端冒烟回归 `scripts/m0_smoke.py` exit 0（§3b.4）

### 3b.2 实现（不改契约/不改 schema/命令表面 17）

- **`acp.rs`**：`AcpError::Timeout { timeout_ms }` 携带实际请求超时值；`message()` 输出 `ACP session timed out after {timeout_ms}ms`（原实现固定显示 120000ms，与实际 `timeout_ms` 不符）。
- **`dispatch.rs`**：失败路径语义不变（append `acp.prompt.failed` 可读错误 + run `failed` + 看板回 `draft` + 幂等记录失败态），新增单测 `m1_d2_failed_dispatch_is_terminal_and_retry_with_new_key_succeeds`：首次超时失败 → 断言错误文本含 `timed out after 3000ms`、run failed/draft、失败日志；同 key 重放被拒且不新增 run；新 key 重试成功 → run_no 2 completed、失败轮历史保留、看板 accepted、两条日志各自保留。desktop `cargo test --lib` 88/88。
- **前端**：`ipc.ts` 新增 `ExecutionFailure` 与纯函数 `latestExecutionFailure(logs)`（只读真实 `acp.prompt.failed` 的 `payload.error`，空值降级为「执行失败（无错误详情）」）；`WorkItemsPage.tsx` 失败卡片显示 `执行失败：<error>` + `workflow_run_id/state/recorded_at`，失败轮卡片标题标注「失败」；分发失败后刷新列表/会话并自动载入最新 failed run 日志（保留原 dispatch 错误）。前端 81 IPC（+1）+ 32 组件全绿。
- **脚本**：新增 `scripts/m1_d2_demo.py`；`m1_d1_demo.py` 的 `rowctl` 复用。提交 `a878ef54`（产品+初始脚本）→ `caa190c0`（脚本修正：首个 CLI 用 Return 选中、重试等待新 DISPATCHED 结果）。

### 3b.3 真机失败→恢复演示（真实 GUI + 真实 ACP 进程）

- **一跑命令**：`python3 scripts/m1_d2_demo.py --skip-build --timeout 120`（本机最终实测 exit 0）。隔离空库 + 真实 GUI + 真实子进程；`finally` 还原真实 DB。
- **结果**：`evidence/m1-d2/gate.json`：`scenario=M1-D2-FAILURE-RECOVERY`、`head=caa190c0`、`real_client_operation: PASS`、`failure_visible: PASS`、`board_fallback_draft: PASS`、`retry_success: PASS`；`report.json` 17 个步骤全 PASS。
- **关键实测**：
  - 需求 `wi-f7c9e36c14e1b2be`（`M1-D2-FAILURE-RECOVERY`）。
  - 失败轮：选择列表首个 CLI（`Broken ACP CLI (m1-d2)`，真实子进程完成 initialize/session/new 后对 session/prompt 返回 JSON-RPC error -32000，消息 `simulated M1-D2 ACP failure`）→ GUI outcome `state=FAILED error_code=IPC_ERROR message=ACP server error -32000: simulated M1-D2 ACP failure`；DB：1 run `run-m0-f7c9e36c14e2577f-1` `failed run_no=1`、`acp.prompt.failed` error 含可读文本、无 completed 日志；`work_items.status=draft`；看板 `待开始（1）`；失败卡片自动出现 `执行失败：ACP server error -32000: simulated M1-D2 ACP failure`。
  - 回看失败轮：点击「第 1 轮」→ 标题「最近执行结果（D7 回收 · 第 1 轮 · 失败）」，错误文本与 run id 可见。
  - 重试：切到 `CodeBuddy CN (m1-d2 ok)`（真实已登录 CN CLI）→ GUI outcome `state=DISPATCHED ... run_no=2`；DB：2 runs `[failed(run_no=1), completed(run_no=2)]`，失败轮日志保留，新 run `run-m0-f7c9e36c14e21555-2` completed 且 `prompt` 精确、`assistant_text` 含 `M1-D2-RETRY-OK`、`stop_reason=end_turn`；`work_items.status=accepted`；看板 `完成（1）`、会话记录（2）；点击「第 2 轮」回收成功输出。
  - `Cmd+Q` exit 0 → 全进程重启：会话记录（2）、完成（1）、两轮状态（failed/completed）读回；点击第 1 轮仍显示失败错误，点击第 2 轮仍显示成功输出。
  - 截图（gitignored）：`evidence/m1-d2/screenshots/d2-failure-draft.png`、`d2-failed-round-card.png`、`d2-retry-success.png`、`d2-success-round-card.png`、`d2-after-restart.png`。
- **超时分支边界**：真实 GUI 失败路径使用可快速复现的 ACP server error（与超时共用同一失败终态/日志/看板回落/重试代码路径）；超时消息与失败处理由单测 `m1_d2_failed_dispatch_is_terminal_and_retry_with_new_key_succeeds`（`timeout_ms=3000` → `timed out after 3000ms`）覆盖，未在真机等待 120s 默认超时。

### 3b.4 冒烟回归

- `python3 scripts/m0_smoke.py --skip-build --timeout 180` → exit 0（`evidence/smoke/gate.json`：`head=caa190c0`、`real_client_operation: PASS`，14 步全 PASS，隔离空库 `wi-992207e51b3f7aa9` accepted，`finally` 还原真实 DB）。

### 3b.5 门禁

- 前端 `pnpm typecheck` / `pnpm test`（81 IPC + 32 组件）/ `pnpm lint` / `pnpm build` 全绿；desktop `cargo test --lib` 88/88、`cargo fmt --all -- --check`、`cargo clippy --all-targets -- -D warnings` 干净。
- 文档/契约守卫 `tests/test_document_contracts.py`、`tests/test_doc_encoding.py` 全绿；`docs/SHA256SUMS.txt` 同步（仅 `tasks/tasks.yaml` 基线既有失配）。

## 3c. M1-D3 增量与证据（2026-12-18 本机）

M1-D3 验收：长任务不阻塞——分发执行与 daemon IPC 解耦（异步/后台执行 + 状态查询），长 ACP 期间其他 IPC 命令与 UI 仍可响应（`docs/12` §5.1；看板 `rMRYbO`）。

### 3c.1 验收标准核对

- [x] 分发执行与 IPC 解耦：`execution.dispatchPrompt` 支持 additive 可选 `mode: "sync" | "async"`（缺省 `sync` 保持既有冻结行为）；`async` 在落库 run（state=running）+ created/running 事件 + 看板「进行中」后立即返回 `WorkflowRun{state: running}`，ACP 与终态落库在 daemon 后台线程执行
- [x] 状态查询：既有 `workflowRun.list` / `executionLog.list` 读路径返回 running/completed/failed 与日志，无需占用分发请求连接
- [x] 长 ACP 期间其他 IPC 命令可响应：真实慢 ACP（16s）在途时直连 daemon `system.getStatus` / `workflowRun.list` / `executionLog.list` 实测 20.4ms / 8.4ms / 7.4ms 均成功且 run 仍 `running`；同一时刻诊断页 `Refresh DB Status`（`db.getStatus`）0.95s 返回
- [x] 长 ACP 期间 UI 可响应：分发接受耗时 0.62s（远小于 16s ACP）；期间刷新会话记录（0.71s）、切到 Dev / Diagnostics 并刷新 DB 状态、返回需求工作台均正常；完成后自动回收输出卡片与看板「完成（1）」
- [x] 幂等与失败语义保持：async 在途同 key 重放返回 accepted 快照且不二次执行（单测）；完成后同 key 返回 completed；后台失败写 failed 终态/`acp.prompt.failed`/看板回落 draft，同 key 重放被拒、新 key 重试成功（单测覆盖）
- [x] 契约只做 additive 扩展：仅 `$defs/ExecutionDispatchRequest` 追加可选 `mode` enum，命令表面仍 17、commands 148 / events 62 / `$defs` 246 不变；契约版本保持 1.7.0
- [x] 构建通过（前端 `pnpm build` + release 二进制按提交重建签名）与冒烟回归 `scripts/m0_smoke.py` exit 0（§3c.4）

### 3c.2 实现

- **契约 `contracts/ipc.schema.json`**：`$defs/ExecutionDispatchRequest` 追加可选 `mode`（`enum: ["sync","async"]`，description 标注 M1 D3 additive）；`contracts/commands.yaml` 无需新增/修改条目。
- **后端 `src-tauri/desktop/src/dispatch.rs`**：
  - `dispatch()` 解析 `mode`（缺省 `sync`）；`sync` 路径保持原有同步 ACP + 终态结果/错误返回（D1/D2 行为与单测不变）。
  - `async` 路径在既有事务与事件（created→running、workItem running）之后：把幂等行以 `processing` 写入 accepted `WorkflowRun(state=running, run_no)` 快照，构造自有数据的 `AsyncDispatchJob` 在后台线程 `maestro-acp-dispatch` 执行 ACP，主线程立即返回 accepted；后台完成后复用抽取的 `finish_dispatch_after_acp` 落 `acp.prompt.completed`/`failed` 日志、终态事件、看板状态与幂等终态（completed/failed）。
  - 幂等读分支新增 `processing`：有 accepted 快照则重放同一 running 响应（不新建 run、不重复调用 ACP），无快照则返回可重试的 `IPC_ERROR`；`failed` 重放仍被拒并提示换新 key。
  - 新增单测 `m1_d3_async_dispatch_returns_immediately_and_reads_stay_responsive`（1500ms 慢 ACP：dispatch 在 800ms 内返回 running、在途 `list_runs`/`list_log` 快速响应且 run 仍 running、同 key 重放不增调用、后台完成日志与 completed 重放、DB status accepted 且仅 1 run）与 `m1_d3_async_failure_is_terminal_and_retry_with_new_key_succeeds`（后台失败 failed 终态 + 可读超时日志 + 同 key 拒绝 + 新 key run_no=2 completed 保留失败轮）；desktop `cargo test --lib` 90/90。
- **桌面壳 `src-tauri/desktop/src/lib.rs`**：`execution_dispatch_prompt` Tauri 命令新增可选 `mode` 参数透传到 daemon（命令表面不变）。
- **前端**：
  - `ipc.ts` 新增 `DISPATCH_MODES`/`DispatchMode`，`DispatchPromptParams.mode?` 校验并发送 snake_case `mode`；单测断言 `mode=async` 透传且非法 mode 在传输层前被拒。
  - `WorkItemsPage.tsx` 分发改用 `mode: "async"`，接受后清空 `dispatchKey`、选中新 run 并刷新看板/会话；新增轮询 effect：只要存在 running/created 的 run（含切换页面后重新挂载的场景），每 500ms 调 `workflowRun.list`，终态时先取 `executionLog.list` 再一次提交日志/失败/输出/outcome 并刷新看板与需求列表；运行中禁用「发起分发」，页面其余操作与其他 IPC 不受影响；结果卡片运行中显示「执行中（第 N 轮 后台 ACP 运行中，界面可继续操作）」。
  - 测试：前端 IPC 81（+1 mode 透传/校验）+ 组件 32 全绿；`pnpm typecheck`/`lint`/`build` 干净。
- **脚本 `scripts/m1_d3_demo.py`**：隔离空库 + 真实 GUI + 真实 ACP 子进程夹具（`Slow ACP CLI (m1-d3)`，`session/prompt` 睡 16s 后返回 `M1-D3-SLOW-DONE`）；真机验证异步接受、期间直连 loopback IPC 延迟、GUI 刷新/切页/诊断操作、返回后自动回收完成输出，并产出截图与录屏（`--no-record` 可跳过）。`finally` 还原真实 DB。

### 3c.3 真机长任务非阻塞演示（真实 GUI + 真实 ACP 子进程）

- **一跑命令**：`python3 scripts/m1_d3_demo.py --skip-build --timeout 120`（本机最终实测 exit 0）。隔离空库 + 真实 release 客户端；`finally` 还原真实 DB。
- **结果**：`evidence/m1-d3/gate.json`：`scenario=M1-D3-NON-BLOCKING`、`head=cbf4f4870b6500e7cdf3fc22eb33baeab716b02a`（release 二进制内嵌 commit 同此提交）、`real_client_operation: PASS`、`verdict: PASS`、`async_accept_before_acp_finishes: PASS`、`ipc_responsive_during_long_acp: PASS`、`gui_responsive_during_long_acp: PASS`、`output_recovered: PASS`；`report.json` 17 步全 PASS。
- **关键实测**（最终一跑）：
  - 需求 `wi-0fdce7b1225c8285`（`M1-D3-NON-BLOCKING`）；慢 ACP 16s。
  - 真机点击「发起分发」后 0.62s GUI 出现 `state=DISPATCHED workflow_run_id=run-m0-0fdce7b1225cd982-1 state=running run_no=1`；此刻 SQLite `workflow_runs.state=running`（ACP 确在途）。
  - 在途直连 daemon IPC：`system.getStatus` 20.4ms、`workflowRun.list` 8.4ms（结果仍 `state=running`）、`executionLog.list` 7.4ms 全部成功。
  - 在途 GUI：刷新会话记录 0.71s 成功；切到 Dev / Diagnostics（显示 RUNNING / DB READY）并点击 Refresh DB Status 0.95s 成功；操作后 DB 仍 `running`。截图 `evidence/m1-d3/screenshots/d3-diagnostics-during-run.png`。
  - 返回需求工作台后轮询自动恢复：16s 慢 ACP 完成后 DB 1 run `run-m0-0fdce7b1225cd982-1` `state=completed run_no=1`，`acp.prompt.completed` payload `prompt=M1-D3 background long task`、`assistant_text` 含 `M1-D3-SLOW-DONE`、`stop_reason=end_turn`；GUI 自动显示结果卡片与 `完成（1）`，截图 `d3-completed.png`；运行中截图 `d3-running-accepted.png`；录屏 `evidence/m1-d3/demo/M1-D3-non-blocking-demo.mov`（gitignored 本机留档）。
- **回归修复（真机捕获）**：异步接受成功后未清空 `dispatchKey`，M1-D1 两轮演示第 2 轮复用旧 key 触发幂等冲突（`same idempotency_key was used with a different execution.dispatchPrompt request`）；改为接受即清空（与同步成功路径一致），后续请求始终使用新 key；复跑 D1 全 PASS。

### 3c.4 冒烟回归

- `python3 scripts/m0_smoke.py --skip-build --timeout 180` → exit 0（`evidence/smoke/gate.json`：`head=cbf4f4870b6500e7cdf3fc22eb33baeab716b02a`、`real_client_operation: PASS`，隔离空库 `wi-bd3fe2c4cc98d9cf` accepted，14 步全 PASS，`finally` 还原真实 DB）。
- 回归复跑（同源码、异步分发前端）：`m1_d1_demo.py --skip-build --timeout 180` exit 0（21 步 PASS）、`m1_d2_demo.py --skip-build --timeout 120` exit 0（17 步 PASS），多轮与失败恢复行为保持一致。

### 3c.5 门禁

- 前端 `pnpm typecheck` / `pnpm test`（81 IPC + 32 组件）/ `pnpm lint` / `pnpm build` 全绿；desktop `cargo test --lib` 90/90、`cargo fmt --all -- --check`、`cargo clippy --all-targets -- -D warnings` 干净。
- 文档/契约守卫 `tests/test_document_contracts.py`、`tests/test_doc_encoding.py`、`tests/test_schema_invariants.py` 全绿；`docs/SHA256SUMS.txt` 同步（仅 `tasks/tasks.yaml` 基线既有失配）。


## 3d. M1-D4 增量与证据（2026-12-18 本机）

M1-D4 验收：会话日志/执行日志展示终态、耗时、错误并可筛选；并在最终候选上做 M1 全链路真实客户端 Demo + 录屏，重跑端到端冒烟脚本 exit 0，逐条核对 M1 退出条件并登记遗留项（`docs/12` §5.1；看板 `rnddbY`）。

### 3d.1 验收标准核对

- [x] 会话记录展示**终态**（终态列「完成（completed）/失败（failed）/运行中（running）」）、**耗时**（由持久 `started_at`/`ended_at` 推导，如 `0ms`/`1.0s`/`8.0s`；无结束时间显示 `—`）、**错误**；结果卡片显示 `终态=… 耗时=… started_at=… ended_at=…`，失败卡片与日志「错误」列显示真实 `acp.prompt.failed.payload.error`
- [x] 执行日志展示事件、时间（`occurred_at`）、错误（`payload.error`，无错误显示 `—`）与 `content_hash`
- [x] **可筛选**：会话状态筛选按钮（全部状态/运行中/仅完成/仅失败）与日志筛选按钮（全部日志/仅完成事件/仅失败事件）实时过滤真实行，标题计数更新（如 `会话记录（0/1）`/`调用日志（1/1）`）并给出空态提示；重置恢复全量
- [x] 契约仅 additive：`$defs/WorkflowRun` 追加可选可空 `started_at`/`ended_at`（RFC3339 UTC），契约版本保持 1.7.0，命令表面 17、commands 148 / events 62 / `$defs` 246 不变
- [x] 真机全链路 Demo + 录屏：失败轮（终态/错误/耗时）→ 同需求换真实 CLI 重试成功（多轮历史保留）→ 慢 ACP 第 3 轮异步接受 running（无耗时）→ 完成回收（实测耗时 8.0s）→ 筛选 → 重启后 3 轮（failed/completed/completed）错误/输出/耗时仍在（§3d.3）
- [x] 端到端冒烟回归 `scripts/m0_smoke.py` exit 0，D1/D2/D3 真机回归全部 PASS（§3d.4）
- [x] macOS 打包待办核对并登记为下一迭代待办（§3d.5、§5）
- [x] M1 退出条件逐条核对（§3d.6）

### 3d.2 实现

- **契约 `contracts/ipc.schema.json`**：`$defs/WorkflowRun.properties` 追加可选 `started_at`、`ended_at`（`type: ["string","null"]`，description 标注 M1 D4 additive 可选可空）；required 仍为原四字段，`additionalProperties:false` 不变。`contracts/commands.yaml` / `events.yaml` 不变。
- **后端 `src-tauri/desktop/src/dispatch.rs`**：`workflow_run_view` 增加 `started_at`/`ended_at`（直接来自 `workflow_runs` 行，不合成时间）；新增 `load_workflow_run_view` 在 async 接受快照与 completed 终态响应时读取真实起止时间；`list_runs` 查询追加 `started_at, ended_at`。不新增表/事件/命令。D3 异步单测追加断言：accepted `started_at` 为字符串、`ended_at` 为空；完成后重放与 `workflowRun.list` 返回一致且 `ended_at >= started_at`。desktop `cargo test --lib` 90/90。
- **前端 `src/src/shared/api/ipc.ts`**：`WorkflowRunView` 增加可选 `started_at`/`ended_at`；`asWorkflowRun` 严格校验（仅允许 string|null|缺省，非法类型拒绝，未声明字段仍拒绝）；新增纯函数 `formatRunState`、`runDurationMs`、`formatRunDuration`、`filterWorkflowRuns`、`filterExecutionLogs`、`executionLogError`。
- **前端 `src/src/features/work-items/WorkItemsPage.tsx`**：会话表新增「终态」「耗时」列；结果卡片新增终态/耗时/起止时间摘要行；日志表新增「时间」「错误」列；筛选采用按钮组（避免下拉弹层在窗口底部被裁剪及真实点击偏差），标题计数与空态随筛选变化；页面说明追加 M1 D4。单测：IPC 82（+1：时间字段解析、耗时/状态格式化、运行与日志筛选）+ 组件 32 全绿。
- **脚本 `scripts/m1_d4_demo.py`**：隔离空库 + 真实 release GUI + 真实 CodeBuddy CN CLI wrapper + broken/slow ACP 子进程夹具；`screencapture -x -v` 全程录屏；产物 `evidence/m1-d4/{report.json,gate.json,screenshots/d4-*.png,demo/M1-D4-full-chain-demo.mov}`；`finally` 还原真实 DB。
- **提交**：`8ac6540b`（契约/后端/前端/脚本初始实现）→ `8d8ec935`（日志筛选标签简化）→ `d7d63246`（筛选按钮组 + 脚本）→ `356b8140`（截图滚动位置调整）；最终 release 二进制内嵌 `d7d63246`。

### 3d.3 真机全链路 Demo + 录屏（真实 GUI + 真实 ACP）

- **一跑命令**：`python3 scripts/m1_d4_demo.py --skip-build --timeout 180`（本机最终实测 exit 0）。隔离空库 + 真实 release 客户端；`finally` 还原真实 DB；全程录屏。
- **结果**：`evidence/m1-d4/gate.json`：`scenario=M1-D4-OBSERVABILITY`、`head=d7d63246a1eda4e1c8472d225a6f2b88eecaa775`（release 二进制内嵌 commit 同此提交）、`real_client_operation: PASS`、`verdict: PASS`、`terminal_error_timing_visible: PASS`、`observability_filters: PASS`、`full_chain_multi_round: PASS`、`slow_round_duration: PASS`、`restart_persistence: PASS`、`durations_ms={failed_round:1000, retry_round:6000, slow_round:8000}`；`report.json` 全步骤 PASS；录屏 `evidence/m1-d4/demo/M1-D4-full-chain-demo.mov`（109 MB，gitignored 本机留档）。
- **关键实测**：
  - 需求 `wi-075fe062f1115c42`（`M1-D4-OBSERVABILITY`）。
  - **失败轮**：`run-m0-075fe062f110848c-1` `failed run_no=1`；结果卡片 `终态=失败（failed） 耗时=1.0s started_at=2026-12-17T19:16:14Z ended_at=2026-12-17T19:16:15Z`，错误卡片 `执行失败：ACP server error -32000: simulated M1-D4 ACP failure`；DB `work_items.status=draft`、看板 `待开始（1）`；日志仅 `acp.prompt.failed`。筛选实测：「仅失败」→ `会话记录（1/1）`；「仅完成」→ `会话记录（0/1）` + 「当前会话状态筛选下无匹配记录」；「全部状态」恢复 `会话记录（1）`；日志「仅完成事件」→ `调用日志（0/1）` + 空态；「仅失败事件」→ `调用日志（1/1）` 且「错误」列显示 `ACP server error -32000: simulated M1-D4 ACP failure`；截图 `d4-failure-observability.png`、`d4-filters-failed.png`。
  - **重试轮（真实 CodeBuddy CN CLI）**：`run-m0-075fe062f110dbff-2` `completed run_no=2`；`prompt` 精确为 `Reply with exactly: M1-D4-RETRY-OK`、`assistant_text` 含 `M1-D4-RETRY-OK`、`stop_reason=end_turn`；失败轮日志保留；结果卡片 `终态=完成（completed） 耗时=6.0s`；看板 `完成（1）`、`会话记录（2）`；点击第 1 轮仍显示失败错误；截图 `d4-success-observability.png`。
  - **慢异步轮（真实 8s ACP 子进程）**：第 3 轮接受耗时 1.19s 返回 `state=running`，运行中摘要 `终态=运行中（running） 耗时=— started_at=… ended_at=—`；8s 后 `run-m0-075fe062f1103275-3` `completed run_no=3`，自动回收输出 `M1-D4-SLOW-OK`，摘要 `耗时=8.0s`（DB `started_at=19:17:00Z`/`ended_at=19:17:08Z`），`会话记录（3）`、`完成（1）`；截图 `d4-slow-duration.png`。
  - **重启恢复**：`Cmd+Q` exit_code=0 → 重启 → 3 轮状态 `[failed, completed, completed]`、`run_no=[1,2,3]`，三种日志（失败错误 + 两轮完成输出）保留；逐轮点击第 1/2/3 轮分别回看失败错误、`M1-D4-RETRY-OK`、`M1-D4-SLOW-OK`；重启后筛选「仅失败」`会话记录（1/3）`、「全部状态」恢复（3）；截图 `d4-after-restart.png`。
- **实现过程中的工具交互修正（非产品缺陷）**：下拉弹层位于窗口底部时 `rowctl` 按文本可能命中隐藏元素导致点击偏差，键盘快速连发也存在事件合并；将筛选控件定为按钮组后真机点击稳定、也更易读；CLI 选择器继续沿用既有 `rowctl` 点击并回归通过。

### 3d.4 冒烟与 M1 回归

- `python3 scripts/m0_smoke.py --skip-build --timeout 180` → exit 0（`evidence/smoke/gate.json`：`head=d7d63246a1eda4e1c8472d225a6f2b88eecaa775`、`real_client_operation: PASS`，隔离空库，`finally` 还原真实 DB）。
- M1 全量回归（同候选、顺序复跑）：`scripts/m1_d1_demo.py --skip-build --timeout 180` exit 0、`scripts/m1_d2_demo.py --skip-build --timeout 180` exit 0、`scripts/m1_d3_demo.py --skip-build --no-record --timeout 180` exit 0（`evidence/m1-d1..d3/gate.json` 均为 `head=d7d63246…`、`verdict: PASS`；D3 在途 IPC 17.4/5.4/5.4ms）。

### 3d.5 macOS 打包待办核对

- 工具：`src/node_modules/.bin/tauri`（tauri-cli 2.13.0）可用。
- 现状：`src-tauri/desktop/tauri.conf.json` 的 `bundle.targets` 仍为 `"msi"`（Windows 目标）；`beforeBuildCommand` 为 `pnpm run build`（相对 desktop 目录无 package.json，需在 src 或显式指定路径）；`icons/` 仅 png/ico，无 macOS `icon.icns`；无签名/公证配置。
- 核对实验：在 `src-tauri/desktop` 以 `CARGO_TARGET_DIR=… tauri build --bundles app --config '{"build":{"beforeBuildCommand":""}}'`（前端已由 `pnpm --dir src build` 产出）成功生成 `bundle/macos/Maestro Desktop Client.app`（14.52 MiB）；`codesign --verify --deep --strict` 报 `code object is not signed at all`。
- 结论：`--bundles app` 路径可产出 `.app`，但默认配置、签名、DMG/安装体验未完成，不阻断 M1，登记为 M2 待办（§5）。

### 3d.6 M1 退出条件核对

- [x] M1-D1~D4 每日真实客户端演示通过并留截图/录屏：`evidence/m1-d1..d4/gate.json` 均 `PASS`（D3/D4 含录屏；D4 5 张截图）
- [x] 可重跑冒烟脚本 exit 0：`scripts/m0_smoke.py --skip-build` exit 0（§3d.4；D1~D4 每轮均已回归）
- [x] 无未解释的阻断性缺陷（崩溃/数据丢失/无法启动）：本轮未发现阻断性问题；已有边界（后台线程随 daemon 退出、秒级时间戳、打包/自动扫描等）均为非阻断并已登记
- [x] 遗留项登记为下一迭代待办：见 §5（同步看板 `rLGj90`）
- 结论：**M1 退出条件全部满足**（本文件提交推送、看板同步完成后关闭）。

### 3d.7 门禁

- 前端 `pnpm typecheck` / `pnpm test`（82 IPC + 32 组件）/ `pnpm lint` / `pnpm build` 全绿；desktop `cargo fmt --all -- --check`、`cargo clippy --all-targets -- -D warnings`、`cargo test --lib` 90/90 干净。
- 文档/契约守卫 `tests/test_schema_invariants.py`、`tests/test_document_contracts.py`（commands=148 events=62 schema_defs=246 tasks=132 cards=132 requirements=91 tests=130 pages=30）、`tests/test_doc_encoding.py` 全绿；`docs/SHA256SUMS.txt` 同步（仅 `tasks/tasks.yaml` 基线既有失配）。

## 4. 决策记录（M1-D1，D0 可逆执行细节）

| 决策 ID | 级别 | 结论 | 依据 |
|---|---|---|---|
| M1-D1-RUNALLOC | D0（可逆实现细节） | `run_no` 分配与 run/stream 写入合并到同一事务；run id 加 run_no 后缀；`workflowRun.list` 同时间戳按 run_no 倒序 | 多轮场景下同毫秒连续分发不能撞 id，历史轮次必须各自独立且最新在前；不改契约/schema/命令表面 |
| M1-D1-UIROUND | D0（可逆 UI 细节） | 会话表与结果卡片显示「第 N 轮」；切换需求清空上一需求的选中轮次；纯函数 `formatRunRound` 纳入 IPC 单测 | M1-D1 要求「逐轮回看」；不改 IPC 返回字段（`WorkflowRun.run_no` 已冻结） |
| M1-D1-EVENTDEDUPE | D0（记录约束，不改） | 接受 `work_item.status.changed` 相同 (prev,state) 对折叠为同一事实；逐轮状态以 `workflow.run.state.changed` 为准 | 事件 id 由 `docs/10` 冻结的确定性预镜像派生，additive 事件派生变更超出 D1 范围 |
| M1-D1-TOOLS | D0（可逆脚本工具） | `keyctl` 增加 `clear` 并修正无参守卫；demo 自带 `rowctl` 按最上方可见「第 N 轮」点击 | 真机受控 textarea 需真实清空才能输入第二轮 prompt；结果卡片/outcome 重复 run id 会干扰按文本点击 |
| M1-D2-ERRMSG | D0（可逆错误信息修正） | `AcpError::Timeout` 携带实际 `timeout_ms` 并在错误文本中显示；`dispatch` 失败日志与 IPC 错误共用该可读消息 | 原消息固定 120000ms 与实际 `timeout_ms` 不符；不改契约/命令表面 |
| M1-D2-FAILUI | D0（可逆 UI 展示） | 新增 `latestExecutionFailure` 读取真实 `acp.prompt.failed` 的 `error`，失败卡片显示「执行失败：…」与 run 状态，失败轮标题标注「失败」；分发失败后刷新会话并自动载入 failed run | D2 要求错误可见且逐轮回看；只读既有日志字段，不改 IPC 结果结构 |
| M1-D2-DEMO-SIM | D0（可逆演示载体） | 真机失败路径用真实子进程 ACP server error 模拟；超时分支由 `timeout_ms=3000` 单测覆盖同一失败处理路径 | 避免在演示中空等 120s 默认超时；失败终态/回落/重试/日志逻辑同一条代码路径 |
| M1-D3-MODEFIELD | D0（additive 可选字段） | `$defs/ExecutionDispatchRequest` 追加可选 `mode: "sync" \| "async"`（缺省 `sync`）；契约版本保持 1.7.0、命令表面 17、commands/events/$defs 计数不变 | 既有同步契约/测试保持零变更，异步只为新增能力；纯可选字段向后兼容 |
| M1-D3-ASYNCEXEC | D0（可逆实现细节） | `async` 在既有事务与事件后把幂等行以 `processing` 存 accepted 快照并在后台线程执行 ACP；在途同 key 重放快照不建新 run；后台终态复用统一落库 helper（completed/failed、日志、看板、幂等终态） | 分发请求不再占用 IPC/UI 连接直到 ACP 结束；保留 D2 失败/重试/幂等语义；不新增表/事件 |
| M1-D3-UIPOLL | D0（可逆 UI 细节） | 前端用 `mode=async` 分发，接受即清空 `dispatchKey`；500ms 轮询 running/created run 至终态，取日志后一次性提交 UI 状态；切页重挂仍按持久 running run 恢复轮询 | 长 ACP 期间 UI/其他 IPC 保持可用；避免终态状态变更触发 effect 清理丢失回收；多轮 key 不复用 |
| M1-D3-DEMOWORKER | D0（可逆演示载体） | 真机演示使用真实 ACP 子进程夹具 `Slow ACP CLI (m1-d3)`（16s 后返回 token），同时在途直连 loopback IPC 与 GUI 刷新/诊断操作取证 | 在不依赖真实模型延迟波动的前提下，可重复验证「长 ACP 在途且其他命令/界面响应」 |
| M1-D4-TIMEFIELDS | D0（additive 可选字段） | `$defs/WorkflowRun` 追加可选可空 `started_at`/`ended_at`（RFC3339 UTC），值直接读自持久 `workflow_runs` 行；耗时由前端纯函数从两时间戳推导，不在契约新增 `duration_ms` | 耗时/终态/错误必须来自真实持久字段；可选字段对旧响应（缺省/null）向后兼容；契约版本/命令/事件/schema 计数不变 |
| M1-D4-FILTERUI | D0（可逆 UI 细节） | 筛选在客户端对真实行做纯函数过滤（`filterWorkflowRuns`/`filterExecutionLogs`），控件采用按钮组；表标题按全量/筛选显示计数，空态显式提示 | 需求仅要求可筛选，不新增 IPC；按钮组避免下拉弹层裁剪与真实点击偏差，交互更直接且可测 |
| M1-D4-DEMO-FULLCHAIN | D0（可逆演示载体） | 单脚本三轮组合：快速 ACP server error（失败）→ 真实 CodeBuddy CN CLI（重试成功）→ 8s 慢 ACP 子进程（异步运行中→完成耗时）；全程录屏 + 5 张截图；`finally` 还原真实 DB | 以一条全链路同时覆盖 D1~D4 验收点与「重启后仍在」；不依赖模型延迟波动且可重复 |
| M1-D4-PACKAGING | D0（记录核对，不改产品配置） | 保持 `bundle.targets: "msi"` 与现有配置不动；仅记录 `--bundles app` + 禁用 beforeBuildCommand 可产出未签名 `.app`（14.52 MiB），默认配置/签名/公证/DMG 登记为 M2 待办 | D4 只要求补 macOS 打包待办核对；改打包配置与签名涉及发布流程，超出本轮可逆范围 |

## 5. 已知问题 / 下一日待办

- **M1 状态**：D1~D4 全部 DONE，M1 退出条件核对通过（§3d.6）；下一迭代（M2）待办登记如下（同步看板 `rLGj90` / M1-BACKLOG 处理结果）。
- **M1-BACKLOG 处理结果（M0 带入 6 项）**：
  1. macOS 安装包与安装体验——**未完成，转 M2**：本轮核对确认 `--bundles app` 可产出未签名 `.app`（14.52 MiB），但默认 `bundle.targets` 仍 `msi`、无 `icon.icns`、无签名/公证、无 DMG 安装体验（§3d.5）。
  2. 首次启动自动扫描——**未完成，转 M2**：扫描仍需 Diagnostics 的 `Scan clients` 手动触发（或 Extra scan root），M1 未改。
  3. ACP 分发同步阻塞 IPC——**已在 M1-D3 解决**：`execution.dispatchPrompt` 支持 `mode: "async"`，长 ACP 在 daemon 后台线程执行，在途其他 IPC 与 GUI 响应（§3c）。
  4. 固定 M0 骨架——**未完成，转 M2**：`workItem.create` 仍写固定 project/workflow/team 占位实体，无编辑 UI。
  5. 日志可观测有限——**已在 M1-D4 解决（基础版）**：终态/耗时/错误展示与状态/事件筛选已上线；实时流、搜索、聚合与毫秒精度字段转 M2 增强。
  6. 仓库基线债务——**既有基线，未变**：`tests/test_build_env.py` 沙箱 subprocess 超时（环境问题）、`docs/tasks/tasks.yaml` 在 `SHA256SUMS.txt` 基线失配；继续跟踪。
- **M2 待办清单**（下一迭代候选）：
  1. macOS 打包与发布：修正 `bundle.targets`/`beforeBuildCommand` 路径/`icon.icns`，产出 ad-hoc 或开发者签名的 `.app`/`.dmg` 并验证安装/首次启动体验。
  2. 首次启动自动扫描 CLI：首次启动自动扫描 + 展示扫描结果。
  3. 后台执行恢复/对账：异步分发后台线程随 daemon 退出而终止，daemon 停止/崩溃时在途 run 目前不会自动续跑或标 failed；需启动对账/恢复策略。
  4. 日志可观测增强：毫秒级起止时间（当前秒精度，快速 run 耗时为 `0ms`）、耗时统计聚合、日志搜索/分页/实时流。
  5. 固定 M0 骨架实体编辑 UI（project/workflow/team）。
  6. 仓库基线债务清理（`tasks.yaml` SHA 基线、`test_build_env.py`）。
- **已知边界**：D2 真机演示使用快速 ACP server error 覆盖失败路径，未真机等待 120s 默认超时（超时分支单测覆盖，§3b.3）；D3 演示用 16s 真实子进程证明 IPC/GUI 响应（超时/失败后台路径单测覆盖）。
- 无新增阻断性缺陷。

## 6. 看板同步

- 固化规则：每个 Mn 在「提交推送 + 本文件登记」的同一轮内同步看板——开始执行置 `running`（进行中），验证通过并推送后置 `done`（完成）并附 commit/证据评论。
- M1 主线 `rwNETI`：2026-12-18 置 `running`（进行中），M1-D1~D4/BACKLOG 子任务挂其下。
- M1-D1（`rFPj2Q`）：2026-12-18 认领置 `running`；提交 `6af2727a` + `1c6a73ad` + 文档 `0022c4ee` 推送 `origin/main`；真机两轮演示 PASS + 冒烟回归 exit 0；推送后转 `done`、附 commit 与证据评论。
- M1-D2（`rCs3lT`）：2026-12-18 认领置 `running`；提交 `a878ef54` + `caa190c0` + 本文档提交推送 `origin/main`；真机失败→回落→重试→重启 PASS + 冒烟回归 exit 0；推送后转 `done`、附 commit 与证据评论。
- M1-D3（`rMRYbO`）：2026-12-18 认领置 `running`；提交 `cbf4f487`（契约可选 mode + 异步后台执行/轮询 + 真机演示脚本）+ 本文档提交推送 `origin/main`；真机 16s 长 ACP 非阻塞演示 PASS（在途 IPC 7.4–20.4ms、GUI 刷新/诊断响应、完成回收）+ D1/D2/冒烟回归 exit 0；推送后转 `done`、附 commit 与证据评论。
- M1-D4（`rnddbY`）：2026-12-18 认领置 `running`；提交 `8ac6540b` + `8d8ec935` + `d7d63246` + `356b8140`（契约可选起止时间 + 后端读取 + 前端终态/耗时/错误/按钮筛选 + 真机全链路演示脚本 + 截图调整）+ 本文档提交推送 `origin/main`；真机全链路 Demo + 录屏 PASS、冒烟与 D1~D3 回归 exit 0、M1 退出条件核对通过；推送后转 `done`、附 commit 与证据评论。
- M1-BACKLOG（`rLGj90`）：2026-12-18 逐项核对 6 项 M0 待办：D3/D4 分别解决「同步阻塞 IPC」「日志可观测有限」；其余 4 项（macOS 打包、首次自动扫描、固定 M0 骨架、仓库基线债务）已转记为本文件 §5 的 M2 待办清单，推送后置 `done` 并附处理结果评论。
- M1 主线（`rwNETI`）：2026-12-18 D1~D4/BACKLOG 全部完成后评估 M1 退出条件（§3d.6 全满足），附总结评论后转 `done` 关闭。
