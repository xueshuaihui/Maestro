# REVIEW-CR2-I1.1-010-20261212 — Independent Code Review (G-CR), round 2

| 项 | 值 |
|---|---|
| review_id | `REVIEW-CR2-I1.1-010-20261212` |
| task_id | `TASK-I1.1-010` |
| reviewed_head_sha | `7b77d065072bee130e697e4e49b378cf4a2db9e2` |
| base_sha | `dd847bef7e834bdf6ee7396630f89e5c961edd46` |
| worktree | `/Users/xuesh/www/Maestro-worktrees/TASK-I1.1-010` |
| 依据 | `git diff dd847bef..7b77d065`；任务卡/tasks.yaml；`PCR-002-checksum-manifest-scope.md`；冻结 TEP；DOC-044/045；前次 `REVIEW-CR-I1.1-010-20261212.md` |
| 结论 | **APPROVE** |

## 1. 冻结范围与治理

### 1.1 diff ⊆ 批准写范围 — **PASS（F-01 已解决）**
`git diff --name-status base..head` 仅 11 个路径：`docs/11_安全与本地权限设计.md`、`docs/23_运行手册与故障处理.md`、`docs/SHA256SUMS.txt`、`supervisor.rs`、`desktop/src/daemon.rs`、`desktop/src/lib.rs`、`supervisor_live.rs`、`DiagnosticsPage.tsx`、`ipc.test.ts`、`ipc.ts`、`tests/evidence/TASK-I1.1-010/IMPLEMENTATION-NOTES.md`。任务卡已将 `docs/SHA256SUMS.txt` 列入 `write_scopes`（`docs/tasks/cards/TASK-I1.1-010.md:96`）；PCR-002 明确采纳 D2 state PR 追加该路径（`docs/iterations/i1.1/TASK-I1.1-010/PCR-002-checksum-manifest-scope.md:12,16`）。无其他路径越界。

### 1.2 contract / CI / tasks / AC — **PASS**
diff 不包含 `contracts/`、`.github/`、`scripts/`、`.maestro/`、`docs/tasks/`、`docs/iterations/`、任务卡、Cargo manifests/lock。AC-01/AC-02 与客户端强制要求保持 `docs/tasks/cards/TASK-I1.1-010.md:24-40` 原文；未发现 `not_applicable`、gate 弱化、AC 删除或 mock/API-only 替代。

### 1.3 两条冻结客户端场景 — **PASS**
计划仅含 `CLIENT-TASK-I1.1-010-01`（AC-01，`TASK-EXECUTION-PLAN.yaml:239`）与 `CLIENT-TASK-I1.1-010-02`（AC-02，`:273`）；diff 未新增第三场景。前次 INFO-04 的 WP-003/WP-004 “three/third scenario” 旧措辞仍在冻结计划中，但本 PR 未改动，继续记为 INFO，不阻断。

### 1.4 D-9 哈希 — **PASS**
任务卡实算 SHA-256 = `0312b12a5d51d5db3415a8d15037e7d91a03e9f9e7adcf9fcbd3a660f96ae0f0`，与 `TASK-EXECUTION-PLAN.yaml:3`、`docs/tasks/tasks.yaml:2220`、`docs/SHA256SUMS.txt:686` 及 PCR-002 一致。另运行 `cd docs && sha256sum -c SHA256SUMS.txt` exit 0。

## 2. 实现复核

### 2.1 SupervisorApi / additive-only — **PASS**
`supervisor.rs:803-814` 的三个 trait 签名与 base 逐字一致；`contracts/commands.yaml`、`events.yaml`、`ipc.schema.json` 未改，仍为 1.6.0。`SystemStatus.causation_id`/`log_schema` 与 TS 可选字段为追加字段，原 `correlation_id` 保留且仍复用既有 `#Id` 8..=128 边界（`ipc.ts:246,471`）。

### 2.2 F-02：causation 严格校验与 Diagnostics 脱敏 — **PASS**
`CAUSATION_ID_PATTERN`（`src/src/shared/api/ipc.ts:42`）强制 `^cause-(command|event|attempt|host)-(?:[0-9a-f]{16}|unavailable)` 且绝对串尾；`isCausationId()`（`:251-252`）结合 `#Id` 长度与 allowlist，`asSystemStatus()` 对非法值 fail-closed（`:344-356`）。负向用例覆盖自由文本、多余后缀、大写、短/长 hash、换行尾及非法 stage（`src/src/ipc.test.ts:536-569`）。`BuildField` 统一调用 `redactDiagnosticText()`（`DiagnosticsPage.tsx:57-61`），Causation ID/Log Schema/Cross-process Trace 均经该路径渲染（`:452-458`）。Rust `causation_id()` 亦先 `validate_cid()` 再校验 stage allowlist（`supervisor.rs:928-942`）。

### 2.3 F-03：Rust bearer 全量脱敏 — **PASS**
`sanitize_log_line()`（`supervisor.rs:978`）以循环替换全部大小写不敏感的 `bearer <value>`，再处理 credential 键/引号值并压平换行；多 bearer 负向测试断言三处值均消失（`supervisor.rs:3265-3274`）。Desktop/Daemon 写入点统一经过该 sanitiser（`desktop/src/lib.rs:44-47`、`desktop/src/daemon.rs:87-91`）。TS 全局 `/gi` 行为与测试保留 `reason=token_rejected` 稳定 token（`ipc.ts:260-277`、`ipc.test.ts:596-611`）。

### 2.4 correlation/causation 传播与测试 — **PASS**
命令、Host 生命周期与 db.* attempt 行均携带同一 UI cid 与 stage 对应 causation；live daemon 测试用真实 publication token 做零命中扫描（`supervisor_live.rs:156-175`）。Rust/TS 新增测试覆盖成功、非法/stage 拒绝、8/128 边界、拒绝后恢复及 AC-02 零命中：`supervisor.rs:3156-3274`、`desktop/src/daemon.rs:1462-1501`、`desktop/src/lib.rs:697-750`、`src/src/ipc.test.ts:517-620`。本 reviewer 也实际复跑了定向测试（见 §3）。未发现常量 cid、重复 `correlation_id=` 或私有推理内容进入日志。CR 静态/单测复核不替代 G-CLIENT 真实 GUI 验证。

## 3. 命令与退出码（本 reviewer 实际执行）

| 命令 | cwd | exit code | 备注 |
|---|---|---:|---|
| `cargo fmt --all --check` | `src-tauri` | **0** | 无格式差异；worktree root 无 `Cargo.toml`，按 Rust workspace 根执行 |
| `git diff --check` | worktree root | **0** | 工作树无 whitespace 错误 |
| `git diff --check dd847bef..7b77d065` | worktree root | **0** | PR 全 diff 无 whitespace 错误 |
| TEP jsonschema：`Draft202012Validator.check_schema()` + 2 份 TEP `iter_errors()` | worktree root | **0** | 0 errors |
| `cargo test -p maestro-daemon tc038` | `src-tauri` | **0** | 6 passed / 0 failed |
| `cargo test --manifest-path desktop/Cargo.toml tc038` | `src-tauri` | **0** | 6 passed / 0 failed |
| `pnpm --dir src test` | worktree root | **0** | 51 + 32 passed / 0 failed（含全部 TC-038/105/106/109） |
| `sha256sum -c SHA256SUMS.txt` | `docs` | **0** | 全量 OK |

## 4. Findings

| ID | 严重度 | 位置 | 描述 | 处理 |
|---|---|---|---|---|
| INFO-05 | INFO | `tests/evidence/TASK-I1.1-010/IMPLEMENTATION-NOTES.md:8` | Implementer 自测记录仍写旧任务规格哈希 `4603e507...`；权威 card/plan/tasks.yaml/SHA256SUMS 均为 `0312b12a...`。 | 仅作证据清理建议；不影响代码、范围或 D-9 权威一致性，不阻断 approve。 |

F-01/F-02/F-03 均已按前次 CR 要求解决；未发现新的阻断性缺陷。

## 5. 决策

**APPROVE。** F-01 通过 PCR-002 + card write_scope 解决；F-02 通过严格 regex/allowlist、fail-closed parser 与 BuildField 统一脱敏解决；F-03 通过 Rust 全量 bearer 循环与负向测试解决。新 Head 上范围、冻结场景、AC、契约、SupervisorApi、D-9 哈希与测试均复核通过。验证全程未修改源码、未 commit、未 merge；仅写入本报告。
