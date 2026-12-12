# TASK-I1.1-013 六门决策记录（Gate Decisions）

- 任务：TASK-I1.1-013（多平台 Agent Client Discovery Provider 与签名目录）
- PR：#96
- 验证 Head：`4ffb8bd003f44572904de1879c8fffb7d55a9427`
- Base：`391fc6f520a5a0d103324ee57e5a5149d103db9c`（含 claim：`claim-i1.1-013-3ee07c92-50d3-447f-970f-7b995cecaa6c`）
- 记录角色：integration_release_engineer（汇总独立门的判定，不自行评定门）

## 1. 门与判定

| 门 | 角色 | Head | 判定 | 报告 |
|---|---|---|---|---|
| G-CR | code_reviewer | `8e35dd4f`（增量复核至 `4ffb8bd0`） | **APPROVE**（0 BLOCKER / 0 MAJOR；5 MINOR，其中 3 已修复闭环） | 本目录 `reviews/REVIEW-CR-I1.1-013-20261213.md`；增量复核见 `reviews/REVIEW-CR-SEC-INCREMENT-I1.1-013-20261213.md` |
| G-SEC | security_reviewer | `8e35dd4f` | **PASS_WITH_NON_BLOCKING_RESIDUAL**（无 HIGH/MEDIUM；MINOR-1 已修复） | 本目录 `security/SEC-I1.1-013-20261213.md` |
| G-AUTO | qa_verifier | `4ffb8bd0` | **PASS**（CI 6/6；`pnpm test`、`typecheck`、`clippy -D warnings`、`cargo test --workspace`、`desktop 82 passed` 全绿） | CI run 49008814929；本目录 `qa/QA-I1.1-013-20261213.md` |
| G-INT | qa_verifier | `4ffb8bd0` | **PASS**（含 013 全新增套件） | 同上 |
| G-CLIENT | client_operation_verifier | `4ffb8bd0` | **PASS**（5/5 场景、30/30 步） | `verifier/round-20261213-after-fix/SUMMARY.md` |
| G-E2E | e2e_device_tester | `4ffb8bd0` | **PASS**（61/61 断言） | `e2e/round-20261213-after-fix/E2E-I1.1-013-after-fix-20261213.md` |

## 2. 修复闭环（旧证据全部作废）

| 轮次 | Head | 触发 | 发现 | 处置 |
|---|---|---|---|---|
| 0 | `ae3d009b` | CI | macOS 专属测试在 Linux CI 断言成功语义（`not_applicable` 拒绝未处理）；`Cargo.lock` 变更未同步 `cargo-lock.sha256` | 测试按 `target_os = "macos"` 门控（模式对齐 `apps_windows.rs`）；刷新 checksum 与 `SHA256SUMS.txt` 行 |
| 1 | `76eb1a79` | G-SEC MINOR-1（与 CR MINOR-1 同源） | `entry_cap_hit` 在 ProviderOutcome 消息中硬编码 `false`，AC-05 有界扫描证据失真 | `ProviderReport` 透传真实标志位，7 个 Provider 全部对齐 |
| 2 | `8e35dd4f` | G-CR MINOR-3 / MINOR-5 | `discovered_count` 重复计入 unclassified（unclassified 本就包含在 agent_client 内）；测试名"five frozen"与实际 7 个码不符 | 加总修正 + 命名修正 |
| 3 | `4ffb8bd0` | G-CLIENT **FAIL**（28 步 3/25） | 真实 GUI 返回 `IPC_ERROR: Command cli.scan not allowed by ACL`；Client Discovery 区块缺 Scan mode / Extra scan root / 三张表 / 计数字段 | 五面放行完成：Tauri `generate_handler` 注册 3 命令、`capabilities/system-ipc.json` 增 `allow-cli-scan`/`allow-cli-list`/`allow-agent-client-list`、Diagnostics 区块完整补齐（九类 UI 元素）；`4ffb8bd0` 上重跑完整矩阵 |

规则遵循：任一修复产生新 Head SHA 后旧证据失效；本记录只承认 `4ffb8bd0` 上的最终判定（CR/SEC 初评外加同 Head 增量复核 APPROVED 作为修复面确认）。中间轮报告保留仅作审计。

## 3. AC 与场景绑定

| AC | 场景 | 客户端结果 | 关键证据 |
|---|---|---|---|
| AC-01 三平台 Provider 可独立运行 | `CLIENT-TASK-I1.1-013-01` | PASS（full 与 incremental 两次扫描均三行独立 outcome，`not_applicable` 以 `PROVIDER_NOT_APPLICABLE_ON_HOST` 显式记录，非静默跳过） | Provider outcomes 表三行互不覆盖；`cli.scan.progress` 每 Provider 恰一条且与 UI 计数对账 |
| AC-02 Doubao desktop/doubao CLI/dbx 分离 | `CLIENT-TASK-I1.1-013-02` | PASS | 桌面端（desktop_app，adapter_state=unsupported）、Doubao CLI（仅 CLI installations）、dbx（developer_tool）三行互不合并；重复扫描不产生重复行 |
| AC-03 未知候选保留 | `CLIENT-TASK-I1.1-013-03` | PASS | unclassified 行保留可重复读取，计数与行数一致，重扫不丢不重，Refresh 过滤后行仍在 |
| AC-04 不读取浏览器 profile/凭证/文档 | `CLIENT-TASK-I1.1-013-04` | PASS | Chrome Default/.ssh/Documents 三次均 `DISCOVERY_PATH_REFUSED`，计数不变，事件与日志无被禁路径内容 |
| AC-05 不递归全盘扫描 | `CLIENT-TASK-I1.1-013-05` | PASS | depth cap 外候选不可见，计数不随深度增长，无全盘根，扫描 completed 结束 |

## 4. 非阻断残留（登记，不豁免）

1. G-CR MINOR-2：`scan_id` 由 `now_ms ^ random_salt` 派生，同实例同毫秒两次扫描有主键碰撞概率（由 `IDEMPOTENCY_CONFLICT` 兜底），登记改进项。
2. G-CR MINOR-4：daemon 分发三个新 arm 无 Rust 直测（仅 TS 层 + 实际验证覆盖）。
3. G-CR/SEC MINOR（合并增量复核）：新 UI 区块无专门组件测试；1Password/.opvault 未入 denylist（正向白名单保证永不打开，风险低）。
4. G-SEC MINOR-2：provider 超时后线程脱离，靠上限兜底——已在 runner 注释记录。
5. G-E2E 观察项：extra root 下 `.app` 候选 `bundle_id`/`version_raw` 为空——Info.plist 探测按冻结实现仅绑定 `provider.apps.macos` 声明根；真实 `/Applications` 验证生效（17 行带 bundle id）。AC-02 分离语义不受影响。
6. G-E2E NOT_TESTED：Windows/Linux 真实主机层验证无宿主；这两个 Provider 的 `not_applicable` 在 macOS 上逐条可观测。

## 5. 范围与不变量

- `contracts/` 与 `docs/tasks/tasks.yaml` 在整个 PR 生命周期零改动（63 commits 之外无契约变化）：commands 143、events 60、`$defs` 240 不变。
- 五面放行在 `4ffb8bd0` 达成：contracts/commands.yaml、`ipc.schema.json`、`ipc.ts ALLOWED_COMMANDS`（11）、`daemon.rs` 分发、Tauri `generate_handler`+ACL 全部就位并互相一致（`capabilities_allow_only_the_eleven_registered_commands` 测试固定）。
- `maestro.log/1.6.0`、`SystemStatus` 12 字段与 `additionalProperties: true` 未改动。
- 写范围全部落在 013 的批准清单（`src-tauri/crates/maestro-daemon/`、`maestro-application/`、`desktop/`、`src/` 前端五个文件、`tests/evidence/TASK-I1.1-013/`）。
- 真实客户端验证（round-20261213-after-fix）：Build ID `6b1d906b-4ffb8bd`、Contract 1.6.0、TAURI_IPC_REAL、Mock DISABLED、-secret-scan hits=0。
