# PCR-I1.1-010-002 — checksum manifest 写范围补齐（D2，自主裁定）

| 属性 | 值 |
|---|---|
| 决策 ID | PCR-I1.1-010-002 / RULE-010-002 |
| 基线 | `origin/main@ff0a534f3f61b71cb169a8958040cb01b829ab18`；PR #88 head `008ca114163b5dbe15d274f234ca5e067446c4be` |
| 裁定者 | 独立 Architect / Tech Lead（只读；用户 2026-12-12 授权） |
| Brief | `/tmp/maestro-decision/TASK-I1.1-010-SUMS-20261212/` |

## 裁定

采纳方案 A：以独立 D2 state PR 给 `TASK-I1.1-010` 追加 `docs/SHA256SUMS.txt` 写范围，并在任务卡镜像、重冻 D-9 hash、同步冻结计划与 manifest。拒绝把 CI 必需的 checksum 改动当作“process-owned 例外”（会削弱 CR 的 diff⊆scope 判据），也拒绝回退后再补（claim 已生效且 CI 硬门禁要求 manifest 与功能 PR 同步）。

## 目标需求不变

AC-01/AC-02、两条冻结客户端场景、契约 1.6.0、六类 Gate、CI workflow 与所有 guard 逐字不变；仅追加审计所需的 manifest 写范围。按最终卡片 blob 重冻 `task_spec_sha256 = 0312b12a5d51d5db3415a8d15037e7d91a03e9f9e7adcf9fcbd3a660f96ae0f0`；claim_id/epoch/base_sha 不变。

## 后续义务

功能分支 rebase 到本 state PR 合并后的 main；保留两处 docs SHA256SUMS 行更新；修复 CR F-02（`isCausationId()` 收紧 + Diagnostics 渲染前脱敏）与 F-03（bearer 全量脱敏）后，在新 Head SHA 上重跑完整六门。
