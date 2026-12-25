# PROJECT_BOOTSTRAP Orchestration Run Ledger

- Iteration: PROJECT_BOOTSTRAP
- Plan Commit: b957b746fec9e824eacf86b22d332c1d18b2d011（`feat: update docs`, 2026-12-05）
- Orchestrator Machine Alias: dev-machine-a
- Controller Role: project_orchestrator
- Task Pool: A=`[TASK-I1.1-001, 003, 005, 006, 010, 011, 013]`（42 SP）/ B=`[TASK-I1.1-002, 004, 007, 008, 009, 012, 014]`（36 SP）（I1.1 Kickoff D-K4，已写入 `bootstrap-assignments.yaml`）
- Runtime Subagent Mode: native_subagent
- Max Parallel Subagents: 4（机 A）/ 3（机 B）
- Last Sync SHA: f932e6777f624fbdb27200a6fbdcb866f3b64ad9（Kickoff 状态 PR 的基线 main；该 PR 合并 SHA 见 PR 记录）
- Updated At: 2026-12-06
- Status: **I1.1 KICKOFF** — `bootstrap_status=complete`、`active_iteration=I1.1`、`active_iteration_status=kickoff`；14 项任务 `status=ready`、`claimed=0`、`completed=0`；双池已写入，首发任务为 `TASK-I1.1-001`（唯一 L1）。迭代记录：`iterations/I1.1-session.md`。
  - 上一阶段（已收口）：**I0.1 COMPLETE** — 9/9 completed；Exit Gate 在 `2ba1b2f` exit 0；记录：`iterations/I0.1-orchestration-session.md`。
  - 历史状态（已作废）：`BLOCKED_COLLABORATION_PROTOCOL_UNVERIFIED`（D-3 时期），已被 D-7 go-live 与 I0.1 收口取代。

> 本 Ledger 记录 PROJECT_BOOTSTRAP 阶段的机器事实、三项审计结论与待维护者决策项。
> 完整报告：基线 `/tmp/maestro-audit/baseline-audit-report.md`；Git Hosting `/tmp/maestro-audit/git-hosting-audit-report.md`；运行时探针 `/tmp/maestro-runtime-probe/20261205T053159Z/`。
> 不含任何 token、密钥或环境变量转储。

## Runtime Probe

探针目录：`/tmp/maestro-runtime-probe/20261205T053159Z`；两个独立子代理分别在 `wt-a/probe-a`、`wt-b/probe-b` 内作业，均以 `result.json` 交付结构化结果。

| Capability | 验证过程（Procedure） | Result | Evidence |
|---|---|---|---|
| spawn | 主 Agent 在同一会话内启动 2 个 native 子代理（probe A/B），各自完成委派任务 | PASS | `wt-a/probe-a/result.json`, `wt-b/probe-b/result.json` |
| wait_or_join | 主 Agent 等待两个子代理结束并读取其结构化结果，未轮询丢失 | PASS | 同上（finished_at_utc 2026-12-05T05:32:21Z） |
| independent_session | 子代理自报无前序对话上下文（A：fresh subagent），身份 token 互不可见（`other_tokens_known: []`） | PASS | `wt-a/probe-a/result.json` → `session_self_report` |
| pass_scoped_context | 每个子代理只收到其 scope 路径 + 单条任务指令，未收到对方的 scope | PASS | 两份 `result.json` 的 `assigned_scope` 互斥 |
| capture_structured_result | 子代理按约定写出 `result.json`（机器可解析 JSON），主 Agent 成功解析 | PASS | `result.json` 内容结构完整 |
| isolated_worktree | 两个子代理分别在 `wt-a`、`wt-b` 独立 worktree 作业，互不覆盖 | PASS | 探针目录树：`wt-a/docs/*`、`wt-b/docs/*` |
| controller_continuation | 子代理返回后主 Agent 继续调度并汇总，会话未中断 | PASS | 本 Ledger 由主 Agent 在子代理返回后产出 |

**诚实记录（限制）：** 文件系统写入隔离 **并非** 由 OS 沙箱强制。子代理 A 向子代理 B 的 worktree 做 canary 跨 scope 写入 **成功（exit 0）**；仅目录删除被拒（`Operation not permitted`，exit 1）。因此隔离依赖"每子代理显式独立 worktree + scope 指令"，并由事后检查（post-hoc inspection）验证，不是内核级强制。此外子代理继承父 cwd（`/Users/xuesh/www/Maestro`），故 worktree 路径必须在指令中显式传入，不能依赖 cwd 推导。

## 审计一：基线审计（Baseline Audit）

- 结论：**17 个套件 15 PASS / 2 FAIL**；引用完整性 PASS（实质断链 0）；中文编码 PASS（0 mojibake）。
- 工作目录：`docs/`；解释器 `python3`（Python 3.13.12）。

| Command | Exit | Verdict |
|---|---|---|
| `python3 tests/test_task_readiness.py` | 0 | PASS |
| `python3 tests/test_document_contracts.py` | 0 | PASS |
| `python3 tests/test_doc_encoding.py` | 1 | **FAIL**（未跟踪的 `docs/.DS_Store` 非 UTF-8；测试未跳过 gitignore 产物） |
| `python3 tests/test_i2_contracts.py` | 0 | PASS |
| `python3 tests/test_project_launch_gates.py` | 0 | PASS |
| `python3 tests/test_agent_orchestration_contracts.py` | 0 | PASS |
| `python3 tests/test_bootstrap_assignments.py` | 0 | PASS |
| `python3 tests/test_schema_invariants.py` | 0 | PASS |
| `python3 tests/test_client_validation_contracts.py` | 0 | PASS |
| `python3 tests/test_git_collaboration_contract.py` | 0 | PASS |
| `python3 tests/test_main_branch_claim_protocol.py` | 0 | PASS |
| `python3 tests/test_hosting_profile.py` | 0 | PASS |
| `python3 tests/test_i0_1_evidence.py` | 1 | **FAIL（预期）**：I0.1 evidence 尚未产出 |
| `python3 tests/test_git_ref_cas.py`（附加） | 0 | PASS |
| `python3 tests/test_migration_v1_1_to_v1_2.py`（附加） | 0 | PASS |
| `python3 tests/test_migration_v1_2_to_v1_3.py`（附加） | 0 | PASS |
| `python3 tests/test_migration_v1_3_to_v1_4.py`（附加） | 0 | PASS |

版本漂移（审计发现，本次已修 1、2）：`AGENT_EXECUTION_GUIDE.md:3` V1.9.2 → V1.10.0（已修）；`project-bootstrap.yaml:3` 1.9.0 → 1.10.0（已修）；`contracts/schema.sql:8` `schema_version` 1.3.0 vs MANIFEST 1.4.0（**未修，超出本轮授权**）。

## 审计二：Git Hosting 审计

- 结论：**BLOCKED**。无法在现有托管状态下启用 claim 协议。
- 事实：repo PUBLIC；main 未保护（`rulesets=[]`，classic protection 404）；0 workflow（Actions 已启用）；`delete_branch_on_merge=false`；仅 1 个人类账号、无 bot/deploy key；token 缺 `workflow` scope；`gh` 以 ADMIN 认证。
- 13 个 merge gate：4 项今天可机器验证（#10/11/12/13），3 项部分可验（#5/6/7），6 项 aspirational，其中 #1/#3/#8 结构性不可满足（单账号禁自我批准；纯文档包无 E2E/真实客户端对象）。
- 关键结论：`main_branch_fast_forward_cas` 需第二身份，单身份下不可能；`test_hosting_profile.py` 当前强制 `cas_verified=true`，使 `serialized_main_update_pr` 也无法诚实启用（D2 待决策）。

## 环境事实（dev-machine-a）

| 项 | 值 |
|---|---|
| OS / Arch | macOS 26.6.2, Intel x86_64（MacBookPro16,1, i7-9750H, 12 core, 16 GiB） |
| git | 2.50.1 |
| node / npm / corepack | v22.23.4 / 10.9.9 / 0.36.0 |
| pnpm | 不在 PATH；`corepack pnpm --version` = 12.5.1 |
| rust | rustc/cargo 1.98.1；rustup 1.29.1（仅 x86_64-apple-darwin） |
| Xcode | 26.5 |
| python3 | 存在（含 PyYAML、jsonschema） |
| gh | 2.x，已认证为 repo owner（ADMIN，scopes gist/read:org/repo） |
| Agent runtime | WorkBuddy 5.12.3，native subagent 模式 |
| 既有安装 | `/Applications/Maestro.app` 已占用 bundle id `com.maestro.desktop` |

**MISSING：** pnpm（PATH）、tauri-cli、aarch64-apple-darwin target、go、cmake、pkg-config、Homebrew、pytest、yarn、codesigning identity、**任意 Agent CLI**（claude/codex/cursor-agent/gemini/qwen/opencode/aider/crush 全无，无 ACP-capable 二进制）。

## 维护者决策项状态（Maintainer Decision Matrix，更新于 2026-12-05）

| ID | 决策 | 当前状态 | 一句话理由 | 阻塞对象 |
|---|---|---|---|---|
| M-1 | 仓库可见性（PUBLIC → PRIVATE?） | **ACCEPTED-RISK**（D-2） | 维护者决定继续 PUBLIC，把"全部文档公开可读"作为已接受残余风险；隐私门禁**未**被满足 | 安全合规、能否公开协作 |
| M-2 | CI + `workflow` scope（`gh auth refresh -s workflow`） | **DEFERRED**（D-3，"暂不做"） | 不建 CI，token 仍无 `workflow` scope，required-check 类门禁无机器证据 | Gate 2/5/9 等 required-check 类门禁 |
| M-3 | 分支保护策略（PR 必需 + enforce_admins + 0 approvals） | **DEFERRED**（D-3，"暂不做"） | main 仍无任何保护（`rulesets=[]`），claim 前置条件不变 | 协议 §10、Gate 1/6 |
| M-4 | 机 B 的 machine_alias（预期领 TASK-I0.1-002/007） | **PENDING**（D-5） | 仍未提供，任务池保持空，计划分区未获批准 | 双机 assignment 完整性与池互斥 |
| M-5 | Agent CLI / ACP 目标 host 与凭据 | **RESOLVED-BY-MAINTAINER**（D-4，经 D-6 修订） | 目标 host 定为 WorkBuddy Code CLI（`codebuddy`）；D-6 修订为 003 保持 DSH 且在机 B 执行、004 在机 A 使用 `codebuddy --acp`，不再需要改写 003 的标题/AC | 独立 CLI 进程模式的 I0.1 ACP Spike |
| M-6 | D2：`test_hosting_profile.py` 的 `cas_verified` 语义（改为仅在 `main_branch_fast_forward_cas` 时强制）vs 保持现状 | **PENDING** | 本会话未决议，`serialized_main_update_pr` 仍不能诚实启用 | `serialized_main_update_pr` 能否诚实启用 |

## Maintainer Decisions (2026-12-05)

维护者在本会话就上述矩阵作出的正式决策，编号 D-1～D-6。以下内容为本阶段的权威记录；与旧表述冲突时以本节为准。

### D-1 合并 PR #4 并继续（已批准）

- 决定：合并 PR #4（`bootstrap/project-init`）后继续 PROJECT_BOOTSTRAP。
- 执行边界：合并由维护者本人执行；本 Steward 会话**不合并**、不改仓库设置，仅把本会话证据以新提交追加到同一 PR。在该提交合入前，PR #4 保持 open。

### D-2 仓库保持 PUBLIC（ACCEPTED RISK，非"已解决"）

- 决定：仓库可见性维持 PUBLIC。
- 这是**维护者已接受的风险**，不是已关闭的门禁：所有产品需求、架构文档、任务卡与风险登记对公众可读；任何既往的公开暴露须视为**已披露**（already disclosed），后续按"已公开"处理其影响。
- 隐私门禁**未被满足**；不得在任何产物中声称隐私合规、隐私已处理或该项已关闭。

### D-3 CI 与分支保护暂缓（DEFERRED，"暂不做"）

- 决定：暂不搭建 CI、暂不开启 main 分支保护。
- 直接后果（不可软化）：
  - `docs/.maestro/collaboration.yaml` 保持 `collaboration_enabled: false` / `claim_mode: disabled`；
  - DOC-045 的 claim 状态机无法被真实演练（无 required checks、无保护分支，且单身份下 writer≡reviewer≡merger）；
  - 因此**任何任务都不得被领取**，不得创建任务功能分支或 worktree，I0.1 **不能**开；
  - 控制器停在本 Ledger 头部记录的 `BLOCKED_COLLABORATION_PROTOCOL_UNVERIFIED`，直到 (a) 完成。

### D-4 I0.1 ACP Spike 的目标 Agent Host = WorkBuddy Code CLI（非 DSH）

- 本机实测（dev-machine-a）：`codebuddy` **不在 PATH**；`~/.codebuddy`、`~/.npm-global`、`~/.local` 下无任何 `codebuddy*` 二进制；仅残留运行时状态 `~/.codebuddy/{diagnostics,logs/memwatch}`（末次日志活动 2026-12-03）。
- 上游能力（文档化，非本机实测）：`codebuddy --acp` 默认以 **stdio NDJSON** 启动 ACP server，`--acp-transport streamable-http` 为替代传输；另有 `codebuddy agents --json`、`codebuddy -p`、`codebuddy -r <id>`、`codebuddy daemon start|stop|status`。
  来源：<https://www.workbuddy.cn/docs/cli/acp>、<https://www.workbuddy.cn/docs/cli/cli-reference>。
- 影响：TASK-I0.1-003 现有表述（"DSH CLI 安装与启动命令探测" + "DSH Host Profile"）已与所选 host 不匹配，**须先完成 D2 卡修订**（标题、交付物、AC 措辞）才可执行。
- 建议修订意图：标题 "WorkBuddy Code CLI（`codebuddy`）安装与 ACP 启动命令探测"；交付物 "WorkBuddy Host Profile 原始脱敏记录（binary 路径/版本/`--acp` stdio 约定/退出码/fingerprint）"。
- 本轮**未**修改任务卡与 `tasks/tasks.yaml`；修订待 D2 审批后由对应任务执行。
- **D-6（2026-12-05）取代本条的建议修订意图**：003 的标题、交付物与 AC 保持 DSH 不变，改为在机 B 执行；机 A 的 ACP 验证由 004 使用 `codebuddy --acp` 完成。详见 D-6。

### D-5 机 B machine_alias 仍未提供（PENDING）

- 结果：`bootstrap-assignments.yaml` 的 `assignments` 保持 `[]`，任务池为空；计划分区（A=001,003,004,005,006,008 / B=002,007）**仍未获批准**（该临时分区已由 D-6 取代，见下）。
- 既有跨池依赖继续成立：001(A) → 002/007(B)，002/007(B) → 008(A)；分区一旦批准须保证这些跨池顺序。

### D-6 I0.1 按机器拆分 Host 验证（D2 基线变更，维护者 2026-12-05 批准）

- 维护者指令（2026-12-05）：DSH 安装在**另一台机器（机 B）**；WorkBuddy Code CLI 属于**本机（机 A）**。I0.1 必须"在真正装有该 host 的机器上"分别验证，不得跨机器代跑或代记证据。
- 由此产生的拆分：
  - **TASK-I0.1-003** 在**机 B** 执行，title / 验收条件 / test_ids / client 场景 ID / 交付物名称均保持原样（仍为 DSH CLI 与 DSH Host Profile）。机 A 没有 DSH，不得执行或编造该证据；交付物必须是机 B 上记录的 DSH Host Profile。该任务**不探测 WorkBuddy Code CLI**（已写入 `implementation_steps`）。
  - **TASK-I0.1-004** 在**机 A** 执行，参考 host 为 **WorkBuddy Code CLI**，以 `codebuddy --acp` 启动（ACP over stdio NDJSON 为默认；备选 `--acp-transport streamable-http`，另有 `codebuddy agents --json`、`codebuddy daemon start|stop|status` 可作佐证）。
- **依赖图增量**：删除边 `003 → 004`；TASK-I0.1-004 的 `depends_on` 由 `["TASK-I0.1-001", "TASK-I0.1-003"]` 改为 `["TASK-I0.1-001"]`。TASK-I0.1-003 的 DSH Host Profile 降级为 004 的**比较输入**：执行时若尚未产出，只把"缺失的比较"记为 deferred 结论，不阻塞协商 Spike。
- 理由：两台机器可并行推进；机 A 的协商 Spike 只需一个**真实** host（WorkBuddy Code CLI）即可完成 initialize 与能力探测，没有必要等待机 B 的 DSH 探测。原依赖把"等待另一台机器的结果"误设为前置，反而制造了一个跨机器串行瓶颈。
- **任务池建议（取代 D-5 的临时分区）**：机 A `["TASK-I0.1-001", "TASK-I0.1-004", "TASK-I0.1-005", "TASK-I0.1-006", "TASK-I0.1-008"]`；机 B `["TASK-I0.1-002", "TASK-I0.1-003", "TASK-I0.1-007"]`。
- 该建议**仍不得写入** `bootstrap-assignments.yaml`：基线套件 `tests/test_bootstrap_assignments.py`（`assignments == []`）与 `tests/test_agent_orchestration_contracts.py` 在 Kickoff/DoR 批准前强制空池。这正是上一会话试图为临时池放宽、随后被回退的**同一契约**（见下方"修正轮"与 F-03）——本轮继续按原样遵守，不因"已有新分区"而放松。
- `bootstrap-assignments.yaml` 顶部注释里的旧分区（A=001,003,004,005,006,008 / B=002,007）随之过时；本轮授权范围为"不得修改该文件"，故仅在此记录，待池可写入时一并修正。
- 跨池顺序在新分区下依然成立：001(A) → 002/007(B)；002/007(B) → 008(A)；003(B) 与 004(A) 各自只依赖 001(A)，可并行。


### D-7 I0.1 全量放开（serialized_main_update_pr；维护者 2026-12-05 批准）

- 决定：维护者明确指示"全量放开 I0.1"。`docs/.maestro/collaboration.yaml` 由 `collaboration_enabled: false` / `claim_mode: disabled` 翻为 **`collaboration_enabled: true` / `claim_mode: serialized_main_update_pr`**，并写入 `hosting_profile`（`provider: github`、`repository: xueshuaihui/Maestro`、`default_branch: main`、`state_write_path: serialized_main_update_pr`、`cas_verified: false`、`maintainer_approval_ref: "2026-12-05 maintainer go-live decision (I0.1, serialized mode)"`）。
- 该决定**取代** D-3 中"`collaboration_enabled` 保持 false、任何任务不得领取"的那一段；D-3 关于 **CI 与 main 分支保护 DEFERRED** 的结论**不变**（仍未搭建，仍无 required checks）。
- 被接受、未被解决的四项限制（写进 `hosting_profile.limitations`）：
  1. main 未受保护（`rulesets=[]`）；
  2. 仓库内无 CI / required status checks；
  3. 单一人类账号拥有仓库，不存在独立审批人，writer ≡ reviewer ≡ merger；
  4. 因此任务状态写入是**流程强制**（serialized Main State Update PR + 在 `origin/main` 上复核结果），**不是权限强制**。任何"协议已被服务端强制隔离"的表述均为错误。
- `main_branch_fast_forward_cas` 在单账号托管下仍不可实现，故 `hosting_profile.cas_verified` 必须为 `false`（fail-closed）。守卫已改为"仅在 CAS 模式下要求 `cas_verified: true`，serialized 模式下**必须为 false**"。

### Go-Live（2026-12-05，D-7）：三处守卫更新 + 两处新发现

原"三处守卫硬编码 disabled 状态"（会话二记为 D2 待决策）已按 D-7 改写。改写保留原意图（**绝不允许未验证/未定义的启用**），不再放宽为"只要是 false 就过"：

| # | 文件:行 | 改前 | 改后（新意图） |
|---|---|---|---|
| 1 | `docs/tests/test_hosting_profile.py:14`（`check_hosting_gate`） | `:9` 无条件 `assert cfg['collaboration_enabled'] is False and cfg['claim_mode']=='disabled'`；`:13` 只要有 profile 就要求 `cas_verified is True` | 改为**模式感知**的统一检查函数：禁用时仍要求 `claim_mode=='disabled'` 且 `hosting_profile is None`；启用时要求 `claim_mode ∈ {main_branch_fast_forward_cas, serialized_main_update_pr}`、profile 为 dict 且 `provider/default_branch/maintainer_approval_ref` 非空、`state_write_path == claim_mode`；CAS 模式要求 `cas_verified is True`，serialized 模式要求 `cas_verified is False`（fail-closed） |
| 2 | `docs/tests/test_bootstrap_assignments.py:29` | `:11` `assert assign['assignments']==[]` | 禁用时池必须为空；启用时必须有池，且**仍须**通过 `validate_global`（machine_alias 唯一、`task_id == task_pool[0]`、池内无重复、跨池 Task ID 全局唯一），并断言 `len(owners)==Σlen(pool)`。原有 3 条负例（重复 Task / 重复 alias / legacy pointer）**一字未改** |
| 3 | `docs/tests/test_agent_orchestration_contracts.py:53` | `:52` `assert assign["assignments"] == []` | 同上分流；启用分支就地校验 machine_alias 唯一、`task_id == task_pool[0]`、池内无重复、跨池 Task ID 唯一 |

守卫"是否仍然咬人"的证据（由同一 `check_hosting_gate` 评估，见测试输出）：

```
NEGATIVE-OK rejected: state_write_path != claim_mode -> hosting_profile.state_write_path must equal claim_mode
NEGATIVE-OK rejected: main_branch_fast_forward_cas with cas_verified: false -> CAS mode must be verified by a real provider test
NEGATIVE-OK rejected: blank maintainer_approval_ref -> hosting_profile.maintainer_approval_ref must be a non-empty string
```

**新发现（第 4 处守卫，本轮未获授权修改，构成未决门禁）**：`docs/tests/test_main_branch_claim_protocol.py` 同样硬编码了禁用状态，但不在此前认定的"三处"之内：

- `:16` `assert cfg['collaboration_enabled'] is False, 'real target Git Hosting concurrency validation has not been run in this document-only baseline'` → 启用后 **FAIL（exit 1）**；
- `:45` `assert all(t.get('status')=='ready_for_refinement' for t in tasks), 'fresh project must not silently open or claim tasks'` → 8 条 I0.1 置 `ready` 后同样会 **FAIL**。

本会话（会话五）的授权范围**只**包含上述三处改写（"the guard rewrites above are the exception and were explicitly ordered"），故当时**未**修改第 4 处；它被记为需一次独立 D2 的**未决门禁（D-8）**。**会话六已由维护者/Orchestrator 授权 D-8 并完成对齐，见下一节。**

### D-8 第 4 道守卫对齐（模式感知；2026-12-05 批准，属 D-7 go-live 同一决定的组成部分）

- 授权来源：Orchestrator 明确将 D-8 纳入同一 go-live 决定，并要求"每道守卫保留其原有保护意图"（each guard keeps its original protective intent）。
- 变更范围**仅**为 `docs/tests/test_main_branch_claim_protocol.py` 的两处守卫（外加 `docs/tasks/tasks.yaml` 头部注释与本节），未触碰 schema、配置、工作流或其它测试。

| # | 位置 | 改前 | 改后 |
|---|---|---|---|
| 1 | `docs/tests/test_main_branch_claim_protocol.py:16` | `assert cfg['collaboration_enabled'] is False, 'real target Git Hosting concurrency validation has not been run in this document-only baseline'` | 模式感知 `check_collaboration_gate()`：先读取并校验 `docs/.maestro/project-bootstrap.yaml`（plan 记录必须存在且合法），再按 `hosting_profile` 分流——禁用时要求 `claim_mode=='disabled'` 且 `hosting_profile is None`；启用时要求 `claim_mode ∈ {main_branch_fast_forward_cas, serialized_main_update_pr}`、profile 为 dict 且 `provider/default_branch/maintainer_approval_ref` 非空、`state_write_path == claim_mode`、CAS 模式 `cas_verified is True` / serialized 模式 `cas_verified is False`（fail-closed）。另保留 schema 负例：`collaboration_enabled: true` + `claim_mode: disabled` 必须被 collaboration schema 拒绝 |
| 2 | `docs/tests/test_main_branch_claim_protocol.py:45` | `assert all(t.get('status')=='ready_for_refinement' for t in tasks), 'fresh project must not silently open or claim tasks'` | 模式无关的 `check_no_silent_open()`：任何任务不得为 `claimed`/`completed`/`in_progress`；不得携带 `claim`/`claim_id`/`claim_epoch`/`completion` 键；状态必须 ⊆ `{ready_for_refinement, ready}`；**且每条 `status: ready` 的任务必须属于 `bootstrap-assignments.yaml` 当前被分配池的并集**。`:44` 的任务 ID 唯一性断言原样保留 |

- 为何仍保留原意图（原文引用）：
  - 守卫 1 原文 `'real target Git Hosting concurrency validation has not been run in this document-only baseline'` → 新语义仍是"**绝不允许未记录、模式不一致、无审批引用的启用**"：启用路径上 `claim_mode`、`state_write_path`、`cas_verified`、`maintainer_approval_ref` 逐项校验，serialized 模式必须显式否认 CAS（fail-closed），禁用路径仍要求自洽。放宽的只是"必须是 false"这一硬编码基线，**要求本身没有被削弱**。
  - 守卫 2 原文 `'fresh project must not silently open or claim tasks'` → "不得静默领取"的一半**保持绝对**；"不得开启"由**全量冻结**改为 **"开启 ⟺ 被分配到池"** 的硬绑定。一个无人被授权领取的任务被置 `ready` 依旧会被拒绝（负例 a 已证），因此原意图可执行。
- **新不变式（取代全量冻结）**：`task.status == 'ready'` ⟺ `task_id ∈ ⋃ task_pool`（当前 `bootstrap-assignments.yaml` 全部 `task_pool` 的并集，A=[001,004,005,006,008]，B=[002,003,007]，恰好覆盖 I0.1 全部 8 项）。含义：任何"被打开"的任务必然有唯一被授权的机器可以领取；反之池内任务在 DoR 放行前仍为 `ready_for_refinement`，池 ≠ 已打开、更 ≠ 已领取。
- 断言证明（负例，测试输出原文）：
  ```
  NEGATIVE-OK rejected: enabled + claim_mode: disabled -> collaboration schema requires an active claim mode
  NEGATIVE-OK rejected: ready task outside every pool -> task TASK-I0.1-999 is opened (status: ready) but assigned to no machine pool
  NEGATIVE-OK rejected: task carrying claim_id in a non-claimed status -> task TASK-I0.1-001 must not carry a pre-seeded claim_id
  NEGATIVE-OK rejected: task already claimed -> task TASK-I0.1-001 must not be silently claimed or completed
  NEGATIVE-OK rejected: serialized mode with cas_verified: true -> serialized mode must not claim CAS was verified (fail-closed)
  opened(ready)=8 all_in_a_pool=True
  ```
- 现状：`docs/tests/test_main_branch_claim_protocol.py` **exit 0**；全套件除 `test_i0_1_evidence.py`（预期 exit 1，008 证据尚未产出）外全部 exit 0。
- 未改（超出本轮授权，记录待修）：Ledger 头部 `Status: BLOCKED_COLLABORATION_PROTOCOL_UNVERIFIED` 与 `Task Pool: 空` 两行仍为 D-3/D-4 时期取值，`## Next Steps` 的 (a)(b)(e) 亦为 D-7 之前的解锁路径；三者均已被 D-7/D-8 取代，以本节为准。`docs/tests/README.md:65` 的措辞待修亦未改。

### D-9 生命周期词表对齐（`claimed` / `completed`；2026-12-05 Orchestrator 授权，会话七执行）

- **授权来源**：Orchestrator 明确授权 D-9「lifecycle vocabulary alignment」，并明确允许与 Claim 放在同一分支——因为在词表接受 `claimed` 之前，任何机器的 Claim 都无法被表示。
- **缺陷陈述（Defect）**：TASK-I0.1-001 的首次真实 Claim 暴露基线缺陷——**任务生命周期词表无法表示 DOC-045 的状态**：

| # | 位置 | 缺陷 | 后果 |
|---|---|---|---|
| 1 | `docs/tests/test_task_readiness.py:13` | 生命周期枚举 `{ready_for_refinement, ready, in_progress, blocked, done}` —— **没有 `claimed`，且用 `done` 代替 DOC-045 的 `completed`** | 合法的 `claimed` 任务直接 `AssertionError` |
| 2 | `docs/tests/test_task_readiness.py:23` | 要求卡片 `\| 状态 \|` 行等于生命周期值 | 补枚举后仍会因卡片行不一致失败 |
| 3 | `docs/tests/test_main_branch_claim_protocol.py:123` | `assert status not in {'claimed','completed','in_progress'}` —— **一刀切拒绝** | 拒绝 DOC-045 定义的正是那两个状态 |

- **后果（为何必须修）**：两台机器**都**无法持有合法 Claim。维护者的 D-7/D-8 go-live 因此只有一半可用——"能打开任务"成立，"能领取任务"不成立。
- **词表决策**：DOC-045 的规范值为 **`claimed`** 与 **`completed`**；`done` 仅作为**遗留别名**保留（只为让历史数据可解析），`in_progress` 同理不再用于新状态写入。
- **新不变式**（取代 `:123` 的一刀切拒绝，保护意图"不得静默领取/完成"保持绝对）：
  1. 任务可为 `claimed` **仅当**：属于 `docs/.maestro/bootstrap-assignments.yaml` 中某个 `task_pool`；其 `claim` 对象按 `docs/.maestro/schemas/task-claim.schema.json`（`status: claimed`）校验通过；`claim.claim_id` 为非空字符串；`claim.claim_epoch` 为 int ≥ 1；`claim.owner_machine` 等于持有该任务的机器别名；**每台机器同时最多一个 `claimed`**（DOC-045"每个 Controller 一个未完成父任务"）。
  2. 任务可为 `completed` **仅当**其额外携带按同一 schema（`status: completed`）校验通过的 `completion` 对象。
  3. 非 `claimed`/`completed` 的任务仍**不得**携带 `claim` / `claim_id` / `claim_epoch` / `completion` 任一键；`ready` 仍必须落在池内；状态仍须落在允许集合内（`in_progress` / `done` 在此守卫中**不被授权**，因为 schema 无此状态——只收紧，不放松）；任务 ID 唯一性断言原样保留。
- **负例（测试输出原文，证明守卫仍然咬人）**：
  ```
  NEGATIVE-OK rejected: (a) claimed task outside every pool -> task TASK-I0.1-999 is claimed but assigned to no machine pool
  NEGATIVE-OK rejected: (b) claimed task whose claim fails task-claim.schema.json -> task TASK-I0.1-001: claimed payload fails task-claim.schema.json -> 'base_sha' is a required property
  NEGATIVE-OK rejected: (c) two claimed tasks on the same machine -> machine dev-machine-a holds 2 claimed tasks ['TASK-I0.1-001', 'TASK-I0.1-004']: DOC-045 allows one uncompleted parent task per controller
  NEGATIVE-OK rejected: (d) completed task without a completion object -> task TASK-I0.1-001: completed payload fails task-claim.schema.json -> 'completion' is a required property
  NEGATIVE-OK rejected: claimed task owned by a machine whose pool does not hold it -> task TASK-I0.1-001: claim.owner_machine 'dev-machine-b' is not the machine whose pool holds it ('dev-machine-a')
  NEGATIVE-OK rejected: ready task outside every pool -> task TASK-I0.1-999 is opened (status: ready) but assigned to no machine pool
  NEGATIVE-OK rejected: task carrying claim_id in a non-claimed status -> task TASK-I0.1-001 must not carry a pre-seeded claim_id
  NEGATIVE-OK rejected: legacy in_progress status (not a DOC-045 state) -> task TASK-I0.1-001 has a status outside the D-9 vocabulary: 'in_progress'
  POSITIVE-OK accepted: claimed with a schema-valid claim, and completed with claim+completion
  ```
- **卡片状态行**：`docs/tasks/cards/TASK-I0.1-001.md` 的 `| 状态 |` 由 `ready` 改为 `claimed`。这是 `test_task_readiness.py:23` 要求的**状态镜像**（`tasks/tasks.yaml` 为唯一状态权威，DOC-045 §2.1），**不是**任务定义、AC、write_scopes 或依赖的变更。
- **编号冲突处置（需维护者知悉）**：本 Ledger 中 `D-9` 原已被 **TASK-I0.1-008 的 Plan Change Request（PENDING）** 占用（会话六末尾已显式记录"需另编一个 Decision ID，未自行占用编号"）。Orchestrator 本轮把 D-9 指派给词表对齐，故将原 PCR **改号为 D-10**（其内容与状态 `PENDING` 完全不变），以保证 Decision ID 唯一。仓库内对该编号的唯一引用（本文件 `## Claim TASK-I0.1-001` 节末注）已同步更新。
- **未改动**：`docs/45_主分支任务领取与完成状态闭环规范.md` 的**正文一字未改**。`task-claim.schema.json` 本就已是 `claimed`/`completed` 词表，**未改**。
- **待决问题（Open Question，留给维护者）**：DOC-045 正文与 schema/测试在 `done` vs `completed` 上**互相矛盾**——本 PR 令 `completed` 为规范值、同时仍接受 `done`，但**没有**编辑 `docs/45` 正文。请维护者裁定：(i) 是否把 DOC-045 正文中的 `done` 统一改为 `completed`；(ii) `done` 别名是否在下一迭代彻底移除（移除即为破坏性变更，需 D2 编号）。

### 任务池（按 D-7 写入 `docs/.maestro/bootstrap-assignments.yaml`，2 条）

- **机 A `dev-machine-a`**（`project_orchestrator`，`max_parallel_subagents: 4`）：`[TASK-I0.1-001, TASK-I0.1-004, TASK-I0.1-005, TASK-I0.1-006, TASK-I0.1-008]`
- **机 B `dev-machine-b`**（`workstream_orchestrator`，`max_parallel_subagents: 3`）：`[TASK-I0.1-002, TASK-I0.1-003, TASK-I0.1-007]`
- 两池互斥（8 个任务恰好覆盖 I0.1 全部 8 项），`validate_global` 通过。
- **机 B 别名对账（必须执行）**：机 B 首次接触时须以其本地 `.maestro/local-worker.yaml` 的 `machine_alias` 与 `dev-machine-b` 对账；若 B 选了别的别名，**由维护者通过 state PR 更新本文件**，B 在此之前不得领取任何任务，也不得自行改写该文件。（M-4 在形式上被 `dev-machine-b` 这一取值"占位解决"，但**未经机 B 现场确认**，故仍属未闭环。）

### 打开状态（`tasks/tasks.yaml` 与 8 张卡）

- 恰好 8 条任务 `status: ready`，全部属于 I0.1（001～008）；其余 120 条保持 `ready_for_refinement`。
- 只改了 `status` 值；**未**写入 `claim_id` / `claim_epoch` / `owner` / `lease` / 任何完成字段，**未**触碰 `readiness`、`depends_on`、AC、test_ids、write_scopes、test_commands。
- 8 张卡只改 `| 状态 |` 行为 `ready`，其余一字未改（`test_task_readiness.py` 的卡片状态/就绪度行匹配因此保持绿）。
- 已知遗留（未修，超出本轮授权）：`tasks/tasks.yaml:1` 头部注释仍写"all 128 baseline tasks remain ready_for_refinement"，与现状（8 条 ready）不符，需后续 wording 修正。

### 两个 DoR CONDITION（维护者明确指示下打开，条件即缓解措施）

维护者指示"全量放开 I0.1"，因此 005 与 008 在 **Planner 的 DoR 结论为 FAIL** 的情况下仍被置为 `ready`。**打开 ≠ 授权绕过条件**；下列条件是领取的前置，不满足则 Orchestrator **不得** claim：

1. **TASK-I0.1-005**：其单一 AC-01 目前覆盖**九项能力**，不可独立验证。任何 Implementer 被 spawn 之前，Planner 必须先产出 **Schema V2 执行计划**，把 AC-01 拆成 **≥7 条可独立验证的子准则**并各自配上对应的 client 场景；该计划不存在时不得领取。
2. **TASK-I0.1-008**：其唯一测试命令 `python tests/test_i0_1_evidence.py` **只断言证据文件存在**，因此"完成"目前不可判定。领取前必须提交 **Plan Change Request** 强化其完成定义；该 PCR 记为**未决 D2**。

### 残余风险（D-7）

- 状态写入无服务端强制：没有分支保护、没有 required checks、没有第二身份。任何"serially correct"的状态推进，都只由**流程**（一次只用一个 state PR、合并后在 `origin/main` 复核、功能分支禁改状态字段）与 Agent 自律保证；一次误操作即可直接改写 main。
- `docs/tests/README.md:65` 仍写"未实测不得将 `collaboration_enabled` 打开"，与 D-7 的"以 serialized 模式先行"表述不一致；本轮未改（非授权文件），记录为文档措辞待修。

## Next Steps

**以下 (a)–(e) 为 D-3 时期的历史解锁路径，已全部由 D-7（全量放开 I0.1）与 I0.1 收口取代，仅作历史记录保留。**

1. **(a)** ~~维护者启用 CI 与 main 分支保护~~ → **DEFERRED（D-3）**，未做即未做，不作为后续前置。
2. **(b)** ~~维护者提供机 B 的 `machine_alias`~~ → 已以 `dev-machine-b` 写入并完成 I0.1 全部 4 项任务。
3. **(c)** ~~对 TASK-I0.1-003 做 D2 卡修订~~ → 已由 D-6 取代：003 保持 DSH 并在机 B 执行。
4. **(d)** ~~补齐 I0.1 DoR 缺口~~ → 已由 D-9/D-10/D-14 落地。
5. **(e)** ~~开 I0.1-001 并开 orchestration-session~~ → **已完成**：`iterations/I0.1-orchestration-session.md` 已建立，I0.1 全部 9 项 completed。

### 当前真实下一步（2026-12-06）

- I0.1 已关闭；`iterations/I0.1-orchestration-session.md` 已建立并记录全部 9 项任务的 PR/Head/Merge SHA、CR/QA/Client 结论与分支清理状态。
- **I1.1 Kickoff 待维护者批准**：I1.1 共 14 项任务，`TASK-I1.1-001`（Monorepo/代码规范/CI 基础）依赖 `TASK-I0.1-008`（已完成）已满足；但 I1.1 开启需维护者确认 `active_iteration=I1.1` 与双机 task_pool 分区（`bootstrap-assignments.yaml` 当前仍只有 I0.1 池）。
- 未获批准前：不得将任何 I1.1 任务置 `ready`、不得写入 I1.1 任务池、不得 Claim（`test_main_branch_claim_protocol` 的 `opened ⟺ assigned` 不变式会拒绝池外 `ready`）。

并行技术债（不构成解锁前置，未授权本轮处理）：`contracts/schema.sql:8` schema_version → 1.4.0；`test_doc_encoding.py` 跳过 gitignore 产物。

## Findings 与待决门禁

> 2026-12-05 修正轮：上一会话为了让临时 task_pool 通过而放宽了两条基线测试（`tests/test_agent_orchestration_contracts.py`、`tests/test_bootstrap_assignments.py`）。该测试契约变更由"自己的变更需要它"的 Agent 做出，削弱了真实门禁（任务池在 Kickoff/DoR 批准前必须为空）。本轮已**回退测试变更并清空任务池**，证据如下。

### F-01（BLOCKER，需 D2）：local-worker.yaml 门禁自相矛盾

- 事实：`docs/tests/test_project_launch_gates.py:15` 断言 `assert not (ROOT / ".maestro/local-worker.yaml").exists()`，即要求该文件**不存在**。
- 冲突：`docs/START_AGENT_1_FIRST_AGENT.md:13`、`:19`（§1 / §2.1）与 `docs/AGENT_EXECUTION_GUIDE.md:25`（§1.1）要求 Orchestrator 在**工作机上创建** `.maestro/local-worker.yaml` 并写入 7 项 runtime capability；`docs/.gitignore:2` 也把它声明为机器本地文件（忽略、不追踪）。
- 后果：任何已按 Guide 完成初始化的**工作树**都必然让该套件变红；该断言只有在"从未初始化的空仓库"里才能绿。两者对同一工作树互斥，本套件在本地永不可能为绿。
- 实测证据：本 worktree 存在（被 gitignore、未被 `git ls-files` 追踪）→ 退出码 1；临时移开该文件 → 退出码 0（见下方测试表）。
- 建议修复（需 D2 审批，涉及测试契约）：把断言改为"该文件被 gitignore **且**未被跟踪"（`git check-ignore` / `git ls-files`），而不是"不存在"。

### F-02（MAJOR）：doc encoding 测试未跳过 gitignored 产物

- 事实：`docs/tests/test_doc_encoding.py:4-7` 用 `ROOT.rglob('*')` 遍历全部文件，未按 `.gitignore` 跳过，仅排除 `.git`。
- 后果：macOS 上 `.DS_Store`（非 UTF-8）一旦出现即让套件 FAIL，与本项目内容无关。
- 处置：Orchestrator 已从 controller 工作树删除两处未跟踪的 `.DS_Store`，本套件现 PASS（297 files）。
- 建议：测试应跳过 gitignored 路径，让门禁稳定、可复现。

### F-03（INFO）：临时任务池已回退

- `docs/.maestro/bootstrap-assignments.yaml:2` 现为 `assignments: []`。任务池只应在 I0.1 DoR 批准后写入，并与机 B 全局互斥；未获批准的"计划分区"仅作为注释保留，不构成授权。

### F-04（MAJOR，需 D2）：DOC-045 仓库相对路径缺少 `docs/` 前缀

- 事实：整个文档包位于 `docs/`，但 `docs/.maestro/collaboration.yaml:29` 写 `task_state_path: tasks/tasks.yaml`，真实路径却是 `docs/tasks/tasks.yaml`。
- 断言该无前缀值的测试：`docs/tests/test_main_branch_claim_protocol.py:11`、`docs/tests/test_bootstrap_assignments.py:10`、`docs/tests/test_hosting_profile.py:10`（注：`docs/tests/test_git_collaboration_contract.py` 本身不含此断言，仅在 `:16` 以 `ROOT/'tasks/tasks.yaml'` 读取，隐含 ROOT=`docs/`）。
- 影响：启用 claim CAS 前必须解决——要么把协议路径改为"含前缀的仓库相对路径"，要么正式声明文档化项目根为 `docs/`。

### F-05（INFO）：schema.sql 版本漂移

- `docs/contracts/schema.sql:8` 仍声明 `schema_version '1.3.0'`，而 `docs/MANIFEST.md` 声明 1.4.0。属契约产物，**本轮刻意未改**，需独立的契约变更任务处理。

## 测试结果（2026-12-05，修正后；cwd=`docs/`，worktree `/tmp/maestro-bootstrap`）

| # | Suite | Exit | Verdict |
|---|---|---|---|
| 1 | `python3 tests/test_task_readiness.py` | 0 | PASS |
| 2 | `python3 tests/test_document_contracts.py` | 0 | PASS |
| 3 | `python3 tests/test_doc_encoding.py` | 0 | PASS（297 files，无 `.DS_Store`） |
| 4 | `python3 tests/test_i2_contracts.py` | 0 | PASS |
| 5 | `python3 tests/test_project_launch_gates.py` | 1 | **FAIL**（F-01：`local-worker.yaml` 存在，见下行对照） |
| 5b | 同上，临时移开 `local-worker.yaml` | 0 | PASS（对照证据，文件已即时还原） |
| 6 | `python3 tests/test_agent_orchestration_contracts.py` | 0 | PASS（测试已回退基线，`assignments==[]`） |
| 7 | `python3 tests/test_bootstrap_assignments.py` | 0 | PASS（测试已回退基线） |
| 8 | `python3 tests/test_schema_invariants.py` | 0 | PASS |
| 9 | `python3 tests/test_client_validation_contracts.py` | 0 | PASS |
| 10 | `python3 tests/test_git_collaboration_contract.py` | 0 | PASS |
| 11 | `python3 tests/test_main_branch_claim_protocol.py` | 0 | PASS |
| 12 | `python3 tests/test_hosting_profile.py` | 0 | PASS |
| 13 | `python3 tests/test_i0_1_evidence.py` | 1 | **FAIL（预期）**：I0.1 证据尚未产出 |

## 测试结果（Steward 会话三，追加 D-1～D-5 后复测；cwd=`docs/`，worktree `/tmp/maestro-bootstrap`）

本轮仅改 `iterations/PROJECT_BOOTSTRAP-ledger.md`、`.maestro/project-bootstrap.yaml`（notes 追加 3 条）、`.maestro/collaboration.yaml`（仅注释），未触碰 `tasks/tasks.yaml`、任务卡、测试与契约。

| # | Suite | Exit | Verdict |
|---|---|---|---|
| 1 | `python3 tests/test_task_readiness.py` | 0 | PASS |
| 2 | `python3 tests/test_document_contracts.py` | 0 | PASS |
| 3 | `python3 tests/test_doc_encoding.py` | 0 | PASS |
| 4 | `python3 tests/test_i2_contracts.py` | 0 | PASS |
| 5 | `python3 tests/test_agent_orchestration_contracts.py` | 0 | PASS |
| 6 | `python3 tests/test_bootstrap_assignments.py` | 0 | PASS（`assignments==[]`） |
| 7 | `python3 tests/test_schema_invariants.py` | 0 | PASS |
| 8 | `python3 tests/test_client_validation_contracts.py` | 0 | PASS |
| 9 | `python3 tests/test_git_collaboration_contract.py` | 0 | PASS |
| 10 | `python3 tests/test_main_branch_claim_protocol.py` | 0 | PASS |
| 11 | `python3 tests/test_hosting_profile.py` | 0 | PASS（`hosting_profile: null`，未启用） |
| 12 | `python3 tests/test_project_launch_gates.py`（`.maestro/local-worker.yaml` 在场） | 1 | **FAIL**（F-01，预期且非本轮引入） |
| 13 | 同上，临时移开 `local-worker.yaml` | 0 | PASS（对照；文件已即时还原，`cmp` 校验一致） |
| 14 | 两个已改 YAML 的 jsonschema 校验（`project-bootstrap`、`collaboration`） | 0 | PASS |

## 测试结果（Steward 会话四，D-6 host 拆分基线变更；cwd=`docs/`，worktree `/tmp/maestro-hostsplit`）

本轮改动文件：`tasks/tasks.yaml`（仅 TASK-I0.1-003/004 的 scope、deliverables、implementation_steps 与 004 的 depends_on）、`tasks/cards/TASK-I0.1-003.md`、`tasks/cards/TASK-I0.1-004.md`、`iterations/PROJECT_BOOTSTRAP-ledger.md`、`.maestro/project-bootstrap.yaml`（notes 追加 1 条）。未触碰 `contracts/`、`tests/`、`docs/17_*`、`docs/18_*`、`bootstrap-assignments.yaml`（仍为 `assignments: []`）、`collaboration.yaml`（字段值不变）。任务总数仍为 128。

| # | Suite | Exit | Verdict |
|---|---|---|---|
| 1 | `python3 tests/test_task_readiness.py` | 0 | PASS（total=128，spec_ready=128） |
| 2 | `python3 tests/test_document_contracts.py` | 0 | PASS（tasks=128，cards=128） |
| 3 | `python3 tests/test_doc_encoding.py` | 0 | PASS（296 files） |
| 4 | `python3 tests/test_i2_contracts.py` | 0 | PASS |
| 5 | `python3 tests/test_agent_orchestration_contracts.py` | 0 | PASS |
| 6 | `python3 tests/test_bootstrap_assignments.py` | 0 | PASS（`assignments==[]` 契约未放宽） |
| 7 | `python3 tests/test_schema_invariants.py` | 0 | PASS |
| 8 | `python3 tests/test_client_validation_contracts.py` | 0 | PASS（tasks=128，acceptance_criteria=360，scenarios=360） |
| 9 | `python3 tests/test_git_collaboration_contract.py` | 0 | PASS |
| 10 | `python3 tests/test_main_branch_claim_protocol.py` | 0 | PASS |
| 11 | `python3 tests/test_hosting_profile.py` | 0 | PASS |
| 12 | `python3 tests/test_project_launch_gates.py` | 0 | PASS（本 worktree 无 `local-worker.yaml`，F-01 未触发） |
| 13 | `python3 tests/test_i0_1_evidence.py` | 1 | **FAIL（预期）**：I0.1 证据尚未产出 |
| 14 | `.maestro/project-bootstrap.yaml` jsonschema（`notes` 允许字符串，已补 1 条 D-6） | 0 | PASS（bootstrap_status 仍为 in_progress） |

TASK-I0.1-003 / 004 的 AC 与场景计数在改动前后不变：两条任务均 `acceptance_criteria_items=3`、`test_ids=6`、场景 ID 仍为 `CLIENT-TASK-I0.1-003-01..03` / `CLIENT-TASK-I0.1-004-01..03`。

## Decisions / Approvals

| Decision ID | Level | Recommendation | Approval State | Affected Tasks |
|---|---|---|---|---|
| M-3 | 维护者 | main 保护 0 approvals + enforce_admins | DEFERRED（D-3，2026-12-05） | 全部 |
| M-4 | 维护者 | 提供机 B machine_alias | PENDING（D-5，2026-12-05） | TASK-I0.1-002/007 领取前置 |
| D2-I0.1-003 | D2（任务卡修订） | 目标 host 由 DSH 改为 WorkBuddy Code CLI（D-4） | SUPERSEDED（D-6，2026-12-05） | TASK-I0.1-003 |
| D-6 | D2（任务卡/依赖基线变更） | 003 在机 B 执行并保持 DSH；004 在机 A 用 WorkBuddy Code CLI；004 只依赖 001，003 的 Profile 降为比较输入 | APPROVED（维护者 2026-12-05） | TASK-I0.1-003 / TASK-I0.1-004 |
| D-7 | D3（协作协议启用 / 迭代放开） | 以 `serialized_main_update_pr` 全量放开 I0.1；`cas_verified: false`；四项限制被接受（无保护、无 CI、单账号、流程强制） | APPROVED（维护者 2026-12-05，"全量放开 I0.1"） | I0.1 全部 8 项 + 两处任务池 |
| D2 | D2（协议/测试契约） | 将 `cas_verified` 强制条件限定为 `main_branch_fast_forward_cas` | **SATISFIED-BY-D-7**（`test_hosting_profile.py` 已改写） | TASK-I1.9-003/004/007 |
| D-8 | D2（协议/测试契约） | 把 `test_main_branch_claim_protocol.py:16`/`:45` 改写为与 D-7 一致的模式感知守卫（保留原保护意图；新增 `opened ⟺ assigned to a pool` 不变式） | **APPROVED（2026-12-05，随 D-7 go-live 授权；Orchestrator 会话六执行）** | 全套件绿色 / I0.1 可实际领取 |
| D-10（待批） | D2（任务卡/完成定义） | TASK-I0.1-008 的 Plan Change Request：强化"完成"判定 | **APPROVED（维护者 2026-12-05，完整版；实现见「Leftover Resolution」节）** | TASK-I0.1-008 |
| D-9 | D2（协议/测试契约 + 生命周期词表） | 生命周期词表对齐 DOC-045：`claimed`/`completed` 为规范状态（`done` 仅作遗留别名），并把"禁止任何 claimed"的守卫改为**校验型**守卫 | **APPROVED（2026-12-05，Orchestrator 授权；Steward 会话七执行）** | 全套件 / 任何机器持有合法 Claim 的前提 |
| D-11 | D3（客户端 Gate 执行方式，TASK-I0.1-001 专属） | macOS 辅助功能/Automation 授权后，由实现者会话以 AXUIElement/CGEvent 驱动真实窗口执行 CLIENT-TASK-I0.1-001-01..04（用户明示"自动化代跑"并授权）；结论级别 = HARNESS_OBSERVED，四场景 status 保持 NOT_TESTED（DOC-044 §7-8 不因代跑改判 PASS），完成判定以 D-11 证据链 + 用户批准为准；独立人工复核与 D2 通用化留给后续修订 | **APPROVED（用户/维护者 2026-12-05）** | TASK-I0.1-001 |
| D-12 | D3（001 客户端场景 PASS 判定路径） | 001 四场景 NOT_TESTED → PASS 不修订 DOC-044（其 §3 本就允许"驱动真实 GUI 的自动化"）：由 Orchestrator spawn 独立 Client Operation Verifier 会话（DOC-044 §7），用已入库 AX harness 在真实窗口重跑 CLIENT-TASK-I0.1-001-01..04 产生新 run，按现行规范判定 PASS 后更新 result.json | **APPROVED（用户/维护者 2026-12-05）** | TASK-I0.1-001（并满足 D-10 #2 对 001 的要求） |
| D-14 | D2（任务卡/依赖基线变更） | 新增 `TASK-I0.1-009`（跨平台 Windows 可用 Spike Client Harness），并把 002/003/007 的 `client_validation.entrypoint` 改指 009（Option 1），`platform_scope` 以 Windows 为主；008 增加对 009 的依赖 | **APPROVED（维护者 2026-12-05）** | TASK-I0.1-009（新增）、002/003/007/008 |
| D-15 | D1（客户端验证执行路径，TASK-I0.1-004 专属） | 004 三场景由独立 client_operation_verifier 会话经 001 Harness 的 adapter.json 发现机制在真实 GUI 重跑，按现行 DOC-044 判 PASS；不改规范、不改 001 目录 | **APPROVED（维护者 2026-12-05）** | TASK-I0.1-004 |

## Claim TASK-I0.1-001（state-only Main State Update PR）

> 记录位置说明：DOC-045 §2.1 指定的迭代会话文件 `iterations/I0.1-orchestration-session.md` 尚不存在（`iterations/I0.1-session.md` 仍是模板），故按规范回退把本次领取写入本 Ledger。本节之前各节的 `Status: BLOCKED_...` / `Last Sync SHA` / `Task Pool: 空` 头部字段是历史值，已由 D-7 go-live 与本节取代。

| 字段 | 值 |
|---|---|
| Operation | `claim`（serialized Main State Update PR，非功能分支） |
| Task ID | TASK-I0.1-001 |
| `claim_id` | `claim-i0.1-001-a-1` |
| `claim_epoch` | `1`（该任务首次领取；改动前对 `tasks/tasks.yaml` 全文件 grep 无任何 `claim` 键） |
| `owner_machine` | `dev-machine-a` |
| `owner_controller` | `project_orchestrator` |
| `agent_runtime` | `native_subagent`（本机 `.maestro/local-worker.yaml` 实测启动模式） |
| `base_sha` | `6b146f04c14ab6d3c73a5d6b94bed50aceaecc21`（`git rev-parse origin/main`，全 40 位） |
| `claimed_at_utc` / `heartbeat_at_utc` | `2026-12-05T06:53:04Z`（会话七续写：`date -u +%Y-%m-%dT%H:%M:%SZ` 实测，非推测；原值 `06:47:52Z` 为会话六首次领取时间） |
| `lease_expires_at_utc` | `2026-12-05T07:03:04Z`（claimed_at + `lease_ttl_seconds: 600`，由 `date -u -v+600S` 计算并回验差值 = 600s） |
| `task_spec_sha256` | `2aa09b96217401b2fe743e82861813db77f92b499eedbdb9eaf0626359843093`（D-9 把卡片 `\| 状态 \|` 改为 `claimed` 后重新计算；原值 `4f073e3e…` 对应改前的 `ready` 卡片） |
| `task_spec_sha256` 约定 | DOC-045 §2.3 只写 `"<sha256 of frozen task spec>"`，未规定粒度。本仓库采用：**对冻结任务卡 `tasks/cards/TASK-I0.1-001.md` 的原始字节做 sha256**（`shasum -a 256`，无换行/编码归一化）。该约定已同时以单行注释写在 `tasks/tasks.yaml` 的该字段旁。 |
| Claim Commit SHA | 写入本节所在 PR（claim commit 无法自引用自身 SHA，按 DOC-045 §2.3） |
| 状态 | `ready` → `claimed`（`readiness` 保持 `ready`；AC、write_scopes、依赖均未改动。卡片**仅** `\| 状态 \|` 行由 `ready` 改为 `claimed`，属 D-9 要求的状态镜像，见 D-9 节） |

**租约与接管（DOC-045 §9）**：`lease_expires_at_utc` 到期**不会自动释放**任务、不会自动改回 `ready`、不会自动授予新 Owner。到期只允许发起人工接管检查；接管必须先确认旧主 Agent/子 Agent/CLI 进程/PR 均已停止，并在 main 记录旧 Claim `superseded`、`claim_epoch` 递增、批准人、原因与旧分支处置，且**必须经维护者批准**（`lease_policy.takeover_requires_maintainer_approval: true`）。若无法证明旧 Worker 已停止，则应标记 Blocked 并保留旧 Claim。

**心跳节奏偏离（已知并记录）**：`lease_policy.heartbeat_interval_seconds: 120`。在 `serialized_main_update_pr` 模式下，每次心跳都是一次仅改任务状态的串行 PR，严格 120s 节奏不可行且无意义。因此本会话的记录约定为：**心跳在阶段边界续写**（planner → implementer → CR/QA/client），即在每个阶段转换时用一个状态更新 PR 同时推进 `heartbeat_at_utc` 与 `lease_expires_at_utc`（= 心跳时间 + 600s）。这是对 120s 节奏的**显式偏离**，不是被忽略的规则；在阶段内（单阶段耗时可能超过 TTL）Claim 处于"过期但未释放"状态，按 §9 不触发自动释放，接管仍需维护者批准。

**同一会话验证（cwd=`docs/`，worktree `/tmp/maestro-claim`）**

| # | Suite | 改动前 exit | 改动后 exit | 结论 |
|---|---|---|---|---|
| 1 | `test_task_readiness.py` | 0 | **1** | 守卫过时：`:13` 生命周期枚举缺 `claimed`；即使补枚举，`:23` 仍要求卡片 `\| 状态 \| ready \|` 与任务状态相等 → 需 D 编号对齐（见下） |
| 2 | `test_document_contracts.py` | 0 | 0 | PASS |
| 3 | `test_doc_encoding.py` | 0 | 0 | PASS |
| 4 | `test_i2_contracts.py` | 0 | 0 | PASS |
| 5 | `test_agent_orchestration_contracts.py` | 0 | 0 | PASS |
| 6 | `test_bootstrap_assignments.py` | 0 | 0 | PASS |
| 7 | `test_schema_invariants.py` | 0 | 0 | PASS |
| 8 | `test_client_validation_contracts.py` | 0 | 0 | PASS |
| 9 | `test_git_collaboration_contract.py` | 0 | 0 | PASS |
| 10 | `test_main_branch_claim_protocol.py` | 0 | **1** | 守卫过时：`check_no_silent_open` 的 `:123` 禁止任何 `claimed` → 需对齐 |
| 11 | `test_hosting_profile.py` | 0 | 0 | PASS |
| 12 | `test_project_launch_gates.py` | 0 | 0 | PASS |
| 13 | `test_i0_1_evidence.py` | 1 | 1 | FAIL（预期：I0.1 证据尚未产出） |

两条失败**仅**由 TASK-I0.1-001 的合法 `claimed` 触发，且本次 PR 未修改任何测试文件：

- `test_main_branch_claim_protocol.py:123` → `AssertionError: task TASK-I0.1-001 must not be silently claimed or completed`
- `test_task_readiness.py:13` → `AssertionError`（`claimed` 不在 `{'ready_for_refinement','ready','in_progress','blocked','done'}` 内）；在临时副本上仅补该枚举后，下一条失败为 `test_task_readiness.py:23` → `AssertionError: task/card lifecycle status mismatch: TASK-I0.1-001`。

注意：Ledger 中 `D-9` 曾被 TASK-I0.1-008 的 Plan Change Request 占用，故会话六末尾只记录了守卫对齐需求、未自行占用编号。**会话七已解决**：Orchestrator 把 `D-9` 指派给生命周期词表对齐（见 D-9 节），原 PCR 改号为 `D-10`（内容与 `PENDING` 状态不变）。D-9 已满足该需求：当 `claim` 块通过 `task-claim.schema.json` 且 `claim_id`/`claim_epoch`/`owner_machine` 与其机器唯一活动 Claim 一致时，`claimed` 被允许；"不得静默领取"的一半保持绝对（仍拒无 claim 的 claimed、拒 `ready` 却带 `claim_id`、拒池外 `ready`、拒同机第二个 claimed）。任务卡状态行**仍要求**等于生命周期值（`test_task_readiness.py:23` 未放宽，卡片已改为 `claimed`）——这一点与会话六的建议相反，以 Orchestrator 的 D-9 授权为准。

**D-9 后复测（会话七，cwd=`docs/`，worktree `/tmp/maestro-claim`，HEAD=`179ecef`）**

| # | Suite | Exit | 结论 |
|---|---|---|---|
| 1 | `test_task_readiness.py` | 0 | PASS（`total=128 spec_ready=128 lifecycle_ready=7 lifecycle_claimed=1 lifecycle_completed=0 in_refinement=120`） |
| 2 | `test_document_contracts.py` | 0 | PASS |
| 3 | `test_doc_encoding.py` | 0 | PASS |
| 4 | `test_i2_contracts.py` | 0 | PASS |
| 5 | `test_agent_orchestration_contracts.py` | 0 | PASS |
| 6 | `test_bootstrap_assignments.py` | 0 | PASS |
| 7 | `test_schema_invariants.py` | 0 | PASS |
| 8 | `test_client_validation_contracts.py` | 0 | PASS |
| 9 | `test_git_collaboration_contract.py` | 0 | PASS |
| 10 | `test_main_branch_claim_protocol.py` | 0 | PASS（`opened(ready)=7 claimed=1 completed=0 claimed_owners=['dev-machine-a']`；负例 (a)-(d) 全部拒绝，正例通过） |
| 11 | `test_hosting_profile.py` | 0 | PASS |
| 12 | `test_project_launch_gates.py` | 0 | PASS |
| 13 | `test_git_ref_cas.py` | 0 | PASS |
| 14 | `test_i0_1_evidence.py` | 1 | FAIL（**预期**：I0.1 证据尚未产出） |
| 15 | `test_migration_v1_1_to_v1_2.py` / `v1_2_to_v1_3` / `v1_3_to_v1_4` | 0 / 0 / 0 | PASS（非门禁套件，顺带复跑） |

即：除 `test_i0_1_evidence.py`（预期 1）外**全部 exit 0**。

## Iteration Exit Evidence

- [ ] All required parent tasks merged
- [ ] Required CR/QA/E2E reports attached
- [ ] Merge commits verified on default branch
- [x] Feature branches cleaned or cleanup_pending explicitly listed（2026-12-05 已清理，见下节「Merge & Cleanup Report」）
- [ ] Risks and ADRs updated
- [ ] Iteration Exit Criteria verified

> 注：以上 6 项针对**整个 I0.1 迭代**退出，本轮仅勾选「Feature branches cleaned」一项——它已由本节证据满足。其余 5 项仍为未勾选，因为 I0.1 的 002–008 任务尚未完成（001 已完成），不得因 001 收尾而虚报迭代退出。

## Claim TASK-I0.1-001 — Completion（D-11 证据链 + 生命周期转换；2026-12-05）

**客户端 Gate（D-11 自动化代跑）**：run `REAL-20261205T125628Z` 已全量执行并入库存档（PR #9，merge `d1f5fa5d`）。四场景的关键观测全部来自真实窗口：安装指纹链逐位一致（`eb417ab3…47f6`，`flags=0x10002(adhoc,runtime)`，spctl exit 3）；关窗隐藏进程存活、托盘恰三项、Kill→STOPPED、Start→新 pid、三按钮模态框三路行为、终态 pgrep rc=1；spike root=`…/spikes/i0.1` 持久化、001 manifest 恰 4 行、Run 01 = HARNESS_OBSERVED（expected/actual 齐全）、002 = `ADAPTER_UNAVAILABLE`（不伪造 PASS）、invalid = `MANIFEST_INVALID`、日志行含 `correlation_id=` 且无明文 secret/home 路径；Platform 页与 ADR 一致。诚实缺口已在 `RUN-NOTE.md` 记录：`MANIFEST_NOT_FOUND` 无法经原生面板触发（ui_step 按原样记录）；Logs 面板 `Source:` 标签打印绝对路径（日志行本身已脱敏）；无录屏。

**CR / QA（证据提交轮）**：scope 检查 = 102 个文件全部位于 `TASK-I0.1-001/evidence/`（claim 范围内）；secret 扫描 = 归档文本无真实凭据（两处 `token` 字样均为正文引用）；`validate_evidence.py` PASS；`decode_screenshots.py` 19/19 字节一致；干净树 `test_doc_encoding.py` exit 0（本 dev 树 node_modules/target 导致的全树类失败为已知 dev-tree 现象，见 §6 表）。QA 结论：PASS-WITH-CAVEATS（caveats 已全部记录在案）。CR 结论：APPROVE。

**生命周期转换**：`TASK-I0.1-001` `claimed` → `completed`，`completion` 块（DOC-045 schema）记录 PR #9、merge commit `d1f5fa5de1524ed42cdcea42a9040d12c8e6ec61`、verified head `1c9a494bc5f2d5403825860cf2bcf672fb38b5b2`、`completed_at_utc` 与 4 条 evidence_refs。转换前守卫：`test_main_branch_claim_protocol.py` 等全套件在干净树复跑（见下）。

**仍待后续（不阻塞本任务完成）**：F-06/F-07 基线缺陷修订（D2）；DOC-040 依赖表漂移（003→004 边、推荐池）；D-10（TASK-I0.1-008 PCR）仍 PENDING；`client_scenarios[*].status` 的 NOT_TESTED → PASS 需真实独立验证会话或 D2 对代跑模式的通用化修订。（**2026-12-05 更新**：以上各项已于同日全部处置，见下节「Leftover Resolution」。）

## Leftover Resolution（F-06 / F-07 / D-10 / D-12；2026-12-05）

| 项 | 处置 | 验证 |
|---|---|---|
| F-06（= DOC-040 依赖表漂移） | `docs/40` §3 表 004 行依赖改为 `001`（注明 003 DSH Profile 为比较输入）；推荐池改为 A=`[001,004,005,006,008]` / B=`[002,003,007]` 并标注以 `docs/.maestro/bootstrap-assignments.yaml` 为准（D-6） | `grep` 复查无残留「001、003」依赖写法；与 `bootstrap-assignments.yaml` 逐项一致 |
| F-07（test_doc_encoding 全树扫描二进制） | `docs/tests/test_doc_encoding.py` 增加 `EXCLUDED_DIRS`（node_modules/target/dist/build/__pycache__/.venv/venv/各类 cache），作者文本资产仍严格 UTF-8 | dev 树植入二进制（node_modules/junk/lib.dat、target/debug/blob.o）后 exit 0 且计数不变；移除后 exit 0 |
| D-10（008 PCR，完整版） | `docs/tests/test_i0_1_evidence.py` 重写为强化门：#1 七依赖任务 tasks.yaml 均 `completed`；#2 各 result.json status ∈ {PASS, UNSUPPORTED}；#3 008 自身 result.json PASS 且全部 client scenario PASS；#4 `adr/ADR-*.md` 含签署记录（APPROVED/已签署）。`TASK-I0.1-008.md` 完成定义同步引用该门 | 门运行 exit 1（I0.1 未完成，符合预期），诊断逐条带 D-10 标签；001 的 `NOT_TESTED` 被 #2 正确拦截，将由 D-12 重跑满足 |
| NOT_TESTED→PASS 路径 | 记为 **D-12**（上表已登记 APPROVED）：不修订 DOC-044，spawn 独立 Client Operation Verifier 会话以 AX harness 重跑四场景产生新 run 后按现行规范判定 PASS | **已执行（2026-12-05）**：verifier run `VERIF-20261205T135700Z`（驱动 13:57:00Z→14:00:31Z），4/4 场景独立判定 PASS，总体 `VERIFIER VERDICT: PASS`；证据与报告入库 `docs/spikes/i0.1/TASK-I0.1-001/evidence/runs/VERIF-20261205T135700Z/`（15/15 截图 bytes+sha256 校验通过）。诚实缺口随 run 记录：`MANIFEST_NOT_FOUND` 变体仍 NOT_DEMONSTRATED（原生 NSOpenPanel 无法选中不存在的文件）、S01.3 为 AX 模拟启动、无录屏。`result.json` status → PASS、四场景 status → PASS |

## Merge & Cleanup Report（2026-12-05，PR #9–#12 已合并分支收尾）

合并链已在 `origin/main` 复核：`d1f5fa5`（PR #9，001 实现）→ `2ab2198`（PR #10，001 completed）→ `37c7497`（PR #11，F-06/F-07/D-10/D-12）→ `0de6d16`（PR #12，独立 verifier 重跑 PASS）→ `462a34c`。四个源分支的源提交分别为 `1c9a494` / `66d5158` / `75fb694` / `734403e`，合并前已逐个验证 (a) 直系祖先或 (b) squash 内容等价。

| 源分支 | PR / 落地 SHA | 合并验证 | 远端删除 | 本地清理 |
|---|---|---|---|---|
| `feature/TASK-I0.1-001/claim-i0.1-001-a-1` | #9 / `d1f5fa5` | `merge-base --is-ancestor 1c9a494 origin/main` = true | 已删 | 本地分支已删（`git branch -d`） |
| `state/task-i0.1-001-completed` | #10 / `2ab2198` | `ancestor 66d5158` = true | 已删 | 本地分支已删；`/private/tmp/maestro-001` worktree 已移除 |
| `fix/i0.1-leftovers-f06-f07-d10` | #11 / `37c7497` | squash 合并：`git diff 37c7497 75fb694` 为空 → 内容完全等价；`-d` 因非直系祖先拒绝，改用 `-D` 并先完成上述等价校验 | 已删 | 本地分支已删（`git branch -D`） |
| `state/task-i0.1-001-verifier-pass` | #12 / `0de6d16` | `ancestor 734403e` = true | 已删 | 本地分支已删 |

**Worktree 清理**：`clean-verify`、`verify-001`、`verify2-001`、`verify3-001`（均 detached HEAD 且干净）经 `git worktree remove` 移除；`maestro-001` 因残留 `.DS_Store`/`.workbuddy` 使 `git worktree remove` 报 `Directory not empty`，git 元数据已清除后以 `trash /private/tmp/maestro-001` 移入废纸篓（可恢复，未用 `rm -rf`）。主工作区 `/Users/xuesh/www/Maestro` 保留在 `main`。

**终态校验**：`gh api repos/xueshuaihui/Maestro/branches` 仅返回 `main`；`git branch -vv` 仅保留 `main`；`git worktree list` 仅主工作区；主工作区 clean。未删除任何未合并分支，未 force push。

**已知限制**：仓库 `delete_branch_on_merge=false`（D-7 审计已记录，未改），因此本次为合并后手动清理；若要杜绝复发需维护者决策开启该仓库设置（超出本次清理范围）。

## D-14 — TASK-I0.1-009 跨平台 Spike Client Harness（APPROVED，2026-12-05）

**触发事实**：I0.1 唯一合法真实客户端入口 `spikes/i0.1/TASK-I0.1-001/client-harness/` 是 macOS 专用
（`src-tauri/src/daemon.rs` 用 `libc::kill/getppid/SIGTERM`、`src-tauri/src/files.rs:205` 硬编码
`/usr/bin/open`、`tauri.conf.json` `bundle.targets=['app']`、`install.sh` 只装 `.app`，ADR-SPIKE-001 限定
macOS 26.6.2/x86_64）。机 B 是 Windows 10.0.26200 / `x86_64-pc-windows-gnu`，无 MSVC/Windows SDK
（WebView2 运行时 158.0.4370.61 已存在），因此 DOC-044 要求的客户端 Gate 在机 B 上无法执行，
002/003/007 不可合并。

**决策（维护者 2026-12-05 批准）**：新建 `TASK-I0.1-009`（iteration I0.1，`ready`，P0，
Adapter/Desktop，`write_scopes=[spikes/i0.1/TASK-I0.1-009/]`，`depends_on=[TASK-I0.1-001]`），
交付跨平台 Harness（Tauri v2 + Windows WebView2 主用，macOS 路径保留）。接线选 **Option 1**：
002/003/007 的 `client_validation.entrypoint` 改指 009，`platform_scope` 以 Windows 为主，
`must_depend_on_harness_foundation` 改指 009，`depends_on` 追加 009；008 追加对 009 的依赖。
Option 2（并列第二 entrypoint）被排除，因为 `client-validation.schema.json` 是
`additionalProperties: false` 且 `entrypoint` 为单值字符串，实现它必须扩宽 schema。

**DoR 前置（未满足即不得 Claim）**：机 B 需先安装并验证 MSVC Build Tools + Windows SDK（Tauri v2 Windows 目标要求）；
未实测的 Windows 平台行为只能记为 `UNSUPPORTED`/`NOT_TESTED`，禁止编造或复制 macOS 结果冒充 Windows 实测。

**守卫改动（保留原保护意图，只加新不变式）**：`test_client_validation_contracts.py` 任务总数 128→129；
`test_agent_orchestration_contracts.py` pool_b 加入 009，并新增"008/002/003/007 依赖 009、002/003/007 入口指向 009、
009 写入范围限于自身 spike 目录"的不变式；`test_i0_1_evidence.py` 的 D-10 依赖集由七个扩为八个（含 009）。

**D-14 评审修复（N-1..N-4 + nit-1/3/4/5）**：`platform_scope` 由 `windows_primary`（断言"首发 OS"，但 ADR-SPIKE-001 只实测 macOS）
改为 `primary_supported_os` + `windows_10_x64`（002/003/007；009 另保留 `macos_preserved`）；DOC-044 §3.1/§9/§10 改为双 Harness Foundation
（001 macOS + 009 跨平台）且卡数为 129；009 明确**复制** 001 到 `spikes/i0.1/TASK-I0.1-009/client-harness/`、001 目录 diff 必须为空，
并把 DOC-044 §6 "统一迭代候选客户端" 的张力记为 `ADR-009`（Tech Lead 签署、008 汇总，009 不自签）；AC-03 改为机 B 可机器验证（Windows 单测 + 001 目录零改动），
macOS 端到端回归由机 A 独立 verifier 执行，未执行即记 `UNSUPPORTED` 并需维护者批准，禁止伪造 PASS。

**nit-2（记录，本轮不实现）**：不新增任何守卫。`platform_scope` 新词表与"复制而非修改 001"目前只由文档与评审约束；若需机器校验，
应作为后续独立守卫任务提交，不在本次扩权。

**nit-5（记录，本轮不新增行）**：`contracts/traceability.csv` 以 requirement_id 为主键，现有行全部锚定 PRD/NFR/FR 需求；
I0.1 Harness 任务（001..009）在 PRD 中没有对应需求条目，为 009 单独编造 requirement_id 会伪造溯源，故不加行。

## Claim TASK-I0.1-004 — Completion

- **Claim**: `claim-i0.1-004-a-c648dee5` epoch 1, dev-machine-a, base `e48b655d…`, lease renewed by same worker (PR #19/#21).
- **Implementation**: PR #20 merged `46ec14f…`; real ACP initialize v1/v2 negotiation against official full CLI `~/.local/bin/codebuddy` 2.189.0; host downgraded v2 to protocolVersion 1.
- **Client gate**: independent verifier run `VERIF004-20261205T181032Z` — 3/3 scenarios PASS (`VERIFIER VERDICT: PASS`), via 001 Harness descriptor discovery; no 001 source change.
- **CR / QA**: APPROVE / PASS — cargo test 5 passed, clippy -D warnings exit 0, 10 docs guard suites exit 0, execution plan schema 0 errors.
- **Honest gaps**: v2 lifecycle documentation-derived; no prompt/session capability verified; DSH comparison deferred per D-6; no screen recording; AX-emulated GUI input.

## Claim TASK-I0.1-005（state-only Main State Update PR）

| 字段 | 值 |
|---|---|
| Operation | `claim`（serialized Main State Update PR，非功能分支） |
| Task ID | TASK-I0.1-005 |
| `claim_id` | `claim-i0.1-005-a-6efa37b5` |
| `claim_epoch` | `1`（改动前 005 无 `claim` 键） |
| `owner_machine` / `owner_controller` | `dev-machine-a` / `project_orchestrator` |
| `agent_runtime` | `native_subagent`（本机 `.maestro/local-worker.yaml` 实测） |
| `base_sha` | `7dbd19e1196120b76412abed22bcf13498f3f4d1`（`origin/main` 全 40 位） |
| `claimed_at_utc` / `heartbeat_at_utc` | `2026-12-05T19:28:24Z`（`date -u` 实测） |
| `lease_expires_at_utc` | `2026-12-05T19:38:24Z`（claimed_at + `lease_ttl_seconds: 600`，`date -u -v+600S` 计算） |
| `task_spec_sha256` | `8067f247ba3a82d24cb92bcd5e85224f3b43e345e8934ec73a332dc5e7f80bc2`（D-9 约定：对状态镜像后的任务卡原始字节做 sha256） |
| 状态 | `ready` → `claimed`（`readiness`、AC、write_scopes、依赖均未改；卡片仅 `\| 状态 \|` 行镜像） |

**DoR 前置已满足**：Planner 子代理在本 Claim 之前产出 `spikes/i0.1/TASK-I0.1-005/TASK-EXECUTION-PLAN.yaml`（Schema V2，AC-01 拆为 SC-01..SC-10 十条可独立子准则）、`client-scenario.yaml`（10 场景一一对应）与 `adapter.json`（AC-01 绑定 `capability-matrix`）。三件工件通过 `task-execution-plan.schema.json` 与 10 场景连续性校验；本 Claim PR 不包含它们，待实现 PR 一并提交。

**依赖与并发核对**：001 合并 `d1f5fa5…`、004 合并 `7dbd19e…` 均在 `origin/main` 可达；`dev-machine-a` 当前无其他 `claimed` 任务。`TASK-I0.1-009` 仍为 `dev-machine-b` 的过期 Claim（租约 2026-12-05T16:56:29Z 到期，按 DOC-045 §9 不自动释放），不占用机 A 的 claim 名额，也不构成 005 的依赖。心跳仍按阶段边界续写（对 120s 节奏的显式偏离，见 001 Claim 节）。

## Claim TASK-I0.1-005 — Completion

- **Claim**: `claim-i0.1-005-a-6efa37b5` epoch 1，dev-machine-a，base `7dbd19e…`；租约过期后按阶段边界续写一次（PR #24，heartbeat `2026-12-05T19:42:55Z`）。
- **DoR**: Planner 先产出 Schema V2 计划（AC-01 → SC-01..SC-10 十条可独立子准则）+ 10 条 client 场景 + adapter 描述符；真实探索探测先行（`codebuddy --acp` 2.189.0），据此冻结 Supported=1 / Unsupported=3 / Unknown=7 的诚实矩阵。
- **Implementation**: PR #27 merged `b974337…`（head `a5a4410…`）；`acp-lifecycle-probe --print-evidence` 确定性指纹（两次逐字节一致）；cargo test 7 passed、clippy -D warnings exit 0；scope 越界检查零匹配（001/共享文件零 diff）。
- **CR / QA**: 独立 CR/QA 子代理 APPROVE（9/9 PASS）：计划 schema 0 错误、adapter 描述符符合 discovery allow-list、矩阵/观测逐条与真实探测基准一致、result.json 整体 NOT_TESTED + TC 仅 HARNESS_OBSERVED、干净 worktree 内 10 个文档守卫 exit 0。
- **Client gate**: 独立 client_operation_verifier run `VERIF005-20261205T195706Z` — 10/10 场景 PASS（`VERIFIER VERDICT: PASS`），经 001 Harness descriptor discovery 执行，tested_commit_sha = `b974337…`；32/32 截图 sha256/bytes 复核一致；`result.json` 由本次 state PR 置 PASS 并携带 `client_gate_verifier_run` 溯源。
- **诚实结论**: initialize/重启握手 Supported；cancel/close/list Unsupported（-32601）；new/prompt/completion/permission/resume/load/restart_continuity Unknown（auth 阻断或 NOT_OBSERVED，未升格）；无录屏、AX 模拟输入、验证者 honest_gaps 原样入档。
- **解锁**: TASK-I0.1-006（依赖 001+005）在机 A 池内解锁；机 A 池剩余 006、008（008 另须等待 002/003/007/009 全部完成）。
- **同 PR 状态修复（跨机先例 60e9fed）**: 机 B 的 TASK-I0.1-009 completion（PR #26 合入）缺 schema 必填的 `evidence_refs`，导致 `test_main_branch_claim_protocol` 在 main 上 FAIL。本 state PR 仅补齐该字段的 4 条真实证据路径（009 的 SUMMARY/result/screenshots-manifest/ADR-009），不改 009 的 status/claim/merge 字段，也不触碰其任务内容。

## Claim TASK-I0.1-006 — Claimed

| 字段 | 值 |
|---|---|
| Task ID | TASK-I0.1-006 |
| `claim_id` | `claim-i0.1-006-a-b444973e` |
| `claim_epoch` | `1`（改动前 006 无 `claim` 键） |
| `owner_machine` / `owner_controller` | `dev-machine-a` / `project_orchestrator` |
| `agent_runtime` | `native_subagent`（本机 `.maestro/local-worker.yaml` 实测） |
| `base_sha` | `d2cd677444dbf3837f97ba140a11ffe4e1c6f0bb`（`origin/main` 全 40 位） |
| `claimed_at_utc` / `heartbeat_at_utc` | `2026-12-06T02:12:56Z`（`date -u` 实测） |
| `lease_expires_at_utc` | `2026-12-06T02:22:56Z`（claimed_at + `lease_ttl_seconds: 600`） |
| `task_spec_sha256` | `4a2d60214073c9ebd0ae2ffc3e9474986fa466223a9405ea3eb77ebf36dde37b`（D-9 约定：状态镜像后任务卡原始字节 sha256） |
| 状态 | `ready` → `claimed`（`readiness`、AC、write_scopes、依赖均未改；卡片仅 `\| 状态 \|` 行镜像） |

**DoR 前置已满足**：006 不在 Ledger 两个特殊 DoR CONDITION（仅 005/008）之列，依赖 001+005 均已 completed。Planner 子代理在本 Claim 之前产出 `spikes/i0.1/TASK-I0.1-006/TASK-EXECUTION-PLAN.yaml`（Schema V2，3 个独立 AC 固定映射 SC-01/SC-02/SC-03）、`client-scenario.yaml`（3 场景一一对应）、`adapter.json`（AC-01/02/03 均绑定 `isolation-matrix`）。三件工件通过 `task-execution-plan.schema.json`（0 错误）、3 场景连续性、`client-validation.schema.json` 与 adapter allow-list 校验；本 Claim PR 不包含它们，待实现 PR 一并提交。

**真实并发探测先行**：DoR 阶段用 `codebuddy --acp` 2.189.0（stdio NDJSON，ACP v1）对真实 host 做并发隔离探测（脚本不入库）：并发 4 批 JSON-RPC id 关联全部精确匹配；错误隔离（-32602/-32601/-32603）未污染同批请求；不同 cwd 无串扰；进程重启后 initialize OK 且 session/new 仍 auth 阻断。据此冻结诚实基线：AC-01 Unknown（仅代理层 id 关联 OBSERVED、session/update NOT_OBSERVED）、AC-02 请求级 OBSERVED 而真实 Session 层 Unknown、AC-03 Unknown/NOT_OBSERVED。auth 失败与 NOT_OBSERVED 一律不升格 PASS。

**依赖与并发核对**：001（`d1f5fa5…`）、004（`7dbd19e…`）、005（`b974337…`）均在 `origin/main` 可达；`dev-machine-a` 当前无其他 `claimed` 任务。机 B 的 `TASK-I0.1-002` 为 `dev-machine-b` 的 Claim，不占用机 A 名额，也不构成 006 的依赖。心跳按阶段边界续写（对 120s 节奏的显式偏离，见 001 Claim 节）。

## Claim TASK-I0.1-006 — Completion

- **Claim**: `claim-i0.1-006-a-b444973e` epoch 1，dev-machine-a，base `d2cd677…`（PR #30 合入 `66619de…`）。
- **DoR**: Planner 先产出 Schema V2 计划（3 个独立 AC → SC-01/SC-02/SC-03）+ 3 条 client 场景 + adapter 描述符（AC-01/02/03 均绑定 `isolation-matrix`）；真实并发探测先行（`codebuddy --acp` 2.189.0），据此冻结诚实基线（见 Claim 节）。
- **Implementation**: PR #31 merged `4743f2d…`（head `43b5b4d…`）；`acp-concurrency-probe --print-evidence` 确定性指纹（两次逐字节一致，evidence_digest `431a56a9…`）；cargo test 全过（TC-014/TC-041/计数聚合/负向拒绝/ids 精确匹配/确定性与坏输入）、clippy -D warnings exit 0；越界检查零匹配（001/005/共享文件零 diff）；3 个 DoR 工件原样入库。
- **CR / QA**: 独立 CR/QA 子代理 APPROVE（9/9 PASS）：范围零越界、计划 schema 0 错误、adapter 描述符合 discovery allow-list、矩阵/观测逐条与真实探测基准一致、result.json 整体 NOT_TESTED + TC 仅 HARNESS_OBSERVED、干净 worktree 内 10 个文档守卫 exit 0。
- **Client gate**: 独立 client_operation_verifier run `VERIF006-20261206T024828Z-bc0e` — 3/3 场景 PASS（`VERIFIER VERDICT: PASS`），经 001 Harness Scenario Loader 执行（Build 0.1.0 (b542feb)），tested_commit_sha = `4743f2d…`；11/11 截图 sha256/bytes 复核一致（按 004/005 先例以 `.b64` + manifest 入库）；`result.json` 由本 state PR 置 PASS 并携带 `client_gate_verifier_run` 溯源。honest gaps：AX/CGEvent 模拟输入无人工操作、NSOpenPanel 键盘乱码改用文件浏览器导航、006 adapter 经 GUI Rescan 注册（快照过期恢复）、009 adapter discovery 拒绝仅记录。
- **诚实结论**: 矩阵 3 条 entry 全 Unknown（counts 0/0/3，未升格）：AC-01 代理层 id 关联 OBSERVED 而真实 session/update NOT_OBSERVED 且 auth 阻断；AC-02 请求级错误隔离 OBSERVED（-32602/-32601/-32603 未污染同批、ids 精确匹配）而真实 Session 层 Unknown；AC-03 permission_events=NOT_OBSERVED。PASS 指验证执行闭环完成，不改变能力状态。
- **解锁**: 机 A 池仅剩 TASK-I0.1-008，须等待机 B 的 002/003/007（009 已完成）全部 completed 后才可领取。

## Cross-machine State Repair（002/003/007 completion 契约，2026-12-06）

机 B 的 002（PR #33）、003（PR #36）、007（PR #41）合入后，`origin/main` 上两个守卫 FAIL：`test_main_branch_claim_protocol` 报 `TASK-I0.1-002 completion .. 'evidence_refs' is a required property`；`test_task_readiness` 报 003 卡片 `| 状态 |` 为 `completed（verified head f08bb2b，PR #36，dev-machine-b）`、007 为 `completed（claim-i0.1-007-…，…）`，与 tasks.yaml 的 `completed` 字符串不等。按先例 `60e9fed`（跨机状态修复）与 PR #29 的 009 修复，本 state PR 仅做最小修正：

- `TASK-I0.1-002`：completion 补 `evidence_refs`（5 条真实路径：SUMMARY/result/verifier round-20261206T041517Z/VERIFIER-REPORT/transport-decision/ADR-SPIKE-002）。
- `TASK-I0.1-003`：completion 补 `evidence_refs`（4 条真实路径：SUMMARY/result/verifier round-20261206T055341Z/VERIFIER-REPORT/client-scenario）；卡片状态行归一为 `completed`（verified head/PR 细节保留在 tasks.yaml completion 与本记录）。
- `TASK-I0.1-007`：completion 补 `evidence_refs`（4 条真实路径：SUMMARY/result/verifier round-20261206T073514Z/VERIFIER-REPORT/client-scenario）；卡片状态行归一为 `completed`。

未改任何任务 status/claim/verified_head/merge_commit/completed_at，未改任何 spike 内容。修复后 10/10 文档守卫在本 worktree exit 0。

## Claim TASK-I0.1-008 — Claimed

| 字段 | 值 |
|---|---|
| Task ID | TASK-I0.1-008 |
| `claim_id` | `claim-i0.1-008-a-3ae71775` |
| `claim_epoch` | `1`（改动前 008 无 `claim` 键） |
| `owner_machine` / `owner_controller` | `dev-machine-a` / `project_orchestrator` |
| `agent_runtime` | `native_subagent`（本机 `.maestro/local-worker.yaml` 实测） |
| `base_sha` | `5f2774543c59914eab1fd600be34b3e5ceb9bd07`（`origin/main` 全 40 位，PR #43 修复后） |
| `claimed_at_utc` / `heartbeat_at_utc` | `2026-12-06T08:39:56Z`（`date -u` 实测） |
| `lease_expires_at_utc` | `2026-12-06T08:49:56Z`（claimed_at + `lease_ttl_seconds: 600`） |
| `task_spec_sha256` | `a58ed86eb6f63b7f7716f7e5b87cfe64f7b7ad3ada9713b898c88df65f5d89da`（状态镜像后任务卡原始字节 sha256） |
| 状态 | `ready` → `claimed`（`readiness`、AC、write_scopes、依赖均未改；卡片仅 `\| 状态 \|` 行镜像） |

**DoR 前置已满足**：008 的 DoR CONDITION 即 D-10 PCR（强化"完成"判定），已 APPROVED 并在「Leftover Resolution」节落地为 `test_i0_1_evidence.py` 强化门（#1 八依赖 completed；#2 各自 result ∈ {PASS,UNSUPPORTED}；#3 008 result PASS + 全部 client scenario PASS；#4 ADR 含签署）。八项依赖（001/002/003/004/005/006/007/009）在 main 均 `completed` 且 result 均 `PASS`；`test_i0_1_evidence.py` 当前仅报 008 自身 result.json 与 ADR 缺失，符合预期。Planner 已产出 `TASK-EXECUTION-PLAN.yaml`（Schema V2，3 AC → SC-01..03）、`client-scenario.yaml`（3 场景）、`adapter.json`（AC-01/02→`conclusions-matrix`，AC-03→`adr-signoff`）与 `fixtures/conclusions-matrix.json` 草案（24 条能力 + 15 条风险 + 6 条 I1.1 入口条件，0 条 Unknown 升格，evidence_ref 全部存在），通过 schema/场景/adapter 校验，待实现 PR 一并入库。

**依赖与并发核对**：008 的八个依赖均已 completed（机 B 完成 002/003/007/009；机 A 完成 001/004/005/006）。`dev-machine-a` 无其他 `claimed` 任务。心跳按阶段边界续写（对 120s 节奏的显式偏离，见 001 Claim 节）。

## Claim TASK-I0.1-008 — Completion（I0.1 Exit Gate 关闭）

- **Claim**: `claim-i0.1-008-a-3ae71775` epoch 1，dev-machine-a，base `5f27745…`（PR #44 合入 `0d92c5c…`）。
- **DoR**: D-10 PCR（APPROVED）已落地为 `test_i0_1_evidence.py` 强化门；八依赖 completed 且 result 均 PASS。Planner 先产出 Schema V2 计划（3 AC → SC-01..03）+ 3 场景 + adapter（AC-01/02→conclusions-matrix，AC-03→adr-signoff）+ 结论矩阵草案。
- **Implementation**: PR #45 merged `b129746…`（head `eaa6e83…`，首提交 `3a8563d…` + CR 修正）。交付：ADR-008（八项结论 + Unknown/Unsupported 回退 + 6 条 I1.1 入口条件 + 签署段）、结论矩阵（24 能力 + 15 风险 + 6 条件，0 升格）、evidence、README/auth 自检脚本；更新 ADR 索引（docs/docs/17 追加节）、风险登记簿（docs/docs/18 追加节，RISK-009 按 CR 意见改列"未关闭/需书面接受"）、I0.1 会话记录。
- **CR / QA**: 独立 CR/QA 子代理 APPROVE（10/10）：范围零越界、plan schema 0 错误、adapter 合法、ADR 无虚构签名、矩阵无升格、result 实现阶段 NOT_TESTED 正确、干净 worktree 10 守卫 exit 0；6 条非阻断建议均按 TC-106 在合并前修正（新 Head SHA `eaa6e83`）。
- **Client gate**: 独立 client_operation_verifier run `VERIF008-20261206T085748Z-d690` — 3/3 场景 PASS（`VERIFIER VERDICT: PASS`），真实 001 Harness（Build 0.1.0 (b542feb)），tested_commit_sha = `b129746…`；8/8 截图 sha256/bytes 复核一致（`.b64` + manifest 入库）。`result.json` 由本 state PR 置 PASS 并携带 `client_gate_verifier_run` 溯源。
- **I0.1 Exit Gate**: 本 state PR 使 `python tests/test_i0_1_evidence.py`（cwd=docs）**exit 0**：八依赖 completed + result ∈ {PASS,UNSUPPORTED}、008 result PASS 且三场景 PASS、ADR 含签署记录。
- **诚实结论**: PASS 仅指 I0.1 收口验证闭环完成；能力结论保持 13 条 Unknown / 3 条 Unsupported（未升格）；ADR 签署为 Orchestrator 代理汇总（依据维护者既有批准 D-7/D-10/D-12/D-14/D-15），Tech Lead / Product 正式签字位待人工补签，未虚构自然人签名。
- **迭代状态**: I0.1 全部 9 项任务（001–009，含 009）completed；机 A / 机 B 任务池均已清空。

## I1.1 Kickoff（2026-12-06，维护者批准）

- **触发**: I0.1 收口后 `bootstrap_status=complete` / `active_iteration_status=complete`；ITER-I1.1 §3 四项进入条件逐条核对完成。本条为 Kickoff 状态 PR（`state/I1.1-kickoff`），属 DOC-045 的 serialized main state update，功能 PR 约束不变。
- **状态写入**: `active_iteration=I1.1`、`active_iteration_status=kickoff`；`tasks/tasks.yaml` 中 `TASK-I1.1-001..014` 由 `ready_for_refinement` 翻为 `ready`（`claimed=0`、`completed=0`），14 张卡 `| 状态 |` 镜像同步（DOC-045 §2.1 + `test_task_readiness` 强制）。任务总数仍 129：14 ready + 0 claimed + 9 completed + 106 ready_for_refinement。
- **D-K1 布局**: 采用 Tauri 标准布局（Rust `src-tauri/` + 前端 `src/` + CI `.github/workflows/`）。依据：14 项任务中 11 项已声明 `src-tauri/crates/*`、3 项声明 `src/features/*`；001 卡面原 prose「建立 desktop/daemon/adapter/contracts/tests/docs 目录」与其余 13 项范围不可同时成立。001 卡面 prose 与 `write_scopes` 已修正为 `[src-tauri/, src/, .github/workflows/, tests/, docs/]`。
- **D-K2 根级清单**: pnpm 工作区根置于 `src/`（`src/package.json`）。原因：`test_task_readiness` 的 write-scope 校验只接受目录前缀白名单或已存在路径，根级 `package.json` 无法在 Kickoff 时合法声明。未修改任何校验器；若后续确需根级 manifest，属流程变更，需单独批准。
- **D-K3 001 客户端门**: 判为 `client_regression_smoke`，在 I0.1 真实 Tauri Spike Client Harness（`spikes/i0.1/TASK-I0.1-001/`）上执行，Planner 必须填写 `mode_rationale`。理由：001 只改构建/CI/元数据，正式客户端要到 002 才存在；若等 002 则整条链串行化，若豁免则破坏 V1.9.2 硬门先例。
- **D-K4 双池分区**: A=`[001,003,005,006,010,011,013]`（42 SP，daemon/数据链）/ B=`[002,004,007,008,009,012,014]`（36 SP，Desktop/Scanner 链）。选择依据：全量枚举 2^13 分区，跨池依赖 5 条、跨池写范围冲突 4 条（全局 25 条写冲突中 21 条同池）、容量差 6 SP；按 SP 模拟 14/14 完成约 42 单位，B 仅在开头等 001 一次。
- **D-K5 场景字段层级（对既有判断的纠正）**: 初判曾把「14/14 任务 `client_validation.scenarios` 缺 6 个 Schema V2 字段」列为 Kickoff 阻塞。复核 `client-validation.schema.json` 后确认该 schema 对场景项设 `additionalProperties: false`，**只允许** `scenario_id/operation/acceptance_ref`，6 字段在 `tasks.yaml` 中写入即会触发守卫 FAIL。故 6 字段的权威落点是每任务的 Task Execution Plan（DOC-44 §6.3），Kickoff 不作前置阻塞，改为每任务 claim 前的执行级 DoR 硬门。
- **未做**: 未领取任何任务、未创建功能分支/Worktree、未产出实现代码；`initial_parallel_wave` 仍为空（schema 限定 `TASK-I0.1-*`）；CI 与分支保护维持 D-3 DEFERRED，`cas_verified` 仍为 false。
- **残余风险**: R-1 `TASK-I1.1-012` 的 `write_scopes` 含 `docs/`、`tests/` 过宽（跨池写冲突 4 条中 3 条由它引起），可在其 Planner 阶段收窄；R-2 机 B 的 OS/工具链未记录，且 `tauri-cli` 未安装（影响 002/012，不影响 001）。

## TASK-I1.1-001 Claim（2026-12-06，dev-machine-a）

- **序列化状态 PR**: `state/I1.1-001-claim`（DOC-045 §2.1 serialized main state update）。本 PR 只做状态写入 + DoR 前置工件，**不含任何实现代码**；功能分支与实现 PR 在其后另开。
- **依赖核对**: `TASK-I1.1-001.depends_on = [TASK-I0.1-008]`，008 在 main 为 `completed`（merge `b129746…`，PR #45/#46，verifier run `VERIF008-20261206T085748Z-d690`）。I1.1 双池中 001 属 `dev-machine-a`，该机当前无其他 `claimed` 任务（九项 I0.1 均已 completed），满足 DOC-045「one uncompleted parent task per controller」。
- **Claim 字段**
  | 字段 | 值 |
  |---|---|
  | `claim_id` | `claim-i1.1-001-a-1`（epoch 1） |
  | `owner_machine` / `owner_controller` | `dev-machine-a` / `project_orchestrator` |
  | `agent_runtime` | `native_subagent` |
  | `base_sha` | `ce65e79ab8d0cf308966ebd9b3c33eb1fbd25881`（`origin/main` 全 40 位，PR #47 merge） |
  | `claimed_at_utc` / `heartbeat_at_utc` | `2026-12-06T10:45:43Z`（`date -u` 实测） |
  | `lease_expires_at_utc` | `2026-12-06T10:55:43Z`（claimed_at + `lease_ttl_seconds: 600`） |
  | `task_spec_sha256` | `30cfbcf668ab2bdf89586a54072cc6efe00261063134d7d61105f8303565d665`（D-9 约定：状态镜像为 `claimed` 后对任务卡原始字节做 sha256） |
  | 状态 | `ready` → `claimed`（`readiness`、AC、依赖均未改；卡片仅 `\| 状态 \|` 行镜像） |
- **DoR 前置工件（本 PR 一并入库）**: `iterations/i1.1/TASK-I1.1-001/` 下 `TASK-EXECUTION-PLAN.yaml`（Schema V2，4 个 WP、六类 Gate、2 场景）、`client-scenario.yaml`（AC-01/AC-02 各一条，均 `client_regression_smoke` 且带 `mode_rationale`）、`adapter.json`（3 个只读操作，allow-list 内，无 `..` 路径、无 spawn）。计划中的 `task_spec_sha256` 与本 Claim 一致。
- **计划期对卡片的三处实质修正（非状态变更）**：
  1. `write_scopes` 的 CI 路径由 `.github/workflows/` 改为 `../.github/workflows/`（D-K6）。原因：GitHub Actions 只读取**仓库根**的 `.github/workflows/`，而本仓库 Git 根是 `<repo>/`、项目根是 `<repo>/docs/`；原声明永远不会被执行，AC-02 无法成立。该路径是本任务唯一位于 `docs/` 之外的写入，且已在卡面与 `tasks.yaml` 双向声明。
  2. `test_commands` 增加 `--manifest-path src-tauri/Cargo.toml`，消除 `cargo test --workspace` 在 `docs/` 根无 workspace 清单时的 cwd 歧义（原命令字面无法执行）。
  3. 清除 `tasks.yaml` 中 001 的 `scope` 与 `implementation_steps[0]` 残留的旧布局措辞「建立 desktop/daemon/adapter/contracts/tests/docs 目录」——该措辞在 Kickoff 时已在卡面作废，但 `tasks.yaml` 未同步，属卡面/注册表不一致。
- **新增决策**: D-K6（CI 落点，见上）、D-K7（零第三方 Rust crate + 前端仅 typescript/node:test 的依赖边界）、D-K8（TC-035 只到迁移清单门禁层、TC-045 只到依赖清点/许可证层，不夸大为端到端）。三条均写入 001 卡面「Kickoff 决策」节。
- **未做**: 未创建功能分支/Worktree、未产出任何实现代码、未置 `completion`、未把任何 Gate 记为通过。客户端门在实现 PR 合并前保持 `NOT_TESTED`。
- **残余风险**: R-01（仓库根/项目根不一致，拍平后需同步范围声明）、R-02（远端 Actions 可能不执行，届时只能记 `NOT_RUN`）、R-03（`pnpm install` 依赖网络，失败属 BLOCKED 而非 AC FAIL）。

## TASK-I1.1-001 Implementation（2026-12-06，dev-machine-a）

- **阶段心跳**（DOC-045 §9，按阶段边界续写）：`heartbeat_at_utc=2026-12-06T11:12:00Z`、`lease_expires_at_utc=2026-12-06T11:22:00Z`。这是对 120s 节奏的显式偏离（同 I0.1 001/005 的先例：serialized_main_update_pr 模式下每次心跳都是独立状态 PR，无意义）。
- **分支**: `feature/TASK-I1.1-001/impl`，base = main `594b45c`（claim PR #48 merge）。
- **交付**: 7 个 Rust crate（零第三方依赖，D-K7）+ 前端 TS 工作区（typescript 5.9.3 + `node:test`）+ `.github/workflows/ci.yml`（6 job）+ `BUILD.md` + 3 个校验脚本（`check_toolchain.py` / `lint_sql.py` / `ci_plan_sync.py`）+ `run_ci_plan.py` 复现器。
- **实测（b6c506e，已被修复轮取代，见下条）**: `cargo fmt --check` / `clippy --all-targets -D warnings` / `test --workspace` 全 exit 0（31 个测试）；`pnpm install --frozen-lockfile` / `typecheck` / `test` 全 exit 0（5 个测试）。**本行原有两处不实数字，已按独立 QA 复核更正**：原写 `run_ci_plan.py` 15/15 一致，实为 **14/15**（`sha256sum -c SHA256SUMS.txt` 该步 exit 1，因 ledger 追加后未重算摘要）；原写 `sha256sum -c` 310/310 OK，实为 **309 OK / 1 FAILED**（`iterations/PROJECT_BOOTSTRAP-ledger.md`）。守卫实测为 16 个 exit 0 **+ `test_project_launch_gates` exit 1**——该失败源于本机存在 gitignored 的 `.maestro/local-worker.yaml`（干净 clone 中 exit 0），属环境副作用，但**不是「豁免通过」**。
- **实现期计划变更 D-K9（D2「计划/契约变更」，维护者 2026-12-06 批准，`PCR-I1.1-001-001`）**: 删除 `src-tauri/rust-toolchain.toml`。实测该文件使 rustup 在每次 `cargo` 调用时尝试整包下载固定 1.98.1，本机 **37 分 40 秒**后因 `rustfmt` 组件冲突（`detected conflict: 'bin/cargo-fmt'`）失败，仅得约 53 MB 且缺 `rustc`，导致实现与 verifier 复现都会挂起。改为双重固定：CI `dtolnay/rust-toolchain@1.98.1` + `scripts/check_toolchain.py` 断言机器**实际**版本等于清单值；`Cargo.toml` 的 `rust-version` 提升为 `1.98` 作 MSRV 下限。断言「实际在跑哪个」严格于 rustup 文件「装哪个」。残余风险 R-07（本地可绕过、CI 不可绕过），完全可逆，完整记录见 `iterations/i1.1/TASK-I1.1-001/PCR-001-toolchain-pinning.md`。
- **诚实边界（b6c506e 轮）**: 原写「远端 GitHub Actions 未观测」**与事实不符**——远端确实运行过，run `47643398943`（`headSha=b6c506e`，`conclusion=failure`，失败 job `documentation guards` / 失败步 `checksum manifest`），根因与本地同一处摘要过期。`e2e_os_host` 为 `not_applicable`；TC-035/TC-045 仅到门禁/清单层（D-K8）；客户端两条场景与 CR/QA/安全门在该轮全部 `NOT_TESTED`。

### 修复轮 1（2026-12-06，Fix Implementer）

- **触发**: 独立 CR run `CR-I1.1-001-20261206T113124Z`（`CHANGES_REQUESTED`：1 BLOCKER + 6 MAJOR + 6 MINOR + 3 NIT）与独立 QA run `QA-I1.1-001-20261206T113124Z`（`FAIL`：AC-01/AC-02 均 FAIL）在 `b6c506e` 上的结论。
- **修复提交**: `fca6910`（F-01..F-11：摘要、BUILD.md 序列、adapters 路径校验、`MAX_CONCURRENT_RUNS` 4→3、`ci_plan_sync` 静默跳过、TC-045 NOTICE + `check_licenses.py`、迁移门禁边界、`lint_sql` 覆盖面、IPC 契约方法名、`paths` 过滤）→ `a901e09`（`ci-run.json` 在 `fca6910` 干净树生成 + `result.json` 仍 `NOT_TESTED`、`tested_commit_sha=fca6910` + 摘要重算）→ `7436c58`（干净副本实跑发现虚拟 workspace 下 `cargo fmt` 需 `--all`，文档单行更正 + 摘要重算）。
- **修复后实测（`7436c58`，Fix Implementer 自测，**不构成任何 Gate 通过**）**: `cargo fmt --all --check` / `clippy --all-targets -D warnings` / `test --workspace` 全 exit 0，**43 个测试**（原 31 + F-03/F-07 新增 12）；`pnpm install --frozen-lockfile` / `typecheck` / `test` 全 exit 0（5 个测试）；`run_ci_plan.py --keep-going` **17/17** 与 `expected_exit` 一致（新增 `check_licenses` 步骤）；`shasum -a 256 -c SHA256SUMS.txt` **313 条全 OK**；`git archive` 干净副本全序列全 0。
- **诚实边界**: 43 个测试与 17 个 ci-plan 步骤是修复后的真实数字，**不是**对 `b6c506e` 那轮「31 个测试 / 15 步」的追认，两轮不可混用。修复后 `7436c58` 上的 CR/QA/客户端门仍需独立角色重跑，`completion` 仍未写、`tasks.yaml` 状态仍为 `claimed`。
- **未在本轮处理的 Review 项（已登记，不隐藏）**: `m-04`（7 个 crate 之间无任何 path 依赖边，「依赖方向单向」当前为空成立，建议 002 接线时加边 + 反向边守卫）、`m-06`（GitHub Actions `uses:` 仍用可变 tag，未固定到 commit SHA，交 G-SEC 判定）。两项 CR 均标为非阻塞，但不得据此声称「分层已论证」或「供应链已固定」。
