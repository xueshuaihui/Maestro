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


## Implementation Contract（与 tasks.yaml 同步）

**Readiness:** `ready`

### Write Scopes
- `src-tauri/crates/maestro-daemon/`
- `src-tauri/crates/maestro-application/`

### Test Commands
```bash
cargo test --workspace
cargo clippy --workspace -- -D warnings
```

### Implementation Steps
1. 读取本卡引用的需求/设计/契约，并将实现目标限定为：实现 PATH、macOS/Windows/Linux 应用发现、包管理器元数据、IDE 扩展目录和用户路径 Provider；支持未知候选、证据记录、去重和超时隔离。
2. 在声明的写入路径内实现：DiscoveryProvider 接口、跨平台 Provider、客户端签名目录、fixture。
3. 按验收条件逐条实现和自检：三平台 Provider 可独立运行；Doubao desktop/doubao CLI/dbx 分类分离；未知客户端保留；不读取浏览器 profile/凭证/用户文档；不递归全盘扫描。
4. 为测试 ID TC-049, TC-050 增加成功、失败、边界和恢复测试
5. 若涉及 Schema/IPC/Event/Artifact，先更新契约和 migration，再实现 Repository/Service/Handler/UI
6. 运行本卡 test_commands，记录每条命令 exit code、测试 ID 和证据引用

### Failure Cases
- 输入/状态不满足前置条件时拒绝执行并返回稳定错误码
- 重复命令/事件不得重复产生副作用（幂等）
- 权限不足、依赖未完成或资源冲突必须阻止状态推进
- 进程/Daemon 中断后保留检查点和历史记录，不覆盖已有结果

### Design References
- `docs/02_产品需求规格说明书.md`
- `docs/04_领域模型与业务规则.md`
- `docs/05_系统总体架构.md`
- `docs/14_开发任务拆分与依赖.md`
- `docs/15_测试策略与验收计划.md`

### Contract References
- `contracts/traceability.csv`
- `contracts/commands.yaml`
- `contracts/events.yaml`
- `contracts/ipc.schema.json`

