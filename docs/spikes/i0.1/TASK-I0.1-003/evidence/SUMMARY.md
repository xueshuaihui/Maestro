# TASK-I0.1-003 — DSH CLI 安装与启动命令探测（证据摘要）

- 任务：TASK-I0.1-003（claim-i0.1-003-b13ec0aa，机 B）
- 执行机：机 B — Windows 10.0.26200 x86_64（装有 DSH；机 A 无 DSH，按 D-6 不得代为记录）
- 基线：base_commit `f2a86277da76016688f46f26e68786716e8277fd`
- 状态：**NOT_TESTED**（D-10 fail-closed：本摘要为实现者自跑证据，验收判定属独立 client_operation_verifier）

## 问题

I1.x 的 ACP Adapter 需要知道真实 DSH CLI 的安装位置、版本、启动命令、退出码、
stdio 约定、环境变量行为和安装 fingerprint。这些只能在实际装有 DSH 的机 B 上
实测；同时交付物必须能在 TASK-I0.1-009 Harness 的 `binary_fingerprint` 操作
（5 秒硬超时、`env_clear()` 空环境）里被独立 verifier 确定性复跑。

## 方法

1. **探测程序 `probe.py`**（仅标准库）：顶部做真空环境自适应
   （缺 SYSTEMROOT 时 ctypes `GetSystemDirectoryW` 自补，缺 USERPROFILE/
   LOCALAPPDATA/APPDATA 时 `SHGetFolderPathW` 补齐），内置 node.exe 与
   `@deepseek-ai/dsh/lib/bin.js` 定位（WorkBuddy 内嵌 Node 最高版本目录 →
   系统 nodejs + npm 全局两级候选，`--node/--dsh-bin` 可覆盖；失败显式
   `available=false` + `error_code`，不产 null 不伪造）。
2. **真实探测 `probe.py record`**：对真实 DSH 跑版本/帮助/退出码矩阵/三次独立
   stdio 会话/环境变量行为，生成脱敏 fixtures（`generator`/`generator_version`/
   `recorded_at_utc`，无 git_sha/自引用 sha，无密钥无 env dump）。
3. **薄执行器 `dsh-probe.exe`**（Rust，serde_json + windows-sys）：三个 verify
   场景各自**并行双实例**（单实例启动 ~3.4s，5s 操作超时内只能并行；实例级
   deadline 4.2s，超时 kill 并输出 timed_out），`verify` 默认只读不写；
   `--print-build-info` 输出 build.rs bake 的 git_sha（等于构建时 HEAD
   `410a3fba585a2ea473b2363c193ae66dcb7f7f55`）。空环境自补与 002 的 env_clear
   教训同构（GetSystemDirectoryW + SHGetFolderPathW，node 子进程最小环境集）。

## 结果（全部为本机真实实测）

| 观测项 | 实测值 |
|---|---|
| DSH CLI | `@deepseek-ai/dsh` 0.2.2-rc.5（npm 全局包，bin 入口 lib/bin.js，type: module），位于 `C:\Users\xuesh\.workbuddy\binaries\node\versions\22.23.4-6\node_modules\@deepseek-ai\dsh\` |
| Node | WorkBuddy 内嵌 v22.23.4，与 bin.js 同目录；`where dsh` 找不到全局 shim（该目录不在系统 PATH） |
| 启动 | `node.exe lib/bin.js --profile acp`；DSH_HOME 默认 `~/.dsh`（profiles: acp, desktop）；运行形态 "serve ACP until the client disconnects" |
| acp 帮助 | stdout 为用法文本（含 "Serve automation clients over Agent Client Protocol stdio."），stderr 空，exit 0 |
| acp bundle 栈 | @deepseek-ai/dsh-base + @deepseek-ai/dsh-acp-app（`--dump-config` 391 行组合树；用户层 cordis.patch.yml 覆盖） |
| desktop profile | CLI 拒绝 dump：`error: profile "desktop" is managed exclusively by the Electron application`（Electron 伴生 DeepSeek Harness.exe 44.7.0 独占；记观测，R-2，不判 FAIL） |
| 退出码矩阵 | 握手后关闭 stdin → 0；不存在 profile → 1（stderr JS 堆栈，尾行 Node.js v22.23.4）；无参数 → 1（stderr 首行 `error: --profile <name> is required`）；未知 flag → 1 |
| stdio 约定 | NDJSON：发送 initialize（protocolVersion=1）→ stdout 恰 1 行响应（protocolVersion=1、agentInfo.name=deepseek-harness-acp、version 0.0.1、mcpCapabilities.http=true、promptCapabilities image=true/audio=false、sessionCapabilities close/list/resume、authMethods=[]）；stderr 全程 0 字节 |
| 耗时 | 单实例 spawn→握手→exit 3318/3588/3475 ms（三次独立会话）；exe 并行双实例场景 3.46–3.86s |
| 环境变量 | DSH_HOME 重定向到空目录后 dump-config 仍成功；最小 env 集（SYSTEMROOT/SYSTEMDRIVE/COMSPEC/PATH/USERPROFILE/HOMEDRIVE/HOMEPATH/LOCALAPPDATA/APPDATA/TEMP/TMP）可正常启动；哨兵 MAESTRO_CANARY_SECRET_003 注入后 stdout/stderr 均无哨兵值 |
| 安装 fingerprint | npm registry 渠道 @deepseek-ai/dsh 0.2.2-rc.5；Electron 伴生 44.7.0；acp profile 用户层有 cordis.patch.yml 覆盖 |

### 必需验证矩阵（实现者自跑，全部通过）

| 命令 | exit code |
|---|---|
| `cd docs && python -m unittest discover -s spikes/i0.1/TASK-I0.1-003/tests` | 0（21 tests OK） |
| `cd docs && python spikes/i0.1/TASK-I0.1-003/probe.py --self-check` | 0 |
| `cargo test --manifest-path docs/spikes/i0.1/TASK-I0.1-003/Cargo.toml` | 0（14 tests OK） |
| `cargo clippy --manifest-path docs/spikes/i0.1/TASK-I0.1-003/Cargo.toml --all-targets -- -D warnings` | 0 |
| `cargo build --release` + 三个 verify 场景（正常环境） | 0 / 0 / 0 |
| 三个 verify 场景（Python `subprocess env={}` 真空模拟 Harness） | 0 / 0 / 0 |

## 限制

- 单机范围：全部探测来自机 B；DSH-less 主机上执行器显式 `available=false` +
  `DSH_NOT_FOUND`（BLOCKED，非 FAIL，不伪造）。
- 版本漂移：agentInfo/退出码/响应形状绑定 @deepseek-ai/dsh 0.2.2-rc.5；
  升级后漂移属 FAIL，回修复闭环，fixture 经 `record` 刷新（R-3）。
- desktop profile 无法经 CLI 观测（Electron 独占），只记拒绝观测（R-2）。
- Electron 伴生版本 44.7.0 为操作员观测值，未自动化探测文件版本。
- 时延数字来自共享构建机，运行间必然漂移；仅支撑并行双实例设计，非性能预算。

## 结论（DSH Host Profile 冻结要点）

1. **可执行定位**：WorkBuddy 内嵌 Node（最高版本目录）+ 同目录
   `node_modules/@deepseek-ai/dsh/lib/bin.js` 是本机唯一有效入口；系统 PATH 上
   无 `dsh` shim，正式 Adapter 必须按此两级候选定位，而非依赖 PATH。
2. **启动命令冻结**：`<node.exe> <bin.js> --profile acp`，DSH_HOME 默认
   `%USERPROFILE%\.dsh`，可被 DSH_HOME 重定向；运行形态为 ACP-over-stdio
   常驻（客户端断开即退出）。
3. **stdio 协议冻结**：NDJSON；initialize 请求
   `{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":1,"clientCapabilities":{}}}`
   → 恰 1 行响应，`result.protocolVersion=1`、
   `result.agentInfo.name="deepseek-harness-acp"`；成功路径 stderr 恒 0 字节，
   错误一律走 stderr。
4. **退出码契约**：0=正常握手退出，1=用法/参数错误（含坏 profile），错误文本
   只出现在 stderr。
5. **环境契约**：最小变量集即可启动；`env_clear()` 下必须由执行器自补
   SYSTEMROOT/USERPROFILE 等（Win32 API），node 子进程注入哨兵不泄漏
   （AC-03 语义）。
6. **并行约束**：单实例 ~3.4s，Adapter 侧任何对 DSH 的探活/握手必须按并行或
   常驻复用设计，串行多实例会超出 5s 操作窗口。

## 7. 独立客户端 Gate 结果（2026-12-06）

- **最终验证 Head**：`f08bb2b08458475fa53360fe49f0b68eabed1efd`（dsh-probe
  `--print-build-info` git_sha 与其逐字一致，binding=MATCH）。
- **round-20261206T055341Z（留档为历史）**：三场景全 BLOCKED——adapter.json
  顶层 description 551 字符超出 009 Harness `ADAPTER_DESCRIPTOR_INVALID_DESCRIPTION`
  （≤400）限制；CLI 直跑补充证据三场景 exit 0，PASS 不预支。
- **修复**：commit `f08bb2b` 将 description 缩至 385 字符；新 Head 上全量重跑
  必需矩阵（unittest 21 OK、self-check 0、cargo test 14 OK、clippy -D warnings
  干净、3 场景正常+真空环境 exit 0、编码契约 1301 文件 PASS）。
- **round-20261206T061912Z（最终）**：三场景全部 **PASS（HARNESS_OBSERVED）**，
  adapter 注册 rejected=0，human_checks 5/5 人工核对通过，R-1 偶发超时未复现；
  证据含 8 张截图（.png.b64 往返校验 ALL OK）、run JSON 与 UIA 日志。
- TC-001/015/105/106/108/109 全部 PASS；result.json 留档两轮 verifier 记录。
