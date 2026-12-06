# TASK-I0.1-008 — I0.1 结论汇总 ADR 与可复现验证包

本目录是 I0.1 的收口工件：把 TASK-I0.1-001/002/003/004/005/006/007/009 的真实证据汇总成
可核查的结论矩阵与 ADR-008，并给出可复现的核对步骤。

**当前状态：`NOT_TESTED`。** 客户端 Gate（`CLIENT-TASK-I0.1-008-01..03`）尚未由独立
`client_operation_verifier` 在真实 Harness 中执行，因此本任务不得判 PASS，`python tests/test_i0_1_evidence.py`
在当前 Head 上预期 **exit 1**。这是诚实状态，不是缺陷：把它改绿的唯一合法方式是完成客户端
验证并在新 Head SHA 归档证据后更新 `evidence/result.json`。

## 1. 文件地图

| 路径 | 作用 |
|---|---|
| `TASK-EXECUTION-PLAN.yaml` | Planner 冻结的 Schema V2 执行计划（4 个 WP、六类 Gate、3 条客户端场景） |
| `client-scenario.yaml` | 冻结的 3 条客户端场景（AC-01/02/03 一一映射） |
| `adapter.json` | Harness adapter 描述符：2 个 `read_text_file` 操作（`conclusions-matrix`、`adr-signoff`） |
| `fixtures/conclusions-matrix.json` | 24 条能力条目 + RISK-001..RISK-015 + 6 条 I1.1 入口条件（`draft=false`，已按真实证据核对） |
| `adr/ADR-008-i0.1-conclusions.md` | 八项结论汇总、Unknown/Unsupported 回退、I1.1 入口条件、签署段（`APPROVED` + `2026-12-06` + 正式签字位待补） |
| `evidence/result.json` | 本任务证据（`status=NOT_TESTED`，`client_scenarios` 三条均 `NOT_TESTED`） |
| `evidence/summary.md` | 问题/方法/结果/限制（结论分布与 Unknown 清单） |
| `evidence/environment.json` | 机 A OS/arch、python/rust 版本、两个 Harness 构建身份；无秘密 |
| `scripts/check_conclusions_matrix.py` | 结论矩阵机器自检（无升格 / evidence_ref 存在 / RISK 全覆盖 / 入口条件非空 / 计数复算） |

## 2. 复现前提

- 仓库根：`/Users/xuesh/www/Maestro`；文档包根 `docs/`（`tests/` 的 `ROOT` 即 `docs/`）。
- macOS 26.6.2 x86_64（Intel），Python 3.13.12 + PyYAML 6.0.4 + jsonschema 4.26.0；
  rustc/cargo 1.98.1（只在需要重建 Harness 时用到）。
- 001 Harness 已安装：`~/Applications/Maestro Spike Harness I0.1-001.app`
  （bundle `com.maestro.spike.i0.1-001` v0.1.0，build git_sha `b542feb`）。
- 8 项依赖的 `evidence/result.json` 已在仓库中（本任务只读，不修改）。

## 3. 核对步骤（实现者/CR/QA 可复现）

```bash
# 3.1 结论矩阵机器自检（应 exit 0）
cd docs
python3 spikes/i0.1/TASK-I0.1-008/scripts/check_conclusions_matrix.py

# 3.2 本任务卡片固定命令（实现阶段预期 exit 1：只剩 008 result 与三条场景必须 PASS）
python3 tests/test_i0_1_evidence.py; echo "exit=$?"

# 3.3 文档契约守卫（预期 9/10 exit 0；test_project_launch_gates 因本机未跟踪的
#     docs/.maestro/local-worker.yaml 失败，属已知机 A 豁免，不得删除该文件）
for t in test_task_readiness test_main_branch_claim_protocol test_client_validation_contracts \
         test_doc_encoding test_hosting_profile test_bootstrap_assignments \
         test_agent_orchestration_contracts test_schema_invariants \
         test_git_collaboration_contract test_project_launch_gates; do
  python3 "tests/$t.py" >/dev/null 2>&1; echo "$t exit=$?"
done

# 3.4 写入边界检查（应全部为空：无 contracts/migrations/tasks/001 源码改动）
cd ..
git diff --stat origin/main -- docs/migrations docs/contracts docs/tasks docs/spikes/i0.1/TASK-I0.1-001

# 3.5 关键诚实断言（人工抽检，应全部成立）
grep -c "APPROVED" docs/spikes/i0.1/TASK-I0.1-008/adr/ADR-008-i0.1-conclusions.md
grep -c "2026-12-06"  docs/spikes/i0.1/TASK-I0.1-008/adr/ADR-008-i0.1-conclusions.md
grep -c "正式签字位：待人工补签" docs/spikes/i0.1/TASK-I0.1-008/adr/ADR-008-i0.1-conclusions.md
```

逐条核对矩阵时，请把每条 `conclusion` 与其 `evidence_ref` 指向的文件对照：

```bash
cd docs
python3 - <<'PY'
import json, pathlib
m = json.load(open('spikes/i0.1/TASK-I0.1-008/fixtures/conclusions-matrix.json'))
for e in m['entries'] + m['risk_register']:
    ref = e['evidence_ref'].split('#')[0]
    print(('OK  ' if pathlib.Path(ref).is_file() else 'MISS'), e.get('id') or e.get('risk_id'), e['conclusion'], ref)
PY
```

## 4. 用 001 Harness 做独立客户端验证（client_operation_verifier）

本任务**不得**由实现者自测、CLI-only、截图审阅或 Mock 代替。独立验证者步骤：

1. 从 `~/Applications` 启动 `Maestro Spike Harness I0.1-001.app`（首次启动可能被 Gatekeeper 拦截，
   需在 系统设置 → 隐私与安全性 中人工放行；该路径本身是 001 的 `NOT_TESTED` 项，放行时请截图）。
2. `Scenario Loader` → 设置 **spike root** 为 `<repo>/docs/spikes/i0.1`，点 `Rescan`：
   Harness 应发现 `TASK-I0.1-008/adapter.json`（label 40 / description 200 字符，2 个 `read_text_file` 操作）。
3. `Choose manifest…` → 选择 `<repo>/docs/spikes/i0.1/TASK-I0.1-008/client-scenario.yaml`：
   必须恰有 3 行，ID 为 `CLIENT-TASK-I0.1-008-01..03`，`acceptance_ref` 依次 `AC-01/AC-02/AC-03`。
4. 逐条 `Run`：
   - **01（AC-01）**：读 `conclusions-matrix` → 核对 24 条能力条目、RISK-001..RISK-015 全覆盖、
     Unknown/Unsupported 均有 fallback、evidence_ref 指向真实文件；再打开 ADR-008 对照一致。
   - **02（AC-02）**：检索所有 `Supported`/`PASS` 条目并逐一回溯源证据；确认 005 仍是 1/3/7、
     006 仍是 0/0/3、007 权限类仍 Unknown、009 macOS 回归仍 `UNSUPPORTED`；任何升格即 FAIL。
   - **03（AC-03）**：读 `adr-signoff` → 核对 I1.1 入口条件 6 条与矩阵一致、签署段含
     `APPROVED`/`2026-12-06`/签署角色，并确认"正式签字位：待人工补签"字样保留。
5. 归档到 `evidence/runs/<verifier>/CLIENT-TASK-I0.1-008-0x/`：`expected`/`actual`/`pass_fail`、
   `tested_commit_sha`（必须逐字等于 PR Head SHA）、`client_build_id`（`com.maestro.spike.i0.1-001` v0.1.0）、
   OS/arch/runtime、tester session + 时间戳、截图或录屏、脱敏日志（含 `correlation_id`，无密钥、无明文用户主目录）。
6. 结束后把 `evidence/result.json` 的 `status` 与三条 `client_scenarios.status` 按真实 verdict 更新，
   并重跑 `python tests/test_i0_1_evidence.py`（此时才应 exit 0）。任何修复产生新 Head SHA 后，
   旧证据全部失效，必须全量重跑六类 Gate。

## 5. 诚实纪律（任何一轮验证都适用）

- 不得把 `Unknown`、`NOT_OBSERVED`、`NOT_MEASURED`、`NOT_TESTED`、`-32000`、`-32601`、`-32602`、`-32603`
  写成 `Supported`/`PASS`。
- 任务级 `PASS` 只表示验证闭环完成，不提升任何能力条目。
- 不得虚构人工签名、未观测事件或未执行的验证；ADR 的正式签字位必须由 Tech Lead / Product 人工补签。
- 不得为使门禁变绿而修改 `evidence/result.json` 的状态。
