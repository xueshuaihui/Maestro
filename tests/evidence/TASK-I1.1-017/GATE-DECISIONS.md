# TASK-I1.1-017 — Gate-owner decisions and accepted residuals

> This file records decisions the **gate owner** is entitled to make, so they are
> not re-litigated by later reviewers. It is evidence, not a gate verdict. The six
> gates are produced by the independent roles on the final PR head
> `318ef595857ea5f9ffab4cb72688716aa271a97c`. Any **code, contract or production-asset**
> commit after that SHA voids the gate reports and requires a full re-run; this file
> and the copied reports are evidence-only additions and do not void them.

## Decision D-1 — CR-01 (source-level delegation guard is self-referential) ACCEPTED (non-blocking)

`REVIEW-CR-017-20261212T032149Z` recorded **CR-01 MINOR**: the source-level
guard `wp_c_guard_source_still_delegates_all_three_entries` in
`src-tauri/desktop/src/bridge.rs:281-298` checks that the source file contains
three literals that are themselves stored inside the same test (`:287-289`), so
it is self-referential. The reviewer mutated the production call at `:102` to a
local constant and this source guard stayed **green**, while the behavioral test
`tc025_status_and_shutdown_are_delegated_through_supervisor_api` went **RED**
(exit 101 at `bridge.rs:257`) and the live `--daemon` integration test also
covers the real path.

**Ruling:** Accepted as a non-blocking test-quality residual. The G-CR
requirement (real delegation, no stub) is independently satisfied by the
behavioral call-count test plus the live `--daemon` integration test, both of
which go red on a bypass. Fixing the redundant source guard would require a code
commit, invalidating four completed gate reports and the in-flight real-client
round for no change in proven behaviour — the same cost/benefit the 016 gate
owner applied in D-5. The overstated wording in
`tests/evidence/TASK-I1.1-017/IMPLEMENTATION-NOTES.md` is noted here so it is not
mistaken for independent proof. Follow-up (post-merge, non-blocking): either
remove the self-referential source guard and rely on the behavioral counter, or
make it parse production call sites outside the test module.

## Decision D-2 — SEC F01 (Daemon Health status has no colour channel) ACCEPTED (inherited from 015)

`SEC-017-20261212T031952Z` F01 LOW: the Daemon Health status is conveyed by text
+ icon-shape but has no state-dependent colour channel, contrary to a 015
evidence comment. This is **pre-existing 015 behaviour, not introduced by 017**;
WCAG 1.4.1 (use of colour) is still satisfied because the status is not
colour-only. Accepted; not a 017 regression.

## Decision D-3 — SEC F02 (JSON parser caps depth but not input size) ACCEPTED (local/trusted input)

`SEC-017` F02 LOW: the publication JSON parser bounds nesting depth (32) but not
total input size; a 2 MB malformed publication is fully read before fail-closed
rejection. The publication file is a **local, trusted** runtime artefact written
by the same-user daemon, not a network/untrusted channel. Accepted; hardening
(size guard) is a low-priority follow-up, not a 017 blocker.

## Decision D-4 — SEC F03 / E2E: `check_licenses.py` does not read desktop `Cargo.lock` ACCEPTED (known gap)

`SEC-017` F03 INFO and the 016 SEC-04-style gap: the licence guard does not read
the desktop crate's own `Cargo.lock`. 017 adds only a **local path** dependency
(`maestro-daemon`), which carries no registry package or third-party licence, and
`check_licenses.py` exits 0. Accepted as a known, pre-existing guard limitation;
no new registry licence enters the graph.

## Decision D-5 — G-E2E macOS GUI NOT_TESTED and MSI-uninstall profile residue ACCEPTED

Per DOC-044 §3.4, `E2E-017-20261212T033000Z` declares **macOS GUI NOT_TESTED** —
there is no macOS host on dev-machine-b; macOS config was verified byte-identical
to base and the `--bundles app` limitation on Windows was recorded rather than
faked. Windows MSI install/start/shutdown/exit/uninstall all PASS. MSI uninstall
leaves `%LOCALAPPDATA%\local.maestro.desktop` (profile data persists) — recorded
and already tracked to TASK-I1.1-003 (daemon.json token cleanup). Accepted; not a
017 defect.

## Decision D-6 — base-SHA typo in agent briefs is cosmetic

Some verification briefs stated the base as `854b72d9b3d9a1f4c0c8a9c4f45a0a6e5a2e0000`
(not a real git object). The **actual** PR base is
`854b72d69c534ba2e8b56b1772b7dbe16ea9b97b` (the state PR #78 merge of the 017
claim). All gates used the real object; G-CLIENT/E2E/QA/SEC record the correction.
No code or history impact.

## Decision D-8 — G-CLIENT observation: two daemon-side audit lines per `system.getStatus` cid ACCEPTED

`verifier/round-20261212T043038Z/SUMMARY.md` observation 1: the frozen step 7
says "one daemon-side line per cid", but the implementation writes **two**
`[maestro-daemon] command=system.getStatus … correlation_id=<cid>` lines per UI
getStatus cid, because `system.getStatus` legitimately reaches the daemon twice
under the bridge cid — `SupervisorApi::probe_instance` (publication/health
snapshot) **and** the `status` RPC. Both lines carry identical outcome and the
same cid; the desktop side has exactly one line per cid, and
`logs/final-audit-summary.json` confirms `desktop_exactly_one_all=true` and
`daemon_matches_expectation_all=true` for all three scenarios.

**Ruling:** Accepted as a **documented deviation of plan wording, not a
functional mismatch**. All values and outcomes reconcile; the cid remains a
single correlation key with one desktop echo. The "one daemon line" wording in
the frozen plan assumed a single RPC per command and did not anticipate the
three-entry seam's two-read snapshot. This is evidence of the seam working as
designed, not a defect. No code change; the reconciliation model is documented
in the round SUMMARY so future verifiers do not mis-count. Not blocking.

## Decision D-7 — feature-branch evidence location `tests/evidence/TASK-I1.1-017/`

The frozen plan (WP-F) places gate/role evidence under
`tests/evidence/TASK-I1.1-017/` (inside the card's `tests/` write scope), not
`docs/`. The controller copies the five independent gate reports and synthesises
`result.json` here as an **evidence-only** addition after head `318ef59`; no
test, product or contract file is modified by this evidence commit.
