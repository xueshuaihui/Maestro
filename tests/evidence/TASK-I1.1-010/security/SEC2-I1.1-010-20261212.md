# SEC2-I1.1-010 — 独立安全评审报告（Round 2 / TASK-I1.1-010）

| 项 | 值 |
|---|---|
| Task ID | TASK-I1.1-010（统一日志、Correlation ID 与诊断元信息） |
| PR | #88 |
| Review 角色 | Independent Security Reviewer (G-SEC), round 2 |
| PR Head SHA | `7b77d065072bee130e697e4e49b378cf4a2db9e2` |
| Base SHA | `dd847bef`（已 rebase 至 PCR-002 state 合并后的 main） |
| 评审日期 | 2026-12-12 |
| 评审范围 | `git diff dd847bef..7b77d065` + 冻结 head 静态核验 + 独立复跑测试 |
| 上轮报告 | `SEC-I1.1-010-20261212.md`（head `008ca114`，判定 PASS_WITH_NON_BLOCKING_RESIDUAL，残留 R1/R2/R3） |
| **总体判定** | **PASS_WITH_NON_BLOCKING_RESIDUAL** |

## 1. 结论

在 PR #88 新 head `7b77d065` 上重验：上轮 CR 的 **F-02、F-03 已完全闭合**，上轮 SEC 的 R1/R2 亦随之闭合。causation 严格正则/白名单、Diagnostics BuildField 红action、全量 bearer 脱敏三项修复均正确落地并有负向测试覆盖；无凭证/私有推理进入日志/UI/错误，无新增 unsafe/依赖，日志有界，无 CI/guard/contract/AC/scenario 弱化。仅余一项 INFO 级纵深防御残留（R3，Unicode 行分隔符/ANSI 未压平，AC 未要求，当前不可达），不阻断本任务验收。

本轮未修改任何源码、未提交、未合并；本报告为唯一写入文件。

## 2. 逐项重验

| # | 验证项 | 分类 | 证据（path:line） | 判定 |
|---|---|---|---|---|
| V1 | causation 严格正则 + stage 白名单（CR F-02） | INFO | `ipc.ts:42` `CAUSATION_ID_PATTERN = /^cause-(?:command\|event\|attempt\|host)-(?:[0-9a-f]{16}\|unavailable)(?![\s\S])/`；`:251-252` `isCausationId()` 复用该正则 + `isCorrelationId`(8..128)；`ipc.ts:344-349` `asSystemStatus` 对非法 causation_id 直接 `throw`（fail-closed）；Rust 侧 `supervisor.rs:901-908` `causation_stage::ALL` 白名单、`:928-940` 复用 `validate_cid()` 并拒绝非白名单 stage；负向测试 `ipc.test.ts:545,548-566`、`supervisor.rs:3202-3205` 明确拒绝 `private_reasoning`/自由文本/大写/多余后缀/尾换行 | PASS |
| V2 | Diagnostics BuildField 渲染前脱敏（SEC R1 / CR F-02） | INFO | `DiagnosticsPage.tsx:57-61` `BuildField` 的 `<dd>` 由 `{value}` 改为 `{redactDiagnosticText(value)}`，覆盖 Causation ID(`:452`)/Log Schema(`:453`)/Cross-process Trace(`:454`) 等全部字段；其余直出点 `:96,234,270-274,465,530` 亦套红action；无 `dangerouslySetInnerHTML` | PASS |
| V3 | 全量 bearer 脱敏（CR F-03 / SEC R2） | INFO | `supervisor.rs:983-994` 由 `if let` 改为 `while let` 循环，`bearer_search_from = value_start + "[REDACTED]".len()` 单调前移（不回退、不重复匹配）；新增 `tc038_sanitize_redacts_every_bearer_value()`（`:3265`）断言三条 bearer 全灭、恰好 3× `[REDACTED]`、保留 `reason=token_rejected`；TS 侧 `ipc.ts:270` 仍为全局 `/bearer\s+\S+/gi` | PASS |
| V4 | 无 token/secret/private reasoning 进入日志/UI/错误 | INFO | `ipc.ts:260-278` `redactDiagnosticText()` 覆盖 token/secret/password/api_key/credential/private_reasoning/authorization + bearer + CR/LF；`supervisor.rs:978-1036` `sanitize_log_line()` 同 7 类 key + bearer 循环 + CR/LF；`daemon.rs:86-91` `log()`、`lib.rs:46-51` `emit_log()` 写入前统一脱敏；所有日志 builder 仅输出 method/outcome/code/reason/cid/causation/有界计数（`daemon.rs:97-101,132-758`）；live 测试用真实 publication token 做零命中断言 | PASS |
| V5 | 无新增 unsafe / 依赖 | INFO | `git diff dd847bef..7b77d065` 无 `Cargo.toml`/`Cargo.lock`/`package.json`/lockfile；无 `unsafe`/`Command::new`/`dangerouslySetInnerHTML`/`eval(` 新增；`cargo clippy`/`fmt` 无异常 | PASS |
| V6 | 日志有界、无注入放大 | INFO | `supervisor.rs:913` FNV-1a 仅处理经 `validate_cid()` 限长 8..=128 的 cid + 固定 stage；两处脱敏循环的 search_from 单调递增、marker/key 有限，无二次爆炸；每行单一 `correlation_id=`、字段名固定；无堆外分配/文件 I/O | PASS |
| V7 | 无 CI/guard/contract/AC/scenario 弱化 | INFO | diff 无 `contracts/`、`.github/`、`scripts/`、`tasks.yaml`、`TASK-EXECUTION-PLAN.yaml`；`docs/11 §9` 为 additive 契约说明；`docs/SHA256SUMS.txt` 两行更新与文件实算一致（`sha256sum -c` 全 OK），写范围由 `PCR-002-checksum-manifest-scope.md` 核准（CR F-01 治理闭环）；`ci_plan_sync.py --check` PASS | PASS |
| V8 | 前序 CR F-02/F-03 闭合 | INFO | F-02 → V1+V2；F-03 → V3，均含新增负向测试并在新 head 复跑通过 | PASS |

## 3. 测试证据（本轮独立复跑，head `7b77d065`）

| 命令 | 结果 |
|---|---|
| `cargo test -p maestro-daemon tc038`（cwd `src-tauri`） | 6 passed, 0 failed（含 `tc038_sanitize_redacts_every_bearer_value`） |
| `cargo test --manifest-path src-tauri/desktop/Cargo.toml tc038` | 6 passed, 0 failed |
| `cargo test --manifest-path src-tauri/desktop/Cargo.toml --test supervisor_live` | 4 passed, 0 failed |
| `pnpm --dir src test`（node:test） | 51 passed, 0 failed（含新增 `causation suffix must be the frozen bounded token`；上轮为 50） |
| `pnpm --dir src test`（UI runner） | 32 passed, 0 failed |
| `pnpm --dir src run typecheck` | exit 0 |
| `cargo fmt --all --check`（cwd `src-tauri`） | exit 0 |
| `git diff --check dd847bef..7b77d065` | exit 0 |
| `sha256sum -c SHA256SUMS.txt`（cwd `docs`） | 全部 OK |
| `python3 scripts/ci_plan_sync.py --check` | PASS |

## 4. 非阻断残留（INFO）

- **R3（INFO，沿用上轮）— 换行压平仅覆盖 CR/LF。** `supervisor.rs:979`/`ipc.ts:270` 未处理 Unicode 行分隔符（U+2028/U+2029）或 ANSI 转义。AC 明确要求的是 newline（已满足），且新增日志 builder 只写稳定 token，实际不可达；记录以备后续统一转义加固，不影响任何判定。

## 5. 判定说明

F-02（MEDIUM）与 F-03（LOW）均已闭合，上轮 SEC 的 R1/R2 亦随之闭合；所有 HIGH/MEDIUM 关注点通过，测试全绿。唯一残留 R3 为 INFO 级不可达纵深防御建议，不构成阻断，故整体判定为 **PASS_WITH_NON_BLOCKING_RESIDUAL**。本轮评审不构成对源码、提交或合并状态的任何修改。
