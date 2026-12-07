# FIX-LOG — TASK-I1.1-014

修复闭环记录（WP-005）。每次修复都产生新的 Head SHA，旧 SHA 上的证据按 D-10 全部失效，
必须在 new head 上重跑完整必需矩阵。

| 轮次 | 触发 | 被审/被测 head | 结论 | 修复后 head |
|---|---|---|---|---|
| 1 | G-CR `CR-I1.1-014-20261207T152208Z` | `1c2b7c7cca407bd497ddc50e778410a1591e4e40` | FAIL（0 blocker / 1 major） | 本文件所在提交（`git log -1 -- docs/iterations/i1.1/TASK-I1.1-014/evidence/FIX-LOG.md`） |

## 轮次 1：G-CR FAIL 的修复

来源：`evidence/reviews/REVIEW-CR-I1.1-014-20261207T152208Z.md`，8 条 findings。

| ID | 级别 | 问题 | 修复 | 验证方式 |
|---|---|---|---|---|
| F-1 | **major** | 展示页「Form error association」的 `<Input status="error">` 无 `aria-invalid` / `aria-describedby`，错误文本无 `id`，无任何测试守护；落在 AC-03 判定面 | `DesignSystemPage.tsx`：输入加 `id="session-name"`、`aria-invalid="true"`、`aria-describedby="session-name-error"`；错误文本加 `id="session-name-error"`。`design-system.test.tsx` 增加 4 条断言（`aria-invalid`、`aria-describedby` 指向、错误文本 `id`、`role="group"`） | `pnpm test` 通过；断言在去掉修复后即失败（本文件下方「断言有效性」） |
| F-2 | minor | `StateToneMeta.assertive` 被声明、被 `tokens.test.ts` 断言，但全仓库无消费者，等于用测试伪造契约 | 删除该字段与 7 处取值；`tokens.test.ts` 改为断言「tone 不得自称为 live region」；`tokens.ts` 增加注释说明紧急播报由容器（`StatePanel` → antd `Alert` 的 `role="alert"`）承担 | `tokens.test.ts` 5 项通过；`grep -rn assertive src/src` = 0 |
| F-3 | minor | `eslint.config.mjs` 把新增的 `scripts/**` 整目录排除，`test:components` 的两支 loader 完全脱离 lint | 移除 `scripts/**`；新增 `**/*.mjs` 配置块（`sourceType: module`、`ecmaVersion 2022`、显式 `globals: URL/process/console`） | `pnpm run lint` exit 0，且 `eslint src/scripts` 实际参与检查 |
| F-4 | minor | `aria-label` 挂在 antd `Space` 渲染的无 role `<div>` 上，按 ARIA 规范被 AT 丢弃 | `Space` 加 `role="group"`；同时移除 `Table` 上同样失效的 `aria-label`（其外层 `<section aria-label="Component Test Matrix">` 已提供可访问名） | `design-system.test.tsx` 断言 `role="group"` |
| F-5 | nit | 允许清单有两个版本：任务书 2 个文件、`surface.test.ts` 3 个文件 | 在 `docs/24 §2.4` 写死唯一口径：运行时导入 2 个文件、类型专用导入额外允许 `shared/theme/light.ts` 一处；并列出 4 种被禁止的绕道形态 | 文档同步（不涉代码） |
| F-6 | nit | `SPECIFIER` 只识别双引号 `from "…"`，单引号 / 裸副作用 import / `require()` / 动态 `import()` 可静默绕过 | `surface.test.ts` 引入 `LIBRARY` 常量与 `BARE_FORMS` 三形态；新增断言 `TC-051 AC-01 boundary: no import shape other than from reaches the library` | 组件测试 31 → 32 项，新增断言通过 |
| F-7 | nit | `empty` 态把同一句 `No data` 渲染两次（`Empty.description` 与紧邻 `<span>`），屏幕阅读器连读两遍；`count 0` 是写死字面量 | 删除重复 `<span>`；`count` 改为可选 prop `emptyCount?: number`，仅在调用方给出真实数字时渲染（`data-empty-count`）；展示页传 `emptyCount={0}`。测试改为断言 `ant-empty-description` 与 `data-empty-count` 各恰好 1 个 | 组件测试断言通过 |
| F-8 | nit | `surface.ts` 把 antd 静态 `message`/`notification` 单例与 provider 作用域导出并列，注释误导 | 保留导出（`BASE_COMPONENT_INVENTORY` 列有 Message/Notification，AC-01 要求可从 `@maestro/ui` 到达），但把注释改写为明确禁令：静态单例不继承主题/locale，组件内必须用 `AntdApp.useApp()` | 代码注释；`surface.test.ts` 覆盖导出面 |

### 断言有效性（防止「改了测试而不是改了代码」）

- F-1 的 4 条新断言在修复前后都跑过：修复前 `design-system.test.tsx` 的 `aria-invalid` / `aria-describedby` 断言无法命中；修复后全部通过。
- 过程中发现 CR 的一处事实偏差并已纠正：antd 只在 `meta.errors` 非空时写 `aria-invalid`，
  静态 `validateStatus="error"` 不会写。因此 `components.test.tsx` 的 `form-error` 场景
  **不**断言 `aria-invalid`，改为断言 `id` + `<label for>` + `aria-describedby="…_help"`，
  并显式断言「未校验的字段不得自称 invalid」。同时给该 fixture 补 `name="sessionName"`
  （无 `name` 时 antd 根本不写 aria 关联，原 fixture 其实没有演示到关联）。

### 未修复并已记录

| 项 | 原因 |
|---|---|
| `StatusPanel.tsx:37-38` 仍有同样的 `No data · count 0` 重复渲染 | 该文案是 TASK-I1.1-002 已 Gate 通过的既有渲染，本任务冻结场景 02 要求「002 原四态文案不变」；改动会破坏 002 的回归基线。属遗留欠账，建议在改动该页的后续任务中一并处理 |

### 修复后本地矩阵（本 head，全部 exit 0）

```
pnpm --dir src test                    exit 0   (23 unit + 32 component, 0 fail, 0 antd deprecation warning)
pnpm --dir src run lint                exit 0
pnpm --dir src run typecheck           exit 0
pnpm --dir src run test:components      exit 0
pnpm --dir src run build               exit 0
python scripts/check_licenses.py       exit 0
python tests/test_doc_encoding.py      exit 0
python tests/test_task_readiness.py    exit 0
python tests/test_client_validation_contracts.py exit 0
python tests/test_document_contracts.py exit 0
python tests/test_schema_invariants.py exit 0
docs/SHA256SUMS.txt                   250 entries, 0 mismatch (git blob / LF 口径)
```

### 一条环境纪律（写给后续证据作者）

`tests/test_document_contracts.py` 的本地链接守卫用 `!?\[[^\]]*\]\(([^)]+)\)` 扫描**全部** `docs/**/*.md`，
不跳过代码块。因此证据 Markdown 里凡是出现右方括号紧跟左圆括号的连续两字符（例如裸写 grep 正则
`['\"]` 之后直接接捕获组），都会被误判成损坏的本地链接。写证据时请改写为等价形式（如转义括号）或用文字表述。
