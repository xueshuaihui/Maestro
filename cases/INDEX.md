# 用例库索引（PROC-002）

> 本文件由 `scripts/case_lint.py --write` 生成，请勿手工编辑。

- 用例簇：4
- 场景：20
- 需求覆盖：10/91（未覆盖 81）
- 自动化分层：{'client': 2, 'integration': 16, 'contract': 2}
- 场景类型：{'happy': 7, 'boundary': 5, 'recovery': 5, 'state': 1, 'permission': 1, 'nfr': 1}
- 状态：{'red': 20}

## 用例簇

| 簇 | 标题 | 域 | 页面 | 层级 | 场景数 | 需求 |
| --- | --- | --- | --- | --- | --- | --- |
| TC-001 | 冷启动自动扫描与不阻塞主窗口 | startup | P00 | B | 5 | PRD-CLI-001, PRD-CLI-008 |
| TC-002 | 多来源发现、开放式签名与四类资源分类 | startup | P00 | B | 5 | PRD-CLI-002, PRD-CLI-003, PRD-CLI-004 |
| TC-003 | 五态分离与不可执行客户端如实呈现 | startup | P00 | B | 5 | PRD-CLI-009, PRD-CLI-010 |
| TC-004 | Registry 持久化与扫描后的可执行操作集 | startup | P00 | B | 5 | PRD-CLI-005, PRD-CLI-006, PRD-CLI-007 |

## 页面覆盖

| 页面 | 场景 | 状态探针 | 主流程 | 异常 |
| --- | --- | --- | --- | --- |
| P00 | 20 | 1 | 7 | 5 |
| P01 | 0 | 0 | 0 | 0 |
| P02 | 0 | 0 | 0 | 0 |
| P03 | 0 | 0 | 0 | 0 |
| P04 | 0 | 0 | 0 | 0 |
| P05 | 0 | 0 | 0 | 0 |
| P06 | 0 | 0 | 0 | 0 |
| P07 | 0 | 0 | 0 | 0 |
| P08 | 0 | 0 | 0 | 0 |
| P09 | 0 | 0 | 0 | 0 |
| P10 | 0 | 0 | 0 | 0 |
| P11 | 0 | 0 | 0 | 0 |
| P12 | 0 | 0 | 0 | 0 |
| P13 | 0 | 0 | 0 | 0 |
| P14 | 0 | 0 | 0 | 0 |
| P15 | 0 | 0 | 0 | 0 |
| P16 | 0 | 0 | 0 | 0 |
| P17 | 0 | 0 | 0 | 0 |
| P18 | 0 | 0 | 0 | 0 |
| P19 | 0 | 0 | 0 | 0 |
| P20 | 0 | 0 | 0 | 0 |
| P21 | 0 | 0 | 0 | 0 |
| P22 | 0 | 0 | 0 | 0 |
| P23 | 0 | 0 | 0 | 0 |
| P24 | 0 | 0 | 0 | 0 |
| P25 | 0 | 0 | 0 | 0 |
| P26 | 0 | 0 | 0 | 0 |
| P27 | 0 | 0 | 0 | 0 |
| P28 | 0 | 0 | 0 | 0 |
| P29 | 0 | 0 | 0 | 0 |

## 未覆盖需求

- FR-ACP-001
- FR-ACP-002
- FR-ACP-003
- FR-ACP-004
- FR-ASSET-001
- FR-ASSET-002
- FR-CONTEXT-001
- FR-DECISION-001
- FR-EXPORT-001
- FR-ISSUE-001
- FR-KNOWLEDGE-001
- FR-LOG-001
- FR-LOG-002
- FR-UI-ASSET-001
- FR-UI-LOG-001
- NFR-DATA-001
- NFR-MAINT-001
- NFR-OBS-001
- NFR-OBS-003
- NFR-PERF-001
- NFR-PERF-002
- NFR-PRIV-001
- NFR-PRIVACY-001
- NFR-REL-001
- NFR-REL-002
- NFR-SEC-001
- NFR-SEC-002
- NFR-SEC-003
- PRD-APR-001
- PRD-ART-001
- PRD-ASG-001
- PRD-ASG-002
- PRD-DEV-001
- PRD-DEV-002
- PRD-DEV-003
- PRD-DEV-004
- PRD-DEV-005
- PRD-DEV-006
- PRD-DEV-007
- PRD-DSP-001
- PRD-DSP-002
- PRD-EMP-001
- PRD-EVT-001
- PRD-HO-001
- PRD-NOT-001
- PRD-NOT-002
- PRD-NOT-003
- PRD-OBS-001
- PRD-OBS-002
- PRD-PLAN-001
- PRD-PLAN-002
- PRD-PROJ-001
- PRD-PROJ-002
- PRD-QA-001
- PRD-QA-002
- PRD-REC-001
- PRD-REC-002
- PRD-REC-003
- PRD-REC-004
- PRD-REWORK-001
- PRD-REWORK-002
- PRD-REWORK-003
- PRD-ROLE-001
- PRD-RUN-001
- PRD-RUN-002
- PRD-SES-001
- PRD-SES-002
- PRD-SES-003
- PRD-TEAM-001
- PRD-TEAM-002
- PRD-UI-001
- PRD-UI-002
- PRD-UI-003
- PRD-UI-004
- PRD-UI-005
- PRD-WF-001
- PRD-WF-002
- PRD-WF-003
- PRD-WI-001
- PRD-WI-002
- PRD-WI-003
