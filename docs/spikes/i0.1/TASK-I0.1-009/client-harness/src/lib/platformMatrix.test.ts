import { describe, expect, it } from "vitest";

import matrixRaw from "../../../adr/platform-behavior-matrix.yaml?raw";
import { parsePlatformMatrix } from "./platformMatrix";

describe("platform behaviour matrix", () => {
  const view = parsePlatformMatrix(matrixRaw);
  const row = (label: string): string => view.rows.find((r) => r.label === label)?.value ?? "";

  it("renders the OS/arch/signing facts the ADR promises", () => {
    expect(row("OS")).toBe("Windows 10.0.26200 (26200)");
    expect(row("Arch")).toBe("x86_64");
    expect(row("Signing")).toBe("unsigned");
    expect(row("Notarized")).toBe("not_applicable");
    // Windows is unsigned: SmartScreen must be allowed manually, no bypass.
    expect(row("Hardened runtime")).toBe("not_applicable");
    expect(row("Gatekeeper first launch")).toContain("SmartScreen");
    expect(row("Multi-OS")).toBe("UNSUPPORTED");
    expect(row("Auto-update")).toBe("not_verified");
    expect(row("Apple Silicon")).toBe("UNSUPPORTED");
  });

  it("isolates the spike from the production bundle id", () => {
    expect(row("Bundle id")).toBe("com.maestro.spike.i0.1-009");
    expect(row("Install target")).toContain("Programs");
  });

  it("lists at least five known limitations and never claims a client pass", () => {
    expect(view.limitations.length).toBeGreaterThanOrEqual(5);
    expect(view.limitations.join(" ")).toContain("macOS");
    const verification = Object.fromEntries(view.verification.map((r) => [r.label, r.value]));
    expect(verification["client_operation_gate"]).toBe("NOT_TESTED");
    expect(verification["macos_e2e_regression"]).toBe("UNSUPPORTED");
  });

  it("degrades to NOT_TESTED placeholders instead of inventing values", () => {
    const empty = parsePlatformMatrix("schema_version: 1\n");
    const os = empty.rows.find((r) => r.label === "OS")?.value ?? "";
    expect(os).toContain("NOT_TESTED");
    expect(empty.limitations).toEqual([]);
  });
});
