# GATE-DECISIONS — TASK-I1.1-007（PR #104）

## 决策摘要

| 项 | 值 |
| --- | --- |
| 任务 | TASK-I1.1-007 本机 CLI Scanner 初版 |
| PR | https://github.com/xueshuaihui/Maestro/pull/104 |
| 被测 Head SHA（全门一致，逐字节） | `dbf73df93c0635d364ca98f6100c9c5183809414` |
| 裁决日期（UTC） | 2026-12-13 |
| 总体结论 | **六门全部 PASS，允许合并** |

## 验证矩阵（全部基于同一 Head SHA dbf73df9）

| 门 | 方法 | 结论 | 证据 |
| --- | --- | --- | --- |
| G-CR | 逐字节 SHA 核对 + 全量源码审阅 + 编译/测试复跑 | PASS_WITH_MINORS（无 MAJOR） | 本文件「CR 裁决」 |
| G-QA | 卡内 test_commands + 契约/回归 | PASS | G-E2E.md 命令表；CI run 49120613535 全绿 |
| G-SEC | 8 项必查 + SEC MAJOR 修复验证 | PASS | 本文件「SEC 裁决」 |
| G-CLIENT | 真实 Maestro Desktop Client 三场景 | PASS（3/3，无 NOT_TESTED） | `G-CLIENT.md` + `g-client/` |
| G-E2E | 真实 macOS 主机全链路 | PASS（4/4 evidence） | `G-E2E.md` + `e2e/output/` |
| G-INTEGRATION | daemon 探测阶段健康状态跨进程整合 | PASS | `G-E2E.md`（maestro-daemon 55+6 全过）+ G-CLIENT 扫描快照 |

## 修复循环记录（本任务经历了两轮，均完整重验）

1. **轮次 1（8396dc9e）**：CI 集成测试 `saved_paths_are_included` 失败 → 修复为 `collect_from_sources`（saved 显式数据不受扫描总上限约束）+ 2 个回归测试。
2. **轮次 2（dbf73df9）**：SEC 评审报 MAJOR-1（probe 子进程继承全部环境变量）→ 修复 `env_clear()` + 回归测试 + 4 项 MINOR 加固（O_EXCL/0600、Drop 清理、原子计数、Windows cfg 门）。
3. 每次修复产生新 SHA 后，**六门矩阵全部重跑**，未只跑失败项（硬护栏 §3）。

## CR 裁决（PASS_WITH_MINORS，无 MAJOR）

- SEC MAJOR `env_clear` 修复有效（probe.rs:47 先清后白名单）；回归测试 probe.rs:328-349 有效。
- O_EXCL+0600、Drop 幂等清理、原子计数、四文件 `cfg(all(test, unix))` 门控均核对通过。
- AC-01/02/03、collect_from_sources 语义、PCR 批准写范围、契约零改动、SHA256 链一致性均核对通过。
- MINOR（非阻断，不在强制 test_commands）：runner.rs:560-566 `write_script` 无 `#[cfg(unix)]`（Windows `cargo check --tests` 失败，生产代码 Windows check 干净）；saved.rs:8 Windows unused import。记录为已知项，不影响主平台验收。

## SEC 裁决（PASS）

- MAJOR-1 修复验证：`env_clear()` 在白名单注入前；独立运行 `inherited_secrets` 测试 exit 0；测试机制有效（继承则输出 `SHOULD-NOT-LEAK` 致断言失败）。
- 8 项必查全部通过：shell-free、超时强收敛、已知签名限制、日志脱敏、容量上限、Windows 路径、环境继承、临时文件安全。
- MINOR-3（saved.rs Windows `is_executable` 恒 true）判定不阻断：saved 仍要求 `path.is_file()`，非可执行项探测后 Failed→Unhealthy，不违反 AC。
- 新增 MINOR（非阻断）：env 回归测试可加正向对照以彻底排除假阴性；当前实现不构成安全缺陷。

## 客户端与主机证据要点

- **G-CLIENT**：build.commit = PR Head = `dbf73df9`（逐字节），`data_source=TAURI_IPC_REAL`，`mock_mode=DISABLED`。三场景：AC-01（healthy/degraded/unhealthy 三行隔离，cli_discovered_count=3）、AC-02（`/private/tmp/maestro 007/spa'ced/claude` 空格+单引号逐字节保留）、AC-03（扫描启动后 0.31s 状态查询返回，GUI 显示 Running、按钮禁用，证明异步非阻塞）。前置 `cli.scan` 因未迁移返回 `DB_OPEN_FAILED`（正确拒绝），GUI 执行 db.migrate 后正常。
- **G-E2E**：macOS 26.6.2 / x86_64 / rustc 1.98.1；adapters 37 lib + 7 集成、daemon 55 lib + 6 集成全过；clippy workspace 无警告；`/opt/homebrew/bin` 本机缺失已如实声明（NOT_TESTED with rationale，缺失场景由单测覆盖）。

## 护栏自检

- 未修改任何冻结 AC / 客户端场景文本：PASS
- 真实客户端证据来自真实 Maestro Desktop Client（非 mock/API/CLI-only）：PASS
- 未跳门、实现者自测不构成 PASS：PASS（四门均独立验证员）
- 每次修复后重跑完整矩阵：PASS（两轮均全量重验）
- 契约 additive-only / 三处放行一致：PASS（本任务契约零改动）
- 证据 UTF-8 合规（55 文件，无 U+FFFD）：PASS
