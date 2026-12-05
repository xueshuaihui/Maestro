import { describe, expect, it } from "vitest";

import { formatBuildBadge, formatBuildDetail, shortSha, type BuildInfo } from "./buildInfo";

describe("build identity projection", () => {
  it("renders the badge text required by the client scenario", () => {
    const badge = formatBuildBadge({ version: "0.1.0", git_sha: "3df7cd2aabbccddeeff0011223344556677889900" });
    expect(badge).toBe("Build: 0.1.0 (3df7cd2)");
  });

  it("uses a stable placeholder when the sha is unknown", () => {
    expect(shortSha("")).toBe("unknown");
    expect(shortSha(null)).toBe("unknown");
    expect(formatBuildBadge({ version: "0.1.0", git_sha: "" })).toBe("Build: 0.1.0 (unknown)");
  });

  it("keeps short shas untouched and never truncates mid-value silently", () => {
    expect(shortSha("abc12")).toBe("abc12");
    expect(shortSha("  abcdef01234  ")).toBe("abcdef0");
  });

  it("exposes every identity field in the About detail", () => {
    const info: BuildInfo = {
      version: "0.1.0",
      git_sha: "3df7cd2aabbccddeeff0011223344556677889900",
      git_sha_short: "3df7cd2",
      bundle_id: "com.maestro.spike.i0.1-001",
      built_at_utc: "2026-12-05T08:00:00Z",
      app_path: "/Users/test/Applications/Maestro Spike Harness I0.1-001.app",
      executable_path:
        "/Users/test/Applications/Maestro Spike Harness I0.1-001.app/Contents/MacOS/maestro-spike-harness",
      data_dir: "/Users/test/Library/Application Support/com.maestro.spike.i0.1-001",
    };
    const detail = formatBuildDetail(info);
    expect(detail).toContain("git_sha: 3df7cd2aabbccddeeff0011223344556677889900");
    expect(detail).toContain("bundle_id: com.maestro.spike.i0.1-001");
    expect(detail).toContain("built_at_utc: 2026-12-05T08:00:00Z");
  });
});
