# TASK-I1.1-006 六门决策记录（Gate Decisions）

- 任务：TASK-I1.1-006（Event Store、Outbox 与 Cursor 基础设施）
- PR：#93
- 验证 Head：`16928d44fa1ecdaa31294efe1fc49bae2feac74c`
- Base：`f4e2826542babec9fadf49172a4c2d9975bcda4b`（含 PCR-001 裁定与 claim）
- 记录角色：integration_release_engineer（汇总独立门的判定，不自行评定门）

## 1. 门与判定

| 门 | 角色 | Head | 判定 | 报告 |
|---|---|---|---|---|
| G-CR | code_reviewer | `16928d44` | **APPROVE**（0 BLOCKER / 0 MAJOR / 0 MINOR / 8 NIT） | `reviews/REVIEW-CR3-I1.1-006-20261212.md` |
| G-AUTO | qa_verifier | `16928d44` | **PASS** | `qa/QA2-I1.1-006-20261212.md` |
| G-INT | qa_verifier | `16928d44` | **PASS** | `qa/QA2-I1.1-006-20261212.md` |
| G-CLIENT | client_operation_verifier | `16928d44` | **PASS_WITH_NON_BLOCKING_RESIDUAL**（25/25 步） | `verifier/round-20261212-final/SUMMARY.md` |
| G-E2E | e2e_device_tester | `16928d44` | **PASS**（103/103 检查） | `e2e/E2E2-I1.1-006-20261212.md` |
| G-SEC | security_reviewer | `16928d44` | **PASS_WITH_NON_BLOCKING_RESIDUAL**（无 HIGH/MEDIUM） | `security/SEC2-I1.1-006-20261212.md` |

## 2. 修复闭环（旧证据全部作废）

| 轮次 | Head | 触发门 | 发现 | 处置 |
|---|---|---|---|---|
| 1 | `eebcef20` | G-CR | 6 MINOR（含回收判据被收窄为 `attempts=0`，偏离冻结计划与 PCR 约束 6） | Fix round 1：恢复纯析取判据、`CLAIMABLE` 单一谓词、`Health` 注释归位、正式化债指针、其余如实记录 |
| 2 | `1feeadbe` | G-CLIENT | **FAIL**：每次 `Replay events` 渲染 `IPC_ERROR — schema_version must be an integer >= 1`，事件表恒空；根因 `EventEnvelopeView` 的 `Option` 字段仅 `#[serde(default)]`，省略键被序列化为 `null`，前端（正确）拒收 | Fix round 2：`skip_serializing_if = "Option::is_none"`，前端校验器零放宽；新增 Rust 往返测试与 TS `absent 接受 / null 拒绝` 双向固定；补 shutdown 不排空 outbox 的回归测试；更正证据笔记中的架构标注 |
| 3 | `16928d44` | 全部门 | — | 六门在精确 Head 上重跑并全部通过 |

规则遵循：任一修复产生新 Head SHA 后，首轮及中间轮 CR/QA/SEC/CLIENT/E2E 证据一律失效；本记录只承认 `16928d44` 上的判定。中间轮报告保留仅作审计。

## 3. AC 与场景绑定

| AC | 场景 | 客户端结果 | 关键证据 |
|---|---|---|---|
| AC-01 event cursor 单调 | `CLIENT-TASK-I1.1-006-01` | PASS（8/8 步） | GUI 事件表跨页游标严格递增、无重叠；E2E 侧 sqlite3 校验 5 页串接等于 DB 行数 |
| AC-02 相同 event_id 去重 | `CLIENT-TASK-I1.1-006-02` | PASS（6/6 步） | `Last append outcome=duplicate`、event_id/cursor 不变、渲染行数不增；DB 层 `events.event_id UNIQUE` 兜底 |
| AC-03 Outbox 重启后可恢复且未知动作不盲重发 | `CLIENT-TASK-I1.1-006-03` | PASS（11/11 步） | 真实 Shutdown/SIGKILL → Reconnect → `dispatch_unknown` / `attempts=1` / 恰一条 `outbox.dispatch.unknown`；后续 tick 状态不变；shutdown 不排空 |

## 4. 非阻断残留（登记，不豁免）

1. G-CLIENT：首次进入 `Dev / Diagnostics` 偶发渲染异常，重进路由即恢复，根因未定位，无 AC 影响。
2. G-SEC L2：只读 `event.replay` 在 runtime 文件缺失/过期时可拉起 daemon，与 015 `system.getStatus` 同源；「关停约 5 秒后守护进程重现」即该路径，非缺陷。
3. G-SEC L3：`EventReplay` 无聚合过滤；当前仅两类系统事件且载荷无敏感数据，已登记 1.7.0 正式化债。
4. G-SEC L1：`event.replay` 未声明字段错误回显调用方键名；受管 UI 不可达、无注入面。
5. G-SEC INFO：`event_type` 无索引，getStatus 走线性扫描（实测 16–18ms）。
6. G-CR NIT：计划写 `<` 而代码用 `<=`（等价于「到期即回收」，与约束 6 一致）；`next_attempt_at` 暂未使用；跨语言序列化回归需两侧测试各自固定。
7. G-E2E：Windows WebView2 无宿主，NOT_TESTED。
8. 验证者主机限制：keystrokes/CGEventPost 被 TCC 阻止，数字输入改用应用自身 Edit 菜单完成，已在 SUMMARY 记录。

## 5. 范围与不变量

- 变更 28 个路径，全部落在 006 的 11 个批准写范围 + `tests/evidence/TASK-I1.1-006/`。
- `contracts/`、`docs/tasks/tasks.yaml`、`docs/tasks/cards/`、`.github/`、根 `Cargo.lock` 对 base 零 diff；`src-tauri/desktop/Cargo.lock` 仅新增本地 path 依赖（017 先例）。
- 契约零改动：commands 143、events 60、`$defs` 240 不变；五处放行原子 7→8 且保留精确相等与负向探针。
- `maestro.log/1.6.0` 与 `SystemStatus` 12 个声明字段、`additionalProperties: true` 均未改动。
- D-9 `task_spec_sha256 = 15b443b20976754972a59927164be80dbe0fba992d363368e3a9780717477197` 在卡片、计划、claim 与结果文件中一致。
