# TASK-I1.1-016 — fix / verification attempt log

This log records the fix loop required by DOC-044 V1.9.2: a change of code Head SHA
invalidates every earlier gate report and requires a complete re-run of the required
verification matrix, not just a re-run of the failed method.

| Attempt | Code head SHA | Trigger | Outcome |
|---|---|---|---|
| 1 | `e99a76e7da604012959697d3a6122d843e81dc85` | First implementer output | G-CR **CHANGES_REQUESTED** (B-1 BLOCKER, M-1..M-6 MAJOR, six MINOR, five NIT); G-AUTO/G-INT PASS; G-SEC PASS_WITH_NON_BLOCKING_RESIDUAL; G-CLIENT five scenarios PASS but superseded by the new head. Full CR1 report is archived in the scratch verification workspace and its findings are adjudicated in `reviews/REVIEW-CR3-I1.1-016-20261209T133851Z.md`. |
| 2 | `0c1921cb8aa290e6670acd7822212789d2301773` | B-1/M-1..M-5 remediation by the Fix Implementer (`e47477f`) plus disposition docs (`0c1921c`) | G-AUTO **FAIL** with one BLOCKER, `QA2-01`: the ACL fixture mutation used an LF-only string pattern and was a no-op on the default `core.autocrlf=true` checkout (`src/lib.rs` 983 CRLF / 0 bare LF), so `cargo test --manifest-path src-tauri/desktop/Cargo.toml` exited 101 with 54 pass / 1 fail. CI does not build this desktop workspace, so six green jobs did not catch it. The CR2, SEC2 and client round-2 sessions were interrupted before producing verdicts; their artefacts are not evidence. |
| 3 | `36e7ea8709b672f01394f798d203f07ef3d4497c` | QA2-01 fix (`2482823`) + attempt note (`36e7ea8`) | G-CR **APPROVE** (0 BLOCKER/MAJOR, one accepted MINOR CR3-01); G-AUTO **PASS** (55/55 on CRLF and LF); G-INT **PASS**; G-SEC **PASS_WITH_NON_BLOCKING_RESIDUAL** (0 new findings, 58/58 abuse cases); G-CLIENT executed on this same SHA. All reports are bound to `36e7ea8`. |

## Attempt 3 fix detail

- `src-tauri/desktop/src/lib.rs`, test module only: normalise the file text with
  `lib_rs.replace("\r\n", "\n")` before the `db_restore` fixture mutation, so the
  negative `generate_handler!` probe works on both LF (CI) and CRLF (Windows)
  checkouts. No assertion was weakened or ignored; the working-tree test is still
  load-bearing — a scratch eighth `db_extra` handler makes it fail (exit 101), and
  restoring the file makes it pass (exit 0).
- `docs/iterations/i1.1/TASK-I1.1-016/evidence/IMPLEMENTATION.md`: attempt-3 section
  with the real command/exit-code table; the corresponding `docs/SHA256SUMS.txt`
  entry was recomputed and independently verified against the git blob
  (`8002ef63…`).
- Production behaviour is unchanged between `0c1921c` and `36e7ea8`; the delta is
  one test-module normalisation plus documentation.

## Verification-integrity notes

- Independent roles ran on distinct detached worktrees at `36e7ea8` (`w-cr3`,
  `w-qa3`, `w-cr3` shared read-only with G-SEC) and with isolated
  `CARGO_TARGET_DIR` values on `D:`; `C:` was nearly full during the runs and
  three concurrent cold builds on `C:` failed with `os error 112`. Those failed
  attempts were discarded and are not reported as results.
- The resumed client-verification session restarted its originally interrupted
  `tauri build` from the durable round directory; the interruption is recorded in
  that round's own evidence. No scenario verdict was carried over from an older
  code SHA.
- Any later commit on the feature branch must be a docs-only evidence commit.
  A code or contract commit after `36e7ea8` voids all four gate reports and the
  client round, and requires another complete matrix.
