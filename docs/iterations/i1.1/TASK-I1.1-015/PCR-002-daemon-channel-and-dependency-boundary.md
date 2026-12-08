# PCR-I1.1-015-002 — Daemon 通道形态、依赖边界与平台范围（D2）

| 字段 | 记录 |
|---|---|
| PCR ID | `PCR-I1.1-015-002` |
| 任务 | `TASK-I1.1-015` |
| 决策级别 | **D2（计划/契约变更）** |
| 提出 | Planner（DoR 检查：卡片写死「零第三方 Rust crate」与「真实 IPC 回包」在技术上互斥，2026-12-08 01:2x GMT+8） |
| 审批人 | 项目维护者（WorkBuddy 会话选择「真 JSON-RPC + serde_json 直依赖」，2026-12-08） |
| 审批结论 | **批准**：通道采用契约信封的 JSON-RPC over TCP loopback；`serde_json` 作为 desktop crate 直依赖 |
| 状态 | `APPROVED` / `APPLIED`（含实现期实测修订 R1） |

## 1. 变更内容

| 项 | 变更前 | 变更后（已批准） |
|---|---|---|
| 通道形态 | 卡片只写「真实 IPC 回包」，未定线格式 | **TCP loopback（127.0.0.1，临时端口）+ JSON-RPC 2.0 换行分帧**，信封字段严格取自 `contracts/ipc.schema.json` 的 `CommandEnvelope` / `SuccessResponse` / `ErrorResponse` |
| 依赖边界 | `不引入第三方 Rust crate（D-K7 边界延续）` | **根 workspace 仍零第三方 crate（D-K7 不变）；desktop crate 侧新增 `serde_json` 直依赖** |
| 客户端验证平台范围 | `platform_scope: [macos_x86_64]` | **`primary_supported_os` + `every_additional_os_affected_by_this_task`**（与 002/014 一致）；本机可执行范围为 Windows x86_64，macOS 记为未覆盖而非 PASS |
| macOS 交付口径 | 「按 `tauri build --bundles app` 验证 macOS 可构建目标」 | 保留为**构建配置不破坏**的口径（`bundle.targets` 仍为 `msi`，不新增 macOS 专属依赖或条件编译错误）；**不在 Windows 上声称 macOS 构建通过** |

## 2. 为什么必须动 `serde_json`（实测依据，非推测）

1. **`serde` 只能序列化到实现了 `Serializer` 的目标类型**。`serde_json` 不在依赖列表里，
   就没有任何 JSON 序列化器；`serde` 自身不含 JSON 实现。要「真实 JSON-RPC」，必须有一个 JSON 实现。
2. **它不是新增依赖，而是把既有隐式依赖显式化**：`src-tauri/desktop/Cargo.lock` 第 2657 行已有
   `serde_json 1.0.154`（由 `tauri` 与 `tauri-build` 传递引入）。声明为直接依赖后：
   - **锁文件零变化**（版本已解析；Cargo.lock 记录包与版本，不记录「直接/传递」边）；
   - **产物零新增字节**（该 crate 本来就被链接进 release 二进制）；
   - **许可零新增**（`serde_json` 为 MIT/Apache-2.0，且 `scripts/check_licenses.py` 的 D-K7 断言只扫
     根 `src-tauri/Cargo.lock` 的七个本地成员，desktop 是独立 workspace，不受该断言约束）。
3. **D-K7 的真实边界没有被触动**：D-K7 冻结的是根 `src-tauri/Cargo.lock`（七个本地 crate、零第三方）。
   015 的全部 Rust 改动都在 `src-tauri/desktop/`，该 crate 自 001 起就是独立 workspace，早已含
   `tauri`/`serde`（第三方）。本 PCR 只是把这个 crate 的依赖清单补全，而不向根 workspace 加任何东西。
4. **备选方案（零依赖自研行协议）被否**：自研 `key=value` 帧与 `contracts/` 的 JSON-RPC 信封不一致，
   于是 `maestro-ipc`（其注释写明「serialisation lands with the real IPC contract in TASK-I1.1-004」）
   在 004 必须推翻重写；且手写帧解析器需要额外的截断/超长/非法帧负向测试，风险高于直接复用 serde。
   注意：`maestro-ipc` 本任务**不改**（不在写范围内），desktop 侧的通道是它将来的落点，不是它的替代品。

## 3. 通道规格（本 PCR 冻结，实现与 Gate 以此为准）

### 3.1 帧
- 每帧一行 UTF-8 JSON，以 `\n` 结束；单帧上限 **64 KiB**，超限即断开并回 `IPC_FRAME_TOO_LARGE`。
- **传输外壳**（本通道私有，不属于契约）：`{"auth":"<token>","request":<CommandEnvelope>}`
  与 `{"auth":"<token>","response":<SuccessResponse 或 ErrorResponse>}`。
  外壳只承载鉴权，**信封本体保持契约原样**——`CommandEnvelope` / `SuccessResponse` / `ErrorResponse`
  在 `contracts/ipc.schema.json` 里均为 `additionalProperties: false`，因此不能把 token 塞进信封内部。
- 请求信封：`{"jsonrpc":"2.0","id":"<cid>","method":"<contract method>","params":{...}}`。
  `id` 即 **correlation_id**（`contracts/ipc.schema.json#Id`：8–128 字符），客户端与 Daemon 日志写同一个值。
- 成功信封：`{"jsonrpc":"2.0","id":"<cid>","result":{...},"contract_version":"1.2.0"}`。
- 失败信封：`{"jsonrpc":"2.0","id":"<cid>","error":{"code":"…","message":"…","retryable":true,"correlation_id":"<cid>"}}`；
  `error` 的 `additionalProperties` 为 `false`，实现**不得**塞入未声明字段。
- token 错误 → `IPC_UNAUTHORIZED`（retryable=false），且**不**回显正确 token。

### 3.2 方法（仅契约内两条，未知方法 fail-closed）
| 方法 | params | result |
|---|---|---|
| `system.getStatus` | `{}`（`$defs/Empty`，`additionalProperties:false`） | `$defs/SystemStatus` + 本任务新增的健康字段（见 §3.3） |
| `system.shutdown` | `{"mode":"graceful"｜"force_after_confirmation","idempotency_key":"…"}`（`$defs/ShutdownRequest`） | `$defs/OperationResult`（必填 `state`，可带 `message`） |

- `params` 里**不放 correlation_id**：`Empty` 是 `additionalProperties:false`，多一个字段就违约。
  correlation 走 JSON-RPC `id`，这也正是 002 已验证的「UI 显示的 id = Rust 日志里的 id」对账方式。
- 未知方法 → `IPC_UNKNOWN_METHOD`（retryable=false）。缺 `idempotency_key` → `IPC_INVALID_ARGUMENT`。

### 3.3 `SystemStatus` 附加字段（契约允许：`additionalProperties: true`）
`instance_id`、`pid`、`parent_pid`、`heartbeat_seq`、`heartbeat_at`（RFC3339 UTC）、`started_at`、
`uptime_ms`、`reason`。均为 Daemon 自述的真实值，desktop 只做投影，不得补默认值。
`daemon_state` 取值：`RUNNING`｜`DISCONNECTED`｜`STOPPED`。
002 已验证的离线口径（`daemon_state === "DISCONNECTED"` 才允许 Offline）保持不变。

## 4. 影响与残余风险

- **影响**：`src-tauri/desktop/Cargo.toml` 增加 `serde_json = "1"`；根 workspace、
  `contracts/`、`.github/` 全部零改动。锁文件的实测差异见 §6（R1 修订）。
- **残余风险 R-1**：本通道是「desktop 与它自己 spawn 的最小 Daemon」之间的**临时**进程通道，
  `maestro-ipc`/004 落地时应把它收编为正式传输，而不是并列存在第二套协议。ADR-0020 记录该收敛路径。
- **残余风险 R-2**：TCP loopback 端口对所有本机进程可达。缓解：Daemon 在 `.runtime` 文件里发布
  **一次性 token**，客户端把它放在**传输外壳**的 `auth` 字段（见 §3.1），不发散到契约信封内；
  绑定地址固定 `127.0.0.1`，不监听外部网卡；token 错误一律 `IPC_UNAUTHORIZED` 且不回显正确值。
  该风险属**降级而非消除**：同一用户会话内的进程仍可读到 runtime 文件，故 003 的鉴权模型需另立条目。
- **残余风险 R-3**：macOS 未覆盖（本机无 macOS 运行环境）。与 002/014 同口径记录为 `not covered`，
  不得写成 PASS。
- **可逆性**：撤回 `serde_json` 一行依赖并回到行协议即可整体回退；不改任何契约与产物格式。

## 5. 与卡片的关系

卡片「实现步骤 2」的原文 `按 I0.1 Spike 的零第三方依赖范式 … 不引入第三方 Rust crate（D-K7 边界延续）`
由本 PCR 修订为：**根 workspace 维持零第三方（D-K7）；desktop crate 内新增 `serde_json` 直依赖（锁内已有版本）；
I0.1 的「同一二进制 `--daemon` 自 spawn、心跳文件、父亡自退」三条范式全部保留，其中
`kill(pid,0)` 因 Windows 无该语义而替换为 stdin EOF 父亡检测（见 PCR-003）**。

## 6. 修订 R1（实现期实测，2026-12-08）

§2.2 与 §4 原文断言「**锁文件零变化**」，实测**不成立**，按实测更正如下；决策本身（`serde_json` 直依赖）不变。

实测 `git diff src-tauri/desktop/Cargo.lock` 的完整内容只有一处新增：

```diff
@@ name = "maestro-desktop"
 dependencies = [
   "serde",
+  "serde_json",
   "tauri",
 ]
```

- **原因**：`Cargo.lock` 记录每个 package 的依赖数组，把一个既有的传递依赖提升为直接依赖会新增一条**边**。
  「锁文件不记录直接/传递」只对「包与版本」成立，对依赖数组不成立。
- **判据更正**：`cargo_lock_no_drift` 的正确读法是**无供应链漂移**——
  新增包 **0**、删除包 **0**、版本变化 **0**、依赖边 +1（`maestro-desktop → serde_json 1.0.154`，该版本本就在锁内）。
- **许可零新增**：`serde_json` 为 MIT/Apache-2.0；`scripts/check_licenses.py` 的 D-K7 断言只扫根
  `src-tauri/Cargo.lock` 的七个本地成员，desktop 是独立 workspace，实测 `check_licenses: PASS`。
- **产物字节**：该 crate 原本就被 `tauri` 传递链接进 release 二进制，声明为直接依赖不新增代码路径；
  但 `tauri build` 会以 "Patching … with bundle type information: msi" 改写 exe，
  故**安装后 exe 的 sha256 不等于构建产物 exe 的 sha256**，两者都必须记录（见 `evidence/result.json`）。
