# 工程执行纪律（从产品总纲与迭代规划抽离）

> 来源：线上 `01 产品总纲` §23–§29、`02 迭代规划与映射` §12 与原 `docs/README.md`；本文件是仓库内的执行口径摘要，产品目标与路线仍以线上文档为准。

## 1. 暂停期约束（2026-12-28 起）

- 当前版本暂停：不启动 I0–I12 新迭代、不恢复六门全绿前置与 8 角色常驻分工（历史教训见线上 `04` §3）。
- 允许范围：线上文档维护、`.rules/` 规则维护、`prototype/` 原型维护、CI/守卫与新治理口径对齐，以及经明确确认的必要修复。
- 不改动冻结的契约计数与版本载体、不修改已应用迁移（0007 冻结、0008 为一次性补齐）、不删空转表、不关闭或弱化活守卫与 CI 锚定。

## 2. 契约与数据不变量

1. **契约先行**：新增方法须 `commands.yaml` + `ipc.schema.json`（含 `$defs` 与幂等键）+ `events.yaml`（涉事件时）三处同步，四版本载体一致，`lib.rs` 注册与 daemon 分发同步；只做 additive-only。
2. **幂等**：所有 mutating 命令声明 `idempotency_required: true` 并在请求 schema 强制 `idempotency_key`。
3. **领域写与事件同事务**：`events`/`outbox` 同库事务；`dispatch_unknown` 显式建态，不承诺外部 exactly-once。
4. **迁移纪律**：已应用迁移不可改；新能力新开迁移；`contracts/schema.sql` 快照与迁移链同步。
5. **进程权威**：Tauri Desktop 是 UI 壳、独立 Daemon 是权威状态源，UI 只是投影；Agent 不得直接写 Runtime 状态。

## 3. 切片闭环与验证

- 顺序：契约 → 实现 → 守卫 → **真实客户端证据** → 合并 → 三态实测回填线上 `00`。
- 真机证据由 `scripts/client_harness.py` 驱动真实 release 客户端，键盘/读屏用 `scripts/keyctl.swift` 与 axctl；IPC/API/mock/截图审阅与实现者自测不构成 Client PASS；证据绑定被测 HEAD SHA，修复后以新 SHA 重跑受影响验证，旧 SHA 不得顶替。
- 状态明确区分 `PASS / FAIL / BLOCKED / NOT_TESTED / UNSUPPORTED`，未测不得写成通过；切片证据由非实现方独立复核。
- 执行器口径：应用不带执行引擎，执行器目录只由本机已接入外部 CLI 构成；0 健康 CLI 硬阻断、无兜底（D-R1）。
- 守卫是结构/契约一致性检查，不能替代真实客户端操作验证。

## 4. 多 Agent Git 领取纪律（恢复协作时适用）

主分支 Claim（领取者/时间/机器 Session）→ 提交并同步远程主分支确认 → 独立 feature branch / Worktree → 实现与自测 → 审查与自动化/真机验证 → 合并 → 主分支标记 Completed 并同步 → 清理分支与 Worktree → 方可领取下一项。单 Agent 开发简化为功能分支 + 合并。发现需求/架构/schema/IPC 不一致时暂停受影响实现并提出 Plan Change Request，不自行改基线。

## 5. 规则与守卫对齐

- `.rules/*.md` 变更后运行 `python3 scripts/rules_lifecycle.py --sync` 与 `--verify`；CI 的 `rules_lifecycle` 与 `ci_plan_sync` 锚定同时校验。
- 产品文档只在飞书知识库维护，见 `online-docs.md` 与 `feishu-cli.md`；原型只在本地维护，见 `prototype.md`。
