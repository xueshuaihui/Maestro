# macOS 真机链路验证记录（TASK-PROC-002）

**结论：整条 Tier B 链路在 macOS 本机跑通，三轮真实运行全部 `exit_code=0` / gate `PASS` / `gate_record.validate_record` 返回空问题列表。**

场景：`tests/scenarios/CLIENT-SMOKE-01.json`（固定场景，不是每轮现造）。
机器：MacBook Pro，`rustc 1.98.1 (48a229cea 2026-09-01)`，`node v22.23.2`，共享 `CARGO_TARGET_DIR=~/.maestro/cargo-target`。

## 链路

```
pnpm install --offline --frozen-lockfile
  -> pnpm build
  -> cargo build --release --manifest-path src-tauri/desktop/Cargo.toml   (env CARGO_TARGET_DIR=~/.maestro/cargo-target)
  -> codesign --force --deep --sign - <binary>
  -> launch real maestro-desktop
  -> axctl dump … 等 AXWindow
  -> AXPress "Dev / Diagnostics"（轮询按钮出现，失败重试）
  -> strings 复核二进制内嵌 commit == head
  -> GUI Commit 读回 == head，Mock Mode=DISABLED，Data Source=TAURI_IPC_REAL
  -> axctl dump / screencapture / axctl press
  -> gate.json 过 gate_record.validate_record
```

## 三轮实测

| 轮 | commit | 构建决策 | build_s | launch_s | steps_s | total_s | gate |
|---|---|---|---|---|---|---|---|
| 1 冷构建 | `f3f5ef8d` | auto → 重建：二进制与构建戳都不存在 | 186.59 | 3.45 | 1.14 | **197.10** | PASS |
| 2 commit 漂移 | `24f6205c` | auto → 重建：`stamp commit 'f3f5ef8d…' does not match head 24f6205c…` | 48.16 | 3.08 | 1.17 | **57.13** | PASS |
| 3 复用 | `24f6205c` | auto → **跳过构建**：`ran=false, fresh=true, reasons=[]` | — | 2.38 | 1.12 | **8.00** | PASS |

- 冷构建 197.10s → 同 commit 第二轮 8.00s（`f3f5ef8d`→`24f6205c` 时的数据）；合并后在 `f2868f3c` 复跑得到 55.40s → **7.63s**，25.8 倍。编译等待占比从 94.7% 降到 0%。
- 换 commit 时 48.16s（共享 target 下的增量构建），对比冷构建 186.59s 是 3.9 倍——第三方依赖只在首次付一次。
- 三轮 `steps` 全 PASS、`gate_validation=[]`、无残留进程（`cleanup.residual=false`）。

### 合并后在最终 main（`f2868f3c`）复跑两轮

| 轮 | commit | 构建决策 | build_s | launch_s | steps_s | total_s | gate |
|---|---|---|---|---|---|---|---|
| 4 合并后首轮 | `f2868f3c` | auto → 重建（戳仍是 `24f6205c`） | 46.56 | 2.96 | 1.15 | **55.40** | PASS |
| 5 紧接着第二轮 | `f2868f3c` | auto → **跳过构建** `ran=false, fresh=true, reasons=[]` | — | 2.02 | 1.15 | **7.63** | PASS |

第 5 轮是这套机制的定案数据：**同一个 commit 的第二轮只需要 7.63s**，与冷构建 197.10s 相比 25.8 倍。

报告原件：`reports/round1-cold-build.json`、`round2-commit-drift.json`、`round3-reused-build.json`、`round4-merged-rebuild.json`、`round5-merged-reuse.json`；窗口截图：`screenshots/diagnostics.png`（真实 Dev / Diagnostics 面板，GUI 自报 Commit 与 head 一致）。

## 首轮暴露的缺陷（已修，PR #140）

首轮 `build_decision.reasons` 里除了"二进制/戳不存在"，还有一条 **`worktree has uncommitted changes`**：harness 把 `gate.json`、截图、日志写进 `--evidence-dir`（默认在仓库内），干净判据却用全量 `git status`。也就是说**每轮都会被自己刚写出的产物判脏、每轮都重建**，V1.11.2 的复用收益被它自己抵消。

修复后判据仍然咬得住真实改动（同一台机器、同一个构建戳下实测）：

| 工作树状态 | fresh | reasons |
|---|---|---|
| 只有 `evidence/` 产物 | `true` | `[]` |
| `AGENT_EXECUTION_GUIDE.md` 追加一个空行 | `false` | `worktree has uncommitted changes: AGENT_EXECUTION_GUIDE.md`（未把 evidence 混进列表） |

## 这套结论不能证明什么

- 只在 macOS 上跑过。Windows 的客户端门（`WINDOWS-012-001`）仍需在 Windows 上复跑，`tauri build` 出 MSI 的路径本轮未覆盖。
- 场景是冒烟级（Dev / Diagnostics 读回 + 截图 + 一次 AXPress）。业务路径的用例证据要按 `cases/` 逐簇驱动，本记录不代替任何簇转绿。
