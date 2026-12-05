/**
 * Projection of adr/platform-behavior-matrix.yaml for the UI.
 *
 * The page must show exactly what the file says — the client scenario compares
 * these rows against the ADR by eye, so the mapping is deterministic and unit
 * tested against the real file on disk.
 */

import { load as parseYaml } from "js-yaml";

export interface PlatformRow {
  label: string;
  value: string;
}

export interface PlatformView {
  rows: PlatformRow[];
  limitations: string[];
  verification: PlatformRow[];
  raw: string;
}

function record(value: unknown): Record<string, unknown> {
  return typeof value === "object" && value !== null && !Array.isArray(value)
    ? (value as Record<string, unknown>)
    : {};
}

function text(value: unknown, fallback = "NOT_TESTED"): string {
  if (typeof value === "string") return value;
  if (typeof value === "number") return String(value);
  if (typeof value === "boolean") return value ? "Yes" : "No";
  return fallback;
}

function group(root: Record<string, unknown>, key: string): Record<string, unknown> {
  return record(root[key]);
}

export function parsePlatformMatrix(source: string): PlatformView {
  const root = record(parseYaml(source));
  const env = group(root, "environment");
  const dist = group(root, "distribution");
  const verify = group(root, "verification_status");
  const lifecycle = group(root, "lifecycle");

  const environment: PlatformRow[] = [
    { label: "OS", value: `${text(env["os_name"])} ${text(env["os_version"])} (${text(env["os_build"])})` },
    { label: "Arch", value: text(env["arch"]) },
    { label: "CPU family", value: text(env["cpu_family"]) },
    { label: "Apple Silicon", value: text(env["apple_silicon"]) },
    { label: "Signing", value: text(dist["signing"]) },
    { label: "Notarized", value: text(dist["notarized"], "No") },
    { label: "Hardened runtime", value: text(dist["hardened_runtime"]) },
    { label: "Gatekeeper first launch", value: text(dist["gatekeeper_first_launch"]) },
    { label: "Multi-OS", value: text(verify["multi_os_matrix"]) },
    { label: "Auto-update", value: text(dist["auto_update"]) },
    { label: "Bundle id", value: text(dist["bundle_id"]) },
    { label: "Install target", value: text(dist["install_target"]) },
    { label: "Window close", value: text(lifecycle["window_close"]) },
    { label: "Daemon model", value: text(lifecycle["daemon_model"]) },
  ];

  const verification: PlatformRow[] = Object.entries(verify).map(([label, value]) => ({
    label,
    value: text(value),
  }));

  const limitations = Array.isArray(root["known_limitations"])
    ? (root["known_limitations"] as unknown[]).map((item) => text(item, ""))
    : [];

  return { rows: environment, limitations, verification, raw: text(root["generated_at_utc"], "") };
}
