# I2-T01「角色管理与资格子集校验」真机客户端验证记录（Client Verifier `CV-I2T01-01`）

## 1. 结论与绑定

| 项 | 值 |
|---|---|
| 看板绑定 | `I2-T01`「角色管理与资格子集校验」（`todo_id: rAvVKp`） |
| 被测 HEAD SHA | `81f5679b98f623fce046c20ab6bbde74e0b488a6`（仓库 `/Users/xuesh/www/Maestro`，`main`，已推送 `origin/main`，工作区干净） |
| 冻结场景 | `tests/scenarios/CLIENT-SMOKE-01.json`（`scenario_id: CLIENT-SMOKE-01`，`task_id: TASK-SMOKE`，`mode: diagnostics_path`） |
| `gate.json` 绝对路径 | `/Users/xuesh/www/Maestro/evidence/I2-T01/gate.json` |
| `gate.json` 关键字段 | `task_id=TASK-SMOKE`、`pr_head_sha=81f5679b98f623fce046c20ab6bbde74e0b488a6`、`fingerprint=0097b18f9089ee8ae8e77bb8a91b1872eccbdafc0cb2d31523e429a9016c1e87`、`gates[0].method=real_client_operation`、`gates[0].verdict=PASS`、`scenarios=["CLIENT-SMOKE-01"]`、`screenshots=["screenshots/diagnostics.png"]` |
| harness 状态 | `exit_code=0`、`gate_validation=[]`、`environment_error=null`；`gate_record.py --check --out evidence/I2-T01/gate.json --required-method real_client_operation --head 81f5679...` → `PASS (exit 0)` |
| 关键读数 | `Commit=81f5679b98f623fce046c20ab6bbde74e0b488a6`、`Data Source=TAURI_IPC_REAL`、`Mock Mode=DISABLED`、`daemon_state=RUNNING`、`db_state=READY`；隔离 HOME 探针 `stderr=[maestro-update] serving built-in UI`；`AI 组织` 仅 `AXHeading T=[AI 组织]` + `Ready active_runs=0`；角色相关 `axctl press` 全部 `exit=3 ELEMENT_NOT_FOUND` |
| 时序 | 首次 harness `--build auto` 96.58s（stamp 由 `0c385717` 升级至 `81f5679`）、launch 6.19s、steps 2.17s、total 111.11s；末次重跑使用缓存二进制，`serving rt-e2e-2 1.4.5` |
| 隔离声明 | 独立实例，未替实现者自证；未写业务代码、未改契约/迁移/守卫/CI/规则/冻结场景、未提交 git、未改线上飞书文档或看板状态；临时隔离 HOME 已删除，未触碰用户真实数据库与 HOME 资产；等待独立 Reviewer 复核 |

**环境隔离与证据链说明**：默认 HOME 下 `~/Library/Application Support/local.maestro.desktop/runtime/updates/state/active.json` 仍指向旧运行包 `rt-e2e-2 1.4.5`，harness 日志为 `[maestro-update] serving rt-e2e-2 1.4.5`。该旧包含 `岗位库` 旧 14 页导航但**无** `role.updateDraft` / `draft_version_id`，不能代表 HEAD 前端。因此角色探针以**同一 release 二进制**配临时隔离 `HOME=/tmp/maestro-i2t01-home.m9Sxyb` 启动，stderr 为 `[maestro-update] serving built-in UI`；并在隔离 HOME 下补跑 `--no-build --cargo-target-dir /Users/xuesh/.maestro/cargo-target` 冻结场景，`gate.json` 见 `probe/harness-builtin/gate.json`（`exit_code=0`，`gate_record --check PASS`）。中途一次隔离 HOME 下 `pnpm install` 导致 `src/node_modules` 被重建并引起 `gate_record` 指纹从 `eb777c71…` 漂移到 `0097b18f…`；已以正常 HOME 恢复 `node_modules` 并**重跑真实 harness**（非手改 `gate.json`）使根 `gate.json` 恢复校验通过。

## 2. 逐项五态结论

| # | 派发核验项 | 状态 | 实测命令 / 方式 | 关键 AX 读数与证据路径 |
|---|---|---|---|---|
| ① | `CLIENT-SMOKE-01` 冻结场景回归不破 | **PASS** | `python3 scripts/client_harness.py --scenario tests/scenarios/CLIENT-SMOKE-01.json --head 81f5679b98f623fce046c20ab6bbde74e0b488a6 --evidence-dir /Users/xuesh/www/Maestro/evidence/I2-T01`；`python3 scripts/gate_record.py --check --out evidence/I2-T01/gate.json --required-method real_client_operation --head 81f5679...`；隔离 HOME 补跑：`HOME=$TMPHOME python3 scripts/client_harness.py ... --no-build --cargo-target-dir /Users/xuesh/.maestro/cargo-target --evidence-dir .../probe/harness-builtin` | 默认 HOME 与内置 UI 两种模式 3 步（dump_read / screenshot / press）均 PASS，`missing=[]`，`gate=real_client_operation=PASS`；`Commit=81f5679...`、`TAURI_IPC_REAL`、`Mock Mode=DISABLED` 均命中，`gate_validation=[]`，进程清理 `residual=false`。证据：`evidence/I2-T01/gate.json`、`harness-report.json`、`screenshots/diagnostics.png`、`probe/harness-builtin/gate.json`、`probe/harness-builtin/logs/client-stderr.log`、`probe/ax-dumps/02-diagnostics.txt`、`probe/shots/02-diagnostics.png` |
| ② | 角色库入口可见并进入 `AI 组织 → 岗位/角色` 视图 | **FAIL** | 隔离 HOME 启动同一 release 二进制；`axctl press <pid> AI 组织` + `axctl dump <pid> 50`；`axctl setvalue <pid> 搜索导航 岗位/角色`；`axctl press <pid> 岗位/角色 / 岗位库`；`screencapture -x` | `AXMenuItem T=[AI 组织]` 按下 `PRESS result=0`，主区仅 `AXHeading T=[AI 组织]`、`AXStaticText V=[Ready]`、`V=[active_runs=0]`；`岗位/角色`、`岗位库`、`新建岗位草稿`、`编辑草稿`、`保存草稿`、`发布` 全为 `false`；`axctl press 岗位/角色` 与 `岗位库` 均 `exit=3 ELEMENT_NOT_FOUND`；导航搜索 `岗位`/`角色` 无新入口。静态佐证：`src/src/app/App.tsx` 无 `isOrg`/`RoleLibraryPage` 挂载，`src/dist/web/assets/index-BpSEz0yG.js` 中 `岗位库`/`岗位/角色`/`新建岗位草稿` 出现 0 次。证据：`probe/probe-report.json`、`probe/probe-log.json`、`probe/ax-dumps/03-ai-org.txt`、`04-nav-search-岗位.txt`、`04-nav-search-角色.txt`、`probe/shots/03-ai-org.png`、`probe/static-diagnosis.txt` |
| ③ | `role.updateDraft → 发布` 按钮可达与草稿版本持久化/刷新恢复 | **BLOCKED**（刷新恢复子项另 **NOT_TESTED**） | 隔离 HOME 下遍历 8 个一级导航页 + `axctl press` 目标按钮 + `keyctl.swift activate/Tab/Space` 键盘探针；`axctl press <pid> 编辑草稿 / 保存草稿 / 新建岗位 / 发布 / 只读` | 全部角色库按钮 `exit=3 ELEMENT_NOT_FOUND`；8 页中仅 `工作流中心` 出现「发布/只读/草稿」字样，上下文为工作流草稿与内置流程采纳（非 `role.updateDraft` / `role.publish`）；无岗位行、无 `draft_version_id` 可见 AX 投影，GUI 无法进入草稿编辑、发布或观察持久化/刷新恢复。同页 WebView 刷新机制在本 release 客户端不可用（`↻ 刷新` 仅刷 daemon 状态，Cmd+R 无效，参见 `I1-T02` ③e），故「刷新恢复」子项记 `NOT_TESTED`。证据：`probe/probe-report.json`、`probe/ax-dumps/05-nav-*.txt`、`06-keyctl-probe.txt`、`probe/probe-log.json` |
| ④a | 资格子集负向提示（非子集 / 未知角色版本） | **BLOCKED** | 同 ③ 遍历全部 8 页 GUI 与 AX 关键字（`资格`、`QUALIFICATION`、`VERSION_CONFLICT`、`IPC_INVALID_ARGUMENT`） | 全部页面 AX 树均无员工资格分配/团队成员资格编辑入口或负向提示；资格子集校验仅存在于 SQLite 触发器与后端实现（`tests/test_role_qualification_subset.py`、`src-tauri/desktop/src/employees.rs`），不构成 Client PASS。所需条件：HEAD 内置前端挂载员工档案/团队成员资格分配 GUI 并暴露错误提示。证据：`probe/ax-dumps/05-nav-*.txt`、`probe/probe-report.json` |
| ④b | 空资格负向提示 | **BLOCKED** | 同 ④a | GUI 无空资格写入/任务认领触发点；无 `EMPTY_QUALIFICATION`/资格不足类提示出现。所需条件：可操作的空资格执行人绑定或任务认领 GUI 路径。证据同上 |
| ④c | `VERSION_CONFLICT` 负向提示 | **BLOCKED** | 同 ③ 角色草稿按钮探针 + ④a AX 关键字 | 因 ② 不可达，无法在 GUI 中以过期 `expected_version` 调 `role.updateDraft` 触发 `VERSION_CONFLICT` Alert（`src-tauri/desktop/src/assets.rs:1241/1732/2198` 与 Rust 单测不替代真机）。所需条件：角色库草稿编辑页可达，且存在过期版本号（如双窗口并发编辑或外部先写一次草稿后再提交旧版本）。证据：`probe/probe-report.json`、`probe/probe-log.json`、`probe/static-diagnosis.txt` |

五态汇总：**PASS 1**（①）、**FAIL 1**（②）、**BLOCKED 4**（③、④a、④b、④c；另含 ③ 刷新恢复 `NOT_TESTED`）、**NOT_TESTED 1 子项**、**UNSUPPORTED 0**。

## 3. 实测命令汇总（均在 `/Users/xuesh/www/Maestro` 执行）

```bash
git rev-parse HEAD    # 81f5679b98f623fce046c20ab6bbde74e0b488a6
python3 scripts/client_harness.py --scenario CLIENT-SMOKE-01 ...        # exit 2: 需传文件路径
python3 scripts/client_harness.py --scenario tests/scenarios/CLIENT-SMOKE-01.json \
  --head 81f5679b98f623fce046c20ab6bbde74e0b488a6 \
  --evidence-dir /Users/xuesh/www/Maestro/evidence/I2-T01                # 两次，末次 exit 0
python3 scripts/gate_record.py --check --out evidence/I2-T01/gate.json \
  --required-method real_client_operation --head 81f5679b98f623fce046c20ab6bbde74e0b488a6
TMPHOME=$(mktemp -d /tmp/maestro-i2t01-home.XXXXXX)
HOME="$TMPHOME" python3 scripts/client_harness.py --scenario tests/scenarios/CLIENT-SMOKE-01.json \
  --head 81f5679b98f623fce046c20ab6bbde74e0b488a6 --no-build \
  --cargo-target-dir /Users/xuesh/.maestro/cargo-target \
  --evidence-dir /Users/xuesh/www/Maestro/evidence/I2-T01/probe/harness-builtin
swiftc -O scripts/keyctl.swift -o evidence/I2-T01/probe/keyctl
python3 evidence/I2-T01/probe/explore.py "$TMPHOME"
python3 evidence/I2-T01/probe/probe_run.py "$TMPHOME"
rm -rf "$TMPHOME"
pgrep -fl maestro-desktop    # 无残留进程
```

`--scenario` 裸 ID `CLIENT-SMOKE-01` 会报 `scenario file does not exist`，按 harness 接口改为 `tests/scenarios/CLIENT-SMOKE-01.json`。`probe/` 下脚本仅驱动真实 GUI（复用 `tools/axctl` 与 `scripts/keyctl.swift` 编译产物），未修改仓库脚本。

## 4. 失败 / 阻塞原因与风险摘要

- **根因（② FAIL）**：HEAD `81f5679` 虽更新了 `RoleLibraryPage.tsx` 与 `assets.rs`，但前端应用外壳 `src/src/app/App.tsx` 从未挂载 `RoleLibraryPage`，`AI 组织` 仍是占位页，「岗位/角色」/「岗位库」入口在 HEAD 内置前端不存在；`RoleLibraryPage` 仅被自身组件单测引用，HEAD Vite 产物不含 `岗位库` 字符串。默认 HOME 旧运行包 `rt-e2e-2 1.4.5` 恰含旧版「岗位库」入口，若不加隔离 HOME 直接测默认环境，极易误判为「入口可见」。
- **③/④ BLOCKED**：均以 ② 为前置条件；且资格子集校验目前仅落在 SQLite 触发器/后端，HEAD 前端无员工/团队资格分配 GUI。单元测试、SQLite 守卫、Rust/IPC 测试均**未**计入 Client PASS。
- **证据链注意**：根 `gate.json` 仅覆盖 `CLIENT-SMOKE-01`（冻结场景通过），**不代表** `I2-T01` 角色功能通过；`logs/client-stderr.log` 因 harness 追加写含两行 `serving rt-e2e-2 1.4.5`。临时 HOME 已删除，用户真实 HOME 与 `maestro.db` 未改动。

## 5. 对线上「00 现状盘点」三态建议（仅建议，不执行写入）

| 条目 | 建议状态 | 建议备注（须随结论保留） |
|---|---|---|
| `I2-T01`「角色管理与资格子集校验」 | **NOT_TESTED**（若按「真机入口缺失即验收不通过」口径可记 **FAIL**；严禁标 PASS） | 绑定 HEAD `81f5679b98f623fce046c20ab6bbde74e0b488a6`；`CLIENT-SMOKE-01` 回归 PASS（`evidence/I2-T01/gate.json`，`real_client_operation=PASS`，指纹 `0097b18f…1c1e87`），但真机 ② 角色库入口 **FAIL**（隔离 HOME `serving built-in UI` 下 `AI 组织` 无 `岗位/角色`/`岗位库`，`axctl press` 全 `ELEMENT_NOT_FOUND`），③ 草稿发布与持久化 **BLOCKED**，④ 资格子集/空资格/`VERSION_CONFLICT` 负向提示 **BLOCKED**；默认 HOME 旧运行包 `rt-e2e-2 1.4.5` 覆盖风险需单列。需先挂载角色库与资格 GUI 入口，再按新 HEAD SHA 重跑独立 Client Verifier。 |
| 独立 Reviewer 复核 | 待另派 | 本实例未操作看板状态或线上文档。 |
