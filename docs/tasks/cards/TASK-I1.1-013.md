# TASK-I1.1-013 — 多平台 Agent Client Discovery Provider 与签名目录

| 属性 | 值 |
|---|---|
| 迭代 | I1.1 |
| 优先级 | P0 |
| 领域 | Daemon |
| 负责角色 | Daemon |
| 验收角色 | Security |
| 建议估点 | 8 SP（Kickoff 重新估算） |
| 状态 | ready_for_refinement |
| 依赖 | TASK-I1.1-005 |
| 测试 | TC-049, TC-050 |

## 目标
发现本机常见 Agent/AI 开发客户端，不将扫描范围限制为当前已接入的 CLI。

## 实现范围
实现跨平台 DiscoveryProvider：PATH/包管理器、macOS .app/Bundle ID、Windows 安装注册表/快捷方式、Linux desktop entries、IDE 扩展目录、历史和手动路径。加入开放签名目录和未知候选登记。豆包桌面端、doubao CLI、dbx 分开分类。

## 交付物
Provider 接口、平台实现、客户端签名规则、fixture、发现证据和错误分类。

## 验收标准
- 单 Provider 超时/失败不阻塞其他 Provider。
- 同一安装多来源去重并保留来源。
- 未知候选可登记，不丢弃。
- 桌面端无 Adapter 时不可分配。
- 不读取浏览器 profile、Cookie、Token 或用户文档；不递归全盘扫描。

## 完成定义
更新 PRD、ARC-002/007、Schema/迁移、commands/events、测试和追踪矩阵；提供三平台 fixture 与可复现测试。
