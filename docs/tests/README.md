# Maestro 契约与数据库验证脚本

本目录提供可直接运行的 V1.3 文档基线验证脚本。它们不是产品运行时，而是研发在数据库/契约修改时应纳入 CI 的 smoke/contract harness。

## 运行环境
- Python 3.11+
- SQLite 3.35+（Python 自带 sqlite3 即可）
- `test_schema_invariants.py` 和 `test_migration_v1_1_to_v1_2.py` 仅使用 Python 标准库。

## 执行
从文档包根目录运行。文档契约检查需先安装 `tests/requirements.txt` 中的 PyYAML 与 jsonschema；数据库不变量和迁移脚本只使用 Python 标准库。

```bash
python -m pip install -r tests/requirements.txt
python tests/test_document_contracts.py
python tests/test_schema_invariants.py
python tests/test_migration_v1_1_to_v1_2.py
python tests/test_migration_v1_2_to_v1_3.py
```

文档契约脚本校验 YAML/JSON Schema 引用、IPC 命令幂等性、任务与任务卡一一对应、依赖无环、需求追踪、P00–P23 页面映射、Markdown 本地链接，以及可用时的原型 JavaScript 语法。

第二条脚本在全新内存数据库执行当前 `contracts/schema.sql`，验证 Team/Role/Run/Revision/Assignment/Workspace/Session/Binding/Attempt/Lease/Defect/Rework/Handoff/Artifact 等跨聚合不变量，包含正向和预期拒绝的反向用例。

第三条脚本用 `fixtures/schema_v1_1.sql` 创建代表性旧库，运行升级前只读 preflight，再执行 V1.1→V1.3 migration，检查依赖边、Claim、Node Task Revision、Artifact provenance 的保留和外键完整性；同时构造 `concurrency_limit=2` 的旧库，验证 preflight 会明确拒绝迁移。

真实 DSH/ACP、目标操作系统通知、Tauri 安装包和 Git Worktree 行为仍需在 I0.1/I1.x 的目标设备上进行实机验证；这些脚本不能替代宿主实测。

第四条脚本用 V1.2 Schema fixture 执行 V1.2→V1.3 migration，验证扫描候选兼容、桌面/IDE 客户端注册、豆包资源分类、外键和非法资源类型约束。

## ACP Host × OS 兼容性测试

ACP 测试分为 Adapter Mock、Linux/macOS/Windows CI 和真实 Host Profile 三层，规范见 `docs/39_ACP_Host与操作系统兼容性测试规范.md`。Mock Agent 仅验证 Maestro Adapter 对模拟对端的处理；三系统 CI 仅验证对应 Runner 的系统集成；真实 Host 的 Session、Permission、Resume、Cancel 等能力必须按 Host × OS × 版本独立实测。报告状态采用 PASS/FAIL/UNSUPPORTED/NOT_TESTED/BLOCKED，禁止将 Mock PASS 复制为真实 Host PASS。

实现仓库落地时，Adapter 相关 PR 应运行 `cargo test -p maestro-adapters acp::`、Mock Contract Suite 和 Linux/macOS/Windows matrix；真实 Host Smoke 作为 Host 可分配/发布门禁。当前文档包提供测试规范与 CI 样例，不声称已经实现产品运行时 Mock Agent 或真实 Host 认证。
