# TASK-I0.1-007 — Git Worktree 与 Host 权限边界 Spike

Rust 薄执行器 `worktree-spike`（lib + bin），在一次性临时仓库里真实验证 git
worktree 行为（AC-01/TC-017）、路径守卫与 git 冲突拒绝（AC-02/TC-036/TC-030），
并对 DSH ACP Host 产出诚实的 enforcement matrix（AC-03，docs/11 §5 四级分类）。

## 依赖

- Windows 10 x64（机 B 实测环境：Windows 10.0.26200 x86_64）
- Rust stable（rustc/cargo 1.100.1，x86_64-pc-windows-msvc）
- Git（定位顺序：`--git` 显式 flag → `C:\Program Files\Git\cmd\git.exe` → PATH；实测 2.56.1.windows.2）
- （仅 AC-03 场景）WorkBuddy 内嵌 Node + 全局包 `@deepseek-ai/dsh`（定位顺序同
  TASK-I0.1-003 实测事实：`~/.workbuddy/binaries/node/versions/<最高版>/node.exe`；
  失败显式 `available=false + error_code=DSH_NOT_FOUND`，不伪造）
- Python 3.13（仅用于仓库级测试与真空模拟）

## 构建

```bash
cargo build --release --manifest-path docs/spikes/i0.1/TASK-I0.1-007/Cargo.toml
# 产物：docs/spikes/i0.1/TASK-I0.1-007/target/release/worktree-spike.exe
```

构建绑定校验（git_sha 必须等于当前 HEAD）：

```bash
./target/release/worktree-spike.exe --print-build-info
# {"product":"worktree-spike",...,"git_sha":"<HEAD>",...}
```

## 命令

```text
worktree-spike --print-build-info
worktree-spike verify --scenario <worktree-parallel-paths|dangerous-path-rejection|host-enforcement-matrix>
                      [--git <git.exe>] [--node <node.exe>] [--dsh-bin <bin.js>]
worktree-spike record [--git ...] [--node ...] [--dsh-bin ...]
```

- `verify`：只读（临时目录仅在 `%TEMP%\maestro-i0.1-007-*`，结束清理），stdout 恰一行
  NDJSON（`ok` + 逐条 `assertions`），exit 0 = 全部断言通过；exit 1 = 断言失败或
  前置缺失（`GIT_NOT_FOUND` / `DSH_NOT_FOUND`）；exit 2 = 用法错误。
- `record`：重新执行真实探测并刷新 `fixtures/worktree-behavior.json` 与
  `fixtures/host-enforcement-matrix.json`（无密钥、无 env dump、无 git_sha 自引用）。

## 复现步骤

1. 构建 release（见上），确认 `--print-build-info` 的 git_sha 与 PR head 一致。
2. 三个场景各跑一次并记录 exit code：

```bash
cd docs/spikes/i0.1/TASK-I0.1-007
./target/release/worktree-spike.exe verify --scenario worktree-parallel-paths      # 期望 exit 0（<2s）
./target/release/worktree-spike.exe verify --scenario dangerous-path-rejection     # 期望 exit 0（<2s）
./target/release/worktree-spike.exe verify --scenario host-enforcement-matrix      # 期望 exit 0（~3.7s，内部 deadline 4.8s）
```

预期输出（单行 NDJSON，节选）：

- 场景 1：`ok=true`，12 条断言全过（`parallel-paths-distinct`、
  `parallel-writes-committed`、`dirty-worktree-remove-refused-by-git`、
  `removed-path-reusable` 等）。
- 场景 2：`ok=true`，R1..R9 守卫拒绝矩阵（每条 `rejected_by=guard` + 冻结
  `GUARD_*` 码）+ G2 git 同分支二次检出 exit 128（stderr 含 `already used by
  worktree`）+ G3 重复 `-b` 被拒。
- 场景 3：`ok=true`，握手成功（agent=deepseek-harness-acp、protocolVersion=1）、
  `agent-capabilities-match-frozen-declared=true`、matrix 17 条
  （每条 k/v/e 三元组）；全部 session 依赖能力 `unknown` + `not_measured`
  原因；仅 `process.cwd_acceptance`、`transport.stdio_separation`、
  `worktree_safe` 为 true。

3. 真空环境复跑（Harness env_clear 等效模拟）：

```bash
python -c "import subprocess; exe='target/release/worktree-spike.exe'; \
  [print(s, subprocess.run([exe,'verify','--scenario',s], env={}, capture_output=True).returncode) \
   for s in ['worktree-parallel-paths','dangerous-path-rejection','host-enforcement-matrix']]"
# 期望三行 exit code 全为 0
```

4. 测试与静态检查：

```bash
cargo test --manifest-path docs/spikes/i0.1/TASK-I0.1-007/Cargo.toml        # 期望 exit 0
cargo clippy --manifest-path docs/spikes/i0.1/TASK-I0.1-007/Cargo.toml --all-targets -- -D warnings  # 期望 exit 0
cd <repo>/docs && python tests/test_doc_encoding.py                        # 期望 exit 0
cd <repo>/docs && python tests/test_agent_orchestration_contracts.py       # 期望 exit 0
```

5. （可选）刷新 fixtures：`worktree-spike.exe record`（真实探测，~10s）。

## 关键设计约束（复现时必须保持）

- **git 调用**：全部固定 executable + 参数数组（`gitx::run_git`），无 shell 字符串拼接
  （docs/30 §30）；子进程配置隔离（临时 HOME + `GIT_CONFIG_NOSYSTEM=1` + 空
  `GIT_CONFIG_GLOBAL/SYSTEM`），不继承宿主 `safe.directory=*`（R-2）。
- **真空自补**：exe 最早处 `GetSystemDirectoryW` 补 SystemRoot/windir，
  `SHGetFolderPathW` 补 USERPROFILE/LOCALAPPDATA/APPDATA（002/003 env_clear 教训）。
- **守卫先行**：UNC / 跨卷 / `..` 请求在一切文件系统访问之前由纯字符串检查拒绝
  （R-4：绝不打开 UNC 或异卷路径）。
- **诚实分类**：需要真实认证会话的能力一律 `unknown` +
  `evidence_source=not_measured_no_authenticated_session` + 原因；声明但未实测 =
  best_effort，未声明且未实测 = unsupported（禁止编造）。
- **超时**：DSH 单实例内部 deadline 4.8s（Harness 操作硬超时 5s），超时 kill 并输出
  `timed_out=true`，绝不悬挂。

## 文件清单

- `Cargo.toml` / `build.rs`（linked worktree gitdir 解析 + bake git_sha）
- `src/main.rs`（入口 + env 自补）、`src/lib.rs`、`src/util.rs`、`src/gitx.rs`、
  `src/guard.rs`、`src/worktree.rs`、`src/host.rs`、`src/verify.rs`
- `fixtures/worktree-behavior.json`、`fixtures/host-enforcement-matrix.json`（record 生成）
- `tests/integration_test.rs`（TC-017/030/036 真实 git）+ 各模块 `#[cfg(test)]`
- `adapter.json`、`client-scenario.yaml`、`TASK-EXECUTION-PLAN.yaml`
- `evidence/environment.json`、`evidence/result.json`（NOT_TESTED 初始态）、
  `evidence/SUMMARY.md`
