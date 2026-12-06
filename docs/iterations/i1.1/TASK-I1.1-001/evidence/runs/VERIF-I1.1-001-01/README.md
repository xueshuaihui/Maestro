# `VERIF-I1.1-001-01/screens/` — PCR-I1.1-001-002 的边界观察证据（不是验证结论）

> **一句话**：本目录下的 4 张截图是实现者在树 `a8e04dae9148e29d4d482bfcd9b799812d8f1b90`
> 上做的一次**边界观察**，用于支撑 `PCR-I1.1-001-002`（D-K3 修正）的事实陈述。
> **它不是客户端验证结论，不是 `CLIENT-TASK-I1.1-001-01/02` 的 run 结果，也不构成任何 Gate 通过。**

## 1. 这份证据是什么

- **性质**：`PCR-I1.1-001-002` 第 2 节（实测事实）的配图，属"实现者观测"。
- **拍摄树**：`a8e04da`（`Build: 0.1.0 (a8e04da)`，`build_fingerprint.git_sha` 与当时分支 Head 一致）。
  该树**不是**本轮修复后的 Head；Head 上的等价观测必须由独立 `client_operation_verifier` 重新截图并另行归档。
- **装置**：I0.1 已交付的真实 Tauri Spike Client Harness（`docs/spikes/i0.1/TASK-I0.1-001/client-harness/`），
  非 Mock、非直接调 API。
- **拍摄时间**：2026-12-06 20:43（+0800）左右；`a8e04da` 提交于 20:19:53。

## 2. 文件与摘要（sha256）

| 文件 | sha256 |
|---|---|
| [01-manifest-loaded.png](screens/01-manifest-loaded.png) | `488e7ffb83d1c6252753e28f03e0fdb2d1f5bb817cd32380ffa3359e1053a0c6` |
| [02-run-adapter-unavailable.png](screens/02-run-adapter-unavailable.png) | `61ff929021467d44760cd3f623b613ee724b775e3f6f961bafb7ba2129552ad2` |
| [03-diagnostics-daemon-running.png](screens/03-diagnostics-daemon-running.png) | `31c62b937bd5536e04b0415c9e236a33294cb630deab718df49de7a237b583a7` |
| [04-platform-limitations.png](screens/04-platform-limitations.png) | `59046fef101333c674989b0efb952f27c6a88a997b62cdb6ec000d7aea0e8e3d` |

## 3. 观测到的内容（与 PCR-002 §2 一致）

1. 载入 `client-scenario.yaml` 后横幅 `loaded TASK-I1.1-001 · 2 scenario(s)`，表格恰 2 行，
   ID 为 `CLIENT-TASK-I1.1-001-01/-02`，`acceptance_ref` 依次 `AC-01/AC-02`。
2. 点击 `Run all scenarios` → 结果面板逐字返回 `ADAPTER_UNAVAILABLE: TASK-I1.1-001 — no scenario adapter
   is registered in this Harness build for TASK-I1.1-001. The scenario was not executed.`
3. Diagnostics 页 `Daemon: RUNNING`，heartbeat 新鲜。
4. 平台/限制页展示了 macOS x86_64 与已知限制文案。

## 4. 边界（必须与下列事实一起读）

1. `evidence/result.json` 中 `CLIENT-TASK-I1.1-001-01` / `-02` 两条场景的状态**仍为 `NOT_TESTED`**，
   `gate_results.real_client_operation` 仍为 `NOT_TESTED`。本目录不改变这两个字段。
2. 本目录的 4 张 PNG 按 `docs/FILE_INDEX.txt` 的声明（`evidence/runs/**/screens/` 为二进制客户端截图，
   不入册）**不纳入** `FILE_INDEX.txt` / `SHA256SUMS.txt`；本 README 是文本，**在册**。
   因此 4 张图的完整性只由本节的 sha256 表锚定。
3. 目录名 `VERIF-I1.1-001-01` 是归档位置，不代表"已完成一次 verifier run"。
   正式验证 run 由独立 `client_operation_verifier` 建立自己的 `evidence/runs/<verifier>/` 目录。
4. 不得把本目录当作"客户端已通过"或"adapter 已执行"的证据；`ADAPTER_UNAVAILABLE` 是注册域边界的确定性结果，
   既不构成 adapter 执行 PASS，也不构成 FAIL（见 `PCR-I1.1-001-002` §3、§5）。
