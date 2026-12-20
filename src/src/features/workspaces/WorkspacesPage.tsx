import { useCallback, useEffect, useRef, useState } from "react";
import type { JSX } from "react";
import { Alert, Button, Card, Input, Space, Table, Typography } from "@maestro/ui";

import {
  newIdempotencyKey,
  toAppError,
  type AppError,
  type IpcClient,
  type RepositoryView,
  type WorkspaceView,
} from "../../shared/api/ipc.js";

export interface WorkspacesPageProps {
  readonly client: IpcClient;
}

interface RepositoryForm {
  readonly projectId: string;
  readonly canonicalRoot: string;
  readonly name: string;
}

interface WorkspaceForm {
  readonly repositoryId: string;
  readonly taskId: string;
  readonly baseCommit: string;
}

const EMPTY_REPOSITORY: RepositoryForm = {
  projectId: "project-m0",
  canonicalRoot: "",
  name: "",
};

const EMPTY_WORKSPACE: WorkspaceForm = {
  repositoryId: "",
  taskId: "",
  baseCommit: "",
};

/**
 * M3 D1 repository + Git worktree page (`/workspaces-integrations`).
 *
 * Repositories come from real `repository.add/list`; workspaces come from real
 * `workspace.create/list` (which runs `git worktree add`), status from
 * `workspace.capture` and removal from `workspace.remove`.
 */
export function WorkspacesPage({ client }: WorkspacesPageProps): JSX.Element {
  const [repositories, setRepositories] = useState<readonly RepositoryView[]>([]);
  const [workspaces, setWorkspaces] = useState<readonly WorkspaceView[]>([]);
  const [repoForm, setRepoForm] = useState<RepositoryForm>(EMPTY_REPOSITORY);
  const [wsForm, setWsForm] = useState<WorkspaceForm>(EMPTY_WORKSPACE);
  const [busy, setBusy] = useState(false);
  const [outcome, setOutcome] = useState<string | null>(null);
  const [error, setError] = useState<AppError | null>(null);
  const busyRef = useRef(false);
  const lastActionAt = useRef(0);

  const beginAction = (): boolean => {
    const now = Date.now();
    if (busyRef.current || now - lastActionAt.current < 800) return false;
    busyRef.current = true;
    setBusy(true);
    return true;
  };
  const endAction = () => {
    busyRef.current = false;
    lastActionAt.current = Date.now();
    setBusy(false);
  };

  const refresh = useCallback(async () => {
    try {
      const [repoPage, wsPage] = await Promise.all([
        client.listRepositories({ pageSize: 50 }),
        client.listWorkspaces({ pageSize: 50 }),
      ]);
      setRepositories(repoPage.items);
      setWorkspaces(wsPage.items);
    } catch (reason: unknown) {
      setError(toAppError(reason, "cid-workspace-refresh"));
    }
  }, [client]);

  useEffect(() => {
    void refresh();
  }, [refresh]);

  const fail = (message: string, correlationId: string) => {
    setOutcome(null);
    setError({
      code: "IPC_INVALID_ARGUMENT",
      message,
      retryable: false,
      correlation_id: correlationId,
    });
  };

  const handleAddRepository = async () => {
    if (!beginAction()) return;
    setError(null);
    setOutcome(null);
    try {
      if (
        repoForm.projectId.trim().length === 0 ||
        repoForm.canonicalRoot.trim().length === 0
      ) {
        fail("project id and canonical root are required", "cid-workspace-form");
        return;
      }
      const created = await client.createRepository({
        projectId: repoForm.projectId.trim(),
        canonicalRoot: repoForm.canonicalRoot.trim(),
        ...(repoForm.name.trim().length > 0 ? { name: repoForm.name.trim() } : {}),
        idempotencyKey: newIdempotencyKey(),
      });
      setOutcome(
        `state=REPOSITORY_ADDED repository_id=${created.repository_id} branch=${created.default_branch} git=${created.git_available}`,
      );
      setRepoForm({ ...EMPTY_REPOSITORY, projectId: repoForm.projectId });
      await refresh();
    } catch (reason: unknown) {
      setError(toAppError(reason, "cid-workspace-repo"));
    } finally {
      endAction();
    }
  };

  const handleCreateWorkspace = async () => {
    if (!beginAction()) return;
    setError(null);
    setOutcome(null);
    try {
      if (
        wsForm.repositoryId.trim().length === 0 ||
        wsForm.taskId.trim().length === 0 ||
        wsForm.baseCommit.trim().length === 0
      ) {
        fail("repository id, task id and base commit are required", "cid-workspace-form");
        return;
      }
      const created = await client.createWorkspace({
        nodeTaskId: wsForm.taskId.trim(),
        repositoryId: wsForm.repositoryId.trim(),
        baseCommit: wsForm.baseCommit.trim(),
        workspaceType: "git_worktree",
        idempotencyKey: newIdempotencyKey(),
      });
      setOutcome(
        `state=WORKSPACE_CREATED workspace_id=${created.workspace_id} branch=${created.branch_name} dirty=${created.dirty_state}`,
      );
      await refresh();
    } catch (reason: unknown) {
      setError(toAppError(reason, "cid-workspace-create"));
    } finally {
      endAction();
    }
  };

  const handleCapture = async (workspace: WorkspaceView) => {
    if (!beginAction()) return;
    setError(null);
    setOutcome(null);
    try {
      const captured = await client.captureWorkspace({
        workspaceId: workspace.workspace_id,
        idempotencyKey: newIdempotencyKey(),
      });
      setOutcome(
        `state=WORKSPACE_CAPTURED workspace_id=${workspace.workspace_id} dirty=${captured.dirty_state} head=${captured.head_commit ?? ""}`,
      );
      await refresh();
    } catch (reason: unknown) {
      setError(toAppError(reason, "cid-workspace-capture"));
    } finally {
      endAction();
    }
  };

  const handleRemove = async (workspace: WorkspaceView) => {
    if (!beginAction()) return;
    setError(null);
    setOutcome(null);
    try {
      const removed = await client.removeWorkspace({
        workspaceId: workspace.workspace_id,
        confirmNoActiveAttempt: true,
        idempotencyKey: newIdempotencyKey(),
      });
      setOutcome(
        `state=${removed.state} workspace_id=${workspace.workspace_id} ${removed.message ?? ""}`,
      );
      await refresh();
    } catch (reason: unknown) {
      setError(toAppError(reason, "cid-workspace-remove"));
    } finally {
      endAction();
    }
  };

  const repositoryColumns = [
    { title: "仓库 ID", dataIndex: "repository_id", key: "repository_id" },
    { title: "名称", dataIndex: "name", key: "name" },
    { title: "根目录", dataIndex: "canonical_root", key: "canonical_root" },
    { title: "默认分支", dataIndex: "default_branch", key: "default_branch" },
  ];

  const workspaceColumns = [
    { title: "工作区 ID", dataIndex: "workspace_id", key: "workspace_id" },
    { title: "分支", dataIndex: "branch_name", key: "branch_name" },
    { title: "路径", dataIndex: "canonical_path", key: "canonical_path" },
    { title: "脏状态", dataIndex: "dirty_state", key: "dirty_state" },
    { title: "租约", dataIndex: "lease_state", key: "lease_state" },
    {
      title: "操作",
      key: "actions",
      render: (_value: unknown, workspace: WorkspaceView) => (
        <Space>
          <Button
            size="small"
            disabled={busy || workspace.lease_state === "orphaned"}
            onClick={() => void handleCapture(workspace)}
          >
            {`刷新工作区 ${workspace.workspace_id}`}
          </Button>
          <Button
            size="small"
            disabled={busy || workspace.lease_state === "orphaned"}
            onClick={() => void handleRemove(workspace)}
          >
            {`移除工作区 ${workspace.workspace_id}`}
          </Button>
        </Space>
      ),
    },
  ];

  return (
    <section aria-label="工作区与集成" className="maestro-page">
      <Typography.Title level={4}>工作区与集成</Typography.Title>
      <Typography.Paragraph type="secondary">
        M3 D1 · 仓库来自真实 <code>repository.add/list</code>，工作区来自真实{" "}
        <code>workspace.create</code>（执行 <code>git worktree add</code>）、
        <code>workspace.capture</code> 与 <code>workspace.remove</code>；
        任务 ID 使用已存在的开发任务 ID，后端落真实执行节点并绑定工作区。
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

      <Card className="mv-card" title="登记仓库" style={{ marginBottom: 16 }}>
        <Space direction="vertical" style={{ width: "100%" }}>
          <Input
            aria-label="项目 ID"
            placeholder="项目 ID（project_id）"
            value={repoForm.projectId}
            autoCapitalize="off"
            autoCorrect="off"
            spellCheck={false}
            onChange={(event) => setRepoForm({ ...repoForm, projectId: event.target.value })}
          />
          <Input
            aria-label="仓库目录"
            placeholder="仓库目录（canonical_root）"
            value={repoForm.canonicalRoot}
            autoCapitalize="off"
            autoCorrect="off"
            spellCheck={false}
            onChange={(event) => setRepoForm({ ...repoForm, canonicalRoot: event.target.value })}
          />
          <Input
            aria-label="仓库名称"
            placeholder="仓库名称（可选）"
            value={repoForm.name}
            onChange={(event) => setRepoForm({ ...repoForm, name: event.target.value })}
          />
          <Button type="primary" disabled={busy} onClick={() => void handleAddRepository()}>
            登记仓库
          </Button>
        </Space>
      </Card>

      <Card className="mv-card" title={`仓库列表（${repositories.length}）`} style={{ marginBottom: 16 }}>
        <Table rowKey="repository_id" dataSource={repositories} columns={repositoryColumns} />
      </Card>

      <Card className="mv-card" title="创建工作区（Git Worktree）" style={{ marginBottom: 16 }}>
        <Space direction="vertical" style={{ width: "100%" }}>
          <Input
            aria-label="仓库 ID"
            placeholder="仓库 ID（repository_id）"
            value={wsForm.repositoryId}
            autoCapitalize="off"
            autoCorrect="off"
            spellCheck={false}
            onChange={(event) => setWsForm({ ...wsForm, repositoryId: event.target.value })}
          />
          <Input
            aria-label="任务 ID"
            placeholder="开发任务 ID（development_task_id）"
            value={wsForm.taskId}
            autoCapitalize="off"
            autoCorrect="off"
            spellCheck={false}
            onChange={(event) => setWsForm({ ...wsForm, taskId: event.target.value })}
          />
          <Input
            aria-label="基准提交"
            placeholder="基准提交（base_commit）"
            value={wsForm.baseCommit}
            autoCapitalize="off"
            autoCorrect="off"
            spellCheck={false}
            onChange={(event) => setWsForm({ ...wsForm, baseCommit: event.target.value })}
          />
          <Button type="primary" disabled={busy} onClick={() => void handleCreateWorkspace()}>
            创建工作区
          </Button>
        </Space>
      </Card>

      <Card className="mv-card" title={`工作区列表（${workspaces.length}）`}>
        <Table
          rowKey="workspace_id"
          dataSource={workspaces}
          columns={workspaceColumns}
          pagination={false}
        />
      </Card>
    </section>
  );
}
