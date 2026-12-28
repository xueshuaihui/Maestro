# Maestro 守卫与测试资产

本目录是研发守卫（契约/数据库/规则/构建/安装结构）与测试夹具，不是产品运行时。历史任务证据包（`tests/evidence/`）与旧流程守卫已于 2026-12-28 基线重置下线，取回与处置矩阵见线上 `04 历史压缩总结` §6；线上文档入口与项目级规则见 `.rules/README.md`。

## 运行环境

- Python 3.11+（venv：`python3 -m venv .venv && . .venv/bin/activate && pip install -r tests/requirements.txt`）
- 契约/文档守卫需 PyYAML 与 jsonschema；schema/迁移守卫仅标准库。

## 活守卫清单（2026-12-28 基线）

```bash
# 契约与规则
python tests/test_document_contracts.py     # 契约四件套 + 本地基线（无 docs/、.rules/ 存在）+ 原型结构
python tests/test_rules_contract.py         # .rules/ 集合、索引/哈希与飞书 CLI 映射
python tests/test_doc_encoding.py           # 编码守卫
python scripts/rules_lifecycle.py --verify  # 规则索引对 + 上述守卫 + shasum

# 数据库
python tests/test_schema_invariants.py      # 全新内存库执行 schema.sql，跨聚合不变量正反用例
python tests/test_launch_gates.py           # 契约/0001–0008 真链迁移/开工后端/Dialog 体系
python tests/test_migration_v1_1_to_v1_2.py
python tests/test_migration_v1_2_to_v1_3.py
python tests/test_migration_v1_3_to_v1_4.py

# 内置工作流
python tests/test_builtin_workflow_engine.py  # 76 检查项引擎/四态判定/升级单/preflight
python tests/test_builtin_workflow_lint.py    # data/ 资产与生成目录一致性

# 构建与安装结构
python tests/test_build_env.py              # 共享 CARGO_TARGET_DIR 策略
python tests/test_installer_smoke.py        # Windows per-user 安装脚本结构（离线，不跑 GUI）
python tests/test_ci_plan_sync_guard.py     # ci_plan_sync 自测（逃逸口封闭）

# 真机证据工具链
python tests/test_client_harness.py         # client_harness（FakeRunner 注入，不拉真 GUI）
python tests/test_gate_record.py            # gate.json 指纹定义（双向敏感性）

# Git 语义
python tests/test_git_ref_cas.py            # 本地 bare remote 验证 ref 原子更新（不等于真实 Hosting 验收）
```

前端与 Rust 测试：`pnpm --dir src test`、`cd src-tauri && cargo test --workspace`。

## 边界（诚实说明）

- 这些守卫证明契约/结构/不变量一致，**不能替代真实客户端操作验证**；真机证据由 `scripts/client_harness.py` 驱动真实 release 客户端产出（`.rules/engineering.md`）。
- ACP Host × OS 能力（Session/Permission/Resume/Cancel）必须按 Host × OS × 版本独立实测，状态用 PASS/FAIL/UNSUPPORTED/NOT_TESTED/BLOCKED；禁止把 Mock PASS 写成真实 Host PASS。I0 缺口补测清单见线上 `02 迭代规划与映射` §11.3。
- `fixtures/` 为迁移测试旧库夹具；`scenarios/`、`e2e/`、`privacy/` 为小型测试资产。