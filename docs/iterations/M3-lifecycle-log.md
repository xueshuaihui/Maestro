# docs/ lifecycle operation log

## 2026-12-22T14:55:15.445714+00:00 · docs/ lifecycle cleanup (Option A)

- 触发：项目负责人确认选项 A（保留全部操作记录、任务卡与用例库）
- 机制：`scripts/docs_lifecycle.py`（三态 ACTIVE/COMPLETED/ARCHIVED + 白名单清理）
- 清理范围：spikes 非 evidence/adr 运行产物 + iterations 历史二进制（清单哈希 `e3b0c44298fc1c14`）
- 删除文件数：0；释放：0 bytes (0.00 MB)
- 索引同步：`docs/SHA256SUMS.txt` 移除 0 行；`docs/FILE_INDEX.txt` 移除 0 行
- 保留清单：spikes evidence/adr、tasks.yaml 与全部任务卡、iterations/*-session.md 与全部文本结论、cases/、contracts/、CHANGELOG.md、evidence/
- 可复核清单：`docs/iterations/M3-lifecycle-plan.txt`
- 守卫复验：见文末同次记录或当次终端输出
- 守卫明细：
  - PASS case_lint --strict: PASS: 0 error(s), 4 warning(s)
  - PASS test_i0_1_evidence: PASS I0.1 evidence gate (D-10/D-14): eight dependency packages PASS/UNSUPPORTED, TASK-I0.1-008 PASS with all client scenarios PASS, ADR sign-off present
  - FAIL test_document_contracts:  - broken local link: docs/iterations/i1.1/TASK-I1.1-001/evidence/runs/VERIF-I1.1-001-01/README.md -> screens/04-platform-limitations.png
  - PASS test_case_library: PASS: case library guards green
  - PASS sha256sum -c SHA256SUMS.txt: iterations/M3-lifecycle-log.md: OK

## 2026-12-22T14:56:39.234367+00:00 · docs/ lifecycle cleanup (Option A)

- 触发：项目负责人确认选项 A（保留全部操作记录、任务卡与用例库）
- 机制：`scripts/docs_lifecycle.py`（三态 ACTIVE/COMPLETED/ARCHIVED + 白名单清理）
- 清理范围：spikes 非 evidence/adr 运行产物 + iterations 历史二进制（清单哈希 `aac5df017b293187`）
- 删除文件数：11761（原清单 11765，其中 4 张被 PCR/README 本地链接引用的证据截图已保留）；释放：1467584780 bytes (1467.58 MB)
- 索引同步：`docs/SHA256SUMS.txt` 移除 0 行；`docs/FILE_INDEX.txt` 移除 47 行
- 保留清单：spikes evidence/adr、tasks.yaml 与全部任务卡、iterations/*-session.md 与全部文本结论、cases/、contracts/、CHANGELOG.md、evidence/
- 可复核清单：`docs/iterations/M3-lifecycle-plan.txt`
- 守卫复验：见文末同次记录或当次终端输出
- 守卫明细：
  - PASS case_lint --strict: PASS: 0 error(s), 4 warning(s)
  - PASS test_i0_1_evidence: PASS I0.1 evidence gate (D-10/D-14): eight dependency packages PASS/UNSUPPORTED, TASK-I0.1-008 PASS with all client scenarios PASS, ADR sign-off present
  - PASS test_document_contracts: PASS: document contracts, traceability, task graph, page map, local links and prototype syntax
  - PASS test_case_library: PASS: case library guards green
  - PASS sha256sum -c SHA256SUMS.txt: iterations/M3-lifecycle-log.md: OK
