import { describe, expect, it } from "vitest";

import matrixRaw from "../../adr/platform-behavior-matrix.yaml?raw";
import { parsePlatformMatrix } from "./platformMatrix";

describe("platform behaviour matrix", () => {
  const view = parsePlatformMatrix(matrixRaw);
  const row = (label: string): string => view.rows.find((r) => r.label === label)?.value ?? "";

  it("renders the OS/arch/signing facts the ADR promises", () => {
    expect(row("OS")).toBe("macOS 26.6.2 (25G83)");
    expect(row("Arch")).toBe("x86_64");
    expect(row("Signing")).toBe("ad-hoc");
    expect(row("Notarized")).toBe("No");
    // Measured on BOTH artifacts (N-2): the build output and the ditto-installed
    // bundle carry the ad-hoc signature WITH the runtime flag
    // (flags=0x10002(adhoc,runtime)); install.sh no longer re-signs the copy.
    // Gatekeeper still rejects an ad-hoc bundle until the user allows it.
    expect(row("Hardened runtime")).toBe("Yes");
    expect(row("Gatekeeper first launch")).toContain("rejected");
    expect(row("Multi-OS")).toBe("NOT_TESTED");
    expect(row("Auto-update")).toBe("not_verified");
    expect(row("Apple Silicon")).toBe("NOT_TESTED");
  });

  it("isolates the spike from the production bundle id", () => {
    expect(row("Bundle id")).toBe("com.maestro.spike.i0.1-001");
    expect(row("Install target")).toBe("~/Applications");
  });

  it("lists at least five known limitations and never claims a client pass", () => {
    expect(view.limitations.length).toBeGreaterThanOrEqual(5);
    expect(view.limitations.join(" ")).toContain("Apple Silicon");
    const verification = Object.fromEntries(view.verification.map((r) => [r.label, r.value]));
    expect(verification["client_operation_gate"]).toBe("NOT_TESTED");
    expect(verification["apple_silicon_evidence"]).toBe("NOT_TESTED");
  });

  it("degrades to NOT_TESTED placeholders instead of inventing values", () => {
    const empty = parsePlatformMatrix("schema_version: 1\n");
    const os = empty.rows.find((r) => r.label === "OS")?.value ?? "";
    expect(os).toContain("NOT_TESTED");
    expect(empty.limitations).toEqual([]);
  });
});
