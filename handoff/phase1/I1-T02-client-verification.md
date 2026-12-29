# I1-T02「全局布局与多面板容器」真机客户端验证记录（Client Verifier `CV-I1T02-01`）

## 1. 结论与绑定

| 项 | 值 |
|---|---|
| 看板绑定 | `I1-T02`「全局布局与多面板容器」（`todo_id: rL8E7m`） |
| 被测 HEAD SHA | `0c385717a6f76ffcbdce9049ae49743e12dd2c36`（仓库 `/Users/xuesh/www/Maestro`，`main`，`origin/main` 同步，工作区干净） |
| 冻结场景 | `tests/scenarios/CLIENT-SMOKE-01.json`（`scenario_id: CLIENT-SMOKE-01`，`task_id: TASK-SMOKE`，`mode: diagnostics_path`） |
| `gate.json` 绝对路径 | `/Users/xuesh/www/Maestro/evidence/I1-T02/gate.json` |
| `gate.json` 关键字段 | `method=real_client_operation`、`verdict=PASS`、`scenarios=["CLIENT-SMOKE-01"]`、`screenshots=["screenshots/diagnostics.png"]`、`pr_head_sha=0c385717a6f76ffcbdce9049ae49743e12dd2c36`、`fingerprint=37838ba398d3593998f1f4240be24a89365558dff47b747cd5e94ae341f3f02c` |
| harness 状态 | `exit_code=0`、`gate_validation=[]`、`environment_error=null`；`gate_record.py --check --required-method real_client_operation` → `PASS (exit 0)` |
| 关键读数 | `Build Commit=0c385717a6f76ffcbdce9049ae49743e12dd2c36`、`Data Source=TAURI_IPC_REAL`、`Mock Mode=DISABLED`、`daemon_state=RUNNING`、`db_state=READY`；`AXButton T=[Dev / Diagnostics]` `PRESS result=0`；截图 `6,360,325 bytes`；进程清理 `exit_code=-15, residual=false` |
| 时序 | build 92.53s（`--build auto`，stamp 由 `fe57c26b` 升级到 `0c385717`）、launch 5.32s、steps 1.75s、total 104.49s |
| 隔离声明 | 独立实例，未替实现者自证；未写业务代码、未改契约/迁移/守卫/CI/规则/冻结场景、未提交 git、未改线上飞书文档或看板状态；等待独立 Reviewer 复核 |

**重要环境发现（影响覆盖面）**：默认 HOME 下 `~/Library/Application Support/local.maestro.desktop/runtime/updates/state/active.json` 指向已激活的旧运行包，客户端 stderr 输出 `[maestro-update] serving rt-e2e-2 1.4.5`，因此冻结场景 harness 的真实 GUI 实际运行的是旧包 UI（非 HEAD 内置前端）。为验证 HEAD 内置 UI，补充探针以**同一 release 二进制**配合隔离 `HOME=evidence/I1-T02/probe/home-P00` 启动，stderr 为 `[maestro-update] serving built-in UI`，以下 ②③④ 均在该内置 HEAD UI 上实测。两种模式均已记录，未伪造 `gate.json`。

## 2. 逐项五态结论

| # | 派发核验项 | 状态 | 实测命令 / 方式 | 关键 AX 读数与证据路径 |
|---|---|---|---|---|
| ① | 冻结场景 `CLIENT-SMOKE-01` 回归不破（`/diagnostics` 与 `Dev / Diagnostics` AX 标题） | **PASS** | `python3 scripts/client_harness.py --scenario tests/scenarios/CLIENT-SMOKE-01.json --head 0c385717... --evidence-dir /Users/xuesh/www/Maestro/evidence/I1-T02`；`python3 scripts/gate_record.py --check --out evidence/I1-T02/gate.json --head 0c385717... --required-method real_client_operation`；补充：`axctl press <pid> Dev / Diagnostics`（内置 HEAD UI） | `harness-report.json` 3 步均 PASS，`gate.json` 1 项 `real_client_operation=PASS`，`missing=[]`；`Dev / Diagnostics` AXButton 精确匹配 `PRESS result=0`；内置 UI 探针 breadcrumb/heading=`Dev / Diagnostics` 且 `Commit=0c385717...`、`TAURI_IPC_REAL`、`DISABLED`。证据：`evidence/I1-T02/gate.json`、`harness-report.json`、`screenshots/diagnostics.png`、`probe/ax-dumps/02-diagnostics-00.txt` |
| ② | 新 8 页一级导航与 3 组侧栏 | **PASS** | `axctl press <pid> <label>` × 8 + `axctl dump <pid> 50`；`probe/probe_run.py` | `AXMenu` 下 `WORKSPACE`=[组织总览, 工作与项目, Agent 协作]、`ORGANIZATION`=[AI 组织, 工作流中心, 知识中心]、`INFRASTRUCTURE`=[执行环境, 质量与治理]；8 个 `AXMenuItem` 的 `AXPress` 全部 `exit=0`，面包屑 `AXGroup` 与标签逐一精确一致。证据：`probe/probe-report.json`、`probe/ax-dumps/01-settled.txt`、`probe/ax-dumps/nav-01..08-*.txt`、`probe/shots/nav-01..08.png` |
| ③a | 左导航折叠/展开 | **PASS** | `axctl press <pid> 折叠导航栏 / 展开导航栏` + `axctl dump` + `axgeom2 dump` | 折叠后 `AXButton T=[展开导航栏]`、左栏 `AXGroup S=(64,768)`（原 `S=(252,768)`）、`调整导航栏宽度` splitter 消失；展开后恢复 `折叠导航栏`、`S=(252,768)`、splitter 重现。证据：`probe/ax-dumps/collapse-on.txt`、`collapse-off.txt`、`geom3-expanded-inspector.txt`、`geom3-collapsed-inspector.txt` |
| ③b | 顶栏 / 主区 / 右侧详情容器 | **PASS** | `axctl press <pid> 切换详情面板` + `axctl dump` + `axgeom2 dump` | 顶栏：`折叠导航栏`/`搜索导航`/`↻ 刷新`/`切换详情面板` 与面包屑 `AXList`；主区：`AXWebArea S=(1280,768)` 与真实 IPC 数据（如 `active_runs=0`）；右侧：`AXSplitter T=[调整详情面板宽度] P=(1211,176) S=(5,708)`（约 320px 宽）、`详情面板` 头及 `页面：/项目：/工作项：/视图：/Daemon：` 全部命中；关闭后 resizer 消失。证据：`probe/ax-dumps/inspector-on.txt`、`inspector-off.txt`、`geom3-expanded-noinspector.txt`。注：probe3 命名与状态相反——`geom3-expanded-inspector.txt` 实为 `inspectorOpen:false`，`geom3-expanded-noinspector.txt` 实为 `inspectorOpen:true`（`probe/probe3-report.json`） |
| ③c | 宽度调整（键盘） | **PASS**（仅左栏） | `keyctl Tab` 聚焦 `调整导航栏宽度` → `keyctl_extra Right <pid>` → 读取 `maestro.ui.layout.v1` | 键盘调整 AX 读数不变（`probe/probe-report.json` `resize_keyboard.changed=false`），调整后 `localstorage-*.json` 为 `siderWidth:252`，依据代码默认 236 与调整后持久化值推断，非直接实测差值；`AXSplitter V=[50]` 为静态读数，不作为宽度判据。右侧详情面板宽度拖拽/键盘调整：**NOT_TESTED**（未实测）。证据：`probe/probe-report.json`、`probe/probe-log.json`、`probe/localstorage-final.json`、`probe/ax-dumps/resize-after.txt` |
| ③d | `maestro.ui.layout.v1` 持久化与重启恢复 | **PASS** | WebKit LocalStorage 只读快照 + 终止后同 HOME 重拉起 release 二进制 + `axctl dump` | 存储值 `{"siderCollapsed":true,"siderWidth":252,"inspectorOpen":true,"inspectorWidth":320,"lastProjectId":null,"lastWorkItemId":null}`；重启后 AX 读回 `展开导航栏` + `调整详情面板宽度` + `详情面板`，再启动仍恢复。证据：`probe/localstorage-final.json`、`probe/localstorage-restored.json`、`probe/ax-dumps/persist-after-restart.txt`、`probe/ax-dumps/geom-restored-ax.txt` |
| ③e | WebView 同页刷新（Cmd+R）恢复 | **BLOCKED** | `keyctl type "ZZPROBE reload marker"` → `keyctl_extra cmdr <pid>` → 轮询 `axctl dump` | 标记在 30 次轮询（6s）内未清除，说明 release WKWebView 未响应 Cmd+R 重载；Tauri Cargo.toml 未启用 `devtools` feature，无 WebView 重载入口；顶栏 `↻ 刷新` 仅调用 `refreshStatus("none")` 刷新 daemon 状态（`src/src/app/App.tsx:905`），无法在同页触发真正 reload。已用「重启恢复」（③d）替代证明持久化，但不冒充同页刷新。证据：`probe/probe2-report.json`、`probe/ax-dumps/reload-marked.txt`、`reload-after-29.txt` |
| ④ | P00 首屏 `#/runtime` → `#/overview` | **PASS** | 启动后 0.05s 间隔高频 `axctl dump` 轮询（`probe/probe_run.py`） | 采样 0：面包屑 `执行环境` + 主区 `AXHeading [启动与资源]`；采样 2：面包屑与主区均 `组织总览`。注：AX 不直接暴露 hash，以面包屑/页面标题作为路由投影。证据：`probe/p00-samples.json`、`probe/ax-dumps/p00-000.txt`、`p00-002.txt` |
| ⑤ | 旧 14 路由重定向 | **NOT_TESTED** | 只读代码核对 + GUI 可达性排查（`axctl press 工作与项目` 后查 `去接入` 入口） | release 客户端无地址栏、未编入 DevTools，GUI 无法输入 `#/settings` 等旧 hash；代码内唯一 GUI 入口 `#/startup-cli`（`去接入` 按钮）在本机当前状态下未渲染（`healthyNow !== 0`）。实现者的 `src/src/navigation.test.ts` 单测不作为 Client PASS。证据：`probe/ax-dumps/nav-02-工作与项目.txt`、`probe/probe-report.json` |

## 3. 实测命令汇总（均在 `/Users/xuesh/www/Maestro` 执行）

```bash
python3 scripts/client_harness.py --dry-run --scenario tests/scenarios/CLIENT-SMOKE-01.json
python3 scripts/client_harness.py --scenario tests/scenarios/CLIENT-SMOKE-01.json \
  --head 0c385717a6f76ffcbdce9049ae49743e12dd2c36 --evidence-dir /Users/xuesh/www/Maestro/evidence/I1-T02
python3 scripts/gate_record.py --check --out evidence/I1-T02/gate.json \
  --head 0c385717a6f76ffcbdce9049ae49743e12dd2c36 --required-method real_client_operation
swiftc -O scripts/keyctl.swift -o evidence/I1-T02/probe/keyctl
swiftc -O evidence/I1-T02/probe/keyctl_extra.swift -o evidence/I1-T02/probe/keyctl_extra
swiftc -O evidence/I1-T02/probe/axgeom2.swift -o evidence/I1-T02/probe/axgeom2
python3 evidence/I1-T02/probe/probe_run.py    # P00 / 3 组 8 页 / diagnostics / 折叠 / 详情 / 键盘宽度 / 重启恢复
python3 evidence/I1-T02/probe/probe_run2.py   # 几何初探与 Cmd+R 重载否定性探针
python3 evidence/I1-T02/probe/probe_run3.py   # AX 几何 + localStorage 最终快照
```

说明：`--scenario CLIENT-SMOKE-01` 直接传裸 ID 会报 `scenario file does not exist`，按 harness 接口改为 `tests/scenarios/CLIENT-SMOKE-01.json`；`probe/` 下 swift 辅助工具仅为探针（复用 `scripts/keyctl.swift` 与内嵌 `axctl.swift` 的 CGEvent/AXUIElement 机制），未修改仓库脚本。

## 4. 失败 / 阻塞与风险摘要

- **无 FAIL**：`gate.json` 与冻结场景 3 步全部 PASS，harness `exit_code=0`。
- **BLOCKED**：③e WebView 同页刷新恢复（无 GUI reload 入口，Cmd+R 无效）。
- **NOT_TESTED**：⑤ 旧 14 路由重定向（GUI 无法输入旧 hash）；③c 右侧详情面板宽度调整；其他核心业务交互、登录态、安装器/升级、Windows 端、独立 Reviewer 复核。
- **环境风险（须 Reviewer 关注）**：默认 HOME 存在已激活旧运行包 `rt-e2e-2 1.4.5`，会覆盖 HEAD 内置前端；建议后续在干净环境或先停用旧包再跑冻结场景，以免「场景 PASS」被误读为「HEAD 新 UI 已被冻结场景覆盖」。探针已用隔离 HOME 补齐 HEAD 内置 UI 证据，并在结束时通过真实 GUI 将布局恢复为展开导航 + 关闭详情（`siderCollapsed:false, siderWidth:252, inspectorOpen:false, inspectorWidth:320`）。

## 5. 对线上「00 现状盘点」三态建议（仅建议，不执行写入）

| 条目 | 建议状态 | 建议备注（须随 PASS 一并保留） |
|---|---|---|
| `I1-T02`「全局布局与多面板容器」 | **PASS（附限制）** | 绑定 HEAD `0c385717`，`real_client_operation=PASS`（`CLIENT-SMOKE-01`，`gate.json` 路径与指纹 `37838ba3…3f02c`）；补充真机探针已覆盖 8 页/3 组、折叠、顶栏/主区/详情容器、`maestro.ui.layout.v1` 持久化与重启恢复、P00 `#/runtime`→`#/overview`；**旧 14 路由重定向仍 NOT_TESTED，WebView 同页刷新恢复 BLOCKED，不得写成已测通过**；默认 HOME 旧运行包 `rt-e2e-2 1.4.5` 覆盖风险需单列。若看板不接受「附限制 PASS」，则保持 `NOT_TESTED` 直至补测⑤与同页刷新。 |
| 独立 Reviewer 复核 | 待另派 | 本实例未操作看板状态或线上文档。 |
