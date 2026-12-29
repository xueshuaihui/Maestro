# I2-T01「角色管理与资格子集校验」新 HEAD 真机客户端验证记录（Client Verifier `CV-I2T01-02`）

## 1. 结论与绑定

| 项 | 值 |
|---|---|
| 看板绑定 | `I2-T01`「角色管理与资格子集校验」（`todo_id: rAvVKp`） |
| 被测 HEAD SHA | `97dfcb062e9681369c294b361685c6a466838706`（仓库 `/Users/xuesh/www/Maestro`，`main` = `origin/main`，工作区干净；提交 `97dfcb0 fix: mount role library under org container (I2-T01)`） |
| 冻结场景 | `tests/scenarios/CLIENT-SMOKE-01.json`（`scenario_id: CLIENT-SMOKE-01`，`task_id: TASK-SMOKE`，`mode: diagnostics_path`） |
| 根 `gate.json` 绝对路径 | `/Users/xuesh/www/Maestro/evidence/I2-T01-r2/gate.json` |
| 根 `gate.json` 关键字段 | `task_id=TASK-SMOKE`、`pr_head_sha=97dfcb062e9681369c294b361685c6a466838706`、`fingerprint=f6e33ed70c46e11365d7f12aa55b6faca3f39a1815217289cc9918345d64d215`、`gates[0].method=real_client_operation`、`gates[0].verdict=PASS`、`scenarios=["CLIENT-SMOKE-01"]`、`screenshots=["screenshots/diagnostics.png"]` |
| 隔离 HOME 内置 UI `gate.json` | `/Users/xuesh/www/Maestro/evidence/I2-T01-r2/probe/harness-builtin/gate.json`（同 HEAD、同指纹、`real_client_operation=PASS`） |
| `gate_record.py --check` | 根与 `probe/harness-builtin` 两份均 `PASS (exit 0)`，`gate_validation=[]`、`environment_error=null` |
| 二进制 HEAD 溯源 | `/Users/xuesh/.maestro/cargo-target/release/maestro-desktop`（22 MB，SHA-256 `db323e39c331ddff17431d90128a706b22153e0ea9bc632b529a4bb4bfd4fef7`），`strings` 命中 `97dfcb062e9681369c294b361685c6a466838706`，`release/.maestro-build-stamp.json` 同 SHA；详见 `probe/head-provenance.txt` |
| 关键 GUI 读数 | `Commit=97dfcb062e9681369c294b361685c6a466838706`、`Data Source=TAURI_IPC_REAL`、`Mock Mode=DISABLED`；默认 HOME `stderr=[maestro-update] serving rt-e2e-2 1.4.5`，隔离 HOME `stderr=[maestro-update] serving built-in UI` |
| 隔离声明 | 独立实例（与 `CV-I2T01-01` 及所有 Implementer 上下文隔离），未替实现者自证；未写业务代码，未改契约/迁移/守卫/CI/规则/冻结场景，未提交 git，未改线上飞书文档与看板；隔离临时 HOME `/tmp/maestro-i2t01-r2-home.7kO8ez` 已删除，用户真实 HOME/数据库未改动；等待主 agent 另派独立 Reviewer 复核 |

**与旧 HEAD 的证据隔离**：旧 HEAD `81f5679` 的 `FAIL/BLOCKED` 结论不顶替本 HEAD；本次 harness `--build auto` 检测到 stamp 从 `81f5679` 升级至 `97dfcb06`（build 70.79s，launch 3.58s，steps 1.43s，total 78.39s），重建真实二进制并重跑全部真机验证。默认 HOME 仍指向旧运行包 `rt-e2e-2 1.4.5`（未清理），故所有角色 GUI 探针均在隔离 HOME 下以同一 release 二进制运行，`stderr` 确认 `serving built-in UI`（HEAD 前端）。

## 2. 逐项五态结论

| # | 派发核验项 | 状态 | 实测命令 / 方式 | 关键 GUI 读数与证据路径 |
|---|---|---|---|---|
| ① | `CLIENT-SMOKE-01` 回归不破 | **PASS** | `python3 scripts/client_harness.py --scenario tests/scenarios/CLIENT-SMOKE-01.json --head 97dfcb062e9681369c294b361685c6a466838706 --evidence-dir /Users/xuesh/www/Maestro/evidence/I2-T01-r2`；`python3 scripts/gate_record.py --check --out evidence/I2-T01-r2/gate.json --required-method real_client_operation --head 97dfcb06...`；隔离 HOME 补跑 `--no-build --cargo-target-dir /Users/xuesh/.maestro/cargo-target --evidence-dir .../probe/harness-builtin`（首次冷启动 Diagnostics 面板 15s 超时 exit 3，同 HOME 二次运行 PASS，日志追加两行 `serving built-in UI`） | 默认与内置 UI 两模式 3 步（dump_read / screenshot / press）全 PASS，`missing=[]`、`Commit=97dfcb06...`、`TAURI_IPC_REAL`、`Mock Mode=DISABLED`、`exit_code=0`、`cleanup.residual=false`。证据：`gate.json`、`harness-report.json`、`screenshots/diagnostics.png`、`logs/client-stderr.log`、`probe/harness-builtin/gate.json`、`probe/harness-builtin/logs/client-stderr.log` |
| ② | 点击 `AI 组织` 可见「岗位库 / 角色」与角色库列表 | **PASS** | 隔离 HOME 启动同一 release 二进制；`python3 evidence/I2-T01-r2/probe/probe_run.py "$TMPHOME"`：`axctl press <pid> AI 组织` + `axctl dump <pid> 50` + `screencapture -x` | `PRESS[AI 组织] result=0`；`AXHeading T=[岗位库 / 角色]`、`AXGroup T=[岗位库]`、`新建岗位草稿`、`岗位名称`/`岗位职责`/`岗位技能`、`AXButton T=[新建岗位]`、`岗位列表（10）`、10 条内置只读岗位（`只 读`/`发 布` 禁用，H=内置岗位为只读模板）；`src/dist/web/assets/index-BTsEQ5Ft.js` 命中 `岗位库 / 角色`×1、`role.updateDraft`×7、`draft_version_id`×15。证据：`probe/probe-report.json`、`probe/probe-log.json`、`probe/ax-dumps/03-ai-org.txt`、`probe/shots/03-ai-org.png`、`probe/qualification-static-diagnosis.txt` |
| ③ | `role.updateDraft → 发布` 按钮可达性与草稿/刷新恢复 | **PASS**（含草稿重启恢复 PASS） | `python3 evidence/I2-T01-r2/probe/probe_role_flow.py "$TMPHOME"`：真实鼠标点击 `axmouse`（AX 坐标→CGEvent）+ `keyctl.swift type` 输入表单，`axctl press 新建岗位 / 编辑草稿 / 保存草稿 / 发 布`，关闭进程后同隔离 HOME 重启并再次按 `发 布`；另按 `↻ 刷新` | `ROLE_CREATED asset_id=role-9c7b7815ac8f9dc4 version_id=role-v1-... status=draft`（列表 10→11）；`编辑草稿` → `编辑岗位草稿（真机验证岗位R2）`；`保存草稿` → `ROLE_DRAFT_UPDATED version_id=role-v2-... status=draft`；`发 布` → `ROLE_PUBLISHED version_id=role-v1-... status=published`；再留 `role-v3` 待发布草稿，**重启客户端后** `岗位列表（11）` 且按 `发 布` → `ROLE_PUBLISHED version_id=role-v3-... status=published`（`draft_version_id` 恢复实证）。`↻ 刷新` 仅刷 daemon 状态，持久化以完整重启验证。证据：`probe/role-flow-report.json`、`probe/role-flow-log.json`、`probe/ax-dumps/21-form-filled.txt`、`22-after-create.txt`、`23-edit-mode.txt`、`25-after-update-draft.txt`、`26-after-publish.txt`、`28-before-restart.txt`、`29-restart-org.txt`、`30-restart-after-publish.txt`、`probe/shots/22-after-create.png`（及 `-small.png`）、`30-restart-after-publish.png` |
| ④a | 资格子集负向提示（非子集 / 未知角色版本） | **BLOCKED** | 隔离 HOME 下 `axctl setvalue 搜索导航` 依次输入 `岗位/角色/资格/员工/团队` + 遍历 8 个一级导航页 `axctl press` + `axctl dump`；`probe/qualification-static-diagnosis.txt` 静态佐证（不计 Client PASS） | 全部 13 份 AX dump 中 `资格`/`QUALIFICATION`/`EMPTY_QUALIFICATION` 命中 **0**；HEAD `src/src/app/App.tsx` 未挂载 `EmployeeLibraryPage` / `TeamLibraryPage`，前端无员工资格分配或团队成员资格编辑 GUI，真机无法构造非子集/未知角色版本写入以触发提示。SQLite 触发器与 Rust/IPC 单测不作为 Client PASS。所需前置：HEAD 挂载员工/团队资格分配 GUI 并暴露负向错误提示。证据：`probe/qualification-probe.json`、`probe/qualification-static-diagnosis.txt`、`probe/probe-report.json`（`nav_search`/`nav_pages`）、`probe/ax-dumps/09-nav-search-*.txt`、`10-nav-*.txt` |
| ④b | 空资格负向提示 | **BLOCKED** | 同 ④a | 同上：GUI 无空资格执行人绑定或任务认领触发点，也无 `EMPTY_QUALIFICATION`/资格不足类提示出现。所需前置：可操作的空资格执行人绑定/任务认领 GUI 路径。证据同 ④a |
| ④c | `VERSION_CONFLICT` 负向提示 | **PASS** | `python3 evidence/I2-T01-r2/probe/probe_version_conflict.py "$TMPHOME"`：同隔离 HOME 启动 A/B 两个真实客户端窗口；A 点 `编辑草稿` 持有 `expected_version=4`，B 独立 `保存草稿` 将角色版本推进至 5，A 再以过期版本点 `保存草稿`；`axctl front <pid A>` + 截图 | 窗口 A AX 树出现 `AXImage T=[close-circle]` + `VERSION_CONFLICT: expected_version 4 does not match current role version 5` + `correlation_id=cid-18f5c3519563a908-d`（首轮为 `expected_version 3 ... current role version 4`）；窗口 B 同期 `ROLE_DRAFT_UPDATED version_id=role-v4-...`。真实 GUI 可见红色错误 Alert。证据：`probe/vc-report.json`、`probe/vc-log.json`、`probe/ax-dumps/44-B-after-save.txt`、`45-A-after-stale-save.txt`、`probe/shots/46-A-version-conflict-front.png`（及 `-small.png`） |

五态汇总：**PASS 4**（①、②、③、④c）、**FAIL 0**、**BLOCKED 2**（④a、④b）、**NOT_TESTED 0**、**UNSUPPORTED 0**。

## 3. 实测命令汇总（均在 `/Users/xuesh/www/Maestro` 执行）

```bash
git rev-parse HEAD                                    # 97dfcb062e9681369c294b361685c6a466838706
python3 scripts/client_harness.py --scenario CLIENT-SMOKE-01 \
  --head 97dfcb062e9681369c294b361685c6a466838706 \
  --evidence-dir /Users/xuesh/www/Maestro/evidence/I2-T01-r2   # exit 2: 裸 ID 需传文件路径
python3 scripts/client_harness.py --scenario tests/scenarios/CLIENT-SMOKE-01.json \
  --head 97dfcb062e9681369c294b361685c6a466838706 \
  --evidence-dir /Users/xuesh/www/Maestro/evidence/I2-T01-r2   # exit 0 (重建 HEAD 二进制)
python3 scripts/gate_record.py --check --out evidence/I2-T01-r2/gate.json \
  --required-method real_client_operation --head 97dfcb062e9681369c294b361685c6a466838706
TMPHOME=$(mktemp -d /tmp/maestro-i2t01-r2-home.XXXXXX)
HOME="$TMPHOME" python3 scripts/client_harness.py --scenario tests/scenarios/CLIENT-SMOKE-01.json \
  --head 97dfcb062e9681369c294b361685c6a466838706 --no-build \
  --cargo-target-dir /Users/xuesh/.maestro/cargo-target \
  --evidence-dir evidence/I2-T01-r2/probe/harness-builtin       # 二次 exit 0
swiftc -O scripts/keyctl.swift -o evidence/I2-T01-r2/probe/keyctl
swiftc -O evidence/I2-T01-r2/probe/axmouse.swift -o evidence/I2-T01-r2/probe/axmouse
python3 evidence/I2-T01-r2/probe/probe_run.py "$TMPHOME"
python3 evidence/I2-T01-r2/probe/probe_role_flow.py "$TMPHOME"
python3 evidence/I2-T01-r2/probe/probe_version_conflict.py "$TMPHOME"
rm -rf "$TMPHOME"; pgrep -fl maestro-desktop            # 无残留进程
```

`axctl` 由 harness 从内嵌 Swift 源码现场编译至 `evidence/I2-T01-r2/tools/axctl`。`probe/` 下脚本仅驱动真实 GUI（AX 读回、鼠标点击、键盘输入、截图），不调用业务 IPC/API、不改仓库脚本。

## 4. 失败 / 阻塞与风险摘要

- **旧 HEAD ② FAIL 已修复**：`App.tsx:1029-1036` 的 `isOrg` 分支挂载 `RoleLibraryPage`（`#/org` 默认与 `#/org?tab=roles`），本 HEAD 真机 `AI 组织` 直接呈现「岗位库 / 角色」，③ 与 ④c 因此由 BLOCKED 转为 PASS。
- **④a/④b 仍 BLOCKED**：资格负向校验仅存在于 SQLite 触发器与后端/Rust 单测（`src-tauri/desktop/src/employees.rs`、`tests/test_role_qualification_subset.py`）；前端虽有 `EmployeeLibraryPage.tsx`，但 `App.tsx` 未挂载，真机无资格分配入口。单测/触发器**未**计入 Client PASS。
- **默认 HOME 旧包覆盖风险仍在**：默认 HOME `runtime/updates/state/active.json` 仍指向 `rt-e2e-2 1.4.5`（`stderr=serving rt-e2e-2 1.4.5`），该旧包不含 `role.updateDraft`/`draft_version_id`。所有角色结论均基于隔离 HOME `serving built-in UI`；未修改或清理用户真实 HOME 与数据库。
- **gate.json 覆盖范围**：根 `gate.json` 与 `probe/harness-builtin/gate.json` 仅覆盖冻结 `CLIENT-SMOKE-01`（`real_client_operation=PASS`），不代表资格子集校验通过；角色 ②③④ 结论由 `probe/` 中真实 GUI 报告与截图支撑，等待独立 Reviewer 复核。

## 5. 对线上「00 现状盘点」三态建议（仅建议，不执行写入）

| 条目 | 建议状态 | 建议备注（须随结论保留） |
|---|---|---|
| `I2-T01`「角色管理与资格子集校验」 | **NOT_TESTED**（资格 GUI 未挂载，④a/④b 验收不可达；若按「部分验收项不可达即不通过」口径可记 **BLOCKED**，严禁标 PASS） | 绑定 HEAD `97dfcb062e9681369c294b361685c6a466838706`；`CLIENT-SMOKE-01` 回归 PASS（`evidence/I2-T01-r2/gate.json`，`real_client_operation=PASS`，指纹 `f6e33ed7…d64d215`）；隔离 HOME `serving built-in UI` 下真机 ②「岗位库 / 角色」PASS、③ `role.create → role.updateDraft → role.publish` 及重启草稿恢复 PASS、④c 双窗口 `VERSION_CONFLICT` 负向提示 PASS；④a 资格子集与 ④b 空资格 **BLOCKED**（`App.tsx` 未挂载 `EmployeeLibraryPage`/`TeamLibraryPage`，无资格分配 GUI）。默认 HOME 旧运行包 `rt-e2e-2 1.4.5` 覆盖风险需单列。待挂载资格 GUI 后按新 HEAD SHA 另派独立 Client Verifier 重验。 |
| 独立 Reviewer 复核 | 待另派 | 本实例未操作看板状态或线上文档。 |
