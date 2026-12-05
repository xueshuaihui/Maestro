import { describe, expect, it } from "vitest";

import {
  CORRELATION_ID_MISSING,
  REDACTED,
  findRedactionViolation,
  formatLogLine,
  formatLogLines,
  sanitizeLogLine,
} from "./sanitize";

describe("log sanitisation", () => {
  it("redacts key=value secrets but keeps the key word for diagnosis", () => {
    const line = "2026-12-05T00:00:00Z bootstrap token=ghp_FAKEFAKEFAKEFAKEFAKE correlation_id=abc-123";
    const clean = sanitizeLogLine(line);
    expect(clean).toContain("token=<redacted>");
    expect(clean).not.toContain("ghp_FAKE");
    expect(clean).toContain("correlation_id=abc-123");
  });

  it("redacts JSON-style and colon-style secrets", () => {
    expect(sanitizeLogLine('{"client_secret": "s3cr3t"}')).not.toContain("s3cr3t");
    expect(sanitizeLogLine("password: hunter2")).toBe("password: <redacted>");
    expect(sanitizeLogLine("Authorization=Bearer abcdefghijklmnop")).not.toContain("abcdefghijklmnop");
  });

  it("redacts absolute home paths so evidence never leaks the account name", () => {
    const line = "opened /Users/realperson/Library/Application Support/com.maestro.spike.i0.1-001/heartbeat.json";
    const clean = sanitizeLogLine(line);
    expect(clean).not.toContain("realperson");
    expect(clean).toContain(REDACTED);
    expect(clean).not.toContain("/Users/");
  });

  it("redacts Windows home paths and reports them as violations when plaintext", () => {
    const windows = [
      String.raw`C:\Users\realperson\AppData\Local\Programs\harness.log`,
      "C:/Users/realperson/Documents/note.txt",
      String.raw`%USERPROFILE%\Desktop\note.txt`,
    ];
    for (const line of windows) {
      const clean = sanitizeLogLine(line);
      expect(clean).not.toContain("realperson");
      expect(clean).not.toContain("%USERPROFILE%");
      expect(clean).toContain(REDACTED);
    }
    expect(
      findRedactionViolation([
        String.raw`C:\Users\realperson\Desktop\n correlation_id=c1`,
      ]),
    ).not.toBeNull();
  });

  it("keeps a real correlation_id and marks missing ones explicitly", () => {
    expect(formatLogLine("plain line correlation_id=deadbeef")).toContain("correlation_id=deadbeef");
    const annotated = formatLogLine("plain line without an id");
    expect(annotated.endsWith(CORRELATION_ID_MISSING)).toBe(true);
    expect(annotated.startsWith("plain line without an id")).toBe(true);
  });

  it("produces a panel where every line is compliant", () => {
    const raw = [
      "start token=FAKE_TOKEN_VALUE correlation_id=c1",
      "log path /Users/someone/Library/Logs/app.log",
      "shutdown ok",
    ];
    const lines = formatLogLines(raw);
    expect(lines).toHaveLength(3);
    expect(findRedactionViolation(lines)).toBeNull();
  });
});
