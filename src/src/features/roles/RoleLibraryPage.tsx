import { useCallback, useEffect, useState } from "react";
import type { JSX } from "react";
import { Alert, Button, Card, Input, Space, Table, Tag, Typography } from "@maestro/ui";

import {
  newIdempotencyKey,
  toAppError,
  type AppError,
  type AssetView,
  type IpcClient,
  type UpdateRoleDraftParams,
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
 * Resolve the draft version that `role.publish` must consume, or null when no
 * draft is pending. `role.updateDraft` deliberately leaves
 * `role_definitions.status` and `current_version_id` pinned to the published
 * version, so a published row with a pending draft is publishable. Prefer the
 * just-written local version id, then the refresh-safe additive projection
 * from `role.list` / `role.get`, then the legacy draft-row fallback.
 */
export function pendingDraftVersionId(
  role: AssetView,
  draftVersionByAsset?: Readonly<Record<string, string>>,
): string | null {
  if (isBuiltinJob(role)) return null;
  const local = draftVersionByAsset?.[role.asset_id];
  if (local !== undefined && local.length > 0) return local;
  const projected = role.draft_version_id;
  if (projected !== undefined && projected !== null && projected.length > 0) return projected;
  return role.status === "draft" ? role.version_id : null;
}

export interface RoleDraftActionResult {
  readonly draftVersionByAsset?: Readonly<Record<string, string>>;
  readonly outcome?: string;
  readonly error?: AppError;
}

/** Pure `role.updateDraft` action so the draft→publish flow is testable. */
export async function updateRoleDraftFlow(
  client: IpcClient,
  role: AssetView,
  draft: NonNullable<UpdateRoleDraftParams["draft"]>,
): Promise<RoleDraftActionResult> {
  try {
    const updated = await client.updateRoleDraft({
      roleId: role.asset_id,
      expectedVersion: role.version ?? 1,
      draft,
      idempotencyKey: newIdempotencyKey(),
    });
    return {
      draftVersionByAsset: { [role.asset_id]: updated.version_id },
      outcome: `state=ROLE_DRAFT_UPDATED asset_id=${updated.asset_id} version_id=${updated.version_id} status=${updated.status}`,
    };
  } catch (reason: unknown) {
    return { error: toAppError(reason, "cid-role-update-draft") };
  }
}

/** Pure `role.publish` action, fail-closed when no pending draft exists. */
export async function publishRoleFlow(
  client: IpcClient,
  role: AssetView,
  draftVersionByAsset?: Readonly<Record<string, string>>,
): Promise<RoleDraftActionResult> {
  const draftVersionId = pendingDraftVersionId(role, draftVersionByAsset);
  if (draftVersionId === null) {
    return {
      error: {
        code: "IPC_INVALID_ARGUMENT",
        message: "no pending draft version to publish",
        retryable: false,
        correlation_id: "cid-role-publish",
      },
    };
  }
  try {
    const published = await client.publishRole({
      assetId: role.asset_id,
      draftVersionId,
      idempotencyKey: newIdempotencyKey(),
    });
    return {
      outcome: `state=ROLE_PUBLISHED asset_id=${published.asset_id} version_id=${published.version_id} status=${published.status}`,
    };
  } catch (reason: unknown) {
    return { error: toAppError(reason, "cid-role-publish") };
  }
}

/**
 * Column builder kept pure so component tests can verify the read-only
 * treatment of built-in jobs without mounting the page.
 */
export function roleColumns(
  busy: boolean,
  onPublish: (role: AssetView) => void,
  onUpdateDraft?: (role: AssetView) => void,
  draftVersionByAsset?: Readonly<Record<string, string>>,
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
          <Space size={4}>
            <Button
              size="small"
              disabled={builtin || busy || !onUpdateDraft}
              title={
                builtin
                  ? "内置岗位为只读模板，不能发布或编辑；可在团队库「选用」"
                  : undefined
              }
              onClick={() => onUpdateDraft?.(role)}
            >
              {builtin ? "只读" : "编辑草稿"}
            </Button>
            <Button
              size="small"
              disabled={builtin || busy || pendingDraftVersionId(role, draftVersionByAsset) === null}
              title={
                builtin
                  ? "内置岗位为只读模板，不能发布或编辑；可在团队库「选用」"
                  : pendingDraftVersionId(role, draftVersionByAsset) === null
                    ? "仅存在待发布草稿时可发布"
                    : undefined
              }
              onClick={() => onPublish(role)}
            >
              发布
            </Button>
          </Space>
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
  const [editingRole, setEditingRole] = useState<AssetView | null>(null);
  const [draftVersionByAsset, setDraftVersionByAsset] = useState<Record<string, string>>({});
  const [busy, setBusy] = useState(false);
  const [outcome, setOutcome] = useState<string | null>(null);
  const [error, setError] = useState<AppError | null>(null);

  const refresh = useCallback(async () => {
    try {
      const page = await client.listRoles({ pageSize: 50 });
      setRoles(page.items);
      const recovered: Record<string, string> = {};
      for (const item of page.items) {
        if (typeof item.draft_version_id === "string" && item.draft_version_id.length > 0) {
          recovered[item.asset_id] = item.draft_version_id;
        }
      }
      setDraftVersionByAsset(recovered);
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
      setEditingRole(null);
      await refresh();
    } catch (reason: unknown) {
      setError(toAppError(reason, "cid-role-create"));
    } finally {
      setBusy(false);
    }
  };

  const handleUpdateDraft = async () => {
    if (editingRole === null) return;
    if (form.name.trim().length === 0) {
      setOutcome(null);
      setError({
        code: "IPC_INVALID_ARGUMENT",
        message: "name is required",
        retryable: false,
        correlation_id: "cid-role-update-draft",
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
      const result = await updateRoleDraftFlow(client, editingRole, {
        name: form.name.trim(),
        ...(form.responsibility.trim().length > 0
          ? { responsibility: form.responsibility.trim() }
          : {}),
        ...(skills.length > 0 ? { skills } : {}),
      });
      if (result.error !== undefined) {
        setError(result.error);
        return;
      }
      if (result.draftVersionByAsset !== undefined) {
        setDraftVersionByAsset((previous) => ({
          ...previous,
          ...result.draftVersionByAsset,
        }));
      }
      setOutcome(result.outcome ?? null);
      setForm(EMPTY_FORM);
      setEditingRole(null);
      await refresh();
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
      const result = await publishRoleFlow(client, role, draftVersionByAsset);
      if (result.error !== undefined) {
        setError(result.error);
        return;
      }
      setOutcome(result.outcome ?? null);
      await refresh();
    } finally {
      setBusy(false);
    }
  };

  const columns = roleColumns(
    busy,
    (role) => void handlePublish(role),
    (role) => {
      setEditingRole(role);
      setForm({ name: role.name ?? "", responsibility: "", skills: "" });
      setOutcome(null);
      setError(null);
    },
    draftVersionByAsset,
  );

  return (
    <section aria-label="岗位库" className="maestro-page">
      <Typography.Title level={4}>岗位库 / 角色</Typography.Title>
      <Typography.Paragraph type="secondary">
        自建岗位草稿来自真实 <code>role.create</code>，编辑草稿来自真实 <code>role.updateDraft</code>（不覆盖已发布版本），发布来自真实 <code>role.publish</code>，列表来自真实 <code>role.list</code>；待发布草稿版本由 <code>role.list</code> 的 <code>draft_version_id</code> 恢复，刷新/重启后仍在。内置岗位与团队库「内置岗位」面板是同一批只读岗位模板，随应用预置并已发布，可在团队库「选用」，不可在此编辑或发布。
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

      <Card
        className="mv-card"
        title={editingRole === null ? "新建岗位草稿" : `编辑岗位草稿（${editingRole.name ?? editingRole.asset_id}）`}
        style={{ marginBottom: 16 }}
      >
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
          <Space>
            <Button
              type="primary"
              disabled={busy}
              onClick={() => void (editingRole === null ? handleCreate() : handleUpdateDraft())}
            >
              {editingRole === null ? "新建岗位" : "保存草稿"}
            </Button>
            {editingRole === null ? null : (
              <Button
                disabled={busy}
                onClick={() => {
                  setEditingRole(null);
                  setForm(EMPTY_FORM);
                }}
              >
                取消
              </Button>
            )}
          </Space>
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
