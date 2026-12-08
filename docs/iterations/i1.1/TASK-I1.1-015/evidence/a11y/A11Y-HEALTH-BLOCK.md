# G-SEC · A11Y · Daemon Health 区块可访问性

**Verdict: PASS（含一条未在真机执行的检查项，见 §5）**

被测 head：`ec829f2d3ac26fc02aa3afc0ce1409d5c595fea9`
证据来源：`src/src/features/diagnostics/DiagnosticsPage.tsx`（源码）、
`../verifier/round-20261208T140420Z/uia/ac01-01-health.json`（真机 UIA 树）、
`../verifier/round-20261208T140420Z/screenshots/ac03-02-stopped.png`（真机截图）

## 1. 状态不只依赖颜色

`HealthState` 的三条通道同时存在：

```tsx
<p className="maestro-health" role="status" aria-live="polite">
  <span aria-hidden="true">{icon}</span>{" "}
  <strong>{status.daemon_state}</strong>{" "}
  <span>({word})</span>
  {status.reason === undefined ? null : <span> — reason: {status.reason}</span>}
</p>
```

| 通道 | 实现 | 真机证据 |
| --- | --- | --- |
| 文字（主通道） | `daemon_state` + `(running/stopped/disconnected)` + `reason` | UIA `StaticText` 名称为 `RUNNING (running) — reason: ok`（`ac01-01-health.json`），`STOPPED (stopped) — reason: shutdown_completed`（`ac03-02-stopped.png`） |
| 图标（辅助） | `●` / `■` / `▲`，且 `aria-hidden="true"` | 截图可见 `●` / `■`；UIA 名称中**不含**该字符，证明它不污染可读名称 |
| 颜色（最弱） | CSS class `maestro-health` | 不作为唯一区分手段 |

**关键点**：可访问名称由「状态词 + 语义词 + reason」构成，色觉障碍用户与读屏用户拿到等价信息；
图标被 `aria-hidden`，不会在朗读时重复或产生「黑色方块」噪声。

## 2. 动态更新的播报

- `role="status"` + `aria-live="polite"`：状态翻转（`RUNNING → DISCONNECTED → RUNNING → STOPPED`）
  会被礼貌播报，不打断用户当前朗读。
- 无数据态另有一条 `role="status"` 的 `Health pending` 分支，避免首帧出现空 `<p>`。
- 1.5 s 静默轮询若每次都播报会形成噪声；这一点由 `state-machine` 的 `HEALTH_UPDATED` 独立路径约束
  （仅状态/序号变化才出动作），组件测试 `state-machine.test.ts` 守护「轮询不误触 STATUS_PENDING」。

## 3. 区块与区域命名

`DiagnosticsPage` 的三个分区均为带名称的可访问 region：

| region | `aria-label` |
| --- | --- |
| 状态矩阵 | `State Matrix` |
| 守护进程健康 | `Daemon Health` |
| 构建与运行时 | `Build & Runtime` |

真机 UIA 树中对应为三个 `GroupControl`，名称分别为 `State Matrix` / `Daemon Health` / `Build & Runtime`，
读屏用户可以按区域跳转，不必线性遍历整个页面。

## 4. 关闭入口有可读名称

| 入口 | 类型 | 可访问名称（真机 UIA） |
| --- | --- | --- |
| 刷新健康 | `ButtonControl` | `Refresh Health` |
| 拉起 / 重连守护进程 | `ButtonControl` | `Start / Reconnect Daemon` |
| 关闭守护进程 | `ButtonControl` | `Shutdown Daemon` |

`Shutdown Daemon` 是「关闭入口」，其名称完整表达动作对象（关的是 Daemon，不是应用），
且与 `Restart` 语义区分；三个按钮名称两两不同，不存在「按钮」「确定」这类无语境标签。

## 5. 键盘可达性

- 三个动作均为 antd `Button`，渲染为原生 `<button type="button">`：默认进入 Tab 序、
  `Enter`/`Space` 激活、焦点环由设计系统统一提供，无需手工 `tabIndex`。
- **未在真机执行 Tab 遍历取证**：本次 verifier 会话结束后，本机再无法拉起带 WebView2 renderer 的实例
  （详见 `SUMMARY.md` 的环境说明），因此「Tab 键逐项走查」只有源码与语义层证据，
  没有 UIA `IsKeyboardFocusable` 的逐元素快照。
- 该缺口不影响 AC-01/02/03 的判定（三条 AC 均不涉及键盘操作），已在
  `../result.json#known_limitations` 登记为 `a11y_tab_order_not_exercised_on_device`。

## 6. 与 014 既有 Gate 的一致性

014 已 Gate 的 `components.test.tsx` 断言 `role="status"` 与 `aria-live="polite"`
（L150–151，针对加载态）在 015 中继续通过；健康区块沿用同一约定，没有引入新的 a11y 口径。

## 7. 结论

状态信息三通道、动态播报、区域命名、动作可读名称四项均成立且有真机 UIA 证据；
键盘 Tab 序为「语义保证、未真机走查」。**A11Y 判定 PASS，附一条 known limitation。**
