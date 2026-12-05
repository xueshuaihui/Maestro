# ADR-SPIKE-001 — Desktop shell platform, packaging and limitations

Status: Draft
Date: 2026-12-05
Deciders: Desktop Implementer (author), Tech Lead (pending), TASK-I0.1-008 (consolidation owner)
Scope: TASK-I0.1-001 — Tauri v2 desktop shell + real-client Scenario Harness
Supersedes: none (draft input for docs/17_ADR架构决策与待决事项.md, written by TASK-I0.1-008)

## 1. 背景 (Context)

I0.1 需要一个可在首发开发机上真实安装、启动、并被独立验证者用鼠标/键盘操作
的 Tauri v2 客户端，用于承载后续 002–007 的真实客户端验证（DOC-044 §9）。
本机（macOS 26.6.2 / 25G83 / x86_64 / Intel）已存在生产用途的
`/Applications/Maestro.app`，其 bundle id 为 `com.maestro.desktop`。

同时，spike 阶段禁止把实验代码或产物写入生产目录，也无法取得
Developer ID 证书或公证账号，因此签名与分发策略必须在"可运行"与
"不可伪装成生产发布"之间取得平衡。

## 2. 约束 (Constraints)

- 平台：仅 macOS 26.6.2 (25G83)、x86_64；rustup 只安装了 `x86_64-apple-darwin`，
  没有 `aarch64-apple-darwin`，因此 **不产出 universal/双架构产物**。
- 签名：本机无 codesigning identity，只能 ad-hoc 签名（`codesign -s -`）；
  Apple 公证不可用。
- 隔离：不得覆盖、删除或修改 `/Applications/Maestro.app`（`com.maestro.desktop`）。
- 网络：cargo 通过本机代理访问默认 crates.io sparse index 会无限挂起，
  必须使用 rsproxy 源替换（见 §7 复现前置条件）。
- 交付：`docs/.gitignore` 忽略 `node_modules/`、`target/`、`dist/`，二进制不可入库，
  必须源码 + lockfile + 脚本复现。
- 验证：AC-01..04 只能由独立 `client_operation_verifier` 产生证据（DOC-044 §7-8）；
  Accessibility 授权未获取，托盘/Quit 的自动化点击不可用。

## 3. 候选方案 (Alternatives)

| # | 方案 | 优点 | 缺点 / 否决理由 |
|---|---|---|---|
| A | Electron 壳 | 生态成熟、无 Rust 工具链 | 与本项目 ADR-0003（Tauri）冲突，产物体积大，否决 |
| B | Tauri v2，复用 `com.maestro.desktop` + 装到 /Applications | 可测升级路径 | 会与真实应用冲突，LaunchServices 无法区分，证据不可归属，否决 |
| C | Tauri v2，独立 bundle id + 装到 `~/Applications` | 零冲突、无需提权、卸载即删目录 | 非系统级安装路径，用户 Finder 体验略弱，接受 |
| D | Tauri v1 | 更旧、文档多 | 与 ADR-0003 的 v2 决策不一致，否决 |
| E | 独立 daemon 可执行文件（sidecar） | 进程边界更清晰 | 增加打包步骤；本任务用同一二进制 `--daemon` 已可验证，暂不引入 |

## 4. 决策 (Decision)

1. **桌面框架**：Tauri v2（`tauri = "2"`，feature `tray-icon`；CLI 为 npm 包
   `@tauri-apps/cli@^2` 的预编译二进制，不 `cargo install tauri-cli`）。
2. **bundle identity**：`com.maestro.spike.i0.1-001`，产品名
   `Maestro Spike Harness I0.1-001`，版本 `0.1.0`（与 `com.maestro.desktop` 完全隔离）。
3. **安装位置**：`~/Applications`，安装/卸载脚本在动目标前校验 bundle id，
   且永不写入 `/Applications`。
4. **签名与分发**：ad-hoc 签名（`codesign -s -` / `signingIdentity: "-"`），
   **不公证**，不接自动更新。`pnpm build` 产出的 `.app` 由 Tauri 以 ad-hoc 签上
   runtime 位（`CodeDirectory v=20500`、`flags=0x10002(adhoc,runtime)`）。安装用
   `ditto` 原样复制签名、**不再二次签名**，因此构建产物与 `~/Applications` 里的
   安装产物签名一致；`scripts/install.sh` 在每次安装后对**两个产物**都做测量并打印，
   一旦两者不一致就以非 0 退出：

   ```
   $ codesign -dvvv <build output .app>   # 与 <installed .app> 结果相同
   CodeDirectory v=20500 size=39419 flags=0x10002(adhoc,runtime) hashes=1225+3 location=embedded
   Signature=adhoc
   TeamIdentifier=not set
   Runtime Version=26.5.0

   $ spctl -a -vvv -t exec "$HOME/Applications/Maestro Spike Harness I0.1-001.app"
   /Users/xuesh/Applications/Maestro Spike Harness I0.1-001.app: rejected
   $ echo $?      # spctl 的真实退出码
   3
   ```

   历史如实记录（N-2，不掩饰）：第 1 轮记录的 `flags=0x10002(adhoc,runtime)` 是
   **构建产物**的真实测量值；但当时 `install.sh` 在 `ditto` 之后又执行了
   `codesign --force --deep --sign -`，把安装产物的 CodeDirectory 从 v=20500 改写为
   v=20400 并**抹掉了 runtime 位**，所以当时**安装产物**确实是 `flags=0x2(adhoc)`。
   两个产物因此不同，证据文字描述的其实是构建产物。修复后复制不再签名，构建产物与
   安装产物报告相同的 CodeDirectory 版本与相同的 flags 标记。

   Gatekeeper 仍判定 **rejected**：ad-hoc 身份 + 未公证，runtime 位不改变这个结论，
   `spctl -a -vvv -t exec` 的真实退出码为 **3**。首次启动**必须由用户手动放行**：
   双击被拦后进入 系统设置 → 隐私与安全性 → "仍要打开"，或右键 → 打开；
   脚本与仓库中不使用 `xattr -d com.apple.quarantine` 之类静默绕过。
   GUI 中实际点击"仍要打开"的路径属客户端验证者（AC-01），本 ADR 记为 NOT_TESTED。
5. **平台范围**：仅声明 macOS 26.6.2 / x86_64 实测；Apple Silicon 与其它 OS
   一律 `NOT_TESTED`，不得外推。
6. **生命周期**（与 ADR-0016 / G-LIFECYCLE-01 一致）：关闭窗口 = 隐藏到托盘；
   托盘菜单恰为 Show Window / Daemon Status / Quit；退出只有显式 Quit 一条路径，
   且当 active task 开启时必须经三按钮模态框（Cancel / Keep running in background /
   Stop task and quit）。
7. **Daemon 形态**：同一二进制 `--daemon` 模式，应用启动时 spawn，父进程消失即自杀，
   心跳写 `heartbeat.json`（pid/started_at_utc/seq/correlation_id）。
8. **ADR 落点**：本草案留在 `spikes/i0.1/TASK-I0.1-001/adr/`；正式 ADR 由
   TASK-I0.1-008 汇总写入 `docs/17_ADR架构决策与待决事项.md`。

## 5. 后果 (Consequences)

正面：
- 与生产应用零交互冲突，证据中的 bundle id / 路径可唯一归属本 spike。
- 无需提权即可安装、卸载、重装，客户端验证可重复。
- 生命周期行为（关窗即隐藏 / 显式退出 / 活动任务保护）成为后续任务可复用的 Harness 基线。

负面 / 风险：
- ad-hoc 未公证（构建/安装产物都带 runtime 位，但 ad-hoc 身份下 `spctl` 仍实测 **rejected**，
  真实退出码 3）：首启必须人工放行，
  AC-01 存在被判定 BLOCKED 的真实风险（已实测，不再是"可能"）。
- 只覆盖 Intel + 单 OS，结论不可外推到 Apple Silicon。
- `~/Applications` 不是系统级安装，若后续要求验证"系统级安装/升级"，需升级为 D2 决策。
- 无自动更新：升级路径未验证。
- 托盘与 Quit 的人工验证成本高（每次修复产生新 SHA 都需重跑）。

未验证项在本 ADR 与 `platform-behavior-matrix.yaml` 中均保持 `NOT_TESTED`。

## 6. 验证证据 (Verification evidence)

| 断言 | 证据位置 | 状态 |
|---|---|---|
| .app 可构建（`pnpm build`）且 bundle id 正确 | `evidence/summary.md` 构建记录 + `client-harness/install.sh` 输出 | 见 result.json |
| 关窗隐藏 / 托盘三项 / 显式 Quit / 活动任务保护 | `client-scenario.yaml` 场景 02（人工执行） | NOT_TESTED（待独立验证者） |
| Manifest 加载 + ADAPTER_UNAVAILABLE + 脱敏日志 | 场景 03 + `src/lib/*.test.ts`、`src-tauri/src/redact.rs` 单测 | 自动化：PASS；客户端：NOT_TESTED |
| 本 ADR 与平台矩阵在真实窗口中一致 | 场景 04 | NOT_TESTED |
| Gatekeeper / 签名 | `codesign -dvvv`、`spctl -a -vvv -t exec` 在**构建产物与已安装 bundle 两者**上的原始输出（两者均为 `flags=0x10002(adhoc,runtime)`、`rejected`、spctl 退出码 3） | 实测，见 environment.json signing 与 install.sh 输出；GUI 首启放行动作 NOT_TESTED |

## 7. 复现前置条件 (Reproduction preconditions)

```bash
# 本机 cargo 走默认源会挂起，必须做源替换（仅环境变量，不写全局配置）
export CARGO_SOURCE_CRATES_IO_REPLACE_WITH=rsproxy-sparse
export CARGO_SOURCE_RSPROXY_SPARSE_REGISTRY="sparse+https://rsproxy.cn/index/"
cd docs
pnpm --dir spikes/i0.1/TASK-I0.1-001 install
pnpm --dir spikes/i0.1/TASK-I0.1-001 build        # tauri build，产出 .app
bash spikes/i0.1/TASK-I0.1-001/client-harness/install.sh
# 安装脚本最后会打印构建产物与安装产物各自的 signature(...) 行、
# codesign_flags / spctl_verdict / spctl 退出码与 spctl_exit_code_recheck，
# 这些值必须与 evidence/environment.json 的 signing 段逐字一致。
```

## 8. 参与角色 (Participants)

- 提案 / 实现：Desktop Implementer（TASK-I0.1-001）
- 计划与决策分级：Task Planner（D-01..D-05，均 D1，D-04 待 Tech Lead 确认）
- 待签署：Tech Lead、独立 Code Reviewer、QA Verifier、Client Operation Verifier
- 汇总入正式 ADR：TASK-I0.1-008
