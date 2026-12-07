# SCENARIO-01 · CLIENT-TASK-I1.1-014-01 · AC-01 统一组件库

- 场景来源：`docs/iterations/i1.1/TASK-I1.1-014/TASK-EXECUTION-PLAN.yaml` → `client_validation.scenarios[0]`
- 被测 head：`3470a85d44f3463fb745a06ea61b7d04d9bb827a`（逐字取自 `Build & Runtime` 的 Commit 行）
- 客户端：`Maestro Desktop Client` 0.1.0，Build ID `6b16d118-3470a85`，exe sha256 `dde9da7419afbafc25df06dbd5bff46aa0b57ead96f814a0887b7614e5b89976`
- 会话：`run1`（app pid 24944，父进程 explorer，renderer pid 27488）与 `run3`（app pid 4472，renderer pid 27476）

## preconditions（实测）

| 前置项 | 实测 |
|---|---|
| 经 shell 启动 | 是。`explorer.exe` 拉起，进程父链 = explorer → 后代含 `--type=renderer` 的 WebView2 子进程 |
| renderer 存在 | 是。run1：app 24944 → browser 26872 → renderer **27488**；run3：app 4472 → browser 20784 → renderer **27476** |
| UIA 文本数远大于 6 | 是。启动初态 26 项；设计系统页 183 项（run2 197 项） |
| 未打开 docs/prototype/**.html | 是，全程只用安装/运行中的客户端窗口 |
| Build & Runtime Commit | `3470a85d44f3463fb745a06ea61b7d04d9bb827a` |

## 逐步骤 expected / actual

### 步骤 1 —— 启动并记录

- expected（YAML）：从开始菜单启动 Maestro Desktop Client，记录 PID、安装目录路径、窗口标题。
- actual：`explorer.exe "C:\Users\xuesh\AppData\Local\Temp\maestro-i11-014-run\maestro-desktop.exe"` 启动成功；PID 24944（父 explorer）；窗口标题 `Maestro Desktop Client`；窗口类 `Tauri Window`。安装目录 `C:\Users\xuesh\AppData\Local\Programs\Maestro Desktop Client` 内的 exe 为旧构建（sha256 `e7f95222…`，无内嵌 commit），本轮改用 MSI 同源构建产物 exe（sha256 与构建时一致），原因见 SUMMARY 受限项。
- 证据：`screenshots/S00-01-launch-initial.png`、`scripts/uia-00-launch.json`

### 步骤 2 —— 进入设计系统页

- expected（YAML）：进入 Dev/Diagnostics → State Matrix，点击 `Open Design System` 入口；确认路由变为设计系统页且页面标题同步。
- actual：点击侧栏 `Dev / Diagnostics`（真实鼠标点击 180,720），State Matrix 区出现（按钮 `Show Loading` / `Show Empty` / `Show Error` / `Show Offline` / `Open Design System`）；点击 `Open Design System`（978,400）后 document URL 变为 `http://tauri.localhost/#/diagnostics/design-system`，UIA 文本项 183，首个标题文本为 `Design System`，面包屑式头部仍为 `Maestro Desktop Client`。标题与路由同步。
- 证据：`screenshots/S01-01-state-matrix-before-open.png`、`screenshots/S01-02-design-system-top.png`、`scripts/uia-02-diag-open.json`、`scripts/uia-03-design-system.json`、`logs/urlinfo.txt`

### 步骤 3 —— Component Inventory 清单逐字记录

- expected（YAML）：逐字记录 `Component Inventory` 区块列出的基础组件清单（Button/Input/Select/Form/Table/Tag/Alert/Empty/Skeleton/Result/Tabs/Modal/Drawer/Tooltip/Progress/Badge/DatePicker）。
- actual（逐字，UIA 读取顺序）：`Layout`、`Menu`、`Breadcrumb`、`Button`、`Input`、`Select`、`Form`、`Table`、`Tree`、`Tabs`、`Modal`、`Drawer`、`Dropdown`、`Tooltip`、`Tag`、`Badge`、`Alert`、`Progress`、`Empty`、`Skeleton`、`Result`、`DatePicker`、`Notification`、`Message`，共 24 项；区块文案 `24 base controls, all re-exported from @maestro/ui.`。YAML 列出的 17 项全部包含在内，另含 7 项（Layout/Menu/Breadcrumb/Tree/Dropdown/Notification/Message）；`docs/28_UI组件库与Maestro设计系统.md` §2 白名单逐字即为这 24 项，二者一致（YAML 的 17 项是其子集）。
- 证据：`screenshots/S01-02-design-system-top.png`、`scripts/uia-03-design-system.json`

### 步骤 4 —— 6 个基础组件真实交互

- expected（YAML）：逐个交互至少 6 个基础组件：点击 Button、输入 Input、打开 Select 下拉、打开 Modal 并关闭、打开 Drawer 并关闭、切换 Tabs；确认均为同一视觉体系，操作无异常。
- actual（每条均为真实鼠标点击 / 真实键盘注入）：

| 组件 | 动作 | 结果 |
|---|---|---|
| Button | 点击 `Primary`（363,573） | 按钮可点击，无控制台错误弹窗，界面无异常 |
| Input | 点击 `Sample input`（424,621）后输入 `verifier-i11-014` | 文本逐字回显，输入框进入聚焦描边 |
| Select | 点击 `Sample select`（603,621）展开下拉 | 下拉展开，选项逐字为 `Doubao desktop`、`doubao CLI`、`dbx`；点击后值变为 `dbx` |
| Modal | 点击 `Open Modal`（379,669） | 对话框 `Sample Modal` 打开（含正文与 `Cancel` / `OK` / 关闭）；`Esc` 关闭成功 |
| Drawer | 点击 `Open Drawer`（498,669） | 右侧抽屉 `Sample Drawer` 打开（正文 `Drawer body.`）；`Esc` 关闭成功 |
| Tabs | 点击 `States` 页签（417,724） | 面板由 `Token tab` 切换为 `States tab`，页签下划线随动 |

- 视觉体系统一（run3 真实 DOM 计算样式）：Button `borderRadius 6px`、`height 32px`、`background rgb(47,111,235)`（= 页面 token `primary #2f6feb`）；Input `6px` / `32px` / 文字色 `rgb(31,41,55)`（= token `text #1f2937`）；Table 表头 `8px 0 0` / 背景 `rgb(242,245,249)`；Tag `4px`；全部 `font-size 14px` 且同一字体族。
- 证据：`screenshots/S01-03-button-input-typed.png`、`screenshots/S01-04-select-open.png`、`screenshots/S01-05-modal-open.png`、`screenshots/S01-08-run2-modal.png`、`screenshots/S01-06-drawer-open.png`、`screenshots/S01-07-tabs-states.png`、`logs/dom-tokens.json`

### 步骤 5 —— antd 类名前缀与「无第二套 UI 库」

- expected（YAML）：确认组件根节点含 antd 类名前缀，无第二套 UI 库类名。
- actual：两条独立证据。① UIA 元素 ClassName（真实渲染节点）：Button = `ant-btn … ant-btn-primary ant-btn-color-primary ant-btn-variant-solid`；Input = `ant-input … ant-input-status-error`；Select = `ant-select-input`；Modal 关闭 = `ant-modal-close`；Disabled 态按钮 = `ant-btn … ant-btn-default ant-btn-variant-outlined`。② 以 WebView2 远程调试端口做 DevTools 等效 DOM 读取（`Runtime.evaluate`），全站 class 前缀集合仅 `ant-`、`anticon-`、`css-`、`maestro-`（后两者为 antd CSS-in-JS 与项目自有命名），无 element-plus / chakra / MUI / bootstrap 等第二套库前缀；`ant-modal`（title `Sample Modal`）、`ant-drawer ant-drawer-right … ant-drawer-open`（title `Sample Drawer`）、`ant-tabs`、`ant-table` 均为 antd 根节点。
- 证据：`logs/dom-snapshot-design-system.json`、`logs/dom-snapshot-modal.json`、`logs/dom-snapshot-drawer.json`、`logs/form-error-uia.json`

## expected_result 与逐项判定

| expected_result 子句（YAML 逐字） | actual | 判定 |
|---|---|---|
| 设计系统页可经真实路由到达 | 路由 `#/diagnostics/design-system`，入口按钮 State Matrix → Open Design System | PASS |
| `Component Inventory` 清单与 FE-002 §2 白名单一致 | 24 项与 docs/28 §2 逐字一致（YAML 17 项为子集） | PASS |
| 6 个基础组件交互全部成功且视觉体系统一（同一 borderRadius/controlHeight/colorPrimary） | 6/6 交互成功；6px / 32px / #2f6feb / 14px 统一 | PASS |
| 页面不含非 antd 的基础控件实现 | class 前缀仅 ant-/anticon-/css-/maestro- | PASS |
| 无白屏、无控制台错误弹窗 | 全程无白屏；无错误弹窗（run1 首屏为持久化路由导致的 Workbench 占位页，点击 Dev/Diagnostics 后正常） | PASS |

## 结论

**PASS**（4/4 步骤 + 5/5 expected_result 子句）

## 证据索引

- 截图：`screenshots/S01-01…S01-09`、`screenshots/S00-01-launch-initial.png`
- UIA 树：`scripts/uia-00-launch.json`、`uia-01-diag.json`、`uia-02-diag-open.json`、`uia-03-design-system.json`、`uia-04-btn-input.json`、`uia-05-select-open.json`、`uia-06-modal-open.json`、`uia-07-drawer-open.json`、`uia-08-tabs-states.json`、`uia-26-cleanup.json`
- DOM/样式：`logs/dom-snapshot-design-system.json`、`logs/dom-snapshot-modal.json`、`logs/dom-snapshot-drawer.json`、`logs/dom-tokens.json`
