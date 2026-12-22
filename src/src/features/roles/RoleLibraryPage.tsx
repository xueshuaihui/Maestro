import { useCallback, useEffect, useState } from "react";
import type { JSX } from "react";
import { Alert, Button, Card, Input, Space, Table, Tag, Typography } from "@maestro/ui";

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

/** Built-in jobs and user-created roles share the role asset library. */
export function isBuiltinJob(role: AssetView): boolean {
  return role.asset_id.startsWith("builtin:");
}

/**
 * Column builder kept pure so component tests can verify the read-only
 * treatment of built-in jobs without mounting the page.
 */
export function roleColumns(
  busy: boolean,
  onPublish: (role: AssetView) => void,
): {
  title: string;
  dataIndex?: string;
  key: string;
  render?: (value: unknown, role: AssetView) => JSX.Element;
}[] {
  return [
    {
      title: "岗位名称",
      dataIndex: "name",
      key: "name",
      render: (value: unknown, role: AssetView) => (
        <span>{typeof value === "string" && value.length > 0 ? value : role.asset_id}</span>
      ),
    },
    { title: "岗位 ID", dataIndex: "asset_id", key: "asset_id" },
    { title: "版本 ID", dataIndex: "version_id", key: "version_id" },
    {
      title: "来源",
      key: "source",
      render: (_value: unknown, role: AssetView) =>
        isBuiltinJob(role) ? (
          <Tag color="blue">内置岗位（只读模板）</Tag>
        ) : (
          <Tag>自建岗位</Tag>
        ),
    },
    {
      title: "状态",
      dataIndex: "status",
      key: "status",
      render: (value: unknown) => <span>{String(value)}</span>,
    },
    {
      title: "版本",
      dataIndex: "version",
      key: "version",
      render: (value: unknown) => <span>{typeof value === "number" ? value : 1}</span>,
    },
    {
      title: "操作",
      key: "actions",
      render: (_value: unknown, role: AssetView) => {
        const builtin = isBuiltinJob(role);
        return (
          <Button
            size="small"
            disabled={builtin || busy || role.status !== "draft"}
            title={
              builtin
                ? "内置岗位为只读模板，不能发布或编辑；可在团队库「选用」"
                : role.status !== "draft"
                  ? "仅草稿岗位可发布"
                  : undefined
            }
            onClick={() => onPublish(role)}
          >
            {builtin ? "只读" : "发布"}
          </Button>
        );
      },
    },
  ];
}

/**
 * Role library page (shown as 岗位库).
 *
 * Every row comes from a real `role.list`; creating a draft calls the real
 * `role.create`, and publishing calls the real `role.publish`. Idempotency keys
 * are fresh per user action so retries never collide with a prior create.
 * Wire identifiers stay `role.*` for contract compatibility; only the visible
 * language is unified to 岗位.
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
    if (isBuiltinJob(role)) return;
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

  const columns = roleColumns(busy, (role) => void handlePublish(role));

  return (
    <section aria-label="岗位库" className="maestro-page">
      <Typography.Title level={4}>岗位库</Typography.Title>
      <Typography.Paragraph type="secondary">
        自建岗位草稿来自真实 <code>role.create</code>，发布来自真实 <code>role.publish</code>，列表来自真实 <code>role.list</code>；重启后仍在。内置岗位与团队库「内置岗位」面板是同一批只读岗位模板，随应用预置并已发布，可在团队库「选用」，不可在此编辑或发布。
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

      <Card className="mv-card" title="新建岗位草稿" style={{ marginBottom: 16 }}>
        <Space direction="vertical" style={{ width: "100%" }}>
          <Input
            aria-label="岗位名称"
            placeholder="名称（name）"
            value={form.name}
            onChange={(event) => setForm({ ...form, name: event.target.value })}
          />
          <Input
            aria-label="岗位职责"
            placeholder="职责（responsibility）"
            value={form.responsibility}
            onChange={(event) => setForm({ ...form, responsibility: event.target.value })}
          />
          <Input
            aria-label="岗位技能"
            placeholder="技能，逗号分隔（skills）"
            value={form.skills}
            onChange={(event) => setForm({ ...form, skills: event.target.value })}
          />
          <Button type="primary" disabled={busy} onClick={() => void handleCreate()}>
            新建岗位
          </Button>
        </Space>
      </Card>

      <Card className="mv-card" title={`岗位列表（${roles.length}）`}>
        <Table
          rowKey="asset_id"
          dataSource={roles}
          columns={columns}
          pagination={false}
          locale={{ emptyText: "暂无岗位，先新建一个草稿" }}
        />
      </Card>
    </section>
  );
}
