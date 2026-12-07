# SCENARIO-03 · CLIENT-TASK-I1.1-014-03 · AC-03 键盘焦点与无障碍

- 场景来源：`TASK-EXECUTION-PLAN.yaml` → `client_validation.scenarios[2]`
- 被测 head：`3470a85d44f3463fb745a06ea61b7d04d9bb827a`
- 会话：`run1`（pid 24944，renderer 27488，最大化窗口）做 Tab 序列、循环与 Modal 焦点；`run2`（pid 25588，renderer 13300）做 12 步落点与放大焦点截图；`run3`（pid 4472，renderer 27476）做 Space 激活与 DOM 级 aria 关联复核
- 键盘注入方式：真实 `keybd_event`（uiautomation `SendKeys`），不是 UIA Invoke/SetValue

## preconditions（实测）

| 前置项 | 实测 |
|---|---|
| 设计系统页含 `Accessibility` 区块 | 是，含 `Status without colour` 七态与 `Form error association` 卡片；但区块内**没有独立的「焦点示例」子块**，焦点验证在整页控件上做（该差异记录于此） |
| 可用真实键盘事件与 UIA 焦点读取 | 是，`Tab`/`Shift+Tab`/`Enter`/`Space`/`Esc`/方向键均生效，`GetFocusedControl()` 可逐次读取落点 |

## 逐步骤 expected / actual

### 步骤 1 —— Tab 前 12 个落点

- expected（YAML）：在设计系统页按 Tab 从页面顶部开始遍历，记录前 12 个焦点落点顺序，确认顺序与视觉阅读顺序一致、无焦点陷阱（可循环回到起点）。
- actual（真实 Tab，逐次记录控件类型 / 名称 / 矩形）：

| # | 控件 | 名称 | 屏幕坐标 |
|---|---|---|---|
| 1 | ButtonControl | Primary | 264,471 |
| 2 | ButtonControl | Default | 350,471 |
| 3 | ButtonControl | Danger | 435,471 |
| 4 | ButtonControl | Hover me | 614,471 |
| 5 | EditControl | Sample input | 264,519 |
| 6 | ComboBoxControl | Sample select | 484,524 |
| 7 | EditControl | Sample date | 652,524 |
| 8 | ButtonControl | Open Modal | 264,567 |
| 9 | ButtonControl | Open Drawer | 381,567 |
| 10 | ButtonControl | Badge | 503,567 |
| 11 | TabItemControl | `Tab 1 of 2 Tokens` | 264,627 |
| 12 | PaneControl | Tokens | 264,677 |

  顺序与视觉阅读顺序一致（自左向右、自上而下）；`Disabled` 按钮（视觉第 4 个）被正确跳过，符合不可聚焦语义。继续 Tab 至第 22 步时回到第 1 个落点 `Show Error`，构成 22 步闭环（含侧栏 `Menu` 与 `Dev / Diagnostics`），无焦点陷阱、可循环。
- 证据：`logs/tab-order-12.json`、`logs/tab-order-14.json`、`logs/tab-cycle.json`

### 步骤 2 —— 每个落点的焦点态截图

- expected（YAML）：对每个落点截取焦点态截图，确认焦点环可见（对比度足够、非仅 1px 淡色）。
- actual：每个落点均截图并另存 4 倍放大裁剪。放大图显示：Primary 按钮外有浅蓝外轮廓（与深蓝填充明显区分）；输入框获得 2px 饱和蓝描边 + 外发光；页签、下拉、覆盖层按钮同为 `ant-btn` 焦点环样式。焦点环为设计系统统一实现，非浏览器默认 1px 细线。
- 证据：`screenshots/S03-02-focus-01…14.png`、`screenshots/S03-08-tab-01…12.png` 与对应 `-zoom.png`、`screenshots/S03-07-focus-zoom-primary.png`

### 步骤 3 —— Button 与 Select 的键盘可达可操作

- expected（YAML）：在 `Accessibility` 区块用键盘操作一个 Button（Enter/Space 触发）与一个 Select（方向键选择 + Enter 确认），确认键盘可达可操作。
- actual：
  - Button / Enter：焦点置于 `Open Modal`（Tab 序列第 8 位），按 `Enter` → `Sample Modal` 对话框打开。
  - Button / Space：焦点置于 `Open Drawer`（第 9 位），按 `Space` → `Sample Drawer` 抽屉打开，读到 `Drawer body.`。
  - Select：焦点经 `Shift+Tab` 落在 `Sample select`（`ant-select-input`），按 `Down` 展开下拉，`Enter` 确认，控件显示值由占位变为 `Doubao desktop`。
- 证据：`logs/modal-focus-trap.json`、`logs/space-key-drawer.json`、`screenshots/S03-05-select-keyboard-open.png`、`screenshots/S03-06-select-keyboard-chosen.png`、`screenshots/S03-12-space-opens-drawer.png`

### 步骤 4 —— Modal 焦点管理

- expected（YAML）：打开 Modal，确认焦点移入弹层内部、Tab 在弹层内循环、Esc 关闭后焦点回到触发按钮。
- actual：焦点移入弹层后落在 `ant-modal-close` 关闭按钮；连续 7 次 Tab 的落点为 关闭 → Cancel → OK → 关闭 → Cancel → OK → 关闭，全部位于对话框矩形 `(700,123)-(1220,285)` 内（逐次计算 `inside_dialog = true`）；按 `Esc` 后对话框关闭，焦点回到触发按钮 `Open Modal`（rect 264,567-374,600）。
- 证据：`logs/modal-focus-trap.json`、`logs/esc-focus-return.json`、`screenshots/S03-03-modal-focus-inside.png`、`screenshots/S03-04-esc-focus-return.png`

### 步骤 5 —— 表单错误关联

- expected（YAML）：提交一个表单错误（空必填），确认错误文案与输入框通过 aria-describedby/aria-invalid 关联，且 UIA 可读到错误文本。
- actual：点击 `Session name` 输入框（该输入为空且必填）后按 `Enter` 提交，错误态保持不变。DOM 读取（DevTools 等效）逐字得到：`aria-invalid = "true"`、`aria-describedby = "session-name-error"`，被引用节点 `id = session-name-error`、`role = "alert"`、文本 `Session name is required.`；输入框类名含 `ant-input-status-error`。UIA 侧同一文案可读为独立文本节点 `Session name is required.`（位于输入框下方）。
- 说明：该样例为预置错误态卡片，页面本身没有校验拦截逻辑，`Enter` 提交不改变状态；aria 关联与 UIA 可读性均已实证。
- 证据：`logs/dom-snapshot-design-system.json`、`logs/form-error-uia.json`、`logs/form-error-after-submit.json`、`screenshots/S03-09-form-error-submit.png`

### 步骤 6 —— 状态非仅颜色

- expected（YAML）：读取 `StatusTag` 区域：确认状态同时以文字/图标表达，非仅颜色；用灰度截图或色盲模拟判断仍可区分。
- actual：`Status without colour` 组内 7 个状态逐字为 `Pending`、`Loading…`、`Ready`、`Attention`、`Error`、`Conflict`、`Unavailable`，每个都有独立图标形状（圈-横、旋转、对勾圈、三角感叹、叉圈、循环箭头、斜杠圈）与文字；元素的 UIA 名称直接来自 aria-label，例如 `Pending: idle, no result yet`、`Conflict: version mismatch, refresh required`。灰度化截图后 7 个标签仍可凭图标形状与文字完全区分。
- 证据：`screenshots/S03-10-statustags-colour.png`、`screenshots/S03-11-statustags-grayscale.png`、`logs/dom-snapshot-design-system.json`（statusTag 段）

## expected_result 与逐项判定

| expected_result 子句（YAML 逐字） | actual | 判定 |
|---|---|---|
| Tab 顺序与视觉顺序一致且有循环 | 12 个落点顺序 = 视觉阅读顺序；22 步闭环回到起点 | PASS |
| 焦点环在截图中可见 | 放大截图可见统一焦点环（按钮外轮廓 / 输入框 2px 蓝边） | PASS |
| Button/Select 键盘可操作 | Enter、Space 均触发；方向键 + Enter 完成 Select 选择 | PASS |
| Modal 焦点管理与 Esc 归还焦点正确 | 焦点入弹层、7 次 Tab 全在弹层内、Esc 后回到触发按钮 | PASS |
| 表单错误可被 UIA 读到并与输入关联 | `aria-invalid=true`、`aria-describedby=session-name-error`（role=alert）；UIA 读到错误文本 | PASS |
| 状态非仅依赖颜色 | 7 态均含文字 + 独立图标，灰度下仍可区分 | PASS |

## 结论

**PASS**

## 证据索引

- 截图：`screenshots/S03-02…S03-12`（含 `-zoom` 焦点放大图）
- 日志：`logs/tab-order-12.json`、`logs/tab-order-14.json`、`logs/tab-cycle.json`、`logs/modal-focus-trap.json`、`logs/esc-focus-return.json`、`logs/form-error-uia.json`、`logs/form-error-after-submit.json`、`logs/space-key-drawer.json`、`logs/drawer-closed.json`、`logs/dom-snapshot-design-system.json`
