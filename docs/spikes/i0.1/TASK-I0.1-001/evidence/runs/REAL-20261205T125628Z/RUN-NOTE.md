# Run NOTE — REAL-20261205T125628Z

- Driver: AX-driven automation (macOS Accessibility, CGEvent/AXUIElement via a
  compiled Swift helper), operated by the implementer session on behalf of the
  user (user decision: 自动化代跑). NOT an independent client_operation_verifier
  session — every claim below therefore stays NOT_TESTED / HARNESS_OBSERVED, never PASS.
- Run dir (ephemeral, full copy archived here): /tmp/maestro-gate/runs/REAL-20261205T125628Z
- steps.log: chronological driver log; obs/: 82 textual observations; PNG
  screenshots selected from obs/ are archived under evidence/screenshots/ as
  base64 (see screenshots/manifest.json entries with source_run = this dir).

## Headline observations

- install.sh: binary sha256 eb417ab3…47f6 identical on build output and
  installed bundle; CodeDirectory v=20500 flags=0x10002(adhoc,runtime) on both;
  spctl exit 3 (rejected, ad-hoc not notarized); build_fingerprint
  git_sha_short=b542feb, built_at_utc=2026-12-05T10:48:30Z.
- S02: red close button hides the window, app + daemon survive; tray menu is
  exactly Show Window / Daemon Status / Quit; Kill → STOPPED with last heartbeat
  and reason; Start → new pid (75288 → new); Active-task ON + Quit → the
  three-button modal titled "Active task is running"; Cancel / Keep running /
  Stop task and quit all behave as specified; final pgrep rc=1 (no leftovers).
- S03: spike root resolved to /private/tmp/maestro-001/docs/spikes/i0.1
  (source: explicit, persisted to spike-root.json); 001 manifest loads exactly
  4 rows (CLIENT-TASK-I0.1-001-01..04 ↔ AC-01..04); Run 01 shows EXPECTED vs
  actual incl. "Build: 0.1.0 (b542feb)" with resolution HARNESS_OBSERVED; 002
  fixture Run → ADAPTER_UNAVAILABLE: TASK-I0.1-002 (no fake PASS); invalid
  fixture → MANIFEST_INVALID; log panel lines carry correlation_id= and no
  token/secret/home-path inside log lines.
- S04: Platform page shows macOS 26.6.2 (25G83) / x86_64 / ad-hoc / NOT_TESTED
  markers, matching adr/platform-behavior-matrix.yaml.

## Honest caveats (observed, not hidden)

1. S03 step "type a nonexistent path … and open": the macOS native open panel
   cannot express a nonexistent file (the Go-to sheet refuses it; the browser
   list filters it), so the MANIFEST_NOT_FOUND red banner could NOT be
   triggered by the ui_step as written. Recorded as-is in obs/46-*.txt /
   obs/46b-after-cancel.txt. The error string itself stays covered by Rust unit
   tests; the ⑤ invalid-fixture path (MANIFEST_INVALID) was triggered
   successfully via the dedicated button.
2. The Logs panel "Source:" label prints the absolute harness.log path
   (/Users/xuesh/…). The redaction requirement targets log *lines*; the lines
   themselves are redacted. Noted as a UX-level observation for CR.
3. The AX driver's Go-to-folder typing proved flaky during dry runs; the
   archived run used the deterministic recipe (Where-popup menu + icon-view
   double-clicks) and hit zero navigation failures in S03.
4. Screen recordings were not captured; screenshots are point-in-time evidence.
