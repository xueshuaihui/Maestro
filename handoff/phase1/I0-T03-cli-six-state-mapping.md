# I0-T03 · CLI 四列状态 ↔ 总纲六态映射表（清单与映射，非审核结论）

| 项 | 值 |
|-|-|
| 任务卡 | `I0-T03`「CLI 四列状态 ↔ 总纲六态映射表」（todo_id: `rUKWnk`） |
| 角色与实例 | Implementer（清单/映射类执行），`IMP-I0T03-01`；**不复用审核/验证职责** |
| 证据绑定 | 只读仓库 `/Users/xuesh/www/Maestro`，HEAD `fe57c26bc36425558eb29783ad268edbfaa82316`（`fe57c26b`），工作区干净 |
| 上游依据 | 线上「01 产品总纲」`R8PDdGdwzoz8YVx7PcYcRPSbnTT`（`revision_id=5`，目标设计口径）；线上「00 现状盘点」`OKENdwrRHopVlkxgX3ocWEJLnNe`（`revision_id=3`，现状数字唯一来源，只读引用）；线上「02 迭代规划与映射」`MiC9dQW41oChI5xW9gwcZjmknWf`（`revision_id=6`）；对齐稿 `S2ZDwsma8ig2FGkXn4XcrdGJnpd`；本地 `.rules/README.md`、`.rules/engineering.md`、`.rules/online-docs.md` |
| 交付用途 | 作为 `I2-R05`（对齐稿 §2.3/§3.3 `I2-T05`）及 `DP-01`、`DP-02` 的设计输入；按对齐稿 §8，`I0-T03` 豁免独立方案审批 |
| 验证状态 | **仅静态源码/契约/迁移/线上文档核对**；未执行真实客户端或运行时操作 → 所有运行时行为一律标 `NOT_TESTED` |
| 五态口径 | `PASS` / `FAIL` / `BLOCKED` / `NOT_TESTED` / `UNSUPPORTED`；**静态清单核对**与**运行时行为**分表分列标注，静态 PASS 不代表真机 PASS |

---

## 1. `cli_installations` 四列逐列定义与枚举值

### 1.1 真实 schema 与迁移（字段、默认值、CHECK 枚举）

来源：`contracts/schema.sql:21-48`；`migrations/0001_initial.sql:21-47`；`migrations/0008_v1_7_to_v1_8.sql:21-22`（仅增 `last_error_code`）；当前 schema 版本 `contracts/schema.sql:1605` = `1.8.0`，契约 `contracts/commands.yaml:1` / `contracts/events.yaml:1` = `1.12.0`。

| 列 | 类型/默认 | 真实枚举（CHECK） | 语义（由当前写入点归纳） | 证据 |
|-|-|-|-|-|
| `discovery_state` | `TEXT NOT NULL DEFAULT 'discovered'` | `discovered`、`missing`、`unsupported`、`duplicate` | 安装记录是否有效/被发现；`discovered` 为有效发现 | `contracts/schema.sql:34`；`migrations/0001_initial.sql:34`；`src-tauri/crates/maestro-application/src/discovery/provider.rs:126-142` |
| `health_state` | `TEXT NOT NULL DEFAULT 'unknown'` | `unknown`、`healthy`、`degraded`、`unhealthy` | 有界 `--version` 探针结果（exit 0 / 非 0 / 超时或 spawn 失败）；未探测保持 `unknown` | `contracts/schema.sql:35`；`src-tauri/crates/maestro-daemon/src/discovery/runner.rs:263-280,300-340`；`src-tauri/desktop/src/discovery.rs:607-656` |
| `auth_state` | `TEXT NOT NULL DEFAULT 'unknown'` | `unknown`、`required`、`valid`、`expired`、`failed`、`not_applicable` | 认证状态；无任何认证探测实现，扫描固定写 `unknown`，仅手动注册硬编码 `valid` | `contracts/schema.sql:36`；`src-tauri/desktop/src/discovery.rs:789-815`；`src-tauri/desktop/src/f3_capabilities.rs:491-512` |
| `adapter_state` | `TEXT NOT NULL DEFAULT 'unsupported'` | `unsupported`、`available`、`error` | 适配器声明；签名目录全部 `Unsupported`，未分类 `Unsupported`，仅手动注册硬编码 `available` | `contracts/schema.sql:37`；`src-tauri/crates/maestro-application/src/discovery/catalog.rs:40-174,282-287`；`src-tauri/crates/maestro-application/src/discovery/classify.rs:179-191` |

**相邻表（防混淆）**：`agent_client_apps` 的 `discovery_state` 枚举为 `discovered|missing|duplicate|unclassified`、`adapter_state` 为 `unsupported|pending_validation|available|error`（`contracts/schema.sql:73-74`；`migrations/0003_v1_2_to_v1_3.sql:12-13`），与 `cli_installations` 的枚举**不一致**；`provider.rs:126-168` 的 Rust 枚举含 `Unclassified` / `PendingValidation`，但 `upsert_cli` 不会写入这两个 token。另 `contracts/schema.sql:47` 索引 `idx_cli_kind_health(cli_kind, health_state, enabled)` 是唯一把四列之一与 `enabled` 联合索引的地方。

### 1.2 契约与 IPC 暴露口径（关键不对称）

| 载体 | `discovery_state` | `health_state` | `auth_state` | `adapter_state` | 证据 |
|-|-|-|-|-|-|
| 数据库表 `cli_installations` | ✅ 有列 | ✅ 有列 | ✅ 有列 | ✅ 有列 | `contracts/schema.sql:21-44` |
| `$defs/CliInstallation`（`cli.get`/`cli.healthCheck`/`cli.list` 结果） | ❌ **缺** | ✅ enum 4 值 | ✅ enum 6 值 | ✅ enum 3 值 | `contracts/ipc.schema.json:197-263`（`required` 仅后三者，L258-261） |
| `cli.list` 实际 SQL 与返回 | ❌ **未 SELECT** | ✅ | ✅ | ✅ | `src-tauri/desktop/src/discovery.rs:306-360`；前端类型 `src/src/shared/api/ipc.ts:2298-2310,2389-2400` |
| `EventPayload_cli_installation_changed` | ✅ required | ✅ | ✅ | ✅ | `contracts/ipc.schema.json:2927-2953`；`contracts/events.yaml:49-51`（**运行时无 emit 点**，见 §4.1） |

`CliListRequest` 仅支持 `health_state` 与 `enabled_only` 两个过滤参数（`contracts/ipc.schema.json:585-594`；`src-tauri/desktop/src/lib.rs:769-771,828-846`），不支持按 `discovery_state`/`auth_state`/`adapter_state` 过滤。

### 1.3 真实写入路径与取值

| 路径 | 四列实际取值 | 证据 |
|-|-|-|
| `cli.scan` → `persist_report` → `upsert_cli` | `discovery_state` 硬编码 `'discovered'`；`auth_state` 插入 `'unknown'` 且 `ON CONFLICT` **不更新**；`health_state` 取探针 map（未命中 `'unknown'`）；`adapter_state` 取 `entry.adapter_state.token()`；同时 `normalized_version=NULL`、`protocol_versions_json='[]'`、`capability_snapshot_json='{}'`、`enabled=1` | `src-tauri/desktop/src/discovery.rs:607-656,776-820` |
| 健康探针 `probe_cli_candidates` | 仅 7 种已知 `client_kind`（`dsh`/`claude_code`/`codex`/`gemini_cli`/`qwen_code`/`opencode`/`doubao_cli`）执行 `--version`；超时 5s；未知/无签名候选**不探测**，保持 `unknown` | `src-tauri/crates/maestro-daemon/src/discovery/runner.rs:258-260,292-340` |
| 签名目录与分类 | 14 条签名全部 `AdapterState::Unsupported`；未命中签名 → `client_kind='unclassified'`、`discovery_state=Unclassified`、`adapter_state=Unsupported`（写 `agent_client_apps`）；重复 fingerprint → `discovery_state=Duplicate`；`missing`/`unsupported`/`duplicate`/`error`/`pending_validation` 均无扫描写入路径 | `src-tauri/crates/maestro-application/src/discovery/catalog.rs:1-10,40-174,282-287`；`classify.rs:175-230`；`provider.rs:126-168` |
| `cli.register`（手动注册） | 硬编码 `discovery_state='discovered'`、`health_state='healthy'`、`auth_state='valid'`、`adapter_state='available'`、`adapter_id='acp-stdio'`、`protocol_versions_json='["1"]'`、`capability_snapshot_json='{"acp": true}'`，冲突更新重复前三态；**不执行任何真实探测/握手/认证** | `src-tauri/desktop/src/f3_capabilities.rs:485-515`；入口 `src-tauri/desktop/src/lib.rs:2990-3012`、`src-tauri/desktop/src/daemon.rs:3457` |
| 既有消费方（可执行判定） | `v2_launch.rs::load_cli_catalog` 用 `discovery=='discovered' && health=='healthy' && adapter=='available'` 判 `usable`（**忽略 `auth_state` 与 `enabled` 之外的策略**）；前端 `StartupCliPage` 用 `row.enabled && row.adapter_state === 'available'` 判 assignable；`state-machine.ts` 用 `enabled && health==='healthy' && adapter==='available'` 统计 available | `src-tauri/desktop/src/v2_launch.rs:713-765`；`src/src/features/startup-cli/StartupCliPage.tsx:67-92`；`src/src/features/startup-cli/state-machine.ts:143-160` |

---

## 2. 线上总纲六态逐态定义（目标设计口径）

原文唯一出处：线上「01 产品总纲」§3.5「CLI 与任务分配规则」L229（`data.document.content` 行号）：

> 必须区分：`Discovered`（发现）、`Identified`（识别类型/版本）、`Connected`（成功建立连接）、`Capability Detected`（探测到能力）、`Verified`（在指定 Host×OS×版本下有实测证据）、`Executable`（当前策略允许用于任务执行）。

| 编号 | 总纲态 | 判定含义（据总纲原文与相关章节） | 关键证据章节 |
|-|-|-|-|
| S1 | `Discovered`（发现） | 本机存在候选/安装记录；未知客户端也保留发现记录，展示未知/待适配状态，不静默丢弃 | 01 §3.5 L226-230；§14.1 L573-584 |
| S2 | `Identified`（识别类型/版本） | 已识别客户端类型与版本；目录保存 `installation_id`、fingerprint、路径、版本、来源、探测时间 | 01 §3.5 L229；§14.1 L584 |
| S3 | `Connected`（成功建立连接） | 与 CLI/Host 成功建立协议连接（Adapter `initialize` / transport 就绪） | 01 §3.5 L229；§14.2 L586-599 |
| S4 | `Capability Detected`（探测到能力） | 经协议协商/能力探测得到能力声明；能力需分列记录「协议定义 / SDK 支持 / Host 声明 / Host×OS×版本实测 / Maestro 允许启用」 | 01 §3.5 L229；§14.2 L599 |
| S5 | `Verified`（实测验证） | 在**指定 Host×OS×版本**下有实测证据；Mock Agent、Contract Suite、OS CI 只能验证 Maestro Adapter，**不能证明真实 Host 已实现能力**，无真实证据的能力必须保持 `NOT_TESTED` | 01 §3.5 L229；§14.3 L603-612 |
| S6 | `Executable`（可执行） | 当前策略允许用于任务执行；CLI 只在 Node Task 进入 Ready 并创建 Task Assignment 时选择，Prepared 阶段可调，Locked 后快照不可原地覆盖 | 01 §3.5 L229,L231-232；§5.1 L312-318；附录 A L1149,L1159 |

**配套展示口径**：§5.1 L315 要求展示「发现数量、已识别数量、可连接数量、能力已验证数量和当前可执行数量」；L316 要求展示「客户端名称、执行路径、版本、协议/Adapter、能力、认证状态、健康状态和最近检查时间」；§3.5 L230 要求未知客户端保留记录；§14.1 L584 要求目录保存实测证据（与 S5 呼应）。

---

## 3. 四列 → 六态映射矩阵与判定优先级 / 冲突消解

### 3.1 主映射矩阵（四列对六态的支撑关系）

图例：`主判` = 该列是判定该态的主要依据；`辅助` = 必要但非充分条件；`无` = 四列不含该态所需信息；`冲突` = 该列负值一票否决该态及以上。

| 六态 | `discovery_state` | `health_state` | `auth_state` | `adapter_state` | 表外必要条件（当前缺失） |
|-|-|-|-|-|-|
| S1 `Discovered` | **主判**（`discovered`；未知/未分类另留 `cli_scan_candidates` / `agent_client_apps`） | 无（允许 `unknown`） | 无 | 无 | 行存在于发现目录 |
| S2 `Identified` | **主判**（`discovered`） | 辅助（不要求 healthy） | 无 | 无 | `cli_kind != 'unclassified'` 且版本有值（`version_raw`/`normalized_version`）；当前 `upsert_cli` 写 `normalized_version=NULL`、`cli.list` 不返回版本 |
| S3 `Connected` | 辅助（`discovered`，`missing`/`duplicate` 否决） | 辅助（健康探针可作连通初筛，`unhealthy` 否决） | 辅助（`expired`/`failed` 否决；不能证明已认证） | 辅助（`error` 否决；`available` 仅声明非连接事实） | **无对应列**：需 Adapter `initialize` 成功记录、transport/会话握手证据 |
| S4 `Capability Detected` | 辅助 | 辅助 | 辅助 | 辅助 | **无对应列**：需非空且经协商的 `capability_snapshot_json`、协议/SDK/Host 三项分列声明 |
| S5 `Verified` | 辅助 | 辅助（`healthy` 仅 `--version` 退出码 0，**不是能力实测**） | 辅助（真实 Host Profile 认证证据） | 辅助（Adapter 版本与协议版本） | **无对应列**：需 `Host×OS×版本` 实测证据引用（非 Mock），总纲 §14.3 L612 |
| S6 `Executable` | **冲突门**（须 `discovered`） | **冲突门**（须 `healthy`） | **冲突门**（须 `valid` 或 `not_applicable`） | **冲突门**（须 `available`） | **无对应列**：需 `enabled=1`、策略允许与任务级 Assignment 选择（总纲 L231-232） |

**结论**：四列可单独支撑 **S1**，部分支撑 **S2**（版本未落/未暴露）；**S3–S6 均不能由现有四列独立判定**，因为协议连接、能力协商、实测证据、策略许可均无对应字段或运行时写入。

### 3.2 判定优先级（单调、fail-closed；从高到低裁决）

| 优先级 | 规则 | 判定结果 | 依据 |
|-|-|-|-|
| **P0 一票否决（阻断门）** | 满足任一项：`discovery_state IN ('missing','duplicate','unsupported')`；`enabled = 0`；`health_state = 'unhealthy'`；`adapter_state = 'error'`；`auth_state IN ('expired','failed')` | **不得进入 S3–S6**；保留发现行并写 `last_error`/`last_error_code` 供诊断，不删行 | 总纲 §3.5 L230、§5.1 L318；`contracts/schema.sql:34-43`；`migrations/0008_v1_7_to_v1_8.sql:22` |
| **P1 → S6 Executable** | P0 全通过 **且** `discovery_state='discovered' AND health_state='healthy' AND adapter_state='available' AND auth_state IN ('valid','not_applicable') AND enabled=1` **且** S5 实测证据存在、当前策略允许 | `Executable` | 总纲 L229,L231-232；`src-tauri/desktop/src/v2_launch.rs:750` 现有 `usable` 判定的严格化 |
| **P2 → S5 Verified** | P0 全通过 **且** S4 成立 **且** 存在指定 `Host×OS×版本` 的真实实测证据引用 | `Verified` | 总纲 L229,L584,L612 |
| **P3 → S4 Capability Detected** | P0 全通过 **且** S3 成立 **且** `capability_snapshot_json` 非空且来源为协议协商/能力探测 | `Capability Detected` | 总纲 L229,L599 |
| **P4 → S3 Connected** | P0 全通过 **且** S2 成立 **且** Adapter `initialize`/连接握手成功记录存在 | `Connected` | 总纲 L229,L588-590 |
| **P5 → S2 Identified** | `discovery_state='discovered'` 且 `cli_kind != 'unclassified'` 且 `version_raw` 或 `normalized_version` 非空 | `Identified` | 总纲 L229,L584 |
| **P6 → S1 Discovered（默认下限）** | `cli_installations` 存在行且 `discovery_state='discovered'`；未知/未分类候选在 `cli_scan_candidates` / `agent_client_apps` 保留记录 | `Discovered`（未知客户端显示「未知/待适配」，不静默丢弃） | 总纲 L230；`contracts/schema.sql:50-62,68-85`；`classify.rs:186-193` |

### 3.3 冲突消解规则

1. **单调递进 + 就低裁决**：六态严格递增 S1 < S2 < S3 < S4 < S5 < S6；最终态取从 S1 起连续满足的最高态，任一层证据缺失即停在该层之前，不允许跳级（例如 `--version` 健康不得直接标 `Verified`）。
2. **负态优先于正态**：P0 任一负态优先于所有正态组合；冲突时保留原始发现记录与错误码（`last_error`、`last_error_code`、`cli_scan_candidates.error_code`），按异常项展示而非删除行（总纲 §5.1 L318）。
3. **列正交、不得互代**：`health_state` 只回答进程可执行响应，不回答协议连接/认证/能力/实测/策略；`adapter_state` 只回答适配器是否可用，`available` 不等于 `Connected`；`auth_state` 只回答认证；`discovery_state` 只回答发现记录有效性。
4. **静态声明不得冒充实测**：`cli.register` 硬编码 `healthy`/`valid`/`available` 与 `{"acp":true}`（`f3_capabilities.rs:491-512`）属于**用户声明**，不得直接作为 S3–S6 证据；须经真实探测/握手/实测后升级。
5. **未知客户端保留**：`unclassified`/`unsupported` 记录进发现目录并以「未知/待适配」展示，不靠白名单丢弃（总纲 L228,L230；对齐稿 `I2-R05` 验收口径）。
6. **员工与 CLI 解耦**：判定结果属于 CLI 资源目录域，不写入 `employee_profiles`；CLI 只在 Node Task Ready → Task Assignment 时选择（总纲 L128,L152,L209,L231；对齐稿 `I2-R02`）。

---

## 4. 当前实现覆盖与差距清单（五态标注）

> **标注纪律**：`静态清单` 列表示源码/契约/迁移的静态核对结果；`运行时行为` 列表示真实客户端/真实 CLI 运行表现。本实例未跑任何真机或运行时命令，**运行时行为一律 `NOT_TESTED`**；`UNSUPPORTED` 在静态清单中表示「表/契约/代码中无对应实现路径」。静态 `PASS` 仅代表清单核对一致，不构成 Client PASS。

### 4.1 静态清单核对（HEAD `fe57c26b`）

| # | 核对项 | 静态清单 | 运行时行为 | 事实与定位 |
|-|-|-|-|-|
| C1 | 四列字段与 CHECK 枚举在 `contracts/schema.sql` 与 `migrations/0001` 一致 | **PASS** | NOT_TESTED | `contracts/schema.sql:34-37`；`migrations/0001_initial.sql:34-37` |
| C2 | `cli.scan`/`cli.list`/`cli.register` 已注册并在 `lib.rs` COMMANDS[82]、daemon 分发、ACL 中可见 | **PASS** | NOT_TESTED | `lib.rs:919-955,2990-3012,3941-3942,4010`；`daemon.rs:1748,1838,3457`；`permissions/system-ipc.toml:58,63,403`；`build.rs:213-214,282` |
| C3 | S1 `Discovered` 映射有真实写入路径（`upsert_cli` 写 `discovered`） | **PASS** | NOT_TESTED | `discovery.rs:776-820` |
| C4 | S2 `Identified` 的版本字段缺写入与 IPC 暴露 | **FAIL** | NOT_TESTED | `discovery.rs:789-815` 写 `normalized_version=NULL`；`ipc.schema.json:197-263` 无版本字段；`StartupCliPage.tsx:70` 版本固定 `"—"` |
| C5 | `discovery_state` 未进入 `$defs/CliInstallation` 与 `cli.list` 返回 | **FAIL** | NOT_TESTED | `ipc.schema.json:197-263`；`discovery.rs:318-350`；对比事件 `ipc.schema.json:2927-2953` 含该列 |
| C6 | S3 `Connected` 无连接/握手字段与探测实现 | **UNSUPPORTED** | NOT_TESTED | 四列及 `cli_installations` 无 `connected` 类列；`runner.rs:300-340` 仅 `--version` 探针 |
| C7 | S4 `Capability Detected` 无能力协商实现 | **UNSUPPORTED** | NOT_TESTED | `discovery.rs:789` 写 `capability_snapshot_json='{}'`；`f3_capabilities.rs:491-512` 为硬编码 `'{"acp": true}'`；`catalog.rs` 无能力协商 |
| C8 | S5 `Verified`（Host×OS×版本实测证据）无字段、无写入、无证据引用 | **UNSUPPORTED** | NOT_TESTED | `cli_installations` 无证据/verified 列；总纲 §14.3 L612 明确无真实证据须 `NOT_TESTED` |
| C9 | S6 `Executable` 的策略许可与认证门不一致 | **FAIL** | NOT_TESTED | `v2_launch.rs:750` 忽略 `auth_state`/策略；`StartupCliPage.tsx:79` 忽略 `health_state`/`auth_state`；`state-machine.ts:146` 与 `v2_launch.rs:750` 口径不同 |
| C10 | `auth_state` 无扫描写入/认证探测；`ON CONFLICT` 不更新 | **FAIL** | NOT_TESTED | `discovery.rs:789-815` 插入 `'unknown'` 且不更新；仅 `f3_capabilities.rs:505-507` 硬编码 `'valid'` |
| C11 | `adapter_state` 扫描路径恒为 `unsupported` | **FAIL** | NOT_TESTED | `catalog.rs:40-174,282-287` 全 `Unsupported`；`classify.rs:190-191`；`provider.rs:148` 注释「Discovery never claims an adapter」 |
| C12 | `health_state` 仅覆盖 7 种已知 CLI 的 `--version` 探针，其余 `unknown` | **FAIL** | NOT_TESTED | `runner.rs:292-340`；`discovery.rs:652-656` |
| C13 | 四列负态枚举（`missing`/`unsupported`/`duplicate`、`expired`/`failed`、`error`）无扫描写入路径 | **FAIL** | NOT_TESTED | `schema.sql:34-37` 允许但 `upsert_cli`/`classify.rs` 只产出 `discovered` 与 `unsupported`（后者落 `agent_client_apps`） |
| C14 | `cli.installation.changed` 事件已声明但无运行时 emit 点 | **FAIL** | NOT_TESTED | `contracts/events.yaml:49-51`；`ipc.schema.json:2927-2953`；`discovery.rs:47-49` 仅 3 个 `cli.scan.*` 事件 |
| C15 | 契约 `cli.*` 7 命令中 4 条未实现（`cli.addPath`/`cli.enable`/`cli.get`/`cli.healthCheck`） | **FAIL** | NOT_TESTED | `contracts/commands.yaml:98-127,811-815`；`lib.rs:3941-3942,4010`；`ipc.ts:28-30` |
| C16 | 未知客户端保留发现记录不静默丢弃 | **PASS** | NOT_TESTED | `classify.rs:186-193,220-230`；`contracts/schema.sql:50-62,68-85`（`cli_scan_candidates`、`agent_client_apps.unclassified`） |
| C17 | 判定优先级 P0–P6 与六态枚举未在代码/契约中落地 | **UNSUPPORTED** | NOT_TESTED | 全仓无 `six_state`/`Discovered→Executable` 状态机；总纲 L229 六态仅为目标口径 |
| C18 | 冻结边界核查：本次未改契约/迁移/守卫/CI/规则/git/线上文档 | **PASS** | NOT_TESTED | `git status --short` 为空，HEAD `fe57c26b` |

### 4.2 运行时行为（与静态清单分离）

| # | 运行时项 | 静态清单 | 运行时行为 | 说明 |
|-|-|-|-|-|
| R1 | `cli.scan` 真机扫描本机 CLI 并写四列 | PASS | **NOT_TESTED** | 本卡未运行桌面/Daemon 与真实 CLI |
| R2 | `cli.list` 真机返回四列中的三列 | PASS | **NOT_TESTED** | 未执行真机 IPC |
| R3 | `cli.register` 手动注册与四列真值 | PASS | **NOT_TESTED** | 未执行真机 IPC；声明值未经探测 |
| R4 | `--version` 探针在真实 Host×OS×版本上的健康读数 | FAIL | **NOT_TESTED** | 总纲 §14.3 L612：未实测保持 NOT_TESTED |
| R5 | 认证、协议连接、能力协商、实测证据采集 | UNSUPPORTED | **NOT_TESTED** | 无对应运行时路径，亦无实测 |
| R6 | `cli.healthCheck` 单次健康检查 | UNSUPPORTED | **NOT_TESTED** | 契约有声明、无实现（详见 §5） |
| R7 | `cli.installation.changed` 事件 emit 与消费 | FAIL | **NOT_TESTED** | 无 emit 点 |
| R8 | 总纲 §5.1 / 附录 A L1149「启动扫描展示发现/识别/健康/可执行」 | UNSUPPORTED | **NOT_TESTED** | 六态未落地，真机演示未跑 |

### 4.3 差距清单（按阻断程度）

| 级别 | 差距 | 影响 | 依据 |
|-|-|-|-|
| **P0** | 六态无显式状态字段与单调判定状态机；S3–S5 所需连接/能力/实测证据字段全缺 | 无法实现总纲 L229、`I2-R05` 六态映射与附录 A L1149 | 01 §3.5/§14；§4.1 C6/C7/C8/C17 |
| **P0** | `cli.healthCheck` 契约有、实现全链路无 | 无法单条刷新健康/认证/适配器状态，无法兑现总纲 §5.1 L314 增量健康检查 | §4.1 C15；详见 §5 |
| **P0** | `adapter_state` 扫描路径恒 `unsupported`、`auth_state` 恒 `unknown`、能力快照恒 `{}` | 扫描产出的 CLI 永远停在 S1/S2，无法达 S3–S6 | `catalog.rs:40-174`；`discovery.rs:789-815` |
| **P1** | `discovery_state` 不进 `CliInstallation` IPC 与 `cli.list`；版本字段缺失 | 前端无法按总纲展示「识别/版本/发现」口径 | `ipc.schema.json:197-263`；`discovery.rs:318-350`；`StartupCliPage.tsx:70` |
| **P1** | 可执行判定三方口径不一致（`v2_launch.rs` / `StartupCliPage` / `state-machine.ts`），缺认证与策略门 | S6 判定不可信，`enabled=false`/`auth_state` 风险 | `v2_launch.rs:750`；`StartupCliPage.tsx:79`；`state-machine.ts:146` |
| **P1** | `cli.register` 无探测即写 `healthy/valid/available` 与 `{"acp":true}` | 静态声明冒充实测，破坏冲突消解规则 4 | `f3_capabilities.rs:491-512` |
| **P2** | `cli.installation.changed` 无 emit；4 条 `cli.*` 命令未实现；负态枚举无写入路径 | 诊断与运维能力不足，异常态不可观测 | §4.1 C13/C14/C15 |
| **P2** | `agent_client_apps` 与 `cli_installations` 状态枚举不一致；`provider.rs` Rust 枚举含未被 CLI 表接受的 token | 映射实现易错配 | `schema.sql:34-37,73-74`；`provider.rs:126-168` |

---

## 5. `cli.healthCheck` 缺口说明

| 维度 | 事实 | 证据 |
|-|-|-|
| 契约声明 | `cli.healthCheck`：`mutating: true`、`idempotency_required: true`、`params_schema: CliHealthRequest`、`result_schema: CliInstallation` | `contracts/commands.yaml:113-117` |
| 请求 schema | `CliHealthRequest` 必填 `installation_id` + `idempotency_key`，`additionalProperties: false` | `contracts/ipc.schema.json:629-640` |
| IPC crate 白名单 | `IpcMethod::CliHealthCheck` 仅用于 `maestro-ipc` scaffold 的 2 方法 allow-list 与网关单测 | `src-tauri/crates/maestro-ipc/src/lib.rs:41,77,85`；`tests/gateway.rs:39,160,186`；`client.rs:130`；`envelope.rs:218` |
| Tauri 命令层 | **无** `#[command(rename = "cli.healthCheck")]`；`COMMANDS: [&str; 82]` 仅 `cli.scan`、`cli.list`、`cli.register` | `src-tauri/desktop/src/lib.rs:919-955,2990-3012,3940-4010` |
| Daemon 分发 | **无** `"cli.healthCheck"` 分支（仅 `cli.scan` 1748、`cli.list` 1838、`cli.register` 3457） | `src-tauri/desktop/src/daemon.rs:1748,1838,3457` |
| ACL / 构建锚定 | `system-ipc.toml` 与 `build.rs` 仅允许 `cli.scan`/`cli.list`/`cli.register` | `permissions/system-ipc.toml:58,63,403`；`build.rs:213-214,282` |
| 前端 | `call()` 白名单仅 3 个方法，无 healthCheck 封装 | `src/src/shared/api/ipc.ts:28-30,3687,3706,4707` |
| 现状盘点口径 | 「`cli.*` 7 命令；四列↔六态映射表待出（I0 补测）；`cli.healthCheck` 未实现」 | 线上「00 现状盘点」§3 L46 |
| 目标验收口径 | `I2-R05` / `I2-T05`：「`cli.healthCheck` 落地」「未知客户端保留发现记录，不靠白名单丢弃」 | 对齐稿 §2.3 `I2-R05`、§3.3 `I2-T05` |
| 五态标注 | 静态清单：**UNSUPPORTED**（契约有声明、全链路无实现）；运行时：**NOT_TESTED** | 本卡仅静态核对 |

**缺口后果**：目前只能通过 `cli.scan` 全量扫描刷新 `health_state`（`--version` 探针，7 种已知 CLI），无法对单个 `installation_id` 做按需健康检查、认证刷新或适配器复探；因此总纲 §5.1 L314「后续启动执行增量扫描和健康检查」与六态动态升降级均无法闭环。

---

## 6. 对 `I2-R05` / `DP-01` / `DP-02` 的输入结论

### 6.1 对 `I2-R05`（及 `I2-T05`）的输入

1. **先落地 `cli.healthCheck` 全链路**：按 `.rules/engineering.md` §2.1「契约先行 + 三处同步 + 四版本载体一致 + additive-only」补 `lib.rs` 命令注册、daemon 分发、ACL（`system-ipc.toml`/`capabilities`/`build.rs`）、前端 `ipc.ts` 白名单与封装；契约已声明 `CliHealthRequest`/`CliInstallation`（`commands.yaml:113-117`、`ipc.schema.json:629-640`），故增量重点在实现与显式证据字段，不动冻结计数。
2. **六态显式化（additive-only）**：新增迁移补 `six_state`（或 `verification_state`/`evidence_ref_json`/`connected_at`/`capability_state`/`policy_allowed` 等列）与对应 `CliInstallation` IPC 字段、事件字段；实现 P0–P6 单调判定函数并加活守卫校验，禁止 `cli.register` 声明值直接升级到 S3–S6。
3. **补齐探测链**：认证探测（真实 Host Profile 认证，总纲 L610）、Adapter `initialize` 与能力协商（`catalog.rs` 现有 14 签名均需从 `Unsupported` 升级路径）、Host×OS×版本实测证据记录与 `NOT_TESTED` 默认口径（总纲 L612）。
4. **保留未知客户端**：`unclassified`/`unsupported`/`duplicate`/`missing` 与失败候选须留在 `cli_scan_candidates`/`agent_client_apps` 并按「未知/待适配」展示，不靠白名单丢弃。
5. **并行修 P1 不对称**：`discovery_state` 与版本字段进入 `CliInstallation` 与 `cli.list`；统一 `v2_launch.rs`、`StartupCliPage.tsx`、`state-machine.ts` 的可执行判定口径；补 `cli.installation.changed` emit。
6. **验证与门禁**：`I2-T05` 依赖 `I0-T03`（对齐稿 §3.3），整体受 **`DP-02`** 方案包独立审核门禁约束，未 `APPROVE` 不得开工实现；真机证据须由独立 Client Verifier 产出并绑定新 HEAD SHA。

### 6.2 对 `DP-01`（统一工作空间与导航替换）的输入

- 总纲 §5.1 L312-318 与 P00（L424）要求启动首屏展示 CLI 资源状态；`prototype/web/src/pages/Runtime.jsx:15,33,83-105` 为**纯前端 mock**（`CLI_ROWS` 的「已验证/待验证」见 `prototype/web/src/data/index.js:132-137`），仅作信息架构参照，**不得当作现状**（总纲导入说明、`.rules/prototype.md`）。
- 现有生产页 `StartupCliPage.tsx:67-93` 与 `state-machine.ts:143-160` 只提供 name/path/version(`"—"`)/source/capabilities/health/assignable 与 discovered/available/abnormal 三类计数；`CHANGELOG.md:152` 记载表格隐藏 `assignable!=="yes"` 行。与总纲「发现/识别/连接/能力已验证/当前可执行」五类计数及「认证状态/最近检查时间」列存在显式差距。
- `DP-01` 需在 `I1-T01` 四方页面映射中确定 P00 → 新原型 8 页（Runtime / Overview）的并入方案，并定义六态计数口径与「未知客户端保留可见」的 UI 规则，禁止把 mock 标签映射为真实状态。

### 6.3 对 `DP-02`（组织架构与 AI 员工体系）的输入

- **领域边界**：CLI 六态属本机执行资源目录，与 Employee Profile 解耦（总纲 L128,L152,L209；对齐稿 `I2-R02`「员工档案不绑定 CLI」）；CLI 只在 Node Task Ready → Task Assignment Prepared 时选择，Prepared 可调整、Locked 后不可原地覆盖（总纲 L231-232,L381-383；附录 A L1159）。
- **状态机输入**：把 §3.2 P0–P6 优先级、§3.3 六条冲突消解规则写入 `DP-02` 的执行资源状态机章节；明确「静态声明 ≠ 实测」「Mock ≠ 真实 Host 证据」「未测 = NOT_TESTED」三条硬约束。
- **契约与迁移输入**：`cli.healthCheck` 与未知客户端保留均属 `I2-R05`，须在 `DP-02` 中给出 additive-only 迁移、契约三处同步、四版本载体一致与 ACL/守卫增量清单；不修改已应用迁移（0007 冻结、0008 一次性补齐）、不删空转表（`.rules/engineering.md` §1-2）。
- **依赖链**：`I0-T03`（本卡）→ `I2-T05`（`I2-R05`）→ `I4-T04` Assignment 运行时与 `I4-T06` 执行资源分配面板（对齐稿 §3.3、§3.5）；`DP-02` 未 `APPROVE` 前不得开工。

---

## 7. 核查方法与关键证据锚点

| 项 | 内容 |
|-|-|
| HEAD 绑定 | `cd /Users/xuesh/www/Maestro && git rev-parse HEAD` → `fe57c26bc36425558eb29783ad268edbfaa82316`；`git status --short` 为空 |
| 线上文档 | `lark-cli docs +fetch --doc R8PDdGdwzoz8YVx7PcYcRPSbnTT --doc-format markdown`（01，`revision_id=5`）；`OKENdwrRHopVlkxgX3ocWEJLnNe`（00，`revision_id=3`）；`MiC9dQW41oChI5xW9gwcZjmknWf`（02，`revision_id=6`）；`S2ZDwsma8ig2FGkXn4XcrdGJnpd`（对齐稿，`revision_id=23`） |
| 契约/迁移 | `contracts/schema.sql:21-85,1605`；`migrations/0001_initial.sql:21-47`；`migrations/0003_v1_2_to_v1_3.sql:12-18`；`migrations/0008_v1_7_to_v1_8.sql:21-22`；`contracts/commands.yaml:1,98-127,811-815`；`contracts/events.yaml:49-59`；`contracts/ipc.schema.json:197-263,585-640,2927-2953,7043-7070` |
| 后端 | `src-tauri/desktop/src/discovery.rs:47-49,78-360,607-656,693-740,776-820`；`f3_capabilities.rs:485-515`；`lib.rs:769-771,828-846,919-955,2990-3012,3940-4010`；`daemon.rs:1748,1838,3457`；`v2_launch.rs:713-765`；`build.rs:213-214,282`；`permissions/system-ipc.toml:58,63,403`；`maestro-application/src/discovery/provider.rs:126-168`；`catalog.rs:1-10,40-174,282-287`；`classify.rs:175-230`；`maestro-daemon/src/discovery/runner.rs:258-260,292-340`；`maestro-ipc/src/lib.rs:41,77,85` |
| 前端/原型 | `src/src/shared/api/ipc.ts:28-30,2239-2255,2298-2310,2389-2400,3687-3715,4707`；`features/startup-cli/StartupCliPage.tsx:67-93`；`features/startup-cli/state-machine.ts:143-160`；`features/launch/LaunchWorkspacePage.tsx:372,487,748`；`prototype/web/src/pages/Runtime.jsx:15,33,83-105`；`prototype/web/src/data/index.js:132-137` |
| 规则 | `.rules/README.md`（现行项目指令 1–6）；`.rules/engineering.md` §1-3、§5；`.rules/online-docs.md` §1-2 |

> **诚实性声明**：本文为 HEAD `fe57c26b` 的静态清单与映射表，不含任何真机/运行时 PASS 结论；所有运行时行为均标 `NOT_TESTED`，等待主 agent 另派独立 Reviewer 复核与独立 Client Verifier 实测。
