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

export interface RoleLibraryPageProps {
  readonly client: IpcClient;
}

interface CreateForm {
  readonly name: string;
  readonly responsibility: string;
  readonly skills: string;
}

const EMPTY_FORM: CreateForm = { name: "", responsibility: "", skills: "" };

/**
 * M2 D1 role library page.
 *
 * Every row comes from a real `role.list`; creating a draft calls the real
 * `role.create`, and publishing calls the real `role.publish`. Idempotency keys
 * are fresh per user action so retries never collide with a prior create.
 */
export function RoleLibraryPage({ client }: RoleLibraryPageProps): JSX.Element {
  const [roles, setRoles] = useState<readonly AssetView[]>([]);
  const [form, setForm] = useState<CreateForm>(EMPTY_FORM);
  const [busy, setBusy] = useState(false);
  const [outcome, setOutcome] = useState<string | null>(null);
  const [error, setError] = useState<AppError | null>(null);

  const refresh = useCallback(async () => {
    try {
      const page = await client.listRoles({ pageSize: 50 });
      setRoles(page.items);
    } catch (reason: unknown) {
      setError(toAppError(reason, "cid-role-refresh"));
    }
  }, [client]);

  useEffect(() => {
    void refresh();
  }, [refresh]);

  const handleCreate = async () => {
    if (form.name.trim().length === 0 || form.responsibility.trim().length === 0) {
      setOutcome(null);
      setError({
        code: "IPC_INVALID_ARGUMENT",
        message: "name and responsibility are required",
        retryable: false,
        correlation_id: "cid-role-form",
      });
      return;
    }
    setBusy(true);
    setError(null);
    setOutcome(null);
    try {
      const skills = form.skills
        .split(",")
        .map((entry) => entry.trim())
        .filter((entry) => entry.length > 0);
      const created = await client.createRole({
        name: form.name.trim(),
        responsibility: form.responsibility.trim(),
        skills,
        idempotencyKey: newIdempotencyKey(),
      });
      setOutcome(
        `state=ROLE_CREATED asset_id=${created.asset_id} version_id=${created.version_id} status=${created.status}`,
      );
      setForm(EMPTY_FORM);
      await refresh();
    } catch (reason: unknown) {
      setError(toAppError(reason, "cid-role-create"));
    } finally {
      setBusy(false);
    }
  };

  const handlePublish = async (role: AssetView) => {
    setBusy(true);
    setError(null);
    setOutcome(null);
    try {
      const published = await client.publishRole({
        assetId: role.asset_id,
        draftVersionId: role.version_id,
        idempotencyKey: newIdempotencyKey(),
      });
      setOutcome(
        `state=ROLE_PUBLISHED asset_id=${published.asset_id} version_id=${published.version_id} status=${published.status}`,
      );
      await refresh();
    } catch (reason: unknown) {
      setError(toAppError(reason, "cid-role-publish"));
    } finally {
      setBusy(false);
    }
  };

  const columns = [
    { title: "角色 ID", dataIndex: "asset_id", key: "asset_id" },
    { title: "版本 ID", dataIndex: "version_id", key: "version_id" },
    {
      title: "状态",
      dataIndex: "status",
      key: "status",
      render: (value: string) => <span>{value}</span>,
    },
    {
      title: "版本",
      dataIndex: "version",
      key: "version",
      render: (value: number | undefined) => <span>{value ?? 1}</span>,
    },
    {
      title: "操作",
      key: "actions",
      render: (_value: unknown, role: AssetView) => (
        <Button
          size="small"
          disabled={busy || role.status !== "draft"}
          onClick={() => void handlePublish(role)}
        >
          发布
        </Button>
      ),
    },
  ];

  return (
    <section aria-label="角色库" className="maestro-page">
      <Typography.Title level={4}>角色库</Typography.Title>
      <Typography.Paragraph type="secondary">
        M2 D1 · 角色草稿来自真实 <code>role.create</code>，发布来自真实 <code>role.publish</code>，
        列表来自真实 <code>role.list</code>；重启后仍在。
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

      <Card className="mv-card" title="新建角色草稿" style={{ marginBottom: 16 }}>
        <Space direction="vertical" style={{ width: "100%" }}>
          <Input
            aria-label="角色名称"
            placeholder="名称（name）"
            value={form.name}
            onChange={(event) => setForm({ ...form, name: event.target.value })}
          />
          <Input
            aria-label="角色职责"
            placeholder="职责（responsibility）"
            value={form.responsibility}
            onChange={(event) => setForm({ ...form, responsibility: event.target.value })}
          />
          <Input
            aria-label="角色技能"
            placeholder="技能，逗号分隔（skills）"
            value={form.skills}
            onChange={(event) => setForm({ ...form, skills: event.target.value })}
          />
          <Button type="primary" disabled={busy} onClick={() => void handleCreate()}>
            新建角色
          </Button>
        </Space>
      </Card>

      <Card className="mv-card" title={`角色列表（${roles.length}）`}>
        <Table
          rowKey="asset_id"
          dataSource={roles}
          columns={columns}
          pagination={false}
          locale={{ emptyText: "暂无角色，先新建一个草稿" }}
        />
      </Card>
    </section>
  );
}
