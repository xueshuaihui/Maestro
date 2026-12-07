# PCR-I1.1-014-005 — AC-04 的 CI 执行路径（D2）

| 字段 | 记录 |
|---|---|
| PCR ID | `PCR-I1.1-014-005` |
| 任务 | `TASK-I1.1-014` |
| 决策级别 | **D2（计划/契约变更）** |
| 提出 | Implementer（推送 `.github/workflows/ci.yml` 被服务器拒绝，2026-12-07 23:0x GMT+8） |
| 审批人 | 项目维护者（用户在 WorkBuddy 会话中选择「并入 `pnpm test`」，2026-12-08） |
| 审批结论 | **批准**：AC-04 的 CI 侧证据改由既有 `unit test` 步骤承载，不新增工作流步骤 |
| 状态 | `APPROVED` / `APPLIED` |

## 1. 变更内容

| 项 | 变更前 | 变更后（已批准） |
|---|---|---|
| AC-04 在 CI 中的执行形态 | `ci.yml` 的 `node` job **新增独立 `component test` 步骤**（PCR-004 §1 批准内容） | **不新增步骤**：把 `test:components` 串入 `src/package.json` 的 `test` 脚本，`ci.yml` 既有的 `unit test` 步骤（`pnpm test`）即真实执行组件测试 |
| `ci.yml` | 需 +5 行 | **与 `origin/main` 逐字一致，零改动** |
| `docs/iterations/i1.1/TASK-I1.1-001/ci-plan.json` | 需同步 +1 步 | **零改动**（`scripts/ci_plan_sync.py` 的 17 步镜像与 `REQUIRED_STEPS` 锚定集完全不变） |
| 冻结场景 `CLIENT-TASK-I1.1-014-04` | 前置条件/预期要求「CI 存在**独立**组件测试步骤」 | 改为「CI 的 `front-end workspace` job 经既有 `unit test` 步骤执行组件测试且 success；失败按**测试名**归因，不按步骤名归因」 |

## 2. 事实依据（实测，非推测）

1. **推送被服务器拒绝**（`git push -u origin HEAD`，head `a3e2052`）：

   ```
   ! [remote rejected] HEAD -> feature/TASK-I1.1-014/claim-i1.1-014-aafeae78
     (refusing to allow an OAuth App to create or update workflow
      `.github/workflows/ci.yml` without `workflow` scope)
   ```

   `gh auth status` 显示 token scopes 为
   `admin:gpg_key, admin:org, admin:org_hook, admin:public_key, admin:repo_hook, delete_repo, gist, notifications, repo, user`
   —— 无 `workflow`。本机 `~/.ssh` 只有 `known_hosts`，`ssh -T git@github.com` 返回
   `Permission denied (publickey)`，无 SSH 旁路。`gh auth refresh -s workflow` 需要浏览器交互，非可自动化路径。

2. **即使能推送，改 workflow 也会连带一处必改项**：`scripts/ci_plan_sync.py` 强制
   `.github/workflows/ci.yml` ↔ `docs/iterations/i1.1/TASK-I1.1-001/ci-plan.json` 逐步镜像。
   在分支上带改动直接运行该守卫，实测 FAIL 并给出 11 行错位：

   ```
   ci_plan_sync: FAIL
     - ci-plan.json does not mirror ci.yml
     -   step 7: workflow={'category':'node','command':'pnpm run test:components',...}
                plan={'category':'node','command':'python3 scripts/check_licenses.py',...}
     … (step 8..17 全部顺延一位)
   ```

   即：新增 CI 步骤的代价不只是 token scope，还要改动 TASK-I1.1-001 已冻结的 `ci-plan.json` 与真实客户端复现脚本口径。

3. **并入既有步骤在技术上等价可达**：`ci.yml` 的 `node` job（job name `front-end workspace`）已执行
   `pnpm test`（step `unit test`）。把 `test:components` 串入 `test` 脚本后，CI 真实运行组件测试，
   失败时 `node --test --test-reporter=spec` 逐条打印测试名，**归因粒度从步骤级降为测试名级**，
   仍可定位到具体组件/状态。

4. **`pnpm test` 与 `test:components` 无重复执行**：`tsc -p tsconfig.json` 的 `exclude` 已排除三个 UI 目录
   （`src/shared/ui`、`src/shared/theme`、`src/features/design-system`），产物落 `dist/`；
   组件测试用独立的 `tsconfig.ui.json` 落 `dist-ui/`，两者产物不交叠。

## 3. 备选方案与被否理由

| 方案 | 结论 | 理由 |
|---|---|---|
| A. 新增独立 `component test` 步骤（原 PCR-004 口径） | 否 | token 无 `workflow` scope，服务器侧硬拒绝；且需同步 TASK-I1.1-001 已冻结的 `ci-plan.json` |
| B. 组件测试并入既有 `pnpm test`（采纳） | 是 | 零工作流改动、零冻结件改动；CI 真实执行且按测试名可归因；卡片 `Test Commands` 三条命令不变即覆盖 AC-04 |
| C. 保留设计但把 AC-04 记为 BLOCKED，任务不完成 | 否 | 会让一张 P0 卡无法闭环，而阻塞原因是 token 权限而非产品缺陷；同类问题在 002 已有「不阻塞 AC」的先例 |
| D. 由维护者补 `workflow` scope 后再推 | 否（改为后续项） | 需人工浏览器交互，不应成为本任务的 Gate 前置；独立步骤仍作为**后续可选加固**保留，见 §5 |

## 4. 影响与残余风险

- **影响**：`src/package.json` 的 `test` 脚本变为 `tsc -p tsconfig.json && node --test "dist/*.test.js" && pnpm run test:components`。
  `pnpm --dir src run test:components` 保持独立可用（卡片外但计划 WP-001/WP-002 的 `test_commands` 仍引用它）。
  冻结场景 04 的前置条件、预期结果与失败路径按 §1 修订。`ci.yml` 与 `ci-plan.json` 保持与 main 逐字一致。
- **残余风险 R-1**：失败归因从步骤级降为测试名级；步骤全绿/全红的时间线无法单独看到组件测试段。
- **残余风险 R-2**：`pnpm test` 时长增加（多一次 `tsc -p tsconfig.ui.json` + 一组 SSR 渲染），CI 单 job 时长上升，但仍在免费额度内。
- **可逆性**：删除 `test` 脚本尾部 `&& pnpm run test:components` 即回退；不触及产品代码。

## 5. 待维护者补入的工作流片段（后续加固，不作为 AC-04 证据）

补到 `workflow` scope 后，可在 `ci.yml` 的 `node` job 中 `unit test` 与 `license whitelist` 之间插入以下 5 行，
**并同步 `docs/iterations/i1.1/TASK-I1.1-001/ci-plan.json` 增加一条 `{"category":"node","command":"pnpm run test:components","working_directory":"src"}`**，
否则 `ci_plan_sync` 守卫会红：

```yaml
      # TASK-I1.1-014 AC-04 hardening: run the design-system component tests in
      # their own step so a failure is attributable at step level.
      - name: component test
        working-directory: src
        run: pnpm run test:components
```

该片段不影响 AC-04 的成立——组件测试已由既有 `pnpm test` 步骤执行。

## 6. 与 PCR-004 的关系

- PCR-004 §1 表格中「AC-04「CI 运行组件测试」覆盖面」一行写明「CI `node` job 新增组件测试步骤」。
  **本 PCR 只取代该句关于“新增步骤”的部分**；PCR-004 关于「CI 层用 DOM 结构快照、像素级由真实客户端 Gate 承担」的双层基线结论继续有效，不被修改。
- 两份 PCR 并存，PCR-004 保留为历史记录（`APPROVED`/`APPLIED`），不做追溯改写。
