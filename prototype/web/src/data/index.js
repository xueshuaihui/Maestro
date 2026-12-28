// 原型数据源：与 maestro_ai_organization_prototype.html 中的示例数据保持一致

export const EMPLOYEES = [
  { id: 'pm', name: '林知夏', title: '产品经理', role: '需求分析 · 产品规划', color: 'purple', initial: '知', task: '完善权限系统 PRD', status: 'review', cli: 'Codex CLI', team: '产品团队' },
  { id: 'arch', name: '周屿', title: '研发负责人', role: '系统架构 · 技术决策', color: 'blue', initial: '屿', task: '权限模型与技术方案', status: 'running', cli: 'Claude Code', team: '研发团队' },
  { id: 'fe', name: '陈一诺', title: '前端工程师', role: 'React · 交互实现', color: 'green', initial: '诺', task: '权限管理配置界面', status: 'running', cli: 'Codex CLI', team: '研发团队' },
  { id: 'be', name: '许闻舟', title: '后端工程师', role: 'API · 数据建模', color: 'amber', initial: '舟', task: '权限 API 与数据模型', status: 'running', cli: 'Claude Code', team: '研发团队' },
  { id: 'qa', name: '沈予安', title: 'QA 工程师', role: '测试设计 · 质量验证', color: 'rose', initial: '安', task: '等待前后端联调', status: 'waiting', cli: 'Codex CLI', team: '质量团队' },
  { id: 'devops', name: '顾行之', title: 'DevOps 工程师', role: '构建 · 部署 · 监控', color: 'blue', initial: '行', task: '维护本地测试环境', status: 'idle', cli: '—', team: '运维团队' },
];

export const TASKS = [
  { id: 'MA-24', title: '权限管理 API 与数据模型', desc: '实现角色、资源、权限关系及校验接口。', status: 'doing', priority: '高', owner: 'be', tags: ['后端', 'API'] },
  { id: 'MA-25', title: '权限管理配置界面', desc: '组织成员、角色和资源权限配置。', status: 'doing', priority: '高', owner: 'fe', tags: ['前端', '交互'] },
  { id: 'MA-26', title: '统一权限模型技术方案', desc: '确定 RBAC 模型与扩展边界。', status: 'review', priority: '中', owner: 'arch', tags: ['架构', '评审'] },
  { id: 'MA-27', title: '权限验收用例设计', desc: '覆盖组织隔离、角色继承和越权场景。', status: 'todo', priority: '中', owner: 'qa', tags: ['QA', '测试'] },
  { id: 'MA-28', title: '更新项目权限开发文档', desc: '同步 API 契约、数据字典和变更说明。', status: 'done', priority: '低', owner: 'pm', tags: ['文档'] },
  { id: 'MA-29', title: '补充审计日志字段', desc: '明确操作者、资源、动作和结果字段。', status: 'todo', priority: '中', owner: 'be', tags: ['后端', '审计'] },
];

export const NODES = [
  { id: 'n1', name: '需求澄清与 PRD', type: 'Agent Task', owner: 'pm', status: 'done', x: 2, y: 13, desc: '多角度分析需求并形成已确认 PRD。', output: '权限系统 PRD v1.2', detail: '输入产品目标、现有项目知识；输出需求文档、用户故事和验收标准。' },
  { id: 'n2', name: '架构设计', type: 'Agent Task', owner: 'arch', status: 'done', x: 27, y: 13, desc: '定义权限模型、接口和数据结构。', output: '技术方案 / API 契约', detail: '完成 RBAC 模型、数据表设计、API 契约和关键技术决策。' },
  { id: 'n3', name: '前端开发', type: 'Parallel Task', owner: 'fe', status: 'running', x: 53, y: 2, desc: '实现权限配置与成员管理界面。', output: '前端代码变更', detail: '按 API 契约实现角色、资源与权限配置页面，提交代码并通过本地检查。' },
  { id: 'n4', name: '后端开发', type: 'Parallel Task', owner: 'be', status: 'running', x: 53, y: 31, desc: '实现权限 API 与数据模型。', output: 'API 与数据库变更', detail: '实现角色管理、权限校验、组织隔离和审计相关接口。' },
  { id: 'n5', name: '集成与联调', type: 'Handoff', owner: 'arch', status: 'waiting', x: 77, y: 13, desc: '对齐前后端接口并完成集成。', output: '集成版本', detail: '等待前端与后端开发成果就绪，检查接口契约并完成集成。' },
  { id: 'n6', name: 'QA 验证', type: 'Test', owner: 'qa', status: 'waiting', x: 77, y: 38, desc: '执行功能、权限与回归测试。', output: '测试报告', detail: '执行验收用例、越权测试和端到端客户端验证。' },
];

export const FLOW_PATHS = [
  'M185 85 C220 85 225 85 270 85',
  'M435 85 C470 85 475 35 530 35',
  'M435 85 C470 85 475 185 530 185',
  'M695 35 C740 35 735 85 770 85',
  'M695 185 C740 185 735 85 770 85',
  'M850 125 C850 160 850 200 850 250',
];

export const PROJECTS = [
  { name: 'Maestro 产品研发', status: '执行中', statusColor: 'green', sub: '权限管理 · 迭代 I1', percent: 68, bar: '#6e80dc', members: '4 名员工' },
  { name: '客户门户重构', status: '正常', statusColor: 'blue', sub: '前端体验升级', percent: 42, bar: '#6e80dc', members: '3 名员工' },
  { name: '自动化测试平台', status: '待审批', statusColor: 'amber', sub: '测试环境部署方案', percent: 85, bar: '#c99a52', members: '2 名员工' },
];

export const OVERVIEW_ACTIVITIES = [
  { icon: 'file', title: '研发负责人 发布了《权限模型技术方案》', sub: '关联：实现组织权限管理系统', time: '3 分钟前' },
  { icon: 'git', title: '后端工程师 提交了 API 开发变更', sub: 'feature/MA-24 · 5 个文件变更', time: '12 分钟前' },
  { icon: 'messages', title: 'QA 工程师 向研发负责人发起了联调问题', sub: '等待接口契约确认', time: '18 分钟前' },
];

export const ATTENTION_ITEMS = [
  { icon: 'alert', title: '确认权限模型中的角色继承规则', sub: '研发负责人 · 技术决策', action: 'approve', label: '查看' },
  { icon: 'file', title: '审阅权限管理 PRD v1.2', sub: '产品经理 · 需求确认', action: 'approve', label: '查看' },
  { icon: 'shield', title: '授权本地测试环境网络访问', sub: '执行环境 · 权限申请', action: 'navigate', page: 'runtime', label: '查看' },
];

export const WORK_PLAN = [
  { icon: 'check', title: '需求澄清与 PRD', sub: '林知夏 · PRD v1.2 已确认', status: '已完成', color: 'green', tone: 'success' },
  { icon: 'check', title: '架构设计', sub: '周屿 · 技术方案和 API 契约已发布', status: '已完成', color: 'green', tone: 'success' },
  { icon: 'code', title: '前后端并行开发', sub: '陈一诺、许闻舟 · 正在执行', status: '执行中', color: 'blue', tone: 'info' },
  { icon: 'check', title: '集成、QA 与验收', sub: '等待开发成果交付', status: '等待中', color: 'amber', tone: 'warning' },
];

export const ARTIFACTS = [
  { icon: 'PRD', tone: 'blue', name: '权限管理系统 PRD v1.2', desc: '林知夏 · 需求文档 · 10:15 更新', status: '已确认', statusColor: 'green', action: '预览' },
  { icon: 'DOC', tone: 'orange', name: '权限模型与技术方案', desc: '周屿 · 技术设计 · 10:42 更新', status: '已发布', statusColor: 'blue', action: '预览' },
  { icon: 'API', tone: 'green', name: '权限 API 契约', desc: '许闻舟 · 接口文档 · 11:06 更新', status: '已发布', statusColor: 'green', action: '预览' },
  { icon: 'GIT', tone: 'blue', name: '后端开发变更 · feature/MA-24', desc: '许闻舟 · Git 提交 · 11:12 更新', status: '待审查', statusColor: 'amber', action: '查看 Diff' },
  { icon: 'QA', tone: 'orange', name: '权限系统验收测试计划', desc: '沈予安 · 测试文档 · 09:55 更新', status: '草稿', statusColor: '', action: null },
];

export const ORG_TEAMS = [
  { name: '产品团队', desc: '产品研究与需求定义', members: ['pm'], color: 'purple' },
  { name: '研发团队', desc: '架构设计与软件开发', members: ['arch', 'fe', 'be'], color: 'blue' },
  { name: '质量团队', desc: '测试、验证与质量保障', members: ['qa'], color: 'green' },
  { name: '运维团队', desc: '环境、部署与运行维护', members: ['devops'], color: 'amber' },
];

export const ROLES = [
  { name: '产品经理', desc: '需求分析、用户研究、PRD', team: '产品团队' },
  { name: '研发负责人', desc: '架构设计、技术决策、任务拆分', team: '研发团队' },
  { name: '前端工程师', desc: '交互实现、组件开发、前端测试', team: '研发团队' },
  { name: '后端工程师', desc: 'API、数据建模、业务逻辑', team: '研发团队' },
  { name: 'QA 工程师', desc: '测试设计、质量验证、缺陷管理', team: '质量团队' },
  { name: 'DevOps 工程师', desc: '构建、部署、环境和监控', team: '运维团队' },
];

export const WORKFLOW_TEMPLATES = [
  { name: '完整软件研发流程', desc: '从 PRD、架构设计到开发、测试和交付。', nodes: '8 个节点', tag: '推荐' },
  { name: '从想法到 PRD', desc: '多产品 Agent 分析、评审并形成需求文档。', nodes: '5 个节点', tag: '产品' },
  { name: 'Bug 修复流程', desc: '缺陷复现、定位、修复、回归验证。', nodes: '6 个节点', tag: '工程' },
  { name: '技术重构流程', desc: '代码分析、重构计划、实施和质量验证。', nodes: '7 个节点', tag: '工程' },
  { name: '软件发布流程', desc: '发布检查、部署审批、部署和验证。', nodes: '5 个节点', tag: '运维' },
  { name: '线上故障处理', desc: '异常分析、恢复、验证和复盘。', nodes: '6 个节点', tag: '运维' },
];

export const WORKFLOW_RUNS = [
  { name: 'RUN-014 · 实现组织权限管理系统', sub: '完整软件研发流程 · 研发团队 · 4 名员工', status: '运行中', color: 'green', action: '打开' },
  { name: 'RUN-013 · 客户门户前端重构', sub: '快速功能开发 · 产品研发团队', status: '已完成', color: 'green', action: '查看' },
  { name: 'RUN-012 · 自动化测试环境部署', sub: '软件发布流程 · 运维团队', status: '等待审批', color: 'amber', action: '查看' },
];

export const ROOMS = [
  { name: '研发团队协作室', desc: '权限管理需求 · 研发负责人、前端、后端、QA', members: '4 名员工', note: '有 1 个待回复问题', status: '活跃', statusColor: 'green' },
  { name: '产品需求评审室', desc: 'Maestro 产品研发 · PRD 评审与决策', members: '3 名员工', note: 'PRD v1.2 已确认', status: '有更新', statusColor: 'blue' },
  { name: '质量与发布协作室', desc: '自动化测试平台 · 测试与发布', members: '2 名员工', note: '等待测试环境授权', status: '有更新', statusColor: 'blue' },
];

export const COLLAB_INBOX = [
  { icon: 'help', title: '后端工程师 · 接口问题', body: '角色列表接口是否一次性返回资源权限树，还是按需加载？', meta: '问题 · 需要你确认 · MA-2026-014', action: 'replyQuestion', label: '回复', bg: '#edf3ff' },
  { icon: 'shield', title: '研发负责人 · 技术决策', body: '第一阶段是否采用组织内角色组合，不实现任意多级继承？', meta: '决策 · 等待审批 · MA-2026-014', action: 'approve', label: '审查', bg: '#fff5e5' },
  { icon: 'git', title: '后端工程师 → 前端工程师', body: '权限 API 契约和数据模型已发布，请确认接收联调任务。', meta: '交接 · 等待接收 · MA-2026-014', action: 'handoff', label: '查看交接', bg: '#f2edfb' },
];

export const KNOWLEDGE_SPACES = [
  { icon: 'building', name: '组织知识库', desc: '组织制度、角色职责、协作规范', count: '24 项' },
  { icon: 'briefcase', name: 'Maestro 项目知识', desc: '产品需求、架构设计、代码规范', count: '38 项' },
  { icon: 'brain', name: '执行经验库', desc: '失败原因、解决方案、质量经验', count: '12 项' },
];

export const KNOWLEDGE_UPDATES = [
  { name: '权限模型技术决策', sub: '周屿 · 已确认 · 10:42' },
  { name: '前端组件规范', sub: '研发团队 · 已发布 · 昨天' },
  { name: 'ACP Session 恢复验证经验', sub: '执行环境 · 待确认 · 昨天' },
];

export const DEVICES = [
  { logo: 'MAC', name: 'Mac Studio · 本机', meta: 'macOS · Runtime Worker 1.0.3', features: ['本地执行', '2 个并发任务', '心跳正常'], cli: 'Agent CLI：3 个' },
  { logo: 'MBP', name: 'MacBook Pro · 研发设备', meta: 'macOS · Runtime Worker 1.0.3', features: ['远程执行', '2 个并发任务', '心跳正常'], cli: 'Agent CLI：1 个' },
];

export const CLI_ROWS = [
  { logo: 'CX', name: 'Codex CLI', desc: 'ACP Adapter · v0.4 · Mac Studio', status: '已验证', color: 'green' },
  { logo: 'CC', name: 'Claude Code', desc: 'Native Adapter · v2.x · Mac Studio', status: '已验证', color: 'green' },
  { logo: 'CU', name: 'Cursor Agent', desc: 'Generic Process Adapter · MacBook Pro', status: '待验证', color: 'amber' },
  { logo: 'AG', name: '自定义 Agent', desc: 'Custom Adapter · Mac Studio', status: '已验证', color: 'green' },
];

export const CAPABILITIES = [
  { name: 'Host 启动', status: '已验证' },
  { name: 'Session Create', status: '已验证' },
  { name: 'Session Resume', status: '已验证' },
  { name: 'Permission', status: '已验证' },
  { name: 'Streaming', status: '已验证' },
  { name: 'Multi-session', status: '待验证' },
];

export const QUALITY_GATES = [
  { name: 'PRD 验收标准完整性', sub: '需求阶段 · 必须通过', status: '通过', color: 'green' },
  { name: '代码静态检查', sub: '开发阶段 · 必须通过', status: '通过', color: 'green' },
  { name: '端到端客户端验证', sub: 'QA 阶段 · 必须通过', status: '待执行', color: 'amber' },
  { name: '高风险权限操作审批', sub: '执行前 · 人工审批', status: '已启用', color: 'blue' },
];

export const QUALITY_APPROVALS = [
  { name: '合并权限管理后端分支', sub: 'MA-24 · 代码合并审批' },
  { name: '允许测试环境访问指定网络', sub: 'Runtime · 网络访问授权' },
];

export const CHAT_BASE = {
  arch: [
    { who: 'agent', name: '周屿', text: '我已经完成权限系统的整体技术方案，建议采用 RBAC 为基础，并预留资源属性扩展能力。接口契约和数据模型已整理为文档。', time: '10:42' },
    { who: 'mine', name: '你', text: '角色继承是否需要支持多级？请评估复杂度和维护成本。', time: '10:46' },
    { who: 'agent', name: '周屿', text: '建议第一阶段仅支持组织内角色组合，不做任意多级继承。这样权限计算更可控，后续可以基于实际业务需求扩展。', time: '10:48' },
  ],
  fe: [{ who: 'agent', name: '陈一诺', text: '权限管理页面的基本结构已经搭建完成，目前正在接入角色列表和资源权限配置。', time: '10:32' }],
  be: [{ who: 'agent', name: '许闻舟', text: '权限 API 的主要接口已实现，正在补充组织隔离校验和审计字段。', time: '10:35' }],
  pm: [{ who: 'agent', name: '林知夏', text: 'PRD v1.2 已完成修订，需求范围和验收标准已与研发负责人对齐。', time: '09:50' }],
  qa: [{ who: 'agent', name: '沈予安', text: '我已经准备好权限模块测试用例，等待前后端集成版本。', time: '10:20' }],
  devops: [{ who: 'agent', name: '顾行之', text: '本地测试环境运行正常，当前没有待处理事项。', time: '09:10' }],
};

export const ROOM_FEED = [
  {
    id: 'r1', who: '周屿 · 研发负责人', initial: '屿', color: 'purple', time: '10:42', tag: '成果发布', tagColor: 'green', highlight: true,
    text: '权限模型和 API 契约已完成。前后端请基于这份接口规范并行实现，遇到契约问题直接在此发起讨论。',
    actions: [{ label: '查看技术方案', action: 'viewArtifact' }, { label: '查看工作流节点', action: 'openNode' }],
  },
  {
    id: 'r2', who: '许闻舟 · 后端工程师', initial: '舟', color: 'amber', time: '10:51', tag: '问题', tagColor: 'amber',
    text: '角色列表接口已完成。想确认前端是否需要一次性返回资源权限树，还是按需加载？',
    actions: [{ label: '回复问题', action: 'replyQuestion' }, { label: '转交研发负责人', action: 'delegate' }],
  },
  {
    id: 'r3', who: '陈一诺 · 前端工程师', initial: '诺', color: 'green', time: '11:03', tag: '答复', tagColor: 'blue',
    text: '建议资源树按需加载，避免组织资源较多时初始化过慢。我会按该方案先实现前端交互。', actions: [],
  },
  {
    id: 'r4', who: 'Maestro 协作中心', initial: '↗', color: 'system', time: '11:04', tag: '交接记录', tagColor: 'purple',
    text: '已将「资源树按需加载」记录为本次接口协作决策，并关联到前端与后端开发任务。',
    actions: [{ label: '查看决策记录', action: 'viewDecision' }],
  },
];

export const SEARCH_ITEMS = [
  { label: '组织总览', page: 'overview' },
  { label: '工作与项目', page: 'work' },
  { label: 'Agent 协作', page: 'collab' },
  { label: 'AI 组织', page: 'org' },
  { label: '工作流中心', page: 'workflow' },
  { label: '执行环境', page: 'runtime' },
  { label: '权限管理需求', page: 'work' },
  { label: '研发负责人 · 周屿', page: 'collab' },
];

export const PAGE_NAMES = {
  overview: '组织总览',
  work: '工作与项目',
  collab: 'Agent 协作',
  org: 'AI 组织',
  workflow: '工作流中心',
  knowledge: '知识中心',
  runtime: '执行环境',
  quality: '质量与治理',
};

export const findEmployee = (id) => EMPLOYEES.find((e) => e.id === id) || EMPLOYEES[0];

export const statusLabel = (status) =>
  status === 'running' ? '执行中' : status === 'waiting' ? '等待中' : status === 'review' ? '待确认' : '空闲';

export const statusColor = (status) =>
  status === 'running' ? 'green' : status === 'waiting' ? 'amber' : undefined;

export const taskStatusLabel = (status) =>
  status === 'done' ? '已完成' : status === 'doing' ? '执行中' : status === 'review' ? '待审查' : '待处理';

export const nodeStatusLabel = (status) =>
  status === 'done' ? '已完成' : status === 'running' ? '执行中' : '等待中';

export const nodeStatusShort = (status) =>
  status === 'done' ? '完成' : status === 'running' ? '执行中' : '等待';

export const nodeStatusColor = (status) =>
  status === 'done' ? 'green' : status === 'running' ? 'blue' : 'amber';
