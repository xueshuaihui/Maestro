# PCR-I1.1-017-001 — 客户端验证平台口径对齐：Windows 可执行 + macOS 仅构建（D2）

| 字段 | 记录 |
|---|---|
| PCR ID | `PCR-I1.1-017-001` |
| 任务 | `TASK-I1.1-017` |
| 决策级别 | **D2**（验证口径/状态声明变更；不改 AC、契约版本、write scope 或交付面） |
| 提出 | Main State Writer / `dev-machine-b` claim 会话（2026-12-12 02:15 +08:00） |
| 审批载体 | 同池 `PCR-I1.1-016-001`（`APPLIED_PENDING_MAINTAINER_ACK`）已对 016/017 同类口径裁定并明确「017 在 claim 时对齐」；维护者当前不可达，依会话操作指令记录本 PCR 并标记待确认 |
| 状态 | `APPLIED_PENDING_MAINTAINER_ACK` |

## 1. 问题

`docs/tasks/tasks.yaml` 的 `TASK-I1.1-017` 把 `client_validation.platform_scope` 声明为 `[macos_x86_64]`。但任务池把该任务分配给 `dev-machine-b`，该机器没有 macOS 主机：其可执行的「真实客户端」平台是 Windows 10/11 x64 + WebView2。macOS-only 口径会让强制真实客户端门（G-CLIENT）在唯一可用机器上永久不可执行，并传递阻塞依赖它的 `TASK-I1.1-003`。这是声明与实际执行平台不一致的计划口径缺陷，不是实现问题。

## 2. 证据

| 证据 | 内容 | 位置 / 命令 |
|---|---|---|
| 016 同类先例 | `PCR-I1.1-016-001` 明确「017 carries the same latent issue and must be aligned in its own claim PR」 | `docs/iterations/i1.1/TASK-I1.1-016/PCR-001-client-platform-scope-alignment.md` |
| 现有 Windows 真实 GUI 证据 | 015/016 在同一 Windows 主机完成真实客户端三场景/五场景（含 SUMMARY 与逐场景报告） | `docs/iterations/i1.1/TASK-I1.1-015/evidence/verifier/`、`TASK-I1.1-016/evidence/verifier/` |
| Windows MSI 安装/卸载先例 | 002/016 的 Windows MSI 安装日志与客户端 verifier 证据 | `docs/iterations/i1.1/TASK-I1.1-002/evidence/verifier/`、`TASK-I1.1-016/evidence/verifier/` |
| 冻结计划口径 | 017 冻结计划 `client_validation.platform_scope` 与 tasks.yaml 本次对齐值一致 | `docs/iterations/i1.1/TASK-I1.1-017/TASK-EXECUTION-PLAN.yaml` |
| 无实现面变更 | 017 的三条 AC 文本、契约 1.6.0（additive-only）、write_scopes、交付物均未改动 | 本 state PR 的 `docs/tasks/tasks.yaml` diff 仅限 017 块与生命周期计数行 |

## 3. 决定

把 `TASK-I1.1-017.client_validation.platform_scope` 从 `[macos_x86_64]` 对齐为：

- `windows_10_11_x64_webview2_runtime` —— 真实 GUI 场景在此平台执行并记 PASS；
- `macos_x86_64_build_only_no_host_available` —— 仅构建验证，因本机无 macOS host 记 `NOT_TESTED`（不是 PASS）。

不改 AC、契约版本 1.6.0、write_scopes 或交付面。`task_spec_sha256` 已按 post-claim 卡字节重冻。

## 4. 影响与后续

- 冻结计划的 `client_validation.platform_scope` 与 tasks.yaml 本次对齐值一致，Schema V2 校验 PASS。
- 待维护者确认；在确认前本 PCR 状态为 `APPLIED_PENDING_MAINTAINER_ACK`，不视为最终批准。
