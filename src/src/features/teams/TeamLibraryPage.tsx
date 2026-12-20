import { useCallback, useEffect, useState } from "react";
import type { JSX } from "react";
import { Alert, Button, Card, Input, Space, Table, Typography } from "@maestro/ui";

import {
  newIdempotencyKey,
  toAppError,
  type AppError,
  type AssetView,
  type IpcClient,
} from "../../shared/api/ipc.js";

export interface TeamLibraryPageProps {
  readonly client: IpcClient;
}

interface CreateForm {
  readonly name: string;
  readonly description: string;
  readonly employeeIds: string;
}

const EMPTY_FORM: CreateForm = { name: "", description: "", employeeIds: "" };

/**
 * M2 D2 team library page.
 *
 * Every row comes from a real `team.list`; creating a draft calls the real
 * `team.create` with real member employee ids (persisted to
 * `team_version_members`), and publishing calls the real `team.publish`.
 */
export function TeamLibraryPage({ client }: TeamLibraryPageProps): JSX.Element {
  const [teams, setTeams] = useState<readonly AssetView[]>([]);
  const [form, setForm] = useState<CreateForm>(EMPTY_FORM);
  const [busy, setBusy] = useState(false);
  const [outcome, setOutcome] = useState<string | null>(null);
  const [error, setError] = useState<AppError | null>(null);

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

  const handleCreate = async () => {
    const members = form.employeeIds
      .split(",")
      .map((entry) => entry.trim())
      .filter((entry) => entry.length > 0);
    if (form.name.trim().length === 0 || members.length === 0) {
      setOutcome(null);
      setError({
        code: "IPC_INVALID_ARGUMENT",
        message: "name and at least one member employee id are required",
        retryable: false,
        correlation_id: "cid-team-form",
      });
      return;
    }
    setBusy(true);
    setError(null);
    setOutcome(null);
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

  const columns = [
    { title: "团队 ID", dataIndex: "asset_id", key: "asset_id" },
    { title: "版本 ID", dataIndex: "version_id", key: "version_id" },
    { title: "状态", dataIndex: "status", key: "status" },
    {
      title: "操作",
      key: "actions",
      render: (_value: unknown, team: AssetView) => (
        <Button
          size="small"
          disabled={busy || team.status !== "draft"}
          onClick={() => void handlePublish(team)}
        >
          发布
        </Button>
      ),
    },
  ];

  return (
    <section aria-label="团队库" className="maestro-page">
      <Typography.Title level={4}>团队库</Typography.Title>
      <Typography.Paragraph type="secondary">
        M2 D2 · 团队草稿来自真实 <code>team.create</code>（成员落真实{" "}
        <code>team_version_members</code> 行），发布来自真实 <code>team.publish</code>，
        列表来自真实 <code>team.list</code>；成员须引用已存在的员工。
      </Typography.Paragraph>

      {error === null ? null : (
        <Alert
          type="error"
          showIcon
          title={`${error.code}: ${error.message}`}
          description={`correlation_id=${error.correlation_id}`}
          style={{ marginBottom: 16 }}
        />
      )}
      {outcome === null ? null : (
        <Alert type="success" showIcon title={outcome} style={{ marginBottom: 16 }} />
      )}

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
            placeholder="成员员工 ID，逗号分隔（members）"
            value={form.employeeIds}
            onChange={(event) => setForm({ ...form, employeeIds: event.target.value })}
          />
          <Button type="primary" disabled={busy} onClick={() => void handleCreate()}>
            新建团队
          </Button>
        </Space>
      </Card>

      <Card className="mv-card" title={`团队列表（${teams.length}）`}>
        <Table
          rowKey="asset_id"
          dataSource={teams}
          columns={columns}
          pagination={false}
          locale={{ emptyText: "暂无团队，先新建一个草稿" }}
        />
      </Card>
    </section>
  );
}
