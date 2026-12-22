import { useCallback, useEffect, useState } from "react";
import type { JSX } from "react";
import { Alert, Button, Card, Input, Space, Table, Typography } from "@maestro/ui";

import {
  newIdempotencyKey,
  toAppError,
  type AppError,
  type EmployeeView,
  type IpcClient,
} from "../../shared/api/ipc.js";

export interface EmployeeLibraryPageProps {
  readonly client: IpcClient;
}

interface CreateForm {
  readonly displayName: string;
  readonly skillTags: string;
  readonly roleIds: string;
}

const EMPTY_FORM: CreateForm = { displayName: "", skillTags: "", roleIds: "" };

/**
 * M2 D2 employee directory page.
 *
 * Every row comes from a real `employee.list`; creating calls the real
 * `employee.create` (rows in `employee_profiles` +
 * `employee_role_qualifications`) and disabling calls `employee.disable`.
 */
export function EmployeeLibraryPage({ client }: EmployeeLibraryPageProps): JSX.Element {
  const [employees, setEmployees] = useState<readonly EmployeeView[]>([]);
  const [form, setForm] = useState<CreateForm>(EMPTY_FORM);
  const [busy, setBusy] = useState(false);
  const [outcome, setOutcome] = useState<string | null>(null);
  const [error, setError] = useState<AppError | null>(null);

  const refresh = useCallback(async () => {
    try {
      const page = await client.listEmployees({ pageSize: 50 });
      setEmployees(page.items);
    } catch (reason: unknown) {
      setError(toAppError(reason, "cid-employee-refresh"));
    }
  }, [client]);

  useEffect(() => {
    void refresh();
  }, [refresh]);

  const handleCreate = async () => {
    if (form.displayName.trim().length === 0) {
      setOutcome(null);
      setError({
        code: "IPC_INVALID_ARGUMENT",
        message: "display_name is required",
        retryable: false,
        correlation_id: "cid-employee-form",
      });
      return;
    }
    setBusy(true);
    setError(null);
    setOutcome(null);
    try {
      const split = (raw: string): string[] =>
        raw
          .split(",")
          .map((entry) => entry.trim())
          .filter((entry) => entry.length > 0);
      const skillTags = split(form.skillTags);
      const roleIds = split(form.roleIds);
      const created = await client.createEmployee({
        displayName: form.displayName.trim(),
        ...(skillTags.length > 0 ? { skillTags } : {}),
        ...(roleIds.length > 0 ? { roleIds } : {}),
        idempotencyKey: newIdempotencyKey(),
      });
      setOutcome(
        `state=EMPLOYEE_CREATED employee_id=${created.employee_id} status=${created.status}`,
      );
      setForm(EMPTY_FORM);
      await refresh();
    } catch (reason: unknown) {
      setError(toAppError(reason, "cid-employee-create"));
    } finally {
      setBusy(false);
    }
  };

  const handleDisable = async (employee: EmployeeView) => {
    setBusy(true);
    setError(null);
    setOutcome(null);
    try {
      const disabled = await client.disableEmployee({
        id: employee.employee_id,
        idempotencyKey: newIdempotencyKey(),
      });
      setOutcome(
        `state=EMPLOYEE_DISABLED employee_id=${employee.employee_id} result=${disabled.state}`,
      );
      await refresh();
    } catch (reason: unknown) {
      setError(toAppError(reason, "cid-employee-disable"));
    } finally {
      setBusy(false);
    }
  };

  const columns = [
    { title: "员工 ID", dataIndex: "employee_id", key: "employee_id" },
    { title: "姓名", dataIndex: "display_name", key: "display_name" },
    { title: "状态", dataIndex: "status", key: "status" },
    {
      title: "岗位",
      key: "role_ids",
      render: (_value: unknown, employee: EmployeeView) => (
        <span>{(employee.role_ids ?? []).join(", ") || "—"}</span>
      ),
    },
    {
      title: "操作",
      key: "actions",
      render: (_value: unknown, employee: EmployeeView) => (
        <Button
          size="small"
          disabled={busy || employee.status !== "active"}
          onClick={() => void handleDisable(employee)}
        >
          停用员工
        </Button>
      ),
    },
  ];

  return (
    <section aria-label="员工档案" className="maestro-page">
      <Typography.Title level={4}>员工档案</Typography.Title>
      <Typography.Paragraph type="secondary">
        M2 D2 · 员工来自真实 <code>employee.create</code> / <code>employee.list</code> /{" "}
        <code>employee.disable</code>；岗位引用已存在的真实岗位，重启后仍在。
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

      <Card className="mv-card" title="新建员工" style={{ marginBottom: 16 }}>
        <Space direction="vertical" style={{ width: "100%" }}>
          <Input
            aria-label="员工姓名"
            placeholder="姓名（display_name）"
            value={form.displayName}
            onChange={(event) => setForm({ ...form, displayName: event.target.value })}
          />
          <Input
            aria-label="员工技能"
            placeholder="技能标签，逗号分隔（skill_tags）"
            value={form.skillTags}
            onChange={(event) => setForm({ ...form, skillTags: event.target.value })}
          />
          <Input
            aria-label="员工岗位ID"
            placeholder="岗位 ID，逗号分隔（role_ids，可选）"
            value={form.roleIds}
            onChange={(event) => setForm({ ...form, roleIds: event.target.value })}
          />
          <Button type="primary" disabled={busy} onClick={() => void handleCreate()}>
            新建员工
          </Button>
        </Space>
      </Card>

      <Card className="mv-card" title={`员工列表（${employees.length}）`}>
        <Table
          rowKey="employee_id"
          dataSource={employees}
          columns={columns}
          pagination={false}
          locale={{ emptyText: "暂无员工，先新建一个" }}
        />
      </Card>
    </section>
  );
}
