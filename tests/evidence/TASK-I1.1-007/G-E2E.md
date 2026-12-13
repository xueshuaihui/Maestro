# G-E2E — e2e_os_host 门证据（TASK-I1.1-007）

- 角色：e2e_device_tester（真实 macOS 主机）
- 日期：2026-12-13
- 工作区：/Users/xuesh/www/Maestro-worktrees/TASK-I1.1-007-feature
- 分支：feature/TASK-I1.1-007/feat-claim-i1.1-007-54568f38436d42b4adfcffbff191cebd
- 轮次：**修复产生新 SHA 后的完整重验**（覆盖刷新本目录 evidence，替代旧 8396dc9e 轮次）

## PR Head SHA（逐字节）

```
git rev-parse HEAD = dbf73df93c0635d364ca98f6100c9c5183809414
```

被测 Head SHA 为 `dbf73df93c0635d364ca98f6100c9c5183809414`，已用 `git -C <workspace> rev-parse HEAD` 逐字节核对相等。以下全部测试均在同一 HEAD（工作树未改动源码）上执行。

### 与旧轮次的关系

旧证据针对 `8396dc9e986ccda09bf62b1b135c59e31b3fecfe`（旧 SHA）。该轮次之后 SEC 修复（probe 子进程继承密钥泄露）产生新 commit，Head 前进到 `dbf73df93c0635d364ca98f6100c9c5183809414`。旧 8396dc9e 证据已过期，本轮**在 e2e/output/ 原位覆盖刷新**为 dbf73df9 的完整重跑结果；不新增平行目录。新增内容：clippy 全工作区 `env_clear` 修复校验、inherited_secrets 定向回归、adapters lib 由 36→37（新增 inherited_secrets 测试）。

## 1. macos_host_matrix / os_version_architecture

| 项 | 值 |
| --- | --- |
| OS | macOS 26.6.2 (Build 25G83)，`sw_vers` |
| 架构 | x86_64，`uname -m`（Intel Mac） |
| rustc | rustc 1.98.1 (48a229cea 2026-09-01) |
| cargo | cargo 1.98.1 (797e8a9bc 2026-08-05) |
| HEAD SHA | dbf73df93c0635d364ca98f6100c9c5183809414 |
| 证据文件 | e2e/output/g-e2e-host-info.txt |

结论：满足 `os_version_architecture` / `macos_host_matrix` evidence_requirement（真实 macOS 主机）。

## 2. 全量测试执行

| 命令 | Exit Code | 测试统计 |
| --- | --- | --- |
| `cargo test -p maestro-adapters -- --test-threads=4` | 0 | lib 37 passed / 0 failed（3.18s）；integration 7 passed / 0 failed（2.91s）；doc-tests 0。合计 44 全过 |
| `cargo test -p maestro-daemon` | 0 | lib 55 passed / 0 failed（3.09s）；integration（discovery_providers）6 passed / 0 failed（0.08s）；doc-tests 0。合计 61 全过 |
| `cargo clippy --workspace --all-targets -- -D warnings` | 0 | 全工作区（maestro-adapters、maestro-daemon 等）无 warning，`Finished dev profile` |

证据文件：e2e/output/g-e2e-adapters-full.txt、e2e/output/g-e2e-daemon.txt、e2e/output/g-e2e-clippy.txt

## 3. shell_free_probe_proof

### 3.1 代码层（引用行号）

`src-tauri/crates/maestro-adapters/src/scanner/probe.rs`：

- L6：模块文档明确 "std::process::Command::new(executable).args(&args). There is no code..."。
- L45–L46：`let mut command = Command::new(&request.executable); command.args(&request.args);` — 子进程永远由 `std::process::Command::new(executable).args(&args)` 构造，参数走 argv 数组，不存在任何拼接命令行字符串的代码路径（word splitting / shell 元字符不可达）。
- L37、L47：`ENV_WHITELIST = ["PATH","HOME","LANG","LC_ALL","TMPDIR"]` + `command.env_clear();` — 先清空继承环境再按白名单注入，杜绝密钥/代理 token 泄露（本轮 SEC 修复点）。
- L60–L63：stdin 置 null，stdout/stderr 重定向到临时文件。
- L65–L72：spawn 失败仅返回该候选 `Failed`（单候选隔离）。
- L74–L88：固定 timeout 轮询，超时 `kill` + `wait`，强收敛。

### 3.2 真实主机夹具

夹具脚本 `/tmp/m1-e2e-dir/a-style-saved-cli`（0o755）：

```sh
#!/bin/sh
printf '%s' "$1"
```

本轮真实主机执行：传 `'hello world'` → 原样输出 `hello world`；传 `"it's a quoted arg"` → 原样输出，无 shell 语义破坏。证据：e2e/output/g-e2e-known-dirs-real.txt（§fixture script）。

### 3.3 集成测试真实 spawn 验证

`cargo test -p maestro-adapters ac02 -- --nocapture` → exit 0，
`tc_i1_1_007_ac02_no_shell_semantics_even_with_spaces_and_quotes ... ok`（scanner_integration.rs）。

该测试在含空格与单引号的目录 `maestro 007 'quoted'` 中创建真实可执行脚本，probe 参数含 shell 元字符 `it's a "quoted" arg; rm -rf / & $(echo injected) | pipe`，断言：

1. `ProbeOutcome::Exited` 且 `exit_code == Some(0)`（无 shell 报错——若走 shell 拼接，`$(echo injected)`、`|`、`&` 会被执行并产生语义错误）；
2. 子进程写回文件内容与 nasty 参数逐字节相等——参数数组原样到达子进程，从未被任何 shell 解释执行。

结论：shell-free 证据成立（代码引用 + 真实主机夹具 + 真实 spawn 集成测试）。证据文件：e2e/output/g-e2e-ac02-output.txt。

## 4. SEC 修复定向验证（本轮新增，针对新 SHA）

### 4.1 env_clear 继承密钥回归

`cargo test -p maestro-adapters inherited_secrets -- --nocapture` → exit 0，
`scanner::probe::tests::inherited_secrets_are_not_passed_to_the_probe ... ok`（probe.rs L329）。

该测试（probe.rs:329–346）设置 `MAESTRO_S103_SECRET=SHOULD-NOT-LEAK`，运行脚本 `printf '%s' "${MAESTRO_S103_SECRET:-}"`，断言 `output_summary.is_none()`——证明子进程未继承白名单外的环境变量，修复前会泄露。证据文件：e2e/output/g-e2e-inherited-secrets.txt。

### 4.2 ac02 shell-free（nasty 参数原样回传）

见 §3.3。`cargo test -p maestro-adapters ac02 -- --nocapture` exit 0，1 passed。证据文件：e2e/output/g-e2e-ac02-output.txt。

### 4.3 ac03 异步非阻塞

见 §6。`cargo test -p maestro-adapters ac03 -- --nocapture` exit 0，1 passed（0.78s）。证据文件：e2e/output/g-e2e-ac03-output.txt。

## 5. macOS known dirs 真实数据验证

- `cargo test -p maestro-adapters macos_declares -- --nocapture` → exit 0，
  `macos_declares_usr_local_and_homebrew ... ok`（known_dirs.rs 声明 macOS known dirs = `["/usr/local/bin", "/opt/homebrew/bin"]`）。证据文件：e2e/output/g-e2e-macos-declares.txt。
- 主机真实数据（e2e/output/g-e2e-known-dirs-real.txt，本轮刷新）：
  - `/usr/local/bin`：存在（root:wheel drwxr-xr-x），含 5 个可执行候选（含 symlink）：corepack、node、npm、npx、nrm。
  - `/opt/homebrew/bin`：**本主机不存在**（Intel x86_64 Mac，Homebrew 前缀是 /usr/local；/opt/homebrew 是 Apple Silicon 前缀）。

## 6. not_tested_declaration_when_host_missing

声明：在本 macOS 主机上，`/opt/homebrew/bin` **未做真实数据验证**（该目录在本主机不存在，无法验证其真实候选收集）。该缺失目录场景由既有单元测试覆盖安全行为：`scanner::path::tests::an_unreadable_directory_yields_nothing`（缺失/不可读目录产出空集，不报错）与 `scanner::known_dirs::tests::the_host_has_at_least_one_known_directory`（主机至少一个 known dir 存在即可——本主机由 /usr/local/bin 满足）。`/opt/homebrew/bin` 的真实数据验证须在 Apple Silicon 主机上补测。

## 7. Scanner 异步不阻塞（AC-03 主机证据）

`cargo test -p maestro-adapters ac03 -- --nocapture` → exit 0，
`tc_i1_1_007_ac03_probe_all_returns_immediately_and_progress_arrives_incrementally ... ok`（0.78s）。

该测试（scanner_integration.rs）在真实主机上：首个候选为 `sleep 30`（预算 400ms），断言 `probe_all` 在 100ms 内返回 handle，调用方以 `try_recv` 轮询进度从不阻塞，逐候选进度增量送达。证据文件：e2e/output/g-e2e-ac03-output.txt。

## 证据文件清单（本轮全部原位覆盖刷新）

| 文件 | 内容 |
| --- | --- |
| e2e/output/g-e2e-host-info.txt | sw_vers / uname -m / rustc / cargo --version / HEAD SHA |
| e2e/output/g-e2e-adapters-full.txt | cargo test -p maestro-adapters 全量输出（37 lib + 7 integration） |
| e2e/output/g-e2e-daemon.txt | cargo test -p maestro-daemon 全量输出（55 lib + 6 integration） |
| e2e/output/g-e2e-clippy.txt | cargo clippy --workspace --all-targets -- -D warnings 输出（本轮新增） |
| e2e/output/g-e2e-inherited-secrets.txt | env_clear 继承密钥回归测试输出（本轮新增） |
| e2e/output/g-e2e-ac02-output.txt | AC-02 shell-free 集成测试输出 |
| e2e/output/g-e2e-ac03-output.txt | AC-03 异步不阻塞集成测试输出 |
| e2e/output/g-e2e-macos-declares.txt | macos_declares known dirs 测试输出 |
| e2e/output/g-e2e-known-dirs-real.txt | 主机真实 known dirs 数据 + 夹具脚本执行输出 |

全部文件已逐字节验证为有效 UTF-8、无 U+FFFD、无无效字节；原始输出如有非 UTF-8 已用 `backslashreplace` 清洗。

## 总裁定

| evidence_requirement | 结论 |
| --- | --- |
| macos_host_matrix | PASS（macOS 26.6.2 / x86_64 / rustc 1.98.1，真实主机，新 SHA dbf73df9） |
| os_version_architecture | PASS |
| shell_free_probe_proof | PASS（probe.rs L45–L46 无 shell 代码路径 + ac02 集成测试真实 spawn + 主机夹具；L47 env_clear SEC 修复生效） |
| not_tested_declaration_when_host_missing | PASS（/opt/homebrew/bin 本主机缺失，已如实声明未测，缺失场景由单元测试覆盖） |

无 ERROR；全部 6 条命令 exit code 0（adapters 全量、daemon 全量、clippy、inherited_secrets、ac02、ac03），另 macos_declares exit 0。
