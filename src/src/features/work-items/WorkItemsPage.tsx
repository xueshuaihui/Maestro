import { useCallback, useEffect, useState } from "react";
import type { JSX } from "react";
import {
  Alert,
  Button,
  Card,
  Input,
  Select,
  Space,
  Table,
  Typography,
} from "@maestro/ui";

import {
  newIdempotencyKey,
  toAppError,
  type AppError,
  type IpcClient,
  type WorkItemPriority,
  type WorkItemView,
  WORK_ITEM_PRIORITIES,
} from "../../shared/api/ipc.js";

export interface WorkItemsPageProps {
  readonly client: IpcClient;
}

interface CreateForm {
  readonly title: string;
  readonly description: string;
  readonly priority: WorkItemPriority;
}

const EMPTY_FORM: CreateForm = { title: "", description: "", priority: "normal" };

/**
 * M0 D5 workbench page. Every value rendered in the list comes from a real
 * `workItem.list` response; every created row comes from a real
 * `workItem.create` call. The create idempotency key is held for the lifetime
 * of one submit episode so a repeat click is a provable replay.
 */
export function WorkItemsPage({ client }: WorkItemsPageProps): JSX.Element {
  const [form, setForm] = useState<CreateForm>(EMPTY_FORM);
  const [items, setItems] = useState<readonly WorkItemView[]>([]);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<AppError | null>(null);
  const [outcome, setOutcome] = useState("");
  const createKey = useState<string | null>(null);

  const refresh = useCallback(async () => {
    try {
      const page = await client.listWorkItems();
      setItems(page.items);
      setError(null);
    } catch (reason: unknown) {
      setError(toAppError(reason, "cid-d5-list-error"));
    }
  }, [client]);

  useEffect(() => {
    void refresh();
  }, [refresh]);

  const handleCreate = useCallback(async () => {
    if (form.title.trim().length === 0) {
      setOutcome("state=FAILED message=title is required");
      return;
    }
    setBusy(true);
    try {
      const key = createKey[0] ?? newIdempotencyKey();
      createKey[1](key);
      const created = await client.createWorkItem({
        projectId: "project-m0",
        title: form.title.trim(),
        description: form.description,
        priority: form.priority,
        idempotencyKey: key,
      });
      setOutcome(
        `state=CREATED work_item_id=${created.work_item_id} status=${created.status} version=${created.version ?? "—"}`,
      );
      setForm(EMPTY_FORM);
      createKey[1](null);
      setError(null);
      await refresh();
    } catch (reason: unknown) {
      const appError = toAppError(reason, "cid-d5-create-error");
      setError(appError);
      setOutcome(`state=FAILED error_code=${appError.code} message=${appError.message}`);
    } finally {
      setBusy(false);
    }
  }, [client, form, createKey, refresh]);

  const columns = [
    { title: "需求标题", dataIndex: "title", key: "title" },
    { title: "需求 ID", dataIndex: "work_item_id", key: "work_item_id" },
    { title: "状态", dataIndex: "status", key: "status" },
    { title: "优先级版本", dataIndex: "version", key: "version" },
  ];

  return (
    <section aria-label="需求工作台">
      <Typography.Title level={4}>需求工作台</Typography.Title>
      <Typography.Paragraph type="secondary">
        M0 · 表单创建 Work Item，落库后列表可见，刷新后仍在。
      </Typography.Paragraph>

      <Card title="新建需求" style={{ marginBottom: 16 }}>
        <Space direction="vertical" style={{ width: "100%" }} size="middle">
          <Input
            aria-label="需求标题"
            placeholder="需求标题"
            value={form.title}
            onChange={(event) => setForm({ ...form, title: event.target.value })}
          />
          <Input.TextArea
            aria-label="需求描述"
            placeholder="需求描述"
            value={form.description}
            onChange={(event) => setForm({ ...form, description: event.target.value })}
            rows={3}
          />
          <Select<WorkItemPriority>
            aria-label="优先级"
            value={form.priority}
            onChange={(value) => setForm({ ...form, priority: value })}
            style={{ width: 160 }}
            options={WORK_ITEM_PRIORITIES.map((priority) => ({ value: priority, label: priority }))}
          />
          <Space>
            <Button type="primary" loading={busy} onClick={() => void handleCreate()}>
              创建需求
            </Button>
            <Button onClick={() => void refresh()} disabled={busy}>
              刷新列表
            </Button>
          </Space>
          {outcome.length > 0 ? <Typography.Text code>{outcome}</Typography.Text> : null}
          {error !== null ? <Alert type="error" showIcon message={error.message} /> : null}
        </Space>
      </Card>

      <Card title={`需求列表（${items.length}）`}>
        <Table
          rowKey="work_item_id"
          dataSource={items}
          columns={columns}
          pagination={false}
          locale={{ emptyText: "暂无需求，先用上方表单创建一条" }}
        />
      </Card>
    </section>
  );
}
