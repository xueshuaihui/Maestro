# G-E2E 证据 — TASK-I1.1-013（OS / 主机层级验证）

- 日期: 2026-12-13 (UTC 时间戳 2026-12-12T18:01Z)
- Verifier: 独立 E2E Verifier（G-E2E, e2e_os_host）
- Worktree: `/Users/xuesh/www/Maestro-worktrees/TASK-I1.1-013`
- 分支: `feature/TASK-I1.1-013/claim-i1.1-013-3ee07c92-50d3-447f-970f-7b995cecaa6c`
- HEAD: `8e35dd4f104571939fcb41a904bbb96a9523b0be`
- 方法: 真实 release 二进制 `maestro-desktop --daemon`（loopback 认证 JSON-RPC 帧）+ 真实 SQLite 文件读取（sqlite3 CLI）+ 真实 IPC 响应。无 mock / 内存 / API-only。
- 探针脚本: `e2e_probe_013.py`（本目录）；运行时数据: `run-20261213/`（daemon 日志、IPC 请求日志 `logs/requests.ndjson`、每个断言的 sqlite3 原始输出 `run-20261213/sqlite3/`、结构化断言 `run-20261213/state/results.json`、真实 DB 文件 `run-20261213/main/data/maestro.db`）。

## 1. 身份（V0）

| 项 | 值 |
|---|---|
| OS | macOS 26.6.2 (Build 25G83), Darwin 25.6.0 **x86_64** |
| 二进制 | `src-tauri/desktop/target/release/maestro-desktop`（worktree 内 `cargo build --release`） |
| sha256 | `45f79d423cb8beeb1480f74163a0936361e25d83e5aafb6291903a7d12f8e6de` |
| 大小 | 14,508,224 bytes |
| 嵌入 Commit | `8e35dd4f…` 命中 1 次（strings） |
| 嵌入 Build ID | `6b1d8aa7-8e35dd4` |
| sqlite3 | 3.50.6 (64-bit) |
| 工作树 | 干净，唯一未跟踪路径为 `tests/evidence/TASK-I1.1-013/`（本证据） |

Windows/Linux 主机矩阵：本主机只有 macOS；Windows 真实主机不可用。依据执行计划 G-E2E `not_tested_declaration_when_host_missing`，Windows/OS 层结果记为 **NOT_TESTED**（provider.apps.windows 的 not_applicable outcome 在 macOS 主机上仍逐条可观测）。

## 2. 断言结果（52 项，全部 PASS；summary 见 run-20261213/state/results.json）

### V1 DB 层（3/3 PASS）
| 断言 | 期望 | 实际 | 证据 |
|---|---|---|---|
| db.migrate | state=MIGRATED | MIGRATED | run-20261213/state/V1-migrate.json |
| schema 版本 | 1.4.0 | 1.4.0（`SELECT value FROM schema_meta WHERE key='schema_version'`） | run-20261213/sqlite3/V1-schema-version.txt |
| 四张发现表 | 4 | 4（cli_scan_runs / cli_installations / cli_scan_candidates / agent_client_apps） | run-20261213/sqlite3/V1-discovery-tables.txt |

### V2 cli.scan full：事件与对账（11/11 PASS）
真实 IPC `cli.scan {mode:"full"}`（scan_id=`scan-1c8fced8eab6252a` 一类，全量见 state/V2-scan-full-result.json）：
- 事件顺序恰好 `1× cli.scan.started + 7× cli.scan.progress + 1× cli.scan.completed`（state/V2-events.json，sqlite3/V2-events.txt）。
- 7 条 progress 的 state 逐 provider 唯一，恰好覆盖 PROVIDER_IDS 7 个：provider.path / provider.apps.macos / provider.apps.windows / provider.apps.linux / provider.package_manager / provider.ide_extensions / provider.user_paths。
- `completed.discovered_count=85` == SQLite 真实行数差（cli_installations 0 + agent_client_apps 85）== IPC `cli_discovered_count(0)+agent_client_discovered_count(85)` == `cli_scan_runs.discovered_count`。
- `completed.failed_count=2` == `provider_failures` 行数 == `cli_scan_runs.failed_count`；两条均为本机不适用 Provider（provider.apps.windows / provider.apps.linux = PROVIDER_NOT_APPLICABLE_ON_HOST），AC-01 逐 Provider 可观测。
- scan state=partial（7 个 Provider 中 5 个 usable），与 `cli_scan_runs.state` 一致。

### V3 AC-02 豆包三分类分离（11/11 PASS）
夹具 `/tmp/e2e-013-fixture`（Doubao.app/Contents/Info.plist `com.doubao.Doubao` v2.1.0、bin/doubao、bin/dbx），经真实 `cli.scan include_paths=[…]-> provider.user_paths`：
| 资源 | 表 | client_kind | resource_kind | fingerprint |
|---|---|---|---|---|
| Doubao.app | agent_client_apps | doubao_desktop | desktop_app | `fp-5b4213f6f97a3559` |
| bin/doubao | cli_installations | doubao_cli | （CLI） | `fp-cbe2dd0383a0f923` |
| bin/dbx | agent_client_apps | dbx | developer_tool | `fp-2f235d6ea0ad72d7` |

- 三个互不相同的指纹，互不合并；doubao_desktop 不出现在 cli_installations；dbx 不在 CLI 表。
- 本次扫描夹具候选恰 3 条持久化（sqlite3/V3-candidate-count.txt）；DB 差量 cli +1 / agent +2。
- 真实 IPC `agentClient.list` 返回夹具内 `dbx`+`doubao_desktop`，`cli.list` 返回 `doubao_cli`（state/V3-scan-fixture-result.json）。
- 观察项（非缺陷）：extra root 下 .app 的 `bundle_or_package_id`/`version_raw` 为空 — bundle 元数据探测（Info.plist 读取）按 WP-02 冻结实现只在 provider.apps.macos 的声明根（/Applications 等）执行；同一断言在真实 /Applications 行上验证通过（17 行携带 bundle id，sqlite3/V3-apps-macos-plists.txt）。分类经由签名 `app_names=["doubao"]` 命中，AC-02 的分离语义不受影响。

### V4 AC-03 未知保留（5/5 PASS）
加入 `bin/some-unknown-agent` 与 `SomeUnknownClient.app`（`com.unknown.someclient`）后重扫：
- 两行均 `discovery_state=unclassified`、`adapter_state=unsupported`、路径为夹具真实路径，指纹互不相同（`fp-675cf575764cecf0` / `fp-a7786703c3384ca6`）。
- `unclassified_candidate_count` 与该 scan_id 写入的 unclassified 行数逐次对账（85==85）。
- 同 root 重扫：两条 unclassified 行保留、无重复行（rows=2, distinct fingerprints=2），IPC 计数仍与 DB 对账。

### V5 AC-04 拒绝读取（8/8 PASS）
夹具 `/tmp/e2e-013-denied/{Google/Chrome/Default/Cookies, .ssh/id_ed25519, Documents/note.txt}`（验证者自建假内容），分别作为唯一 extra root 三次真实扫描：
- 每次都返回 `provider.user_paths` 一条 failure，`error_code=DISCOVERY_PATH_REFUSED`，message 带 `discovery_root_refused` 标记（state/V5-denied-*.json）。
- 三次扫描后 `cli_installations` / `agent_client_apps` 新增行数均为 0（逐次 DB 差量对账，sqlite3/V5-counts-after-*.txt）。
- 事件表与 cli_scan_candidates 中被禁路径文本命中 0 条（sqlite3/V5-event-leak.txt / V5-candidate-leak.txt）——未发生任何读取。

### V6 AC-05 非递归 depth cap（6/6 PASS）
夹具 `/tmp/e2e-013-depth/level1/level2/level3/level4/deep-unknown-agent` + 浅层对照 `shallow-agent`（depth 1）：
- 浅层对照被发现（1 条 candidate）；level4 下候选 0 条出现在结果中（两次扫描均为 0）。
- 加深一层（level5/deeper-agent）后重扫：`discovered_count` 两次完全一致（86/86），不随深度增长。
- 全部 cli.scan.progress 的 candidate_path 无全盘根（sqlite3/V6-no-whole-disk.txt）；本扫描夹具内候选路径清单仅 `shallow-agent`（state/V6-candidate-paths-1.json）。
- 扫描以 partial 正常完成（超时/中断 0）。

### V7 幂等（2/2 PASS，补充）
- 同 idempotency_key 重放返回**同一 scan_id**，`cli_scan_runs` 无第二行。
- 同 key 不同 body → `IDEMPOTENCY_CONFLICT`。

### V8 总对账（2/2 PASS）
9 次真实扫描：events 中 `cli.scan.started=9 == cli.scan.completed=9 == cli_scan_runs=9`，`cli.scan.progress=63 == 7×9`。最终表计数：agent_client_apps=90、cli_installations=1、cli_scan_candidates=780（state/V8-reconciliation.json）。daemon graceful shutdown rc=0。

## 3. 结论

**Verdict: PASS（macOS 主机；52/52 断言 PASS）**。所有计数、事件行数与 SQLite 真实行数全部可对账。Windows 主机层验证 NOT_TESTED（无主机），但其 Provider outcome（PROVIDER_NOT_APPLICABLE_ON_HOST）在 macOS 上逐条可观测，与执行计划 G-E2E 证据要求一致。

观察项（交 Implementer 参考，不阻塞）：
1. extra root 下的 .app 候选不带 bundle_id/version_raw（元数据探测绑定在 provider.apps.macos 声明根）；分类与 AC-02 分离不受影响。
2. 无失败项。

清理：/tmp 夹具（e2e-013-fixture / e2e-013-denied / e2e-013-depth）与运行目录中的 daemon 均已终止/清理；运行数据归档于 run-20261213/。
