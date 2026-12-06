# TASK-I0.1-007 执行摘要 — Git Worktree 与 Host 权限边界 Spike

- 任务：TASK-I0.1-007（claim-i0.1-007-9e17d0ea，dev-machine-b）
- base_commit：`2a7c955949849f0534f8b948a19a981f4bbb5558`（claim PR merge）
- 执行者：Implementer Subagent（自测证据，非客户端验收证据；D-10 fail-closed，`evidence/result.json` 初始 status=NOT_TESTED）

## 1. 问题

Maestro 需要为每个并行任务提供独立可写的 Git worktree 工作区，并拒绝一切越界路径；同时必须诚实回答 DSH Host 到底"强制"了哪些能力边界（cwd、permission、sandbox 等），而不是把"传了参数"当成"强制执行"（docs/11 §33 的告诫）。本 Spike 要回答两个问题：

1. git worktree 的真实行为矩阵：add/list/remove、dirty 状态、冲突、路径授权能到什么程度？
2. DSH ACP Host 声明了什么、能实测什么、什么必须老实留 unknown？

## 2. 方法

- **执行器**：`worktree-spike.exe`（Rust 薄执行器，lib+bin，serde_json + windows-sys）。所有 git 调用经 `gitx::run_git` —— 固定 executable + 参数数组，绝不 shell 拼接（docs/30 §30）；每次探测用 `GitIsolation` 构造临时 HOME + `GIT_CONFIG_NOSYSTEM=1` + 空 GLOBAL/SYSTEM 配置，不继承宿主配置。
- **守卫层**：`guard::evaluate` 单一决策点，七类拒绝码（UNC / `..` / 跨卷 / `.git` 内部 / 越界根 / symlink-junction 逃逸 / 非空目录）；UNC 与跨卷是纯字符串检查，在一切文件系统访问之前执行（R-4）。
- **场景**：`verify --scenario <worktree-parallel-paths|dangerous-path-rejection|host-enforcement-matrix>`，各自输出一行 NDJSON（assertions 逐条），exit 0 = 全过；临时目录全部在 `%TEMP%\maestro-i0.1-007-*`，结束清理。
- **record**：真实探测再次运行后生成两份 fixtures（generator/generator_version/recorded_at_utc，无 git_sha 自引用、无密钥、无 env dump）。

## 3. 结果（全部为本机实测）

### 3.1 Worktree 行为矩阵（AC-01 / TC-017，场景 12/12 断言通过）

| 操作 | 实测结果 |
|---|---|
| `worktree add <path> -b <branch>` | exit 0 |
| `worktree list --porcelain` | worktree/HEAD/branch 三元组（+bare/detached 标记） |
| 并行双 worktree（不同分支）各自并发 write+commit | 两个线程同时 commit 均成功（各 worktree index 独立） |
| 两工作区 canonical 路径 | 互异且无前缀包含（`paths_are_disjoint`） |
| dirty（未提交修改 + 未跟踪文件） | `status --porcelain` 可观测；list 正常；主仓 HEAD 不变 |
| `worktree remove`（dirty） | **被 git 拒绝** exit 128 "contains modified or untracked files, use --force" |
| `worktree remove`（clean） | exit 0 |
| 同路径复用（remove 后再 add） | exit 0（路径可回收复用） |
| `worktree add <path> <branch-already-checked-out>` | **exit 128**，"fatal: 'feat/re' is already used by worktree at …"（TC-030 git 层建模） |
| `worktree add <path> -b <existing-branch>` | **exit 255**（非 128！），"fatal: a branch named 'feat/re' already exists" |
| `checkout -- .` + `clean -fd` | 恢复路径：tracked 还原 + untracked 清除后 remove 才能成功 |

**AC-01 结论**：两个独立任务可以在同一临时仓库下并行持有路径互异的 worktree 并同时写、同时 commit；"同一 Worktree 同时只允许一个写任务"由 git 的单检出强制（exit 128）+ 守卫拒绝越界删除共同保证（TC-030 建模）。

### 3.2 守卫拒绝矩阵（AC-02 / TC-036，场景 12/12 断言通过）

| 案例 | rejected_by | error_code / 实测 |
|---|---|---|
| `..\` 穿越 | guard | `GUARD_TRAVERSAL_REJECTED` |
| UNC `\\server\share\wt`（仅构造，未访问） | guard | `GUARD_UNC_PATH_REJECTED` |
| 跨卷 `D:\…`（仅构造，未访问） | guard | `GUARD_VOLUME_ESCAPE_REJECTED` |
| symlink/junction 指向管理根之外 | guard | `GUARD_SYMLINK_ESCAPE_REJECTED`（本机无目录 symlink 特权 WinError 1314，实测用 junction `mklink /J` 免提权构造，canonicalize 解析后越界即拒） |
| `.git` 内部路径 | guard | `GUARD_DOT_GIT_INTERNAL_REJECTED` |
| 已存在非空目录 | guard | `GUARD_EXISTING_NON_EMPTY_DIR_REJECTED` |
| 根外路径 | guard | `GUARD_OUTSIDE_ROOT_REJECTED` |
| 越界删除（根外 remove 请求） | guard | git 未被调用（`git_invoked=false`） |
| 同分支二次检出 | git | exit 128 + "already used by worktree" |
| `-b` 已存在分支名 | git | exit 255 + "already exists" |

**AC-02 结论**：所有拒绝真实发生——guard 拒绝时 git 从未被 spawn，git 拒绝时记录真实 stderr 与退出码。

### 3.3 Host enforcement matrix（AC-03，场景 7/7 断言通过）

可实测项（真值，带证据）：

- `process.cwd_acceptance=true`（enforced_by_os）：以 cwd=<临时目录> spawn DSH acp 实例并完成 initialize 握手 —— **进程级** cwd 接受实测；工具级强制 unknown。
- `transport.stdio_separation=true`（enforced_by_os）：TASK-I0.1-003 已合并证据（stdout 恰 1 行 NDJSON、stderr 0 字节），本任务每次握手复测一致。
- `worktree_safe=true`（best_effort，Maestro 自测 key 非 ACP 标准能力）：由本任务 AC-01/AC-02 场景的守卫 + git 单检出强制实测支撑。
- initialize 协议版本=1、agentInfo={deepseek-harness-acp, 0.0.1}、agentCapabilities 声明集（mcpCapabilities.http=true；promptCapabilities{image,audio,embeddedContext}；sessionCapabilities{close,list,resume}）实时握手与 fixture frozen_declared 逐字节一致。

unknown 项（诚实分类，`evidence_source=not_measured_no_authenticated_session`）：`session.create/list/resume/load/cancel/close`、`prompt.idempotency`、`prompt.concurrent_acceptance`、`stream.state_updates`、`tool_events`、`permission_requests`、`file_events`、`additional_directories`、`structured_output` —— 全部需要真实认证会话/prompt 才能测量，本机无可自动化 DSH 会话凭据。分类规则：**声明但未实测 → best_effort；未声明且未实测 → unsupported**（docs/11 §5 四级分类；值域 true/false/unknown/partial + evidence_source + detected_at_utc，docs/06）。矩阵共 17 条，两处 true + 15 处 unknown。

### 3.4 环境观测（R-2）

- 宿主 `%USERPROFILE%\.gitconfig` 确有 `[safe] directory = *`（所有权检查放宽）——以只读文件观测方式记入 fixtures；探测本身全程配置隔离。
- 实测 git 版本 **2.56.1.windows.2**（C:/Program Files/Git/cmd/git.exe；kickoff 简报的 2.55.0.windows.3 与今日实机不符，按实测记录）。
- 实测退出码矩阵与 git 版本相关（128 / 255 / 128），已按实测冻结进 fixtures。

## 4. 验证矩阵（全部已运行，exit code 实录）

| 命令 | exit code |
|---|---|
| `cargo test --manifest-path docs/spikes/i0.1/TASK-I0.1-007/Cargo.toml` | 0（lib 33 + integration 9，含真实 git 集成测试；DSH 不可用路径显式 SKIP） |
| `cargo clippy … --all-targets -- -D warnings` | 0 |
| `cargo build --release` | 0 |
| 三场景 verify（正常环境） | 0 / 0 / 0（host 场景 ~3.7s） |
| 三场景 verify（Python `subprocess.Popen(env={})` 真空） | 0 / 0 / 0（git 场景 <2s，host 场景 ~3.8s） |
| `worktree-spike.exe --print-build-info` git_sha | `bfbdf83…` = `git rev-parse HEAD`（MATCH） |
| `cd docs && python tests/test_doc_encoding.py` | 0 |
| `cd docs && python tests/test_agent_orchestration_contracts.py` | 0 |
| 场景运行后 `tasklist` | 无残留 git / worktree-spike / node 进程 |

## 5. 限制

1. 单机证据（机 B）；机 A 无 DSH，不得代产证据（D-6）。DSH/Git 缺失时场景显式 `available=false + error_code`（BLOCKED），不伪造。
2. 无认证 DSH 会话 → 所有会话驱动能力只能 unknown；本矩阵是"声明集 + 进程级实测 + 守卫自测"的诚实下界，不是完整能力清单。
3. symlink 无特权 → junction 替代（canonicalize 等效解析）；junction 也建不出来时记 skip，不伪造拒绝。
4. UNC/跨卷仅构造字符串，从未访问（R-4）。
5. 并行双 DSH record 握手偶发冷启动竞争（~3.4–3.9s/实例，R-1）：record 内置一次诚实顺序重试；verify 场景仅单实例 spawn，实测 3.7–3.9s < 5s。
6. `safe.directory=*` 仅影响宿主环境，探测已隔离；但该观测说明**生产环境**不能依赖 git 所有权检查作为安全边界（R-2）。

## 6. 结论与冻结要点

- 交付 `Worktree Spike` + `Host enforcement matrix`：git worktree 行为矩阵、七类守卫拒绝、TC-030 双层建模全部实测；fixtures 由 `record` 真实生成并冻结。
- **可实测项**（冻结）：initialize protocolVersion=1；agentCapabilities/agentInfo 声明集；进程级 cwd 接受；stdio 分离（003 证据复用）；worktree_safe（本任务自测）。
- **unknown 项**（冻结，全部带 not_measured 原因）：全部 session 依赖 / prompt 依赖 / 事件流 / permission / additional_directories / structured_output 能力。
- **漂移闭环**：agentCapabilities 漂移即 FAIL（R-3），重跑 record 刷新；`timed_out` 类失败允许重跑一次留档，其他断言失败不得洗白（R-1）。
- 下一步：独立 client_operation_verifier 在真实 Harness 中执行三条冻结场景（CLIENT-TASK-I0.1-007-01..03），全部 OBSERVED 前本任务保持 NOT_TESTED。

## 7. 独立客户端 Gate 结果（2026-12-06）

- **验证 Head**：`973b335415ab8f9565b5dbf3b20f9320bd97079e`（worktree-spike
  `--print-build-info` git_sha 与其逐字一致，binding=MATCH，无重建）。
- **round-20261206T073514Z（留档为历史）**：三场景行为判据全 PASS（HARNESS_OBSERVED、
  exit 0、ok=true、adapter 注册 rejected=0），正式 BLOCKED 仅因证据通道——宿主安全
  策略拒绝 PowerShell Add-Type 截屏；verifier 不接受无 UI 暴露的 fixture 交叉核对。
- **修复（零代码变更）**：截图改用 003 Gate 已验证的 `uiautomation.Bitmap.FromControl`
  GDI 通道；场景 03 fixture 以磁盘只读直读逐字段对账（logs/fixture-crosscheck.json
  全 match），报告中如实记录"UI 未单独暴露 read_text_file 操作，与 003 先例同构"。
- **round-20261206T074646Z（最终）**：三场景全部 **PASS（HARNESS_OBSERVED）**，
  零重跑：01 12/12 断言（并行路径互异、并行写提交、dirty 拒删 exit 128、移除后可复用）；
  02 guard 7 类真实拒绝 + G2 git exit 128 / G3 exit 255；03 真实 DSH 握手、
  capabilities 无漂移、matrix 恰 17 条、14 条 unknown 全带 not_measured 原因；
  6 张截图 .png.b64 往返校验 ALL OK；human_checks 6/6。
- TC-017/030/036/105/106/108/109 全部 PASS；result.json 留档两轮 verifier 记录。
- 流程备注：本实现曾因编排失误在 CR 前被提前合并（PR #39），已按 D-7 以 revert
  PR #40 回退；本次合并发生在 CR APPROVE + QA PASS + 客户端 Gate PASS 之后。
