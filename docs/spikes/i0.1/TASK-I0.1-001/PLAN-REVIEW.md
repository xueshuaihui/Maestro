# Planner Review Note — TASK-I0.1-001 Execution Plan (Schema V2)

- Plan: `task-execution-plan.yaml`（`schema_version: 2`，`base_commit 29d0efe270767f9f4f6a8def92f45fc0500b1d4a`）
- 校验：`python3 jsonschema` → **PASS**（Draft202012Validator，`docs/.maestro/schemas/task-execution-plan.schema.json`）。附加交叉核验：4 个 scenario_id 均出现在任务卡，`acceptance_ref` 恰为 AC-01..04 一一对应，六类 method 各恰好一条。
- DoR 结论：**PASS**（依赖为空、write scope 单一、无正式契约改动、非 D2/D3；全部 WP 为 D1）。Isolation 依据 `docs/40` 第15行。

## (a) 卡片固定 test_commands 覆盖不到的地方，及本计划的对策

固定文本（逐字保留，不得改写）：
`pnpm --dir spikes/i0.1/TASK-I0.1-001 test|lint|typecheck`（卡第95-97行）

1. **它们只覆盖前端 TS 的 test/lint/typecheck，不编译 Rust、不构建 .app、不启动应用。** 因此单靠这三条无法支撑 AC-01（安装/启动）与 AC-02（窗口/托盘/Daemon）。对策：WP-002..006 在保留三条固定命令的同时增加 `cargo build/test --manifest-path …` 与 `pnpm --dir … build`，AC-01/02 的最终判定交给 `real_client_operation` 的 4 个 GUI 场景，而不是自动化命令。
2. **`pnpm` 解析问题**：任务书给出的现场事实是 pnpm 不在 PATH。实测当前 `pnpm` 已解析到 `/Users/xuesh/.workbuddy/binaries/node/versions/22.23.4-6/bin/pnpm`（corepack 0.36.0 的 shim，`pnpm --version`=12.5.1），该目录 `test -w` 为真。计划仍把 `corepack enable pnpm` 作为幂等前置步骤（无 sudo、可逆），因为固定命令不可能改成 `corepack pnpm …`。
3. **隐式缺少 `install`**：三条命令不含依赖安装。计划在 bootstrap 序列显式 `pnpm --dir … install` 并提交 `pnpm-lock.yaml`，否则 CI/新机器必红。
4. **空集假绿风险**：`test` 对空套件也退出 0。因此 WP-001 的 output_contract 要求至少 1 个通过 + 1 个预期拒绝用例，且 lint/typecheck 必须作用于真实源文件。
5. **`typecheck` 只查 TS**：Rust 类型/feature 错误必须靠 `cargo build`，故列入 WP-002 的 test_commands。

## (b) 已解决的契约歧义（含 file:line）

| # | 歧义 | 采用结论 | 依据 |
|---|---|---|---|
| 1 | `client-scenario.yaml` 没有独立的 JSON Schema | manifest 顶层 `{task_id, manifest_version, scenarios[]}`，每个 scenario 采用两份 schema 的**并集**：`scenario_id/operation/acceptance_ref`（`.maestro/schemas/client-validation.schema.json:47-73`，`acceptance_ref` 正则 `^AC-[0-9]{2}$` 在第70行）+ `scenario_mode/preconditions/ui_steps/expected_result/failure_or_recovery/cleanup_steps`（`.maestro/schemas/task-execution-plan.schema.json:195-259`）。`client_regression_smoke` 才需 `mode_rationale`（同文件 261-279）。 | 两处 schema + `tests/test_client_validation_contracts.py:79-80`（缺 ui_steps 必须失败） |
| 2 | `entrypoint: …/client-harness/` 的确切语义 | `client-harness/` = 可执行安装/卸载脚本 + 验证 runbook；**Tauri 工程本体放在任务根**（`package.json`/`src/`/`src-tauri/`）。原因：`pnpm --dir` 必须在任务根直接找到 `package.json`；若把工程嵌到 `client-harness/` 内，固定命令需二次委托，脆弱且易被指造假。 | 卡第95-97行 + `docs/44:155-161` |
| 3 | 二进制能否入库 | **不能**。`docs/.gitignore:10-12` 忽略 `node_modules/`、`target/`、`dist/`。故交付源码 + `pnpm-lock.yaml` + `Cargo.lock` + `install.sh`；`.app` 以绝对路径 + SHA-256 记入 `evidence_artifact_refs`，复现命令写入 README。 | `docs/.gitignore:10-12` |
| 4 | 「自动启动 Daemon」是 OS 登录自启还是应用启动自启 | 取**应用启动自动拉起 Daemon 子进程**。写入 LaunchAgent 会落到 write scope 之外，违反隔离约束；且本任务无鉴权/IPC（属 002）。 | `docs/40:15`、`docs/44:163` |
| 5 | ADR 写在哪 | AC-04 的 ADR 以**草案**写在 `spikes/i0.1/TASK-I0.1-001/adr/`；正式 `docs/17_ADR…` 由 TASK-I0.1-008 汇总写入。 | `docs/40:49`（008 汇总 ADR）、`docs/40:72`（共享 ADR 由迭代负责人统一修改） |
| 6 | 全局证据脚本能否作为本任务 Gate | **不能**。`tests/test_i0_1_evidence.py:9` 遍历 7 个任务，001 单任务阶段必然 `Missing evidence` 并 exit 1。改用 `scripts/validate_evidence.py`（仅本任务），字段集合仍按 `docs/40:45` 与 `test_i0_1_evidence.py:18-21` 的 `task_id`/`status` 枚举。 | `tests/test_i0_1_evidence.py:9,18-21` |
| 7 | 退出语义 | 关窗口=隐藏到托盘；显式 Quit 且 `active_task=true` 时三选一（后台继续/停止并退出/取消）。 | `docs/17:29`（ADR-0016）、`docs/17:41`（G-LIFECYCLE-01） |
| 8 | bundle id / 安装位置 | spike 用 `com.maestro.spike.i0.1-001`，装 `~/Applications`；既有 `/Applications/Maestro.app` 的 `com.maestro.desktop` 不动（PlistBuddy 实测确认）。 | 任务卡 write scope + 实测 plist |

## (c) Implementer 启动序列（按序执行，附理由）

```
1  cd /Users/xuesh/www/Maestro/docs
   # 所有相对路径以 docs 为根（tests/test_i0_1_evidence.py:5）

2  test -w "$(dirname "$(which node)")"     # 预期 yes：决定 corepack enable 是否需要 sudo；实测为 yes
3  corepack enable pnpm                     # 幂等；在 node bin 目录建 pnpm/corepack shim；无 sudo；可逆（删 shim 即回退）
4  corepack pnpm --version                  # 预期 12.5.1；若与 packageManager 不一致则调整 package.json
5  mkdir -p spikes/i0.1/TASK-I0.1-001       # 新建，勿触碰其他 spikes 目录

6  写 spikes/i0.1/TASK-I0.1-001/package.json
   # scripts: test=vitest run / lint=eslint . --max-warnings 0 / typecheck=tsc --noEmit / build=tauri build
   # packageManager: pnpm@12.5.1（锁定 shim 版本）
   # 不要创建 docs 根 package.json 或 pnpm-workspace.yaml（越权，且会引入 hoisting 依赖）

7  pnpm --dir spikes/i0.1/TASK-I0.1-001 add -D @tauri-apps/cli@^2 vite @vitejs/plugin-react typescript eslint @eslint/js vitest jsdom
   pnpm --dir spikes/i0.1/TASK-I0.1-001 add react react-dom @tauri-apps/api
   # @tauri-apps/cli 是预编译 x86_64-apple-darwin 二进制，避免 cargo install（缺 cmake/pkg-config/brew）；生成 pnpm-lock.yaml

8  手写 src-tauri/{Cargo.toml,tauri.conf.json,build.rs,src/main.rs,icons/}
   # 不要用交互式 `tauri init`（需要 TTY 回答提示）；tauri.conf.json 设 identifier=com.maestro.spike.i0.1-001、
   # productName=Maestro Spike Harness I0.1-001、bundle.macOS.signingIdentity="-"（ad-hoc）
   # icons 可用 `pnpm --dir … exec tauri icon <png>` 由单张 1024png 生成，或放最小合法图标集

9  cargo build --manifest-path spikes/i0.1/TASK-I0.1-001/src-tauri/Cargo.toml
   # 先单独跑 Rust，便于把 Tauri/框架链接错误与前端错误分离

10 pnpm --dir spikes/i0.1/TASK-I0.1-001 test && pnpm --dir spikes/i0.1/TASK-I0.1-001 lint && pnpm --dir spikes/i0.1/TASK-I0.1-001 typecheck
   # 三条卡片固定命令；每步记录 exit code，作为 G-AUTO 证据

11 pnpm --dir spikes/i0.1/TASK-I0.1-001 build
   # 产物 src-tauri/target/release/bundle/macos/Maestro Spike Harness I0.1-001.app
   # 记录 codesign -dv --verbose=4 与 shasum -a 256 输出

12 bash spikes/i0.1/TASK-I0.1-001/client-harness/install.sh
   # 仅 Implementer 自测用；正式 AC-01 由验证者用 Finder 拖拽安装（场景 01）

13 python3 spikes/i0.1/TASK-I0.1-001/scripts/validate_evidence.py   # 预期 exit 0
   # 不要用 tests/test_i0_1_evidence.py（覆盖 7 个任务，必失败）

14 git status --short   # 预期只出现 spikes/i0.1/TASK-I0.1-001/ 下、且不含 node_modules/target/dist
```

## (d) 未运行构建因而 UNVERIFIED 的项

1. **UNVERIFIED**：`@tauri-apps/cli@^2` 在 macOS 26.x / x86_64 上的预编译二进制可下载且可执行（未实际安装）。
2. **UNVERIFIED**：Tauri v2 在本机（无 pkg-config/cmake/Homebrew、Xcode 26.5 + CLT）能成功链接 macOS framework 并产出 `.app`；Tauri 可能要求 `xcode-select` 已指向完整 Xcode。
3. **UNVERIFIED**：`tauri build` 在无 Developer ID 时是否自动 ad-hoc 签名，还是报 signing identity 错误；计划已给出 `signingIdentity: "-"` 与 `codesign -s - --deep` 兜底，但兜底是否足以让 Gatekeeper 放行未实测。
4. **UNVERIFIED**：macOS 26.x Gatekeeper 对 ad-hoc 未公证 App 的首次放行路径（右键→打开 是否仍有效，还是必须去系统设置手动允许）。场景 01 已把两种结果都写成可记录分支，但结论待实测。
5. **UNVERIFIED**：`pnpm --dir <path> exec tauri build` 的解析行为（推断等价于在目标目录执行），以及 `pnpm --dir <path> test` 直接触发 `test` 脚本的语义（pnpm 文档行为，低风险）。
6. **UNVERIFIED**：`packageManager: pnpm@12.5.1` 在 corepack 已缓存该版本时是否会尝试联网做签名校验；若首次 `pnpm` 卡住，回退方案是删除 `packageManager` 字段并保留 shim。
7. **UNVERIFIED**：菜单栏托盘图标在 26.x（含 notch/溢出隐藏）下的可见性与可点击性；场景 02 已写「图标被隐藏时先调整菜单栏」的恢复分支，但无法预先证明。
8. **UNVERIFIED**：单文件复用的 `--daemon` 模式在同一 `.app` 内被二次 spawn 时的 `argv`/资源路径解析（Tauri 是否允许把主二进制以参数方式再启动而不触发第二个窗口/第二个 Dock 图标）。这是 WP-003 的**最大技术不确定性**；若不可行，回退为 `[[bin]]` + `externalBin` 打包独立 daemon 可执行文件（会增加 ~1 个打包步骤，但不改变验收语义）。
9. **UNVERIFIED**：`pnpm 12.5.1` 与 Node 22.23.4 的兼容性（corepack 已提供，但未在本项目跑过 install）。

## 附：需要 Orchestrator/维护者拍板的事项

D-01 bundle id、D-02 安装位置、D-03 Tauri CLI 路径、D-05 ADR 落点 → 均为 **D1**，Planner 已给推荐，Orchestrator 可直接批准，不需上抛用户。
D-04（AC-02 是否强制 Accessibility 自动化）→ **D2**，触及强制客户端 Gate 的执行方式，需 Tech Lead 确认；推荐「人工鼠标/键盘为主」。
