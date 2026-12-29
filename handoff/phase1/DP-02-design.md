# DP-02 · 组织架构与 AI 员工体系技术方案（前置门禁 · 设计稿，待独立 Reviewer 审核）

| 项 | 值 |
|-|-|
| 门禁卡 | `DP-02`「组织架构与 AI 员工体系技术方案（前置门禁）」（todo_id: `rMFQIB`） |
| 覆盖任务 | `I2-T01`、`I2-T02`、`I2-T03`、`I2-T04`、`I2-T05`（对应需求 `I2-R01`–`I2-R05`） |
| 实例与角色 | `DES-DP02-01`（初稿）/ `DES-DP02-02`（按 `REV-DP02-01` REVISE 修订），Designer（技术方案修订）；**不担任本 DP 的 Reviewer**，与实现/真机验证上下文隔离 |
| 被测 HEAD SHA | `fe57c26bc36425558eb29783ad268edbfaa82316`（短 `fe57c26b`），仓库 `/Users/xuesh/www/Maestro`，`git status --short` 为空（实测） |
| 输入依赖 | `I0-T03` 映射表（`/Users/xuesh/WorkBuddy/2026-12-29-20-02-37/output/phase1/I0-T03-cli-six-state-mapping.md`）；`I0-T02` ACP 缺口补测报告（`I0-T02-acp-gap-retest.md` §2，`/Users/xuesh/WorkBuddy/2026-12-29-20-02-37/output/phase1/`）；`I0-T04` 差距清单（`/Users/xuesh/WorkBuddy/2026-12-28-22-45-41/output/phase1/I0-T04-handoff-gap.md`）；线上「01 产品总纲」`R8PDdGdwzoz8YVx7PcYcRPSbnTT`（`revision_id=5`）、「00 现状盘点」`OKENdwrRHopVlkxgX3ocWEJLnNe`（`revision_id=3`）、「03 领域模型与架构」`NdUVd01SdoY7OBxwqF4cnnFBnVg`（`revision_id=3`）、对齐稿 `S2ZDwsma8ig2FGkXn4XcrdGJnpd`（`revision_id=23`）；`.rules/README.md`、`.rules/engineering.md`、`.rules/online-docs.md` |
| 状态与门禁 | **修订稿（待独立 Reviewer `REV-DP02-02` 复审）**；按对齐稿 §8，未经独立 Reviewer `APPROVE` 与主 agent 裁决冻结，覆盖任务不得开工实现。本实例未写业务代码、未改契约/迁移/守卫/CI/规则/看板/线上文档、未提交 git |
| 标注纪律 | 现状一律标 `[已实现]` / `[仅设计]` / `[待定]`；静态清单核对与运行时行为分离，**所有运行时行为均为 `NOT_TESTED`**（静态 PASS 不代表真机 PASS）。本方案中的「新增/增量」均为 `[仅设计]`，不是现状 |

---

## 1. 范围、目标与非目标

### 1.1 范围与目标

| 编号 | 目标（对齐稿 §2.3 / §3.3、DP-02 卡【设计要求】） | 覆盖任务 | 目标来源 |
|-|-|-|-|
| G1 | 角色（岗位）独立创建、编辑、版本发布与成员角色资格子集校验；角色不绑特定员工 | `I2-T01` | 总纲 §3.3 L203、§3.4 L211-221；对齐稿 `I2-R01` |
| G2 | 员工档案六要素（名称、角色、职责、工作说明、专业领域、工具能力）与**不绑 CLI** 规则 | `I2-T02` | 总纲 §3.1 L148, §3.3 L203-209；对齐稿 `I2-R02` |
| G3 | 团队管理与员工多对多关系、主备成员、优先级、团队内角色资格，调整后持久化 | `I2-T03` | 总纲 §3.3 L205-209；对齐稿 `I2-R03` |
| G4 | 组织架构树与员工详情视图（角色、团队、工作记录与任务历史），组织图与真实关联数据一致 | `I2-T04` | 总纲 §4.1 L284, §5.2 L329；对齐稿 `I2-R04` |
| G5 | 本机 CLI 六态发现、执行资源视图与 `cli.healthCheck` 全链路；未知客户端保留发现记录，不靠白名单丢弃；Health 口径与 `I0-T03` 六态映射一致 | `I2-T05` | 总纲 §3.5 L224-232, §5.1 L310-320, §14 L569-612；对齐稿 `I2-R05`；`I0-T03` §3/§5 |

### 1.2 非目标（越界即退回）

| # | 非目标 | 理由与证据 |
|-|-|-|
| N1 | 不新建多租户 `organizations` 表、不实现组织级部门 CRUD | 线上「00」§4 L63「Organization（隐式单组织）、不建多租户」；对齐稿 `I1-R03` |
| N2 | 不实现 `employeeSession.*`、Scheduler/Employee Lease、Assignment 运行时、Collaboration Room、正式 Handoff 八项 | 分属 `I5-R01/R06`、`I4-R04`、`I6-R01/R03`；空转表按 I5→I4→I11 激活，不删表（「00」§4 L65、§3） |
| N3 | 不在员工创建/编辑、团队创建、组织图渲染时选择或绑定 CLI，不创建 Session，不写 Runtime 状态 | 总纲 §3.1 L148, §3.3 L209, §3.5 L226, §3.6 L237-239；ADR-0001/0006（线上「03」§8） |
| N4 | 不移植 `prototype/web` 的 antd 5 / React 18 代码；原型仅作信息架构与交互参照 | 总纲导入说明；`.rules/prototype.md`；「00」§2 L31 |
| N5 | 不修改已应用迁移 `0001`–`0008`（`0007` 冻结、`0008` 一次性补齐）、不删空转表、不关闭或弱化活守卫与 CI 锚定 | `.rules/engineering.md` §1 L11；`.rules/README.md` 指令 4 |
| N6 | 不自行调整冻结契约计数、四版本载体或 `COMMANDS[82]`，不修 CI/规则文件；如确需变更一律走 Plan Change Request | `tests/test_document_contracts.py:167-172`、`tests/test_schema_invariants.py:127-129`、`src-tauri/desktop/src/lib.rs:3932` |
| N7 | 不依赖 `I0-T05` 未测项 PASS（Windows per-user 端到端、新原型 104 断言、`check_toolchain.py`） | `I0-T05` 报告 §1–§4；本方案真机验证路径不调用上述项 |
| N8 | 不对运行时行为下 PASS 结论，不把 Mock Agent / Contract Suite / 静态声明当真实 Host 实测证据 | 总纲 §14.3 L601-612；`I0-T03` §3.3 规则 4 |

### 1.3 依赖与交接边界

| 依赖 | 方向 | 说明 |
|-|-|-|
| `I0-T03` → `I2-T05` | 硬前置 | 四列↔六态映射表与差距清单，本方案 §5.4 直接继承其 P0–P6 与冲突消解规则（`I0-T03` §3.2–3.3） |
| `I2-T01` → `I2-T02` → `I2-T03` → `I2-T04` | 硬前置 | 对齐稿 §3.3；角色版本资格 → 员工全局资格 → 团队内资格子集 → 组织图/详情关联 |
| `I2-T03`、`I2-T05` → 下游 | 交接 | `I3-T04` 员工分配与工作记录、`I4-T04` Assignment 运行时（依赖 `I2-T05`）、`I5-T03` 真实 CLI 会话、`I6-T02` 协作空间成员（依赖 `I2-T03`） |

---

## 2. 现状差距与代码基线（HEAD `fe57c26b` 实测读数）

> 以下全部为**静态源码/契约/迁移核对**，运行时行为统一为 `NOT_TESTED`。

### 2.1 冻结计数与版本载体（实测）

| 载体 | 实测值 | 路径与行号 | 守卫锚定 |
|-|-|-|-|
| 契约命令数 | **156** | `contracts/commands.yaml:1` (`contract_version: 1.12.0`)；`grep -c '^- method:'` = 156 | `tests/test_document_contracts.py:169-170`；`tests/test_schema_invariants.py:128` |
| 契约事件数 | **62** | `contracts/events.yaml:1` (`contract_version: 1.12.0`)；`grep -c '^- event_type:'` = 62 | `tests/test_document_contracts.py:171-172`；`tests/test_schema_invariants.py:129` |
| IPC `$defs` 数 | **262** | `contracts/ipc.schema.json:4` (`title: Maestro IPC Contract 1.12.0`)；实测 262 | `tests/test_document_contracts.py:167-168`；`tests/test_schema_invariants.py:127` |
| 版本四载体一致性 | `1.12.0` × 4 | `contracts/commands.yaml:1`、`contracts/events.yaml:1`、`contracts/ipc.schema.json:4`、`src-tauri/desktop/src/lib.rs:3306` (`assert_eq!(identity.contract_version, "1.12.0")`) | `tests/test_schema_invariants.py:120-125` |
| schema 快照版本 | **1.8.0**；62 表 / 46 索引 / 76 触发器 | `contracts/schema.sql:1605`；`CREATE TABLE` 62、`CREATE.*INDEX` 46、`CREATE TRIGGER` 76 | `migrations/README.md:1-8`；`tests/test_schema_invariants.py` |
| 已注册命令 | **82**（`COMMANDS` / `ALIASES` 各 82） | `src-tauri/desktop/src/lib.rs:3932-4015` | `lib.rs:4315-4320` 精确相等断言（拒绝增删） |
| 迁移链 | `0001`–`0008`（0007 冻结、0008 一次性补齐） | `migrations/0001_initial.sql`…`migrations/0008_v1_7_to_v1_8.sql:1-7,88` | `migrations/README.md:3-7` |
| 前端白名单 | `src/src/shared/api/ipc.ts:20-40` 起；`call()` 去重 80（「00」§2 L28，历史审计值） | `src/src/shared/api/ipc.ts:28-30` 含 `cli.list`/`cli.scan`/`cli.register` | 前端类型与解析器 |

### 2.2 分域实现现状与差距

| 域 | 结论 | 现状读数（路径:行号） | 差距（相对总纲/对齐稿） |
|-|-|-|-|
| 角色定义与版本 | `[已实现]`（补强空间） | 表 `role_definitions` (`contracts/schema.sql:115-121`)、`role_versions` (`123-142`，含 `responsibility`/`skills_json`/`capability_requirements_json`/`acceptance_rules_json`/`status` CHECK `draft,published,retired`)；命令 `role.create/get/list/publish` (`contracts/commands.yaml:413-438`)、`role.updateDraft` (`433-436` [仅设计] 未实现)；运行时 `src-tauri/desktop/src/assets.rs:124,158,816,460-480`；daemon `daemon.rs:2092-2167`；分发 `lib.rs:1087-1197,3947-3950`；ACL `src-tauri/desktop/permissions/system-ipc.toml:87-103` | `role.updateDraft` 与 `role.deprecate` 不在 `COMMANDS` (`lib.rs:3932-4015`)；`role.publish` 内置角色只读守卫 `assets.rs:854-860`；角色可独立维护 `[已实现]`，但编辑/草稿版本管理未闭合 |
| 员工档案与不绑 CLI | `[已实现]`（字段/视图待补强） | 表 `employee_profiles` (`contracts/schema.sql:143-152`，`display_name`/`description`/`skill_tags_json`/`enabled`/`concurrency_limit=1`，**无 CLI/Team/Session 列**)；`employee_role_qualifications` (`153-159`)；命令 `employee.create/get/list/disable` (`commands.yaml:188-213`)、`employee.update` (`208-212` [仅设计] 未实现)；运行时 `src-tauri/desktop/src/employees.rs:23,54,240,305,349,468-497`；IPC `$defs/EmployeeCreate` (`ipc.schema.json:893-916`) 仅 5 个字段且 `additionalProperties: false`；前端 `EmployeeLibraryPage.tsx:17-21,118-130` | 六要素中的「职责/工作说明/专业领域/工具能力」未被 `$defs/Employee` (`ipc.schema.json:2493-2512`) 与 `employee_view` (`employees.rs:468-497`) 返回；`employee.update` 未实现；不绑 CLI 规则 `[已实现]`（schema + IPC 双阻断） |
| 团队与多对多关系 | `[已实现]`（资格写入缺口） | 表 `team_definitions` (`contracts/schema.sql:160-167`)、`team_versions` (`168-177`)、`team_version_members` (`178-186`，`priority`/`is_backup`/`enabled`、`UNIQUE(team_version_id,employee_id)` 支持多对多)、`team_member_role_qualifications` (`187-191`)；活守卫 `trg_team_member_role_subset_insert/update` (`schema.sql:1185-1198`) 强制团队内角色资格 ⊆ 员工全局资格；命令 `team.create/get/list/publish/removeMember` (`commands.yaml:508-545`)、`team.updateDraft`/`team.deprecate` (`513-516,545-549` [仅设计] 未实现)；运行时 `assets.rs:158,241,816,1905,2411-2467`；前端 `TeamLibraryPage.tsx:189,265-291`、`team-library-panels.tsx:331-347` | `assets.rs:196-198` 中 `members[]` 仅允许 `employee_id/priority/is_backup`，**无团队内角色资格字段**；生产 `team.create` 路径 (`assets.rs:510-540`) 不写 `team_member_role_qualifications`（仅 `builtin_jobs.rs:247` 内置岗位采用时写入）；`team.updateDraft`/`deprecate` 未实现 |
| 组织图与员工详情 | `[仅设计]` | 生产无组织树视图；三张库页 `RoleLibraryPage.tsx`、`EmployeeLibraryPage.tsx`、`TeamLibraryPage.tsx` 各自独立；原型 `prototype/web/src/pages/Org.jsx:8-120` 为纯前端 mock（`EMPLOYEES/ORG_TEAMS` 静态数据），仅交互参照 | 缺按真实关系聚合的组织架构树与员工详情（角色、所属团队、工作记录、任务历史）；不得把原型 mock 当现状（`I0-T03` §6.2 同口径） |
| CLI 目录与四列 | `[已实现]`（六态 `[仅设计]`） | `cli_installations` (`contracts/schema.sql:21-48`)：`discovery_state` CHECK `discovered,missing,unsupported,duplicate` (L34)、`health_state` `unknown,healthy,degraded,unhealthy` (L35)、`auth_state` 6 值 (L36)、`adapter_state` 3 值 (L37)、`last_error_code` (`migrations/0008_v1_7_to_v1_8.sql:21-22`)；扫描 `discovery.rs:776-820` 硬编码 `discovered`、插入 `auth_state='unknown'` 且 `ON CONFLICT` 不更新、`normalized_version=NULL`、`capability_snapshot_json='{}'`；手动注册 `f3_capabilities.rs:485-515` 硬编码 `healthy/valid/available` 与 `{"acp":true}` | 见 §2.3 差距表，完整继承 `I0-T03` §4.1–§4.3 |
| `cli.healthCheck` | `[仅设计]`（契约已声明、IPC 白名单脚手架已实现、全链路未实现） | `contracts/commands.yaml:113-117` (`mutating: true`, `idempotency_required: true`, `CliHealthRequest`→`CliInstallation`)；`contracts/ipc.schema.json:629-640`；**已有脚手架 `[已实现]`**：`src-tauri/crates/maestro-ipc/src/lib.rs:41` 枚举 `IpcMethod::CliHealthCheck`（与 `SystemGetVersion` 两项 allow-list）、`:77` `IpcMethod::parse("cli.healthCheck") => Ok(IpcMethod::CliHealthCheck)`、`:85` `IpcMethod::as_str` 返回 `"cli.healthCheck"`（fail-closed 脚手架，**非全链路实现**）；**无** `#[command(rename="cli.healthCheck")]`、`lib.rs:3932-4015` 仅 3 条 `cli.*`、`daemon.rs:1748,1838,3457` 仅 3 分支、`src-tauri/desktop/permissions/system-ipc.toml:58,63,403`、`src-tauri/desktop/capabilities/system-ipc.json:17-18,86`、`src-tauri/desktop/build.rs:213-214,282`、`src/src/shared/api/ipc.ts:28-30` 均无 | 需补 7 处链路 + 幂等 + 事件，并接入既有 `IpcMethod::CliHealthCheck` 脚手架；触及冻结计数（见 §10 PCR-2） |

### 2.3 CLI 六态差距清单（继承 `I0-T03` 静态核对，运行时全部 `NOT_TESTED`）

| 级别 | 差距 | `I0-T03` 编号与代码定位 |
|-|-|-|
| **P0** | 六态无显式状态字段与单调判定状态机；S3–S5 所需连接/能力/实测证据字段全缺 | C6/C7/C8/C17（`contracts/schema.sql:21-48`；`src-tauri/crates/maestro-daemon/src/discovery/runner.rs:292-340`；`discovery.rs:789`） |
| **P0** | `cli.healthCheck` 契约有、实现全链路无（仅 `maestro-ipc` 白名单脚手架 `[已实现]`） | C15、`I0-T03` §5（`commands.yaml:113-117`、`lib.rs:3932-4015`、`daemon.rs`、`src-tauri/desktop/permissions/system-ipc.toml`、`src-tauri/desktop/build.rs`、`ipc.ts`；脚手架 `src-tauri/crates/maestro-ipc/src/lib.rs:41,77,85`） |
| **P0** | `adapter_state` 扫描恒 `unsupported`、`auth_state` 恒 `unknown`、能力快照恒 `{}` | C10/C11/C12（`catalog.rs:40-174,282-287`；`classify.rs:190-191`；`discovery.rs:789-815`） |
| **P1** | `discovery_state` 未进 `$defs/CliInstallation` 与 `cli.list`；版本字段缺失 | C4/C5（`ipc.schema.json:197-263`、`discovery.rs:318-350`、`StartupCliPage.tsx:70`） |
| **P1** | 可执行判定三方口径不一致，缺认证与策略门 | C9（`v2_launch.rs:750`、`StartupCliPage.tsx:79`、`state-machine.ts:146`） |
| **P1** | `cli.register` 无探测即写 `healthy/valid/available` 与 `{"acp":true}` | C10 冲突消解规则 4（`f3_capabilities.rs:491-512`） |
| **P2** | `cli.installation.changed` 无 emit；4 条 `cli.*` 命令未实现；负态枚举无写入路径；`agent_client_apps` 与 `cli_installations` 枚举不一致 | C13/C14/C15、`events.yaml:49-51`、`ipc.schema.json:2927-2953`、`schema.sql:73-74` |

### 2.4 `I0-T05` / `I0-T02` 已知阻塞与风险（本方案不得假设 PASS，不得据此解阻）

| 项 | 状态 | 读数与定位 |
|-|-|-|
| `scripts/check_toolchain.py` | **FAIL**（CI toolchain 红） | `scripts/check_toolchain.py:74` `declared = manifest["workspace_members"]` 抛 `KeyError: 'workspace_members'`，`ops/ledger/toolchain-versions.json` 无该键；5 项 pin 本身已对齐（node `v22.23.4`），但守卫在版本比对前退出 |
| Windows per-user 端到端 | **UNSUPPORTED** | 无 Windows 实机 / PowerShell / MSI；仅 `tests/test_installer_smoke.py` 离线结构守卫 PASS，不构成实机证据 |
| 新原型 104 条断言 | **BLOCKED**（`NOT_TESTED`） | 仅 `prototype/web/README.md:115` 文案声称，无脚本、无 Playwright 依赖与浏览器 |
| ACP Session Resume | **UNSUPPORTED**（非 PASS） | `I0-T02-acp-gap-retest.md` §2：真机 AX 树无 Resume/恢复/`session/load` 入口；`src-tauri/desktop/src/acp.rs:424-514` 仅 `initialize → session/new → session/prompt`，无 `session/load`；证据 `evidence/I0-T02/probe/ax-dump-workitems.txt` 等 |
| ACP Permission | **UNSUPPORTED**（非 PASS） | `I0-T02-acp-gap-retest.md` §2：AX 全量检索 `Permission / 允许 / 拒绝 / request_permission` 无命中，`acp.rs` 未处理 `session/request_permission`；macOS TCC「WorkBuddy 想访问其他 App 的数据」为 OS 自动化授权弹窗，**不得混同计入 ACP Permission** |
| ACP Cancel | **UNSUPPORTED**（非 PASS） | `I0-T02-acp-gap-retest.md` §2：无运行中会话取消按钮与 `session/cancel`；`src/src/features/launch/LaunchWorkspacePage.tsx:656` 的「撤回」为 `workflowRun.cancel`（`src-tauri/desktop/src/v2_launch.rs:1742-1995` 10s 开工窗口撤回），**不能顶替 ACP 会话取消** |
| ACP 错误恢复 | **BLOCKED**（`NOT_TESTED`，非 PASS） | `I0-T02-acp-gap-retest.md` §2：本机 `~/Library/Application Support/local.maestro.desktop/maestro.db` 有 12 条 `created` 状态 `workflow_runs`，`WorkItemsPage.tsx:656` `disabled={dispatchBusy \|\| activeRunId !== null}` 使「发起分发」恒灰；`axctl press` 返回 0 但 daemon 日志无 `execution.dispatchPrompt`，无法触发 `acp.prompt.failed` → 失败告警 → 重新分发恢复链路 |
| ACP `OS×Host×版本` 矩阵 | **NOT_TESTED** | `I0-T02-acp-gap-retest.md` §2：协议级 Resume 与 OS×Host 矩阵均 `NOT_TESTED`；与 §5.3 S5 证据口径一致，无真实实测证据不得写 PASS |

> `I0-T02-acp-gap-retest.md` §2 四项（三项 `UNSUPPORTED` + 错误恢复 `BLOCKED`）均**无真机 PASS、无 FAIL 定论**；本 DP-02 不得将其写成 PASS，也不得据此解阻 DP-02 门禁或 `I2-T05` 六态升级，仅作为风险输入登记。

---

## 3. 架构与数据/契约增量（全部 `[仅设计]`）

### 3.1 领域边界裁决（核心）

| 对象 | 职责与所有权 | 明确禁止（对应总纲） | 现状证据 |
|-|-|-|-|
| Role Definition / Version | 独立岗位资产；职责、技能、必需能力、输入输出、验收规则；版本化发布 | 不代表具体员工；不绑 CLI/Team/Session | `schema.sql:115-142`；`assets.rs:460-480` |
| Employee Profile | 长期数字员工身份；六要素 + 全局能力资格 + 并发策略 | **不绑 CLI Installation ID、Team ID、Employee Session ID、Host Session ID**；不保存 CLI 路径/版本 | `schema.sql:143-159`；`employees.rs:54-145`；总纲 §3.1 L148、§3.3 L209 |
| Team Definition / Version / Member | 团队构成、成员优先级、主备关系、团队内角色资格；成员关系是关系对象，随 Team Version | 不创建独立 Employee 身份；不绑固定 Workflow/CLI；团队内资格不得超出员工全局资格（除非有显式授权记录） | `schema.sql:160-191,1185-1198`；`assets.rs:2411-2467` |
| CLI Installation | 本机执行资源目录；六态发现、健康/认证/适配器/能力/实测证据 | 不创建 Employee/Team/Workflow/Work Item/Session；未知客户端保留发现记录 | `schema.sql:21-48`；总纲 §3.5 L226-230 |
| Task Assignment / Session | 运行时按 Node Task Ready 选择员工与 CLI；Prepared 可调、Locked 快照不可覆盖 | 不回写 Employee Profile；本 DP 不激活 | `schema.sql:452-517`；总纲 §3.5 L231-232、§3.6 L237-248 |

**裁决 1（角色与员工独立维护）**：`role.create`/`role.publish`/`role.updateDraft` 属于角色资产域，`employee.create`/`employee.update`/`employee.disable` 属于员工域，二者仅通过 `employee_role_qualifications` 关联；角色发布或编辑不得隐式改写员工档案，员工编辑不得隐式发布新角色版本。

**裁决 2（员工六要素与不绑 CLI）**：

| 六要素 | 现阶段承载 | 方案增量（[仅设计]） |
|-|-|-|
| 名称 | `employee_profiles.display_name` (`schema.sql:144`)、`$defs/EmployeeCreate.display_name` (`ipc.schema.json:896`) | 保留 |
| 角色 | `employee_role_qualifications` (`schema.sql:153-159`)、`$defs/EmployeeCreate.role_ids` (`ipc.schema.json:904`) | 保留；校验 role_id 存在（`employees.rs:96-118`）且需为已发布角色版本的父定义（补强） |
| 职责 | 复用 `employee_profiles.description` 或独立 `responsibility_json` | **待定**（见 PCR-5）：优先复用既有 `description` 以避免新列；若需独立职责字段则新迁移 additive 增列 |
| 工作说明 | `employee_profiles.description` (`schema.sql:145`) | 保留并在 `$defs/Employee` 与 `employee_view` 中暴露 |
| 专业领域 | `employee_profiles.skill_tags_json` (`schema.sql:146`) | 保留并在 `$defs/Employee` 与 `employee_view` 中暴露 |
| 工具能力 | **无对应列** | 新迁移 additive 增 `tool_capabilities_json TEXT NOT NULL DEFAULT '[]'`（或复用 `skill_tags_json` 扩展；见 PCR-5） |

- 不绑 CLI 由三层共同保证：① `employee_profiles` 无 CLI 列（`schema.sql:143-152`）；② `$defs/EmployeeCreate`、`$defs/EmployeeUpdate` (`ipc.schema.json:893-945`) `additionalProperties: false` 且无 CLI 字段；③ `EmployeeRuntime::create` 白名单 `ALLOWED` 仅 5 键 (`employees.rs:55-61`)。前端表单 `EmployeeLibraryPage.tsx:17-21` 亦无 CLI 选择项。**`[已实现]`**，需补活守卫/契约测试回归以防后续回退。

**裁决 3（多对多与主备）**：`team_version_members` 的 `UNIQUE(team_version_id, employee_id)` (`schema.sql:185`) 已允许一员工加入多团队、一团队含多员工；`is_backup` / `priority` (`schema.sql:182-183`) 已为主备与优先级建模。缺口是 `team.create` 未接受团队内角色资格（`assets.rs:196-198`），方案为 additive 扩展 `$defs/TeamCreate.members[]` 增加 `role_version_id` 并在 `assets.rs::persist_create` 同步写入 `team_member_role_qualifications`，继续受 `trg_team_member_role_subset_insert/update` (`schema.sql:1185-1198`) 校验；**超出员工全局资格的授权**须有显式授权记录（总纲 §3.3 L208），MVP 维持 fail-closed（拒绝）以避免弱化活守卫。

### 3.2 数据增量（additive-only 新迁移 `0009_v1_8_to_v1_9.sql`，`[仅设计]`；**须项目负责人裁决（PCR-3），获批前不得执行**）

| 表 | 增量列/对象 | 默认与约束 | 用途与映射 |
|-|-|-|-|
| `cli_installations` | `six_state TEXT NOT NULL DEFAULT 'S1'` + CHECK `S1..S6` 代码态 | 仅由单调判定函数写入，不从 `cli.register` 直写 | 六态显式化（`I0-T03` §3.2 P1–P6） |
| `cli_installations` | `connected_at TEXT`、`capability_state TEXT NOT NULL DEFAULT 'not_detected'`、`capability_sources_json TEXT NOT NULL DEFAULT '{}'`、`evidence_ref_json TEXT NOT NULL DEFAULT '[]'`、`policy_allowed INTEGER NOT NULL DEFAULT 0`、`last_probe_kind TEXT` | 全部 additive 默认值；不回填虚假证据 | S3 连接证据、S4 协议/SDK/Host 分列声明、S5 `Host×OS×版本` 实测证据引用、S6 策略许可（总纲 §14.2 L599、§14.3 L612） |
| `employee_profiles` | 可选 `tool_capabilities_json TEXT NOT NULL DEFAULT '[]'`（PCR-5 裁决） | additive | 员工六要素「工具能力」；与 CLI 目录无外键 |
| `team_member_role_qualifications` | 不新增列；补生产写入路径与 `grant_reason`/授权机制（若需超出子集，须新授权表 + 活守卫，PCR 裁决） | 保留 `schema.sql:1185-1198` 活守卫 | 团队内角色资格持久化 |
| 空转表 | **零删除、零改造** | — | 遵循 `.rules/engineering.md` §1 L11 与「00」§4 L65 |

> 迁移边界：`0001`–`0008` 一字不改；`0009` 仅 `ALTER TABLE ... ADD COLUMN`、`CREATE TABLE/INDEX/TRIGGER` 与 `schema_meta` 版本推进；升级前 SQLite Backup API 备份，升级后 `PRAGMA foreign_key_check` + schema 版本 + Smoke（参照 `migrations/README.md:3-7`）。**`0009` 迁移与 `contracts/schema.sql` 快照推进须项目负责人裁决（PCR-3），获批前不得执行。**

### 3.3 契约三处同步清单（[仅设计]）

| 载体 | 现状 | 增量内容 | 版本/计数影响 |
|-|-|-|-|
| `contracts/commands.yaml` | 156 方法、`1.12.0` | 不新增命令为前提：启用既有 `role.updateDraft`、`employee.update`、`team.updateDraft`、`team.deprecate`、`cli.healthCheck`、`cli.addPath`/`cli.enable`/`cli.get`（按任务优先级）；如需 `organization.tree`/`employee.detail` 新命令则新增条目。**须项目负责人裁决（PCR-1/PCR-5），获批前不得执行** | 仅启用既有声明 → 156 不变；新增命令 → 计数变更，**需 PCR-1/PCR-5** |
| `contracts/ipc.schema.json` | 262 `$defs`、title `1.12.0` | `$defs/CliInstallation` (`197-263`)：增 `discovery_state`、`version_raw`/`normalized_version`、`six_state`、`connected_at`、`capability_state`、`capability_sources`、`evidence_ref`、`policy_allowed`、`last_checked_at`、`last_error_code`、`last_error`（同步 `cli.list` 的 SELECT 与前端类型）；`$defs/CliListRequest` (`586-595`) 增 `discovery_state`/`six_state`/`auth_state`/`adapter_state` 过滤；`$defs/Employee` (`2493-2512`) 增 `description`/`skill_tags`/`tool_capabilities`；`$defs/TeamCreate` (`947-972`)`members[]` 增 `role_version_id`；`$defs/EventPayload_cli_installation_changed` (`2927-2953`) 增 `six_state` 与证据摘要。**须项目负责人裁决（PCR-1/PCR-5），获批前不得执行** | 在既有 `$defs` 内 additive 扩展 → 262 不变（但 `$defs` 内容变，`additionalProperties: false` 必须三处同步）；新增 `$defs` → **需 PCR-1** |
| `contracts/events.yaml` | 62 事件、`1.12.0` | 复用已有 `asset.version.published`、`cli.installation.changed` (`49-51`)、`cli.scan.*` (`52-59`)、`employee.lease.changed` (`79`)；`employee.*`/`team.*` 无独立事件声明，若需新增事件 → 62 计数变更。**须项目负责人裁决（PCR-1），获批前不得执行** | 优先 62 不变 |
| 四版本载体 | `commands.yaml:1` / `events.yaml:1` / `ipc.schema.json:4` / `lib.rs:3306` 均 `1.12.0`；`schema.sql:1605` = `1.8.0` | 若仅启用既有命令 + 扩展既有 `$defs` + `0009` 迁移：四载体可保持 `1.12.0`，schema 推进 `1.9.0`（是否升契约版本由主 agent 裁决，PCR-1）；若新增命令/事件/`$defs`：四载体同步升 `1.13.0` 并更新守卫计数。**四版本载体与 schema 版本变更须项目负责人裁决（PCR-1/PCR-3），获批前不得执行** | 必须一致，禁止单载体漂移 |

### 3.4 mutating 幂等键清单（`.rules/engineering.md` §2.2）

| 命令 | 声明 | 请求 `$defs` 强制 `idempotency_key` | 现状 |
|-|-|-|-|
| `role.create` / `role.publish` / `role.updateDraft` | `commands.yaml:413-416,428-436` | `RoleCreate` (`812-849`)、`PublishAsset` (`873-891`)、`RoleUpdate` (`850-872`) | `[已实现]` create/publish；updateDraft `[仅设计]` |
| `employee.create` / `employee.update` / `employee.disable` | `commands.yaml:188-191,208-212,198-201` | `EmployeeCreate` (`893-916`)、`EmployeeUpdate` (`918-946`)、`IdempotentIdRequest` | `[已实现]` create/disable；update `[仅设计]` |
| `team.create` / `team.publish` / `team.updateDraft` / `team.deprecate` / `team.removeMember` | `commands.yaml:508-549` | `TeamCreate` (`947-972`)、`PublishAsset`、`TeamUpdate` (`973-992`)、`DeprecateAsset`、`TeamRemoveMember` (`6941-6960`) | `[已实现]` create/publish/removeMember；其余 `[仅设计]` |
| `cli.scan` / `cli.register` / `cli.healthCheck` / `cli.addPath` / `cli.enable` | `commands.yaml:98-127,811-815` | `CliScanRequest`、`CliHealthRequest` (`629-640`)、`CliAddPathRequest`、`CliEnableRequest` | `[已实现]` scan/register；healthCheck 等 `[仅设计]` |

所有新增/启用的 mutating 命令沿用 `begin_persistent` / `scoped_idempotency_key` / `request_hash` 机制（`assets.rs:879-910`、`employees.rs:116-137`），拒绝同键异参，拒绝时不占用幂等键（`assets.rs:854-860`）。

### 3.5 `cli.healthCheck` 全链路增量（[仅设计]，I2-T05 核心；`COMMANDS`/`ALIASES` `82`→`83` 与 ACL/构建锚定增量**须项目负责人裁决（PCR-2），获批前不得执行**）

| 层 | 现状 | 增量 | 证据 |
|-|-|-|-|
| 契约 | 已声明 | 不动命令定义；按 §3.3 扩展 `CliInstallation` | `commands.yaml:113-117`、`ipc.schema.json:629-640` |
| IPC 白名单脚手架 | `[已实现]` 仅枚举/解析 | 沿用既有 `IpcMethod::CliHealthCheck`（`parse`/`as_str`），由 daemon 分发接入；**不得把该脚手架当全链路实现或真机 PASS** | `src-tauri/crates/maestro-ipc/src/lib.rs:41,77,85` |
| Tauri 命令层 | 无 | 新增 `#[command(rename = "cli.healthCheck", rename_all = "snake_case")] async fn cli_health_check(...)`，代理 `run_discovery_command`；`COMMANDS[82]`→`83`、`ALIASES[82]`→`83`（**须项目负责人裁决（PCR-2），获批前不得执行**） | `lib.rs:919-955,3932-4012` |
| Daemon 分发 | 无 | 增 `"cli.healthCheck"` 分支，调用 `CliRuntime::health_check`（按 `installation_id` 单条探测 + 幂等 + 同事务事件） | `daemon.rs:1748,1838,3457` |
| ACL / 构建锚定 | 无 | `src-tauri/desktop/permissions/system-ipc.toml` 增加 mutating 权限条目；`src-tauri/desktop/capabilities/system-ipc.json` 增 `allow-cli-health-check`；`src-tauri/desktop/build.rs` 锚定同步（**须项目负责人裁决（PCR-2），获批前不得执行**） | `src-tauri/desktop/permissions/system-ipc.toml:58,63,403`；`src-tauri/desktop/capabilities/system-ipc.json:17-18,86`；`src-tauri/desktop/build.rs:213-214,282` |
| 前端白名单与封装 | 无 | `src/src/shared/api/ipc.ts:28-30` 增 `"cli.healthCheck"`，补 `healthCheck` 封装与 `CliInstallation` 类型扩展；Runtime 页提供「单条健康检查」入口 | `ipc.ts:28-30,2298-2310,3687-3715` |
| 事件 | `cli.installation.changed` 无 emit | 在 `health_check` / `upsert_cli` / `register_cli` 同事务写 `events`/`outbox` 并 emit `cli.installation.changed`（带 `six_state`） | `events.yaml:49-51`、`ipc.schema.json:2927-2953`、`discovery.rs:47-49` |

---

## 4. 迁移与空转表纪律

| 纪律 | 本方案执行口径 |
|-|-|
| 已应用迁移不可变 | `0001`–`0008` 零改动；`0007` 冻结、`0008` 为 2026-12-28 裁决 A 一次性补齐（`migrations/0008_v1_7_to_v1_8.sql:1-7`） |
| 新能力新开迁移 | `0009_v1_8_to_v1_9.sql`，仅 additive DDL；`contracts/schema.sql` 快照同步；`migrations/README.md` 追加说明（按 `.rules/engineering.md` §2.4） |
| 空转表不删 | `employee_leases`、`employee_sessions`、`host_session_bindings`、`task_assignments`、`approvals`、`notifications`、`knowledge_entries/versions`、`context_packs/items`、`node_executor_mappings`、`session_turns`、`peer_sessions` 全部保留（线上「03」§9 L121）；本 DP 不激活 |
| 活守卫不弱化 | 保留 `trg_team_member_role_subset_insert/update` (`schema.sql:1185-1198`)、`trg_handoff_scope_*` (`1151-1164`)、`SystemStatus` 字段集守卫 (`test_schema_invariants.py:132-145`)、`lib.rs:4315-4345` 精确命令面断言；变更须走 PCR |
| 事件可靠性 | 领域写与 `events`/`outbox` 同库事务；`dispatch_unknown` 显式建态，不承诺外部 exactly-once（ADR-0004/0010/0015，线上「03」§3 L64） |

---

## 5. 状态机与时序

### 5.1 Role / Employee / Team 状态机

| 实体 | 状态与迁移 | 约束与证据 |
|-|-|-|
| `role_definitions` | `draft → published → deprecated/archived` | `schema.sql:117`；`role.publish` 仅接受归属该 asset 且 `status='draft'` 的版本，内置角色只读（`assets.rs:854-860,912-942`）；`asset.version.published` 事件 `PUBLISH_EVENT` (`assets.rs:31`) |
| `role_versions` | `draft → published → retired` | `schema.sql:134`；草稿与已发布版本隔离，`role.updateDraft` 创建下一 `version_no` |
| `employee_profiles` | `active (enabled=1) ↔ disabled (enabled=0)`；`Employee.status` 视图 `active/disabled/archived` | `schema.sql:147-151`；`ipc.schema.json:2493-2512`；`employees.rs:437`；不绑 CLI/Team/Session |
| `team_definitions` / `team_versions` | 与 Role 同构：`draft → published → deprecated/archived` / `draft → published → retired` | `schema.sql:163,171`；`team.removeMember` 仅 draft 版本（`assets.rs:1905`、`TeamRemoveMember` 描述 `ipc.schema.json:6941-6950`） |
| `team_member_role_qualifications` | 插入/更新时一票否决不满足子集 | `trg_team_member_role_subset_insert/update` (`schema.sql:1185-1198`)；先校验员工全局资格 `employee_role_qualifications`，再写团队内资格 |

### 5.2 组织图与员工详情视图时序（[仅设计]）

1. UI 读取 `team.list` → `team.get`（`team.get` 已附加真实 `members` 数组，`assets.rs:2411-2467`、`commands.yaml:512-521`）+ `employee.list` + `role.list`；按 `team_version_members` 与 `employee_role_qualifications` 在前端组合组织架构树（根为隐式单组织，不建多租户表）。
2. 员工详情点击 → `employee.get`（`employees.rs:305-348`）+ `role.get` + 按 `employee_id` 关联 `team_version_members` → 所属团队/团队内角色；工作记录与任务历史按 `I3-T04` 落地后接入 `development_tasks`/`task_assignments`/`attempts`（本 DP 仅预留数据契约，不伪造历史）。
3. 组织树与详情均为只读投影，遵循总纲 §4.1 L284「同一业务对象只维护一份事实数据」，不写缓存表、不复制业务状态。

### 5.3 CLI 六态判定（直接继承 `I0-T03` §3.1–3.3，Health 口径一致）

| 六态 | 判定依据（与 `I0-T03` §3.1 一致） | 当前四列支撑 | 本方案增量字段（[仅设计]） |
|-|-|-|-|
| S1 `Discovered` | `cli_installations` 存在 `discovery_state='discovered'`；未知/未分类保留在 `cli_scan_candidates`/`agent_client_apps` 显示「未知/待适配」 | 主判 `discovery_state` | `discovery_state` 进 IPC 与 `cli.list` |
| S2 `Identified` | `discovery_state='discovered'` 且 `cli_kind != 'unclassified'` 且 `version_raw`/`normalized_version` 非空 | 部分支持（版本未落/未暴露） | `normalized_version` 落库并进 IPC |
| S3 `Connected` | S2 成立 + Adapter `initialize`/连接握手成功记录 | **无对应列** | `connected_at`、`health_state` 辅助 |
| S4 `Capability Detected` | S3 成立 + 协商得到的 `capability_snapshot_json` 非空，协议/SDK/Host 三项分列 | **无对应列** | `capability_state`、`capability_sources_json` |
| S5 `Verified` | S4 成立 + 指定 `Host×OS×版本` 真实实测证据引用（非 Mock） | **无对应列** | `evidence_ref_json`；无证据保持 `NOT_TESTED` |
| S6 `Executable` | P0 全通过 + `discovery='discovered' AND health='healthy' AND adapter='available' AND auth IN ('valid','not_applicable') AND enabled=1` + S5 证据 + 策略允许 | 冲突门不齐 | `policy_allowed` + 统一可执行判定函数 |

**判定优先级（单调、fail-closed，取从 S1 起连续满足的最高态，禁止跳级）**：

| 优先级 | 规则 | 结果 |
|-|-|-|
| P0 一票否决 | 任一：`discovery_state IN ('missing','duplicate','unsupported')`；`enabled=0`；`health_state='unhealthy'`；`adapter_state='error'`；`auth_state IN ('expired','failed')` | 不得进入 S3–S6；**保留发现行**并写 `last_error`/`last_error_code`，不删行 |
| P1 → S6 | P0 通过 + 四列全正 + `enabled=1` + S5 证据 + 策略允许 | `Executable` |
| P2 → S5 | P0 通过 + S4 + 真实 `Host×OS×版本` 证据 | `Verified` |
| P3 → S4 | P0 通过 + S3 + 协商能力快照非空 | `Capability Detected` |
| P4 → S3 | P0 通过 + S2 + Adapter `initialize`/握手成功 | `Connected` |
| P5 → S2 | `discovered` + `cli_kind!='unclassified'` + 版本非空 | `Identified` |
| P6 → S1 | 目录有行且 `discovered`；未知客户端保留「未知/待适配」记录 | `Discovered` |

**六条硬约束（逐条继承 `I0-T03` §3.3）**：① 单调递进、就低裁决；② 负态优先于正态、不删发现行；③ 四列正交不得互代（`health_state` 仅 `--version` 退出码 0，不等于协议连接/认证/能力/实测/策略）；④ `cli.register` 静态声明不得直接升级 S3–S6；⑤ 未知客户端保留发现记录，不靠白名单丢弃；⑥ 员工与 CLI 解耦，CLI 只在 Node Task Ready → Task Assignment 时选择。

**统一可执行判定**：`v2_launch.rs:750`、`StartupCliPage.tsx:79`、`state-machine.ts:146` 三方口径收敛为同一 `six_state === 'S6'` 判定；S3–S5 无真实证据时一律 `NOT_TESTED`/停在前一层，不写 PASS。

### 5.4 关键时序（[仅设计]）

| 流程 | 步骤与事务边界 |
|-|-|
| `cli.scan` → 六态 | `scan start` → 通用发现器（PATH/命令路径/应用注册/手动路径/协议探测，非固定白名单）→ 分类（未知写 `cli_scan_candidates`/`agent_client_apps`，保留「未知/待适配」）→ `--version` 与增量探针 → `upsert_cli` 写四列 + 六态单调计算 → 同事务写 `events`/`outbox` 并 emit `cli.scan.completed` 与 `cli.installation.changed` → 前端增量刷新 |
| `cli.healthCheck` | 请求 `installation_id` + `idempotency_key` → 幂等读（同键异参冲突、已完成回放）→ daemon 校验安装行存在 → 单条探针（`--version`、认证、适配器复探；按当前已验证能力边界，未实现探测保持 `unknown`/`NOT_TESTED`）→ 重算 P0–P6 → 同事务更新 `cli_installations` + `events`/`outbox` → emit `cli.installation.changed` → 返回 `CliInstallation` |
| 员工/团队/角色变更 | 请求带 `idempotency_key` → 参数白名单与资格校验 → `begin_persistent` → 事务内写定义/版本/资格行 + `events`/`outbox` → `finish_persistent` → 返回视图；组织图下次读取即反映真实关联 |
| 任务执行时选 CLI | Node Task Ready → Prepared Assignment 选择员工与 CLI（此时才读 `six_state='S6'`）→ Preflight → Locked 快照（不可原地覆盖）→ 启动 Attempt 时才创建 Employee Session 与 Host Session Binding（本 DP 不实现） |

---

## 6. ADR 影响

| ADR | 决策（线上「03」§8） | 对 DP-02 的影响 | 冲突判定 |
|-|-|-|-|
| 0001 产品对象模型 | Employee 不绑 Team/CLI/Session；CLI 在 Task Assignment 选 | 本方案核心裁决 1–3 与其完全一致；员工档案与 CLI 域物理隔离 | 无冲突，强化 |
| 0004 本地数据 | SQLite 权威、schema 快照 + 不可变迁移、领域写与事件同库事务 | `0009` additive-only 新迁移 + `events`/`outbox` 同事务 | 无冲突 |
| 0005 会话身份 | Employee Session 与 Host Session Binding 分离 | 本 DP 不创建会话，员工详情不展示 Session ID | 不触碰（I5） |
| 0006 状态事实来源 | Daemon 数据库权威、UI 投影 | 组织图/员工详情由真实表组合，不写前端状态缓存 | 无冲突 |
| 0013 员工执行并发 | 全局一个前台写 Lease，Claim ≠ Lease | `employee_profiles.concurrency_limit=1` 保留；不激活 `employee_leases` | 不触碰（I5） |
| 0014 WorkItem 修订 | 资产版本变化产生新 Revision，已运行 Run 固定旧 Revision | Role/Team 发布新版本不得回改已冻结的 `work_item_revisions` 快照 | 无冲突；后续 I3/I4 保障 |
| 0015 事件存储 | 同一 SQLite `events` 表事实源、游标回放 | 补 `cli.installation.changed` emit，复用 `events`/`outbox` | 无冲突 |
| 0016 应用退出 | 关窗隐藏托盘、显式 Quit 受控停止 | 本 DP 不涉及 | 不触碰（I1；当前未实现） |
| 0019 组件库与视觉基线 | antd v6 唯一基础库，`@maestro/ui` 路径别名 | 组织图/员工详情/执行资源视图按 React 19 + antd 6 实现，不移植原型 antd 5 | 无冲突 |
| 0020 Desktop↔Daemon 临时通道 | loopback TCP + JSON-RPC 2.0 信封 | `cli.healthCheck` 沿用 `run_discovery_command` 与同一信封/幂等机制 | 无冲突 |

---

## 7. 风险与回滚

| # | 风险 | 等级 | 依据 | 缓解 / 回滚 |
|-|-|-|-|-|
| R1 | 冻结计数与版本载体冲突：启用未实现命令或新增 `$defs`/事件/命令会触发 `test_document_contracts.py:167-172`、`test_schema_invariants.py:127-129`、`lib.rs:3932/4315` 失败 | **P0** | 实测冻结断言 | 提出 PCR-1/PCR-2，由项目负责人裁决后方可更新守卫计数与四载体；**不自行放宽** |
| R2 | `cli.healthCheck` 全链路缺 7 处（`lib.rs`/daemon/`src-tauri/desktop/permissions/system-ipc.toml`/`src-tauri/desktop/capabilities/system-ipc.json`/`src-tauri/desktop/build.rs`/`ipc.ts`/事件；`maestro-ipc` 已有 `IpcMethod::CliHealthCheck` 脚手架），漏一处即真机不可调用 | **P0** | `I0-T03` §5；`src-tauri/crates/maestro-ipc/src/lib.rs:41,77,85` | 按 §3.5 清单逐项核对 + 真机 Health 操作验证；回滚为撤销该命令注册与 ACL 条目，保留契约声明 |
| R3 | 六态 S3–S5 缺真实协议连接/能力协商/Host×OS×版本实测证据；若强行升级将违反总纲 §14.3 | **P0** | `I0-T03` §4.1 C6/C7/C8 | 无证据保持 `NOT_TESTED` 并停在 S1/S2；范围裁决见 PCR-6；回滚为保留四列、六态列保持默认 `S1` |
| R4 | `cli.register` 硬编码 `healthy/valid/available` 与 `{"acp":true}` 冒充实测 | P1 | `f3_capabilities.rs:491-512` | 注册仅写 S1 声明态并标记 `source='manual'`；需真实探测方可升级；回滚为恢复原声明路径（但不得在真机证据中标 PASS） |
| R5 | `team.create` 未写团队内资格，若开放 `role_version_id` 需防止绕过活守卫 | P1 | `assets.rs:196-198,510-540`；`schema.sql:1185-1198` | 保留触发器 fail-closed，所有写入走同事务；回滚为回退 `role_version_id` 扩展，成员关系仍可持久化 |
| R6 | `check_toolchain.py:74` KeyError 致 CI toolchain FAIL；Windows per-user 与原型 104 断言未测 | P1 | `I0-T05` §1–§4 | 本 DP 不依赖其 PASS；由主 agent 单独走 PCR-4；真机验证绑定新 HEAD 与 `gate.json`，不借旧证据顶替 |
| R7 | 组织图/员工详情若误接原型 mock 数据，将违反单一事实来源 | P1 | `prototype/web/src/pages/Org.jsx:5-7` | 仅读真实 IPC/DB；真机逐字段与 DB 读回比对 |
| R8 | `0009` 迁移升级失败或数据损坏 | P1 | `migrations/README.md:3-7` | 升级前 SQLite Backup API 备份；单事务 `BEGIN IMMEDIATE`；失败整体回滚并从备份恢复，不删空转表 |
| R9 | `I0-T02` 缺口风险：ACP Session Resume / Permission / Cancel 三项 `UNSUPPORTED`、错误恢复 `BLOCKED`（本机 12 条 `created` `workflow_runs` 禁用「发起分发」）、`OS×Host×版本` 矩阵 `NOT_TESTED`；**四项均无真机 PASS，不得写成 PASS，也不得据此解阻 DP-02 门禁或六态 S3–S6** | **P0** | `I0-T02-acp-gap-retest.md` §2、§5；`src-tauri/desktop/src/acp.rs:424-514`、`src/src/features/work-items/WorkItemsPage.tsx:656`；§2.4 | 按 §2.4 登记为风险输入而非通过证据；S3–S5 无真实证据保持 `NOT_TESTED`/停在前一层；错误恢复需干净数据目录复测，不在 DP-02 内清理用户数据或以 IPC/API 顶替 GUI；由独立 Reviewer 复核后交主 agent 裁决 |

---

## 8. 任务级验收映射（`I2-T01`–`I2-T05` 逐卡）

> 前置门禁：本方案 `APPROVE` 前以下全部不得开工；每卡完成后须真实客户端证据绑定**新 HEAD SHA** 并经独立 Reviewer 复核，运行时默认 `NOT_TESTED`；当前 §9 逐卡真机路径因缺 DP-02 冻结场景与键盘注入而 **`BLOCKED`**，不得以 `CLIENT-SMOKE-01` 或 `I0-T02` 未通过项顶替。

| 任务卡 | 范围与起点 | 关键增量（[仅设计]） | 验收口径（对齐稿 §3.3 + 卡） | 证据与五态标注 |
|-|-|-|-|-|
| `I2-T01` 角色管理与资格子集校验 | `[已实现]` `role.create/get/list/publish` + 活守卫；`role.updateDraft` `[仅设计]` | 启用/实现 `role.updateDraft` 与版本草稿→发布隔离；成员资格子集校验复用 `employee_role_qualifications` + `trg_team_member_role_subset_insert/update`；角色独立维护不绑员工 | 自建角色可创建、编辑草稿、发布版本；已发布版本不被草稿覆盖；内置角色只读；成员角色资格超集被拒绝并留可诊断错误 | 静态：`[已实现]` create/publish、子集守卫；`role.updateDraft` `[仅设计]`；运行时 `NOT_TESTED`；真机：角色页创建→发布→超集拒绝 |
| `I2-T02` 员工档案能力与不绑 CLI 规则 | `[已实现]` `employee.create/get/list/disable`；六要素视图 `[仅设计]` | 启用 `employee.update`；`$defs/Employee` + `employee_view` 暴露六要素；`tool_capabilities_json` 视 PCR-5 裁决；三层不绑 CLI 规则回归 | 六要素（名称/角色/职责/工作说明/专业领域/工具能力）可创建、编辑、持久化；表单无 CLI 选择项；不绑 CLI 正常创建；不创建 Team/Session | 静态：不绑 CLI `[已实现]`（`schema.sql:143-152`、`employees.rs:55-61`、`ipc.schema.json:893-916`）；运行时 `NOT_TESTED`；真机：创建→刷新→重开读回 |
| `I2-T03` 团队管理与多对多成员关系 | `[已实现]` `team.create/get/list/publish/removeMember`；团队内资格 `[仅设计]` | `TeamCreate.members[]` additive 增 `role_version_id` 并写 `team_member_role_qualifications`；启用 `team.updateDraft`/`team.deprecate`；主备 `is_backup` 与 `priority` 持久化 | 一员工加入多团队、一团队含多员工；主备与优先级调整后持久化；团队内角色资格为员工全局资格子集且被守卫拒绝越权；团队变更形成新版本 | 静态：多对多与主备 `[已实现]`（`schema.sql:178-191,1185-1198`）；资格写入 `[仅设计]`；运行时 `NOT_TESTED`；真机：跨团队交叉关系→刷新持久 |
| `I2-T04` 组织架构树与员工详情视图 | `[仅设计]` | 基于 `team.list`/`team.get`/`employee.list`/`employee.get`/`role.list` 组合组织树与详情面板；工作记录/任务历史按 `I3-T04` 落地后接入（不伪造） | 组织图与真实关联数据一致，无 mock；员工详情展示角色、所属团队、工作记录与任务历史入口；视图切换不复制业务对象 | 静态 `[仅设计]`；运行时 `NOT_TESTED`；真机：组织树↔团队库↔员工详情交叉读回一致 |
| `I2-T05` CLI 六态发现与执行资源视图 | `[已实现]` 四列/扫描；六态与 `cli.healthCheck` `[仅设计]` | `0009` 六态与证据列；`discovery_state`/版本进 `CliInstallation` 与 `cli.list`；`cli.healthCheck` 全链路；统一 P0–P6 判定与三方可执行口径；`cli.installation.changed` emit；未知客户端保留「未知/待适配」 | 结果来自真实本机扫描；未知客户端保留发现记录，不靠白名单丢弃；`cli.healthCheck` 可单条刷新；Health 口径与 `I0-T03` 六态映射一致；无真实证据的能力保持 `NOT_TESTED` | 静态：`I0-T03` C15 等 `[仅设计]`；运行时 `NOT_TESTED`；真机：首次扫描→六态计数与清单→单条 healthCheck→未知候选保留 |

---

## 9. 真机验证方式（绑定 HEAD SHA；**现态：BLOCKED / 不可复现**）

> 当前方案绑定被测基线 `fe57c26b`；**实现落地后必须以新 HEAD SHA 重跑受影响验证，旧 SHA 不得顶替**（`.rules/engineering.md` §3 L21-22）。
>
> **真机路径 BLOCKED（不可复现）**：实测 `tests/scenarios/` 仅 `CLIENT-SMOKE-01.json`（`mode: diagnostics_path`，仅 Dev/Diagnostics 读回 + 截图 + `press`）；`scripts/client_harness.py:73` `ALLOWED_ACTIONS = ("press", "dump_read", "screenshot")`，**无 DP-02 场景、无键盘注入 action**，`scripts/keyctl.swift` 的 `activate`/`type`/`key` 未被 harness 集成（见 `I0-T02-acp-gap-retest.md` §1、§3、§5.2）。因此下表 DP-02 逐卡真机路径全部标 **`BLOCKED`**；**禁止用 `CLIENT-SMOKE-01` 的 `PASS`/`gate.json` 顶替任何 DP-02 真机证据或解锁门禁**。补齐「DP-02 场景 + keyctl 方案」并经独立裁决后方可解除（本 Designer 仅给 `[仅设计]` 方案，不写冻结场景/harness 代码）。

| 环节 | 执行方式 | 约束与现态 |
|-|-|-|
| 角色与身份锚定 | `[仅设计；当前 BLOCKED]` `python3 scripts/client_harness.py --scenario <DP-02 场景> --head <new_sha> --evidence-dir .../evidence/I2-T0N --json`；`python3 scripts/gate_record.py --check --out .../gate.json --head <new_sha> --required-method real_client_operation` | `<DP-02 场景>` 尚不存在；`scripts/client_harness.py:1-41,73`；`scripts/gate_record.py:1-30`；UI `Dev / Diagnostics` 读回 Commit / `TAURI_IPC_REAL` / Mock Mode `DISABLED`（参照 `I0-T01` 报告 §2–§5）；`CLIENT-SMOKE-01` 不可替代 |
| 驱动链 | `[仅设计；当前 BLOCKED]` `pnpm install --offline --frozen-lockfile` → `pnpm build` → `cargo build --release` → `codesign` → 拉起真实 `maestro-desktop` → 现场编译 `axctl`（AXUIElement）`dump`/`press`、`screencapture`、`keyctl`（`scripts/keyctl.swift`）→ 进程回收 | `keyctl` 目前仅见于 `I0-T02` 手工探针，未接入 harness 场景；禁止 mock、CLI-only、API-only、IPC-only、截图-only 替代 GUI 操作；`gate.json` 指纹按 `src/`、`src-tauri/`、`contracts/`、`migrations/` 计算 |
| 逐卡 GUI 场景 + keyctl 方案（[仅设计]；**BLOCKED**） | 需新增 5 个独立冻结场景（每卡一个 `scenario_id`/`task_id`）：`I2-T01` 角色建/编/发布 + 超集资格拒绝；`I2-T02` 员工六要素创建/刷新/无 CLI 选项；`I2-T03` 同一员工加入两团队 + 主备/优先级 + 刷新持久；`I2-T04` 组织树与员工详情交叉读回；`I2-T05` 首次真实本机扫描 + 六态计数/清单 + 单条 `cli.healthCheck` + 未知客户端可见。每步按「`axctl front/press` → `keyctl activate <pid>` → `axctl dump` 读屏就绪断言 → `keyctl type/key` 表单键盘注入 → `axctl press` 提交 → `screenshot` → DB/IPC 读回比对」编排（keyctl 能力见 `scripts/keyctl.swift`：`activate`/`type`/`key`/`shift-tab`/`cmdreturn`/`selectall`） | 需先经项目负责人裁决扩展 harness 场景与 `ALLOWED_ACTIONS`（`scripts/client_harness.py:73`），**获批前不得执行也不得改冻结场景**；每一步需 `axctl dump` 读屏与截图，并与真实 DB/IPC 读数比对；`NOT_TESTED` 项不得写成 PASS；当前无场景覆盖，`BLOCKED` |
| 独立性与隔离 | 由独立 `Client Verifier` 产出证据，独立 `Reviewer` 复核；实现者自测不作为 Client PASS | 对齐稿 §9；`.rules/engineering.md` §3、§5.4 |
| 不依赖项 | 不依赖 `check_toolchain.py` PASS、Windows per-user 与原型 104 断言；**不依赖也不得借 `I0-T02` 四项（ACP Session Resume / Permission / Cancel `UNSUPPORTED`、错误恢复 `BLOCKED`）及 `OS×Host×版本` 矩阵 `NOT_TESTED` 作 PASS 或据此解阻** | `I0-T05` §1–§4；`I0-T02-acp-gap-retest.md` §2、§5；上述阻塞单独上报主 agent |

---

## 10. 独立审核检查表自查（Designer 自评，非 Reviewer 结论）

| # | 检查项 | 自查结论 | 依据与待审点 |
|-|-|-|-|
| 1 | 契约三处同步与 additive-only | `[仅设计]` 已列 `commands.yaml` + `ipc.schema.json` + `events.yaml` 同步清单与四版本载体；迁移仅 `0009` additive，不改 `0001`–`0008`、不删空转表、不弱化活守卫 | §3.2–3.5、§4；**待 Reviewer 核验计数/版本载体是否需 PCR** |
| 2 | 角色与员工独立维护 | `[已实现]` 基础域隔离 + `[仅设计]` 编辑/发布补强；明确角色不绑员工、员工不绑 CLI/Team/Session | §3.1 裁决 1–2；`schema.sql:115-159`、`employees.rs:55-61` |
| 3 | 成员关系持久化 | `[已实现]` 多对多/主备/优先级/资格子集活守卫；`[仅设计]` 补齐团队内资格生产写入与草稿更新 | §3.1 裁决 3；`schema.sql:178-191,1185-1198`、`assets.rs:510-540` |
| 4 | Health 状态口径与 `I0-T03` 映射一致 | `[仅设计]` 完整继承 P0–P6、单调就低、四列正交、负态优先、未知客户端保留、静态声明≠实测、Mock≠真实证据、未测=`NOT_TESTED`；统一三方可执行判定 | §5.3；`I0-T03` §3.1–3.3、§4.1；**待 Reviewer 逐条比对** |
| 5 | 真机可验证 | **`BLOCKED`（不可复现）**：`[仅设计]` 绑定新 HEAD SHA 的 `client_harness.py` + `gate_record.py` 逐卡 GUI 场景与 keyctl 方案已列于 §9，但 `tests/scenarios/` 仅 `CLIENT-SMOKE-01.json`、`scripts/client_harness.py:73` 仅 `press/dump_read/screenshot`，须先裁决补齐场景与键盘注入；不依赖 `I0-T05` 未测项与 `I0-T02` 四项缺口 | §9、§2.4；`I0-T02-acp-gap-retest.md` §1/§2/§5.2；`I0-T01` 报告 §2–§5 |
| 6 | 目标与非目标边界 | 已冻结非目标 N1–N8，不越界到 I1/I3/I4/I5/I6/I11 | §1.2 |
| 7 | 依赖与关键交接点闭合 | `I0-T03`→`I2-T05` 与 `I2-T01`→`T02`→`T03`→`T04` 顺序明确 | §1.3 |
| 8 | 三态口径与线上「00」一致 | 区分 `[已实现]`/`[仅设计]`/`[待定]` 与 `NOT_TESTED`，不把原型 mock/历史审计值当现状 | §2、§8 |
| 9 | 验收与任务卡一一映射 | `I2-T01`–`I2-T05` 逐卡给出增量、验收口径、证据与五态标注 | §8 |

### 10.1 需项目负责人裁决的 Plan Change Request（PCR）

> **统一声明**：以下 PCR-1–PCR-6 所列契约计数与四版本载体变更、`0009` 迁移与 schema 版本推进、`COMMANDS`/`ALIASES` `82`→`83` 及 ACL/构建锚定增量、员工字段/命令增量、S3–S6 证据范围，**一律须项目负责人裁决，获批前不得执行**；本 Designer 不得自行放宽守卫、修改冻结场景或代下 `APPROVE` 结论。回退按 §7 风险与各 PCR 的逐项映射执行（此前回退散见 §7，此处集中索引，不改变 §7 结论）。

| PCR | 事项 | 触发点与影响 | 建议裁决方向 |
|-|-|-|-|
| **PCR-1** | 冻结契约计数 `156/62/262` 与四版本载体 `1.12.0` 是否允许变更 | `tests/test_document_contracts.py:167-172`、`tests/test_schema_invariants.py:127-129`；若新增命令/事件/`$defs` 或升契约版本 | 优先「仅启用既有声明 + 扩展既有 `$defs`」，保持 156/62/262 与 `1.12.0`；若新增 `organization.tree`/`employee.detail`，须批准计数与四载体同步升级 |
| **PCR-2** | `lib.rs` `COMMANDS`/`ALIASES` `82`→`83` 及 ACL/构建锚定扩展以落地 `cli.healthCheck` | `lib.rs:3932,4315-4345`、`src-tauri/desktop/permissions/system-ipc.toml`、`src-tauri/desktop/capabilities/system-ipc.json`、`src-tauri/desktop/build.rs:213-214,282`；精确相等断言会拒绝新增。**须项目负责人裁决，获批前不得执行** | 批准 `82→83` 与对应 ACL/锚定同步；同步裁决是否一并启用 `role.updateDraft`、`employee.update`、`team.updateDraft`、`team.deprecate`、`cli.addPath`/`cli.enable`/`cli.get` |
| **PCR-3** | `0009` additive-only 迁移（`six_state` 与证据列）及 `schema.sql` `1.8.0→1.9.0` | `contracts/schema.sql:1605`、`migrations/README.md`；触及 schema 版本与新增列 | 批准新迁移与快照同步；禁止修改 `0007`/`0008` 与删空转表 |
| **PCR-4** | `scripts/check_toolchain.py:74` KeyError `'workspace_members'` 致 CI toolchain FAIL | `I0-T05` §2；与 DP-02 实现解耦，但影响后续合并门禁 | 由项目负责人单独裁决补齐清单字段或修订脚本读取方式，**不在 DP-02 内自行修改** |
| **PCR-5** | 员工六要素字段映射（职责/工作说明/专业领域/工具能力是否新增列）与组织图/员工详情是否新增命令 | `schema.sql:143-152`、`ipc.schema.json:2493-2512`、`employees.rs:468-497` | 建议复用 `description`/`skill_tags_json` 并 additive 增 `tool_capabilities_json`；视图优先复用既有读命令（避免 PCR-1 计数变更） |
| **PCR-6** | 六态 S3–S5 所需真实协议连接/能力协商/Host×OS×版本实测证据是否纳入 `I2-T05` 范围 | `I0-T03` §4.1 C6/C7/C8、C17；总纲 §14.3 L612 | 若纳入须定义真实 Host 实测矩阵与证据来源；否则明确 S3–S6 在 `I2-T05` 保持 `NOT_TESTED`/停在前一层，由 I4/I5 承接，不得写成 PASS |

**逐 PCR 回退映射**（对应 §7 风险，未获批即保持现状；已执行则按此回退）：

| PCR | 对应 §7 风险 | 未获批/失败回退动作 |
|-|-|-|
| PCR-1 | R1 | 保持冻结计数 `156/62/262` 与四载体 `1.12.0`，不新增命令/事件/`$defs`；不放宽 `tests/test_document_contracts.py:167-172`、`tests/test_schema_invariants.py:127-129` |
| PCR-2 | R1、R2 | 保持 `COMMANDS`/`ALIASES` `82` 与 `lib.rs:4315-4345` 精确断言、`src-tauri/desktop/permissions/system-ipc.toml`、`src-tauri/desktop/capabilities/system-ipc.json`、`src-tauri/desktop/build.rs` 不变；若已执行则撤销该命令注册与 ACL/锚定条目，保留契约声明与 `IpcMethod::CliHealthCheck` 脚手架 |
| PCR-3 | R1、R8 | 不执行 `0009` 与 `contracts/schema.sql` `1.8.0→1.9.0` 推进，`0001`–`0008` 零改动、空转表零删除；若已执行则升级前 SQLite Backup API 备份恢复、单事务 `BEGIN IMMEDIATE` 失败整体回滚（§7 R8） |
| PCR-4 | R6 | 不在 DP-02 内修改 `scripts/check_toolchain.py`，由主 agent 单独裁决；真机验证绑定新 HEAD 与 `gate.json`，不借旧证据顶替（§7 R6） |
| PCR-5 | R1、R5 | 复用既有 `description`/`skill_tags_json` 与既有读命令，不加列、不增命令；若已扩展 `TeamCreate.members[].role_version_id` 则回退该扩展，保留 `trg_team_member_role_subset_insert/update` 活守卫（§7 R5） |
| PCR-6 | R3、R4（并受 R9 约束） | 无真实 `Host×OS×版本` 证据保持 `NOT_TESTED` 并停在前一层，六态列默认 `S1`，`cli.register` 仅写 S1 声明态 `source='manual'`；不得写 PASS，也不得借 `I0-T02` 缺口解阻（§7 R3/R4/R9） |

> **诚实性声明**：本文为 HEAD `fe57c26b` 的设计稿，所有现状结论均标路径与行号，所有运行时行为为 `NOT_TESTED`；本 Designer 不替 Reviewer 给 `APPROVE / REVISE / BLOCK` 结论，不替实现者或 Client Verifier 下通过结论。
