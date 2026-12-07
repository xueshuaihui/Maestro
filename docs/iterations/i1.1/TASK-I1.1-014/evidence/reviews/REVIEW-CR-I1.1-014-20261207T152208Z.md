# REVIEW — G-CR / TASK-I1.1-014

| 字段 | 值 |
|---|---|
| `review_id` | `CR-I1.1-014-20261207T152208Z` |
| `reviewed_head_sha` | `1c2b7c7cca407bd497ddc50e778410a1591e4e40` |
| `branch` | `feature/TASK-I1.1-014/claim-i1.1-014-aafeae78`（base `main`，merge-base `4ef3e5384717fe8c8bafc9a2032641f37f5ece99`） |
| `role` | `code_reviewer` |
| `gate` | `G-CR`（`TASK-EXECUTION-PLAN.yaml:221-233`） |
| `reviewed_at_utc` | `2026-12-07T15:22:08Z` |
| `decision` | **FAIL** |
| 证据来源 | 本文件所有结论均来自我在 `C:/Users/xuesh/.maestro/worktrees/maestro-i1.1-014` 上亲自执行的 `git` / `grep` / `sha256sum` 与对 `src/node_modules/antd@6.7.2` 源码的静态阅读。**未**运行 `pnpm test` / `lint` / `typecheck` / `build`（QA 职责，且工作树有并发 `tauri build`）。未采信任何实现方自测结论。 |

---

## 1. `diff_vs_pcr_write_scopes`

批准范围（PCR-I1.1-014-001 §1）：`src/src/shared/ui/`、`src/src/shared/theme/`、`src/src/features/`、`src/`、`.github/workflows/`、`docs/`。

命令：

```bash
git -c core.quotepath=false diff --name-only origin/main...HEAD          # 42 个路径
git -c core.quotepath=false diff --name-only origin/main...HEAD \
  | awk '{p=$0; if (p ~ /^"(src|docs)\// || p ~ /^src\// || p ~ /^docs\// || p ~ /^\.github\/workflows\//) ok++; else print "OUT_OF_SCOPE: " p} END {print "in_scope=" ok}'
# => in_scope=42（无 OUT_OF_SCOPE 行）
```

| 组 | 文件 | 计数 |
|---|---|---|
| `src/src/shared/ui/`（新增） | `antd/index.ts`、`antd/provider.tsx`、`antd/surface.ts`、`antd/surface.test.ts`、`index.ts`、`maestro/agent-client-card.tsx`、`maestro/index.ts`、`maestro/state-panel.tsx`、`maestro/status-tag.tsx` | 9 |
| `src/src/shared/theme/`（新增） | `index.ts`、`light.ts`、`tokens.ts`、`tokens.test.ts` | 4 |
| `src/src/features/` | `design-system/DesignSystemPage.tsx`、`design-system/component-coverage.ts`、`design-system/components.test.tsx`、`design-system/design-system.test.tsx`、`diagnostics/DiagnosticsPage.tsx`、`navigation/navigation.ts`、`workbench/StatusPanel.tsx`、`workbench/WorkbenchPage.tsx` | 8 |
| `src/` 其它 | `app/App.tsx`、`eslint.config.mjs`、`package.json`、`pnpm-lock.yaml`、`scripts/alias-hooks.mjs`、`scripts/alias-register.mjs`、`tsconfig.json`、`tsconfig.node.json`、`tsconfig.ui.json`、`tsconfig.web.json`、`vite.config.ts`、`.gitignore` | 12 |
| `src/` 删除 | `src/src/theme/maestro-tokens.ts`（`D`，内容已被 `shared/theme/tokens.ts` 取代） | 1 |
| `docs/` | `17_ADR…md`、`24_前端技术架构…md`、`28_UI组件库…md`、`SHA256SUMS.txt`、`TASK-I1.1-014/PCR-005-…md`、`TASK-I1.1-014/TASK-EXECUTION-PLAN.yaml`、`tasks/cards/TASK-I1.1-014.md`、`tasks/tasks.yaml` | 8 |
| `.github/workflows/` | **无** | 0 |

**越界计数：0 / 42。**

补充核查：

- `.github/workflows/` **零改动**：`git diff --stat origin/main -- .github` → 空输出。满足 PCR-005 §1「与 `origin/main` 逐字一致」。
- 删除的 `src/src/theme/maestro-tokens.ts` 落在 `src/` 内，且 `grep -rn "maestro-tokens\|theme/maestro" src/src src/tsconfig*.json src/vite.config.ts` → 无残留引用；新 `tokens.ts` 保留了 `colorPrimary:#2f6feb`、`bgBase/bgContainer:#ffffff`、`border:#e3e8ef`、`text:#1f2937`、spacing 4/8/16/24、`borderRadius:6`、`controlHeight:32`、`fontSize:14`、`boxShadow` 原值（逐项比对 `git show origin/main:src/src/theme/maestro-tokens.ts`），无静默视觉漂移。
- `docs/tasks/tasks.yaml` 只改了 `task_spec_sha256` 与其注释，**未**改 `status` / `readiness`（`readiness: ready` 保持），符合 PCR-001 §4「功能 PR 不得私改状态字段」。

## 2. `antd_import_discipline_review`

独立 grep（不采信 `surface.test.ts` 的结论）：

```bash
grep -rnE "from *['\"]\((antd|@ant-design/icons)\)" src/src
grep -rnE "^ *import *['\"]" src/src                                  # 裸副作用 import
grep -rn "antd/\|@ant-design\|require(\|import(" src/src --include=*.ts --include=*.tsx
grep -rn "antd" src/src/features src/src/app
```

结果（全部命中，逐条判定）：

| 文件:行 | 语句 | 判定 |
|---|---|---|
| `src/src/shared/ui/antd/surface.ts:41,43,46,58` | `from "antd"` / `from "@ant-design/icons"` | ✅ 白名单 |
| `src/src/shared/ui/antd/provider.tsx:2,3` | `from "antd"`、`from "antd/locale/zh_CN.js"` | ✅ 白名单 |
| `src/src/shared/theme/light.ts:9` | `import type { ThemeConfig } from "antd"` | ⚠️ 类型专用，运行期被擦除，不在两份白名单文件内但被 `surface.test.ts` 的 `ANTD_TYPE_ONLY_ALLOWLIST` 显式放行 → 见 F-5（nit） |

- `src/src/features/**` 与 `src/src/app/**` 内**零** antd / icons 运行时导入；命中的三处仅为文案/字符串（`component-coverage.ts:63` 测试名、`components.test.tsx:149` 正则、`DesignSystemPage.tsx:90` 正文）。
- 无单引号变体、无裸副作用 `import "antd"`、无 `require("antd")`、无动态 `import("antd")`。唯一裸 import 是 `src/src/main.tsx:7` 的 `./app/styles.css`（CSS，无关）。
- 业务代码统一经 `@maestro/ui`：`App.tsx:3`、`DiagnosticsPage.tsx:2`、`WorkbenchPage.tsx:2`、`StatusPanel.tsx:2`、`DesignSystemPage.tsx:4-27`；`shared/ui/maestro/*` 经 `../antd/index.js` 相对导入（层内合法）。

**结论：导入纪律成立，运行时边界零泄漏。**

顺带核验 `surface.test.ts` 的守护强度（不是结论来源，只评估其强度）：`SPECIFIER = /from[ \t]+"…"/` 只匹配双引号 `from "…"`，不覆盖单引号、`require()`、动态 import 与裸副作用导入。当前代码库无此类变体（我上面的独立 grep 已覆盖），但守护本身有洞 → F-6（nit）。

## 3. 绕过扫描（`no_bypass`）

```bash
grep -rn "eslint-disable\|eslint-enable" src/src src/eslint.config.mjs        # (none)
grep -rn "@ts-ignore\|@ts-expect-error\|@ts-nocheck" src/src src/scripts …     # (none)
grep -rn "continue-on-error" .github/workflows                                 # 仅 ci.yml:11 既有注释文本
git diff origin/main -- src/eslint.config.mjs
```

- `eslint-disable` / `eslint-enable`：0 处。
- `@ts-ignore` / `@ts-expect-error` / `@ts-nocheck`：0 处。
- `continue-on-error`：`ci.yml` 未改动，仅第 11 行既有注释「Do not add continue-on-error or `if: false` here」。
- `eslint.config.mjs` diff **只有一行** `ignores`：`+ "dist-ui/**"`、`+ "scripts/**"`。无任何 rule 降级（`@typescript-eslint/no-explicit-any: error`、`no-console: error` 均保持）。`dist-ui/**` 是新增构建产物目录，合理；`scripts/**` 让两个新增 Node loader 免于 lint，无说明 → F-3（minor）。

## 4. `deprecation_scan`

```bash
grep -rnE "\b(direction|split|bodyStyle|visible|overlay|dropdownRender|bordered)\s*=" src/src src/scripts --include=*.ts --include=*.tsx --include=*.mjs
# => (none)
grep -rn "message=" src/src --include=*.tsx
# => (none)
grep -rn "orientation=" src/src --include=*.tsx
# => 5 处：DesignSystemPage.tsx:146,236,249、agent-client-card.tsx:35、state-panel.tsx:139
```

- v6 废弃属性（`Space.direction`、`Space.split`、`bodyStyle`、`Modal/Drawer.visible`、`Tooltip.overlay`、`Alert.message`、`dropdownRender`、`bordered`）：**全仓库零残留**，与任务说明的「已迁移 5 处 `orientation`」完全吻合（5 处已独立数清）。
- 交叉验证 antd 源码：`src/node_modules/antd/es/space/index.d.ts:29` 仍保留 `direction?: Orientation`（deprecated），实际使用 `orientation`；`antd/es/alert/Alert.d.ts:48-50` 确认 `message` 标注 `@deprecated please use 'title'`，而代码用 `title`（`state-panel.tsx:83,113`、`StatusPanel.tsx:47,70`）。`antd` 实际安装版本 `6.7.2`（`src/node_modules/antd/package.json`），`@ant-design/icons@6.3.4`（lockfile:82），主版本同步。

## 5. `a11y_implementation_review`

| 检查项 | 结论 | 代码位置 / 证据 |
|---|---|---|
| StatusTag 三通道（图标 + 文字 + `aria-label`） | ✅ 成立 | `src/src/shared/ui/maestro/status-tag.tsx:44-52`：`<Tag icon={<Icon aria-hidden="true"/>} aria-label={`${text}: ${meta.description}`}>{text}</Tag>`。图标 `aria-hidden` 避免重复朗读；`text` 来自 `STATE_TONE_META[tone].label`（`tokens.ts:126-171`），7 个 tone 全有 label/description/icon，不依赖单一颜色。`Tag` 的 `...restProps` 落到 `<span>`（`antd/es/tag/index.js:39`），`aria-label` 真实下发。 |
| 表单错误 `aria-invalid` / `aria-describedby` | ❌ 未成立（F-1，major） | `src/src/features/design-system/DesignSystemPage.tsx:249-253`：`<Input aria-label="Session name" status="error">` 无 `aria-invalid`、无 `id`；错误文本 `role="alert"` 无 `id`，无 `aria-describedby` 指向它。卡片标题却写「Form error association」。测试侧 `design-system.test.tsx:53` 只断言 `role="alert"`，`components.test.tsx` 的 `SPECIAL_ASSERTIONS["form-error"]` 只断言 class 与 `<label>`，**没有任何测试守护该关联**。注：`Form.Item` 路径本身是好的——antd `form/FormItem/index.js:252,255` 在 error 态自动写入 `aria-describedby` 与 `aria-invalid`，所以测试里的 `form-error` 场景（`components.test.tsx:47-51`）确实带关联；问题只在产品代码里手写的那一处。 |
| StatePanel `role` / `aria-live` | ⚠️ 部分成立 | loading：`role="status" aria-live="polite"`（`state-panel.tsx:54`）✅；empty：`role="status"`（:65，`status` 隐含 polite）✅；error / conflict：依赖 antd `Alert` 自带的 `role="alert"`（`antd/es/alert/Alert.js:225` 硬编码 `role: "alert"`）✅；disabled：`aria-disabled="true"` 在容器 div（:138），但该 div 不可聚焦且未加 `inert`/`tabIndex`，纯咨询性（当前 disabled 分支不渲染 children，故无实际可聚焦残留）→ nit 级，未单列。 |
| `assertive` 语义落地 | ❌ 未落地（F-2，minor） | `tokens.ts:121` 声明 `assertive`，`error/conflict` 置 `true`（:151,:158），`tokens.test.ts:85-88` 还断言了它；但 `grep -rn "assertive" src/src` 显示**除 tokens 与测试外无任何消费者**，全仓库无 `aria-live="assertive"`。契约被声明、被测试，却从未影响渲染。 |
| `aria-label` 落点有效性 | ⚠️ 一处失效（F-4，minor） | `DesignSystemPage.tsx:243` `<Space … aria-label="Status without colour">`：antd `Space` 渲染的是无 role 的 `<div>` 并把 `...restProps` 直接铺上去（`antd/es/space/index.js:117-126` 已验证），无 role 的 div 上的 `aria-label` 被 AT 丢弃。 |
| 键盘焦点 / Tab 可达性 | 未验证（本 Gate 不做动态验证） | 静态层面所有交互元素均为真实 antd `Button`/`Input`/`Menu`，无自绘可点击 div；实际 Tab 序列属 G-CLIENT（`CLIENT-TASK-I1.1-014-03`）职责，我**不**以此替代。 |

## 6. 五态真实性与「非原型/非 mock」

- `state-panel.tsx` 五态全部由真实 antd 组件渲染：loading→`Skeleton`(:55)；empty→`Empty`(:66)；error→`Alert type="error" showIcon`(:80-96)；conflict→`Alert type="warning" showIcon`(:110-126)；disabled→`Space`+`StatusTag`+`Button disabled`(:138-148)。无自绘占位、无 `<img>`/内联 HTML。
- **fail closed 成立**：`error` 无 payload 时构造 `PANEL_STATE_INCOMPLETE` / `retryable:false`（:72-77）后仍渲染 error 分支，绝不落回 ready；`conflict` 同理（:103-107）。`ready` 是独立分支，不会被 error 复用。
- **disabled 真实不可交互**：容器 `aria-disabled="true"`（:138）+ `Button disabled`（:144），无 onClick 透传。
- `DesignSystemPage.tsx` 是真实 React 组件页（`useState` 驱动 5 个 state 切换，:79-83），非静态 HTML：`grep -rn "dangerouslySetInnerHTML\|document.write\|innerHTML" src/src` → **0 处**。
- 测试无 mock 组件：`grep -rniE "mock|stub|fake|dummy|jest\.fn" src/src/features/design-system src/src/shared/ui` → 0 处（仅命中注释里的「never be mocked」）。两个测试文件都 `import { renderToStaticMarkup } from "react-dom/server"`（`components.test.tsx:5`、`design-system.test.tsx:4`）并直接渲染 `../../shared/ui/index.js` 的真实导出。

## 7. PCR-005 执行一致性

| 项 | 命令 | 结果 |
|---|---|---|
| `test` 串联 `test:components` | `git diff origin/main -- src/package.json` | ✅ `"test": "tsc -p tsconfig.json && node --test \"dist/*.test.js\" && pnpm run test:components"`，并新增 `"test:components": "tsc -p tsconfig.ui.json && node --import ./scripts/alias-register.mjs --test --test-reporter=spec \"dist-ui/**/*.test.js\""` |
| `ci.yml` 与 main 逐字一致 | `git diff origin/main -- .github/workflows/ci.yml` | ✅ 空输出 |
| `ci-plan.json` 与 main 逐字一致 | `git diff origin/main -- docs/iterations/i1.1/TASK-I1.1-001/ci-plan.json` | ✅ 空输出 |
| 产物不交叠 | `src/tsconfig.json` 新增 `exclude` 三个 UI 目录；`tsconfig.ui.json` 落 `dist-ui` | ✅ 无重复执行（与 PCR-005 §2.4 一致） |
| `@maestro/ui` 解析链自洽 | `tsconfig.web.json` / `tsconfig.ui.json` 的 `paths` 与 `vite.config.ts` 的 `resolve.alias` 三处同源；`scripts/alias-hooks.mjs` 指向 `../dist-ui/shared/ui/index.js`（相对 `src/scripts/`，即 `src/dist-ui/…`，与 `tsconfig.ui.json` 的 `outDir`+`rootDir=src` 推导一致） | ✅ 静态自洽（运行时未执行验证） |

## 8. 校验和交叉核对（不改动清单）

```bash
git show HEAD:docs/28_UI组件库与Maestro设计系统.md | sha256sum
# c1940dae8ee35dc846962c67e695415c6525df6d0de08beb644ca82fa7d66fc2 == SHA256SUMS.txt 新值
```

| 文件 | SHA256SUMS 记录值 | LF 内容实算 | 一致 |
|---|---|---|---|
| `17_ADR架构决策与待决事项.md` | `a5d861ce…4057fe` | `a5d861ce…4057fe` | ✅ |
| `24_前端技术架构与实现规范.md` | `6117ea5c…95927d6` | `6117ea5c…95927d6` | ✅ |
| `28_UI组件库与Maestro设计系统.md` | `c1940dae…d66fc2` | `c1940dae…d66fc2` | ✅ |
| `tasks/cards/TASK-I1.1-014.md` vs `tasks.yaml:task_spec_sha256` | `760dd6c8…d16cb5` | `760dd6c8…d16cb5` | ✅ |

（对照组：`16_…md` 记录值与 LF 实算一致，证明清单口径为 LF 归一化哈希，工作树 CRLF 直接 `sha256sum` 会不一致——不构成缺陷。）

---

## findings

### F-1 — 表单错误缺少 `aria-invalid` / `aria-describedby` 关联（major）

- `id`: F-1
- `severity`: **major**
- `file:line`: `src/src/features/design-system/DesignSystemPage.tsx:249-253`
- `what`: 展示页「Form error association」卡片里，`<Input status="error">` 既无 `aria-invalid="true"` 也无 `id`；紧邻的错误文本只有 `role="alert"`，没有 `id`，也没有任何 `aria-describedby` 把二者关联。`design-system.test.tsx:53` 只断言 `role="alert"`，`components.test.tsx` 的 `form-error` 断言只覆盖 class 与 `<label>`——关联缺失不会被任何测试发现。
- `why_it_matters`: AC-03 要求「键盘焦点和无障碍检查通过」，且卡片自称演示的就是「错误关联」。屏幕阅读器用户聚焦该输入时听不到错误原因（只能碰巧被 `role="alert"` 播报一次），这正是 docs/24 §2.4 明令检查的项。这是当前产品代码里**唯一**的表单错误实现，一旦被后续 feature 复制即扩散。相比之下 `Form.Item` 路径（antd `form/FormItem/index.js:252,255` 自动写 `aria-invalid`/`aria-describedby`）是正确的，说明差别出在手写这一处。
- `suggested_fix`: 改为
  ```tsx
  <Input id="session-name" aria-invalid="true" aria-describedby="session-name-error" status="error" … />
  <Typography.Text id="session-name-error" type="danger" role="alert" data-form-error="session-name">…</Typography.Text>
  ```
  并在 `design-system.test.tsx` 增加 `assert.match(html, /aria-invalid="true"/)` 与 `assert.match(html, /aria-describedby="session-name-error"/)`，在 `components.test.tsx` 的 `SPECIAL_ASSERTIONS["form-error"]` 增加对 `aria-describedby` 的断言。

### F-2 — `assertive` 契约被声明、被断言，却无人消费（minor）

- `id`: F-2
- `severity`: **minor**
- `file:line`: `src/src/shared/theme/tokens.ts:121`（`readonly assertive: boolean`）、`:151`、`:158`（error/conflict 置 `true`）；消费者缺失于 `src/src/shared/ui/maestro/status-tag.tsx:44-53`
- `what`: `StateToneMeta.assertive` 声明「该状态必须以紧急级别播报」，`tokens.test.ts:85-88` 还专门断言 error/conflict 为 `true`，但 `grep -rn "assertive" src/src` 表明除 tokens 与测试外零消费者，全仓库无 `aria-live="assertive"`。
- `why_it_matters`: 测试给出的是「契约已被保证」的假象，实际渲染完全不读该字段。单独使用 `<StatusTag tone="error" />`（如表格单元格）时，错误既非 live region 也不会被紧急播报，与元数据承诺相反。
- `suggested_fix`: 二选一——(a) 让 `StatusTag` 消费它：`<span aria-live={meta.assertive ? "assertive" : "polite"}>` 包一层；或 (b) 删除 `assertive` 字段与 `tokens.test.ts:85-88` 的断言，改由 `StatePanel` 的 `role="alert"` 承担紧急播报，并在 `tokens.ts` 注释写明「紧急播报由容器负责」。

### F-3 — eslint 把新增 `scripts/**` 整目录排除，无说明（minor）

- `id`: F-3
- `severity`: **minor**
- `file:line`: `src/eslint.config.mjs:6`
- `what`: `ignores` 新增 `"scripts/**"`，使本任务新增的 `src/scripts/alias-hooks.mjs`、`src/scripts/alias-register.mjs` 完全脱离 lint；diff 中无任何注释说明原因。`dist-ui/**` 的加入是合理的（构建产物），`scripts/**` 不是。
- `why_it_matters`: 这两支脚本是 `test:components` 能否运行的关键路径（模块解析 hook），恰恰是最该被 lint 的代码。以「扩大 ignore」代替「修 lint 报错」，与本任务「不得放宽 lint 规则」的要求擦边；后续任何人往 `scripts/` 加代码都将静默失去 lint 保护。
- `suggested_fix`: 移除 `"scripts/**"`，为 `**/*.mjs` 增加一段 `languageOptions`（`sourceType: "module"`、`ecmaVersion: 2022`）使其可被 lint；若确有无法消除的告警，应在配置内就地注释说明并只关掉那一条规则，而不是整目录 ignore。

### F-4 — `aria-label` 挂在无 role 的 `Space` 容器上，被 AT 丢弃（minor）

- `id`: F-4
- `severity`: **minor**
- `file:line`: `src/src/features/design-system/DesignSystemPage.tsx:243`
- `what`: `<Space size={…} wrap aria-label="Status without colour">`。已核实 antd 6.7.2 的 `Space` 渲染 `<div className={rootClassNames} …{...restProps}>`（`src/node_modules/antd/es/space/index.js:117-126`），即 `aria-label` 落在无 role 的 `<div>` 上。
- `why_it_matters`: 无 role 的通用 div 上的 `aria-label` 按 ARIA 规范被忽略，屏幕阅读器用户得不到「这组标签表达的是非颜色状态」这一分组语义；该页正是 AC-03 的人工检查对象，容易被误判为「已有标签」。
- `suggested_fix`: 改成 `<Space role="group" aria-label="Status without colour" …>`，或把该组包进 `<section aria-label="Status without colour">`（`section` 带可访问名称时具备 `region` 角色）。同类写法（`Table aria-label`）建议一并核对落点。

### F-5 — `shared/theme/light.ts` 的类型导入超出任务书给的两文件白名单（nit）

- `id`: F-5
- `severity`: **nit**
- `file:line`: `src/src/shared/theme/light.ts:9`
- `what`: `import type { ThemeConfig } from "antd"` 位于 `shared/theme/`，不在任务书指定的 `surface.ts` / `provider.tsx` 白名单内；但 `surface.test.ts:20` 的 `ANTD_TYPE_ONLY_ALLOWLIST` 显式放行它，`docs/24 §2.4` 的措辞也是「不得出现运行时导入」。
- `why_it_matters`: 运行期零影响（类型被擦除），纪律事实上成立；风险只在于「白名单有两个版本」——任务书 2 个文件、测试 3 个文件，后续审查者会反复纠结。
- `suggested_fix`: 在 `docs/24 §2.4` 或 `TASK-EXECUTION-PLAN.yaml` 的 G-CR 说明里把「类型专用导入允许 `shared/theme/light.ts` 一处」写死，使三处口径统一；无需改代码。

### F-6 — 导入纪律守护正则只覆盖双引号 `from "…"`（nit）

- `id`: F-6
- `severity`: **nit**
- `file:line`: `src/src/shared/ui/antd/surface.test.ts:57`
- `what`: `const SPECIFIER = /from[ \t]+"((?:antd|@ant-design\/icons)[^"]*)"/;` 只识别双引号 `from "…"`，不识别单引号、`import "antd"`（裸副作用）、`require("antd")`、`await import("antd")`。
- `why_it_matters`: 当前代码库无任何此类变体（我已用独立 grep 全量核对），所以 AC-01 仍然成立；但守护本身留了绕过口子，未来一次 `prettier` 之外的手写单引号即可静默通过。
- `suggested_fix`: 把 `SPECIFIER` 放宽为同时接受单引号与双引号；并把裸副作用 import、`require(...)`、动态 `import(...)` 三种形态单独扫描（已在后续实现中落地：`LIBRARY` + `BARE_FORMS` + 新增断言 `TC-051 AC-01 boundary: no import shape other than from reaches the library`）。

### F-7 — `empty` 态文案重复且含硬编码假计数（nit）

- `id`: F-7
- `severity`: **nit**
- `file:line`: `src/src/shared/ui/maestro/state-panel.tsx:66-67`
- `what`: `<Empty description={emptyLabel ?? "No data"} />` 之后又渲染 `<span>{emptyLabel ?? "No data"} · count 0</span>`，同一句话出现两次；`count 0` 是写死的字面量，并非来自数据。
- `why_it_matters`: 屏幕阅读器会把「No data」连读两遍；硬编码的 `count 0` 在列表非空但被过滤为空时会给出错误信息。
- `suggested_fix`: 删掉 `:67` 的 `<span>`；若确实需要计数，改为可选 prop（如 `emptyCount?: number`）并在无值时省略。

### F-8 — `surface.ts` 同时导出 provider 作用域与静态 `message`/`notification` 单例（nit）

- `id`: F-8
- `severity`: **nit**
- `file:line`: `src/src/shared/ui/antd/surface.ts:46`
- `what`: `export { App as AntdApp, message, notification } from "antd";` 把 antd 的静态 `message`/`notification` 与 `MaestroProvider`（内部已用 `<AntdApp>` 提供主题作用域实例）并列导出，注释却写「used through the provider-scoped instances」。
- `why_it_matters`: 静态 `message` 不继承 `ConfigProvider` 主题与 locale，是 antd 官方明确劝阻的用法；把它放进 `@maestro/ui` 的公共导出面，等于给 feature 提供了一条绕过主题的捷径，与本任务「页面风格统一」的目标相悖。
- `suggested_fix`: 从 `surface.ts` 移除静态 `message`/`notification` 导出，改由 `MaestroProvider` 暴露 `useApp()`（antd `App.useApp()`）给业务侧；若短期必须保留，在导出旁注明「禁止直接调用，须经 `App.useApp()`」。

---

## decision

**FAIL**

理由：

1. **范围、导入纪律、无绕过、废弃属性、PCR-005 一致性、校验和**六项**全部通过**，且均经我本人独立命令核实（42 个文件 0 越界、`.github/workflows` 与 `ci-plan.json` 与 main 逐字一致、v6 废弃属性零残留、`eslint-disable`/`@ts-ignore`/`continue-on-error` 零出现、四组 sha256 全部对得上）。
2. 五态真实性、fail-closed、disabled 真实不可交互、无原型 HTML/无 mock 组件均成立，`renderToStaticMarkup` 真实渲染路径可信。
3. 但 **F-1（major）是产品代码里真实存在的无障碍缺陷**：唯一一处表单错误实现缺少 `aria-invalid`/`aria-describedby`，且没有任何测试守护，直接落在 AC-03「无障碍检查通过」的判定面上。按 G-CR 的 required 证据要求，`a11y_implementation_review` 该项为不成立，故不能给 PASS。
4. 无 blocker 级问题。F-1 修复量极小（2 个属性 + 2 条断言），F-2/F-3/F-4 建议同批处理；F-1..F-4 修完后重跑本 Gate 即可，无需回退任何架构决策。

**未验证事项（明确标注，不作为结论依据）**：`pnpm test` / `lint` / `typecheck` / `build` 的实际退出码与测试通过数（QA 职责，且工作树存在并发 `tauri build`）；真实客户端键盘 Tab 序列与 UIA 属性读取（G-CLIENT 职责）；`dist-ui` 实际产物结构与 `alias-hooks.mjs` 的运行时解析（仅做了静态路径推导自洽性核对）。

**附注（非 finding）**：`docs/iterations/i1.1/TASK-I1.1-014/evidence/result.json` 与本次 `evidence/reviews/` 均为未跟踪文件，不在被审 head `1c2b7c7` 的树内；提 PR 前需由对应角色显式 `git add`，否则证据不会随 PR 落地。
