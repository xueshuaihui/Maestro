# TASK-I1.1-014 — Evidence Summary

| 字段 | 值 |
|---|---|
| 任务 | `TASK-I1.1-014`「Ant Design v6 集成与 Maestro Design System」 |
| 分支 | `feature/TASK-I1.1-014/claim-i1.1-014-aafeae78` |
| PR | #62 |
| 被测 / 已验证 head | `3470a85d44f3463fb745a06ea61b7d04d9bb827a` |
| 结论 | **PASS** —— 六类 required Gate 全部由独立角色在真实产物上闭合 |
| 环境 | Windows 11 10.0.26200 x86_64 · WebView2 158.0.4370.61 · node 22.23.4 · pnpm 12.26.0 · antd 6.7.2 |
| 机位 | `dev-machine-b` |

## 1. 交付内容

| 层 | 内容 |
|---|---|
| `src/src/shared/theme/` | Maestro Design Tokens（颜色/间距/圆角/字号/控件高度/阴影/动效）+ 浅色 `ThemeConfig`（含 Layout/Menu/Card/Table 组件级 token）+ `STATE_TONE_META`（7 个状态 tone） |
| `src/src/shared/ui/antd/` | `MaestroProvider`（ConfigProvider + zh_CN + theme + App 上下文）、基础组件白名单出口、icons 出口 |
| `src/src/shared/ui/maestro/` | `StatusTag`（图标+文字+`aria-label` 三通道）、`StatePanel`（六态容器，error/conflict fail-closed）、`AgentClientCard` |
| `@maestro/ui` | 单包模块别名：tsconfig `paths` × 2 + Vite `resolve.alias` + Node `--import` resolve hook 三处同源（PCR-003） |
| `src/src/features/design-system/` | 组件展示页：Tokens / Component Inventory / Base Controls / State Matrix / Accessibility / Component Test Matrix；诊断区子路由 `/diagnostics/design-system`，**不新增一级导航项**（仍 14 项） |
| 测试 | 23 项单元测试 + 32 项组件测试（`react-dom/server` 真实渲染，零浏览器依赖，独立产物目录 `dist-ui`） |
| 文档 | ADR-0019（antd v6 选型/升级策略 + 视觉回归双层口径）、`docs/24 §2.4`、`docs/28 §5/§6` |

## 2. 六类 Gate 结论

| Gate | 结论 | 执行角色 / 报告 | 关键实测 |
|---|---|---|---|
| `G-CR` | **PASS** | `code_reviewer` · `CR2-I1.1-014-20261207T153435Z` | 第一轮 `CR-…T152208Z` 在 `1c2b7c7` 判 FAIL（1 major + 3 minor + 4 nit），修复后复审 8/8 关闭 |
| `G-AUTO` | **PASS** | `qa_verifier` · `QA-TASK-I1.1-014-20261207T154024Z` | unit 23/23、component 32/32、lint/typecheck/build/licenses 全 exit 0、antd 废弃告警 0 |
| `G-INT` | **PASS** | 同上 | 文档契约、客户端验证契约、导航回归、状态机回归、vite build 全 exit 0；`ci_plan_sync` 17 步镜像 ci.yml |
| `G-CLIENT` | **PASS** | `client_operation_verifier` · `round-20261207T160157Z` | 4 条冻结场景逐条真实 GUI 操作全 PASS；renderer PID 27488/13300/27476，UIA 文本 183 项 |
| `G-E2E` | **PASS** | `e2e_device_tester` · `E2E-20261207T165602Z` | install / start / exit / uninstall 四环节实证；卸载后 ARP、快捷方式、exe、dll 全部消失 |
| `G-SEC` | **PASS** | `security_reviewer` + `accessibility_specialist` · `SEC-…` / `A11Y-…T165602Z` | 依赖许可全绿；v6 废弃属性命中 0；运行时外链资源 0；Tab 12 落点无陷阱；表单错误 `aria-invalid`/`aria-describedby` 成立 |

## 3. 构建身份（三层对账）

| 项 | 值 |
|---|---|
| 安装包 | `Maestro Desktop Client_0.1.0_x64_en-US.msi` · 6 250 496 B · `sha256 5a9be0d6f6d388c4e23dad8a92f03a991561a8f2cd1eed99517eeb60f0b7866f` |
| 构建产物 exe | 21 516 779 B · `sha256 dde9da7419afbafc25df06dbd5bff46aa0b57ead96f814a0887b7614e5b89976` |
| 安装后 exe | 21 516 779 B · `sha256 a209815ce7e7b26f2c214be347457b56c8f2ec12a1e98eb7fe8fa6b70c7e6e8a` |
| 内嵌 commit | 完整 head `3470a85d…` 命中偏移 `9603970`（安装后 exe 上独立复核） |
| 客户端 Build ID | `6b16d118-3470a85`；Build & Runtime 面板 UI Commit 同值 |
| ProductCode | `{3728DADD-9F90-469F-BAFB-25CEBF9656C0}` |

> 安装后 exe 与构建产物 exe 字节不同是**预期行为**：`tauri build` 会执行
> "Patching … with bundle type information: msi" 改写 exe。代码与内嵌 commit 一致。

## 4. AC-04 的处理（PCR-005）

本仓库 token 无 `workflow` scope，`.github/workflows/**` 的改动无法推送；且改 `ci.yml` 还必须同步
`docs/iterations/i1.1/TASK-I1.1-001/ci-plan.json`（`scripts/ci_plan_sync.py` 逐步镜像守卫，实测错位 11 行）。

因此经维护者批准的 PCR-005 把 AC-04 落到**既有** CI 步骤：`test:components` 串入 `pnpm test`，
由 `ci.yml` 的 `unit test` 步骤执行。实测 CI run `47854864284` 六个 job 全 pass，
`unit test` 步骤日志为 `# pass 23 / # fail 0` → `ℹ tests 32 / ℹ pass 32 / ℹ fail 0`，
即组件测试**确实在 CI 中运行**。`.github/workflows/ci.yml` 与 `ci-plan.json` 相对 main 零 diff。

## 5. 不掩盖的偏差与遗留

| 项 | 说明 |
|---|---|
| G-CLIENT 的产物 | 该角色执行时 `msiexec` 被本机沙箱拒绝（`0x80070005` / SIGTERM），改用构建产物 exe（字节与构建输出一致、内嵌 commit 命中）。随后编排层以 per-user 参数完成**真实安装**，安装后 exe 由 G-E2E 完成全链路、由 A11Y 在真实客户端上做键盘与错误关联取证。两段证据指向同一 commit、同一份代码。 |
| MSI 权限 | 该包默认 per-machine（`ALLUSERS=1`），非提权直接安装返回 **1603 / Error 1925**；追加 `ALLUSERS=2 MSIINSTALLPERUSER=1` 后成功。安装动作属环境准备，由独立角色复核效果。 |
| profile 非全新 | 沿用既有 `EBWebView` 用户 profile 目录，未删缓存；不影响 DOM/路由/无障碍判定，但不等价于全新机器首启。 |
| `cargo-lock` 假阳性 | 本机 `core.autocrlf=true` 导致 `Cargo.lock` 工作树为 CRLF，`ci_plan_sync` 按原始字节算摘要会误报 stale；LF 口径复核与记录值一致，CI 上 PASS。 |
| `check_toolchain` | 本机 rustc 1.100.1 vs manifest 钉 1.98.1，且 pnpm 对 `shutil.which` 不可见；该检查由 CI `toolchain pin` job 承担并已 pass，不属本任务 test_commands。 |
| 前端体积 | 1187.02 kB（gzip 382.40 kB），超 vite 500 kB 提示阈值，因整包引入 antd；Tauri 本地加载无网络成本，列为后续 code-splitting 优化项。 |
| `StatusPanel` empty 文案 | 仍为 `No data · count 0` 的重复渲染（`StatePanel` 已修）。该文案属 TASK-I1.1-002 已 Gate 的既有渲染，冻结场景 02 要求不变，故不改，记为遗留欠账。 |
| G-CR 遗留 2 条 nit | 新增导入形态守护测试缺「扫描文件数下界」断言；`StatePanel` 的 `emptyCount` 省略分支无专门测试。不影响 AC。 |
| macOS | 未覆盖；`platform_scope` 为 `windows_x86_64_primary`，跨平台一致性需在 macOS runner 另验。 |

## 6. 一次真实缺陷的闭环（值得留下）

`G-CR` 第一轮抓到的 major **不是风格问题**：展示页「Form error association」卡片的
`<Input status="error">` 既无 `aria-invalid` 也无 `aria-describedby`，错误文本无 `id`，
而卡片标题恰恰宣称演示的就是「错误关联」——这正是 AC-03 的判定面，且没有任何测试能发现它。

修复过程中还纠正了两处被"看起来对"掩盖的事实：

1. **antd 只从 `meta.errors` 写 `aria-invalid`**，静态 `validateStatus="error"` 不会写。
   因此组件测试**不**断言 `aria-invalid`（那会断言一个谎言），改为断言
   `id` + `<label for>` + `aria-describedby`，并显式断言「未校验的字段不得自称 invalid」。
2. **原 `form-error` fixture 没有 `name`**，而 antd 无 `name` 时根本不写任何 aria 关联——
   那个名为 form-error 的场景其实从未演示到关联。补 `name="sessionName"` 后才真正覆盖。

详见 `evidence/FIX-LOG.md` 与 `evidence/reviews/REVIEW-CR2-20261207T153435Z.md`。

## 7. 证据索引

```
evidence/
  result.json                     # 机器可读结论（本文件的对应物）
  SUMMARY.md                      # 本文件
  FIX-LOG.md                      # 修复闭环记录（G-CR 8 条 findings → 修复 → 复验）
  reviews/
    REVIEW-CR-I1.1-014-20261207T152208Z.md    # 第一轮 FAIL
    REVIEW-CR2-20261207T153435Z.md            # 第二轮 PASS
  qa/QA-20261207T154024Z.md + commands-*.log  # G-AUTO / G-INT
  verifier/round-20261207T160157Z/            # G-CLIENT：run-metadata.json、4 份场景报告、147 个文件
  e2e/E2E-20261207T165602Z.md + install*/uninstall.log
  security/SEC-20261207T165602Z.md + 4 份扫描日志
  a11y/A11Y-20261207T165602Z.md + screenshots/
```

## 8. 后续动作

1. 合并实现 PR #62（本证据提交为 evidence-only 增量，不改变被测产物）。
2. 开状态 PR：`TASK-I1.1-014` 置 `completed`，回填完成五字段，刷新 `docs/SHA256SUMS.txt`。
3. 机 B 池余下任务（004/007/008/009/012）等待机 A 的 003/005 完成。
4. 建议（非本任务）：移除 `StatusPanel` 的重复 empty 文案；给 `workflow` scope 后把独立
   `component test` 步骤补进 CI（PCR-005 §5 已备好片段与同步要求）；前端 code-splitting。
