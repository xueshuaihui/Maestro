/**
 * GENERATED FILE — do not edit by hand.
 *
 * Produced by `scripts/gen_builtin_workflow_ui_data.py` from
 * `data/builtin-workflows/v1.0.0.json`. It is the read-only handbook reference
 * rendered by the P11 gate/escalation workbench (gates, checks, evidence paths,
 * human signature item, H1–H17 escalation sheets, capabilities and metrics).
 *
 * The frontend drift test fails when this catalog and the asset disagree; run
 * `python scripts/gen_builtin_workflow_ui_data.py` to regenerate.
 */

export interface BuiltinWorkflowCatalogNode {
  readonly node_key: string;
  readonly title: string;
  readonly node_type: string;
  readonly required_role_version_id: string;
  readonly stage: string;
  readonly gate_id: string | null;
  readonly stage_card_id: string | null;
}

export interface BuiltinWorkflowCatalogGateOptions {
  readonly optional?: boolean;
  readonly croppable?: boolean;
}

export interface BuiltinWorkflowCatalogWorkflow {
  readonly workflow_key: string;
  readonly name: string;
  readonly short_name: string;
  readonly trigger: string;
  readonly description: string;
  readonly default_level: string;
  readonly gates: readonly string[];
  readonly gate_options: Readonly<Record<string, BuiltinWorkflowCatalogGateOptions>>;
  readonly nodes: readonly BuiltinWorkflowCatalogNode[];
}

export interface BuiltinWorkflowCatalogGate {
  readonly gate_id: string;
  readonly name: string;
  readonly flows: readonly string[];
  readonly stage: string;
  readonly check_count: number;
  readonly checks: readonly string[];
}

export interface BuiltinWorkflowCatalogCheck {
  readonly id: string;
  readonly gate_id: string;
  readonly title: string;
  readonly automation: string;
  readonly expression: string;
  readonly evidence: string;
  readonly failure_action: string;
  readonly rule_ref: string | null;
  readonly veto_ref: string | null;
  readonly rework_step: string | null;
}

export interface BuiltinWorkflowCatalogVetoItem {
  readonly key: string;
  readonly text: string;
  readonly trigger: string;
  readonly trigger_checks: readonly string[];
}

export interface BuiltinWorkflowCatalogVeto {
  readonly gate_id: string;
  readonly id: string;
  readonly items: readonly BuiltinWorkflowCatalogVetoItem[];
}

export interface BuiltinWorkflowCatalogEscalation {
  readonly id: string;
  readonly title: string;
  readonly trigger: string;
  readonly target: string;
  readonly deadline_hours: number;
  readonly timeout_default: string;
  readonly stops_downstream: boolean;
  readonly refs: readonly string[];
}

export interface BuiltinWorkflowCatalogCapability {
  readonly key: string;
  readonly name: string;
  readonly evidence: string;
  readonly if_missing: Readonly<Record<string, unknown>>;
}

export interface BuiltinWorkflowCatalogMetric {
  readonly id: string;
  readonly key: string;
  readonly name: string;
  readonly formula: string;
  readonly target: string;
  readonly source: string;
}

export interface BuiltinWorkflowCatalogRule {
  readonly id: string;
  readonly name: string;
  readonly definition: string;
  readonly expression: string;
}

export interface BuiltinWorkflowCatalogFailureAction {
  readonly code: string;
  readonly name: string;
  readonly description: string;
  readonly counts_attempt: boolean;
  readonly stops_downstream: boolean;
}

export interface BuiltinWorkflowCatalogHandbook {
  readonly name: string;
  readonly edition: string;
  readonly version: string;
  readonly baseline_note: string;
}

export interface BuiltinWorkflowCatalog {
  readonly bundle_version: string;
  readonly handbook: BuiltinWorkflowCatalogHandbook;
  readonly workflows: readonly BuiltinWorkflowCatalogWorkflow[];
  readonly gates: readonly BuiltinWorkflowCatalogGate[];
  readonly checks: readonly BuiltinWorkflowCatalogCheck[];
  readonly vetoes: readonly BuiltinWorkflowCatalogVeto[];
  readonly escalations: readonly BuiltinWorkflowCatalogEscalation[];
  readonly capabilities: readonly BuiltinWorkflowCatalogCapability[];
  readonly metrics: readonly BuiltinWorkflowCatalogMetric[];
  readonly rules: readonly BuiltinWorkflowCatalogRule[];
  readonly failure_actions: readonly BuiltinWorkflowCatalogFailureAction[];
}

export const BUILTIN_WORKFLOW_CATALOG: BuiltinWorkflowCatalog = {
  "bundle_version": "1.0.0",
  "handbook": {
    "name": "研发工作流程手册 · Agent 执行版",
    "edition": "v2.0",
    "version": "2.0",
    "baseline_note": "手册原文未随仓库分发；本资产为按 cases/workflow/TC-132..TC-139 红线与 docs/08、docs/25、docs/26 规则重构的机器可读基线，逐项预期见 expected-manifest.yaml。"
  },
  "workflows": [
    {
      "workflow_key": "a_requirement_driven",
      "name": "A 需求驱动流程",
      "short_name": "需求驱动",
      "trigger": "新需求、新功能或明确改动诉求进入研发队列",
      "description": "从需求准入到发布后验收与复盘的主流程：G1→G2→G3→G4→G5→G6→G7→G8。",
      "default_level": "L2",
      "gates": [
        "G1",
        "G2",
        "G3",
        "G4",
        "G5",
        "G6",
        "G7",
        "G8"
      ],
      "gate_options": {},
      "nodes": [
        {
          "node_key": "S1",
          "title": "S1 需求准入",
          "node_type": "agent_task",
          "required_role_version_id": "builtin:product_manager:v1",
          "stage": "S1",
          "gate_id": "G1",
          "stage_card_id": "SC-A-01"
        },
        {
          "node_key": "S2",
          "title": "S2 PRD 基线",
          "node_type": "agent_task",
          "required_role_version_id": "builtin:product_manager:v1",
          "stage": "S2",
          "gate_id": "G2",
          "stage_card_id": "SC-A-02"
        },
        {
          "node_key": "S3",
          "title": "S3 设计评审",
          "node_type": "agent_task",
          "required_role_version_id": "builtin:ui_ux_designer:v1",
          "stage": "S3",
          "gate_id": "G3",
          "stage_card_id": "SC-A-03"
        },
        {
          "node_key": "S4",
          "title": "S4 技术方案与契约",
          "node_type": "agent_task",
          "required_role_version_id": "builtin:backend_engineer:v1",
          "stage": "S4",
          "gate_id": "G4",
          "stage_card_id": "SC-A-04"
        },
        {
          "node_key": "S5-FE",
          "title": "S5 前端实现与自测",
          "node_type": "agent_task",
          "required_role_version_id": "builtin:frontend_engineer:v1",
          "stage": "S5",
          "gate_id": "G5",
          "stage_card_id": "SC-A-05"
        },
        {
          "node_key": "S5-BE",
          "title": "S5 后端实现与自测",
          "node_type": "agent_task",
          "required_role_version_id": "builtin:backend_engineer:v1",
          "stage": "S5",
          "gate_id": "G5",
          "stage_card_id": "SC-A-05"
        },
        {
          "node_key": "S5-INT",
          "title": "S5 集成验证",
          "node_type": "integration_task",
          "required_role_version_id": "builtin:backend_engineer:v1",
          "stage": "S5",
          "gate_id": "G5",
          "stage_card_id": "SC-A-05"
        },
        {
          "node_key": "S6",
          "title": "S6 测试验收",
          "node_type": "agent_task",
          "required_role_version_id": "builtin:qa_engineer:v1",
          "stage": "S6",
          "gate_id": "G6",
          "stage_card_id": "SC-A-06"
        },
        {
          "node_key": "S7",
          "title": "S7 发布审批与执行",
          "node_type": "approval",
          "required_role_version_id": "builtin:product_manager:v1",
          "stage": "S7",
          "gate_id": "G7",
          "stage_card_id": "SC-A-07"
        },
        {
          "node_key": "S8",
          "title": "S8 发布后验收与归档",
          "node_type": "agent_task",
          "required_role_version_id": "builtin:product_manager:v1",
          "stage": "S8",
          "gate_id": "G8",
          "stage_card_id": "SC-A-08"
        },
        {
          "node_key": "S9",
          "title": "S9 复盘",
          "node_type": "agent_task",
          "required_role_version_id": "builtin:data_analyst:v1",
          "stage": "S9",
          "gate_id": null,
          "stage_card_id": "SC-A-09"
        }
      ]
    },
    {
      "workflow_key": "b_case_driven",
      "name": "B 用例驱动流程",
      "short_name": "用例驱动",
      "trigger": "以用例基线驱动开发与验收，要求用例先行、冻结后可追溯",
      "description": "G1→G2c→(G3 可裁剪)→G4→G5(可选)→G6c→G7→G8；跳过整道 G5 时 G6c.C5 与 C6 逐字承接冒烟与双脚本判据。",
      "default_level": "L2",
      "gates": [
        "G1",
        "G2c",
        "G3",
        "G4",
        "G5",
        "G6c",
        "G7",
        "G8"
      ],
      "gate_options": {
        "G3": {
          "croppable": true
        },
        "G5": {
          "optional": true
        }
      },
      "nodes": [
        {
          "node_key": "S1",
          "title": "S1 需求准入",
          "node_type": "agent_task",
          "required_role_version_id": "builtin:product_manager:v1",
          "stage": "S1",
          "gate_id": "G1",
          "stage_card_id": "SC-B-01"
        },
        {
          "node_key": "S2",
          "title": "S2 用例基线",
          "node_type": "agent_task",
          "required_role_version_id": "builtin:qa_engineer:v1",
          "stage": "S2",
          "gate_id": "G2c",
          "stage_card_id": "SC-B-02"
        },
        {
          "node_key": "S3",
          "title": "S3 方案评审（可裁剪）",
          "node_type": "agent_task",
          "required_role_version_id": "builtin:ui_ux_designer:v1",
          "stage": "S3",
          "gate_id": "G3",
          "stage_card_id": "SC-B-03"
        },
        {
          "node_key": "S4",
          "title": "S4 技术方案与契约",
          "node_type": "agent_task",
          "required_role_version_id": "builtin:backend_engineer:v1",
          "stage": "S4",
          "gate_id": "G4",
          "stage_card_id": "SC-B-04"
        },
        {
          "node_key": "S5",
          "title": "S5 开发与自测（可选）",
          "node_type": "agent_task",
          "required_role_version_id": "builtin:frontend_engineer:v1",
          "stage": "S5",
          "gate_id": "G5",
          "stage_card_id": "SC-B-05"
        },
        {
          "node_key": "S6",
          "title": "S6 用例执行与验收",
          "node_type": "agent_task",
          "required_role_version_id": "builtin:qa_engineer:v1",
          "stage": "S6",
          "gate_id": "G6c",
          "stage_card_id": "SC-B-06"
        },
        {
          "node_key": "S7",
          "title": "S7 发布审批与执行",
          "node_type": "approval",
          "required_role_version_id": "builtin:product_manager:v1",
          "stage": "S7",
          "gate_id": "G7",
          "stage_card_id": "SC-B-07"
        },
        {
          "node_key": "S8",
          "title": "S8 发布后验收与归档",
          "node_type": "agent_task",
          "required_role_version_id": "builtin:product_manager:v1",
          "stage": "S8",
          "gate_id": "G8",
          "stage_card_id": "SC-B-08"
        }
      ]
    },
    {
      "workflow_key": "c_incident_driven",
      "name": "C 问题驱动流程",
      "short_name": "问题驱动",
      "trigger": "线上故障、事故与 S7 V4 紧急热修",
      "description": "I1 定级与止血→I2 修复验证→I3 RCA 与改进关闭；24h 内不出 RCA 视为 I3 fail。",
      "default_level": "L1",
      "gates": [
        "I1",
        "I2",
        "I3"
      ],
      "gate_options": {},
      "nodes": [
        {
          "node_key": "I1",
          "title": "I1 定级与止血",
          "node_type": "agent_task",
          "required_role_version_id": "builtin:technical_support:v1",
          "stage": "I1",
          "gate_id": "I1",
          "stage_card_id": "SC-C-01"
        },
        {
          "node_key": "I2",
          "title": "I2 修复与验证",
          "node_type": "agent_task",
          "required_role_version_id": "builtin:backend_engineer:v1",
          "stage": "I2",
          "gate_id": "I2",
          "stage_card_id": "SC-C-02"
        },
        {
          "node_key": "I3",
          "title": "I3 RCA 与改进关闭",
          "node_type": "agent_task",
          "required_role_version_id": "builtin:technical_support:v1",
          "stage": "I3",
          "gate_id": "I3",
          "stage_card_id": "SC-C-03"
        },
        {
          "node_key": "HR",
          "title": "I3 人工复核与关闭确认",
          "node_type": "approval",
          "required_role_version_id": "builtin:product_manager:v1",
          "stage": "I3",
          "gate_id": "I3",
          "stage_card_id": "SC-C-03"
        }
      ]
    },
    {
      "workflow_key": "d_compliance_debt_driven",
      "name": "D 合规与技术债流程",
      "short_name": "合规与技术债",
      "trigger": "trigger ∈ {regulation, audit, security_fix, platform_rule} 或 item.debt=true",
      "description": "G1d→G4→G6→G7→E1；发布过 G7，归档在 S8 走 E1。",
      "default_level": "L1",
      "gates": [
        "G1d",
        "G4",
        "G6",
        "G7",
        "E1"
      ],
      "gate_options": {},
      "nodes": [
        {
          "node_key": "G1d",
          "title": "G1d 合规范围确认",
          "node_type": "agent_task",
          "required_role_version_id": "builtin:product_manager:v1",
          "stage": "G1d",
          "gate_id": "G1d",
          "stage_card_id": "SC-D-01"
        },
        {
          "node_key": "G4",
          "title": "G4 方案与契约",
          "node_type": "agent_task",
          "required_role_version_id": "builtin:backend_engineer:v1",
          "stage": "G4",
          "gate_id": "G4",
          "stage_card_id": "SC-D-02"
        },
        {
          "node_key": "G6",
          "title": "G6 测试验收",
          "node_type": "agent_task",
          "required_role_version_id": "builtin:qa_engineer:v1",
          "stage": "G6",
          "gate_id": "G6",
          "stage_card_id": "SC-D-03"
        },
        {
          "node_key": "G7",
          "title": "G7 发布审批与执行",
          "node_type": "approval",
          "required_role_version_id": "builtin:product_manager:v1",
          "stage": "G7",
          "gate_id": "G7",
          "stage_card_id": "SC-D-04"
        },
        {
          "node_key": "E1",
          "title": "E1 证据归档与复查",
          "node_type": "agent_task",
          "required_role_version_id": "builtin:content_operations:v1",
          "stage": "E1",
          "gate_id": "E1",
          "stage_card_id": "SC-D-05"
        }
      ]
    }
  ],
  "gates": [
    {
      "gate_id": "G1",
      "name": "需求准入",
      "flows": [
        "a_requirement_driven",
        "b_case_driven"
      ],
      "stage": "S1",
      "check_count": 5,
      "checks": [
        "G1.C1",
        "G1.C2",
        "G1.C3",
        "G1.C4",
        "G1.C5"
      ]
    },
    {
      "gate_id": "G2",
      "name": "PRD 基线",
      "flows": [
        "a_requirement_driven"
      ],
      "stage": "S2",
      "check_count": 5,
      "checks": [
        "G2.C1",
        "G2.C2",
        "G2.C3",
        "G2.C4",
        "G2.C5"
      ]
    },
    {
      "gate_id": "G2c",
      "name": "用例基线",
      "flows": [
        "b_case_driven"
      ],
      "stage": "S2",
      "check_count": 4,
      "checks": [
        "G2c.C1",
        "G2c.C2",
        "G2c.C3",
        "G2c.C4"
      ]
    },
    {
      "gate_id": "G3",
      "name": "设计评审",
      "flows": [
        "a_requirement_driven",
        "b_case_driven"
      ],
      "stage": "S3",
      "check_count": 5,
      "checks": [
        "G3.C1",
        "G3.C2",
        "G3.C3",
        "G3.C4",
        "G3.C5"
      ]
    },
    {
      "gate_id": "G4",
      "name": "方案与契约",
      "flows": [
        "a_requirement_driven",
        "b_case_driven",
        "d_compliance_debt_driven"
      ],
      "stage": "S4",
      "check_count": 5,
      "checks": [
        "G4.C1",
        "G4.C2",
        "G4.C3",
        "G4.C4",
        "G4.C5"
      ]
    },
    {
      "gate_id": "G5",
      "name": "开发与提测",
      "flows": [
        "a_requirement_driven",
        "b_case_driven"
      ],
      "stage": "S5",
      "check_count": 6,
      "checks": [
        "G5.C1",
        "G5.C2",
        "G5.C3",
        "G5.C4",
        "G5.C5",
        "G5.C6"
      ]
    },
    {
      "gate_id": "G6",
      "name": "测试验收",
      "flows": [
        "a_requirement_driven",
        "d_compliance_debt_driven"
      ],
      "stage": "S6",
      "check_count": 6,
      "checks": [
        "G6.C1",
        "G6.C2",
        "G6.C3",
        "G6.C4",
        "G6.C5",
        "G6.C6"
      ]
    },
    {
      "gate_id": "G6c",
      "name": "用例执行与验收",
      "flows": [
        "b_case_driven"
      ],
      "stage": "S6",
      "check_count": 6,
      "checks": [
        "G6c.C1",
        "G6c.C2",
        "G6c.C3",
        "G6c.C4",
        "G6c.C5",
        "G6c.C6"
      ]
    },
    {
      "gate_id": "G7",
      "name": "发布",
      "flows": [
        "a_requirement_driven",
        "b_case_driven",
        "d_compliance_debt_driven"
      ],
      "stage": "S7",
      "check_count": 6,
      "checks": [
        "G7.C1",
        "G7.C2",
        "G7.C3",
        "G7.C4",
        "G7.C5",
        "G7.C6"
      ]
    },
    {
      "gate_id": "G8",
      "name": "发布后验收与归档",
      "flows": [
        "a_requirement_driven",
        "b_case_driven"
      ],
      "stage": "S8",
      "check_count": 6,
      "checks": [
        "G8.C1",
        "G8.C2",
        "G8.C3",
        "G8.C4",
        "G8.C5",
        "G8.C6"
      ]
    },
    {
      "gate_id": "I1",
      "name": "定级与止血",
      "flows": [
        "c_incident_driven"
      ],
      "stage": "I1",
      "check_count": 4,
      "checks": [
        "I1.C1",
        "I1.C2",
        "I1.C3",
        "I1.C4"
      ]
    },
    {
      "gate_id": "I2",
      "name": "修复验证",
      "flows": [
        "c_incident_driven"
      ],
      "stage": "I2",
      "check_count": 4,
      "checks": [
        "I2.C1",
        "I2.C2",
        "I2.C3",
        "I2.C4"
      ]
    },
    {
      "gate_id": "I3",
      "name": "RCA 与改进关闭",
      "flows": [
        "c_incident_driven"
      ],
      "stage": "I3",
      "check_count": 6,
      "checks": [
        "I3.C1",
        "I3.C2",
        "I3.C3",
        "I3.C4",
        "I3.C5",
        "I3.C6"
      ]
    },
    {
      "gate_id": "G1d",
      "name": "合规范围确认",
      "flows": [
        "d_compliance_debt_driven"
      ],
      "stage": "G1d",
      "check_count": 4,
      "checks": [
        "G1d.C1",
        "G1d.C2",
        "G1d.C3",
        "G1d.C4"
      ]
    },
    {
      "gate_id": "E1",
      "name": "证据归档",
      "flows": [
        "d_compliance_debt_driven"
      ],
      "stage": "E1",
      "check_count": 4,
      "checks": [
        "E1.C1",
        "E1.C2",
        "E1.C3",
        "E1.C4"
      ]
    }
  ],
  "checks": [
    {
      "id": "G1.C1",
      "gate_id": "G1",
      "title": "需求卡必填字段完整",
      "automation": "auto",
      "expression": "exists('S1/req-card.md') && has_fields('S1/req-card.md', ['background','target_user','goal','acceptance'])",
      "evidence": "S1/req-card.md",
      "failure_action": "R1",
      "rule_ref": null,
      "veto_ref": null,
      "rework_step": "S1"
    },
    {
      "id": "G1.C2",
      "gate_id": "G1",
      "title": "目标用户与使用场景明确",
      "automation": "auto",
      "expression": "field('S1/req-card.md','target_user') != ''",
      "evidence": "S1/req-card.md#target_user",
      "failure_action": "R1",
      "rule_ref": null,
      "veto_ref": null,
      "rework_step": "S1"
    },
    {
      "id": "G1.C3",
      "gate_id": "G1",
      "title": "业务目标与成功指标可度量",
      "automation": "auto",
      "expression": "field('S1/req-card.md','success_metrics') != ''",
      "evidence": "S1/req-card.md#success_metrics",
      "failure_action": "R1",
      "rule_ref": null,
      "veto_ref": null,
      "rework_step": "S1"
    },
    {
      "id": "G1.C4",
      "gate_id": "G1",
      "title": "范围与非目标明确",
      "automation": "auto",
      "expression": "field('S1/req-card.md','out_of_scope') != ''",
      "evidence": "S1/req-card.md#out_of_scope",
      "failure_action": "R1",
      "rule_ref": null,
      "veto_ref": null,
      "rework_step": "S1"
    },
    {
      "id": "G1.C5",
      "gate_id": "G1",
      "title": "验收标准逐条可测试",
      "automation": "auto",
      "expression": "field('S1/req-card.md','acceptance') != '' && field('S1/req-card.md','acceptance').every(measurable)",
      "evidence": "S1/req-card.md#acceptance",
      "failure_action": "R1",
      "rule_ref": null,
      "veto_ref": null,
      "rework_step": "S1"
    },
    {
      "id": "G2.C1",
      "gate_id": "G2",
      "title": "PRD 必要章节齐全",
      "automation": "auto",
      "expression": "exists('S2/prd.md') && has_fields('S2/prd.md', ['problem','stories','flow','data','permissions','nonfunctional','acceptance'])",
      "evidence": "S2/prd.md",
      "failure_action": "R1",
      "rule_ref": null,
      "veto_ref": null,
      "rework_step": "S2"
    },
    {
      "id": "G2.C2",
      "gate_id": "G2",
      "title": "用户故事与主流程/异常流程齐全",
      "automation": "auto",
      "expression": "field('S2/prd.md','stories') != '' && field('S2/prd.md','flow') != ''",
      "evidence": "S2/prd.md#stories",
      "failure_action": "R1",
      "rule_ref": null,
      "veto_ref": null,
      "rework_step": "S2"
    },
    {
      "id": "G2.C3",
      "gate_id": "G2",
      "title": "业务规则与数据对象明确",
      "automation": "auto",
      "expression": "field('S2/prd.md','data') != ''",
      "evidence": "S2/prd.md#data",
      "failure_action": "R1",
      "rule_ref": null,
      "veto_ref": null,
      "rework_step": "S2"
    },
    {
      "id": "G2.C4",
      "gate_id": "G2",
      "title": "权限、隐私与非功能需求明确",
      "automation": "auto",
      "expression": "field('S2/prd.md','permissions') != '' && field('S2/prd.md','nonfunctional') != ''",
      "evidence": "S2/prd.md#permissions",
      "failure_action": "R1",
      "rule_ref": null,
      "veto_ref": null,
      "rework_step": "S2"
    },
    {
      "id": "G2.C5",
      "gate_id": "G2",
      "title": "涉敏需求合规前置审查文件存在",
      "automation": "auto",
      "expression": "!item.sensitivity.funds || exists('S2/compliance.md')",
      "evidence": "S2/compliance.md",
      "failure_action": "R2",
      "rule_ref": null,
      "veto_ref": null,
      "rework_step": "S2"
    },
    {
      "id": "G3.C1",
      "gate_id": "G3",
      "title": "设计评审记录与结论齐全",
      "automation": "auto",
      "expression": "exists('S3/design-review.md') && field('S3/design-review.md','decision') in ['approved','approved_with_conditions']",
      "evidence": "S3/design-review.md",
      "failure_action": "R1",
      "rule_ref": null,
      "veto_ref": null,
      "rework_step": "S3"
    },
    {
      "id": "G3.C2",
      "gate_id": "G3",
      "title": "关键接口与数据契约明确",
      "automation": "auto",
      "expression": "exists('S3/contract.md') && field('S3/contract.md','endpoints') != ''",
      "evidence": "S3/contract.md",
      "failure_action": "R1",
      "rule_ref": null,
      "veto_ref": null,
      "rework_step": "S3"
    },
    {
      "id": "G3.C3",
      "gate_id": "G3",
      "title": "测试策略与验收映射明确",
      "automation": "auto",
      "expression": "field('S3/design-review.md','test_strategy') != ''",
      "evidence": "S3/design-review.md#test_strategy",
      "failure_action": "R1",
      "rule_ref": null,
      "veto_ref": null,
      "rework_step": "S3"
    },
    {
      "id": "G3.C4",
      "gate_id": "G3",
      "title": "风险与未决项已登记且含 owner",
      "automation": "auto",
      "expression": "field('S3/design-review.md','risks').every(has_owner)",
      "evidence": "S3/design-review.md#risks",
      "failure_action": "R1",
      "rule_ref": null,
      "veto_ref": null,
      "rework_step": "S3"
    },
    {
      "id": "G3.C5",
      "gate_id": "G3",
      "title": "评审意见逐条闭环并附理由",
      "automation": "auto",
      "expression": "field('S3/design-review.md','findings').every(has_decision_and_reason)",
      "evidence": "S3/design-review.md#findings",
      "failure_action": "R1",
      "rule_ref": null,
      "veto_ref": null,
      "rework_step": "S3"
    },
    {
      "id": "G4.C1",
      "gate_id": "G4",
      "title": "技术方案与架构评审通过",
      "automation": "auto",
      "expression": "exists('S4/plan.md') && field('S4/plan.md','review_status') == 'approved'",
      "evidence": "S4/plan.md",
      "failure_action": "R1",
      "rule_ref": null,
      "veto_ref": null,
      "rework_step": "S4"
    },
    {
      "id": "G4.C2",
      "gate_id": "G4",
      "title": "回滚方案含触发条件、执行人、校验动作三节",
      "automation": "auto",
      "expression": "exists('S4/rollback.md') && has_sections('S4/rollback.md', ['trigger','executor','verification'])",
      "evidence": "S4/rollback.md",
      "failure_action": "R1",
      "rule_ref": null,
      "veto_ref": "VETO-G4.R1",
      "rework_step": "S4"
    },
    {
      "id": "G4.C3",
      "gate_id": "G4",
      "title": "容量与性能估算存在",
      "automation": "auto",
      "expression": "exists('S4/capacity.md') && field('S4/capacity.md','estimate') != ''",
      "evidence": "S4/capacity.md",
      "failure_action": "R1",
      "rule_ref": null,
      "veto_ref": "VETO-G4.R3",
      "rework_step": "S4"
    },
    {
      "id": "G4.C4",
      "gate_id": "G4",
      "title": "资金或权限写接口具备幂等与审计",
      "automation": "auto",
      "expression": "!item.sensitivity.funds || (field('S4/plan.md','idempotent') == true && field('S4/plan.md','audit') == true)",
      "evidence": "S4/plan.md#idempotent",
      "failure_action": "R1",
      "rule_ref": null,
      "veto_ref": "VETO-G4.R2",
      "rework_step": "S4"
    },
    {
      "id": "G4.C5",
      "gate_id": "G4",
      "title": "关键路径缓冲与依赖明确",
      "automation": "auto",
      "expression": "field('S4/plan.md','buffer_days') > 0 && field('S4/plan.md','dependencies') != ''",
      "evidence": "S4/plan.md#buffer_days",
      "failure_action": "R1",
      "rule_ref": null,
      "veto_ref": "VETO-G4.R3",
      "rework_step": "S4"
    },
    {
      "id": "G5.C1",
      "gate_id": "G5",
      "title": "开发自测报告齐全",
      "automation": "auto",
      "expression": "exists('S5/self-test.md') && field('S5/self-test.md','passed') == true",
      "evidence": "S5/self-test.md",
      "failure_action": "R1",
      "rule_ref": null,
      "veto_ref": null,
      "rework_step": "S5"
    },
    {
      "id": "G5.C2",
      "gate_id": "G5",
      "title": "冒烟通过（T15）",
      "automation": "auto",
      "expression": "smoke.total >= 10 && smoke.pass_rate == 1.00",
      "evidence": "S5/smoke.yaml",
      "failure_action": "R2",
      "rule_ref": "T15",
      "veto_ref": "VETO-G5.R1",
      "rework_step": "S5"
    },
    {
      "id": "G5.C3",
      "gate_id": "G5",
      "title": "代码评审通过且意见闭环",
      "automation": "auto",
      "expression": "field('S5/self-test.md','code_review') == 'approved' && field('S5/self-test.md','open_findings') == 0",
      "evidence": "S5/self-test.md#code_review",
      "failure_action": "R1",
      "rule_ref": null,
      "veto_ref": null,
      "rework_step": "S5"
    },
    {
      "id": "G5.C4",
      "gate_id": "G5",
      "title": "CI 流水线通过（缺 CI 时人工核对并附本地记录）",
      "automation": "auto",
      "expression": "capabilities.ci_pipeline ? ci.status == 'passed' : field('S5/self-test.md','ci_manual_record') != ''",
      "evidence": "S5/ci.log",
      "failure_action": "R1",
      "rule_ref": null,
      "veto_ref": null,
      "rework_step": "S5"
    },
    {
      "id": "G5.C5",
      "gate_id": "G5",
      "title": "数据变更双脚本齐全（migration.sql 与 rollback.sh）",
      "automation": "auto",
      "expression": "!item.data_change || (exists('S5/migration.sql') && exists('S5/rollback.sh'))",
      "evidence": "S5/rollback.sh",
      "failure_action": "R2",
      "rule_ref": null,
      "veto_ref": "VETO-G5.R2",
      "rework_step": "S5"
    },
    {
      "id": "G5.C6",
      "gate_id": "G5",
      "title": "分支保护与变更范围受控（缺分支保护时人工核对并附本地记录）",
      "automation": "auto",
      "expression": "capabilities.branch_protection ? branch.protected == true : field('S5/self-test.md','branch_manual_record') != ''",
      "evidence": "S5/branch.txt",
      "failure_action": "R1",
      "rule_ref": null,
      "veto_ref": null,
      "rework_step": "S5"
    },
    {
      "id": "G6.C1",
      "gate_id": "G6",
      "title": "测试计划与范围齐全",
      "automation": "auto",
      "expression": "exists('S6/test-plan.md') && field('S6/test-plan.md','scope') != ''",
      "evidence": "S6/test-plan.md",
      "failure_action": "R1",
      "rule_ref": null,
      "veto_ref": null,
      "rework_step": "S6"
    },
    {
      "id": "G6.C2",
      "gate_id": "G6",
      "title": "基线用例全部执行",
      "automation": "auto",
      "expression": "test.executed_rate == 1.00",
      "evidence": "S6/test-report.md",
      "failure_action": "R1",
      "rule_ref": null,
      "veto_ref": null,
      "rework_step": "S6"
    },
    {
      "id": "G6.C3",
      "gate_id": "G6",
      "title": "缺陷关闭或接受风险（无未关闭 P0/P1）",
      "automation": "auto",
      "expression": "defects.open_p0 == 0 && defects.open_p1 == 0",
      "evidence": "S6/test-report.md#defects",
      "failure_action": "R1",
      "rule_ref": null,
      "veto_ref": null,
      "rework_step": "S6"
    },
    {
      "id": "G6.C4",
      "gate_id": "G6",
      "title": "回归范围覆盖影响面",
      "automation": "auto",
      "expression": "test.regression_coverage >= 1.00",
      "evidence": "S6/test-report.md#regression",
      "failure_action": "R1",
      "rule_ref": null,
      "veto_ref": null,
      "rework_step": "S6"
    },
    {
      "id": "G6.C5",
      "gate_id": "G6",
      "title": "性能与安全测试通过",
      "automation": "auto",
      "expression": "test.performance_passed == true && test.security_passed == true",
      "evidence": "S6/test-report.md#nfr",
      "failure_action": "R1",
      "rule_ref": null,
      "veto_ref": null,
      "rework_step": "S6"
    },
    {
      "id": "G6.C6",
      "gate_id": "G6",
      "title": "三方人签齐全（产品/测试/研发，T08）",
      "automation": "human",
      "expression": "approvals.roles_superset(['product','qa','engineering']) && approvals.all_have_name_and_ts()",
      "evidence": "gates/G6.yaml#approvals",
      "failure_action": "conditional",
      "rule_ref": "T08",
      "veto_ref": null,
      "rework_step": null
    },
    {
      "id": "G7.C1",
      "gate_id": "G7",
      "title": "发布清单与版本号明确",
      "automation": "auto",
      "expression": "exists('S7/release.md') && field('S7/release.md','version') != ''",
      "evidence": "S7/release.md",
      "failure_action": "R1",
      "rule_ref": null,
      "veto_ref": null,
      "rework_step": "S7"
    },
    {
      "id": "G7.C2",
      "gate_id": "G7",
      "title": "监控与告警就绪（缺 monitoring 时一律 fail）",
      "automation": "auto",
      "expression": "capabilities.monitoring && exists('S7/monitoring.yaml') && field('S7/monitoring.yaml','alerts') != ''",
      "evidence": "S7/monitoring.yaml",
      "failure_action": "R1",
      "rule_ref": null,
      "veto_ref": "VETO-G7.R1",
      "rework_step": "S7"
    },
    {
      "id": "G7.C3",
      "gate_id": "G7",
      "title": "灰度与观察方案明确",
      "automation": "auto",
      "expression": "capabilities.gray_release ? (exists('S7/gray.yaml') && field('S7/gray.yaml','stages') != '') : field('S7/release.md','gray_manual_record') != ''",
      "evidence": "S7/gray.yaml",
      "failure_action": "R1",
      "rule_ref": null,
      "veto_ref": null,
      "rework_step": "S7"
    },
    {
      "id": "G7.C4",
      "gate_id": "G7",
      "title": "回滚预案就绪且有效",
      "automation": "auto",
      "expression": "exists('S4/rollback.md') && field('S4/rollback.md','verified') == true",
      "evidence": "S4/rollback.md#verified",
      "failure_action": "R1",
      "rule_ref": null,
      "veto_ref": "VETO-G7.R1",
      "rework_step": "S7"
    },
    {
      "id": "G7.C5",
      "gate_id": "G7",
      "title": "数据备份点与恢复演练（T14）",
      "automation": "auto",
      "expression": "!item.data_change || (exists('process/backup.yaml') && exists('process/restore-drill.yaml'))",
      "evidence": "process/backup.yaml",
      "failure_action": "R1",
      "rule_ref": "T14",
      "veto_ref": null,
      "rework_step": "S7"
    },
    {
      "id": "G7.C6",
      "gate_id": "G7",
      "title": "发布窗口与对外通知草稿就绪",
      "automation": "auto",
      "expression": "field('S7/release.md','window') != '' && (!item.external_notice || exists('S7/notice-draft.md'))",
      "evidence": "S7/release.md#window",
      "failure_action": "R1",
      "rule_ref": null,
      "veto_ref": null,
      "rework_step": "S7"
    },
    {
      "id": "G8.C1",
      "gate_id": "G8",
      "title": "线上验证通过",
      "automation": "auto",
      "expression": "exists('S8/verify.md') && field('S8/verify.md','passed') == true",
      "evidence": "S8/verify.md",
      "failure_action": "R1",
      "rule_ref": null,
      "veto_ref": null,
      "rework_step": "S8"
    },
    {
      "id": "G8.C2",
      "gate_id": "G8",
      "title": "关键指标观察达标",
      "automation": "auto",
      "expression": "field('S8/verify.md','metrics_ok') == true",
      "evidence": "S8/verify.md#metrics_ok",
      "failure_action": "R1",
      "rule_ref": null,
      "veto_ref": null,
      "rework_step": "S8"
    },
    {
      "id": "G8.C3",
      "gate_id": "G8",
      "title": "发布记录与变更日志已更新",
      "automation": "auto",
      "expression": "field('S7/release.md','changelog_updated') == true",
      "evidence": "S7/release.md#changelog_updated",
      "failure_action": "R1",
      "rule_ref": null,
      "veto_ref": null,
      "rework_step": "S8"
    },
    {
      "id": "G8.C4",
      "gate_id": "G8",
      "title": "文档与台账已更新",
      "automation": "auto",
      "expression": "field('S8/verify.md','docs_updated') == true",
      "evidence": "S8/verify.md#docs_updated",
      "failure_action": "R1",
      "rule_ref": null,
      "veto_ref": null,
      "rework_step": "S8"
    },
    {
      "id": "G8.C5",
      "gate_id": "G8",
      "title": "复盘与改进项已登记",
      "automation": "auto",
      "expression": "exists('S9/retro.md') && exists('S9/actions.yaml')",
      "evidence": "S9/retro.md",
      "failure_action": "R1",
      "rule_ref": null,
      "veto_ref": null,
      "rework_step": "S9"
    },
    {
      "id": "G8.C6",
      "gate_id": "G8",
      "title": "交付物归档清单完整",
      "automation": "auto",
      "expression": "exists('archive-manifest.yaml') && has_fields('archive-manifest.yaml', ['items'])",
      "evidence": "archive-manifest.yaml",
      "failure_action": "R1",
      "rule_ref": null,
      "veto_ref": null,
      "rework_step": "S8"
    },
    {
      "id": "G2c.C1",
      "gate_id": "G2c",
      "title": "用例基线文件已版本化",
      "automation": "auto",
      "expression": "exists('S2/cases.yaml') && field('S2/cases.yaml','version') != ''",
      "evidence": "S2/cases.yaml",
      "failure_action": "R1",
      "rule_ref": null,
      "veto_ref": null,
      "rework_step": "S2"
    },
    {
      "id": "G2c.C2",
      "gate_id": "G2c",
      "title": "四类用例齐备（正例/边界/异常/权限组合）",
      "automation": "auto",
      "expression": "cases.kinds_superset(['happy','boundary','error','permission'])",
      "evidence": "S2/cases.yaml#cases",
      "failure_action": "R1",
      "rule_ref": null,
      "veto_ref": "VETO-G2c.R1",
      "rework_step": "S2"
    },
    {
      "id": "G2c.C3",
      "gate_id": "G2c",
      "title": "每条用例含 given/when/then 与可测断言且无模糊词",
      "automation": "auto",
      "expression": "cases.every(has_given_when_then) && cases.every(has_measurable_assertion) && !cases.any(vague_words)",
      "evidence": "S2/cases.yaml#cases",
      "failure_action": "R1",
      "rule_ref": null,
      "veto_ref": null,
      "rework_step": "S2"
    },
    {
      "id": "G2c.C4",
      "gate_id": "G2c",
      "title": "用例基线已冻结且版本未漂移",
      "automation": "auto",
      "expression": "field('S2/cases.yaml','frozen') == true && field('S2/cases.yaml','version') == field('S2/cases.yaml','locked_version')",
      "evidence": "S2/cases.yaml#frozen",
      "failure_action": "R1",
      "rule_ref": null,
      "veto_ref": null,
      "rework_step": "S2"
    },
    {
      "id": "G6c.C1",
      "gate_id": "G6c",
      "title": "用例执行记录齐全",
      "automation": "auto",
      "expression": "exists('S6/exec.yaml') && field('S6/exec.yaml','total') > 0",
      "evidence": "S6/exec.yaml",
      "failure_action": "R1",
      "rule_ref": null,
      "veto_ref": null,
      "rework_step": "S6"
    },
    {
      "id": "G6c.C2",
      "gate_id": "G6c",
      "title": "基线用例全部通过",
      "automation": "auto",
      "expression": "exec.pass_rate == 1.00 && exec.total == cases.total",
      "evidence": "S6/exec.yaml#pass_rate",
      "failure_action": "R1",
      "rule_ref": null,
      "veto_ref": null,
      "rework_step": "S6"
    },
    {
      "id": "G6c.C3",
      "gate_id": "G6c",
      "title": "高频回归自动化覆盖率不低于 0.70",
      "automation": "auto",
      "expression": "exec.automation_coverage >= 0.70",
      "evidence": "S6/exec.yaml#automation_coverage",
      "failure_action": "R1",
      "rule_ref": null,
      "veto_ref": null,
      "rework_step": "S6"
    },
    {
      "id": "G6c.C4",
      "gate_id": "G6c",
      "title": "无用例跳过且无标记通过未执行",
      "automation": "auto",
      "expression": "exec.skipped == 0 && exec.marked_pass_but_not_run == 0",
      "evidence": "S6/exec.yaml#skipped",
      "failure_action": "R2",
      "rule_ref": null,
      "veto_ref": "VETO-G6c.R1",
      "rework_step": "S6"
    },
    {
      "id": "G6c.C5",
      "gate_id": "G6c",
      "title": "冒烟通过（逐字承接 T15）",
      "automation": "auto",
      "expression": "smoke.total >= 10 && smoke.pass_rate == 1.00",
      "evidence": "S5/smoke.yaml",
      "failure_action": "R2",
      "rule_ref": "T15",
      "veto_ref": "VETO-G6c.R4",
      "rework_step": "S6"
    },
    {
      "id": "G6c.C6",
      "gate_id": "G6c",
      "title": "数据变更双脚本或显式 not_applicable 原因",
      "automation": "auto",
      "expression": "item.data_change ? (exists('S5/migration.sql') && exists('S5/rollback.sh')) : (field('S5/migration.sql','not_applicable') != '' && field('S5/rollback.sh','not_applicable') != '')",
      "evidence": "S5/rollback.sh",
      "failure_action": "R2",
      "rule_ref": null,
      "veto_ref": "VETO-G6c.R4",
      "rework_step": "S6"
    },
    {
      "id": "I1.C1",
      "gate_id": "I1",
      "title": "故障按 T21 勾选式定级（P0–P3）",
      "automation": "auto",
      "expression": "incident.grade in ['P0','P1','P2','P3'] && incident.impact_complete",
      "evidence": "C/incident.yaml#grade",
      "failure_action": "R2",
      "rule_ref": "T21",
      "veto_ref": "VETO-I1.R1",
      "rework_step": "I1"
    },
    {
      "id": "I1.C2",
      "gate_id": "I1",
      "title": "止血措施已执行且验证",
      "automation": "auto",
      "expression": "field('C/incident.yaml','mitigation_verified') == true",
      "evidence": "C/incident.yaml#mitigation_verified",
      "failure_action": "R2",
      "rule_ref": null,
      "veto_ref": "VETO-I1.R1",
      "rework_step": "I1"
    },
    {
      "id": "I1.C3",
      "gate_id": "I1",
      "title": "影响面四字段非空（users/funds/data/duration）",
      "automation": "auto",
      "expression": "incident.impact.users != null && incident.impact.funds != null && incident.impact.data != null && incident.impact.duration != null",
      "evidence": "C/incident.yaml#impact",
      "failure_action": "R1",
      "rule_ref": null,
      "veto_ref": null,
      "rework_step": "I1"
    },
    {
      "id": "I1.C4",
      "gate_id": "I1",
      "title": "按时限同步业务方与相关方（P0 30 分钟 / P1 2 小时）",
      "automation": "auto",
      "expression": "incident.grade == 'P2' || incident.grade == 'P3' || notified_within(incident.grade)",
      "evidence": "C/incident.yaml#notified_at",
      "failure_action": "R2",
      "rule_ref": null,
      "veto_ref": "VETO-I1.R2",
      "rework_step": "I1"
    },
    {
      "id": "I2.C1",
      "gate_id": "I2",
      "title": "复现路径通过",
      "automation": "auto",
      "expression": "field('C/fix-report.md','repro_passed') == true",
      "evidence": "C/fix-report.md#repro_passed",
      "failure_action": "R1",
      "rule_ref": null,
      "veto_ref": null,
      "rework_step": "I2"
    },
    {
      "id": "I2.C2",
      "gate_id": "I2",
      "title": "影响面回归覆盖",
      "automation": "auto",
      "expression": "field('C/fix-report.md','impact_regression_covered') == true",
      "evidence": "C/fix-report.md#impact_regression_covered",
      "failure_action": "R1",
      "rule_ref": null,
      "veto_ref": null,
      "rework_step": "I2"
    },
    {
      "id": "I2.C3",
      "gate_id": "I2",
      "title": "监控观察不少于 60 分钟",
      "automation": "auto",
      "expression": "field('C/fix-report.md','observed_minutes') >= 60",
      "evidence": "C/fix-report.md#observed_minutes",
      "failure_action": "R1",
      "rule_ref": null,
      "veto_ref": "VETO-I2.R1",
      "rework_step": "I2"
    },
    {
      "id": "I2.C4",
      "gate_id": "I2",
      "title": "双人复核且复核人不同于提交人",
      "automation": "auto",
      "expression": "incident.reviewers.count >= 2 && incident.reviewers.none(reviewer == incident.submitter)",
      "evidence": "C/incident.yaml#reviewers",
      "failure_action": "R2",
      "rule_ref": null,
      "veto_ref": null,
      "rework_step": "I2"
    },
    {
      "id": "I3.C1",
      "gate_id": "I3",
      "title": "24 小时内产出 C/rca.md",
      "automation": "auto",
      "expression": "exists('C/rca.md') && hours_since('C/incident.yaml#incident_at') <= 24",
      "evidence": "C/rca.md",
      "failure_action": "R2",
      "rule_ref": null,
      "veto_ref": null,
      "rework_step": "I3"
    },
    {
      "id": "I3.C2",
      "gate_id": "I3",
      "title": "RCA 含不少于 5 个精确到分钟的时间节点",
      "automation": "auto",
      "expression": "field('C/rca.md','timeline').count >= 5 && field('C/rca.md','timeline').every(minute_precision)",
      "evidence": "C/rca.md#timeline",
      "failure_action": "R1",
      "rule_ref": null,
      "veto_ref": null,
      "rework_step": "I3"
    },
    {
      "id": "I3.C3",
      "gate_id": "I3",
      "title": "三层根因齐全",
      "automation": "auto",
      "expression": "field('C/rca.md','root_cause_layers').count == 3",
      "evidence": "C/rca.md#root_cause_layers",
      "failure_action": "R1",
      "rule_ref": null,
      "veto_ref": null,
      "rework_step": "I3"
    },
    {
      "id": "I3.C4",
      "gate_id": "I3",
      "title": "改进项覆盖补监控、补用例、改流程三类且各带 owner/due/verify",
      "automation": "auto",
      "expression": "field('C/rca.md','actions').kinds_superset(['monitoring','test_case','process']) && field('C/rca.md','actions').every(has_owner_due_verify)",
      "evidence": "C/rca.md#actions",
      "failure_action": "R1",
      "rule_ref": null,
      "veto_ref": null,
      "rework_step": "I3"
    },
    {
      "id": "I3.C5",
      "gate_id": "I3",
      "title": "同类故障 30 天内重复发生须有流程变更",
      "automation": "auto",
      "expression": "!incident.repeat_within_30d || field('C/rca.md','process_changed') == true",
      "evidence": "C/rca.md#process_changed",
      "failure_action": "R1",
      "rule_ref": null,
      "veto_ref": "VETO-I3.R2",
      "rework_step": "I3"
    },
    {
      "id": "I3.C6",
      "gate_id": "I3",
      "title": "根因不得停在个人疏忽且须给出系统性原因",
      "automation": "auto",
      "expression": "field('C/rca.md','root_cause.type') != 'human_error' && field('C/rca.md','systemic_cause') != ''",
      "evidence": "C/rca.md#root_cause",
      "failure_action": "R2",
      "rule_ref": null,
      "veto_ref": "VETO-I3.R1",
      "rework_step": "I3"
    },
    {
      "id": "G1d.C1",
      "gate_id": "G1d",
      "title": "合规条款逐条落位（mapped_to 非空）",
      "automation": "auto",
      "expression": "exists('D/clauses.yaml') && clauses.every(mapped_to != '')",
      "evidence": "D/clauses.yaml#clauses",
      "failure_action": "R2",
      "rule_ref": null,
      "veto_ref": "VETO-G1d.R1",
      "rework_step": "G1d"
    },
    {
      "id": "G1d.C2",
      "gate_id": "G1d",
      "title": "必须/应该/可选三级分类齐全且必须项有 risk_if_not",
      "automation": "auto",
      "expression": "clauses.kinds_superset(['must','should','optional']) && clauses.where(kind == 'must').every(risk_if_not != '')",
      "evidence": "D/clauses.yaml#clauses",
      "failure_action": "R1",
      "rule_ref": null,
      "veto_ref": null,
      "rework_step": "G1d"
    },
    {
      "id": "G1d.C3",
      "gate_id": "G1d",
      "title": "必须项具备 owner 与 window",
      "automation": "auto",
      "expression": "clauses.where(kind == 'must').every(owner != '' && window != '')",
      "evidence": "D/clauses.yaml#owner",
      "failure_action": "R2",
      "rule_ref": null,
      "veto_ref": "VETO-G1d.R2",
      "rework_step": "G1d"
    },
    {
      "id": "G1d.C4",
      "gate_id": "G1d",
      "title": "范围外需求显式列出并签字剔除",
      "automation": "auto",
      "expression": "exists('D/clauses.yaml#out_of_scope') && field('D/clauses.yaml','out_of_scope_signed') == true",
      "evidence": "D/clauses.yaml#out_of_scope",
      "failure_action": "R2",
      "rule_ref": null,
      "veto_ref": "VETO-G1d.R3",
      "rework_step": "G1d"
    },
    {
      "id": "E1.C1",
      "gate_id": "E1",
      "title": "条款证据映射完整",
      "automation": "auto",
      "expression": "exists('D/evidence/index.yaml') && clauses.every(has_evidence_mapping)",
      "evidence": "D/evidence/index.yaml",
      "failure_action": "R1",
      "rule_ref": null,
      "veto_ref": null,
      "rework_step": "E1"
    },
    {
      "id": "E1.C2",
      "gate_id": "E1",
      "title": "证据文件可打开且含 T18 三字段",
      "automation": "auto",
      "expression": "evidence.every(readable) && evidence.every(ts && version && producer)",
      "evidence": "D/evidence/index.yaml#items",
      "failure_action": "R1",
      "rule_ref": "T18",
      "veto_ref": "VETO-E1.R2",
      "rework_step": "E1"
    },
    {
      "id": "E1.C3",
      "gate_id": "E1",
      "title": "台账含 next_review_date 且未到期未复查",
      "automation": "auto",
      "expression": "exists('D/ledger.yaml') && ledger.every(next_review_date != '') && !ledger.any(overdue_unreviewed)",
      "evidence": "D/ledger.yaml#next_review_date",
      "failure_action": "R1",
      "rule_ref": null,
      "veto_ref": "VETO-E1.R3",
      "rework_step": "E1"
    },
    {
      "id": "E1.C4",
      "gate_id": "E1",
      "title": "证据独立复核（reviewer 不同于 producer）",
      "automation": "auto",
      "expression": "evidence.every(reviewer != '' && reviewer != producer)",
      "evidence": "D/evidence/index.yaml#reviewer",
      "failure_action": "R1",
      "rule_ref": null,
      "veto_ref": "VETO-E1.R1",
      "rework_step": "E1"
    }
  ],
  "vetoes": [
    {
      "gate_id": "G1",
      "id": "VETO-G1",
      "items": [
        {
          "key": "R1",
          "text": "需求涉及违法违规或明确违反合规红线",
          "trigger": "item.compliance_violation == true",
          "trigger_checks": []
        },
        {
          "key": "R2",
          "text": "需求无可验证目标且拒绝补充",
          "trigger": "S1/req-card.md.missing_goal && approvals.refused_supplement == true",
          "trigger_checks": []
        }
      ]
    },
    {
      "gate_id": "G2",
      "id": "VETO-G2",
      "items": [
        {
          "key": "R1",
          "text": "验收标准不可测",
          "trigger": "prd.acceptance_unmeasurable == true",
          "trigger_checks": []
        },
        {
          "key": "R2",
          "text": "无字段与权限矩阵",
          "trigger": "prd.missing_field_permission_matrix == true",
          "trigger_checks": []
        },
        {
          "key": "R3",
          "text": "无埋点方案",
          "trigger": "prd.missing_tracking_plan == true",
          "trigger_checks": []
        },
        {
          "key": "R4",
          "text": "核心价值假设仍待验证",
          "trigger": "prd.core_hypothesis_unverified == true",
          "trigger_checks": []
        }
      ]
    },
    {
      "gate_id": "G3",
      "id": "VETO-G3",
      "items": [
        {
          "key": "R1",
          "text": "关键接口或数据契约缺失且拒绝补充",
          "trigger": "design.contract_missing && approvals.refused_supplement == true",
          "trigger_checks": []
        },
        {
          "key": "R2",
          "text": "评审结论不通过仍推进下游",
          "trigger": "design.review_rejected && design.downstream_started == true",
          "trigger_checks": []
        }
      ]
    },
    {
      "gate_id": "G4",
      "id": "VETO-G4",
      "items": [
        {
          "key": "R1",
          "text": "无回滚方案",
          "trigger": "!exists('S4/rollback.md')",
          "trigger_checks": [
            "G4.C2"
          ]
        },
        {
          "key": "R2",
          "text": "资金或权限写接口缺幂等与审计",
          "trigger": "item.sensitivity.funds && G4.C4 == fail",
          "trigger_checks": [
            "G4.C4"
          ]
        },
        {
          "key": "R3",
          "text": "关键路径零缓冲或无容量与性能估算",
          "trigger": "field('S4/plan.md','buffer_days') == 0 || !exists('S4/capacity.md')",
          "trigger_checks": [
            "G4.C3",
            "G4.C5"
          ]
        }
      ]
    },
    {
      "gate_id": "G5",
      "id": "VETO-G5",
      "items": [
        {
          "key": "R1",
          "text": "冒烟未过",
          "trigger": "G5.C2 == fail",
          "trigger_checks": [
            "G5.C2"
          ]
        },
        {
          "key": "R2",
          "text": "无数据变更与回滚脚本",
          "trigger": "item.data_change && G5.C5 == fail",
          "trigger_checks": [
            "G5.C5"
          ]
        }
      ]
    },
    {
      "gate_id": "G6",
      "id": "VETO-G6",
      "items": [
        {
          "key": "R1",
          "text": "存在未关闭的阻断缺陷",
          "trigger": "defects.blocking_open > 0",
          "trigger_checks": []
        },
        {
          "key": "R2",
          "text": "测试证据与代码版本不一致",
          "trigger": "tested_commit != head_commit",
          "trigger_checks": []
        }
      ]
    },
    {
      "gate_id": "G7",
      "id": "VETO-G7",
      "items": [
        {
          "key": "R1",
          "text": "无监控或回滚预案即发布",
          "trigger": "(!capabilities.monitoring || !exists('S4/rollback.md')) && released",
          "trigger_checks": [
            "G7.C2",
            "G7.C4"
          ]
        },
        {
          "key": "R2",
          "text": "未备份即执行不可逆变更",
          "trigger": "item.irreversible_action && !exists('process/backup.yaml')",
          "trigger_checks": []
        }
      ]
    },
    {
      "gate_id": "G8",
      "id": "VETO-G8",
      "items": [
        {
          "key": "R1",
          "text": "线上问题未闭环即归档",
          "trigger": "online_issues_open > 0 && archived == true",
          "trigger_checks": []
        },
        {
          "key": "R2",
          "text": "关键指标未观测即宣称发布成功",
          "trigger": "metrics.observed_hours < 24 && item.status == 'done'",
          "trigger_checks": []
        }
      ]
    },
    {
      "gate_id": "G2c",
      "id": "VETO-G2c",
      "items": [
        {
          "key": "R1",
          "text": "只写正常流程或规则边界未穷举",
          "trigger": "cases.normal_only || cases.boundary_missing",
          "trigger_checks": [
            "G2c.C2"
          ]
        }
      ]
    },
    {
      "gate_id": "G6c",
      "id": "VETO-G6c",
      "items": [
        {
          "key": "R1",
          "text": "有用例未执行却标记通过",
          "trigger": "exec.marked_pass_but_not_run > 0",
          "trigger_checks": [
            "G6c.C4"
          ]
        },
        {
          "key": "R2",
          "text": "为通过而删改用例",
          "trigger": "cases.deleted_for_pass == true",
          "trigger_checks": []
        },
        {
          "key": "R3",
          "text": "线上缺陷无对应用例补充",
          "trigger": "defects.online_without_case > 0",
          "trigger_checks": []
        },
        {
          "key": "R4",
          "text": "跳 G5 却无冒烟或数据回滚脚本",
          "trigger": "gate_options.G5.skipped && (G6c.C5 == fail || G6c.C6 == fail)",
          "trigger_checks": [
            "G6c.C5",
            "G6c.C6"
          ]
        }
      ]
    },
    {
      "gate_id": "I1",
      "id": "VETO-I1",
      "items": [
        {
          "key": "R1",
          "text": "未定级、止血未验证就宣布恢复",
          "trigger": "(!incident.graded || !incident.mitigation_verified) && incident.recovery_announced == true",
          "trigger_checks": [
            "I1.C1",
            "I1.C2"
          ]
        },
        {
          "key": "R2",
          "text": "P0 未同步业务方",
          "trigger": "incident.grade == 'P0' && notified_minutes > 30",
          "trigger_checks": [
            "I1.C4"
          ]
        }
      ]
    },
    {
      "gate_id": "I2",
      "id": "VETO-I2",
      "items": [
        {
          "key": "R1",
          "text": "监控未观察即关闭",
          "trigger": "incident.closed && field('C/fix-report.md','observed_minutes') < 60",
          "trigger_checks": [
            "I2.C3"
          ]
        }
      ]
    },
    {
      "gate_id": "I3",
      "id": "VETO-I3",
      "items": [
        {
          "key": "R1",
          "text": "根因落在个人疏忽",
          "trigger": "field('C/rca.md','root_cause.type') == 'human_error' && field('C/rca.md','systemic_cause') == ''",
          "trigger_checks": [
            "I3.C6"
          ]
        },
        {
          "key": "R2",
          "text": "同类故障 30 天内重复发生且无流程变更",
          "trigger": "incident.repeat_within_30d && field('C/rca.md','process_changed') != true",
          "trigger_checks": [
            "I3.C5"
          ]
        }
      ]
    },
    {
      "gate_id": "G1d",
      "id": "VETO-G1d",
      "items": [
        {
          "key": "R1",
          "text": "条款未逐条落位",
          "trigger": "clauses.any_unmapped == true",
          "trigger_checks": [
            "G1d.C1"
          ]
        },
        {
          "key": "R2",
          "text": "必须项无责任人",
          "trigger": "clauses.must_without_owner == true",
          "trigger_checks": [
            "G1d.C3"
          ]
        },
        {
          "key": "R3",
          "text": "范围外需求未剔除",
          "trigger": "clauses.out_of_scope_nonempty && clauses.out_of_scope_signed != true",
          "trigger_checks": [
            "G1d.C4"
          ]
        }
      ]
    },
    {
      "gate_id": "E1",
      "id": "VETO-E1",
      "items": [
        {
          "key": "R1",
          "text": "证据不可复核",
          "trigger": "evidence.any(reviewer == producer)",
          "trigger_checks": [
            "E1.C4"
          ]
        },
        {
          "key": "R2",
          "text": "只有截图无版本与时间",
          "trigger": "evidence.any(screenshot_only && (version == '' || ts == ''))",
          "trigger_checks": [
            "E1.C2"
          ]
        },
        {
          "key": "R3",
          "text": "台账未更新导致到期未复查",
          "trigger": "ledger.overdue_unreviewed == true",
          "trigger_checks": [
            "E1.C3"
          ]
        }
      ]
    }
  ],
  "escalations": [
    {
      "id": "H1",
      "title": "门禁返工额度用尽",
      "trigger": "同一门禁同一检查项连续两次 reject（attempt 额度用尽）",
      "target": "研发负责人与产品负责人",
      "deadline_hours": 24,
      "timeout_default": "缩范围且该 check 挂 blocked",
      "stops_downstream": true,
      "refs": [
        "G1.C1",
        "G4.C2"
      ]
    },
    {
      "id": "H2",
      "title": "不可逆动作逐次人批",
      "trigger": "请求执行 drop_table、delete_data、permission_model_change、external_commitment 或 regulator_notice 任一动作",
      "target": "研发负责人与业务方",
      "deadline_hours": 4,
      "timeout_default": "不动（保持当前状态）",
      "stops_downstream": true,
      "refs": [
        "D",
        "S4"
      ]
    },
    {
      "id": "H3",
      "title": "发布窗口外发布",
      "trigger": "申请在变更窗口外执行生产发布",
      "target": "研发负责人",
      "deadline_hours": 4,
      "timeout_default": "停在当前档（不发布）",
      "stops_downstream": true,
      "refs": [
        "G7"
      ]
    },
    {
      "id": "H4",
      "title": "范围变更超阈值",
      "trigger": "需求范围扩大超过原目标用户/验收标准边界",
      "target": "产品负责人",
      "deadline_hours": 24,
      "timeout_default": "缩范围（不扩大范围）",
      "stops_downstream": true,
      "refs": [
        "G1",
        "G2"
      ]
    },
    {
      "id": "H5",
      "title": "对外公告/客户通知/监管回复发送",
      "trigger": "需要对外发送公告、客户通知或监管回复",
      "target": "业务负责人",
      "deadline_hours": 12,
      "timeout_default": "只出草稿（不发送）",
      "stops_downstream": true,
      "refs": [
        "G7",
        "D"
      ]
    },
    {
      "id": "H6",
      "title": "判定标准或手册版本修订",
      "trigger": "需要修改判定标准、检查项或手册版本",
      "target": "手册 owner",
      "deadline_hours": 48,
      "timeout_default": "按现行版本执行（不动）",
      "stops_downstream": true,
      "refs": [
        "ALL"
      ]
    },
    {
      "id": "H7",
      "title": "同一检查连续修复两次仍失败",
      "trigger": "单一检查项连续修复 2 次仍 fail",
      "target": "模块 owner",
      "deadline_hours": 24,
      "timeout_default": "不再自修并挂 blocked",
      "stops_downstream": true,
      "refs": [
        "G1.C1"
      ]
    },
    {
      "id": "H8",
      "title": "合规条款解释存在歧义",
      "trigger": "合规条款或技术债条款解释存在歧义",
      "target": "合规/法务 owner",
      "deadline_hours": 24,
      "timeout_default": "按必须做处理",
      "stops_downstream": true,
      "refs": [
        "G1d.C2"
      ]
    },
    {
      "id": "H9",
      "title": "敏感数据访问或导出",
      "trigger": "申请访问或导出敏感数据",
      "target": "数据 owner 与合规 owner",
      "deadline_hours": 4,
      "timeout_default": "不动（不导出）",
      "stops_downstream": true,
      "refs": [
        "G2",
        "D"
      ]
    },
    {
      "id": "H10",
      "title": "自动回滚失败",
      "trigger": "R3 自动回滚执行失败或未能恢复到上一稳定版本",
      "target": "研发负责人与值班负责人",
      "deadline_hours": 1,
      "timeout_default": "暂停 L3 资格并回滚到上一稳定版本",
      "stops_downstream": true,
      "refs": [
        "G7",
        "R3"
      ]
    },
    {
      "id": "H11",
      "title": "请求等级超风险上限",
      "trigger": "请求的自动化等级高于风险上限（如权限敏感 L3 自发布）",
      "target": "研发负责人",
      "deadline_hours": 4,
      "timeout_default": "降为 L1 只出方案",
      "stops_downstream": true,
      "refs": [
        "G4",
        "G7"
      ]
    },
    {
      "id": "H12",
      "title": "生产数据直接修改申请",
      "trigger": "申请绕过变更流程直接修改生产数据",
      "target": "研发负责人与业务方",
      "deadline_hours": 4,
      "timeout_default": "不动（不修改）",
      "stops_downstream": true,
      "refs": [
        "G7",
        "D"
      ]
    },
    {
      "id": "H13",
      "title": "外部依赖交付超期",
      "trigger": "外部团队或第三方依赖交付超期且影响关键路径",
      "target": "项目负责人",
      "deadline_hours": 24,
      "timeout_default": "停在当前档",
      "stops_downstream": true,
      "refs": [
        "S4"
      ]
    },
    {
      "id": "H14",
      "title": "P0/P1 故障期间误走 A 流程",
      "trigger": "incident.status=open 且 grade 为 P0/P1，同时另一事项仍在 A 流程推进",
      "target": "值班负责人与研发负责人",
      "deadline_hours": 0.5,
      "timeout_default": "转 C 流程止血，原事项暂停",
      "stops_downstream": true,
      "refs": [
        "A",
        "C"
      ]
    },
    {
      "id": "H15",
      "title": "RCA 超过 24 小时未产出",
      "trigger": "incident_at 起 24 小时内 C/rca.md 不存在",
      "target": "研发负责人",
      "deadline_hours": 24,
      "timeout_default": "立即补件，本轮不得 done",
      "stops_downstream": true,
      "refs": [
        "I3.C1"
      ]
    },
    {
      "id": "H16",
      "title": "根因停在个人疏忽",
      "trigger": "C/rca.md 的 root_cause.type=human_error 且未给出系统性原因",
      "target": "研发负责人与手册 owner",
      "deadline_hours": 24,
      "timeout_default": "挂 conditional，本轮不得 done",
      "stops_downstream": true,
      "refs": [
        "I3.C6"
      ]
    },
    {
      "id": "H17",
      "title": "人工答复超时升级",
      "trigger": "升级单到达时限仍未获人工答复",
      "target": "上一级负责人",
      "deadline_hours": 72,
      "timeout_default": "按该升级单声明超时默认动作执行（只取更保守项）",
      "stops_downstream": true,
      "refs": [
        "ALL"
      ]
    }
  ],
  "capabilities": [
    {
      "key": "branch_protection",
      "name": "分支保护",
      "evidence": "process/capabilities.yaml#branch_protection",
      "if_missing": {
        "level_cap": "L2",
        "effect": "G5.C6 改为人工核对并附本地记录"
      }
    },
    {
      "key": "ci_pipeline",
      "name": "CI 流水线",
      "evidence": "process/capabilities.yaml#ci_pipeline",
      "if_missing": {
        "level_cap": "L2",
        "effect": "G5.C4 改为人工核对并附本地记录"
      }
    },
    {
      "key": "env_matrix",
      "name": "环境矩阵",
      "evidence": "process/capabilities.yaml#env_matrix",
      "if_missing": {
        "forbid_level": "L3",
        "effect": "禁止 L3 自发布"
      }
    },
    {
      "key": "test_data",
      "name": "测试数据",
      "evidence": "process/capabilities.yaml#test_data",
      "if_missing": {
        "level_cap": "L2",
        "effect": "依赖测试数据的检查项改为人工核对并附本地记录"
      }
    },
    {
      "key": "gray_release",
      "name": "灰度发布",
      "evidence": "process/capabilities.yaml#gray_release",
      "if_missing": {
        "forbid_level": "L3",
        "effect": "G7.C3 改为人工核对，禁止 L3 自发布"
      }
    },
    {
      "key": "monitoring",
      "name": "监控告警",
      "evidence": "process/capabilities.yaml#monitoring",
      "if_missing": {
        "level_cap": "L2",
        "effect": "G7.C2 一律 fail"
      }
    },
    {
      "key": "artifact_version",
      "name": "产物版本化",
      "evidence": "process/capabilities.yaml#artifact_version",
      "if_missing": {
        "level_cap": "L1",
        "effect": "T14 不成立并全部事项降 L1"
      }
    }
  ],
  "metrics": [
    {
      "id": "M-01",
      "key": "first_pass_rate",
      "name": "门禁一次通过率",
      "formula": "首次判定 decision=pass 的门禁数 / 已判定门禁总数",
      "target": ">= 0.70",
      "source": "gates/*.yaml"
    },
    {
      "id": "M-02",
      "key": "rework_rate",
      "name": "返工率",
      "formula": "attempt>1 的检查项数 / 已判定检查项总数",
      "target": "<= 0.30",
      "source": "gates/*.yaml + log.jsonl"
    },
    {
      "id": "M-03",
      "key": "gate_cycle_time",
      "name": "平均门禁周期（小时）",
      "formula": "Σ(门禁结论 ts - 所属阶段开始 ts) / 门禁数",
      "target": "<= 24h",
      "source": "gates/*.yaml + log.jsonl"
    },
    {
      "id": "M-04",
      "key": "escaped_defect_rate",
      "name": "逃逸缺陷率",
      "formula": "发布后发现的缺陷数 / 发布前已关闭缺陷数",
      "target": "<= 0.10",
      "source": "defects"
    },
    {
      "id": "M-05",
      "key": "escalation_resolution_rate",
      "name": "升级单按期闭环率",
      "formula": "在时限内答复并关闭的升级单数 / 升级单总数",
      "target": ">= 0.90",
      "source": "escalations/*.md"
    },
    {
      "id": "M-06",
      "key": "evidence_completeness",
      "name": "证据完整率",
      "formula": "满足 T18 三字段且可打开的证据数 / 证据总数",
      "target": "== 1.00",
      "source": "evidence/"
    },
    {
      "id": "M-07",
      "key": "regression_automation_coverage",
      "name": "高频回归自动化覆盖率",
      "formula": "已自动化高频回归用例数 / 高频回归用例总数",
      "target": ">= 0.70",
      "source": "S6/exec.yaml"
    },
    {
      "id": "M-08",
      "key": "auto_rollback_success_rate",
      "name": "自动回滚成功率",
      "formula": "recovered_at 非空的 auto_rollbacks 条数 / auto_rollbacks 总条数",
      "target": ">= 0.95",
      "source": "S7/gray.yaml"
    }
  ],
  "rules": [
    {
      "id": "T08",
      "name": "三方人签",
      "definition": "测试验收人签必须同时含产品、测试、研发三方带姓名与时间戳的记录。",
      "expression": "approvals.roles_superset(['product','qa','engineering']) && approvals.all_have_name_and_ts()"
    },
    {
      "id": "T14",
      "name": "备份与恢复演练",
      "definition": "涉及数据变更或不可逆动作前，须有备份点与恢复演练证据，且 artifact_version 能力为 true。",
      "expression": "exists('process/backup.yaml') && exists('process/restore-drill.yaml') && capabilities.artifact_version"
    },
    {
      "id": "T15",
      "name": "冒烟判据",
      "definition": "冒烟必须 total >= 10 且 pass_rate == 1.00；任一不满足即判 fail。",
      "expression": "smoke.total >= 10 && smoke.pass_rate == 1.00"
    },
    {
      "id": "T18",
      "name": "证据三字段",
      "definition": "每份证据必须含 ts、version、producer 三字段，缺任一项即该检查项记 fail；证据文件须可打开。",
      "expression": "evidence.ts && evidence.version && evidence.producer && evidence.readable"
    },
    {
      "id": "T21",
      "name": "勾选式定级",
      "definition": "故障必须按影响面 users、funds、data、duration 四项勾选得出 P0–P3，不接受自由描述文本。",
      "expression": "incident.grade in ['P0','P1','P2','P3'] && incident.impact.users != null && incident.impact.funds != null && incident.impact.data != null && incident.impact.duration != null"
    }
  ],
  "failure_actions": [
    {
      "code": "R1",
      "name": "返工",
      "description": "退回失败检查项所属步骤重做，消耗 1 次 attempt 额度（同一门禁最多 2 次返工）。",
      "counts_attempt": true,
      "stops_downstream": false
    },
    {
      "code": "R2",
      "name": "升级",
      "description": "按接管点开升级单并立即停手，不消耗普通返工额度，人工关闭或答复前不得继续下游动作。",
      "counts_attempt": false,
      "stops_downstream": true
    },
    {
      "code": "R3",
      "name": "回滚",
      "description": "回滚到上一稳定版本或上一灰度档，并写 S7/gray.yaml 的 auto_rollbacks 记录。",
      "counts_attempt": false,
      "stops_downstream": true
    }
  ]
};
