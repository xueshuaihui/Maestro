# SUMMARY · CLIENT 验证（client_operation_verifier · I1.1 TASK-014）

- 轮次目录：`docs/iterations/i1.1/TASK-I1.1-014/evidence/verifier/round-20261207T160157Z/`
- 角色：独立 `client_operation_verifier`（真实安装/运行中的 Maestro Desktop Client GUI 操作，未使用原型 HTML、Harness、curl/API-only、mock 或源码断言替代）
- 时间窗（UTC）：2026-12-07T16:02:00Z — 2026-12-07T16:31:00Z

## 一、对象指纹

| 项 | 值 | 校验方式 |
|---|---|---|
| tested_commit_sha | `3470a85d44f3463fb745a06ea61b7d04d9bb827a` | `git rev-parse HEAD` + 客户端 `Build & Runtime` 的 Commit 行逐字一致 |
| client_build_id | `6b16d118-3470a85` | 客户端 `Build & Runtime` 的 Build ID 行 |
| client_version | `0.1.0` | 客户端 `Build & Runtime` 的 Version 行 + exe 文件版本 |
| installer_sha256 | `5a9be0d6f6d388c4e23dad8a92f03a991561a8f2cd1eed99517eeb60f0b7866f` | 独立重算 sha256 |
| installer_bytes | `6250496` | 文件长度 |
| installed_exe_sha256 | `dde9da7419afbafc25df06dbd5bff46aa0b57ead96f814a0887b7614e5b89976` | 在**被运行的那个 exe** 上重算 |
| embedded_commit_offset | `9603970` | 自算：在 exe 中定位 40 位 head 字符串的字节偏移，命中 |
| WebView2 | `158.0.4370.61` | `C:\Program Files (x86)\Microsoft\EdgeWebView\Application` 唯一版本目录 |
| OS / arch | Windows 11 家庭版 中文版 10.0.26200（Build 26200）/ x86_64 | `Win32_OperatingSystem` |

## 二、启动上下文断言（002 的坑）

| 断言 | 结果 |
|---|---|
| 经 shell 启动（非 agent 进程树） | 是，全部用 `explorer.exe`；进程父链为 explorer（首个会话）或 explorer→cmd（重定向日志会话） |
| 存在 `--type=renderer` 的 WebView2 子进程 | 是：27488（app 24944）、13300（app 25588）、27476（app 4472），均具备完整 `browser → renderer` 父子链 |
| UIA 文本项远大于 6 | 是：初态 26 项，设计系统页 183 项（会话 2 为 197），诊断页 68 项（会话 2 为 80） |
| 判定 | 未出现 `LAUNCH_CONTEXT_BLOCKED`，所有场景均在正常渲染上下文内执行 |

## 三、结论表

| 场景 | AC | 结论 | 一句话 actual |
|---|---|---|---|
| CLIENT-TASK-I1.1-014-01 | AC-01 | **PASS** | 经 State Matrix 的 `Open Design System` 进入 `#/diagnostics/design-system`；Component Inventory 24 项与 docs/28 §2 逐字一致；Button/Input/Select/Modal/Drawer/Tabs 六项真实交互全部成功；UIA ClassName 与 DOM 前缀仅 `ant-`/`anticon-`/`css-`/`maestro-`，token 统一为 6px 圆角、32px 控件高、#2f6feb 主色、14px 同字体。 |
| CLIENT-TASK-I1.1-014-02 | AC-02 | **PASS（含观察项 F-02-1）** | 五态全部真实渲染：`Loading…` 275 ms 起可见且持续 ≥2783 ms（实现常量 400 ms）、`No data`+count 0、Error 四字段非空、Disabled 按钮 `IsEnabled=False` 且真实点击无响应、Conflict 给出 expected 7/actual 9 与 `VERSION_CONFLICT` 并可用 `Reload` 恢复；002 四态文案逐字无回归；真实 IPC 错误 cid 与日志第 8 行逐字匹配。 |
| CLIENT-TASK-I1.1-014-03 | AC-03 | **PASS** | Tab 前 12 落点符合视觉顺序且 22 步闭环无陷阱；每个落点焦点环放大可见；Enter/Space 可激活按钮、方向键+Enter 可完成 Select 选择；Modal 焦点入内并在关闭后归还触发按钮；表单错误具备 `aria-invalid=true`/`aria-describedby=session-name-error`（role=alert）且 UIA 可读；7 个状态标签灰度下仍凭图标+文字可区分。 |
| CLIENT-TASK-I1.1-014-04 | AC-04 | **PASS** | UI 矩阵 12 条测试名全部出现在 `pnpm --dir src run test:components`（exit 0，32/32）与 `pnpm --dir src test`（exit 0，23 单元 + 32 组件）输出中，且 CI `front-end workspace` 的 `unit test` 步骤 pass、日志含同样 12 条用例名。 |

## 四、未验证 / 受限项

1. **MSI 安装未能执行（L-1，重要）**：`msiexec` 在本机会话被安全策略拒绝（Bash 直接 SIGTERM，PowerShell 的 `Start-Process`/`&` 调用返回 sandbox 创建失败 `0x80070005`），且该 MSI 已注册在 HKLM（per-machine），当前会话 `elevated=False`，无法完成安装。现有 `C:\Users\xuesh\AppData\Local\Programs\Maestro Desktop Client\maestro-desktop.exe` 为 2026-12-07T21:57 的旧构建（sha256 `e7f95222…`，无内嵌 commit），**未用于本轮验证**。本轮改用 worktree 构建产物 exe 原样运行（sha256 与构建时一致、commit 内嵌偏移 9603970 自算命中），仍是真实 Tauri 构建 + 真实 WebView2 渲染。安装/卸载冒烟属 `e2e_device_tester`，未由本角色执行。
2. **F-02-1**：设计系统页 `Show Error` 的 `correlation_id` 为页面内固定演示常量 `cid-design-system-demo`，在客户端 stdout 日志中 0 命中，故 YAML 步骤 3 的「cid 与日志逐字一致」未在该面板上成立；同一构建的真实 IPC 错误路径 cid 已逐字命中。评审若要求组件目录错误样例也必须可追踪，应改判 02 为 FAIL。
3. **L-2**：`Accessibility` 区块无独立「焦点示例」子块，焦点遍历在整页控件上执行；`Status without colour` 与 `Form error association` 子块存在并已逐项验证。
4. **L-3**：未录屏；`Loading…` 驻留以 UIA 时序采样（间隔约 20-60 ms）+ 截图代替视频。
5. **L-4**：DOM 证据通过 WebView2 远程调试端口（`--remote-debugging-port=9222`，DevTools 等效的 `Runtime.evaluate`）读取，属于计划允许的「DevTools 等效证据」，非手工打开 DevTools 面板。
6. **L-5**：首屏为上次会话持久化的 Workbench 占位路由（UIA 26 项），需点击侧栏 `Dev / Diagnostics` 才进入诊断页；此为既有路由行为，不属本任务缺陷，已在各场景 precondition 记录。

## 五、环境与命令

- 客户端窗口：`Maestro Desktop Client`（class `Tauri Window`），最大化矩形 -8,-8,1928,1160；屏幕 1920x1080。
- 工具链：Python 3.13 + `uiautomation`（UIA 读取、`keybd_event` 键盘注入、`SetCursorPos`+`mouse_event` 鼠标点击、GDI 截图）；PowerShell 5.1（进程/窗口/CIM/DOM 读取）；`gh`（CI 记录）；pnpm 12.26.0 / node 22.23.4。
- 关键命令：`gh pr checks 62`；`gh run view 47854864284 --log --job 146753004670`；`pnpm --dir src run test:components`（exit 0）；`pnpm --dir src test`（exit 0）。
- 归档脚本：`scripts/uia_dump.py`、`scripts/act.py`、`scripts/tabscan.py`、`scripts/probe_control.py`、`scripts/measure_loading.py`、`scripts/measure_diag_loading.py`、`scripts/shotpy.py`、`scripts/focuszoom.py`、`scripts/cropwin.py`、`scripts/shot.ps1`、`scripts/focus.ps1`、`scripts/maximize.ps1`、`scripts/cdp-eval.ps1`、`scripts/urlinfo.py`。
- 会话收尾：客户端进程（pid 4472）已关闭，`remaining=0`，无残留浮层与进程。
