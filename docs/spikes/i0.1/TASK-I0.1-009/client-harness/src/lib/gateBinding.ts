/** PR-head evidence binding (TASK-I0.1-009 / CLIENT-…-04).
 *
 * Pure comparison used by the "Client Gate binding" card. The build SHA comes
 * from Rust (`build_info`), never from user input; a mismatch is an error the
 * verifier must not sign through.
 */

export type BindingResult = {
  match: boolean;
  buildSha: string;
  expectedSha: string;
  reason: string;
};

const SHA40 = /^[0-9a-fA-F]{40}$/;

export function checkGateBinding(buildSha: string, expectedSha: string): BindingResult {
  const build = buildSha.trim();
  const expected = expectedSha.trim();
  if (!SHA40.test(build)) {
    return { match: false, buildSha: build, expectedSha: expected, reason: "BUILD_SHA_INVALID" };
  }
  if (!SHA40.test(expected)) {
    return { match: false, buildSha: build, expectedSha: expected, reason: "EXPECTED_SHA_INVALID" };
  }
  const match = build.toLowerCase() === expected.toLowerCase();
  return {
    match,
    buildSha: build,
    expectedSha: expected,
    reason: match ? "MATCH" : "MISMATCH",
  };
}
