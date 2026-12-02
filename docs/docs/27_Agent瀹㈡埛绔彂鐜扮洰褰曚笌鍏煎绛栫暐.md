# ARC-007 Agent 客户端发现目录与兼容策略

| 属性 | 值 |
|---|---|
| 文档 ID | ARC-007 |
| 版本 | 1.3.0 |
| 状态 | Engineering Baseline |
| 关联 | PRD-001、ARC-002、DB-001、API-001、TEST-001 |

## 1. 目标
Maestro 启动时尽可能发现本机安装的常见 Agent/AI 开发客户端，而不是仅扫描少量已接入 CLI。发现目录必须开放扩展；发现结果和执行能力严格分离。

## 2. 资源分类
`cli_executable`、`desktop_app`、`ide_extension`、`local_endpoint`。资源可同时关联一个或多个可执行入口，但每个安装实例有独立 fingerprint、版本、来源和状态。

## 3. Provider 插件接口

```rust
pub trait DiscoveryProvider: Send + Sync {
  fn provider_id(&self) -> &'static str;
  fn supported_platforms(&self) -> &'static [Platform];
  async fn discover(&self, scope: &DiscoveryScope) -> Result<Vec<DiscoveryCandidate>>;
}

pub trait ClientSignature {
  fn match_candidate(&self, candidate: &DiscoveryCandidate) -> MatchResult;
  fn extract_identity(&self, candidate: &DiscoveryCandidate) -> Option<ClientIdentity>;
}
```

Provider 不得启动 Agent 任务；版本探测和 Adapter probe 与发现分阶段执行。第三方 Provider 需声明权限、扫描路径、网络访问（默认禁止）、超时和证据字段。

## 4. 发现与接入状态机
`candidate → identified → installed → adapter_pending/unsupported → adapter_available → health_checked → auth_checked → assignable`。Missing、Duplicate、Unclassified、PermissionDenied、ProbeTimeout 为独立诊断状态。`assignable` 只能由 Daemon 根据 Adapter、协议、健康、认证、能力和任务需求共同计算，UI 不得自行推断。

## 5. 初始目录
DSH、Claude Code、Codex、Cursor、Gemini CLI、Qwen Code、OpenCode、Cline、Roo Code、WorkBuddy、豆包桌面端、Doubao CLI、Doubao Dev CLI（dbx）。目录是识别规则集合，不是 Adapter 支持承诺；未知客户端允许用户提交路径/应用信息后登记。

## 6. 豆包兼容策略
- 豆包桌面端：OS 应用发现；除非官方提供并验证本地控制协议，否则只显示安装发现状态。
- Doubao CLI：独立命令行资源；验证非交互输入输出、退出码、流式输出、取消、会话标识、恢复和权限语义后再发布 Adapter。
- Doubao Dev CLI (`dbx`)：开发者工具，默认标记 `developer_tool`，用于豆包插件项目初始化/调试/构建，不自动作为 Agent Runtime。
- 不以 GUI 自动化或浏览器登录态绕过公开接口边界。

## 7. 安全与隐私
只读取应用注册元数据、可执行文件元数据、版本/help 输出和明确配置路径；不读取用户文档、聊天数据库、浏览器 profile、Cookie 或 Token。所有命令使用参数数组，不经过 shell；探测环境变量白名单；敏感输出脱敏。

## 8. 验收
1. macOS/Windows/Linux Provider 可独立失败，不影响其他扫描结果。
2. 同一应用多个发现来源合并为一个安装实例且保留来源。
3. 未知客户端可登记为 Unclassified，不丢弃。
4. 桌面版豆包发现后默认不可分配；Doubao CLI/dbx 分开识别。
5. 无 Adapter 客户端不进入可分配列表。
6. 扫描不创建 Employee/Session/Assignment。
