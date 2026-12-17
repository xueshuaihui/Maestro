# M0 迭代会话记录（MVP 窄闭环 + 持久化）

MODE=EVENT @ b7de50b5dabd8528218cb84bc9666fea15f5d810 2026-12-16T16:32:01Z | machine=dev-machine-a | workstations=2 | tier_c_client_gate=lightweight-3step (PLAN-002 v2.0.0)

> 本迭代以 `docs/13`（PLAN-002 v2.0.0）轻量 3 步流程为准：构建 + 真实客户端演示 + 冒烟回归。
> `AGENT_EXECUTION_GUIDE.md` 与 `docs/41`–`47` 的六门全绿 / 独立 CR-QA-ClientVerifier / 新 SHA 全量重跑条款在 M0–M3 暂停适用（D-RPLAN-001）。
> 状态载体：M0 按天能力清单（本文件）+ `.maestro/project-bootstrap.yaml`；旧 `docs/tasks/tasks.yaml` 的 I1.x 任务保持 backlog 原状，不可手编（`# GENERATED` 投影视图）。

## 1. 当前状态一览

| 字段 | 值 |
|---|---|
| 迭代 | M0（当前唯一活跃迭代） |
| 项目状态 | `active_iteration_status: paused`（D-RPLAN-001，基线 b043f4d 已落地） |
| 路线 | `PROJECT_BOOTSTRAP → I0.1 → M0 → M1 → M2 → M3 → V1.0 → I1.9 → I2.0` |
| 流程 | PLAN-002 v2.0.0 轻量 3 步（构建 / 真机演示 / 冒烟回归） |
| 当前日 | D10（2026-12-29 计划量）—— **DONE**（12-18 本机：7 项能力真实客户端验收 Demo PASS + 录屏，M0 验收通过、MVP 已冻结） |
| 下一个 | M1（2026-12-30 起，排期已冻结 §7 / `docs/12` §5.1）—— 会话稳定性与多轮执行、错误/超时恢复、日志可观测 |

## 2. M0 按天进度（PLAN-001 §2）

| 日 | 日期 | 增量 | 状态 | 证据 |
|---|---|---|---|---|
| D1 | 2026-12-16 | 规划冻结 + 确认本机可用 CLI 并记录版本/发现路径 | **DONE** | 本文件 §3；基线 b043f4d 的 `active_iteration_status: paused` |
| D2 | 2026-12-17 | 桌面壳可启动：Tauri 主窗口启动/退出、显示版本号 | **DONE**（12-16 当晚提前） | 本文件 §4；真机 harness exit 0，gate `real_client_operation: PASS`，截图 `evidence/client_harness/M0-D2/screenshots/diagnostics.png`（gitignored，本机留档） |
| D3 | 2026-12-18 | 本机 CLI 扫描：扫描 PATH 与常见安装目录，列出 ≥1 CLI | **DONE**（12-16 当晚提前） | 本文件 §4b；真机 `cli.scan` exit 0（86 agents），codebuddy + 豆包桌面端 + WorkBuddy 入表带来源，gate `real_client_operation: PASS`，截图 `evidence/client_harness/M0-D3/screenshots/cli-scan.png`（gitignored） |
| D4 | 2026-12-21 | SQLite 持久化底座：三张最小表 + 迁移 | **DONE**（12-16 当晚提前） | 本文件 §4c；真实文件 DB 首轮重启测试 `m0_d4_written_rows_survive_a_full_close_and_reopen` PASS，三表写入 close+reopen 读回一致；`maestro-infrastructure` 全量 76/76 + 9 项文档守卫全绿 |
| D5 | 2026-12-22 | UI 手动建需求：表单创建 Work Item | **DONE**（12-16 当晚提前） | 本文件 §4d；13 命令 additive 表面（契约 1.7.0 已声明 workItem.create/list）；desktop 79/79 + 前端 72/72 IPC + 32/32 组件 + 9 守卫全绿；真机"建→看→重启仍在"verdict=PASS，真键盘输入经 Tauri IPC 落库 + event + revision |
| D6 | 2026-12-23 | 真实分发一次：选需求 + 选 CLI，经 ACP 送一条真实 prompt | **DONE**（12-17 本机，headless ACP 链路验收；GUI 点击路径未覆盖） | 本文件 §4e；真实 `buddycn --acp` 三步握手 PASS，gate `real_acp_operation: PASS`，证据 `evidence/client_harness/M0-D6/`（gitignored，本机留档）；用户已接受 headless 作为本轮验收 |
| D7 | 2026-12-24 | 回收结果：取回输出与终态写回 SQLite，UI 展示 | **DONE**（12-17 本机，登录授权后真机 GUI 闭环） | 本文件 §4f；`latestAssistantOutput` 纯函数 + UI「最近执行结果」卡片；真机 GUI 分发（CN CLI 5.0.0 已登录）→ `state=DISPATCHED` → run 转 completed → 点会话行回收展示 assistant_text/stop_reason；GUI+DB 双读回 PASS，截图留存；前端 76+32、desktop 84/84 + clippy、守卫全绿 |
| D8 | 2026-12-25 | 最简任务看板：三列状态可切换并持久化 | **DONE**（12-18 本机） | 本文件 §4g；`workItem.setStatus` additive（表面 16→17）+ `workItem.status.changed` 事件 + 分发自动推进 draft→running→accepted；真机三列看板切换→重启仍在（3 轮进程重启）PASS；前端 79+32、desktop 86/86 + clippy、守卫全绿 |
| D9 | 2026-12-28 | 端到端串通 + 一条冒烟脚本 | **DONE**（12-18 本机） | 本文件 §4h；`scripts/m0_smoke.py` 真机全链路（建需求→分发→回收→看板→重启恢复）连续两次 PASS / exit 0；`evidence/smoke/gate.json` `real_client_operation: PASS`；修复分发后看板未刷新 |
| D10 | 2026-12-29 | M0 验收 Demo + 回顾，冻结 M1 排期 | **DONE**（12-18 本机，M0 退出验收通过） | 本文件 §4i；新增 `scripts/m0_acceptance.py` 在冻结候选 `65296be2` 上真机串通 7 项能力 7/7 PASS + 全程录屏 `evidence/acceptance/demo/M0-acceptance-demo.mov` + 8 张截图；`scripts/m0_smoke.py` 重跑 exit 0；`gate.json` `real_client_operation: PASS`；M1 排期冻结 §7（看板 M1 任务 + 5 个子任务） |

## 3. D1 演示增量与证据（2026-12-16）

### 3.1 验收标准（PLAN-001 §2 D1）
- [x] 项目状态为 `paused` —— 基线提交 `b043f4d` 的 `.maestro/project-bootstrap.yaml:7` 已落地，`state_project --check` 与 `test_main_branch_claim_protocol.py` 均 exit 0。
- [x] 本机 CLI 版本实测记录 —— 见 §3.2、§3.3，本文件落地后完成。

### 3.2 本机可用 CLI 实测（真实命令输出）

| CLI | 版本 | 可执行文件 | 发现来源 | ACP 能力 |
|---|---|---|---|---|
| codebuddy（别名 cbc） | `2.189.0` | `/Users/xuesh/.local/bin/codebuddy` → `/Users/xuesh/.local/share/codebuddy/versions/2.189.0/codebuddy` | PATH（`command -v`）+ `~/.local/bin` | `--acp`（stdio / ndJsonStream 默认）、`--acp-transport stdio\|streamable-http`、`--permission-mode` 支持 ACP |

实测命令与结果：
- `codebuddy --version` → `2.189.0`
- `command -v codebuddy` → `/Users/xuesh/.local/bin/codebuddy`
- `ls -l` → 符号链接指向 `versions/2.189.0/codebuddy`
- `codebuddy --help` → 含 `--acp`（stdin/stdout ndJsonStream）、`--acp-transport`、`--serve`（ACP over HTTP SSE）等标志

未在 PATH 发现：doubao、dbx、claude、codex、cursor-agent（本轮记录为 absent，不作为 M0 的 ≥1 CLI 来源）。
M0 的"≥1 个本机 CLI"由 codebuddy 满足（D3 扫描入列表）。

### 3.3 本机工具链实测（BUILD.md §1 对照）

| 工具 | 要求 | 实测 | 结论 |
|---|---|---|---|
| rustc / cargo | 1.98.1 | 1.98.1 / 1.98.1 | 一致 |
| node | 22.23.4（>=22） | 22.23.4 | 一致 |
| pnpm | 12.5.1 | 12.5.1 | 一致 |

桌面壳现状（D2 输入）：`src-tauri/desktop/` 骨架已存在（main.rs / lib.rs / tauri.conf.json / Cargo.toml 等）；`tauri.conf.json` 当前 `version: 0.1.0`、`bundle.targets: msi`（Windows 目标，D2 在 macOS 需确认启动路径与版本号展示）。

## 4. D2 演示增量与证据（2026-12-16 当晚，提前于 12-17 计划日）

D2 验收（PLAN-001 §2）：真实窗口截图 + 版本号可读。证据来自 `scripts/client_harness.py` 真机链路（非 mock、非 API-only）。

### 4.1 轻量 3 步流程结果（PLAN-002 §5）

| 步骤 | 命令/方法 | 结果 |
|---|---|---|
| 构建 | `pnpm install --offline --frozen-lockfile` → `pnpm build` → `cargo build --release`（共享 `CARGO_TARGET_DIR=~/.maestro/cargo-target`）→ `codesign` | 四步 exit 0；前端 3159 modules built in 8.38s，桌面 `Finished release in 59.91s` |
| 真机演示 | 启动真实 `maestro-desktop`（pid 16512）→ swiftc 现场编译 axctl → `AXWindow` 等待 → AXPress `Dev / Diagnostics` → AX 文字读回 → `screencapture` | 窗口 `AXWindow T=[Maestro Desktop Client]` 出现；读回 `Version=0.1.0`、`Commit=a9c7f0b5…`、`Data Source=TAURI_IPC_REAL`、`Mock Mode=DISABLED`；截图有效 PNG 3584×2240 / 6788755 bytes |
| 冒烟回归 | `gate_record` 校验 `gate.json` 的 `real_client_operation` | `verdict=PASS`，scenarios=[CLIENT-SMOKE-01]，screenshots=[diagnostics.png]；进程清理 `residual=false` |

### 4.2 关键实测数值

- harness `exit_code=0`，`head=a9c7f0b51245efaba97b6a4fc3d0ede1ea114ca3`（= 当前 main HEAD，二进制内嵌 commit 与 GUI Commit 双向匹配）。
- 构建决策：`mode=auto`，因缓存戳 commit `f2868f3c` ≠ head 且 rustc/node 变化而重建；重建后 `build_stamp.commit` 与 head 一致。
- 计时：`build 72.12s / launch 4.45s / steps 1.58s / total 86.85s`。
- `axctl` 来源：`embedded Swift compiled on site via swiftc`（本机无预装 axctl，但脚本现场编译，非 mock）。
- 版本号说明：Build identity 区 `Version=0.1.0` 已在真机窗口直接可读，满足 D2"显示版本号"；`Product Version=pending` 是因 CLIENT-SMOKE-01 场景未点 `Invoke system.getVersion` 按钮，不影响 D2 验收（该按钮验证留给 D6 分发日）。

### 4.3 证据引用（本机留档，gitignored）

- `evidence/client_harness/M0-D2/harness-report.json`（完整报告）
- `evidence/client_harness/M0-D2/gate.json`（门判定）
- `evidence/client_harness/M0-D2/screenshots/diagnostics.png`（真机窗口截图）
- `evidence/client_harness_M0-D2_run.log`（本次运行 stdout JSON）

## 4b. D3 演示增量与证据（2026-12-16 当晚，提前于 12-18 计划日）

D3 验收（PLAN-001 §2）：资源列表出现真实 CLI 及发现来源。证据来自真机客户端（head `efadb12342120de3c81925f7e522405e810226fe`）。

### 4b.1 轻量 3 步流程结果

| 步骤 | 方法 | 结果 |
|---|---|---|
| 构建 | `cargo build --release`（含 discovery admit 修复）+ `codesign`；二进制内嵌 commit = efadb123（strings 复核） | exit 0 |
| 真机演示 | 启动真实客户端 → AXWindow → 点 Dev/Diagnostics → Start/Reconnect Daemon（清除陈旧 runtime）→ Create/Migrate → 填 Extra scan root → Scan clients → Refresh clients → 截图 | daemon `RUNNING`；`db.migrate outcome=ok`（schema 1.4.0）；`cli.scan outcome=ok` state=partial cli=0 agent_client=86 unclassified=84；GUI Discovery counters 可见 |
| 冒烟回归 | `gate.json` 校验 + 真实 SQLite 读回 | 10/10 步骤 PASS；gate `real_client_operation: PASS`；截图 PNG 3584×2240 / 6448775 bytes |

### 4b.2 真实 CLI 及发现来源（权威 DB 读回）

| client_kind | 名称 | 路径 | 版本 | discovery_state | 来源 |
|---|---|---|---|---|---|
| doubao_desktop | 豆包桌面端 | `/Applications/Doubao.app` | 2.40.20 | discovered | `provider.apps.macos` |
| workbuddy | WorkBuddy | `/Applications/WorkBuddy.app` | 5.13.1 | discovered | `provider.apps.macos` |
| codebuddy | codebuddy | `~/.local/bin/codebuddy` | 2.189.0 | unclassified | Extra scan root（显式） |

`agent_client_apps` 共 86 行（2 discovered + 84 unclassified），`cli_scan_runs` state=partial/discovered_count=86。满足"资源列表出现 ≥1 真实 CLI 及来源"。

### 4b.3 本轮发现并修复的真实缺口（commit efadb123）

- 现象：`codebuddy` 未被任何扫描根发现，即便显式给 extra root 也不入表。
- 根因：`looks_like_agent_name()` 的 admit 启发式 12 个 marker 不含 `codebuddy`（"workbuddy" 不匹配 "codebuddy"），候选在 admits 阶段被丢弃；且本机 WorkBuddy 沙箱在 PATH 前 24 项注入大量 shim 目录，真实 `~/.local/bin` 排在第 32 项，被 `MAX_PATH_ENTRIES=24` 截断。
- 修复：`mod.rs` admit marker 12→13 加 `codebuddy`（仅启发式，冻结的 13-signature catalog 零改动，不破坏 `tc049` 计数断言）；集成测试 `tc050_codebuddy_on_an_extra_root_is_discovered_as_a_visible_candidate` 用真实文件系统证明 codebuddy 作为 unclassified developer-tool 带证据入表。
- 验证：daemon lib 7 单测 / discovery 集成 7 测试 / root workspace / fmt / clippy / 5 项文档守卫全绿；真机 codebuddy 最终入表（Extra scan root 生效）。

### 4b.4 证据引用（本机留档，gitignored）

- `evidence/client_harness/M0-D3/harness-report.json`、`gate.json`、`screenshots/cli-scan.png`
- `evidence/client_harness/M0-D3/logs/client-stdout.log`（真实 daemon IPC/扫描日志）

## 4c. D4 演示增量与证据（2026-12-16 当晚，提前于 12-21 计划日）

D4 验收（PLAN-001 §2）：`work_item / host_session / artifact` 三张最小表 + 迁移，写入一条记录后重启仍在（首轮重启验证）。这是纯持久化底座增量，验证载体是真实文件 DB 的首轮重启闭环测试，而非 UI（UI 建需求属 D5）。

### 4c.1 轻量 3 步流程结果（PLAN-002 §5）

| 步骤 | 命令/方法 | 结果 |
|---|---|---|
| 构建 | 在 `src-tauri/` 工作区 `cargo test -p maestro-infrastructure`（编译真实 crate） | `Finished test profile`，`maestro-infrastructure v0.1.0` 编译通过 |
| 底座演示 | `m0_d4_written_rows_survive_a_full_close_and_reopen`：真实文件 DB → `migrate(1.4.0)` → 写 `projects`/`work_items`/`artifacts` + FK 父链（`employee_profiles`/`cli_installations`/`employee_sessions`）→ `host_session_bindings` → drop `Db`（连接关闭、WAL checkpoint）→ `Db::open` 重开 → 读回三表 | `1 passed`；schema_version 仍为 `1.4.0`，work_item title=`D4 restart check`、artifact name=`D4 note`、host_session_id=`host-d4` 全部读回一致 |
| 冒烟回归 | `cargo test -p maestro-infrastructure` 全量 + 9 项文档守卫 | 76/76 passed（含 `the_migrated_schema_matches_the_contract_snapshot`、`a_v1_1_database_runs_the_data_upgrade_and_skips_the_bootstrap`）；9/9 守卫 rc=0；`cargo fmt --all -- --check` 无差异 |

### 4c.2 关键事实（grounded）

- 三张 M0 最小表在 schema 1.4.0 基线中已存在，无需新增 DDL：`work_items`（`migrations/0001_initial.sql:213`）、`host_session_bindings`（`:453`）、`artifacts`（`:576`）。D4 的增量是**验证持久化闭环**，不是新建表。
- `host_session_bindings` 位于外键链下游（`employee_sessions` + `cli_installations` → host_session_bindings），测试构造了完整合法父链；`Db::open` 流程恢复 `PRAGMA foreign_keys=ON`（`connection.rs`），因此父链被真实 FK 校验，测试非空跑。
- `work_items` 需父表 `projects`，同样在测试中真实插入。
- 真机 GUI 验证在 D3 已覆盖 `db.migrate outcome=ok`（schema 1.4.0）；D4 的重启闭环由真实 DB 单元测试严格证明（drop `Db` 是真实连接关闭，`Db::open` 是真实重开），不以文档测试替代。

### 4c.3 证据引用

- 测试源码：`src-tauri/crates/maestro-infrastructure/src/sqlite/migrations.rs` 的 `m0_d4_written_rows_survive_a_full_close_and_reopen`
- 运行输出：`1 passed; 0 failed`（单测）、`76 passed; 0 failed`（全量）、9 项守卫 rc=0（本机终端留档）

## 4d. D5 演示增量与证据（2026-12-16 当晚，提前于 12-22 计划日）

D5 验收（PLAN-001 §2）：UI 手动建需求——表单创建 Work Item，新建后列表可见，刷新后仍在。证据来自真机客户端（head `b7de50b5dabd8528218cb84bc9666fea15f5d810`，二进制内嵌 commit 与 HEAD 一致）。

### 4d.1 命令表面 11 → 13（additive，契约已声明）

契约 `commands.yaml` 1.7.0 **早已声明** `workItem.create` / `workItem.list`（:509-528）、`events.yaml` 声明 `work_item.created`、schema 1.4.0 已有 `work_items` / `work_item_revisions` 表。D5 是实现这些已声明但未接通的方法，不改契约。实现表面从冻结的 11 命令追平到 13，同步六个注册点：daemon dispatch、Tauri `#[command]`+`invoke_handler`、`build.rs` AppManifest、`capabilities/system-ipc.json`、`permissions/system-ipc.toml` + 两个 autogenerated 权限、IPC facade `ALLOWED_COMMANDS`；三处"恰好 11 / 第十二个必须被拒"守卫断言改为 13/extra。

### 4d.2 轻量 3 步流程结果（PLAN-002 §5）

| 步骤 | 方法 | 结果 |
|---|---|---|
| 构建 | 前端 `pnpm typecheck` / `pnpm build` / `pnpm lint`；`cargo build --release`（共享 `CARGO_TARGET_DIR`，二进制内嵌 commit=b7de50b5） | 全 exit 0；前端 3160 modules built，桌面 release `Finished in 47.24s` |
| 真机演示 | 启动真实 maestro-desktop → AXWindow → 点 `Dev/Diagnostics` → `Start/Reconnect Daemon` → 点 `需求工作台` → 真键盘输入标题/描述（CGEvent，非 AX setvalue——后者不触发 React onChange，已实测）→ 点 `创建需求` → GUI 列表读回 → `screencapture` → 全进程重启 → 再次读回 | GUI `需求列表（0）→（1）`，标题 `D5-real-client-item` 可见；DB `work_items` 1 行、`work_item_revisions` 1 行、`work_item.created` 事件 1 条；重启后 GUI 与 DB 仍见同一行 |
| 冒烟回归 | desktop `cargo test --lib` + `cargo clippy --all-targets -D warnings`；前端 IPC 72 tests + 组件 32 tests；9 项文档守卫 | desktop 79/79、clippy rc=0、IPC 72/72、组件 32/32、守卫 9/9；真机 gate `real_client_operation: PASS` |

### 4d.3 关键事实（grounded）

- 后端新增 `WorkItemRuntime`（`src-tauri/desktop/src/work_items.rs`）：create 走严格参数校验 + 幂等（`command_idempotency`，复用 005 helper）+ 单事务写最小骨架（project/workflow/team，全 `ON CONFLICT DO NOTHING`）+ work_item + revision + `work_item.created` 事件；list 读 `work_items` 返回契约 `{items,next_cursor}`。全部复用已存在产品表，无新 DDL。
- 幂等 replay 返回与冻结 `$defs/WorkItem` 相同的存储对象（无 `replayed` 标记，遵循 `additionalProperties: false`），与 `cli.scan` replay 范式一致。
- 前端新增 `WorkItemsPage`（需求工作台路由 `/work-items`）+ IPC facade 严格 parser `asWorkItem` / `asWorkItemList`；所有列表值来自真实 `workItem.list`，创建来自真实 `workItem.create`，无 mock、无臆造字段。
- 真机验证的坑：AX `AXUIElementSetAttributeValue` 不触发 React 受控输入的 `onChange`（首轮 title 为空 → `state=FAILED message=title is required`，未发 IPC），System Events keystroke 被 macOS 权限拦截（-10004）；改用现场编译的 CGEvent helper 发真实键盘事件后闭环成立。这是验证方法问题，非产品缺陷。
- clippy 顺带修复基线既有 `type_complexity`（`validate_agent_client_list_arguments` 返回类型提别名），非 D5 功能改动。

### 4d.4 证据引用（本机留档，gitignored）

- `evidence/client_harness/M0-D5/harness-report.json`、`gate.json`、`screenshots/work-items-created.png`、`screenshots/work-items-after-restart.png`
- `evidence/client_harness/M0-D5/logs/phase1-stdout.log`、`phase2-stdout.log`（真实 daemon workItem IPC 日志）
- 提交：`b7de50b5`（后端 13 命令 additive）、本文件提交（前端+真机+文档）

## 4e. D6 演示增量与证据（2026-12-17 本机，headless ACP 链路验收）

D6 验收（PLAN-001 §2）：选一条 Work Item + 选一个已发现 CLI，经 ACP 发起会话并送一条真实 prompt；会话记录与调用日志可查。本机执行载体为 headless 真实 `buddycn --acp` 链路（非 mock），GUI 点击路径因登录授权受限未覆盖，用户已明确接受 headless 作为本轮验收。

### 4e.1 轻量 3 步流程结果（PLAN-002 §5）

| 步骤 | 命令/方法 | 结果 |
|---|---|---|
| 构建 | 前端 `pnpm --dir src build` + `cd src-tauri/desktop && cargo build --release`（独立复核 5 项：cargo test --lib / pnpm typecheck / pnpm test / pnpm build / cargo build --release） | 全 exit 0；桌面二进制 13.8MB，内嵌 commit = HEAD `f23ddb1029c329d71ae04a5edbb5d541f21c30ed` |
| 真机演示（headless ACP） | Python 子进程驱动真实 `buddycn --acp`（`ELECTRON_RUN_AS_NODE=1`，exe + cli.js 绕过 .cmd）走 `initialize` → `session/new` → `session/prompt` | 三步全 PASS；initialize `protocolVersion=1` / `loadSession=true` / `authMethods=[]`；sessionId `1422c750-1541-49ad-ac55-76b31a8c8316`；`stopReason=end_turn` |
| 冒烟回归 | `cargo test --lib` 84/84 + 前端 typecheck/test/build + 契约守卫（test_schema_invariants）；gate 判定 | 全 exit 0；`gate.json` `real_acp_operation: PASS`（GUI CLIENT-SMOKE-01 未单独跑，见 4e.4 边界） |

### 4e.2 真实 prompt 与响应回收（grounded）

- 发送的真实 prompt（用户过目确认）：「请用一句话介绍你自己，并说明你能帮我做什么。」
- 回收的 assistant 文本（45 行 NDJSON transcript 中 36 条 session/update 通知聚合）：「我是腾讯混元Hy，一名AI编码助手，可以帮你编写、修改和调试代码，解答技术问题，并协助管理项目开发任务。」（52 字）
- `session/prompt` 返回 `stopReason=end_turn`、`error=null`，证明 ACP 分发→响应回收闭环成立。
- 全程经真实 CodeBuddy CN v5.0.0 CLI（commit 80058dbc），非 mock、非 API-only；stderr 中 `wsl.exe`/`reg.exe` 被沙箱黑名单拦截属 CLI 启动旁路探测，不影响主链路。

### 4e.3 命令表面 13 → 16（契约已声明，additive）

契约 `commands.yaml` 1.7.0 **已声明** D6 所需的 `workflowRun.list` / `executionLog.list` 与事件 `workflow.run.created` / `workflow.run.state.changed` / `execution_log.appended`；本轮仅**新增 1 条 additive 命令** `execution.dispatchPrompt`（`params_schema: #/$defs/ExecutionDispatchRequest`、`result_schema: #/$defs/WorkflowRun`、`mutating: true`、`idempotency_required: true`）及配套 `$defs`（+42 行），契约版本不变。实现表面从 13 追平到 16，同步六个注册点：daemon dispatch、Tauri `#[command]`+`invoke_handler`、`build.rs` AppManifest、`capabilities/system-ipc.json`、`permissions/system-ipc.toml` + 3 个 autogenerated 权限（`execution.dispatchPrompt` / `workflowRun.list` / `executionLog.list`）、IPC facade `ALLOWED_COMMANDS`；守卫脚本 `test_schema_invariants.py` 仅把冻结计数 243→244 / 146→147 更新到新基线，未放宽断言。

### 4e.4 关键事实与边界

- 后端新增 `acp.rs`：封装 `buddycn --acp` 的 NDJSON JSON-RPC 客户端（`initialize`→`session/new`→`session/prompt`，`CREATE_NO_WINDOW` + watchdog 超时，默认 CLI 路径 `D:\xuesh\AppData\Local\Programs\CodeBuddy CN\bin\buddycn.cmd`，超时 120s）；`dispatch.rs`：落 `workflow_runs` / `execution_streams` / `execution_log_records` 并写 `workflow.run.created` / `state.changed` / `execution_log.appended` 事件，带幂等键，全部复用已存在产品表，无新 DDL。
- 前端 `WorkItemsPage`（需求工作台路由 `/work-items`）加"选需求 + 选 CLI + 输入 prompt → 分发"交互，展示最近会话记录与调用日志；所有值来自真实 IPC（`execution.dispatchPrompt` / `workflowRun.list` / `executionLog.list`），无 mock。
- **验收边界（如实记录）**：headless 链路证明 ACP 分发 + 响应回收链路打通，且实现代码已落库可查；但桌面客户端 GUI 点击路径未跑（Windows Hello PIN 登录无法完成计算机控制一次性授权，需输入"电脑登录密码"），`CLIENT-SMOKE-01` 未单独跑 GUI 冒烟。此边界经用户明确知悉并接受为 M0 本轮验收口径，不降低 ACP 链路真实性。
- 产品实现代码在 `main` 工作区，D6 提交 `61457174` 已提交并推送至 `origin/main`（2026-12-17 项目负责人确认后同步远程；此前"未 push"的记录已过时，见 §6 收敛说明）。

### 4e.5 证据引用（本机留档，gitignored）

- `evidence/client_harness/M0-D6/transcript.ndjson`（45 行完整 JSON-RPC 交互：send/recv + 时间戳）
- `evidence/client_harness/M0-D6/harness-report.json`（步骤计时、prompt、响应、sessionId、stopReason）
- `evidence/client_harness/M0-D6/gate.json`（`real_acp_operation: PASS` + `mode: headless ACP chain verification (no GUI)`）

### 4e.6 遗留收敛（2026-12-17 晚，用户要求"重新收敛后从 D7 继续"）

D6 提交 `61457174` 当时自测漏掉两处门禁失败，均属可逆收敛，不改契约、不改产品行为：

| 遗留项 | 症状 | 修复 |
|---|---|---|
| 文档契约守卫未同步 | `test_document_contracts.py` 仍断言 `$defs=243` / `commands=146`，而 D6 已把契约加到 244/147（只同步了 `test_schema_invariants.py`） | 把该脚本两处冻结计数更新到 244/147，与 `test_schema_invariants.py` 一致；不放宽断言 |
| desktop clippy `-D warnings` 失败 | 5 个错误：`dispatch.rs` 顶层 `AcpError`/`AcpSessionResult` 未使用、机器专用死常量 `DEFAULT_CLI_PATH`、`append_event`/`append_log`/`execution_dispatch_prompt` 参数超限 | unused imports 移入 `#[cfg(test)]` 模块；删除无调用方的硬编码 Windows 路径常量（CLI 路径本就必填）；三处参数超限按项目既有先例加 `#[allow(clippy::too_many_arguments)]` |

收敛后门禁：desktop `cargo test --lib` 84/84、`cargo clippy --all-targets -- -D warnings` 干净、前端 typecheck/test/build 全绿、9 项文档与契约守卫全绿。看板 `rlxe7w` 先转回 `running`，本轮推送后复位 `done`。

## 4f. D7 增量（2026-12-17 本机，UI 回收展示 + 真机 GUI 闭环全部完成）

D7 验收（PLAN-001 §2）：取回执行输出与终态写回 SQLite，UI 展示最近结果；结果与需求对应、终态正确。

### 4f.1 已落地（不依赖 CLI 认证）

| 能力 | 实现 | 证据 |
|---|---|---|
| 输出回收纯函数 | `ipc.ts` 新增 `latestAssistantOutput(logs)`：只从 `acp.prompt.completed` 日志取 `assistant_text`/`session_id`/`stop_reason`，按最大 seq 取最近一条；非字符串字段返回 null（不编造） | `ipc.test.ts` 2 项 D7 测试：真实 completion 回收 + 最新 seq 优先；忽略非 completion 事件/非字符串字段 |
| UI 最近结果卡片 | `WorkItemsPage` 会话表支持点击任一行 → 按 `workflow-run:<id>` stream 读 `executionLog.list` → 展示需求 ID、run ID、终态 stop_reason、session_id、assistant_text；dispatch 成功后自动回填；选中行高亮 | `src/features/work-items/WorkItemsPage.tsx`、`app/styles.css`（`.d7-selected-run`）；移除 D5 遗留死变量 `columns` |

写回侧（输出到 `execution_log_records.payload_json`、终态到 `workflow_runs.state`）由 D6 的 `dispatch.rs` 已实现并经单测覆盖，D7 未重复实现。

### 4f.2 认证根因澄清（2026-12-17 晚，用户登录后收敛）

- **两类 CLI 被混淆**：`~/.local/bin/codebuddy`（CodeBuddy Code CLI 2.189.0）`codebuddy doctor` 显示 `User ID: Not logged in`，其 `session/new` 返回 `Authentication required`——这不是用户已登录的那个 CLI。用户实际登录的是 **CodeBuddy CN 5.0.0**（`/Applications/CodeBuddy CN.app` 内置 `cli.js`，commit `80058dbc`，与 D6 headless 验收同款）。干净环境与完整沙箱环境两种 env 下探针均以该 CLI 三步全 PASS（`initialize`/`session/new`/`session/prompt` → `stopReason=end_turn`）。
- **macOS 启动适配**：产品 `acp.rs` 在 macOS 用 `Command::new(cli_path).arg("--acp")` 直接执行，而 CN CLI 需 `ELECTRON_RUN_AS_NODE=1 Electron cli.js --acp`（与 D6 在 Windows 用 `cmd.exe /C buddycn.cmd` 同类适配）。真机验证用 gitignored 转发启动器 `evidence/client_harness/M0-D7/codebuddy-cn-acp.sh`（测试载体，非产品代码、非 stub）把产品协议转发到真实已登录 CN CLI。

### 4f.2b 真机 GUI 闭环（登录授权后完成，exit 0）

冻结场景 `M0-D7-GUI-DISPATCH-RECOVER`，head `3b43a82a`，真机 harness `evidence/client_harness/M0-D7/runner.py`：

| 步骤 | 方法 | 结果 |
|---|---|---|
| 构建 | `pnpm --dir src build` + `cargo build --release`（共享 target）+ codesign | 全 exit 0；内嵌 commit=HEAD `3b43a82a`，codesign verify 通过 |
| 真机分发 | 启动真实客户端 → Dev/Diagnostics → Reconnect Daemon → 需求工作台 → 键盘选中需求 `D5-real-client-item` + CLI `CodeBuddy CN 5.0.0 (logged-in)` → CGEvent 真键盘输入 prompt `Reply with exactly: D7-REAL-GUI-OK` → 发起分发 | GUI `state=DISPATCHED workflow_run_id=run-m0-3d64ce4e7f32c01a state=completed run_no=2`；真实 ACP transcript 经 `bridge.py` 镜像留档（`IN=3`、`id:3 result stopReason=end_turn`） |
| 输出回收展示 | dispatch 成功后 `handleDispatch` 从 `executionLog.list` 回收 → D7「最近执行结果」卡片 | AX 真实读回：`work_item_id=wi-eedd92cb9a49d9d5 workflow_run_id=run-m0-3d64ce4e7f32c01a stop_reason=end_turn`、`session_id=821bfff5-…`、`occurred_at=…`、assistant_text 含 `D7-REAL-GUI-OK`；会话记录 2 行 completed |
| DB 读回 + 重启 | SQLite 读 `workflow_runs` / `execution_log_records`；全进程重启后再读 | 2 条 run 均 `completed`，2 条 `acp.prompt.completed` 日志 payload 含 assistant_text/session_id/stop_reason；重启后 GUI 会话记录与 DB 仍见同两条 run |
| 冒烟 | 前端 typecheck/test(76+32)/build/lint、desktop `cargo test --lib` 84/84 + fmt + clippy、文档/契约守卫 | 全绿；`gate.json` `real_client_operation: PASS`，截图 `d7-recovered.png`(6.3MB) / `d7-after-restart.png` |

### 4f.2c 真机暴露并修复的产品缺陷（acp.rs）

- **症状**：CN CLI 在 `session/prompt` 返回 `stopReason=end_turn` 后保持进程存活（等待更多 stdin），而产品 `acp.rs::run_prompt` 在 `drive_session` 返回后调用 `child.wait()` 等待子进程自行退出 → 阻塞到 120s watchdog；期间 daemon IPC 单线程被占，desktop 30s budget 到期报 `DAEMON_UNAVAILABLE`，run 永久卡 `running`、completion 未写回。Windows `buddycn.cmd` prompt 后自退，D6 未暴露。
- **实测证据**：独立驱动 CN CLI 三步后不 kill，`p.wait(timeout=8)` 超时（进程仍存活）→ bug 确认；bridge 镜像显示 ACP 三步全成功但 DB run 卡 `running`、无 completion log。
- **修复**：`drive_session` 返回后（拿到终态）主动 `child.kill()` 再 `child.wait()`，不留活着的 CLI 子进程；对 prompt 后自退的 CLI 是 no-op。修复后真机 dispatch 6s 内 created→running→completed，completion 落库，全链路闭环。desktop 84/84 + clippy 干净，前端全绿。属可逆收敛，不改契约、不改命令表面。

### 4f.3 门禁

前端 typecheck / test（76 IPC + 32 组件）/ build / lint 全绿；desktop `cargo test --lib` 84/84 + `cargo fmt --check` + clippy `-D warnings` 干净；文档/契约守卫（`test_document_contracts` / `test_schema_invariants` / `test_main_branch_claim_protocol` / `test_i0_1_evidence` / `test_gate_record` / `test_client_harness` / `test_state_validate` / `test_doc_encoding`）全绿，`build_env.sh --check` rc=0；`test_build_env.py` 在本机沙箱下 2 项 subprocess 超时（非本次改动引入，工具链直验通过）。真机 gate `real_client_operation: PASS`。

## 4g. D8 增量（2026-12-18 本机，最简三态看板 + 状态切换持久化）

D8 验收（PLAN-001 §2）：待开始 / 进行中 / 完成 三列，Work Item 可切换状态并持久化；状态切换后重启仍在；状态随执行推进。

### 4g.1 契约 additive 扩展与命令表面 16 → 17

契约 1.7.0 未声明看板状态切换命令，按既有 additive 先例只追加、不改既有条目：
- `contracts/commands.yaml` 追加 `workItem.setStatus`（`mutating: true`、`idempotency_required: true`、params `#/$defs/WorkItemStatusSet`、result 复用冻结 `#/$defs/WorkItem`）。
- `contracts/ipc.schema.json` 追加 `$defs/WorkItemStatusSet`（`work_item_id` / `status ∈ {draft, running, accepted}` / `idempotency_key`，`additionalProperties: false`）与 `EventPayload_work_item_status_changed`（`work_item_id` / `previous_status` / `status`）。
- `contracts/events.yaml` 追加 `work_item.status.changed`（aggregate `work_item`）。
- 冻结计数仅更新基线（不放宽断言）：`$defs` 244→246、commands 147→148、events 61→62；`test_schema_invariants.py` 与 `test_document_contracts.py` 同步。
- 六个注册点同步：daemon dispatch、Tauri `#[command]`+`invoke_handler`、`build.rs` AppManifest、`capabilities/system-ipc.json`、`permissions/system-ipc.toml` + `permissions/autogenerated/workItem.setStatus.toml`、前端 facade `ALLOWED_COMMANDS`；ACL 守卫常量 16→17。

### 4g.2 实现（后端 + 前端）

| 层 | 内容 | 证据 |
|---|---|---|
| 后端状态切换 | `work_items.rs::set_status`：严格参数校验、幂等（`command_idempotency`）、只允许三个目标状态 `draft/running/accepted`、缺失需求拒绝、真实变更才写 `work_item.status.changed`、返回冻结 `WorkItem` | `daemon.rs` 测试 `m0_d8_set_status_switches_board_state_persists_and_appends_event`：draft→running、同 key 重放、异体冲突 `IDEMPOTENCY_CONFLICT`、非法状态/缺失需求拒绝、重开 DB 仍 running、恰好 1 条 status 事件 |
| 状态随执行推进 | `dispatch.rs`：分发开始 `draft→running`，ACP 成功 `running→accepted`，ACP 失败回到 `draft`；每次真实变更写同一冻结事件 | `dispatch.rs` 测试扩展（成功链路 2 条 status 事件 + 终态 accepted）与 `d8_a_failed_dispatch_returns_the_work_item_to_draft` |
| 三列看板 UI | `ipc.ts` 新增 `WORK_ITEM_BOARD_COLUMNS`（待开始 draft/configured/ready_to_run/blocked、进行中 running/waiting_human/ready_for_acceptance、完成 accepted/delivered/cancelled/archived）+ `boardColumnForStatus` 纯函数 + `setWorkItemStatus` facade；`WorkItemsPage` 渲染三列与「移到待开始/进行中/完成」按钮，切换后重读真实 `workItem.list`；`styles.css` `.d8-board*` | 前端 79 IPC（+3 D8 测试：ALLOWED_COMMANDS、列映射、facade 校验与 snake_case 线参）+ 32 组件全绿 |

说明：`workItem.status.changed` 的 payload 在 `events.payload_json`（DB）与 replay envelope 的 `payload` 字段中均为对象；看板不隐藏未知状态（归入待开始列）。

### 4g.3 真机验证（真机 GUI，head 43f7d588）

`evidence/client_harness/M0-D8/runner.py` 三轮真实进程（AX 驱动 + SQLite 读回 + 截图）：

| 阶段 | 动作 | 结果 |
|---|---|---|
| phase1 | 启动真实客户端 → Dev/Diagnostics → Reconnect Daemon → 需求工作台 → 初始看板 `待开始（1）/进行中（0）/完成（0）` → AX 真实点击「移到进行中」 | GUI `state=STATUS_SET`、列标题变 `进行中（1）`；DB `work_items.status=running`；事件 `work_item.status.changed` payload `previous_status=draft,status=running`；截图 `d8-board-running.png` |
| phase2 | 全进程退出重启 → 需求工作台读回；再点「移到完成」 | 重启后 `进行中（1）` 且 DB 仍 running（持久化 PASS）；切换后 `完成（1）`、DB `accepted`、新事件 `previous_status=running,status=accepted`；截图 `d8-after-restart-running.png` / `d8-board-done.png` |
| phase3 | 再次全进程退出重启 | 重启后 `完成（1）`、DB 仍 accepted；截图 `d8-after-restart-done.png` |
| gate | `gate.json` | `real_client_operation: PASS`，`verdict: PASS` |

### 4g.4 门禁

前端 typecheck / test（79 IPC + 32 组件）/ build / lint 全绿；desktop `cargo test --lib` 86/86、`cargo fmt --all -- --check` 干净、`cargo clippy --all-targets -- -D warnings` 干净；8 项文档/契约守卫全绿（`test_build_env.py` 的沙箱 subprocess 超时同 §4f.3 属环境非回归）；release 二进制内嵌 commit=`43f7d588`，codesign 验证通过；真机 gate `real_client_operation: PASS`。

## 4h. D9 增量（2026-12-18 本机，端到端串通 + 可重跑冒烟脚本）

D9 验收（PLAN-001 §2）：建需求 → 分发 → 回收 → 看板 → 重启恢复全链路真实客户端走通；一条可重跑冒烟脚本 exit 0。

### 4h.1 冒烟脚本 `scripts/m0_smoke.py`（已提交，可重跑）

```bash
python3 scripts/m0_smoke.py --timeout 180   # exit 0 = PASS
```

- **真实链路**：驱动真实 `maestro-desktop` GUI（AX 驱动 + CGEvent 真键盘输入，驱动源码复用 `scripts/client_harness.py` 内嵌 axctl 并内嵌 keyctl）→ 真实 Tauri IPC → 真实 ACP（本机已登录 CodeBuddy CN 5.0.0；脚本自动在临时目录生成 `ELECTRON_RUN_AS_NODE=1 Electron cli.js "$@"` 转发启动器并写入 `cli_installations` 夹具行）。
- **隔离与可重跑**：运行前备份现有 `maestro.db`（含 `-wal/-shm`），在**全新空库**上经 Diagnostics 的 `Start / Reconnect Daemon` + `Create / Migrate` 迁移到 schema 1.4.0，跑完后在 `finally` 中原样还原 —— 不污染真实数据；连续运行两次均 PASS / exit 0（本机实测）。
- **覆盖步骤**（每步 PASS 记录在 `evidence/smoke/report.json`）：`prepare_environment` → `fresh_database` → `open_diagnostics`（daemon RUNNING）→ `db_migrate_gui`（schema 1.4.0）→ `fresh_board_empty` → `create_work_item_gui` → `board_shows_todo` → `dispatch_gui`（`state=DISPATCHED`）→ `acp_completed_persisted`（`acp.prompt.completed` payload 含 `M0-E2E-SMOKE-OK`）→ `recover_output_in_gui`（D7 卡片）→ `board_auto_advanced_to_done`（DB `accepted` + 看板 `完成（1）`）→ 进程重启 → `restart_recovery`（GUI 标题/看板 `完成（1）`/`会话记录（1）` + DB 需求/run/输出三者在）→ 截图 `e2e-phase1.png` / `e2e-after-restart.png`。
- **构建自检**：二进制 `strings` 不含 HEAD 时自动重建（`pnpm --dir src build` + `cargo build --release` + `codesign`）；`--skip-build` 可跳过。
- **前置条件**：macOS 辅助功能授权（与既有 client_harness 相同）与已登录的 `/Applications/CodeBuddy CN.app`；可用 `--cli-wrapper` 指定其他已登录 CLI 转发器。

### 4h.2 端到端暴露并修复的 UI 缺陷

- 现象：分发成功并落库（run completed、work_item 状态由 daemon 自动推进到 `accepted`）后，同一屏的看板卡片仍停在「待开始」，需手动刷新才移动。
- 根因：`WorkItemsPage.handleDispatch` 成功后只刷新会话记录（`refreshRuns`）与日志，未重读 `workItem.list`。
- 修复：`handleDispatch` 成功后 `await refresh()` 再 `refreshRuns`，看板立即随执行推进；前端 79 IPC + 32 组件全绿。

### 4h.3 门禁

前端 typecheck / test（79 IPC + 32 组件）/ build / lint 全绿；desktop `cargo test --lib` 86/86、`cargo fmt --check`、clippy `-D warnings` 干净；9 项守卫（含 `test_case_library`）全绿；`scripts/m0_smoke.py` 两次运行 exit 0，`evidence/smoke/gate.json` `real_client_operation: PASS`。

## 4i. D10 验收 Demo 与 M0 退出核验（2026-12-18 本机，MVP 冻结）

D10 验收（PLAN-001 §2 / §4）：7 项能力在真实客户端逐条打勾并留截图/录屏；跑通端到端冒烟脚本；无未解释的阻断性缺陷；已知问题登记为 M1 待办；冻结 MVP 并给出 M1 排期。

### 4i.1 验收载体与可重跑 Demo 脚本

- **冻结候选**：`main` 提交 `65296be2`（D9 文档收尾 head；schema 1.4.0、契约 1.7.0、命令表面 17）；release 二进制 `/Users/xuesh/.maestro/cargo-target/release/maestro-desktop` `strings` 内嵌 commit=`65296be2`，`codesign` 验证通过。
- **Demo 脚本**（提交 `516ca97c`）：`scripts/m0_acceptance.py`，复用 `m0_smoke.py` 的隔离/驱动能力，在隔离空库上经真实 GUI 串联 7 项能力并逐项截图，全程用 `screencapture -x -v` 录屏；`--no-record` 可跳过录屏；退出码 0/1/2/3 与冒烟脚本一致。
- **一跑命令**（本机最终候选实测）：

```bash
python3 scripts/m0_acceptance.py --skip-build --timeout 180   # exit 0, 7/7 PASS
python3 scripts/m0_smoke.py --skip-build --timeout 180        # exit 0, e2e PASS
```

- **本轮结果**：acceptance `exit 0`、7/7 PASS、`evidence/acceptance/gate.json` `real_client_operation: PASS`；smoke `exit 0`（隔离空库 `work_item_id=wi-35981683d4885a71` accepted，finally 原样还原真实 DB）。证据（gitignored 本机留档）：`evidence/acceptance/report.json`、`gate.json`、`screenshots/cap*.png`（8 张）、`demo/M0-acceptance-demo.mov`（79,578,705 bytes，QuickTime `.mov`）；`evidence/smoke/report.json`、`gate.json`。

### 4i.2 7 项能力逐条打勾（真实客户端 GUI 实测）

| # | 能力 | 真机实测结果 | 证据 |
|---|---|---|---|
| 1 | 桌面壳可启动可安装 | 启动真实 release 客户端：AX 读回 `Version 0.1.0`、`Commit=65296be2`、`Data Source=TAURI_IPC_REAL`、`Mock Mode=DISABLED`；Cmd+Q 正常退出 `exit_code=0` 后全进程重启成功。**边界**：macOS 安装包（`.app/.dmg`）未打包（`tauri.conf.json` 的 `bundle.targets` 仍为 `msi`）→ 登记 M1 待办 #1；M0 验收口径为可启动/版本可读/正常退出 | `screenshots/cap1-shell-version.png`；report `cap1_shell_launch_version`、`cap1_shell_clean_exit` |
| 2 | 启动扫描到 ≥1 本机 CLI 及发现来源 | Diagnostics 点 `Scan clients` → 真实 `cli.scan`：`agent_client_apps=87`，87 行均有发现来源；例 `豆包桌面端(doubao_desktop)`、`WorkBuddy(workbuddy)` 为 `discovered`、来源 `provider.apps.macos`，GUI 列表可见。**边界**：首次启动自动扫描未实现（当前手动触发；且沙箱 PATH 截断下 codebuddy 需 Extra scan root）→ 登记 M1 待办 #2 | `screenshots/cap2-cli-scan.png`；report `cap2_cli_scan_lists_real_cli`（DB 87/87 行带来源） |
| 3 | UI 手动新建一条需求 | 真键盘（CGEvent）输入标题 `M0-ACCEPTANCE-DEMO` + 描述 → 点 `创建需求`：`state=CREATED`，DB `work_items` 行 `wi-698489419aadacee` `status=draft`，看板 `待开始（1）` | `screenshots/cap3-work-item-created.png`；report `cap3_form_inputs_visible`、`cap3_ui_create_work_item` |
| 4 | 真实分发执行一次 | 真键盘选择需求 + 已发现 CLI（CodeBuddy CN 5.0.0 转发启动器），输入 prompt `Reply with exactly: M0-ACCEPT-OK` → `发起分发`：GUI `state=DISPATCHED`，真实 ACP 完成，`workflow_runs=1 completed`，`acp.prompt.completed` 1 条且 payload 含 `M0-ACCEPT-OK` | `screenshots/cap4-dispatch.png`；report `cap4_prompt_typed`、`cap4_real_dispatch_acp` |
| 5 | 回收执行结果并展示 | D7 卡片经真实 `executionLog.list` 展示 `work_item_id=...`、`stop_reason=end_turn` 与 assistant_text `M0-ACCEPT-OK` | `screenshots/cap5-output-recovered.png`；report `cap5_recover_output_in_gui` |
| 6 | 最简三态任务看板 | 手动「移到进行中」→ 列 `进行中（1）`、DB `running`；「移到待开始」→ `待开始（1）`、DB `draft`；分发后看板自动推进 `完成（1）`、DB `accepted`；DB status 事件持久化 | `screenshots/cap6-board-manual-switch.png`、`cap6-board-auto-done.png`；report `cap6_board_*` |
| 7 | SQLite 持久化 + 重启恢复 | 全进程退出重启 → 需求工作台读回 `M0-ACCEPTANCE-DEMO`、`完成（1）`、`会话记录（1）`；真实点击会话行重新回收 `M0-ACCEPT-OK`/`stop_reason=end_turn`；DB work_item accepted、run completed、completion log 含输出 | `screenshots/cap7-after-restart.png`；report `cap7_restart_recovery`、`cap7_recover_after_restart_click` |

### 4i.3 M0 退出条件核验（PLAN-001 §4）

| # | 退出条件 | 结论 | 依据 |
|---|---|---|---|
| 1 | 7 项能力真实客户端通过并有截图/录屏 | **PASS**（2 项明示边界：macOS 安装包、首次启动自动扫描，均登记 M1 待办） | §4i.2；`evidence/acceptance/` 8 张截图 + Demo 录屏 |
| 2 | 端到端冒烟脚本干净环境重跑通过 | **PASS** | `scripts/m0_smoke.py --skip-build --timeout 180` exit 0；隔离空库→迁移→全链路→还原；`evidence/smoke/gate.json` PASS |
| 3 | 无未解释的阻断性缺陷（崩溃/数据丢失/无法启动） | **PASS** | 验收全程无崩溃/数据丢失/无法启动；D7/D9 真机暴露的 2 个缺陷已修复并回归；其余已知问题全部解释并登记 M1 |
| 4 | 不要求 360 AC / 262 用例全绿；遗留登记 M1 | **PASS** | M1 待办 6 项见 §7 / `docs/12` §5.1；已建看板 `M1-BACKLOG` 子任务 |

**冻结结论**：M0 MVP 范围与候选基线 `65296be2` 冻结；此后功能增量只在 M1 及后续迭代进行（按 `docs/12` §5.1）。

### 4i.4 验收中暴露的工具链问题与修复（非产品代码）

- 现象：D10 复跑时 `keyctl` 的合成键盘事件（CGEvent keyboardSetUnicodeString）在中文输入法（Pinyin）下不再进入输入框（截图可见输入框有焦点但无文本）；`osascript System Events` 受 TCC 拦截（-10004）不可用。
- 根因：注入事件使用 `nil` event source 且逐字符发送，输入法/系统会吞掉未带 source 的合成键盘事件。
- 修复（仅 `scripts/`）：`scripts/m0_smoke.py` 的 `KEYCTL_SWIFT` 改用 `CGEventSource(stateID: .hidSystemState)`、`flags=[]`、整串 UTF-16 一次下发，并新增 `keyctl activate <pid>`（`NSRunningApplication.activate`）；`scripts/m0_acceptance.py` 复用并对齐。修复后在中文输入法下 acceptance 7/7 PASS、smoke exit 0。不改产品代码/契约。

### 4i.5 门禁

- 前端：`pnpm typecheck` / `test`（79 IPC + 32 组件）/ `build` / `lint` 全绿（D9 后无产品代码变更）。
- desktop：`cargo test --lib` 86/86、`cargo fmt --all -- --check`、`cargo clippy --all-targets -- -D warnings` 干净（D9 后无产品代码变更）。
- 文档/契约守卫 9 项全绿（`test_build_env.py` 沙箱 subprocess 超时属既有环境项）；真机 acceptance exit 0（7 项 PASS + 录屏）、smoke exit 0；二进制 commit=65296be2。

## 5. 已接受 / 拒绝的决策

| 决策 ID | 级别 | 结论 | 依据 |
|---|---|---|---|
| D-RPLAN-001 | 维护者决策 | 已接受（基线落地） | `docs/iterations/REPLAN-2026-12-16-session.md` |
| M0-D1-CARRIER | D0（可逆执行细节） | 状态载体 = 本会话记录 + bootstrap；不改 `tasks.yaml`（`# GENERATED` 投影视图，手编会破坏 `state_project --check`） | PLAN-002 §4；AGENT_EXECUTION_GUIDE §8 |
| M0-D2-EARLY | D0（可逆排期细节） | D2 计划日 12-17，因 12-16 当晚工具链与真机链路均已就绪，提前完成并留证；不降低验收标准 | PLAN-001 §2（Slip 顺延不降标准；提前完成同理不降标准） |
| M0-D4-CARRIER | D0（可逆验证载体） | D4 是纯持久化底座增量，重启闭环用真实文件 DB 单元测试（`Db` drop + `Db::open`）证明，不以文档测试替代；UI 建需求留给 D5 真机验证 | PLAN-002 §5（构建/真机演示/冒烟）；D3 真机已覆盖 `db.migrate`，D4 覆盖重启持久化 |
| M0-D5-SURFACE | D2（已批准契约的 additive 实现，用户已授权） | 命令表面 11→13，接通契约 1.7.0 已声明的 workItem.create/list；不改 commands.yaml/ipc.schema.json/events.yaml；六注册点 + 三守卫同步更新 | 用户决策"additive 接通(推荐)"；契约已声明、schema/表已存在，属实现追平而非改契约 |
| M0-D6-CARRIER | D0（可逆验证载体，用户已授权） | 验收载体 = headless 真实 `buddycn --acp` 链路（initialize→session/new→session/prompt），非 mock；GUI 点击路径因 PIN 登录无法完成授权而不覆盖，如实记录为验收边界 | 用户决策"接受 headless 作为 D6 验收"（GUI 授权受阻后三选一）；ACP 底座与响应回收用真实进程证明 |
| M0-D6-SURFACE | D2（已批准契约的 additive 实现，用户已授权） | 命令表面 13→16：新增 additive 命令 execution.dispatchPrompt + 接通已声明的 workflowRun.list / executionLog.list；契约版本 1.7.0 不变，守卫计数 243→244 / 146→147 仅更新基线未放宽断言 | 契约 1.7.0 已声明 execution.* / workflowRun.* 语义与事件，属实现追平 + 1 条 additive；用户"委派实现 D6"授权 |
| M0-D6-CONVERGE | D0（可逆收敛，用户要求） | 同步 `test_document_contracts.py` 冻结计数到 244/147；clippy 5 错误按项目先例修复（imports 入 test 模块 / 删死常量 / allow 参数超限），不改契约不改行为 | D6 提交 61457174 自测漏掉两处门禁失败；BUILD.md 要求 clippy `-D warnings` 干净 |
| M0-D7-CARRIER | D0（可逆验收载体，用户已决策） | D7 真机 GUI 采用"直连需认证"路径：用户登录授权后用真实已登录 CLI 完成 GUI 分发 + 回收展示，不采用 stub | 用户决策；登录的 CLI 是 CodeBuddy CN 5.0.0（非未登录的 codebuddy 2.189.0），真机三步链路 PASS |
| M0-D7-ACP-KILL | D0（可逆缺陷修复，真机暴露） | `acp.rs::run_prompt` 拿到终态后主动 `child.kill()` 再 `wait()`，避免 prompt 后不自退的 CLI 阻塞 daemon；不改契约/命令表面 | CN CLI 在 `end_turn` 后保持进程存活导致 `child.wait()` 阻塞至 watchdog、run 卡 `running`；Windows buddycn 自退故 D6 未暴露 |
| M0-D8-SURFACE | D2（已批准契约的 additive 实现，用户已授权自动认领） | 命令表面 16→17：新增 additive `workItem.setStatus` + `$defs/WorkItemStatusSet` + `EventPayload_work_item_status_changed` + 事件 `work_item.status.changed`；契约版本 1.7.0 不变，冻结计数更新到 246/148/62 仅更新基线未放宽断言；分发自动推进需求状态（draft→running→accepted，失败回 draft） | 契约 1.7.0 无看板状态切换命令；三列看板（D8 验收：状态可切换并持久化）需要真实落库；按 D6 additive 先例只追加不改既有条目 |
| M0-D9-SMOKE | D1（可逆验证脚本，用户已授权自动认领） | 提交式冒烟脚本 `scripts/m0_smoke.py`：隔离空库（先备份后还原）+ 真实 GUI + 真实 ACP + 重启恢复，自动生成 CLI 转发启动器并在 finally 还原原 DB；分发成功后前端补 `refresh()` 让看板立即随执行推进 | D9 验收要求端到端真实客户端走通且脚本 exit 0；隔离运行保证可重跑且不污染真实数据 |
| M0-D10-ACCEPT | D0（可逆验收载体，用户已授权自动认领） | 新增提交式验收 Demo 脚本 `scripts/m0_acceptance.py`：隔离空库 + 真实 GUI + 真实 ACP + 全程 `screencapture -v` 录屏，一次串联 7 项能力并逐项出截图/DB 读回；同时修复 `keyctl` 合成键盘在中文输入法下失效（`.hidSystemState` source + `activate` + 整串 UTF-16） | D10 验收要求 7 项能力逐条打勾 + Demo 录屏；脚本可重跑且不污染真实数据，仅 scripts 层修复不改产品代码 |
| M0-D10-FREEZE | D1（可逆排期/冻结记录） | 冻结 MVP 基线 `65296be2`（schema 1.4.0 / 契约 1.7.0 / 命令表面 17）；M1 排期按 `docs/12` §5.1 冻结为 4 个每日切片（M1-D1~D4，2026-12-30~2027-01-05）+ `M1-BACKLOG`；M0 已知问题 6 项登记为 M1 待办；M1 继续轻量 3 步流程，不恢复重流程 | PLAN-001 §4（M0 退出条件）、§5（M1 窗口）；PLAN-002 §5；D10 要求"冻结 MVP 并给出 M1 排期" |

## 6. 已知问题 / 下一日待办

- 已知问题：无阻断项；以下 6 项登记为 M1 待办（同步 `docs/12` §5.1 与看板 `rLGj90`）：
  1. macOS 安装包与安装体验：`tauri.conf.json` 的 `bundle.targets` 仍为 `msi`；M0 以 release 二进制验证启动/版本/正常退出，未产出 `.app/.dmg` 双击安装包。
  2. 首次启动自动扫描：扫描目前由 Diagnostics 的 `Scan clients` 手动触发；`~/.local/bin` 在 WorkBuddy 沙箱 PATH 中会被截断，需 Extra scan root 才稳定发现 codebuddy（产品已声明能力）。
  3. ACP 分发同步阻塞 daemon IPC：`session/prompt` 在单线程命令处理内同步执行，长任务期间其他 IPC 排队；已用子进程 kill 防 watchdog 卡死，但尚未解耦。
  4. 固定 M0 骨架：`workItem.create` 写入固定 project/workflow/team 占位实体，暂无这些实体的编辑 UI。
  5. 日志可观测有限：仅原始事件/调用日志表，无耗时、错误聚合、筛选与实时流。
  6. 仓库基线债务：`tests/test_build_env.py` 沙箱 subprocess 超时（环境非产品，`build_env.sh --check` 直验通过）；`docs/tasks/tasks.yaml` 投影文件在 `SHA256SUMS.txt` 中基线失配。
- D4 结论：三张最小表在 schema 1.4.0 基线已存在，复用而非新建；首轮重启闭环由真实文件 DB 测试证明（§4c）。D4 完成。
- D5 结论：需求工作台只读 `work_items` 表，表单创建经真实 IPC 落库，列表可见且重启仍在（§4d）。D5 完成。
- D6 结论：真实分发一次已通过 headless 真实 ACP 链路完成——本机 CLI 实为 CodeBuddy CN v5.0.0 的 `buddycn`（非 PATH 别名 `codebuddy`），`buddycn --acp` initialize 握手 + session/new + session/prompt 三步实测 PASS，真实 prompt 送达并回收响应，会话记录与调用日志落 `evidence/client_harness/M0-D6/`。实现代码落库可查（workflow_runs/execution_log + 三事件）。GUI 点击路径未覆盖（PIN 登录授权受阻），用户已接受 headless 为本轮验收口径（§4e）。D6 完成。
- codebuddy ACP 握手实测已完成：并入 D6 证据（本机 CLI 实为 buddycn 5.0.0，路径在 D 盘 CodeBuddy CN 安装目录）。
- D7 结论（2026-12-17）：UI 输出回收展示 + 真机 GUI 闭环均完成（§4f）。认证根因是两类 CLI 混淆（用户已登录的是 CodeBuddy CN 5.0.0，非未登录的 codebuddy 2.189.0）；用 gitignored 转发启动器把产品协议接到真实已登录 CN CLI，真机分发→回收→DB 写回→重启持久化全 PASS，`real_client_operation: PASS`。真机同时暴露 acp.rs 子进程不自退缺陷并修复（§4f.2c）。D7 完成，看板转 `done`。
- D9 结论（2026-12-18）：端到端串通完成（§4h）。提交式冒烟脚本 `scripts/m0_smoke.py` 在隔离空库上经真实 GUI 走通 建需求→真实 ACP 分发→回收输出→看板自动推进→全进程重启恢复，连续两次 exit 0；`real_client_operation: PASS`。过程中发现并修复分发后看板未刷新的 UI 缺陷。D9 完成，看板转 `done`。
- D10 结论（2026-12-18）：M0 验收 Demo 与退出核验完成（§4i）。`scripts/m0_acceptance.py`（提交 `516ca97c`）在冻结候选 `65296be2` 上经真实客户端 GUI 逐项验收 7 项能力 7/7 PASS + 8 张截图 + 全程录屏 `evidence/acceptance/demo/M0-acceptance-demo.mov`；`scripts/m0_smoke.py` 重跑 exit 0；`gate.json` `real_client_operation: PASS`；验收中修复合成键盘在中文输入法下失效的脚本工具链问题（不改产品代码）。M0 退出条件 4 条 PASS，MVP 冻结在基线 `65296be2`；M0 带入的 6 项已知问题登记为 M1 待办，M1 排期冻结见 §7。D10 完成，看板转 `done`。
- D8 结论（2026-12-18）：最简三态看板完成（§4g）。新增 additive 命令 `workItem.setStatus` 与事件 `work_item.status.changed`（契约 1.7.0 不变，表面 16→17）；真实分发自动推进状态（draft→running→accepted，失败回 draft）。真机 GUI 三轮：待开始→进行中→重启仍在→完成→再次重启仍在，DB/事件/截图三重证据，`real_client_operation: PASS`。D8 完成，看板转 `done`。
- 已知限制：M0 的 workItem.create 使用固定 M0 骨架 project/workflow/team 满足 revision 外键，不提供这些实体的编辑 UI（属后续 M1+ 范围，不阻塞 M0 闭环）。
- Slip 记录：无（D2–D7 均为提前完成；D7 计划日 12-24，12-17 本机登录授权后以真机 GUI 闭环提前完成）。
- 看板同步（2026-12-17 补正）：WorkBuddy 项目任务看板是执行状态的外部视图，D4/D5 在仓库完成后未同步，导致看板仍停在「待开始」（滞后于 main）。已补登 D4、D5 为「完成」并附提交/证据评论。
  - D6（看板 `rlxe7w`）：2026-12-17 起跑并经 headless ACP 验收转 `done`、附证据索引评论；提交 `61457174` 已推送 `origin/main`。2026-12-17 晚按用户要求进行遗留收敛：看板先转回 `running`，收敛通过后复位 `done`（见 §4e.6）。
  - D7：用户登录授权后起跑并真机 GUI 闭环验证，推送后转 `done`、附 commit 与证据评论（§4f.2b）。
  - D8（看板 `rR5Z3X`）：2026-12-18 认领置 `running`，提交 `43f7d588` 推送 `origin/main`；真机三列看板切换 + 重启持久化 PASS（§4g.3），推送后转 `done`、附 commit 与证据评论。
  - D9（看板 `rLprYC`）：2026-12-18 认领置 `running`，提交 `49796ac5` 推送 `origin/main`；端到端冒烟脚本两次 exit 0（§4h.1），推送后转 `done`、附 commit 与证据评论。
  - D10（看板 `rhoUi0`）：2026-12-18 认领置 `running`，脚本提交 `516ca97c`、文档提交推送 `origin/main`；验收 Demo 7/7 PASS + 录屏 + 冒烟 exit 0（§4i），推送后转 `done`、附 commit 与证据评论。
  - 固化规则：每个 Dn 在「提交推送 + 本文件登记」的**同一轮**内立即同步看板——开始执行时置 `running`（进行中），验证通过并推送后置 `done`（完成）并附 commit 评论；不得拖到收尾批量补。
  - 看板状态映射：`claim`=待开始、`running`=进行中、`done`=完成。

## 7. M1 排期冻结（2026-12-30 ~ 2027-01-05）

依据 `docs/12` §5.1，在 D10 验收通过、MVP 冻结于 `65296be2` 后冻结 M1 排期。主题：**会话稳定性与多轮执行、错误/超时恢复、日志可观测**。节奏沿用 PLAN-001（每天一个可演示增量，当天真实客户端验收）与 PLAN-002 轻量 3 步（构建 + 真实客户端演示 + 冒烟回归），Slip 顺延并注明原因，不降低验收标准。

| 日 | 日期 | 星期 | 当天增量（可演示） | 当天验收（真实客户端） | 看板任务 |
|---|---|---|---|---|---|
| M1-D1 | 2026-12-30 | 三 | 多轮执行底座：同一需求可连续发起第二次分发，`run_no` 递增、历史 run 与日志保留不覆盖 | 真实客户端连续两轮分发同一需求：会话记录 ≥2 行、各轮输出可回看、重启后仍在 | `rFPj2Q` |
| M1-D2 | 2026-12-31 | 四 | 错误/超时恢复：ACP 失败/超时写回明确失败终态与可读错误，看板回落「待开始」，可幂等重试 | 真实客户端模拟失败/超时：错误可见、需求回到待开始、再次分发成功 | `rCs3lT` |
| M1-D3 | 2027-01-04 | 一 | 长任务不阻塞：分发执行与 daemon IPC 解耦（异步/后台执行 + 状态查询），长 ACP 期间其他 IPC 与 UI 仍可响应 | 真实客户端发起长分发期间仍可读看板/诊断/日志；分发结束结果落库 | `rMRYbO` |
| M1-D4 | 2027-01-05 | 二 | 日志可观测 + M1 验收 Demo：会话日志展示终态/耗时/错误并可筛选；补 macOS 打包待办核对 | 真实客户端全链路 Demo + 录屏；端到端冒烟回归 exit 0；M1 退出条件核对 | `rnddbY` |

**M1 退出条件**：M1-D1~D4 每日真实客户端演示通过并留截图/录屏；可重跑冒烟脚本 exit 0；无未解释的阻断性缺陷（崩溃/数据丢失/无法启动）；遗留项登记为下一迭代待办。

**M0 带入的 M1 待办**（看板 `rLGj90`，与 §6、`docs/12` §5.1 一致）：

1. macOS 安装包与安装体验：`tauri.conf.json` 的 `bundle.targets` 仍为 `msi`；M0 以 release 二进制验证启动/版本/正常退出，未产出 `.app/.dmg` 双击安装包。
2. 首次启动自动扫描：扫描目前由 Diagnostics 的 `Scan clients` 手动触发；`~/.local/bin` 在 WorkBuddy 沙箱 PATH 中会被截断，需 Extra scan root 才稳定发现 codebuddy（产品已声明能力）。
3. ACP 分发同步阻塞 daemon IPC：`session/prompt` 在单线程命令处理内同步执行，长任务期间其他 IPC 排队；已用子进程 kill 防 watchdog 卡死，但尚未解耦。
4. 固定 M0 骨架：`workItem.create` 写入固定 project/workflow/team 占位实体，暂无这些实体的编辑 UI。
5. 日志可观测有限：仅原始事件/调用日志表，无耗时、错误聚合、筛选与实时流。
6. 仓库基线债务：`tests/test_build_env.py` 沙箱 subprocess 超时（环境非产品，`build_env.sh --check` 直验通过）；`docs/tasks/tasks.yaml` 投影文件在 `SHA256SUMS.txt` 中基线失配。

**执行规则**：沿用 M0 固化规则——每个 Mn 在「提交推送 + 本文件登记」的同一轮内同步看板（开始置 `running`，验证通过并推送后置 `done` 并附 commit/证据评论）；M1 主线看板任务 `rwNETI`，每日切片按上表子任务认领。
