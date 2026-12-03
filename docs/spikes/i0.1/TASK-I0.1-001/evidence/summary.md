# TASK-I0.1-001 证据总结：Tauri v2 桌面壳与 Windows 11 行为

## 1. 问题

Maestro V1.0 首个迭代需要确定：Tauri v2 在首发 OS（Windows 11）上能否支撑主窗口、系统托盘、Daemon 生命周期与通知通道这四类桌面行为，以及各自的平台限制。本 Spike 只回答“能不能、有什么限制”，不产出生产代码。

## 2. 方法

- 在 `spikes/i0.1/TASK-I0.1-001/` 内建立独立的 Tauri v2 应用（Rust 壳 + 静态前端 + Node 子进程冒充 Daemon），不触碰 `src/`、`src-tauri/` 生产路径。
- 把行为断言做成可执行自检：应用带 `--self-check` 启动后按 8 个阶段顺序执行，每步记录 `expected` / `observed`，最后输出机器可读 JSON 并据此决定进程退出码（PASS=0，其余=2）。
- 关键判据不靠“函数没报错”，而是观测可独立复核的事实：心跳必须连续两拍（`seq>=2`）、崩溃后必须是新 pid、窗口可见性同时由应用内 API 和外部 Win32 `EnumWindows` 双侧确认。
- Daemon 部分另外提供 `--headless-daemon` 模式，在无 GUI 的普通进程中复核同一套 supervisor 逻辑，用于交叉验证。

复现命令见 `README.md`。

## 3. 结果

10 个用例：**8 PASS、2 NOT_TESTED、0 FAIL、0 BLOCKED**。

| 用例 | 结论 | 关键观察 |
|---|---|---|
| TC-043-W1 主窗口创建 | PASS | 960×640 逻辑尺寸，scale_factor=1；OS 侧枚举到 `class=Tauri Window`、`visible=true`、976×679 |
| TC-043-W2 显示/隐藏 | PASS | show→visible=true，hide→visible=false，往返成立 |
| TC-043-T1 托盘与菜单 | PASS | 托盘创建成功，菜单项 `show`、`quit` |
| TC-043-D1 Daemon 自动启动 | PASS | 子进程 pid=29380，连续心跳 2 拍，age=7ms |
| TC-043-D2 崩溃后重启 | PASS | kill 后不再存活，重启得新 pid=17780，心跳恢复 |
| TC-043-G1 活动任务关闭保护 | PASS | active_tasks=2 时 `close()` 被阻止，窗口存活，决策记录 `blocked` |
| TC-043-N1 通知权限与发送 | PASS | Granted→Granted→Granted，`show()` 返回 Ok |
| TC-043-N2 点击回调 | NOT_TESTED | 回调注册成功，但无法产生真实点击 |
| TC-043-N3 拒绝权限降级 | NOT_TESTED | 桌面端恒为 Granted，无法构造拒绝态 |
| TC-043-Q1 显式退出停止 Daemon | PASS | 停止后进程不再存活，心跳文件清除 |

## 4. 一个必须写清的环境坑（重要）

首次运行自检时进程**永久挂起**：窗口句柄已创建、WebView2 子进程也在，但 CPU 只有 0.06s，`setup` 钩子从未执行。定位过程与结论：

1. 加阶段探针后确认：日志停在 `build() returned, entering app.run`，事件循环连一个事件都没派发过，`RunEvent::Ready` 从未到达 → 卡点在 tao 事件循环启动，不在用例逻辑。
2. 用同 crate 的极简对照二进制（无插件、无托盘）复现同样挂起。
3. **把窗口定义去掉（`windows: []`）后，`setup`、`Ready`、`MainEventsCleared` 全部正常** → 排除事件循环本身，锁定 WebView2 建窗。
4. `--disable-gpu`、`visible:true` 均无效。
5. `WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS="--no-sandbox --single-process --disable-gpu"` 后立即正常 → 根因是 **Chromium 多进程沙箱在当前 Agent 沙箱上下文中无法完成子进程创建，主线程等待建窗回调死锁**。

因此：

- 本次 GUI 证据是在带上述环境变量的条件下取得的，`environment.json` 中已标注 `workaround_is_product_recommendation: false`。
- **该参数是绕过本机执行沙箱的手段，不是产品建议。** 正常桌面环境是否需要该参数、不加参数是否同样正常，本 Spike 未验证（NOT_TESTED），不能推断。
- 对 I1.1 的直接影响：CI/自动化里想跑 Tauri GUI 测试，必须先解决“无交互会话下 WebView2 建窗”的问题，否则 GUI 自动化会以挂起而不是失败的形式出现——挂起比失败更难查，建议在 CI 里加超时。

## 5. 限制

- **任务卡验收未完全闭合**：验收标准要求“点击回调和拒绝权限降级可复现”，这两项为 NOT_TESTED，需要通过人工交互补测（点一下通知；在系统设置里临时关闭本应用通知权限）。
- 托盘图标、通知 Toast 的视觉效果未做屏幕截图确认（出于隐私考虑未采集桌面画面），只验证了 API 与 OS 侧窗口对象。
- 未构建安装包：验收标准中的“安装运行通过”目前仅以 debug 二进制直接运行为依据，msi/nsis 打包与安装未做。
- Rust 目标为 `x86_64-pc-windows-gnu`，本机无 MSVC Build Tools；MSVC 目标下的行为差异未测。GNU 目标首次构建曾因缺 `dlltool.exe` 卡死 24 分钟，需把 `C:\msys64\mingw64\bin` 加入 PATH（已写入 README）。
- 仅 Windows 11 26200 单机验证，macOS/Linux 未测。

## 6. 结论

Tauri v2 可以作为 Maestro 桌面壳的基础：窗口生命周期、托盘、Daemon 启停/崩溃重启、活动任务关闭保护、通知发送链路在 Windows 11 上均实测可用，未发现阻塞性缺陷。

需要在 I1.1 之前补齐的三件事：**通知点击回调与拒绝权限降级的实测**、**打包安装验证**、**GUI 在无交互会话（CI）下的启动可行性**。这三项决定 I1.1 的构建链和测试策略，建议写入 ADR 而非留到实现阶段才发现。
