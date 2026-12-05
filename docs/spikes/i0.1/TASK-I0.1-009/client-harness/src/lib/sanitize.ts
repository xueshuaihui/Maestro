/**
 * Log sanitisation and projection.
 *
 * Two guarantees the client scenarios rely on:
 *  1. every rendered line carries `correlation_id=` (a missing one is
 *     explicitly replaced with `correlation_id=unavailable`, never invented);
 *  2. secrets and absolute home paths are replaced with `<redacted>`.
 *
 * The Rust side performs the same redaction before sending lines over IPC
 * (`redact_log_line` in src-tauri/src/redact.rs, unit tested). This module is
 * the second, display-side pass so that a regression on either side alone
 * cannot leak a secret into the UI.
 */

const SECRET_KEY_VALUE =
  /\b(token|access[_-]?token|secret|client[_-]?secret|password|passwd|api[_-]?key|authorization|bearer)\b("?)(\s*[:=]\s*)("[^"]*"|'[^']*'|[^\s,;]+)/gi;

const BEARER_HEADER = /\bBearer\s+[A-Za-z0-9._~+/=-]{8,}/gi;

/**
 * Private home prefixes on both platforms are replaced as a whole prefix:
 * `/Users/<name>`, `/home/<name>`, `C://Users//<name>`, `C:/Users/<name>` and
 * the Windows `%USERPROFILE%` / `%APPDATA%` forms.
 */
const HOME_PREFIX =
  /(?:[A-Za-z]:[\\/](?:Users|home)[\\/][^\\/\s:"']+|(?:%USERPROFILE%|%APPDATA%|%LOCALAPPDATA%)[\\/][^\\/\s:"']*|(?:\/Users|\/home)\/[^/\s:"']+)/g;

const CORRELATION_ID = /\bcorrelation_id=([^\s]+)/;

export const REDACTED = "<redacted>";
export const CORRELATION_ID_MISSING = "correlation_id=unavailable";

export function sanitizeLogLine(line: string): string {
  return line
    .replace(BEARER_HEADER, `Bearer ${REDACTED}`)
    .replace(
      SECRET_KEY_VALUE,
      (_match, key: string, quote: string, sep: string) => `${key}${quote}${sep}${REDACTED}`,
    )
    .replace(HOME_PREFIX, REDACTED);
}

/** Sanitise, then guarantee the `correlation_id=` token the panel requires. */
export function formatLogLine(line: string): string {
  const clean = sanitizeLogLine(line);
  if (CORRELATION_ID.test(clean)) return clean;
  return `${clean.replace(/\s+$/, "")} ${CORRELATION_ID_MISSING}`;
}

export function formatLogLines(lines: readonly string[]): string[] {
  return lines.map(formatLogLine);
}

export function hasCorrelationId(line: string): boolean {
  return CORRELATION_ID.test(line);
}

/** Client-side guard used by tests and by the loader "Open logs" button. */
export function findRedactionViolation(lines: readonly string[]): string | null {
  for (const line of lines) {
    if (!hasCorrelationId(line)) return `missing correlation_id: ${line}`;
    if (line.includes("/Users/") || line.includes("/home/")) return `absolute home path: ${line}`;
    if (/[A-Za-z]:[\\/](?:Users|home)[\\/]/i.test(line) || /%USERPROFILE%|%APPDATA%|%LOCALAPPDATA%/i.test(line)) {
      return `absolute windows home path: ${line}`;
    }
    if (/(token|secret|password|api[_-]?key)\s*[:=]\s*(?!<redacted>)\S+/i.test(line)) {
      return `unredacted secret: ${line}`;
    }
    if (!/<redacted>/.test(line) && /Bearer\s+(?!<redacted>)\S+/.test(line)) {
      return `unredacted bearer token: ${line}`;
    }
  }
  return null;
}
