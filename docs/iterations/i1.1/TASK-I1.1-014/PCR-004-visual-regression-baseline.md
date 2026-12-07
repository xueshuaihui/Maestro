# PCR-I1.1-014-004 — 视觉回归基线口径（D2）

| 字段 | 记录 |
|---|---|
| PCR ID | `PCR-I1.1-014-004` |
| 任务 | `TASK-I1.1-014` |
| 决策级别 | **D2（计划/契约变更）** |
| 提出 | Task Planner（DoR 检查发现 FE-002 与卡片的验证口径不一致，2026-12-07） |
| 审批人 | 项目维护者（用户在 WorkBuddy 会话中明确批准，2026-12-07 22:35 GMT+8） |
| 审批结论 | **批准**：CI 内视觉基线采用 DOM 结构快照；像素级基线由真实客户端 Gate 截图承担 |
| 状态 | `APPROVED` / `APPLIED`（本 state PR） |

## 1. 变更内容

| 项 | 变更前 | 变更后（已批准） |
|---|---|---|
| 交付物「视觉回归基线」的形态 | 未定义（FE-002 §5 只说“关键页面视觉回归”） | **双层基线**：<br>① **CI 层**：`react-dom/server` 渲染的结构基线（组件 class、状态属性、aria 角色/标签、禁用/冲突态标记）断言在 `node --test` 内执行，零新增运行时依赖<br>② **真实客户端层**：像素级基线由 `client_operation_verifier` 在真实 MSI 上的 Gate 截图承担（`uiautomation.Bitmap.FromControl`） |
| AC-04「CI 运行组件测试」覆盖面 | 未定义 | CI `node` job 新增组件测试步骤，覆盖：基础组件默认态、五态（loading/empty/error/disabled/conflict）、主题 Token 生效、`@maestro/ui` 导出面 |

## 2. 事实依据（实测）

- 实测 `react-dom/server` + antd v6 在纯 Node 22.23.4 下可用：`renderToStaticMarkup` 对 `ConfigProvider`/`Button`/`Alert`/`Empty`/`Table`/`Form`/`Input` 产出 3 498 B 真实 DOM，含 `ant-btn`、`disabled`、`ant-alert`、`ant-empty`、`ant-table`、`ant-form`、`ant-input` 等结构化标记。故 DOM 基线无需 jsdom 或浏览器即可断言。
- 像素级回归需 Playwright/浏览器：新增重量级依赖、须过 `scripts/check_licenses.py` 白名单复核、CI 时长显著增加；且与 D-10 强制“真实客户端操作验证”在覆盖上重复。
- 现有 CI `node` job 仅四步（install / typecheck / unit test / license），无组件测试步骤；AC-04 不可在当前 CI 下成立。

## 3. 备选方案与被否理由

| 方案 | 结论 | 理由 |
|---|---|---|
| A. Playwright 像素级回归进 CI | 否 | 新增浏览器依赖与 license 复核成本；CI 时长翻倍；与真实客户端 Gate 的截图基线重复；I1.1 阶段收益低于成本 |
| B. 不做任何视觉基线 | 否 | FE-002 §5 与交付物明文要求，跳过即交付物缺失 |
| C. CI 结构基线 + Gate 像素基线双层（采纳） | 是 | 零新增依赖即可在 CI 锁定结构与无障碍标记；像素层由已有强制 Gate 承担，不留空白 |

## 4. 影响与残余风险

- **影响**：`docs/28`（FE-002）§5 需按双层口径改写；ADR 记录该决策与后续升级路径（若未来引入 Playwright，属另立 D2）。
- **残余风险**：DOM 基线不能捕获纯视觉漂移（颜色、间距、字体渲染）；该缺口由真实客户端 Gate 截图人工判读覆盖，但非逐像素机器比对。已在 ADR 与 `known_limitations` 显式记录。
- **可逆性**：删除 CI 组件测试步骤与结构基线即可；不影响产品代码。
