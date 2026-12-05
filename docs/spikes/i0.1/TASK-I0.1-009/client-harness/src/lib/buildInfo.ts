/**
 * Build identity projection shared by the status bar, the About panel and the
 * Scenario Loader adapter. The values are produced by the Rust side
 * (`build_info` command) from `tauri::generate_context!` + build-time env vars,
 * so the UI never invents a version or a SHA.
 */

export interface BuildInfo {
  version: string;
  git_sha: string;
  git_sha_short: string;
  bundle_id: string;
  built_at_utc: string;
  app_path: string | null;
  /** absolute path of the running executable (stat'ed by AC-01) */
  executable_path: string | null;
  data_dir: string;
}

export const UNKNOWN_SHA = "unknown";

export function shortSha(sha: string | null | undefined): string {
  const value = (sha ?? "").trim();
  if (value.length === 0) return UNKNOWN_SHA;
  if (value.length < 7) return value;
  return value.slice(0, 7);
}

/** `Build: 0.1.0 (3df7cd2)` — exactly the text the client scenario checks. */
export function formatBuildBadge(info: Pick<BuildInfo, "version" | "git_sha">): string {
  return `Build: ${info.version} (${shortSha(info.git_sha)})`;
}

export function formatBuildDetail(info: BuildInfo): string {
  const lines = [
    `product: Maestro Spike Harness I0.1-001`,
    `version: ${info.version}`,
    `git_sha: ${info.git_sha}`,
    `bundle_id: ${info.bundle_id}`,
    `built_at_utc: ${info.built_at_utc}`,
    `app_path: ${info.app_path ?? "<not running from an .app bundle>"}`,
    `executable_path: ${info.executable_path ?? "<unresolved>"}`,
    `data_dir: ${info.data_dir}`,
  ];
  return lines.join("\n");
}
