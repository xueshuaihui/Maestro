# ABORTED — 编排侧窗口定位探测（无场景结论）

本目录是编排侧为定位「UIA 按窗口名搜索超时」而做的探测，**不是** client_operation_verifier 的取证轮次，
不产出任何 PASS/FAIL，不得被引用为 AC-01/02/03 的证据。

## 目的
用 `FindWindowW` + `ControlFromHandle` 绕过 UIA 根搜索，确认窗口存在且可读。

## 结论
窗口存在（`Tauri Window` / `Maestro Desktop Client`），但**窗口不在前台时** Chromium 只暴露 8–53 个节点；
`SetForegroundWindow` 后节点数升至 178、文本项 118，Daemon Health 字段完整可读。
该结论被 verifier 轮次（`round-20261208T140420Z`）采纳为定位方法。

## 遗留
- `process/stale-runtime-before-cleanup.json`：清理前 `daemon.json` 的快照（`token` 已脱敏），
  被 `../../e2e/E2E-INSTALL-LAUNCH-EXIT-UNINSTALL.md` §6.2 引用。
- 其余文件（截图/日志/脚本）为探测过程产物，无判定意义。
