import { useState } from "react";
import type { JSX } from "react";
import { Alert, Button, Card, Empty, Input, Select, Skeleton, Space, Table, Typography } from "@maestro/ui";

import {
  newIdempotencyKey,
  redactDiagnosticText,
  toAppError,
  type AgentClientInstallationView,
  type AppError,
  type CliInstallationView,
  type IpcClient,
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
  readonly client?: IpcClient;
}

/** Kinds accepted by `cli.register` (same catalog as daemon discovery). */
export const CLI_KIND_OPTIONS = [
  "codebuddy",
  "claude",
  "codex",
  "gemini",
  "qwen",
  "qwen-code",
  "opencode",
  "doubao",
  "doubao-cli",
  "dsh",
] as const;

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

export function StartupCliPage({ snapshot, onRescan, client }: StartupCliPageProps): JSX.Element {
  const [cliKind, setCliKind] = useState<string>("codebuddy");
  const [displayName, setDisplayName] = useState("");
  const [executablePath, setExecutablePath] = useState("");
  const [registerBusy, setRegisterBusy] = useState(false);
  const [registerOutcome, setRegisterOutcome] = useState<string | null>(null);
  const [registerError, setRegisterError] = useState<AppError | null>(null);

  const handleRegisterCli = async () => {
    if (client === undefined) return;
    if (displayName.trim().length === 0 || executablePath.trim().length === 0) {
      setRegisterOutcome(null);
      setRegisterError({
        code: "IPC_INVALID_ARGUMENT",
        message: "请填写 CLI 显示名称与可执行文件路径",
        retryable: false,
        correlation_id: "cid-cli-manual-form",
      });
      return;
    }
    setRegisterBusy(true);
    setRegisterOutcome(null);
    setRegisterError(null);
    try {
      const result = await client.registerCli({
        cliKind,
        displayName: displayName.trim(),
        executablePath: executablePath.trim(),
        idempotencyKey: newIdempotencyKey(),
      });
      setRegisterOutcome(
        `state=CLI_REGISTERED installation_id=${result.installation_id} cli_kind=${result.cli_kind} source=${result.source} enabled=${String(result.enabled)}`,
      );
      setDisplayName("");
      setExecutablePath("");
      onRescan("incremental");
    } catch (reason: unknown) {
      setRegisterError(toAppError(reason, "cid-cli-manual-error"));
    } finally {
      setRegisterBusy(false);
    }
  };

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
    <section aria-label="启动与资源" className="maestro-page mv-scantop">
      <div className="mv-head">
        <div>
          <Typography.Title level={4}>启动与资源</Typography.Title>
          <div className="mv-sub">
            应用启动首先扫描本机可用 Agent CLI。扫描结果进入本机执行资源池，不创建员工、团队或员工会话。
          </div>
        </div>
        <div className="mv-actions">
          <Button type="primary" onClick={() => onRescan("incremental")} disabled={busy}>
            重新扫描
          </Button>
          <Button onClick={() => onRescan("full")} disabled={busy}>
            完整扫描
          </Button>
        </div>
      </div>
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
        <Alert type="warning" showIcon title={snapshot.label} description={redactDiagnosticText(snapshot.reason)} />
      ) : null}
      {snapshot.state === "disabled" ? (
        <Alert
          type="warning"
          showIcon
          title={snapshot.label}
          description="Installations were discovered but none reports a supported, enabled adapter."
        />
      ) : null}

      <div className="mv-notice">
        <b>
          启动检查 · 发现 {counters?.discovered ?? "—"} 个安装，
          {counters?.available ?? "—"} 个当前可用
        </b>
        <div className="mv-sub">
          检测 PATH、安装路径、版本、协议接入能力、会话恢复能力和健康状态。
        </div>
      </div>

      <div className="mv-grid four" aria-label="Discovery counters">
        <div className="mv-card stat"><div className="mv-muted mv-tiny">发现数</div><b>{counters?.discovered ?? "—"}</b></div>
        <div className="mv-card stat"><div className="mv-muted mv-tiny">可用数</div><b>{counters?.available ?? "—"}</b></div>
        <div className="mv-card stat"><div className="mv-muted mv-tiny">异常数</div><b>{counters?.abnormal ?? "—"}</b></div>
        <div className="mv-card stat"><div className="mv-muted mv-tiny">未分类候选</div><b>{data?.scan.unclassified_candidate_count ?? "—"}</b></div>
      </div>

      {data === null ? null : (
        <div className="mv-grid two" style={{ marginTop: 15 }}>
          <section className="mv-card pad">
            <div className="mv-between">
              <h3 className="mv-title" style={{ margin: 0 }}>扫描发现的 CLI</h3>
              <span className="mv-badge green">本机资源池</span>
            </div>
            {snapshot.state === "empty" ? <Empty description="No agents discovered" /> : null}
            <div className="mv-scanlist" style={{ marginTop: 12 }}>
              {rows.map((row) => (
                <div className="mv-cli-card" key={row.key}>
                  <div className="mv-between"><b>{row.name}</b><span className="mv-badge green">可用</span></div>
                  <div className="mv-tiny mv-muted">{row.version} · 来源 {row.source}</div>
                  <div className="mv-mono" style={{ marginTop: 6 }}>{redactDiagnosticText(row.path)}</div>
                  <div className="mv-pilllist" style={{ marginTop: 8 }}>
                    {row.capabilities === "—" ? null : row.capabilities.split(",").filter((v) => v.trim().length > 0).map((cap) => (
                      <span className="mv-tag" key={cap}>{cap.trim()}</span>
                    ))}
                  </div>
                  <div className="mv-tiny mv-muted" style={{ marginTop: 8 }}>健康：{row.health} · 能力：{row.capabilities}</div>
                </div>
              ))}
            </div>
            <p className="mv-tiny mv-muted" style={{ marginTop: 12 }}>
              CLI 只在工作流节点实际分配任务时选择。员工和团队都不绑定 CLI。
            </p>
            {data.scan.provider_failures.length === 0 ? null : (
              <Table
                rowKey="provider_id"
                size="small"
                pagination={false}
                dataSource={[...data.scan.provider_failures]}
                columns={[
                  { title: "Provider", dataIndex: "provider_id", key: "provider_id" },
                  { title: "Error Code", dataIndex: "error_code", key: "error_code" },
                  { title: "Message", dataIndex: "message", key: "message", render: (value: string) => redactDiagnosticText(value) },
                ]}
                locale={{ emptyText: "No provider outcomes" }}
              />
            )}
          </section>
          <section className="mv-card pad">
            <h3 className="mv-title">启动后准备顺序</h3>
            <div className="mv-progresslist">
              <div className="mv-pstep"><i className="mv-dot done" /><div><b>1. Daemon 连接检查</b><div className="mv-tiny mv-muted">确认本机控制平面可用</div></div></div>
              <div className="mv-pstep"><i className="mv-dot done" /><div><b>2. Agent CLI 扫描</b><div className="mv-tiny mv-muted">发现路径、版本和能力</div></div></div>
              <div className="mv-pstep"><i className="mv-dot done" /><div><b>3. 读取团队和工作流资产</b><div className="mv-tiny mv-muted">检查可复用定义，不预启动任何员工</div></div></div>
              <div className="mv-pstep"><i className="mv-dot" /><div><b>4. 任务触发时按需分配</b><div className="mv-tiny mv-muted">节点 Ready 后，团队成员成为实际执行者并选择 CLI</div></div></div>
            </div>
            <div className="mv-notice good" style={{ marginTop: 14 }}>
              <b>核心：需求选择团队 + 工作流</b>
              <div className="mv-sub">工作流定义执行步骤，团队提供成员；启动后按节点把团队成员分配为执行者。</div>
            </div>
          </section>
        </div>
      )}

      {client === undefined ? null : (
        <Card className="mv-card" title="手工注册本机 CLI" style={{ marginTop: 15 }}>
          <Space direction="vertical" style={{ width: "100%" }} size="middle">
            <Typography.Text type="secondary">
              扫描未覆盖的本地 CLI 可直接登记可执行文件路径；手工登记的记录在后续扫描中不会被删除。
            </Typography.Text>
            <Select<string>
              aria-label="CLI 类型"
              value={cliKind}
              onChange={setCliKind}
              style={{ width: "100%", maxWidth: 520 }}
              options={CLI_KIND_OPTIONS.map((kind) => ({ value: kind, label: kind }))}
            />
            <Input
              aria-label="CLI 显示名称"
              placeholder="显示名称，如 Local CodeBuddy"
              value={displayName}
              onChange={(event) => setDisplayName(event.target.value)}
              style={{ maxWidth: 520 }}
            />
            <Input
              aria-label="CLI 可执行文件路径"
              placeholder="本机可执行文件路径，如 C:\\Tools\\codebuddy.cmd"
              value={executablePath}
              onChange={(event) => setExecutablePath(event.target.value)}
              style={{ maxWidth: 520 }}
            />
            <Button type="primary" loading={registerBusy} disabled={registerBusy} onClick={() => void handleRegisterCli()}>
              手工注册
            </Button>
            {registerOutcome === null ? null : (
              <Alert type="success" showIcon message={registerOutcome} />
            )}
            {registerError === null ? null : (
              <Alert
                type="error"
                showIcon
                title={`${registerError.code}: ${redactDiagnosticText(registerError.message)}`}
                description={`correlation_id=${registerError.correlation_id}`}
              />
            )}
          </Space>
        </Card>
      )}
    </section>
  );
}
