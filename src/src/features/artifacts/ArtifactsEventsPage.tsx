import { useCallback, useEffect, useRef, useState } from "react";
import type { JSX } from "react";
import { Alert, Button, Card, Input, Space, Table, Typography } from "@maestro/ui";

import {
  newIdempotencyKey,
  toAppError,
  type AppError,
  type ArtifactView,
  type HandoffView,
  type IpcClient,
} from "../../shared/api/ipc.js";

export interface ArtifactsEventsPageProps {
  readonly client: IpcClient;
}

interface ArtifactForm {
  readonly projectId: string;
  readonly artifactType: string;
  readonly name: string;
  readonly uri: string;
  readonly contentHash: string;
}

const EMPTY_ARTIFACT: ArtifactForm = {
  projectId: "project-m0",
  artifactType: "doc",
  name: "",
  uri: "",
  contentHash: "",
};

/**
 * M3 D2 artifact registry + handoff page (`/artifacts-events`).
 *
 * Artifacts come from real `artifact.register/list/get/open` (local files are
 * hash-verified); handoffs come from real `handoff.list/get/accept/consume`.
 */
export function ArtifactsEventsPage({ client }: ArtifactsEventsPageProps): JSX.Element {
  const [artifacts, setArtifacts] = useState<readonly ArtifactView[]>([]);
  const [handoffs, setHandoffs] = useState<readonly HandoffView[]>([]);
  const [form, setForm] = useState<ArtifactForm>(EMPTY_ARTIFACT);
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
      const [artifactPage, handoffPage] = await Promise.all([
        client.listArtifacts({}),
        client.listHandoffs({ pageSize: 50 }),
      ]);
      setArtifacts(artifactPage.items);
      setHandoffs(handoffPage.items);
    } catch (reason: unknown) {
      setError(toAppError(reason, "cid-artifacts-refresh"));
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

  const handleRefresh = async () => {
    if (!beginAction()) return;
    setError(null);
    try {
      await refresh();
      setOutcome("state=LISTS_REFRESHED");
    } catch (reason: unknown) {
      setError(toAppError(reason, "cid-artifacts-refresh-manual"));
    } finally {
      endAction();
    }
  };

  const handleRegister = async () => {
    if (!beginAction()) return;
    setError(null);
    setOutcome(null);
    try {
      if (
        form.projectId.trim().length === 0 ||
        form.artifactType.trim().length === 0 ||
        form.name.trim().length === 0 ||
        form.uri.trim().length === 0 ||
        form.contentHash.trim().length === 0
      ) {
        fail(
          "project id, artifact type, name, uri and content hash are required",
          "cid-artifact-form",
        );
        return;
      }
      const created = await client.registerArtifact({
        projectId: form.projectId.trim(),
        artifactType: form.artifactType.trim(),
        name: form.name.trim(),
        uri: form.uri.trim(),
        contentHash: form.contentHash.trim(),
        idempotencyKey: newIdempotencyKey(),
      });
      setOutcome(
        `state=ARTIFACT_REGISTERED artifact_id=${created.artifact_id} version=${created.version_no ?? 1}`,
      );
      setForm({ ...EMPTY_ARTIFACT, projectId: form.projectId, artifactType: form.artifactType });
      await refresh();
    } catch (reason: unknown) {
      setError(toAppError(reason, "cid-artifact-register"));
    } finally {
      endAction();
    }
  };

  const handleOpen = async (artifact: ArtifactView) => {
    if (!beginAction()) return;
    setError(null);
    setOutcome(null);
    try {
      const opened = await client.openArtifact({ artifactId: artifact.artifact_id });
      setOutcome(
        `state=${opened.state} artifact_id=${artifact.artifact_id} ${opened.message ?? ""}`,
      );
    } catch (reason: unknown) {
      setError(toAppError(reason, "cid-artifact-open"));
    } finally {
      endAction();
    }
  };

  const handleAccept = async (handoff: HandoffView) => {
    if (!beginAction()) return;
    setError(null);
    setOutcome(null);
    try {
      const accepted = await client.acceptHandoff({
        handoffId: handoff.handoff_id,
        idempotencyKey: newIdempotencyKey(),
      });
      setOutcome(`state=${accepted.state} handoff_id=${accepted.handoff_id}`);
      await refresh();
    } catch (reason: unknown) {
      setError(toAppError(reason, "cid-handoff-accept"));
    } finally {
      endAction();
    }
  };

  const handleConsume = async (handoff: HandoffView) => {
    if (!beginAction()) return;
    setError(null);
    setOutcome(null);
    try {
      const consumed = await client.consumeHandoff({
        handoffId: handoff.handoff_id,
        idempotencyKey: newIdempotencyKey(),
      });
      setOutcome(`state=${consumed.state} handoff_id=${consumed.handoff_id}`);
      await refresh();
    } catch (reason: unknown) {
      setError(toAppError(reason, "cid-handoff-consume"));
    } finally {
      endAction();
    }
  };

  const artifactColumns = [
    { title: "产物 ID", dataIndex: "artifact_id", key: "artifact_id" },
    { title: "名称", dataIndex: "name", key: "name" },
    { title: "类型", dataIndex: "artifact_type", key: "artifact_type" },
    { title: "URI", dataIndex: "uri", key: "uri" },
    { title: "版本", dataIndex: "version_no", key: "version_no" },
    { title: "内容哈希", dataIndex: "content_hash", key: "content_hash" },
    {
      title: "操作",
      key: "actions",
      render: (_value: unknown, artifact: ArtifactView) => (
        <Space>
          <Button
            size="small"
            disabled={busy}
            onClick={() => void handleOpen(artifact)}
          >
            {`打开产物 ${artifact.artifact_id}`}
          </Button>
        </Space>
      ),
    },
  ];

  const handoffColumns = [
    { title: "交接 ID", dataIndex: "handoff_id", key: "handoff_id" },
    { title: "来源节点", dataIndex: "source_node_task_id", key: "source_node_task_id" },
    { title: "目标节点", dataIndex: "target_node_task_id", key: "target_node_task_id" },
    { title: "状态", dataIndex: "state", key: "state" },
    { title: "过期时间", dataIndex: "expires_at", key: "expires_at" },
    {
      title: "操作",
      key: "actions",
      render: (_value: unknown, handoff: HandoffView) => (
        <Space>
          <Button
            size="small"
            disabled={busy || handoff.state !== "created"}
            onClick={() => void handleAccept(handoff)}
          >
            {`接受交接 ${handoff.handoff_id}`}
          </Button>
          <Button
            size="small"
            disabled={busy || handoff.state !== "accepted"}
            onClick={() => void handleConsume(handoff)}
          >
            {`消费交接 ${handoff.handoff_id}`}
          </Button>
        </Space>
      ),
    },
  ];

  return (
    <section aria-label="产物与事件" className="maestro-page">
      <Typography.Title level={4}>产物与事件</Typography.Title>
      <Typography.Paragraph type="secondary">
        M3 D2 · 产物来自真实 <code>artifact.register/list/get/open</code>（本地文件校验
        SHA-256）；交接来自真实 <code>handoff.list/get/accept/consume</code>，
        接受与消费是两个独立动作。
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

      <Card className="mv-card" title="登记产物" style={{ marginBottom: 16 }}>
        <Space direction="vertical" style={{ width: "100%" }}>
          <Input
            aria-label="项目 ID"
            placeholder="项目 ID（project_id）"
            value={form.projectId}
            autoCapitalize="off"
            autoCorrect="off"
            spellCheck={false}
            onChange={(event) => setForm({ ...form, projectId: event.target.value })}
          />
          <Input
            aria-label="产物类型"
            placeholder="产物类型（artifact_type）"
            value={form.artifactType}
            autoCapitalize="off"
            autoCorrect="off"
            spellCheck={false}
            onChange={(event) => setForm({ ...form, artifactType: event.target.value })}
          />
          <Input
            aria-label="产物名称"
            placeholder="产物名称（name）"
            value={form.name}
            onChange={(event) => setForm({ ...form, name: event.target.value })}
          />
          <Input
            aria-label="产物路径"
            placeholder="产物 URI（本地绝对路径或 file://）"
            value={form.uri}
            autoCapitalize="off"
            autoCorrect="off"
            spellCheck={false}
            onChange={(event) => setForm({ ...form, uri: event.target.value })}
          />
          <Input
            aria-label="内容哈希"
            placeholder="内容哈希（SHA-256 十六进制 64 位）"
            value={form.contentHash}
            autoCapitalize="off"
            autoCorrect="off"
            spellCheck={false}
            onChange={(event) => setForm({ ...form, contentHash: event.target.value })}
          />
          <Space>
            <Button type="primary" disabled={busy} onClick={() => void handleRegister()}>
              登记产物
            </Button>
            <Button disabled={busy} onClick={() => void handleRefresh()}>
              刷新产物与交接
            </Button>
          </Space>
        </Space>
      </Card>

      <Card className="mv-card" title={`产物列表（${artifacts.length}）`} style={{ marginBottom: 16 }}>
        <Table
          rowKey="artifact_id"
          dataSource={artifacts}
          columns={artifactColumns}
          pagination={false}
        />
      </Card>

      <Card className="mv-card" title={`交接列表（${handoffs.length}）`}>
        <Table
          rowKey="handoff_id"
          dataSource={handoffs}
          columns={handoffColumns}
          pagination={false}
        />
      </Card>
    </section>
  );
}
