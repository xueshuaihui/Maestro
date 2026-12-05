import { describe, expect, it } from "vitest";

import { checkGateBinding } from "./gateBinding";

const SHA = "e48b655d0e1896ac1a230d44e3c332c6b0d24a1d";

describe("client gate binding", () => {
  it("matches an exact PR head sha (case-insensitive hex)", () => {
    expect(checkGateBinding(SHA, SHA.toUpperCase()).match).toBe(true);
    expect(checkGateBinding(SHA, SHA).reason).toBe("MATCH");
  });

  it("reports MISMATCH without modifying either sha", () => {
    const result = checkGateBinding(SHA, "0".repeat(40));
    expect(result.match).toBe(false);
    expect(result.reason).toBe("MISMATCH");
    expect(result.buildSha).toBe(SHA);
  });

  it("refuses malformed input instead of guessing", () => {
    expect(checkGateBinding("abc", SHA).reason).toBe("BUILD_SHA_INVALID");
    expect(checkGateBinding(SHA, "not-a-sha").reason).toBe("EXPECTED_SHA_INVALID");
  });
});
