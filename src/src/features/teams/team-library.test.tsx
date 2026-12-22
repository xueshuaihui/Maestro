import test from "node:test";
import assert from "node:assert/strict";

import { renderToStaticMarkup } from "react-dom/server";

import type {
  AppError,
  AssetView,
  BuiltinJobView,
  IpcClient,
  TeamMemberView,
} from "../../shared/api/ipc.js";
import {
  TeamLibraryPage,
  parseEmployeeIds,
  validateTeamCreateInput,
} from "./TeamLibraryPage.js";
import {
  draftTeams,
  isJobAdopted,
  jobBadges,
  pickSelectedTeam,
} from "./team-library-model.js";
import {
  AppErrorAlert,
  BuiltinJobDetail,
  BuiltinJobsPanel,
  TeamMembersTable,
  type BuiltinJobsPanelProps,
  type TeamMembersTableProps,
} from "./team-library-panels.js";

function makeJob(jobKey: string, name: string): BuiltinJobView {
  return {
    job_key: jobKey,
    name,
    role_id: `builtin:${jobKey}`,
    role_version_id: `builtin:${jobKey}:v1`,
    role_status: "published",
    version_status: "published",
    definition: `${name}的岗位定义`,
    responsibility: `${name}的岗位职责第一行\n${name}的岗位职责第二行`,
    capability_requirements: [`${name}能力要求一`, `${name}能力要求二`],
    skills: [`${name}技能一`, `${name}技能二`],
    prompt: `你是${name}Agent\n第一条提示词：输出可落地方案\n第二条提示词：保留换行`,
    execution_rules: `1. ${name}执行规则一\n2. ${name}执行规则二`,
    skill_catalog: `- ${name}配套技能一\n- ${name}配套技能二`,
  };
}

const PRODUCT_MANAGER = makeJob("product_manager", "产品经理");
const FRONTEND_ENGINEER = makeJob("frontend_engineer", "前端开发工程师");

const JOBS: readonly BuiltinJobView[] = [
  PRODUCT_MANAGER,
  makeJob("ui_ux_designer", "UI/UX设计师"),
  FRONTEND_ENGINEER,
  makeJob("backend_engineer", "后端开发工程师"),
  makeJob("qa_engineer", "质量测试工程师"),
  makeJob("data_analyst", "数据分析师"),
  makeJob("user_operations", "用户运营专员"),
  makeJob("content_operations", "内容运营专员"),
  makeJob("growth_marketing", "增长营销专员"),
  makeJob("technical_support", "技术支持工程师"),
];

function member(partial: {
  readonly team_member_id: string;
  readonly employee_id: string;
  readonly display_name: string;
  readonly priority?: number;
  readonly is_backup?: boolean;
  readonly enabled?: boolean;
  readonly role_version_id?: string | null;
  readonly role_id?: string | null;
  readonly job_key?: string | null;
  readonly role_name?: string | null;
}): TeamMemberView {
  return {
    team_member_id: partial.team_member_id,
    employee_id: partial.employee_id,
    display_name: partial.display_name,
    priority: partial.priority ?? 1,
    is_backup: partial.is_backup ?? false,
    enabled: partial.enabled ?? true,
    role_version_id: partial.role_version_id ?? null,
    role_id: partial.role_id ?? null,
    job_key: partial.job_key ?? null,
    role_name: partial.role_name ?? null,
  };
}

function team(partial: {
  readonly asset_id: string;
  readonly version_id: string;
  readonly status: string;
  readonly members?: readonly TeamMemberView[];
}): AssetView {
  return {
    asset_id: partial.asset_id,
    version_id: partial.version_id,
    status: partial.status,
    deprecated_at: null,
    deprecated_by: null,
    superseded_by_version_id: null,
    ...(partial.members === undefined ? {} : { members: partial.members }),
  };
}

const DRAFT_TEAM = team({ asset_id: "team-asset-1", version_id: "team-v1", status: "draft" });
const SIGNED_TEAM = team({ asset_id: "team-asset-2", version_id: "team-v2", status: "published" });

const ADOPTED_MEMBER = member({
  team_member_id: "tm-1",
  employee_id: "emp-1",
  display_name: "张三",
  role_version_id: PRODUCT_MANAGER.role_version_id,
  role_id: PRODUCT_MANAGER.role_id,
  job_key: PRODUCT_MANAGER.job_key,
  role_name: PRODUCT_MANAGER.name,
});

const CUSTOM_MEMBER = member({
  team_member_id: "tm-2",
  employee_id: "emp-2",
  display_name: "李四",
  priority: 2,
  is_backup: true,
  enabled: false,
  role_name: "自研设计师",
});

const BASE_PANEL_PROPS: BuiltinJobsPanelProps = {
  jobs: JOBS,
  loading: false,
  error: null,
  selectedJobKey: null,
  onSelectJob: () => undefined,
  drafts: [DRAFT_TEAM],
  targetTeam: DRAFT_TEAM,
  onSelectTarget: () => undefined,
  members: [],
  busy: false,
  outcome: null,
  onAdopt: () => undefined,
};

function renderPanel(overrides: Partial<BuiltinJobsPanelProps> = {}): string {
  const props = { ...BASE_PANEL_PROPS, ...overrides } as BuiltinJobsPanelProps;
  return renderToStaticMarkup(<BuiltinJobsPanel {...props} />);
}

function renderMembers(overrides: Partial<TeamMembersTableProps> = {}): string {
  const props = {
    team: DRAFT_TEAM,
    members: [ADOPTED_MEMBER, CUSTOM_MEMBER],
    loading: false,
    error: null,
    busy: false,
    onRemove: () => undefined,
    ...overrides,
  } as TeamMembersTableProps;
  return renderToStaticMarkup(<TeamMembersTable {...props} />);
}

/** Opening tag of the button whose aria-label carries the context. */
function buttonTag(html: string, ariaLabel: string): string {
  const match = html.match(new RegExp(`<button[^>]*aria-label="${ariaLabel}"[^>]*>`));
  assert.notEqual(match, null, `button with aria-label ${ariaLabel} is missing`);
  return match?.[0] ?? "";
}

const BUILTIN_ERROR: AppError = {
  code: "DAEMON_UNAVAILABLE",
  message: "database is not available or not migrated",
  retryable: true,
  correlation_id: "cid-team-builtin-jobs-1",
};

test("S4-I builtin jobs: renders the 10 built-in jobs with name and job_key", () => {
  const html = renderPanel();
  assert.ok(html.includes("内置岗位（10）"), "section title must carry the real count");
  assert.equal(JOBS.length, 10);
  for (const job of JOBS) {
    assert.ok(html.includes(job.name), `missing job name ${job.name}`);
    assert.ok(html.includes(job.job_key), `missing job_key ${job.job_key}`);
  }
  assert.ok(html.includes("只读"), "read-only badge must be visible");
  assert.ok(html.includes("查看详情"), "detail action must render");
  assert.ok(html.includes(">选用<"), "adopt action must render its plain text");
  assert.ok(html.includes("目标团队草稿"), "draft target selector must render");
  assert.ok(html.includes("team-asset-1"), "draft team asset must be offered as a target");
  // Published teams are not offered as adoption targets.
  assert.ok(!html.includes("team-asset-2"), "published team must not be an adoption target");
});

test("S4-I builtin jobs: non-published role/version statuses carry archive badges", () => {
  const archived: BuiltinJobView = {
    ...PRODUCT_MANAGER,
    job_key: "archived_job",
    name: "归档岗位",
    role_status: "archived",
    version_status: "retired",
  };
  const html = renderPanel({ jobs: [archived] });
  assert.ok(html.includes("只读"));
  assert.ok(html.includes("角色状态：archived"));
  assert.ok(html.includes("版本状态：retired"));
});

test("S4-I builtin jobs: loading state renders the shared StatePanel loading state", () => {
  const html = renderPanel({ jobs: [], loading: true });
  assert.ok(html.includes("Loading…"));
  assert.ok(html.includes('data-panel-state="loading"'));
  assert.ok(html.includes("内置岗位（0）"));
});

test("S4-I builtin jobs: empty state renders 暂无内置岗位", () => {
  const html = renderPanel({ jobs: [], loading: false });
  assert.ok(html.includes("暂无内置岗位"));
  assert.ok(html.includes('data-panel-state="empty"'));
});

test("S4-I builtin jobs: error state shows code, message and correlation_id", () => {
  const html = renderPanel({ jobs: [], error: BUILTIN_ERROR });
  assert.ok(html.includes("ant-alert-error"), "must use an error alert");
  assert.ok(html.includes(BUILTIN_ERROR.code));
  assert.ok(html.includes(BUILTIN_ERROR.message));
  assert.ok(html.includes(`correlation_id=${BUILTIN_ERROR.correlation_id}`));
});

test("S4-I builtin job detail: prompt, execution_rules and skill_catalog render verbatim and read-only", () => {
  const html = renderToStaticMarkup(<BuiltinJobDetail job={PRODUCT_MANAGER} />);
  assert.ok(
    html.includes(`<pre class="mv-pre">${PRODUCT_MANAGER.prompt}</pre>`),
    "prompt must be rendered verbatim inside a pre.mv-pre",
  );
  assert.ok(
    html.includes(`<pre class="mv-pre">${PRODUCT_MANAGER.execution_rules}</pre>`),
    "execution_rules must be rendered verbatim inside a pre.mv-pre",
  );
  assert.ok(
    html.includes(`<pre class="mv-pre">${PRODUCT_MANAGER.skill_catalog}</pre>`),
    "skill_catalog must be rendered verbatim inside a pre.mv-pre",
  );
  assert.equal((html.match(/class="mv-pre"/g) ?? []).length, 3, "exactly three verbatim sections");
  for (const label of ["Agent专属提示词", "执行规则", "配套技能", "只读", "岗位定义", "岗位职责", "核心技能", "能力要求"]) {
    assert.ok(html.includes(label), `detail is missing ${label}`);
  }
  assert.ok(html.includes(PRODUCT_MANAGER.definition));
  assert.ok(html.includes(PRODUCT_MANAGER.responsibility));
  assert.ok(html.includes(PRODUCT_MANAGER.skills[0] ?? "missing"));
  // Read-only guarantee: no editable control of any kind may appear.
  assert.doesNotMatch(html, /<input\b/i, "read-only detail must not contain an input");
  assert.doesNotMatch(html, /<textarea\b/i, "read-only detail must not contain a textarea");
  assert.doesNotMatch(html, /<select\b/i, "read-only detail must not contain a select");
  assert.doesNotMatch(html, /contenteditable/i, "read-only detail must not be editable");
});

test("S4-I builtin jobs: selecting a job shows its read-only detail", () => {
  const html = renderPanel({ selectedJobKey: PRODUCT_MANAGER.job_key });
  assert.ok(html.includes('data-readonly="true"'));
  assert.ok(html.includes(`<pre class="mv-pre">${PRODUCT_MANAGER.prompt}</pre>`));
  assert.ok(html.includes(`<pre class="mv-pre">${PRODUCT_MANAGER.execution_rules}</pre>`));
  assert.ok(html.includes(`<pre class="mv-pre">${PRODUCT_MANAGER.skill_catalog}</pre>`));
});

test("S4-I builtin jobs: an already adopted job shows 已在本团队 and disables only its 选用 button", () => {
  const html = renderPanel({ members: [ADOPTED_MEMBER] });
  assert.ok(html.includes("已在本团队"), "duplicate state badge must appear");
  assert.equal((html.match(/已在本团队/g) ?? []).length, 1, "only the adopted job is marked");
  assert.ok(buttonTag(html, "选用产品经理").includes("disabled"), "adopted job must disable 选用");
  assert.ok(
    !buttonTag(html, "选用前端开发工程师").includes("disabled"),
    "a job that is not adopted stays selectable",
  );
});

test("S4-I builtin jobs: no draft team disables 选用 and asks for a draft team first", () => {
  const html = renderPanel({ drafts: [], targetTeam: null });
  assert.ok(html.includes("暂无草稿团队"));
  for (const job of JOBS) {
    assert.ok(buttonTag(html, `选用${job.name}`).includes("disabled"));
  }
  assert.ok(!buttonTag(html, "查看产品经理详情").includes("disabled"));
});

test("S4-I builtin jobs: success outcome shows employee_id, team_member_id and job name", () => {
  const outcome =
    "state=BUILTIN_JOB_ADOPTED job=产品经理 job_key=product_manager employee_id=emp-42 team_member_id=tm-42";
  const html = renderPanel({ outcome, members: [ADOPTED_MEMBER] });
  assert.ok(html.includes("ant-alert-success"));
  assert.ok(html.includes("state=BUILTIN_JOB_ADOPTED"));
  assert.ok(html.includes("产品经理"));
  assert.ok(html.includes("emp-42"));
  assert.ok(html.includes("tm-42"));
});

test("S4-I team members: draft team table shows member, role, builtin badge and enabled 移除成员", () => {
  const html = renderMembers();
  assert.ok(html.includes("团队成员（2）· team-asset-1"));
  assert.ok(html.includes("tm-1"));
  assert.ok(html.includes("emp-1"));
  assert.ok(html.includes("张三"));
  assert.ok(html.includes("李四"));
  assert.ok(html.includes("产品经理"));
  assert.ok(html.includes("内置 · product_manager"));
  assert.ok(html.includes("自研设计师"));
  assert.ok(html.includes("自建"));
  assert.ok(html.includes("主岗"));
  assert.ok(html.includes("备份"));
  assert.ok(html.includes("启用"));
  assert.ok(html.includes("停用"));
  assert.ok(html.includes("移除仅解除团队成员关系，内置岗位模板与员工档案保留"));
  const builtinRowButton = buttonTag(html, "移除成员张三");
  const customRowButton = buttonTag(html, "移除成员李四");
  assert.ok(!builtinRowButton.includes("disabled"), "draft team must allow removing a member");
  assert.ok(!customRowButton.includes("disabled"), "draft team must allow removing a member");
  assert.ok(html.includes(">移除成员<"));
});

test("S4-I team members: non-draft team disables 移除成员", () => {
  const html = renderMembers({ team: SIGNED_TEAM });
  assert.ok(html.includes("团队成员（2）· team-asset-2"));
  assert.ok(html.includes("当前团队不是草稿"));
  assert.ok(buttonTag(html, "移除成员张三").includes("disabled"));
  assert.ok(buttonTag(html, "移除成员李四").includes("disabled"));
});

test("S4-I team members: loading state renders the shared loading panel", () => {
  const html = renderMembers({ members: [], loading: true });
  assert.ok(html.includes("Loading…"));
  assert.ok(html.includes('data-panel-state="loading"'));
});

test("S4-I team members: empty state renders 暂无成员", () => {
  const html = renderMembers({ members: [], loading: false });
  assert.ok(html.includes("暂无成员"));
  assert.ok(html.includes('data-panel-state="empty"'));
});

test("S4-I team members: error state shows code, message and correlation_id", () => {
  const error: AppError = {
    code: "IPC_INVALID_ARGUMENT",
    message: "team version not found",
    retryable: false,
    correlation_id: "cid-team-members-1",
  };
  const html = renderMembers({ error });
  assert.ok(html.includes("ant-alert-error"));
  assert.ok(html.includes(error.code));
  assert.ok(html.includes(error.message));
  assert.ok(html.includes(`correlation_id=${error.correlation_id}`));
});

test("S4-I error alert: code, message and correlation_id are always shown together", () => {
  const html = renderToStaticMarkup(<AppErrorAlert error={BUILTIN_ERROR} />);
  assert.ok(html.includes(`${BUILTIN_ERROR.code}: ${BUILTIN_ERROR.message}`));
  assert.ok(html.includes(`correlation_id=${BUILTIN_ERROR.correlation_id}`));
  assert.equal(renderToStaticMarkup(<AppErrorAlert error={null} />), "");
});

test("S4-I team library model: draftTeams keeps only draft teams", () => {
  const drafts = draftTeams([DRAFT_TEAM, SIGNED_TEAM]);
  assert.deepEqual(
    drafts.map((entry) => entry.version_id),
    ["team-v1"],
  );
  assert.deepEqual(draftTeams([SIGNED_TEAM]), []);
});

test("S4-I team library model: pickSelectedTeam keeps a live selection, else prefers the first draft", () => {
  assert.equal(pickSelectedTeam([SIGNED_TEAM, DRAFT_TEAM], null)?.version_id, "team-v1");
  assert.equal(pickSelectedTeam([SIGNED_TEAM, DRAFT_TEAM], "team-v2")?.version_id, "team-v2");
  assert.equal(pickSelectedTeam([DRAFT_TEAM], "gone-version")?.version_id, "team-v1");
  assert.equal(pickSelectedTeam([SIGNED_TEAM], null)?.version_id, "team-v2");
  assert.equal(pickSelectedTeam([], "team-v1"), null);
});

test("S4-I team library model: isJobAdopted matches job_key or role_version_id", () => {
  assert.equal(isJobAdopted(PRODUCT_MANAGER, []), false);
  assert.equal(isJobAdopted(PRODUCT_MANAGER, [ADOPTED_MEMBER]), true);
  const versionOnly = member({
    team_member_id: "tm-9",
    employee_id: "emp-9",
    display_name: "仅版本匹配",
    role_version_id: PRODUCT_MANAGER.role_version_id,
  });
  assert.equal(isJobAdopted(PRODUCT_MANAGER, [versionOnly]), true);
  const frontendMember = member({
    team_member_id: "tm-10",
    employee_id: "emp-10",
    display_name: "前端成员",
    job_key: FRONTEND_ENGINEER.job_key,
    role_version_id: FRONTEND_ENGINEER.role_version_id,
  });
  assert.equal(isJobAdopted(PRODUCT_MANAGER, [frontendMember]), false);
  assert.equal(isJobAdopted(FRONTEND_ENGINEER, [frontendMember]), true);
  assert.equal(isJobAdopted(PRODUCT_MANAGER, [CUSTOM_MEMBER]), false);
});

test("S4-I team library model: jobBadges marks read-only and non-published statuses", () => {
  assert.deepEqual(
    jobBadges(PRODUCT_MANAGER).map((badge) => badge.label),
    ["只读"],
  );
  const archived = jobBadges({ role_status: "archived", version_status: "retired" });
  assert.deepEqual(
    archived.map((badge) => badge.label),
    ["只读", "角色状态：archived", "版本状态：retired"],
  );
  assert.equal(archived[0]?.tone, "neutral");
  assert.ok(
    archived.slice(1).every((badge) => badge.tone === "amber"),
    "non-published statuses must be amber badges",
  );
});

test("S4-I team create: a draft team may start with zero members", () => {
  assert.deepEqual(parseEmployeeIds(""), []);
  assert.deepEqual(parseEmployeeIds("  ,  "), []);
  assert.deepEqual(parseEmployeeIds("emp-1, emp-2 ,"), ["emp-1", "emp-2"]);
  // Fresh install: no employees exist yet, so an empty member list must be valid.
  assert.equal(validateTeamCreateInput({ name: "空草稿团队", employeeIds: "" }), null);
  assert.equal(validateTeamCreateInput({ name: "空草稿团队", employeeIds: " , " }), null);
  assert.equal(validateTeamCreateInput({ name: "有成员", employeeIds: "emp-1" }), null);
  // Only a missing name is rejected.
  const missingName = validateTeamCreateInput({ name: "   ", employeeIds: "" });
  assert.notEqual(missingName, null);
  assert.equal(missingName?.code, "IPC_INVALID_ARGUMENT");
  assert.equal(missingName?.correlation_id, "cid-team-form");
});

test("S4-I team library page: create form tells users members may be left empty", () => {
  const stubClient = {} as unknown as IpcClient;
  const html = renderToStaticMarkup(<TeamLibraryPage client={stubClient} />);
  assert.ok(html.includes("可留空"), "placeholder must say members may be left empty");
  assert.ok(html.includes("先创建空草稿团队"), "hint must explain the empty draft -> adopt flow");
  assert.ok(html.includes("内置岗位「选用」加入"), "hint must point at the adopt flow");
});

test("S4-I team library page: SSR initial render shows the builtin jobs loading state", () => {
  const stubClient = {} as unknown as IpcClient;
  const html = renderToStaticMarkup(<TeamLibraryPage client={stubClient} />);
  assert.ok(html.includes("团队库"));
  assert.ok(html.includes("新建团队草稿"));
  assert.ok(html.includes("团队列表（0）"));
  assert.ok(html.includes("内置岗位（0）"));
  assert.ok(html.includes("Loading…"));
  assert.ok(html.includes("暂无草稿团队"));
  assert.ok(html.includes("团队成员"));
});
