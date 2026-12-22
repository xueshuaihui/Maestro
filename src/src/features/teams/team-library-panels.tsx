/**
 * S4-I team library presentational panels.
 *
 * Split out from `TeamLibraryPage` so every state (loading / empty / error /
 * duplicate / success / read-only detail) can be rendered with
 * `renderToStaticMarkup` and asserted without a DOM or a live IPC client.
 */
import type { JSX } from "react";
import {
  Alert,
  Button,
  Card,
  Select,
  Space,
  StatePanel,
  Table,
  Typography,
} from "@maestro/ui";

import type {
  AppError,
  AssetView,
  BuiltinJobView,
  TeamMemberView,
} from "../../shared/api/ipc.js";
import { isJobAdopted, jobBadges } from "./team-library-model.js";

export interface AppErrorAlertProps {
  readonly error: AppError | null;
}

/** Every IPC failure shows code, message and correlation_id. */
export function AppErrorAlert({ error }: AppErrorAlertProps): JSX.Element | null {
  if (error === null) return null;
  return (
    <Alert
      type="error"
      showIcon
      title={`${error.code}: ${error.message}`}
      description={`correlation_id=${error.correlation_id}`}
      style={{ marginBottom: 16 }}
    />
  );
}

export interface OutcomeAlertProps {
  readonly text: string | null;
}

/** Success feedback for a real IPC mutation result. */
export function OutcomeAlert({ text }: OutcomeAlertProps): JSX.Element | null {
  if (text === null) return null;
  return <Alert type="success" showIcon title={text} style={{ marginBottom: 16 }} />;
}

export interface BuiltinJobDetailProps {
  readonly job: BuiltinJobView;
}

/**
 * Read-only detail of one built-in job. Deliberately contains no input,
 * textarea, select or contenteditable element: the template is inspected here
 * and only adopted through the explicit 「选用」 action on the list.
 */
export function BuiltinJobDetail({ job }: BuiltinJobDetailProps): JSX.Element {
  return (
    <section
      className="mv-job-detail"
      aria-label={`内置岗位详情：${job.name}`}
      data-readonly="true"
    >
      <div className="mv-between">
        <div>
          <Typography.Title level={5} style={{ marginBottom: 2 }}>
            {job.name}
          </Typography.Title>
          <span className="mv-mono">{job.job_key}</span>
        </div>
        <Space size="small" wrap>
          {jobBadges(job).map((badge) => (
            <span
              key={badge.label}
              className={badge.tone === "amber" ? "mv-badge amber" : "mv-badge"}
            >
              {badge.label}
            </span>
          ))}
        </Space>
      </div>

      <Typography.Paragraph type="secondary" style={{ marginBottom: 0 }}>
        只读模板：以下内容来自内置岗位定义，仅供查看，不可在此编辑。
      </Typography.Paragraph>

      <dl className="mv-kv">
        <dt>岗位定义</dt>
        <dd>{job.definition}</dd>
        <dt>岗位职责</dt>
        <dd>{job.responsibility}</dd>
        <dt>核心技能</dt>
        <dd>{job.skills.length === 0 ? "—" : job.skills.join("、")}</dd>
        <dt>能力要求</dt>
        <dd>
          {job.capability_requirements.length === 0
            ? "—"
            : job.capability_requirements.join("；")}
        </dd>
      </dl>

      <section aria-label="Agent专属提示词">
        <Typography.Text strong>Agent专属提示词（prompt）</Typography.Text>
        <pre className="mv-pre">{job.prompt}</pre>
      </section>

      <section aria-label="执行规则">
        <Typography.Text strong>执行规则（execution_rules）</Typography.Text>
        <pre className="mv-pre">{job.execution_rules}</pre>
      </section>

      <section aria-label="配套技能">
        <Typography.Text strong>配套技能（skill_catalog）</Typography.Text>
        <pre className="mv-pre">{job.skill_catalog}</pre>
      </section>
    </section>
  );
}

export interface BuiltinJobsPanelProps {
  readonly jobs: readonly BuiltinJobView[];
  readonly loading: boolean;
  readonly error: AppError | null;
  readonly selectedJobKey: string | null;
  readonly onSelectJob: (jobKey: string) => void;
  /** Draft teams only; non-draft teams are never offered as adoption targets. */
  readonly drafts: readonly AssetView[];
  /** The team currently viewed in the members panel (may be non-draft). */
  readonly targetTeam: AssetView | null;
  readonly onSelectTarget: (versionId: string) => void;
  /** Members of the selected team, used for the duplicate-adoption badge. */
  readonly members: readonly TeamMemberView[];
  readonly busy: boolean;
  readonly outcome: string | null;
  readonly onAdopt: (job: BuiltinJobView) => void;
}

/**
 * Built-in jobs section: target draft team selector, job rows with 查看详情 /
 * 选用 and the inline read-only detail of the selected job.
 */
export function BuiltinJobsPanel({
  jobs,
  loading,
  error,
  selectedJobKey,
  onSelectJob,
  drafts,
  targetTeam,
  onSelectTarget,
  members,
  busy,
  outcome,
  onAdopt,
}: BuiltinJobsPanelProps): JSX.Element {
  const targetDraft = targetTeam !== null && targetTeam.status === "draft" ? targetTeam : null;
  const selectValue = targetDraft === null ? undefined : targetDraft.version_id;
  const selectedJob = jobs.find((job) => job.job_key === selectedJobKey) ?? null;

  const columns = [
    {
      title: "岗位",
      key: "name",
      render: (_value: unknown, job: BuiltinJobView) => (
        <div>
          <Typography.Text strong>{job.name}</Typography.Text>
          <div className="mv-mono">{job.job_key}</div>
        </div>
      ),
    },
    {
      title: "状态",
      key: "status",
      render: (_value: unknown, job: BuiltinJobView) => (
        <Space size="small" wrap>
          {jobBadges(job).map((badge) => (
            <span
              key={badge.label}
              className={badge.tone === "amber" ? "mv-badge amber" : "mv-badge"}
            >
              {badge.label}
            </span>
          ))}
        </Space>
      ),
    },
    {
      title: "操作",
      key: "actions",
      render: (_value: unknown, job: BuiltinJobView) => {
        const adopted = isJobAdopted(job, members);
        return (
          <Space size="small" wrap>
            <Button
              size="small"
              aria-label={`查看${job.name}详情`}
              onClick={() => onSelectJob(job.job_key)}
            >
              查看详情
            </Button>
            <Button
              type="primary"
              size="small"
              autoInsertSpace={false}
              disabled={busy || adopted || targetDraft === null}
              aria-label={`选用${job.name}`}
              onClick={() => onAdopt(job)}
            >
              选用
            </Button>
            {adopted ? <span className="mv-badge green">已在本团队</span> : null}
          </Space>
        );
      },
    },
  ];

  return (
    <Card className="mv-card" title={`内置岗位（${jobs.length}）`} style={{ marginBottom: 16 }}>
      <Space orientation="vertical" style={{ width: "100%" }} size="middle">
        <Typography.Paragraph type="secondary" style={{ marginBottom: 0 }}>
          内置岗位是只读模板：「查看详情」可阅读 Agent专属提示词、执行规则与配套技能；选择目标团队草稿后点击「选用」，会把该岗位对应的员工加入草稿团队。本区仅展示模板，不提供任何编辑入口。
        </Typography.Paragraph>

        <div className="mv-field">
          <span className="mv-muted">目标团队草稿（仅草稿团队可选用）</span>
          <Select<string>
            aria-label="目标团队草稿"
            placeholder="选择目标团队草稿"
            disabled={drafts.length === 0}
            {...(selectValue === undefined ? {} : { value: selectValue })}
            onChange={(value) => onSelectTarget(value)}
            options={drafts.map((team) => ({
              value: team.version_id,
              label: `${team.asset_id} · ${team.version_id}`,
            }))}
            style={{ width: "100%", maxWidth: 480 }}
          />
          <span className="mv-muted mv-tiny">
            {drafts.length === 0
              ? "暂无草稿团队，请先在上方「新建团队草稿」创建草稿团队"
              : `可选草稿团队：${drafts.map((team) => team.asset_id).join("、")}`}
          </span>
        </div>

        {targetTeam !== null && targetTeam.status !== "draft" ? (
          <Alert
            type="warning"
            showIcon
            title={`当前查看的团队不是草稿（status=${targetTeam.status}），仅草稿团队可选用内置岗位与移除成员`}
          />
        ) : null}

        <AppErrorAlert error={error} />
        <OutcomeAlert text={outcome} />

        {loading ? (
          <StatePanel state="loading" />
        ) : jobs.length === 0 ? (
          <StatePanel state="empty" emptyLabel="暂无内置岗位" emptyCount={0} />
        ) : (
          <div className="mv-table-scroll">
            <Table
              rowKey="job_key"
              size="small"
              pagination={false}
              dataSource={jobs}
              columns={columns}
              locale={{ emptyText: "暂无内置岗位" }}
            />
          </div>
        )}

        {selectedJob === null ? null : <BuiltinJobDetail job={selectedJob} />}
      </Space>
    </Card>
  );
}

export interface TeamMembersTableProps {
  readonly team: AssetView | null;
  readonly members: readonly TeamMemberView[];
  readonly loading: boolean;
  readonly error: AppError | null;
  readonly busy: boolean;
  readonly onRemove: (member: TeamMemberView) => void;
}

/**
 * Members of the selected team, read from `team.get`. Removing a member only
 * detaches it from this team version; the built-in template and employee
 * profile stay untouched. Only draft teams expose an enabled 移除成员 button.
 */
export function TeamMembersTable({
  team,
  members,
  loading,
  error,
  busy,
  onRemove,
}: TeamMembersTableProps): JSX.Element {
  const isDraft = team !== null && team.status === "draft";

  const columns = [
    {
      title: "成员 ID",
      dataIndex: "team_member_id",
      key: "team_member_id",
      render: (value: string) => <span className="mv-mono">{value}</span>,
    },
    {
      title: "员工 ID",
      dataIndex: "employee_id",
      key: "employee_id",
      render: (value: string) => <span className="mv-mono">{value}</span>,
    },
    { title: "姓名", dataIndex: "display_name", key: "display_name" },
    {
      title: "岗位",
      key: "role",
      render: (_value: unknown, member: TeamMemberView) => (
        <Space size="small" wrap>
          <span>{member.role_name ?? "—"}</span>
          {member.job_key === null ? (
            <span className="mv-badge">自建</span>
          ) : (
            <span className="mv-badge blue">内置 · {member.job_key}</span>
          )}
        </Space>
      ),
    },
    { title: "优先级", dataIndex: "priority", key: "priority" },
    {
      title: "备份/启用",
      key: "flags",
      render: (_value: unknown, member: TeamMemberView) => (
        <Space size="small" wrap>
          <span className={member.is_backup ? "mv-badge amber" : "mv-badge"}>
            {member.is_backup ? "备份" : "主岗"}
          </span>
          <span className={member.enabled ? "mv-badge green" : "mv-badge red"}>
            {member.enabled ? "启用" : "停用"}
          </span>
        </Space>
      ),
    },
    {
      title: "操作",
      key: "actions",
      render: (_value: unknown, member: TeamMemberView) => (
        <Button
          size="small"
          aria-label={`移除成员${member.display_name}`}
          disabled={busy || !isDraft}
          onClick={() => onRemove(member)}
        >
          移除成员
        </Button>
      ),
    },
  ];

  const title = team === null ? "团队成员" : `团队成员（${members.length}）· ${team.asset_id}`;

  let body: JSX.Element;
  if (team === null) {
    body = <StatePanel state="empty" emptyLabel="请先在团队列表选择或新建团队" />;
  } else if (loading) {
    body = <StatePanel state="loading" />;
  } else if (members.length === 0) {
    body = <StatePanel state="empty" emptyLabel="暂无成员" emptyCount={0} />;
  } else {
    body = (
      <div className="mv-table-scroll">
        <Table
          rowKey="team_member_id"
          size="small"
          pagination={false}
          dataSource={members}
          columns={columns}
          locale={{ emptyText: "暂无成员" }}
        />
      </div>
    );
  }

  return (
    <Card className="mv-card" title={title}>
      <Space orientation="vertical" style={{ width: "100%" }} size="middle">
        <Typography.Paragraph type="secondary" style={{ marginBottom: 0 }}>
          {team === null
            ? "请先在团队列表点击「查看成员」或新建团队草稿。"
            : isDraft
              ? "仅草稿团队可移除成员；移除仅解除团队成员关系，内置岗位模板与员工档案保留。"
              : "当前团队不是草稿，不能移除成员；移除仅解除团队成员关系，内置岗位模板与员工档案保留。"}
        </Typography.Paragraph>
        <AppErrorAlert error={error} />
        {body}
      </Space>
    </Card>
  );
}
