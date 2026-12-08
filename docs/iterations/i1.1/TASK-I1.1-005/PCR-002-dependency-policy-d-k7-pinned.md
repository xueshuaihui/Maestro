# PCR-I1.1-005-002 — D-K7 由「零第三方依赖」改为「钉死依赖清单」

| 属性 | 值 |
|---|---|
| PCR 编号 | PCR-I1.1-005-002 |
| 关联任务 | TASK-I1.1-005 |
| 关联决策 | D-K7（基线零第三方 Rust 依赖）；DB-I1.1-005-001 |
| 决策级别 | D2（依赖策略 / CI 守卫口径变更） |
| 提出时间 | 2026-12-08 |
| 状态 | APPROVED / APPLIED |

## 1. 冲突事实

TASK-I1.1-005 要求交付**真实的 SQLite 执行层**：执行 `migrations/0001..0004`、做在线备份与恢复、
读 `schema_meta` 版本。这在 Rust 侧不可能零依赖实现——手写 FFI 绑定不在合理范围内，
调用外部 `sqlite3` 进程则把「daemon 内嵌真实数据库」降级成子进程，且与 TASK-I1.1-016 需要的
`db.getStatus`/`db.migrate`/`db.backup`/`db.restore` 语义冲突。

但基线有两条互相加强的约束把这件事故意堵住了：

1. `src-tauri/Cargo.toml` 的 D-K7 注释：baseline **零第三方 Rust 依赖**，以便 CI 下限能离线跑通；
   并写明真实依赖「由 TASK-I1.1-002 及后续任务各自的卡片引入」。
2. `scripts/check_licenses.py` 把 D-K7 硬编码为断言：`Cargo.lock` 中出现任何带 `source` 的包
   即 FAIL，且成员集合必须精确等于七个本地 crate。该脚本由 CI `front-end workspace` job 的
   `license whitelist` 步骤执行。

第三条约束决定了我不能自行处理：`scripts/` **不在** TASK-I1.1-005 的写范围内（写范围见
`docs/tasks/tasks.yaml` 与卡片）。修改一个 CI 守卫等于放宽口径，按 D-42 必须走 PCR 并取得批准。

## 2. 批准与选择

维护者于 2026-12-08 在「依赖策略冲突」决策中选择**最优方案 = 方案 A**：

> 把 D-K7 从「零第三方」改为「精确到 name@version 的清单 + 许可证必须在 WHITELIST 内」，
> 任何清单外 crate 仍 fail-closed；同时把 TASK-I1.1-005 的写范围扩到 `scripts/check_licenses.py`。

被否决的两个替代方案：

| 方案 | 否决理由 |
|---|---|
| B：改用外部 `sqlite3` 进程 | 不动 D-K7，但把真实 DB 执行变成外挂子进程 + 版本探测，与 016 的命令语义和 daemon 单实例模型冲突，并引入新的进程生命周期面 |
| C：先单独合策略 PR | 更保守但多一次串行往返；且策略变更与依赖引入必须同一批证据，拆开会让「谁批准了这批 crate」无法对账 |

## 3. 替换后的规则（D-K7′）

`scripts/check_licenses.py` 的 Rust 侧由「集合必须为空」改为「集合必须精确等于清单」：

- `PINNED_RUST_DEPENDENCIES` 逐条写 `name: version`，并附许可证注释；版本升级即复核点。
- 出现清单外的 crate → FAIL（提示先复核许可证再登记，不允许「先加后补」）。
- 清单里的 crate 从 `Cargo.lock` 消失 → FAIL（要求同一变更里删除条目，避免清单腐化成许可清单）。
- 同一 crate 版本漂移 → FAIL（提示复核许可证后再改钉死值）。
- 本地 workspace 成员集合仍必须精确等于七个。

因此这条守卫并没有变松：它从「禁止一切」变成「只允许这 21 个且必须逐字对上」。任何新增、
删除或改版——包括传递依赖——都会让 CI 变红。

## 4. 敲定的依赖清单（21 条）

运行时（14）：

| crate | 版本 | 许可证 | 用途 |
|---|---|---|---|
| `rusqlite` | 0.43.0 | MIT | SQLite 驱动 |
| `libsqlite3-sys` | 0.40.0 | MIT | SQLite 绑定 |
| `bitflags` | 2.13.2 | MIT OR Apache-2.0 | rusqlite 依赖 |
| `fallible-iterator` | 0.3.0 | MIT/Apache-2.0 | rusqlite 依赖 |
| `fallible-streaming-iterator` | 0.1.9 | MIT/Apache-2.0 | rusqlite 依赖 |
| `smallvec` | 1.16.6 | MIT OR Apache-2.0 | rusqlite 依赖 |
| `sha2` | 0.10.9 | MIT OR Apache-2.0 | 迁移文件校验和 |
| `digest` | 0.10.7 | MIT OR Apache-2.0 | sha2 依赖 |
| `crypto-common` | 0.1.7 | MIT OR Apache-2.0 | sha2 依赖 |
| `block-buffer` | 0.10.4 | MIT OR Apache-2.0 | sha2 依赖 |
| `generic-array` | 0.14.7 | MIT | sha2 依赖 |
| `typenum` | 1.20.1 | MIT OR Apache-2.0 | sha2 依赖 |
| `cfg-if` | 1.0.5 | MIT OR Apache-2.0 | 传递 |
| `cpufeatures` | 0.2.17 | MIT OR Apache-2.0 | 传递 |

构建期（5）：`cc` 1.13.0、`shlex` 2.0.1、`find-msvc-tools` 0.1.17、`pkg-config` 0.3.34、
`vcpkg` 0.2.15 —— 均为 MIT OR Apache-2.0，只用于把 bundled SQLite amalgamation 编进产物。

其余 2 条：`libc` 0.2.191、`version_check` 0.9.5（MIT OR Apache-2.0），随上述构建链在部分宿主引入。

全部 21 条许可证均为 MIT 和/或 Apache-2.0，都在 `check_licenses.py` 既有的 `WHITELIST` 内，
**未新增任何许可证例外**，`WHITELIST` 本身未改动。

## 5. 顺带砍掉的 10 条依赖（含 4 条无法核实许可证的）

初版实现用 `tempfile` 作为 dev-dependency 给测试建临时目录，把依赖面从 19 条推到 31 条，
其中 4 条在 Windows 宿主上根本不会被下载，因而**无法本地核实许可证**：
`rustix` 与 `linux-raw-sys`（`Apache-2.0 WITH LLVM-exception OR ...`，含 `WHITELIST` 之外的例外项）、
`errno`、`r-efi`（UEFI 专用，`cargo fetch --target x86_64-unknown-uefi` 也取不到）。

处理方式不是把它们写进许可证例外，而是**去掉 `tempfile`**：`tempfile` 提供的唯一能力是
「panic 时也清理临时目录」，一个自带 `Drop` 的 30 行测试助手就能等价实现
（`src/sqlite/test_support.rs`）。结果：31 → 21 条，且每一条都在本机核到许可证原文。
G-SEC 的依赖许可证报告因此是**逐条实测**的，不是「应该没问题」。

## 6. 残余风险

| 编号 | 风险 | 缓解 |
|---|---|---|
| R-1 | 清单是人工维护的，版本升级需人工复核许可证并改钉死值 | 这是有意为之的摩擦；守卫会在漂移时变红并给出待改的精确值 |
| R-2 | 「精确清单」在语义上不等于「零第三方」——策略确实被改写了 | 控制强度等价：任何新增/删除/改版都 fail-closed；且本次只有 21 条，全部 MIT/Apache-2.0 |
| R-3 | bundled SQLite 会把 C 源码编入产物，增大二进制与首次构建时间 | G-SEC 记录实测构建代价；换来的是不依赖宿主 libsqlite3 版本（Windows/macOS 漂移已在 002 踩过一次） |
| R-4 | `cc`/`pkg-config`/`vcpkg` 属构建期工具链依赖，会执行编译器 | 它们来自 `libsqlite3-sys` 的官方构建脚本，仅在本机编译期生效，不进运行时产物 |

## 7. 影响

| 文件 | 变更 |
|---|---|
| `scripts/check_licenses.py` | Rust 侧改为钉死清单校验；`WHITELIST` 未动；node 侧逻辑未动 |
| `src-tauri/Cargo.toml` | D-K7 注释改写为 D-K7′ 并说明每条依赖为何在此 |
| `src-tauri/Cargo.lock` | 新增 21 条第三方包 |
| `docs/tasks/tasks.yaml` | TASK-I1.1-005 写范围追加 `scripts/check_licenses.py` |
| `docs/tasks/cards/TASK-I1.1-005.md` | 写范围镜像同步 |
| `docs/iterations/i1.1/TASK-I1.1-005/TASK-EXECUTION-PLAN.yaml` | 写范围与 `task_spec_sha256` 同步 |

**spec hash 义务**：卡片字节发生变化，`claim.task_spec_sha256` 与执行计划里的同名值必须在本
变更内重算（D-9 口径：卡片 git blob 字节的 sha256），否则下次 CR 会发现 claim 与卡片不一致。

## 8. 证据引用

- 依赖树：`cargo tree -p maestro-infrastructure -e normal`（运行时 14 条）；
  `Cargo.lock` 第三方 block 计数 21。
- 许可证：逐条读取 registry 内 `Cargo.toml` 的 `license` 字段（见 §4 表）。
- 守卫实测：`python scripts/check_licenses.py` →
  `PASS (Rust: 7 local members, 21 pinned third-party; node: ...)`。
- 负向实测（本次真跑过，不是推断）：临时向 `src-tauri/Cargo.lock` 插入一个
  `not-in-inventory@9.9.9` 的带 `source` 包块，`python scripts/check_licenses.py` 输出
  `Cargo.lock has an unpinned third-party crate: not-in-inventory@9.9.9` 且 exit 1；
  还原 `Cargo.lock` 后立刻恢复 PASS。
