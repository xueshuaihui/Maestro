# PCR-I1.1-016-001 — 客户端验证平台口径对齐：Windows 可执行 + macOS 仅构建（D2）

| 字段 | 记录 |
|---|---|
| PCR ID | `PCR-I1.1-016-001` |
| 任务 | `TASK-I1.1-016`（主）/ `TASK-I1.1-017`（同池、同口径，claim 时对齐） |
| 决策级别 | **D2**（验证口径/状态声明变更；不改 AC、契约版本、write scope 或交付面） |
| 提出 | Main State Writer / `dev-machine-b` claim 会话（2026-12-09 01:26 +08:00） |
| 审批载体 | 维护者当前不可达。依本会话操作指令「自授权并在 PR 中标记待确认」记录本 PCR；**未获维护者确认前不视为最终批准** |
| 状态 | `APPLIED_PENDING_MAINTAINER_ACK` |

## 1. 问题

`docs/tasks/tasks.yaml` 的 `TASK-I1.1-016`（以及同池的 `TASK-I1.1-017`）把
`client_validation.platform_scope` 声明为 `[macos_x86_64]`。但任务池把这两个任务分配给
`dev-machine-b`，而该机器**没有 macOS 主机**：其可执行的「真实客户端」平台是
Windows 10/11 x64 + WebView2。

macOS-only 口径会让强制的真实客户端门（G-CLIENT）在唯一可用机器上**永久不可执行**：
016 无法通过客户端门，017 因 `depends_on: [TASK-I1.1-016]` 被传递阻塞，003 又依赖 017
的客户端入口。这不是实现问题，而是声明与实际执行平台不一致的**计划口径缺陷**。

## 2. 证据

| 证据 | 内容 | 位置 / 命令 |
|---|---|---|
| 机器 OS 探针 | `Caption=Microsoft Windows 11 家庭版 中文版`、`Version=10.0.26200`、`OSArchitecture=64 位`；`[System.Environment]::OSVersion.VersionString` = `Microsoft Windows NT 10.0.26200.0` | `Get-CimInstance Win32_OperatingSystem`（本机 `wmic` 已被 Windows 11 移除，等价 CIM 输出） |
| WebView2 运行时 | `158.0.4370.61` | `HKLM:\SOFTWARE\WOW6432Node\Microsoft\EdgeUpdate\Clients\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}\pv` |
| 现有 Windows 真实 GUI 证据先例 | 015 在同一 Windows 主机完成真实客户端三场景（SCENARIO-01 等 + SUMMARY） | `docs/iterations/i1.1/TASK-I1.1-015/evidence/verifier/round-20261208T140420Z/SUMMARY.md`、`.../SCENARIO-01-AC01.md` |
| Windows MSI 安装/卸载先例 | 002 的 Windows MSI 安装日志 | `docs/iterations/i1.1/TASK-I1.1-002/evidence/verifier/round-20261207T123214Z/logs/install-msi.log` |
| 冻结计划已用同一口径 | 计划 `client_validation.platform_scope` = `windows_10_11_x64_webview2_runtime` + `macos_x86_64_build_only_no_host_available` | `docs/iterations/i1.1/TASK-I1.1-016/TASK-EXECUTION-PLAN.yaml` |
| Planner DoR 发现 | 计划时点即记录 `tasks.yaml` 的 macOS-only 声明与本机可执行平台冲突（F3），并声明对齐 tasks.yaml 属 state-only D2/D3 变更、planner 只读不做 | 规划工件（仓库外）`C:/Users/xuesh/.maestro/scratch/i1.1-016-plan/DOR-VERDICT.md` F3 |
| 无实现面变更 | 016 的三条 AC 文本、契约 1.5.0（additive-only）、10 条 write_scopes、交付物均未改动 | 本 state PR 的 `docs/tasks/tasks.yaml` diff 仅限 TASK-I1.1-016 块 |

## 3. 决定

1. 把 `TASK-I1.1-016.client_validation.platform_scope` 从 `[macos_x86_64]` 对齐为：

   ```yaml
   platform_scope:
   - windows_10_11_x64_webview2_runtime
   - macos_x86_64_build_only_no_host_available
   ```

   与冻结计划的声明一致。Windows 腿是本机实际执行的真实 GUI 操作；macOS 腿明示
   **build-only、无主机 → `NOT_TESTED`**，是已登记残余，**不是 PASS**。

2. `TASK-I1.1-017` 存在同一潜在口径问题（同为 `[macos_x86_64]`）。本次**不改** 017
   （其仍为 `ready`、未 claim）；017 的 claim state PR 必须做同一对齐，避免同样的门阻塞。
3. 本决定不改变任何 AC 判定标准、契约版本、write scope、执行计划、场景集合或交付面；
   只把「在哪里执行」的声明改成真实可执行的平台，并把不可执行腿显式登记为残余。

## 4. 残余风险与可逆性

- **残余**：macOS 真实 GUI 腿在本机不可执行，记为 `NOT_TESTED`；计划仍保留
  `tauri build --bundles app` 的 macOS 构建校验，作为构建级（非客户端操作）证据。
  这不构成 macOS 端 PASS，后续需要真实 macOS 主机时须补跑并重新出裁定。
- **可逆性**：若维护者否决，回退为 `platform_scope: [macos_x86_64]` 即可（一行状态改动，
  无代码/契约影响）；但那样 016 在 `dev-machine-b` 上的 G-CLIENT 将不可执行，需维护者
  另行提供 macOS 主机或调整池分配。
- **待确认**：`APPLIED_PENDING_MAINTAINER_ACK`。维护者恢复可达后，需在 PR 上确认本 PCR，
  或指令回退；在确认前，016 的完成裁定必须附本 PCR 的引用。
