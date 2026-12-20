import type { JSX } from "react";
import { Alert, Button, Empty, Skeleton, Table, Typography } from "@maestro/ui";
import type { TableColumnsType } from "@maestro/ui";

import {
  redactDiagnosticText,
  type AgentClientInstallationView,
  type CliInstallationView,
  type ScanMode,
} from "../../shared/api/ipc.js";
import {
  startupScanCounters,
  visibleStartupScanData,
  type StartupScanData,
  type StartupScanSnapshot,
} from "./state-machine.js";

export interface StartupCliPageProps {
  readonly snapshot: StartupScanSnapshot;
  readonly onRescan: (mode: ScanMode) => void;
}

interface StartupRow {
  readonly key: string;
  readonly name: string;
  readonly path: string;
  readonly version: string;
  readonly source: string;
  readonly capabilities: string;
  readonly health: string;
  readonly assignable: string;
}

function dash(value: string | null | undefined): string {
  return value === null || value === undefined || value.trim().length === 0 ? "—" : value;
}

function capabilityList(value: Record<string, unknown>): string {
  const keys = Object.keys(value);
  return keys.length === 0 ? "—" : keys.join(", ");
}

/**
 * One row per real installation. Fields the contract does not carry (for
 * example a version on `CliInstallation`) stay "—" instead of being guessed.
 */
export function buildStartupRows(data: StartupScanData): readonly StartupRow[] {
  const cliRows: StartupRow[] = data.cliInstallations.map((row: CliInstallationView) => ({
    key: `cli:${row.installation_id}`,
    name: dash(row.display_name === "" ? row.cli_kind : row.display_name),
    path: dash(row.executable_path),
    version: "—",
    source: "—",
    capabilities: dash(
      capabilityList(row.capabilities) === "—"
        ? row.protocol_versions.join(", ")
        : capabilityList(row.capabilities),
    ),
    health: dash(row.health_state),
    assignable: row.enabled && row.adapter_state === "available" ? "yes" : "no",
  }));
  const agentRows: StartupRow[] = data.agentClients.map((row: AgentClientInstallationView) => ({
    key: `agent:${row.app_installation_id}`,
    name: dash(row.display_name),
    path: dash(row.executable_path ?? row.install_path),
    version: dash(row.version_raw),
    source: dash(row.discovery_sources.join(", ")),
    capabilities: dash(capabilityList(row.capability_snapshot)),
    health: dash(row.adapter_state),
    assignable: row.adapter_state === "available" ? "yes" : "no",
  }));
  return [...cliRows, ...agentRows];
}

const ROW_COLUMNS: TableColumnsType<StartupRow> = [
  { title: "名称", dataIndex: "name", key: "name" },
  { title: "路径", dataIndex: "path", key: "path", render: (value: string) => redactDiagnosticText(value) },
  { title: "版本", dataIndex: "version", key: "version" },
  { title: "来源", dataIndex: "source", key: "source" },
  { title: "能力", dataIndex: "capabilities", key: "capabilities" },
  { title: "健康", dataIndex: "health", key: "health" },
  { title: "可分配", dataIndex: "assignable", key: "assignable" },
];

export function StartupCliPage({ snapshot, onRescan }: StartupCliPageProps): JSX.Element {
  const data = visibleStartupScanData(snapshot);
  const counters = data === null ? null : startupScanCounters(data);
  // Only installations that can actually be assigned are actionable here.
  // Counters above still reflect the full, real scan (discovered/available/abnormal).
  const rows = data === null ? [] : buildStartupRows(data).filter((row) => row.assignable === "yes");
  const busy = snapshot.state === "loading";
  const error =
    snapshot.state === "error" ||
    snapshot.state === "permission-denied" ||
    snapshot.state === "conflict"
      ? snapshot.error
      : null;

  return (
    <section aria-label="启动与资源" className="maestro-page">
      <Typography.Title level={4}>启动与资源</Typography.Title>
      <p className="maestro-page-sub">
        应用启动首先扫描本机可用 Agent CLI。扫描结果进入本机执行资源池，不创建员工、团队或员工会话。
      </p>
      <p className="maestro-health" role="status" aria-live="polite">
        <strong>{snapshot.label}</strong>
        {snapshot.state === "offline" ? ` — ${redactDiagnosticText(snapshot.reason)}` : ""}
        {error === null ? "" : ` — ${error.code}: ${redactDiagnosticText(error.message)}`}
      </p>

      {busy || snapshot.state === "initial" ? (
        <div className="maestro-status" role="status" aria-live="polite">
          <Skeleton active paragraph={{ rows: 2 }} />
          <span>{snapshot.label}</span>
        </div>
      ) : null}

      {error === null ? null : (
        <Alert
          type="error"
          showIcon
          title={snapshot.label}
          description={`${error.code}: ${redactDiagnosticText(error.message)} (retryable: ${String(error.retryable)}) correlation_id: ${error.correlation_id}`}
        />
      )}
      {snapshot.state === "offline" ? (
        <Alert
          type="warning"
          showIcon
          title={snapshot.label}
          description={redactDiagnosticText(snapshot.reason)}
        />
      ) : null}
      {snapshot.state === "disabled" ? (
        <Alert
          type="warning"
          showIcon
          title={snapshot.label}
          description="Installations were discovered but none reports a supported, enabled adapter."
        />
      ) : null}

      <dl className="maestro-kv" aria-label="Discovery counters">
        <dt>发现数</dt>
        <dd>{counters?.discovered ?? "—"}</dd>
        <dt>可用数</dt>
        <dd>{counters?.available ?? "—"}</dd>
        <dt>异常数</dt>
        <dd>{counters?.abnormal ?? "—"}</dd>
        <dt>未分类候选</dt>
        <dd>{data?.scan.unclassified_candidate_count ?? "—"}</dd>
      </dl>

      {data === null ? null : (
        <>
          {snapshot.state === "empty" ? (
            <Empty description="No agents discovered" />
          ) : null}
          <Table<StartupRow>
            rowKey="key"
            size="small"
            pagination={false}
            dataSource={[...rows]}
            columns={ROW_COLUMNS}
            locale={{ emptyText: "No CLI installations discovered" }}
          />
          {data.scan.provider_failures.length === 0 ? null : (
            <Table
              rowKey="provider_id"
              size="small"
              pagination={false}
              dataSource={[...data.scan.provider_failures]}
              columns={[
                { title: "Provider", dataIndex: "provider_id", key: "provider_id" },
                { title: "Error Code", dataIndex: "error_code", key: "error_code" },
                {
                  title: "Message",
                  dataIndex: "message",
                  key: "message",
                  render: (value: string) => redactDiagnosticText(value),
                },
              ]}
              locale={{ emptyText: "No provider outcomes" }}
            />
          )}
        </>
      )}

      <div className="maestro-actions">
        <Button type="primary" onClick={() => onRescan("incremental")} disabled={busy}>
          重新扫描
        </Button>
        <Button onClick={() => onRescan("full")} disabled={busy}>
          完整扫描
        </Button>
      </div>
    </section>
  );
}
