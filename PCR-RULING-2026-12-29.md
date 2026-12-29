# 主 agent PCR 裁决记录（2026-12-29）

> 裁决依据：线上 `01 产品总纲` rev5（§3.3/§3.5/§4/§5/§14/ADR-0016）、`02 迭代规划与映射` rev6（§3/§11/§12 轻量切片制）、`00 现状盘点` rev3、`03 领域模型与架构` rev3（§5/§7 增方法流程）、飞书对齐稿 rev23（§5/§7–§9）、`.rules/engineering.md` §5；裁决时仓库 HEAD `fe57c26b`。
> 裁决原则：按最新需求与设计选择**最小侵入、零契约升版、零新迁移、不弱化活守卫与 CI 锚定、真机可复现**的最优方案；主 agent 不自行改基线，所有实际改动交独立 Implementer 并以新 HEAD SHA 复跑受影响验证。
> **项目负责人裁定（2026-12-29 21:30）**：批准开始实际代码改动、提交并及时推送远程；同意 I0 出口口径变更（Windows per-user 与原型 104 条断言验收责任移交 `I8-T04`/`DP-08`，同步回填线上 `00` / `02` §11.3）；下表全部 PCR 裁决生效，作为 `[PCR 门禁]` 唯一本地台账。

## 1. DP-01（统一工作空间与导航替换）

| PCR | 方案建议 | 裁决 | 理由与约束 |
|---|---|---|---|
| PCR-01 | 契约 1.12.0/156/62/262 → 1.13.0/158/63/267（+2 只读命令、+1 事件、+5 `$defs`） | **驳回升版，采用零增量回退** | `commands.yaml` 已声明 `project.create/get/list/update`（4 条）与 `notification.*`（6 条），只是未注册实现；全局搜索由已注册命令组合查询命中真实项目/工作项/员工即可满足 `I1-R06`。维持四载体 `1.12.0` 与守卫冻结计数不变，避免与 DP-02 契约演进耦合。若 `I1-T06` 真机证明组合查询不可达，再提 PCR-01B 按 `03` §7 流程升版 |
| PCR-02 | 改写 TC-001 14 导航冻结测试与真机 AX 标题 | **批准** | 对齐已拍板结论 #5（新原型 8 页完全替代 14 导航组，线上 `00` §1）；属按产品决策同步测试，非弱化守卫。硬约束：保留 `/diagnostics` 子路由与 `CLIENT-SMOKE-01` 冻结场景，保证 `I0-T01` 真机证据在新 HEAD 可复跑 |
| PCR-03 | V7 History 在原型 6 tab 中的承载方式（误挂 `I1-T06`） | **批准，归属 `I1-T05`** | 总纲 `01` §5.3 明确七视图含 History；由 `I1-T05` 七视图容器承载第七视图（在原型 Work 6 tab 外补 History 入口/抽屉），数据来自既有 `events`/`event.replay` 与领域查询，不新增命令或表 |
| PCR-04 | Tauri v2 `tray-icon` feature 与托盘/退出配置 | **批准最小增量** | ADR-0016 明确关窗隐藏托盘、显式 Quit 受控停止，且 `03` §8 标未实现→I1 兑现；复用已实现 `system.shutdown`（graceful + 幂等键），不弱化退出安全策略 |

## 2. DP-02（组织架构与 AI 员工体系）

| PCR | 方案建议 | 裁决 | 理由与约束 |
|---|---|---|---|
| PCR-1 | 冻结计数 `156/62/262` 与四载体 `1.12.0` 升版 | **驳回升版，维持不变** | `cli.healthCheck` 已在 `commands.yaml:113-117` 与 `ipc.schema.json:629-640` 声明，缺的是 7 处实现链，无需新增契约方法。与 DP-01 共同锁定 `1.12.0/156/62/262` |
| PCR-2 | `COMMANDS/ALIASES 82→83` 与 ACL/构建锚定 | **批准** | 属激活已声明命令（注册计数演进，非契约计数变更）；同一提交补齐 `src-tauri/desktop/` 的 permissions/capabilities/build.rs 与 daemon 分发，并按 `00` 三态口径回填注册读数 |
| PCR-3 | `0009` additive 迁移、schema `1.8.0→1.9.0` | **暂缓，不批准 0009** | `cli_installations` 已有四列 + `fingerprint`/`capability_snapshot_json`/`last_checked_at` 等载体，六态由 `I0-T03` 映射表（P0–P6 + 六条冲突消解）派生、`cli.healthCheck` 实测刷新即可；避免改动迁移链与 schema 版本。若真机发现必须持久化新证据列，另开 PCR |
| PCR-4 | `check_toolchain.py:74` KeyError `'workspace_members'` | **批准独立修复** | 属工具链清单字段漂移（2026-12-28 迁移清单时丢失键），非产品基线变更。最优方案：在 `ops/ledger/toolchain-versions.json` 补回 `workspace_members`（值取 `src-tauri/Cargo.toml` 实测 7 crate），**不改脚本、不改 pin**，由独立 Implementer 执行并以新 HEAD SHA 复跑全量守卫 |
| PCR-5 | 员工六要素字段映射与组织图是否新增命令 | **不新增命令、不新增列/迁移** | `employee_profiles` 现有列可承载总纲 `01` §3.3 六要素语义映射（display_name=姓名、description=介绍/职责/工作说明、skill_tags_json=专业领域/工具能力、`employee_role_qualifications`=全局资格、enabled=启用、concurrency_limit=并发策略）；组织图由已声明查询组合渲染。若 `I2-T02` 真机证明字段不足，另开 PCR + 新迁移 |
| PCR-6 | S3–S5 真实实测证据是否纳入 `I2-T05` 范围 | **分层裁决** | `I2-T05` 范围包含六态派生、`cli.healthCheck` 落地与本机真实客户端真机验证；以本机可探测客户端为样本逐态标注五态，S3–S5 无真实能力证据时保持 `NOT_TESTED`，不得伪造 PASS；完整 OS×Host×版本矩阵归 `I8`/`DP-08`（总纲附录 A），不阻塞 I2 出口 |
| 场景与 harness | 新增 5 个冻结场景与 `ALLOWED_ACTIONS` 扩展 | **批准新增，不改既有证据** | 在 `tests/scenarios/` 新增 DP-02 场景文件，`CLIENT-SMOKE-01.json` 冻结不动；键盘注入按 `keyctl.swift` 与 axctl 口径，仅在确有必要时扩展 `ALLOWED_ACTIONS`，不得放宽到 mock/IPC/API 替代 |

## 3. I0 出口阻塞项裁决（出口口径变更已获项目负责人同意）

| 项 | 裁决 | 依据与后续 |
|---|---|---|
| `I0-T02` ACP 缺口补测 | **闭环完成（缺口清单，零 Client PASS）** | 卡片验收为「只补缺口并逐项标五态」，已由 `CV-I0T02-01` + `REV-I0T02-02` APPROVE 给出 UNSUPPORTED×3 + BLOCKED×1 定性；执行记录写回后标完成，缺口清单移交 `I5-T04`/`DP-05`，不新增 PASS 断言 |
| `I0-T05` Windows per-user 与原型 104 条断言 | **验收责任移交 `I8-T04`/`DP-08`，不标 PASS（已获同意）** | `02` §3 I8-R04 与 `DP-08` 已覆盖 Windows per-user 安装升级与回归材料；macOS 本机无 Windows 宿主且缺 104 断言脚本，继续标 UNSUPPORTED / BLOCKED（复跑 NOT_TESTED），不删除、不伪造。线上「00」与「02」§11.3 同步回填 |
| `I0-T05` `check_toolchain.py` FAIL | **按 DP-02 PCR-4 修复后闭环** | 补 `workspace_members` 字段后以新 HEAD SHA 复跑 `check_toolchain.py` 与全量活守卫；`I0-T05` 收敛为「node pin 对齐 + 工具链守卫修复 + 环境缺口定性清单」 |

## 4. 解锁判定、执行授权与派发计划

- `DP-01`、`DP-02` 方案已 APPROVE 冻结并按上述 PCR 裁决锁定，覆盖任务按依赖图逐卡解锁。
- 已完成：`IMP-I1T01-01` 产出四方映射冻结清单 → `REV-I1T01-01` APPROVE → 主 agent 写回执行记录、切 `I1-T01` 完成，并登记 H-1（`I1-T01`→`I1-T02`）会签、解锁 `I1-T02`。主 agent 另裁：旧 14 路由重定向兼容保留至 `I8-T04` MVP 发布验收；I1 真机场景命名 `CLIENT-I1-01`～`03` 待实现后按新 HEAD SHA 冻结。
- **执行授权（2026-12-29 21:30）**：项目负责人已批准实际代码改动、本地提交与及时推送远程；业务代码仍由独立 Implementer 实例执行，按 `feature/<TASK-ID>/<claim-id>` 分支切片推进，推送前跑受影响守卫，合并后以新 HEAD SHA 复跑受影响验证。
- **仍须逐次确认**：邀请成员、超出本台账裁决范围的新 PCR、线上「00」/「02」§11.3 之外的产品口径改写。
