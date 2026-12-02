# 文档包文件清单 V1.3.0 Final


## 目录
- `docs/`：需求、页面、领域、架构、接口、迭代、任务、测试、发布和运行规范。
- `contracts/`：SQLite Schema、IPC JSON Schema、命令/事件 YAML、需求追踪 CSV。
- `migrations/`：SQLite 初始迁移、V1.1→V1.2 升级迁移、升级前预检和迁移规范。
- `tasks/`：机器可读任务清单与独立任务卡。
- `iterations/`：迭代章程和可填写的会话记录模板。
- `templates/`：ADR、缺陷、任务、测试和迭代模板。
- `prototype/`：V3.2 主原型、P17–P23 补充原型及说明。
- `references/`：协议/平台技术资料。

## 核心规模
- 任务卡：111
- IPC 命令：117
- 事件类型：52
- PRD/NFR 追踪编号：66
- 测试用例：50

文件总数：194。

完整文件列表见 `FILE_INDEX.txt`；SHA-256 校验值见 `SHA256SUMS.txt`。

- `tests/`：文档契约校验脚本、fresh schema 跨聚合正反例脚本、V1.1→V1.2 迁移脚本和旧库 fixture；Python 第三方测试依赖见 `tests/requirements.txt`。

- 新增：多平台 Agent Client Discovery、Ant Design v6 Design System。
