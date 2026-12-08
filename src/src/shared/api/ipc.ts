/**
 * Typed IPC facade for the three commands declared in contracts/commands.yaml.
 *
 * No other command name can be sent through this facade. Build identity and
 * runtime status are supplied by the Rust process, never by this module.
 */

export const ALLOWED_COMMANDS = [
  "system.getStatus",
  "system.getVersion",
  "system.shutdown",
] as const;

/**
 * The two `mode` values of `contracts/ipc.schema.json#/$defs/ShutdownRequest`.
 * `graceful` stops a live daemon and leaves its STOPPED publication in place;
 * `force_after_confirmation` additionally clears that publication once nothing
 * runs any more, which is what makes a later start possible without inventing
 * a fourth command.
 */
export const SHUTDOWN_MODES = ["graceful", "force_after_confirmation"] as const;

export type ShutdownMode = (typeof SHUTDOWN_MODES)[number];

/** Out-of-contract argument used only by the diagnostics boundary probe. */
export const CONTRACT_PROBE_ARGUMENT = "diagnostic_probe";

export type AllowedCommand = (typeof ALLOWED_COMMANDS)[number];

export interface BuildIdentityView {
  readonly app: string;
  readonly version: string;
  readonly build_channel: string;
  readonly commit: string;
  readonly build_id: string;
  readonly contract_version: string;
  readonly data_source: string;
  readonly mock_mode: string;
}

export interface VersionInfoView {
  readonly product_version: string;
  readonly contract_version: string;
  readonly db_schema_version?: string;
}

/**
 * `SystemStatus` from the contract plus the daemon health fields the contract
 * already allows (`additionalProperties: true`). Every extra field is optional
 * because a daemon that never answered cannot report them.
 */
export interface SystemStatusView {
  readonly daemon_state: string;
  readonly db_state: string;
  readonly active_runs: number;
  readonly correlation_id: string;
  readonly scan_state?: string;
  readonly reason?: string;
  readonly instance_id?: string;
  readonly pid?: number;
  readonly parent_pid?: number;
  readonly heartbeat_seq?: number;
  readonly heartbeat_at?: string;
  readonly started_at?: string;
  readonly uptime_ms?: number;
  readonly build?: BuildIdentityView;
}

/** `$defs/OperationResult`: `state` is required, the rest are contract-allowed extras. */
export interface OperationResultView {
  readonly state: string;
  readonly message?: string;
  /** The id the Desktop wrote to stdout and sent to the Daemon as JSON-RPC `id`. */
  readonly correlation_id?: string;
}

export interface AppError {
  readonly code: string;
  readonly message: string;
  readonly retryable: boolean;
  readonly correlation_id: string;
}

export type InvokeFn = (command: string, args: Record<string, unknown>) => Promise<unknown>;

export class IpcContractError extends Error {
  constructor(message: string) {
    super(message);
    this.name = "IpcContractError";
  }
}

function isRecord(value: unknown): value is Record<string, unknown> {
  return typeof value === "object" && value !== null;
}

function readString(value: Record<string, unknown>, key: string): string {
  const field = value[key];
  if (typeof field !== "string") throw new IpcContractError(`${key} must be a string`);
  return field;
}

function asBuildIdentity(value: unknown): BuildIdentityView {
  if (!isRecord(value)) throw new IpcContractError("build must be an object");
  return {
    app: readString(value, "app"),
    version: readString(value, "version"),
    build_channel: readString(value, "build_channel"),
    commit: readString(value, "commit"),
    build_id: readString(value, "build_id"),
    contract_version: readString(value, "contract_version"),
    data_source: readString(value, "data_source"),
    mock_mode: readString(value, "mock_mode"),
  };
}

function readOptionalString(value: Record<string, unknown>, key: string): string | undefined {
  const field = value[key];
  if (field === undefined) return undefined;
  if (typeof field !== "string") throw new IpcContractError(`${key} must be a string`);
  return field;
}

function readOptionalCount(value: Record<string, unknown>, key: string): number | undefined {
  const field = value[key];
  if (field === undefined) return undefined;
  if (typeof field !== "number" || !Number.isInteger(field) || field < 0) {
    throw new IpcContractError(`${key} must be a non-negative integer`);
  }
  return field;
}

export function asSystemStatus(value: unknown): SystemStatusView {
  if (!isRecord(value)) throw new IpcContractError("SystemStatus must be an object");
  const daemonState = readString(value, "daemon_state");
  const dbState = readString(value, "db_state");
  const activeRuns = value["active_runs"];
  if (typeof activeRuns !== "number" || !Number.isInteger(activeRuns) || activeRuns < 0) {
    throw new IpcContractError("active_runs must be a non-negative integer");
  }
  const correlationId = readString(value, "correlation_id");
  if (correlationId.length < 8 || correlationId.length > 128) {
    throw new IpcContractError("correlation_id violates contracts/ipc.schema.json#Id");
  }
  const view: {
    -readonly [K in keyof SystemStatusView]: SystemStatusView[K];
  } = { daemon_state: daemonState, db_state: dbState, active_runs: activeRuns, correlation_id: correlationId };

  const scanState = readOptionalString(value, "scan_state");
  if (scanState !== undefined) view.scan_state = scanState;
  const reason = readOptionalString(value, "reason");
  if (reason !== undefined) view.reason = reason;
  const instanceId = readOptionalString(value, "instance_id");
  if (instanceId !== undefined) view.instance_id = instanceId;
  const pid = readOptionalCount(value, "pid");
  if (pid !== undefined) view.pid = pid;
  const parentPid = readOptionalCount(value, "parent_pid");
  if (parentPid !== undefined) view.parent_pid = parentPid;
  const heartbeatSeq = readOptionalCount(value, "heartbeat_seq");
  if (heartbeatSeq !== undefined) view.heartbeat_seq = heartbeatSeq;
  const heartbeatAt = readOptionalString(value, "heartbeat_at");
  if (heartbeatAt !== undefined) view.heartbeat_at = heartbeatAt;
  const startedAt = readOptionalString(value, "started_at");
  if (startedAt !== undefined) view.started_at = startedAt;
  const uptimeMs = readOptionalCount(value, "uptime_ms");
  if (uptimeMs !== undefined) view.uptime_ms = uptimeMs;

  const build = value["build"];
  if (build !== undefined) view.build = asBuildIdentity(build);
  return view;
}

export function asOperationResult(value: unknown): OperationResultView {
  if (!isRecord(value)) throw new IpcContractError("OperationResult must be an object");
  const state = readString(value, "state");
  if (state.trim().length === 0) throw new IpcContractError("OperationResult.state must be non-empty");
  const message = readOptionalString(value, "message");
  const correlationId = readOptionalString(value, "correlation_id");
  if (correlationId !== undefined && (correlationId.length < 8 || correlationId.length > 128)) {
    throw new IpcContractError("correlation_id violates contracts/ipc.schema.json#Id");
  }
  const view: {
    -readonly [K in keyof OperationResultView]: OperationResultView[K];
  } = { state };
  if (message !== undefined) view.message = message;
  if (correlationId !== undefined) view.correlation_id = correlationId;
  return view;
}

export function asVersionInfo(value: unknown): VersionInfoView {
  if (!isRecord(value)) throw new IpcContractError("VersionInfo must be an object");
  const productVersion = readString(value, "product_version");
  const contractVersion = readString(value, "contract_version");
  if (productVersion.trim().length === 0 || contractVersion.trim().length === 0) {
    throw new IpcContractError("product_version/contract_version must be non-empty");
  }
  const dbSchema = value["db_schema_version"];
  if (dbSchema === undefined) return { product_version: productVersion, contract_version: contractVersion };
  if (typeof dbSchema !== "string") throw new IpcContractError("db_schema_version must be a string");
  return {
    product_version: productVersion,
    contract_version: contractVersion,
    db_schema_version: dbSchema,
  };
}

/**
 * Fresh correlation id for the current UI operation. WebView2 and Node 22 both
 * expose `crypto.randomUUID`; there is deliberately no fallback constant.
 */
export function newCorrelationId(): string {
  const source = globalThis.crypto;
  if (source === undefined || typeof source.randomUUID !== "function") {
    throw new IpcContractError("secure random source is unavailable for correlation_id");
  }
  return `cid-${source.randomUUID()}`;
}

export function toAppError(reason: unknown, correlationId: string): AppError {
  let code = "IPC_ERROR";
  let message = "IPC call failed";
  let retryable = true;
  // The Rust side is the only writer of the desensitised log, so when it hands
  // back a correlation id that is the id the UI must show. The locally generated
  // one is only a fallback for transport failures that carry no payload.
  let effectiveCorrelationId = correlationId;
  if (isRecord(reason)) {
    if (typeof reason["code"] === "string") code = reason["code"];
    if (typeof reason["message"] === "string") message = reason["message"];
    if (typeof reason["retryable"] === "boolean") retryable = reason["retryable"];
    const reported = reason["correlation_id"];
    if (typeof reported === "string" && reported.trim().length > 0) effectiveCorrelationId = reported;
  } else if (typeof reason === "string" && reason.trim().length > 0) {
    message = reason;
  }
  return { code, message, retryable, correlation_id: effectiveCorrelationId };
}

export interface IpcClient {
  readonly getStatus: () => Promise<SystemStatusView>;
  readonly getVersion: () => Promise<VersionInfoView>;
  readonly checkContractBoundary: () => Promise<AppError>;
  readonly shutdown: (mode: ShutdownMode, idempotencyKey: string) => Promise<OperationResultView>;
}

export function createIpcClient(invoke: InvokeFn): IpcClient {
  async function call(command: AllowedCommand, args: Record<string, unknown>): Promise<unknown> {
    if (!ALLOWED_COMMANDS.includes(command)) {
      throw new IpcContractError(`command is not declared in contracts/commands.yaml: ${command}`);
    }
    return await invoke(command, args);
  }

  return {
    getStatus: async () => asSystemStatus(await call("system.getStatus", {})),
    getVersion: async () => asVersionInfo(await call("system.getVersion", {})),
    shutdown: async (mode, idempotencyKey) => {
      if (!(SHUTDOWN_MODES as readonly string[]).includes(mode)) {
        throw new IpcContractError(`mode is not declared in ShutdownRequest: ${mode}`);
      }
      if (idempotencyKey.trim().length === 0) {
        throw new IpcContractError("idempotency_key must not be empty");
      }
      // Snake_case wire keys, matching the Rust command's rename_all="snake_case".
      return asOperationResult(
        await call("system.shutdown", { mode, idempotency_key: idempotencyKey }),
      );
    },
    checkContractBoundary: async () => {
      const correlationId = newCorrelationId();
      try {
        // The Rust system.getStatus error path rejects this out-of-contract
        // argument and logs the exact same correlation id to stdout.
        await call("system.getStatus", { [CONTRACT_PROBE_ARGUMENT]: correlationId });
      } catch (reason: unknown) {
        // Never re-stamp the id here: whatever Rust reported is the value the
        // desensitised stdout log carries, and that is what the UI must show.
        return toAppError(reason, correlationId);
      }
      throw Object.assign(
        new IpcContractError(`contract boundary probe unexpectedly succeeded: ${correlationId}`),
        { correlation_id: correlationId },
      );
    },
  };
}
