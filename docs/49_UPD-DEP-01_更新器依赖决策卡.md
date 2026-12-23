# UPD-DEP-01 壳内更新器依赖决策卡

| 属性 | 值 |
|---|---|
| 决策 ID | UPD-DEP-01 |
| 文档版本 | 1.0.0 |
| 状态 | **Proposal / 待维护者确认（D2）**：代码已按推荐方案实现并在本机验证，依赖已进入 `src-tauri/desktop/Cargo.lock`，可整体回退 |
| 决策等级 | D2（新增第三方依赖 + 引入"在进程内验签/解包"的能力边界变化） |
| 关联任务 | UPD-001（docs/48 动态更新与运行时热更新方案） |
| 关联文档 | DOC-042（决策分级）、docs/48 §8/§10.7/§10.8、D-K7'（根 workspace 依赖清单） |
| 影响范围 | 仅 `src-tauri/desktop`（它自己的 workspace）。根 `src-tauri` workspace 仍为零第三方 crate，`src-tauri/Cargo.lock` 未变，`scripts/check_licenses.py` 的清单断言不受影响 |
| 最后更新 | 2026-12-23 |

## 1. 问题与证据

`docs/48` 的实现要求壳能**在进程内**完成：读远端签名索引 → 验签 → 下载包 → 校验哈希 → 解包 → 逐文件校验 → 切换指针 → 失败回滚。当前 `maestro-desktop` 只依赖 `serde`/`serde_json`/`sha2`/`tauri` 与三个本地 path crate，缺少四类能力：Ed25519 验签、tar/gzip/zstd 解包、HTTP 客户端、SemVer 比较。

证据（本机实测，2026-12-23）：

- `src-tauri/desktop/Cargo.lock` 在新增依赖后解析出 `ed25519-dalek 2.2.0`、`curve25519-dalek 4.1.3`、`tar 0.4.47`、`zstd 0.13.6`/`zstd-sys 2.2.1`；`flate2 1.1.11`、`semver 1.0.28`、`base64 0.21.7`、`reqwest 0.13.5` 本就在该 lock 中（经 `tauri` 传递引入），直接声明**不新增包**。
- crates.io 前端 API 在本机 403，但 `static.crates.io` / `index.crates.io` 可达，`cargo check` 可拉取新 crate（实测通过）。
- `cargo test --lib` 145 通过（其中更新器新增 16 条），`cargo clippy`/`cargo fmt` 在 desktop crate 内 clean。

## 2. 已分析选项

| 选项 | 说明 | 结论 |
|---|---|---|
| **A. 进程内 Rust 库（本卡推荐，已实现）** | `ed25519-dalek` + `tar` + `flate2` + `zstd` + `reqwest(native-tls)` + `semver` + `base64` | 采用。同步、无子进程、可在 `setup` 前完成，失败路径可用错误码穷举 |
| B. 复用 `tauri-plugin-updater` | 官方插件自带 Ed25519 与下载器 | 否。该插件面向"下载并运行**安装包**"，没有 pointer/LKG/黑名单语义，也不负责把 `web/` 通过自定义协议优先于内置资产提供；本方案的核心恰是"不装包"。用它等于只借其中 20% 能力，却引入一套与本方案冲突的状态模型 |
| C. 调 `openssl`/`shasum` 子进程 | 零依赖 | 否。签名验证必须在进程内完成才谈得上"信任根钉在二进制里"；子进程受 PATH 劫持影响，且 Windows 无同款二进制 |
| D. 自写 Ed25519 | 像发布侧那样手写 | 否。发布侧手写是因为解释器缺依赖；壳侧没有这个约束，手写密码学进入**产品二进制**风险高得多 |
| E. 用系统 TLS 之外再引 rustls | 双 TLS 栈 | 否。`reqwest` 走 `native-tls`，与系统钥匙串/代理一致，且不增加第二套根证书 |

## 3. 逐项依赖（推荐方案）

| crate | 用在哪 | 为什么是它 | 许可证 | 是否新增包 |
|---|---|---|---|---|
| `ed25519-dalek` 2（`default-features=false, std`） | 索引/清单 detached `.sig` 验签 | RFC 8032 参考实现之一，纯 Rust、常量时间；`verify_strict` 拒绝弱公钥 | BSD-3-Clause | 是（连带 `curve25519-dalek`，同许可） |
| `tar` 0.4 | 解 tar（`tar.zst` / `tar.gz` 两种格式共用） | 同一 crate 已在 `src-tauri/Cargo.lock` 中被 tauri 工具链使用 | MIT OR Apache-2.0 | 是 |
| `flate2` 1 | gzip 回退格式 | 已在 desktop lock（tauri 传递），直接声明零新增 | MIT OR Apache-2.0 | 否 |
| `zstd` 0.13 | 主推格式 `tar.zst`（本机实测 403 KB→约 6 MB UI 包） | 解压比 gzip 快且包更小；`zstd-sys` 静态编译，无系统依赖 | BSD-3-Clause（`zstd-sys`：BSD-3-Clause AND BSD-2-Clause） | 是 |
| `reqwest` 0.13（`blocking`/`native-tls`/`json`，`default-features=false`） | 拉索引/清单/包 | 已在 desktop lock；`blocking` 与"启动前同步完成"一致；`native-tls` 复用系统 TLS，不引入第二套根证书 | MIT OR Apache-2.0 | 否（特性开关） |
| `semver` 1 | `min_shell` / `runtime_version` / `db_schema` 比较 | 实现"预发布段小于同核心版本"这一 SemVer 2.0 规则，避免自己写正则（该规则正是本项目 0.0.1-beat.1 的坑） | MIT OR Apache-2.0 | 否 |
| `base64` 0.21 | 签名/公钥 envelope 解码 | 已在 desktop lock | MIT OR Apache-2.0 | 否 |
| （已有）`sha2` 0.10 | 包与逐文件 sha256 | 前序任务已钉 | MIT OR Apache-2.0 | 否 |

许可证全部落在 `scripts/check_licenses.py` 的白名单内（Apache-2.0 / MIT / BSD-2-Clause / BSD-3-Clause）。该守卫只读 `src-tauri/Cargo.lock`（根 workspace），因此本卡的影响面被限制在 desktop crate，不改变根 workspace 的 D-K7' 清单。

## 4. 影响与代价

- **二进制体积**：release 版 `maestro-desktop` 约 21 MiB（含 tauri/wry 与 sqlite）；新增依赖主要是 `zstd` 静态库与 `ed25519-dalek`，实测未引起打包失败或显著膨胀（`.app` 21.04 MiB）。
- **编译时间**：冷编译 +约 1 分钟（`zstd-sys`/`ring` 类 C 构建为主）。
- **安全边界**：更新器首次具备"按远端索引替换 UI/内容"的能力。缓解见 docs/48 §8：信任根 `include_str!` 钉在二进制、只接受 detached 签名、只允许 loopback 的明文 http、包内路径校验、解包后逐文件哈希、只有 `bin/maestro-daemon` 允许 0755。
- **可回滚**：`Cargo.toml` 的七行声明 + `mod update;` + 协议注册即可整体回退；回退后壳回到"纯内置资产"行为，磁盘上已下载的包不再被读取（可删 `runtime/updates`）。

## 5. 结论与待批准项

推荐并已实现选项 A。需要维护者（D2）确认两点：

1. 接受上述 4 个**新增** registry 包（`ed25519-dalek`、`curve25519-dalek`、`tar`、`zstd`/`zstd-sys`）进入 desktop crate 依赖图；
2. 接受"验签/解包在壳进程内完成"这一能力边界（对应 docs/48 §8 的威胁模型）。

未获批准时的替代路径：把更新器拆成独立二进制（P3 daemon 外置的同一批工作）由壳拉起，壳本身不引新依赖——代价是 §7 时序里的"启动前解析指针"要变成"先起子进程再起窗口"，白屏看门狗语义随之变化。
