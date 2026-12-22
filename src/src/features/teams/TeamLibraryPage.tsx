import { useCallback, useEffect, useState } from "react";
import type { JSX } from "react";
import { Button, Card, Input, Space, Table, Typography } from "@maestro/ui";

import {
  newIdempotencyKey,
  toAppError,
  type AppError,
  type AssetView,
  type BuiltinJobView,
  type IpcClient,
  type TeamMemberView,
} from "../../shared/api/ipc.js";
import { draftTeams, pickSelectedTeam } from "./team-library-model.js";
import {
  AppErrorAlert,
  BuiltinJobsPanel,
  OutcomeAlert,
  TeamMembersTable,
} from "./team-library-panels.js";

export interface TeamLibraryPageProps {
  readonly client: IpcClient;
}

interface CreateForm {
  readonly name: string;
  readonly description: string;
  readonly employeeIds: string;
}

const EMPTY_FORM: CreateForm = { name: "", description: "", employeeIds: "" };

/** Parse comma-separated member employee ids; an empty string yields no ids. */
export function parseEmployeeIds(raw: string): readonly string[] {
  return raw
    .split(",")
    .map((entry) => entry.trim())
    .filter((entry) => entry.length > 0);
}

/**
 * A draft team may start with zero members: a fresh install creates an empty
 * draft team first and adopts built-in jobs into it afterwards, so only the
 * team name is required here. The IPC facade still validates every member id
 * that is actually supplied.
 */
export function validateTeamCreateInput(input: {
  readonly name: string;
  readonly employeeIds: string;
}): AppError | null {
  if (input.name.trim().length === 0) {
    return {
      code: "IPC_INVALID_ARGUMENT",
      message: "name is required (members may be empty and adopted later)",
      retryable: false,
      correlation_id: "cid-team-form",
    };
  }
  return null;
}

/**
 * M2 D2 + S4-I team library page.
 *
 * Every row comes from a real `team.list`; creating a draft calls the real
 * `team.create`, publishing calls the real `team.publish`, and member rows
 * come from `team.get`. The S4-I built-in jobs section reads the seeded
 * templates through `builtinJob.list` (read-only), adopts them into the
 * selected draft team through `builtinJob.adopt`, and detaches members through
 * `team.removeMember` (draft teams only).
 */
export function TeamLibraryPage({ client }: TeamLibraryPageProps): JSX.Element {
  const [teams, setTeams] = useState<readonly AssetView[]>([]);
  const [form, setForm] = useState<CreateForm>(EMPTY_FORM);
  const [busy, setBusy] = useState(false);
  const [outcome, setOutcome] = useState<string | null>(null);
  const [error, setError] = useState<AppError | null>(null);

  const [jobs, setJobs] = useState<readonly BuiltinJobView[]>([]);
  const [jobsLoading, setJobsLoading] = useState(true);
  const [jobsError, setJobsError] = useState<AppError | null>(null);
  const [selectedJobKey, setSelectedJobKey] = useState<string | null>(null);
  const [adoptOutcome, setAdoptOutcome] = useState<string | null>(null);

  const [selectedVersionId, setSelectedVersionId] = useState<string | null>(null);
  const [members, setMembers] = useState<readonly TeamMemberView[]>([]);
  const [membersLoading, setMembersLoading] = useState(false);
  const [membersError, setMembersError] = useState<AppError | null>(null);

  const selectedTeam = pickSelectedTeam(teams, selectedVersionId);
  const selectedAssetId = selectedTeam === null ? null : selectedTeam.asset_id;

  const refresh = useCallback(async () => {
    try {
      const page = await client.listTeams({ pageSize: 50 });
      setTeams(page.items);
    } catch (reason: unknown) {
      setError(toAppError(reason, "cid-team-refresh"));
    }
  }, [client]);

  useEffect(() => {
    void refresh();
  }, [refresh]);

  // S4-I: built-in job templates are loaded once on mount; `builtinJob.list` is
  // a pure read, so no refresh mutation can change it.
  useEffect(() => {
    let cancelled = false;
    setJobsLoading(true);
    setJobsError(null);
    client
      .listBuiltinJobs()
      .then((list) => {
        if (!cancelled) setJobs(list.items);
      })
      .catch((reason: unknown) => {
        if (!cancelled) setJobsError(toAppError(reason, "cid-team-builtin-jobs"));
      })
      .finally(() => {
        if (!cancelled) setJobsLoading(false);
      });
    return () => {
      cancelled = true;
    };
  }, [client]);

  // S4-I: every time the viewed team changes (explicit 查看成员 or the derived
  // default selection), `team.get` supplies the real member rows.
  useEffect(() => {
    if (selectedAssetId === null) {
      setMembers([]);
      setMembersError(null);
      setMembersLoading(false);
      return undefined;
    }
    let cancelled = false;
    setMembersLoading(true);
    setMembersError(null);
    client
      .getTeam(selectedAssetId)
      .then((detail) => {
        if (!cancelled) setMembers(detail.members ?? []);
      })
      .catch((reason: unknown) => {
        if (!cancelled) {
          setMembers([]);
          setMembersError(toAppError(reason, "cid-team-members"));
        }
      })
      .finally(() => {
        if (!cancelled) setMembersLoading(false);
      });
    return () => {
      cancelled = true;
    };
  }, [client, selectedAssetId]);

  const refreshMembers = useCallback(
    async (assetId: string) => {
      try {
        const detail = await client.getTeam(assetId);
        setMembers(detail.members ?? []);
        setMembersError(null);
      } catch (reason: unknown) {
        setMembersError(toAppError(reason, "cid-team-members"));
      }
    },
    [client],
  );

  const handleCreate = async () => {
    const members = parseEmployeeIds(form.employeeIds);
    const invalid = validateTeamCreateInput(form);
    if (invalid !== null) {
      setOutcome(null);
      setError(invalid);
      return;
    }
    setBusy(true);
    setError(null);
    setOutcome(null);
    setAdoptOutcome(null);
    try {
      const created = await client.createTeam({
        name: form.name.trim(),
        ...(form.description.trim().length > 0 ? { description: form.description.trim() } : {}),
        members: members.map((employeeId) => ({ employeeId })),
        idempotencyKey: newIdempotencyKey(),
      });
      setOutcome(
        `state=TEAM_CREATED asset_id=${created.asset_id} version_id=${created.version_id} status=${created.status}`,
      );
      setForm(EMPTY_FORM);
      // Auto-select the freshly created draft so it is immediately adoptable.
      setSelectedVersionId(created.version_id);
      await refresh();
    } catch (reason: unknown) {
      setError(toAppError(reason, "cid-team-create"));
    } finally {
      setBusy(false);
    }
  };

  const handlePublish = async (team: AssetView) => {
    setBusy(true);
    setError(null);
    setOutcome(null);
    setAdoptOutcome(null);
    try {
      const published = await client.publishTeam({
        assetId: team.asset_id,
        draftVersionId: team.version_id,
        idempotencyKey: newIdempotencyKey(),
      });
      setOutcome(
        `state=TEAM_PUBLISHED asset_id=${published.asset_id} version_id=${published.version_id} status=${published.status}`,
      );
      await refresh();
    } catch (reason: unknown) {
      setError(toAppError(reason, "cid-team-publish"));
    } finally {
      setBusy(false);
    }
  };

  const handleSelectTeam = (versionId: string) => {
    setSelectedVersionId(versionId);
    setAdoptOutcome(null);
  };

  const handleAdopt = async (job: BuiltinJobView) => {
    if (selectedTeam === null || selectedTeam.status !== "draft") {
      setAdoptOutcome(null);
      setError({
        code: "IPC_INVALID_ARGUMENT",
        message: "builtinJob.adopt requires a draft team; create or select a draft team first",
        retryable: false,
        correlation_id: "cid-team-adopt-target",
      });
      return;
    }
    setBusy(true);
    setError(null);
    setOutcome(null);
    setAdoptOutcome(null);
    try {
      const adopted = await client.adoptBuiltinJob({
        jobKey: job.job_key,
        teamVersionId: selectedTeam.version_id,
        idempotencyKey: newIdempotencyKey(),
      });
      setAdoptOutcome(
        `state=BUILTIN_JOB_ADOPTED job=${job.name} job_key=${adopted.job_key} employee_id=${adopted.employee_id} team_member_id=${adopted.team_member_id}`,
      );
      await refreshMembers(selectedTeam.asset_id);
    } catch (reason: unknown) {
      setError(toAppError(reason, "cid-team-adopt"));
    } finally {
      setBusy(false);
    }
  };

  const handleRemoveMember = async (member: TeamMemberView) => {
    if (selectedTeam === null) return;
    if (selectedTeam.status !== "draft") {
      setOutcome(null);
      setError({
        code: "IPC_INVALID_ARGUMENT",
        message: "team.removeMember is only allowed on a draft team",
        retryable: false,
        correlation_id: "cid-team-remove-target",
      });
      return;
    }
    setBusy(true);
    setError(null);
    setOutcome(null);
    try {
      const removed = await client.removeTeamMember({
        teamVersionId: selectedTeam.version_id,
        teamMemberId: member.team_member_id,
        idempotencyKey: newIdempotencyKey(),
      });
      setOutcome(
        `state=TEAM_MEMBER_REMOVED team_member_id=${removed.team_member_id} employee_id=${removed.employee_id} removed=${String(removed.removed)}`,
      );
      await refreshMembers(selectedTeam.asset_id);
    } catch (reason: unknown) {
      setError(toAppError(reason, "cid-team-remove-member"));
    } finally {
      setBusy(false);
    }
  };

  const columns = [
    { title: "团队 ID", dataIndex: "asset_id", key: "asset_id" },
    { title: "版本 ID", dataIndex: "version_id", key: "version_id" },
    {
      title: "状态",
      dataIndex: "status",
      key: "status",
      render: (value: string, team: AssetView) => (
        <Space size="small" wrap>
          <span>{value}</span>
          {selectedTeam !== null && selectedTeam.version_id === team.version_id ? (
            <span className="mv-badge blue">当前查看</span>
          ) : null}
        </Space>
      ),
    },
    {
      title: "操作",
      key: "actions",
      render: (_value: unknown, team: AssetView) => (
        <Space size="small" wrap>
          <Button
            size="small"
            aria-label={`查看成员 ${team.asset_id}`}
            onClick={() => handleSelectTeam(team.version_id)}
          >
            查看成员
          </Button>
          <Button
            size="small"
            disabled={busy || team.status !== "draft"}
            onClick={() => void handlePublish(team)}
          >
            发布
          </Button>
        </Space>
      ),
    },
  ];

  return (
    <section aria-label="团队库" className="maestro-page">
      <Typography.Title level={4}>团队库</Typography.Title>
      <Typography.Paragraph type="secondary">
        S4-I · 团队草稿来自真实 <code>team.create</code> / <code>team.get</code> /{" "}
        <code>team.publish</code> / <code>team.removeMember</code>；内置岗位来自真实{" "}
        <code>builtinJob.list</code>，选用来自真实 <code>builtinJob.adopt</code>
        ；仅草稿团队可选用岗位与移除成员。
      </Typography.Paragraph>

      <AppErrorAlert error={error} />
      <OutcomeAlert text={outcome} />

      <Card className="mv-card" title="新建团队草稿" style={{ marginBottom: 16 }}>
        <Space direction="vertical" style={{ width: "100%" }}>
          <Input
            aria-label="团队名称"
            placeholder="名称（name）"
            value={form.name}
            onChange={(event) => setForm({ ...form, name: event.target.value })}
          />
          <Input
            aria-label="团队描述"
            placeholder="描述（description，可选）"
            value={form.description}
            onChange={(event) => setForm({ ...form, description: event.target.value })}
          />
          <Input
            aria-label="成员员工ID"
            placeholder="成员员工 ID，逗号分隔（可留空，稍后在内置岗位「选用」加入）"
            value={form.employeeIds}
            onChange={(event) => setForm({ ...form, employeeIds: event.target.value })}
          />
          <Typography.Text type="secondary">
            成员员工 ID 可留空：先创建空草稿团队，再用下方内置岗位「选用」把员工加入团队；填写时用逗号分隔。
          </Typography.Text>
          <Button type="primary" disabled={busy} onClick={() => void handleCreate()}>
            新建团队
          </Button>
        </Space>
      </Card>

      <Card className="mv-card" title={`团队列表（${teams.length}）`} style={{ marginBottom: 16 }}>
        <div className="mv-table-scroll">
          <Table
            rowKey="asset_id"
            dataSource={teams}
            columns={columns}
            pagination={false}
            locale={{ emptyText: "暂无团队，先新建一个草稿" }}
          />
        </div>
      </Card>

      <BuiltinJobsPanel
        jobs={jobs}
        loading={jobsLoading}
        error={jobsError}
        selectedJobKey={selectedJobKey}
        onSelectJob={(jobKey) =>
          setSelectedJobKey((current) => (current === jobKey ? null : jobKey))
        }
        drafts={draftTeams(teams)}
        targetTeam={selectedTeam}
        onSelectTarget={handleSelectTeam}
        members={members}
        busy={busy}
        outcome={adoptOutcome}
        onAdopt={(job) => void handleAdopt(job)}
      />

      <TeamMembersTable
        team={selectedTeam}
        members={members}
        loading={membersLoading}
        error={membersError}
        busy={busy}
        onRemove={(member) => void handleRemoveMember(member)}
      />
    </section>
  );
}
