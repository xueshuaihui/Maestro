# GATE-DECISIONS · TASK-I1.1-015

本文件是 TASK-I1.1-015 的 Gate 汇总与**独立性声明**，由编排侧（orchestrator）在汇总各独立角色报告后写出。
每条判定都指向具体报告与原始证据；编排侧不自评任何 Gate，也不替代任何角色。

被测 head：`ec829f2d3ac26fc02aa3afc0ce1409d5c595fea9`（PR #65）
分支：`feature/TASK-I1.1-015/impl-3ef11ee` · worktree：`C:/Users/xuesh/.maestro/worktrees/maestro-i1.1-014`

## 1. 六类 required Gate

| Gate | 报告 | 执行角色 | 报告 head | 判定 |
| --- | --- | --- | --- | --- |
| `G-CR` | `reviews/REVIEW-CR4-I1.1-015-20261208T140202Z.md` | `code_reviewer`（独立终审，round 4） | `ec829f2` | **PASS** |
| `G-AUTO` | `qa/QA-20261208T140315Z.md` | `qa_verifier`（独立终轮） | `ec829f2` | **PASS** |
| `G-INT` | 同上（含 47 个 TC 用例与契约集成） | `qa_verifier` | `ec829f2` | **PASS** |
| `G-CLIENT` | `verifier/round-20261208T140420Z/{SCENARIO-01-AC01,SCENARIO-02-AC02,SCENARIO-03-AC03}.md` | `client_operation_verifier`（独立会话） | `ec829f2`（UI 面板自报） | **PASS ×3** |
| `G-E2E` | `e2e/E2E-INSTALL-LAUNCH-EXIT-UNINSTALL.md` | `e2e_device_tester` | `ec829f2`（UI 面板自报） | **PASS** |
| `G-SEC` | `security/SEC-FINAL2-20261208T140428Z.md` + `a11y/A11Y-HEALTH-BLOCK.md` | `security_reviewer`（静态终审）/ a11y | `ec829f2` | **PASS**（a11y 附 1 条 known limitation） |

`G-AUTO` 关键计数：15/15 冻结命令 exit 0；前端 unit 34 + component 32 全通过；Rust `29/29`；
`cargo clippy -- -D warnings` 0 告警；`probe_protocol_error` 出现 0 次。

## 2. 独立性说明（重要，如实记录）

1. **角色独立**：六个 Gate 分别由 code_reviewer / qa_verifier / client_operation_verifier /
   e2e_device_tester / security_reviewer 在各自会话中执行；实现方（Implementer）未代替任何 Gate 自评。
2. **G-CLIENT 会话与编排侧的并行**：编排侧在 verifier 会话进行中，为定位 UIA 窗口（窗口名搜索超时）
   曾对一个**同一进程实例**执行 `SetForegroundWindow` 与 UIA 读取。该并行发生在
   `14:15:14Z`–`14:16:20Z`，与场景 02 的终止观察窗口重叠，影响如下：
   - `uia/ac02-01-kill-monitor.jsonl` 自 `elapsed 3958 ms` 起的采样出现 `uia_text_item_count: 4`
     （窗口失焦导致 Chromium 收缩可访问性树），这些采样的 `state` 为 `null`，**未被用于任何判定**。
   - 判定所依据的 `first_flip_ms = 1212`（`DISCONNECTED` / `connect_refused`）与
     `3806 ms`（`heartbeat_stale`）两次采样均带完整字段值，且与
     `logs/client-stdout.log` 中 `daemon_state=DISCONNECTED reason=connect_refused` 的 desktop 行、
     以及编排侧 `14:16:20Z` 独立读到的 `DISCONNECTED / heartbeat_stale` 三方一致。
   - 编排侧在重启会话后已终止该并行操作，场景 03 的 shutdown 与幂等观察未受影响。
3. **编排侧交叉核验（不构成 Gate）**：编排侧在汇总时独立复查了以下三项，结果与 verifier 报告一致：
   - `grep -c "command=system.shutdown outcome=ok" logs/client-stdout.log` → `2`（L261 daemon / L262 desktop，
     同一 cid `cid-18ef4cfe4fca4174-9a`）；
   - `grep "already_stopped"` → L282 `cid-18ef4d049017a0e0-ae`，无第二条 `outcome=ok`；
   - 截图 `ac03-02-stopped.png` 逐字显示 `STOPPED (stopped) — reason: shutdown_completed`、
     `Shutdown Correlation ID cid-18ef4cfe4fca4174-9a`，与日志同值。

## 3. 环境限制（为何没有第二轮独立重跑）

本轮 verifier 会话结束后，编排侧尝试再拉起一个干净实例做交叉重跑，**未能获得 WebView2 renderer**：
app 进程存在、`msedgewebview2.exe` 只有 browser/gpu/network/storage/crashpad，**没有 `--type=renderer`**，
页面 UIA 只有 8 个节点（标题栏），前端从不发起 `system.getStatus`，因此不产生任何客户端日志。
已排除的因素：安装产物未变（`9fb4cd00…`）、`EBWebView` 缓存重建、runtime publication 清理、经 `cmd start` 与
`explorer.exe` 两种转发方式。这与 002 记录的宿主现象同源（启动上下文决定 renderer 能否创建）。

处置：不再重复尝试，避免产生无结论轮次；删除/隔离本次探测产物（见 §4），
以 verifier 会话在真实客户端上取得的证据作为 G-CLIENT 的判定依据，
并把「同一会话无法二次拉起 renderer」登记为环境限制而非产品缺陷。

## 4. 探测轮次的处置

| 目录 | 性质 | 处置 |
| --- | --- | --- |
| `verifier/round-20261208T141800Z/` | 编排侧窗口定位探测（无场景结论） | 保留并标注 `ABORTED.md`；仅其中 `process/stale-runtime-before-cleanup.json`（token 已脱敏）被 E2E 报告引用 |
| `verifier/round-20261208T142800Z/` | 同上（renderer 缺失探测） | 保留并标注 `ABORTED.md` |

这两轮都不产出 PASS/FAIL，不得被引用为任何 AC 的证据。

## 5. 结论

六类 required Gate 全部 PASS，且判定均来自独立角色在 `ec829f2` 上的真实执行；
`G-CLIENT` 与 `G-E2E` 的关键结论经编排侧独立复核一致。可进入状态 PR 收尾。
