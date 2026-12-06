# 客户端场景（权威来源）

三条冻结场景**只在** `docs/iterations/i1.1/TASK-I1.1-002/TASK-EXECUTION-PLAN.yaml`
的 `client_validation.scenarios` 中定义；本目录不复制、不改写其步骤，避免双份口径漂移。

| 场景 | 验收引用 | 入口 |
|---|---|---|
| `CLIENT-TASK-I1.1-002-01` | AC-01 | 真实客户端主窗体 + Dev / Diagnostics → Build & Runtime |
| `CLIENT-TASK-I1.1-002-02` | AC-02 | 真实客户端 Dev / Diagnostics → State Matrix |
| `CLIENT-TASK-I1.1-002-03` | AC-03 | 真实客户端进程 + Build & Runtime + 运行队列 |

场景执行、截图/录屏、脱敏日志和 pass/fail 记录由独立 `client_operation_verifier`
写入 `evidence/runs/<verifier>/<head_sha>/`；实现者自测不构成客户端证据。
