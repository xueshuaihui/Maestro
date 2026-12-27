import { useState } from "react";
import type { JSX } from "react";
import { Button, Checkbox, Dialog, DialogButton, Input, Radio, Table, Typography } from "@maestro/ui";
import type { TableColumnsType } from "@maestro/ui";

import type { PageSnapshot } from "./state-machine.js";
import { daemonIsRunning } from "./state-machine.js";
import type {
  AgentClientListResultView,
  AppError,
  BuildIdentityView,
  CliListResultView,
  CliScanResultView,
  DbBackupInfoView,
  DbMutationView,
  DbStatusView,
  EventEnvelopeView,
  EventPageView,
  OperationResultView,
  OutboxEntryView,
  ScanMode,
  SystemStatusView,
  VersionInfoView,
} from "../../shared/api/ipc.js";
import { redactDiagnosticText, SCAN_MODES } from "../../shared/api/ipc.js";
import { StatusPanel } from "../workbench/StatusPanel.js";

export interface DiagnosticsPageProps {
  readonly snapshot: PageSnapshot;
  readonly lastStatus: SystemStatusView | null;
  readonly versionInfo: VersionInfoView | null;
  readonly rawResponse: string;
  readonly shutdownResult: OperationResultView | null;
  readonly dbStatus: DbStatusView | null;
  readonly dbStatusJson: string;
  readonly dbError: AppError | null;
  readonly dbResult: string;
  readonly dbLast: DbMutationView | null;
  readonly dbOutcome: string;
  readonly dbBusy: boolean;
  readonly dbReplay: boolean;
  readonly lastDbKey: string;
  readonly injectionArmed: boolean;
  // TASK-I1.1-006 event store / outbox diagnostics.
  readonly eventAfterCursor: string;
  readonly eventLimit: string;
  readonly eventPage: EventPageView | null;
  readonly eventError: AppError | null;
  readonly eventResult: string;
  readonly eventOutcome: string;
  readonly eventBusy: boolean;
  readonly onEventAfterCursorChange: (value: string) => void;
  readonly onEventLimitChange: (value: string) => void;
  readonly onReplayEvents: () => void;
  // TASK-I1.1-013 discovery diagnostics: one `cli.scan` per click, rendered
  // as Running / Done / Error from the real IPC response only.
  readonly scanOutcome: string;
  readonly scanResult: string;
  readonly scanError: AppError | null;
  readonly scanBusy: boolean;
  readonly scanView: CliScanResultView | null;
  readonly cliList: CliListResultView | null;
  readonly cliListError: AppError | null;
  readonly cliListBusy: boolean;
  readonly agentClients: AgentClientListResultView | null;
  readonly agentClientsError: AppError | null;
  readonly agentClientsBusy: boolean;
  readonly onScanCli: (mode: ScanMode, includePaths: readonly string[]) => void;
  readonly onRefreshCliList: () => void;
  readonly onRefreshAgentClients: (includeMissing: boolean) => void;
  readonly onDbReplayChange: (checked: boolean) => void;
  readonly onRefreshDb: () => void;
  readonly onMigrate: () => void;
  readonly onBackup: () => void;
  readonly onRestoreBackup: (backup: DbBackupInfoView) => void;
  readonly onArmInjection: () => void;
  readonly onRunInjectedMigrate: () => void;
  readonly onShowLoading: () => void;
  readonly onShowEmpty: () => void;
  readonly onShowError: () => void;
  readonly onShowOffline: () => void;
  readonly onRetry: () => void;
  readonly onInvokeVersion: () => void;
  readonly onInvokeStatus: () => void;
  readonly onOpenDesignSystem: () => void;
  readonly onRefreshHealth: () => void;
  readonly onRestartDaemon: () => void;
  readonly onShutdownDaemon: () => void;
}

function BuildField({ label, value }: { readonly label: string; readonly value: string }): JSX.Element {
  return (
    <>
      <dt>{label}</dt>
      <dd>{redactDiagnosticText(value)}</dd>
    </>
  );
}

function buildIdentity(status: SystemStatusView | null): BuildIdentityView | null {
  return status?.build ?? null;
}

function text(value: string | number | undefined): string {
  return value === undefined ? "—" : String(value);
}

function nullableText(value: string | null | undefined): string {
  return value === null || value === undefined ? "—" : value;
}

/**
 * Daemon health is stated three ways — word, icon and colour — so it never
 * depends on colour alone. The word is the accessible name of the icon.
 */
function HealthState({ status }: { readonly status: SystemStatusView | null }): JSX.Element {
  if (status === null) {
    return <p role="status">Health pending</p>;
  }
  const running = daemonIsRunning(status);
  const stopped = status.daemon_state === "STOPPED";
  const icon = running ? "●" : stopped ? "■" : "▲";
  const word = running ? "running" : stopped ? "stopped" : "disconnected";
  return (
    <p className="maestro-health" role="status" aria-live="polite">
      <span aria-hidden="true">{icon}</span>{" "}
      <strong>{status.daemon_state}</strong>{" "}
      <span>({word})</span>
      {status.reason === undefined ? null : (
        <span> — reason: {redactDiagnosticText(status.reason)}</span>
      )}
    </p>
  );
}

/**
 * DB diagnostics block (TASK-I1.1-016, AC-01/AC-02/AC-03).
 *
 * Every field is copied from a real `db.getStatus` / `db.*` response held by
 * `App.tsx`; this component never invokes IPC and never computes DB state.
 */
function DatabaseSection({
  dbStatus,
  dbStatusJson,
  dbError,
  dbResult,
  dbLast,
  dbOutcome,
  dbBusy,
  dbReplay,
  lastDbKey,
  onDbReplayChange,
  onRefreshDb,
  onMigrate,
  onBackup,
  onRestoreBackup,
}: Pick<
  DiagnosticsPageProps,
  | "dbStatus"
  | "dbStatusJson"
  | "dbError"
  | "dbResult"
  | "dbLast"
  | "dbOutcome"
  | "dbBusy"
  | "dbReplay"
  | "lastDbKey"
  | "onDbReplayChange"
  | "onRefreshDb"
  | "onMigrate"
  | "onBackup"
  | "onRestoreBackup"
>): JSX.Element {
  const [selectedBackupId, setSelectedBackupId] = useState<string | null>(null);
  const [restoreOpen, setRestoreOpen] = useState(false);
  const [restoreConfirmed, setRestoreConfirmed] = useState(false);

  const backups = dbStatus?.backups ?? [];
  const selectedBackup = backups.find((backup) => backup.backup_id === selectedBackupId) ?? null;
  const canRestore = selectedBackup !== null && selectedBackup.schema_version !== null;

  const columns: TableColumnsType<DbBackupInfoView> = [
    { title: "Backup ID", dataIndex: "backup_id", key: "backup_id" },
    {
      title: "Schema Version",
      dataIndex: "schema_version",
      key: "schema_version",
      render: (value: string | null) => nullableText(value),
    },
    { title: "Created At", dataIndex: "created_at", key: "created_at" },
    { title: "Bytes", dataIndex: "bytes", key: "bytes" },
    { title: "SHA-256", dataIndex: "sha256", key: "sha256" },
    {
      title: "Restore…",
      key: "restore_select",
      render: (_value: unknown, record: DbBackupInfoView) => (
        <Radio
          checked={selectedBackupId === record.backup_id}
          onChange={() => setSelectedBackupId(record.backup_id)}
          aria-label={`Select backup ${record.backup_id} for restore`}
        />
      ),
    },
  ];

  const openRestore = (): void => {
    if (!canRestore) return;
    setRestoreConfirmed(false);
    setRestoreOpen(true);
  };

  const confirmRestore = (): void => {
    if (!canRestore || !restoreConfirmed || dbBusy || selectedBackup === null) return;
    setRestoreOpen(false);
    setRestoreConfirmed(false);
    onRestoreBackup(selectedBackup);
  };

  return (
    <section aria-label="Database (diagnostics)" style={{ marginTop: 32 }}>
      <Typography.Title level={5}>Database (diagnostics)</Typography.Title>
      <dl className="maestro-kv">
        <BuildField label="DB State" value={text(dbStatus?.db_state)} />
        <BuildField label="Schema Version" value={nullableText(dbStatus?.schema_version)} />
        <BuildField label="Latest Schema Version" value={text(dbStatus?.latest_schema_version)} />
        <BuildField label="Database File" value={text(dbStatus?.database_file)} />
        <BuildField label="Unstartable" value={dbStatus === null ? "—" : dbStatus.unstartable ? "yes" : "no"} />
        <BuildField label="Backup Dir" value={text(dbStatus?.backup_dir)} />
        <BuildField label="Backup Count" value={text(dbStatus?.backup_count)} />
        <BuildField
          label="Applied Migrations"
          value={dbStatus === null ? "—" : String(dbStatus.applied_migrations.length)}
        />
        <BuildField
          label="Waived Migrations"
          value={dbStatus === null ? "—" : String(dbStatus.waived_migrations.length)}
        />
        <BuildField label="Correlation ID" value={text(dbStatus?.correlation_id)} />
      </dl>

      <p className="maestro-health" role="status" aria-live="polite">
        <span aria-hidden="true">
          {dbStatus === null ? "○" : dbStatus.db_state === "READY" ? "●" : "▲"}
        </span>{" "}
        <strong>Last DB Result</strong> <span>{dbOutcome.length === 0 ? "—" : dbOutcome}</span>
      </p>

      {/* The mutation result is rendered from its own projection; the periodic
          `db.getStatus` snapshot never replaces it. Every field the frozen
          ui_steps record is readable here, including the backup file paths. */}
      <dl className="maestro-kv" aria-label="Last DB response fields">
        <BuildField label="Result Kind" value={nullableText(dbLast?.kind)} />
        <BuildField label="Result State" value={nullableText(dbLast?.state)} />
        <BuildField label="Result Backup ID" value={nullableText(dbLast?.backup_id)} />
        <BuildField label="Result Snapshot Path" value={nullableText(dbLast?.snapshot_path)} />
        <BuildField label="Result Metadata Path" value={nullableText(dbLast?.metadata_path)} />
        <BuildField label="Result Schema Version" value={nullableText(dbLast?.schema_version)} />
        <BuildField
          label="Result Pre-restore Backup ID"
          value={nullableText(dbLast?.pre_restore_backup_id)}
        />
        <BuildField label="Result Correlation ID" value={nullableText(dbLast?.correlation_id)} />
      </dl>

      {dbError === null ? null : (
        <p className="maestro-health" role="status" aria-live="polite">
          <span aria-hidden="true">▲</span> Last DB error: <strong>{dbError.code}</strong> —{" "}
          {redactDiagnosticText(dbError.message)} (retryable: {String(dbError.retryable)}) correlation_id:{" "}
          {dbError.correlation_id}
        </p>
      )}

      <p>
        Idempotency Key: <code>{lastDbKey.length === 0 ? "—" : lastDbKey}</code>
      </p>
      <Checkbox checked={dbReplay} onChange={(event) => onDbReplayChange(event.target.checked)}>
        Reuse last key (replay)
      </Checkbox>

      <div className="maestro-actions">
        <Button onClick={onRefreshDb} disabled={dbBusy}>
          Refresh DB Status
        </Button>
        <Button type="primary" onClick={onMigrate} disabled={dbBusy}>
          Create / Migrate
        </Button>
        <Button onClick={onBackup} disabled={dbBusy}>
          Backup Now
        </Button>
        <Button onClick={openRestore} disabled={dbBusy || !canRestore}>
          Restore…
        </Button>
      </div>

      <Table<DbBackupInfoView>
        rowKey="backup_id"
        size="small"
        pagination={false}
        dataSource={backups}
        columns={columns}
        locale={{ emptyText: "No backups yet" }}
      />

      <pre className="maestro-raw" aria-label="Last DB IPC response">
        {redactDiagnosticText(dbResult)}
      </pre>
      <pre className="maestro-raw" aria-label="Last DB status snapshot">
        {redactDiagnosticText(dbStatusJson)}
      </pre>

      <Dialog
        open={restoreOpen}
        onClose={() => {
          setRestoreOpen(false);
          setRestoreConfirmed(false);
        }}
        title="Restore database snapshot"
        footer={
          <>
            <DialogButton
              onClick={() => {
                setRestoreOpen(false);
                setRestoreConfirmed(false);
              }}
            >
              Cancel
            </DialogButton>
            <DialogButton
              primary
              danger
              disabled={!restoreConfirmed || dbBusy}
              onClick={confirmRestore}
            >
              Confirm Restore
            </DialogButton>
          </>
        }
      >
        <dl className="maestro-kv">
          <BuildField label="Backup ID" value={nullableText(selectedBackup?.backup_id)} />
          <BuildField
            label="Snapshot Schema Version"
            value={nullableText(selectedBackup?.schema_version)}
          />
          <BuildField
            label="Expected Version (bound)"
            value={nullableText(selectedBackup?.schema_version)}
          />
        </dl>
        <p>A safety backup of the current database is taken before restore.</p>
        <Checkbox
          checked={restoreConfirmed}
          onChange={(event) => setRestoreConfirmed(event.target.checked)}
        >
          I understand this replaces the current database
        </Checkbox>
      </Dialog>
    </section>
  );
}

/**
 * Event store / outbox diagnostics (TASK-I1.1-006, AC-01/AC-02/AC-03).
 *
 * Three things are on screen and nothing is computed here:
 * 1. the `event.replay` page the daemon returned (cursor / event id / type /
 *    correlation id / occurred_at), so monotonic cursors and the same
 *    `event_id` for one logical event are directly observable;
 * 2. the `event_cursor` + `last_append` extras of the last real
 *    `system.getStatus`, so a repeat observation shows `duplicate`;
 * 3. the bounded `outbox` projection, so a reclaimed lease and a single
 *    `dispatch_unknown` terminal row are observable after a restart.
 *
 * Every rendered string goes through `redactDiagnosticText`.
 */
function EventSection({
  lastStatus,
  eventAfterCursor,
  eventLimit,
  eventPage,
  eventError,
  eventResult,
  eventOutcome,
  eventBusy,
  onEventAfterCursorChange,
  onEventLimitChange,
  onReplayEvents,
}: Pick<
  DiagnosticsPageProps,
  | "lastStatus"
  | "eventAfterCursor"
  | "eventLimit"
  | "eventPage"
  | "eventError"
  | "eventResult"
  | "eventOutcome"
  | "eventBusy"
  | "onEventAfterCursorChange"
  | "onEventLimitChange"
  | "onReplayEvents"
>): JSX.Element {
  const columns: TableColumnsType<EventEnvelopeView> = [
    { title: "Cursor", dataIndex: "cursor", key: "cursor" },
    { title: "Event ID", dataIndex: "event_id", key: "event_id" },
    { title: "Event Type", dataIndex: "event_type", key: "event_type" },
    {
      title: "Correlation ID",
      dataIndex: "correlation_id",
      key: "correlation_id",
      render: (value: string | null | undefined) => nullableText(value),
    },
    { title: "Occurred At", dataIndex: "occurred_at", key: "occurred_at" },
  ];

  const outboxColumns: TableColumnsType<OutboxEntryView> = [
    { title: "Outbox ID", dataIndex: "outbox_id", key: "outbox_id" },
    { title: "Action", dataIndex: "action", key: "action" },
    { title: "State", dataIndex: "state", key: "state" },
    { title: "Attempts", dataIndex: "attempts", key: "attempts" },
    {
      title: "Lease Owner Present",
      dataIndex: "lease_owner_present",
      key: "lease_owner_present",
      render: (value: boolean) => (value ? "yes" : "no"),
    },
    {
      title: "Delivered At",
      dataIndex: "delivered_at",
      key: "delivered_at",
      render: (value: string | null) => nullableText(value),
    },
  ];

  const outbox = lastStatus?.outbox ?? [];
  const lastAppend = lastStatus?.last_append;

  return (
    <section aria-label="Event / Outbox (diagnostics)" style={{ marginTop: 32 }}>
      <Typography.Title level={5}>Event / Outbox (diagnostics)</Typography.Title>
      <dl className="maestro-kv">
        <BuildField label="Event Cursor" value={text(lastStatus?.event_cursor)} />
        <BuildField label="Last Append Event ID" value={nullableText(lastAppend?.event_id)} />
        <BuildField label="Last Append Outcome" value={nullableText(lastAppend?.outcome)} />
        <BuildField label="Last Append Cursor" value={text(lastAppend?.cursor)} />
        <BuildField label="Outbox Rows" value={String(outbox.length)} />
        <BuildField label="Next Cursor" value={text(eventPage?.next_cursor)} />
        <BuildField label="Last Replay Result" value={eventOutcome.length === 0 ? "—" : eventOutcome} />
      </dl>

      <div className="maestro-actions">
        <Input
          aria-label="After cursor"
          value={eventAfterCursor}
          onChange={(event) => onEventAfterCursorChange(event.target.value)}
          style={{ width: 160 }}
        />
        <Input
          aria-label="Replay limit"
          value={eventLimit}
          onChange={(event) => onEventLimitChange(event.target.value)}
          style={{ width: 120 }}
        />
        <Button type="primary" onClick={onReplayEvents} disabled={eventBusy}>
          Replay events
        </Button>
      </div>

      {eventError === null ? null : (
        <p className="maestro-health" role="status" aria-live="polite">
          <span aria-hidden="true">▲</span> Last event error: <strong>{eventError.code}</strong> —{" "}
          {redactDiagnosticText(eventError.message)} (retryable: {String(eventError.retryable)})
          correlation_id: {eventError.correlation_id}
        </p>
      )}

      <Table<EventEnvelopeView>
        rowKey="event_id"
        size="small"
        pagination={false}
        dataSource={[...(eventPage?.events ?? [])]}
        columns={columns}
        locale={{ emptyText: "No events replayed yet" }}
      />

      <Table<OutboxEntryView>
        rowKey="outbox_id"
        size="small"
        pagination={false}
        dataSource={[...outbox]}
        columns={outboxColumns}
        locale={{ emptyText: "Outbox projection is empty" }}
      />

      <pre className="maestro-raw" aria-label="Last event.replay response">
        {redactDiagnosticText(eventResult)}
      </pre>
    </section>
  );
}

/**
 * Discovery diagnostics (TASK-I1.1-013, complete client-validation block).
 *
 * One explicit `cli.scan` per click (scan mode, optional extra roots, fresh
 * idempotency key), the four counters of `$defs/CliScanResult`, the three
 * discovery tables (provider outcomes, agent clients, CLI installations), the
 * two read-only refresh actions and the raw response — every rendered string
 * comes from a real IPC response, redacted before display. The form fields
 * are local state; the results live in `App.tsx` so a route change cannot
 * wipe what the operator is reading.
 */
function DiscoverySection({
  scanOutcome,
  scanResult,
  scanError,
  scanBusy,
  scanView,
  cliList,
  cliListError,
  cliListBusy,
  agentClients,
  agentClientsError,
  agentClientsBusy,
  onScanCli,
  onRefreshCliList,
  onRefreshAgentClients,
}: Pick<
  DiagnosticsPageProps,
  | "scanOutcome"
  | "scanResult"
  | "scanError"
  | "scanBusy"
  | "scanView"
  | "cliList"
  | "cliListError"
  | "cliListBusy"
  | "agentClients"
  | "agentClientsError"
  | "agentClientsBusy"
  | "onScanCli"
  | "onRefreshCliList"
  | "onRefreshAgentClients"
>): JSX.Element {
  const [scanMode, setScanMode] = useState<ScanMode>("incremental");
  const [extraRoot, setExtraRoot] = useState("");
  const [includeMissing, setIncludeMissing] = useState(false);

  const icon = scanBusy ? "◐" : scanOutcome === "Error" ? "▲" : scanOutcome === "Done" ? "●" : "○";

  /** Extra roots are one comma-separated input; empty entries are dropped. */
  const parseExtraRoots = (): string[] =>
    extraRoot
      .split(",")
      .map((path) => path.trim())
      .filter((path) => path.length > 0);

  const providerColumns: TableColumnsType<CliScanResultView["provider_failures"][number]> = [
    { title: "Provider", dataIndex: "provider_id", key: "provider_id" },
    { title: "Error Code", dataIndex: "error_code", key: "error_code" },
    {
      title: "Message",
      dataIndex: "message",
      key: "message",
      render: (value: string) => redactDiagnosticText(value),
    },
  ];

  const agentClientColumns: TableColumnsType<
    AgentClientListResultView["items"][number]
  > = [
    { title: "Display Name", dataIndex: "display_name", key: "display_name" },
    { title: "Client Kind", dataIndex: "client_kind", key: "client_kind" },
    { title: "Resource Kind", dataIndex: "resource_kind", key: "resource_kind" },
    { title: "Discovery State", dataIndex: "discovery_state", key: "discovery_state" },
    { title: "Adapter State", dataIndex: "adapter_state", key: "adapter_state" },
    {
      title: "Sources",
      dataIndex: "discovery_sources",
      key: "discovery_sources",
      render: (value: readonly string[]) => value.join(", "),
    },
    {
      title: "Install Path",
      dataIndex: "install_path",
      key: "install_path",
      render: (value: string | null) => nullableText(value),
    },
    {
      title: "Executable Path",
      dataIndex: "executable_path",
      key: "executable_path",
      render: (value: string | null) => nullableText(value),
    },
    {
      title: "Version",
      dataIndex: "version_raw",
      key: "version_raw",
      render: (value: string | null) => nullableText(value),
    },
  ];

  const cliColumns: TableColumnsType<CliListResultView["items"][number]> = [
    { title: "CLI Kind", dataIndex: "cli_kind", key: "cli_kind" },
    { title: "Executable", dataIndex: "executable_path", key: "executable_path" },
    { title: "Health", dataIndex: "health_state", key: "health_state" },
    { title: "Auth", dataIndex: "auth_state", key: "auth_state" },
    { title: "Adapter", dataIndex: "adapter_state", key: "adapter_state" },
    {
      title: "Enabled",
      dataIndex: "enabled",
      key: "enabled",
      render: (value: boolean) => (value ? "yes" : "no"),
    },
  ];

  return (
    <section aria-label="Discovery (diagnostics)" style={{ marginTop: 32 }}>
      <Typography.Title level={5}>Discovery (diagnostics)</Typography.Title>
      <p className="maestro-health" role="status" aria-live="polite">
        <span aria-hidden="true">{icon}</span> <strong>cli.scan</strong>{" "}
        <span>{scanOutcome.length === 0 ? "—" : scanOutcome}</span>
      </p>
      {scanError === null ? null : (
        <p className="maestro-health" role="status" aria-live="polite">
          <span aria-hidden="true">▲</span> Last discovery error: <strong>{scanError.code}</strong>{" "}
          — {redactDiagnosticText(scanError.message)} (retryable: {String(scanError.retryable)})
          correlation_id: {scanError.correlation_id}
        </p>
      )}
      {cliListError === null ? null : (
        <p className="maestro-health" role="status" aria-live="polite">
          <span aria-hidden="true">▲</span> Last CLI list error: <strong>{cliListError.code}</strong>{" "}
          — {redactDiagnosticText(cliListError.message)} (retryable:{" "}
          {String(cliListError.retryable)}) correlation_id: {cliListError.correlation_id}
        </p>
      )}
      {agentClientsError === null ? null : (
        <p className="maestro-health" role="status" aria-live="polite">
          <span aria-hidden="true">▲</span> Last agent client error:{" "}
          <strong>{agentClientsError.code}</strong> —{" "}
          {redactDiagnosticText(agentClientsError.message)} (retryable:{" "}
          {String(agentClientsError.retryable)}) correlation_id: {agentClientsError.correlation_id}
        </p>
      )}

      <dl className="maestro-kv" aria-label="Discovery counters">
        <BuildField label="CLI Discovered Count" value={text(scanView?.cli_discovered_count)} />
        <BuildField
          label="Agent Clients Discovered Count"
          value={text(scanView?.agent_client_discovered_count)}
        />
        <BuildField
          label="Unclassified Candidates"
          value={text(scanView?.unclassified_candidate_count)}
        />
        <BuildField
          label="Failed Providers Count"
          value={text(scanView?.provider_failures.length)}
        />
        <BuildField label="Agent Clients Listed" value={text(agentClients?.total)} />
        <BuildField label="CLI Installations Listed" value={text(cliList?.items.length)} />
      </dl>

      <div className="maestro-actions" role="radiogroup" aria-label="Scan mode">
        {SCAN_MODES.map((mode) => (
          <Radio
            key={mode}
            checked={scanMode === mode}
            onChange={() => setScanMode(mode)}
            aria-label={`Scan mode ${mode}`}
          >
            {mode}
          </Radio>
        ))}
      </div>
      <div className="maestro-actions">
        <Input
          aria-label="Extra scan root (comma-separated, optional)"
          placeholder="Extra scan root (comma-separated, optional)"
          value={extraRoot}
          onChange={(event) => setExtraRoot(event.target.value)}
          style={{ width: 320 }}
        />
        <Checkbox checked={includeMissing} onChange={(event) => setIncludeMissing(event.target.checked)}>
          Include missing clients
        </Checkbox>
        <Button type="primary" onClick={() => onScanCli(scanMode, parseExtraRoots())} disabled={scanBusy}>
          Scan clients
        </Button>
        <Button onClick={() => onRefreshAgentClients(includeMissing)} disabled={agentClientsBusy}>
          Refresh clients
        </Button>
        <Button onClick={onRefreshCliList} disabled={cliListBusy}>
          Refresh CLI list
        </Button>
      </div>

      <Table<CliScanResultView["provider_failures"][number]>
        rowKey="provider_id"
        size="small"
        pagination={false}
        dataSource={[...(scanView?.provider_failures ?? [])]}
        columns={providerColumns}
        locale={{ emptyText: "No provider outcomes yet" }}
      />

      <Table<AgentClientListResultView["items"][number]>
        rowKey="app_installation_id"
        size="small"
        pagination={false}
        dataSource={agentClients === null ? [] : [...agentClients.items]}
        columns={agentClientColumns}
        locale={{ emptyText: "No agent clients listed yet" }}
      />

      <Table<CliListResultView["items"][number]>
        rowKey="installation_id"
        size="small"
        pagination={false}
        dataSource={cliList === null ? [] : [...cliList.items]}
        columns={cliColumns}
        locale={{ emptyText: "No CLI installations listed yet" }}
      />

      <pre className="maestro-raw" aria-label="Last cli.scan response">
        {redactDiagnosticText(scanResult)}
      </pre>
    </section>
  );
}

/**
 * Fixed-scratch failure injection (AC-02). The target is always the daemon's
 * `diagnostics/failure-injection.db`; the main database can never be selected.
 */
function FailureInjectionSection({
  dbStatus,
  dbBusy,
  injectionArmed,
  onArmInjection,
  onRunInjectedMigrate,
  onRefreshDb,
}: Pick<
  DiagnosticsPageProps,
  "dbStatus" | "dbBusy" | "injectionArmed" | "onArmInjection" | "onRunInjectedMigrate" | "onRefreshDb"
>): JSX.Element {
  return (
    <section aria-label="Failure Injection (diagnostics only)" style={{ marginTop: 32 }}>
      <Typography.Title level={5}>Failure Injection (diagnostics only)</Typography.Title>
      <dl className="maestro-kv">
        <BuildField label="Target Database" value={text(dbStatus?.injection.target_database)} />
        <BuildField label="Injection DB State" value={text(dbStatus?.injection.db_state)} />
        <BuildField
          label="Last Injection Code"
          value={nullableText(dbStatus?.injection.last_error_code)}
        />
        <BuildField
          label="Unstartable Marker"
          value={nullableText(dbStatus?.injection.unstartable_marker)}
        />
        <BuildField label="Injection Migration" value={text(dbStatus?.injection.migration_file)} />
        <BuildField label="Failure Kind" value={text(dbStatus?.injection.failure_kind)} />
        <BuildField label="Injection Armed" value={injectionArmed ? "Injection Armed" : "Not armed"} />
      </dl>
      <div className="maestro-actions">
        <Button onClick={onArmInjection} disabled={dbBusy || injectionArmed}>
          Inject Failing Migration
        </Button>
        <Button onClick={onRunInjectedMigrate} disabled={dbBusy || !injectionArmed}>
          Run Injected Migrate
        </Button>
        <Button onClick={onRefreshDb} disabled={dbBusy}>
          Refresh Injection Status
        </Button>
      </div>
      <p>
        The scratch database is recreated for each injected run; the main database
        file is never the injection target.
      </p>
    </section>
  );
}

export function DiagnosticsPage({
  snapshot,
  lastStatus,
  versionInfo,
  rawResponse,
  shutdownResult,
  dbStatus,
  dbStatusJson,
  dbError,
  dbResult,
  dbLast,
  dbOutcome,
  dbBusy,
  dbReplay,
  lastDbKey,
  injectionArmed,
  eventAfterCursor,
  eventLimit,
  eventPage,
  eventError,
  eventResult,
  eventOutcome,
  eventBusy,
  onEventAfterCursorChange,
  onEventLimitChange,
  onReplayEvents,
  scanOutcome,
  scanResult,
  scanError,
  scanBusy,
  scanView,
  cliList,
  cliListError,
  cliListBusy,
  agentClients,
  agentClientsError,
  agentClientsBusy,
  onScanCli,
  onRefreshCliList,
  onRefreshAgentClients,
  onDbReplayChange,
  onRefreshDb,
  onMigrate,
  onBackup,
  onRestoreBackup,
  onArmInjection,
  onRunInjectedMigrate,
  onShowLoading,
  onShowEmpty,
  onShowError,
  onShowOffline,
  onRetry,
  onInvokeVersion,
  onInvokeStatus,
  onOpenDesignSystem,
  onRefreshHealth,
  onRestartDaemon,
  onShutdownDaemon,
}: DiagnosticsPageProps): JSX.Element {
  const build = buildIdentity(lastStatus);

  return (
    <section>
      <Typography.Title level={4}>Dev / Diagnostics</Typography.Title>

      <section aria-label="State Matrix">
        <Typography.Title level={5}>State Matrix</Typography.Title>
        <div className="maestro-actions">
          <Button onClick={onShowLoading}>Show Loading</Button>
          <Button onClick={onShowEmpty}>Show Empty</Button>
          <Button onClick={onShowError}>Show Error</Button>
          <Button onClick={onShowOffline}>Show Offline</Button>
          <Button type="primary" onClick={onOpenDesignSystem}>
            Open Design System
          </Button>
        </div>
        <StatusPanel snapshot={snapshot} onRetry={onRetry} />
      </section>

      <section aria-label="Daemon Health" style={{ marginTop: 32 }}>
        <Typography.Title level={5}>Daemon Health</Typography.Title>
        <HealthState status={lastStatus} />
        <dl className="maestro-kv">
          <BuildField label="Instance ID" value={text(lastStatus?.instance_id)} />
          <BuildField label="PID" value={text(lastStatus?.pid)} />
          <BuildField label="Parent PID" value={text(lastStatus?.parent_pid)} />
          <BuildField label="State" value={text(lastStatus?.daemon_state)} />
          <BuildField label="DB State" value={text(lastStatus?.db_state)} />
          <BuildField label="Reason" value={text(lastStatus?.reason)} />
          <BuildField label="Heartbeat Seq" value={text(lastStatus?.heartbeat_seq)} />
          <BuildField label="Heartbeat At" value={text(lastStatus?.heartbeat_at)} />
          <BuildField label="Started At" value={text(lastStatus?.started_at)} />
          <BuildField label="Uptime (ms)" value={text(lastStatus?.uptime_ms)} />
          <BuildField label="Correlation ID" value={text(lastStatus?.correlation_id)} />
          {/* TASK-I1.1-010 additive diagnostics: same cid, distinct causation
              token and frozen log schema, all from the real IPC response. */}
          <BuildField label="Causation ID" value={text(lastStatus?.causation_id)} />
          <BuildField label="Log Schema" value={text(lastStatus?.log_schema)} />
          <BuildField
            label="Cross-process Trace"
            value={
              lastStatus?.causation_id === undefined
                ? "—"
                : `correlation_id=${lastStatus.correlation_id} causation_id=${lastStatus.causation_id}`
            }
          />
          <BuildField label="Shutdown Result" value={text(shutdownResult?.state)} />
          <BuildField
            label="Shutdown Message"
            value={redactDiagnosticText(text(shutdownResult?.message))}
          />
          <BuildField
            label="Shutdown Correlation ID"
            value={text(shutdownResult?.correlation_id)}
          />
        </dl>
        <div className="maestro-actions">
          <Button onClick={onRefreshHealth}>Refresh Health</Button>
          <Button onClick={onRestartDaemon}>Start / Reconnect Daemon</Button>
          <Button danger onClick={onShutdownDaemon}>
            Shutdown Daemon
          </Button>
        </div>
      </section>

      <DatabaseSection
        dbStatus={dbStatus}
        dbStatusJson={dbStatusJson}
        dbError={dbError}
        dbResult={dbResult}
        dbLast={dbLast}
        dbOutcome={dbOutcome}
        dbBusy={dbBusy}
        dbReplay={dbReplay}
        lastDbKey={lastDbKey}
        onDbReplayChange={onDbReplayChange}
        onRefreshDb={onRefreshDb}
        onMigrate={onMigrate}
        onBackup={onBackup}
        onRestoreBackup={onRestoreBackup}
      />

      <EventSection
        lastStatus={lastStatus}
        eventAfterCursor={eventAfterCursor}
        eventLimit={eventLimit}
        eventPage={eventPage}
        eventError={eventError}
        eventResult={eventResult}
        eventOutcome={eventOutcome}
        eventBusy={eventBusy}
        onEventAfterCursorChange={onEventAfterCursorChange}
        onEventLimitChange={onEventLimitChange}
        onReplayEvents={onReplayEvents}
      />

      <DiscoverySection
        scanOutcome={scanOutcome}
        scanResult={scanResult}
        scanError={scanError}
        scanBusy={scanBusy}
        scanView={scanView}
        cliList={cliList}
        cliListError={cliListError}
        cliListBusy={cliListBusy}
        agentClients={agentClients}
        agentClientsError={agentClientsError}
        agentClientsBusy={agentClientsBusy}
        onScanCli={onScanCli}
        onRefreshCliList={onRefreshCliList}
        onRefreshAgentClients={onRefreshAgentClients}
      />

      <FailureInjectionSection
        dbStatus={dbStatus}
        dbBusy={dbBusy}
        injectionArmed={injectionArmed}
        onArmInjection={onArmInjection}
        onRunInjectedMigrate={onRunInjectedMigrate}
        onRefreshDb={onRefreshDb}
      />

      <section aria-label="Build & Runtime" style={{ marginTop: 32 }}>
        <Typography.Title level={5}>Build &amp; Runtime</Typography.Title>
        {build === null ? (
          <p role="status">Loading…</p>
        ) : (
          <dl className="maestro-kv">
            <BuildField label="App" value={build.app} />
            <BuildField label="Version" value={build.version} />
            <BuildField label="Build Channel" value={build.build_channel} />
            <BuildField label="Commit" value={build.commit} />
            <BuildField label="Build ID" value={build.build_id} />
            <BuildField label="Contract Version" value={build.contract_version} />
            <BuildField label="Data Source" value={build.data_source} />
            <BuildField label="Mock Mode" value={build.mock_mode} />
            <BuildField label="Product Version" value={versionInfo?.product_version ?? "pending"} />
            <BuildField label="Version Contract" value={versionInfo?.contract_version ?? "pending"} />
          </dl>
        )}
        <div className="maestro-actions">
          <Button onClick={onInvokeVersion}>Invoke system.getVersion</Button>
          <Button onClick={onInvokeStatus}>Invoke system.getStatus</Button>
        </div>
        <pre className="maestro-raw" aria-label="Last IPC response">
          {redactDiagnosticText(rawResponse)}
        </pre>
      </section>
    </section>
  );
}
