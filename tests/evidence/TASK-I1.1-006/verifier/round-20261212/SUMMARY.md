# G-CLIENT Independent Client Operation Verifier — TASK-I1.1-006 / PR #93 — round 20261212

## Verdict: **FAIL**

The real Maestro Desktop Client built from the exact PR #93 head `1feeadbefcd1af78eba30815867dd653ef63acc9` was operated through `Dev / Diagnostics`. All three frozen scenarios (`CLIENT-TASK-I1.1-006-01/02/03`) were started and driven entirely through the GUI (AX `AXPress` / AX text attributes / `screencapture`), no mock, no API-only, no CLI-only step, no screenshot-only review. **The client cannot complete any of them: every `Replay events` click returns `IPC_ERROR — "schema_version must be an integer >= 1"` and the event table never renders a row.** The daemon answered the same 16 `event.replay` calls with `outcome=ok` (sanitized daemon log), so the failure is in the client's own render path, not in the transport.

No repository source was modified, nothing was committed or merged; `git rev-parse HEAD` stayed `1feeadbe…`.

## Identity / environment

| Field | Value |
|---|---|
| tested_commit_sha | `1feeadbefcd1af78eba30815867dd653ef63acc9` (== worktree HEAD == PR #93 head) |
| Client binary actually tested | `src-tauri/desktop/target/release/maestro-desktop`, rebuilt from this head: `pnpm --dir src build` rc=0 (`logs/frontend-build.log`, asset `index-mg7YGwmy.js`), `cargo build --release` rc=0 (`logs/build-exact-head.log`). sha256 after local ad-hoc codesign `5e7d344b8e778b310c84ee3ba10be86828c62172f1a534468d81be0a89067df2`, 14,192,696 bytes; commit string embedded in the binary. |
| GUI Build & Runtime (AX verbatim, `logs/snapshot-S01-01-nav-identity.json`, `screenshots/S01-01-build-runtime.png`) | App `maestro-desktop`; Version `0.1.0`; Build Channel `stable`; **Build ID `6b1d5529-1feeadb`**; **Commit `1feeadbefcd1af78eba30815867dd653ef63acc9`**; Contract Version `1.6.0`; Data Source `TAURI_IPC_REAL`; Mock Mode `DISABLED` |
| OS / arch / runtime | macOS 26.6.2 (25G83), x86_64, Darwin 25.6.0; native Tauri v2 / WKWebView |
| tester_session_id | `GC-CLIENT-I11006-20261212T140543Z-25226` (`tester-session-id.txt`) |
| Session start / end (UTC) | `2026-12-12T14:05:43Z` / `2026-12-12T14:31:13Z` |
| Client PID | `3436` (real GUI; stdout/stderr in `logs/client-stdout.raw.log`, 4266 lines) |
| Daemon | real `maestro-desktop --daemon` children, PIDs seen `5168 / 7953 / 7974 / 8436 / 8803 / 8911 / 9395 / 9512`; process tables in `logs/proctable-*.json` |
| GUI automation | AXUIElement read + `AXUIElementPerformAction(kAXPressAction)` + `AXScrollToVisible` + `AXSelectedText`; Swift helper `scripts/axgui.swift` (compiled to `/tmp/axgui006`, nothing extensionless in the repo) |

## Defect that blocks the gate (reproducible, GUI-only)

- Symptom: each `Replay events` click renders `Last Replay Result = state=FAILED error_code=IPC_ERROR message=schema_version must be an integer >= 1` and the inline `▲ Last event error: IPC_ERROR`; event table keeps `No events replayed yet`; `Next Cursor` stays `—`. Correlation ids are client-generated UUIDs (e.g. `cid-a8e4d75e-e3ab-4e43-b9b4-77cb10fcf585`), i.e. the error is raised *before* any daemon error could be surfaced. Evidence: `screenshots/S01-03-replay-first.png`, `S01-06-sweep.png`, `S01-07-empty-page.png`, `S02-02-replay.png`, `S02-04-replay-again.png`, `S03-07-unknown-events.png`.
- Transport proof it is not the daemon: `logs/daemon-stdout.sanitized.log` contains **16** `attempt=event.replay outcome=ok code=OK` lines (e.g. `cid-18f087dad90147e0-2a3`, `cid-18f087f9e502fa60-30c`), matching the 16 GUI clicks; the client process logged `command=event.replay outcome=ok` for the same cids.
- Cause (read-only inspection): the daemon envelope builder (`src-tauri/desktop/src/daemon.rs:511-538`) deliberately omits `schema_version`/`contract_version`; the Tauri command returns `EventEnvelopeView` whose fields `contract_version: Option<String>` and `schema_version: Option<i64>` (`src-tauri/desktop/src/lib.rs:507-510`) carry `#[serde(default)]` without `skip_serializing_if`, so an absent value is serialised as JSON `null`; the renderer's strict validator (`src/src/shared/api/ipc.ts:478-483`) treats any present `schema_version` that is not an integer as a contract violation, so `null` throws for the first event of every page.
- Blast radius: AC-01 paging (cursor/next_cursor), AC-02 “one row per event_id”, and AC-03 “exactly one `outbox.dispatch.unknown` event with payload” are all only observable through this table, so those frozen verifications cannot be produced at this head.

## Frozen scenario results

### CLIENT-TASK-I1.1-006-01 — event cursor monotonic (AC-01) — **FAIL** (3 PASS / 5 FAIL)

| Step | GUI action | Expected | Actual | Result |
|---|---|---|---|---|
| S01-01 | AXPress `Dev / Diagnostics`, read Build & Runtime | Commit==head, 1.6.0, TAURI_IPC_REAL, DISABLED | all match; Build ID `6b1d5529-1feeadb` (`S01-01-build-runtime.png`) | PASS |
| S01-02 | AXPress `Refresh Health` | RUNNING, IA + heartbeat | `inst-1430-4e6a97ae747820c0`, PID 5168, heartbeat 487 (`S01-02-daemon-health.png`) | PASS |
| S01-03 | After cursor 0 / limit 50, `Replay events` | rows + `Next cursor = n1` | `IPC_ERROR schema_version must be an integer >= 1`, 0 rows, Next cursor `—` (`S01-03-replay-first.png`) | **FAIL** |
| S01-04 | `Shutdown Daemon`, then `Replay events` | STOPPED, new RUNNING→STOPPED row c2>n1 | daemon exited then the client auto-restarted it (new instance `inst-1f11-…` PID 7953); replay still errored, no c2 (`S01-04-after-shutdown.png`) | **FAIL** |
| S01-05 | `Start / Reconnect Daemon`, `Replay events` | IB≠IA, STOPPED→RUNNING row c3>n2 | IB `inst-1f26-4051bed16852325b` PID 7974 obtained; replay errored, no c3 (`S01-05-after-restart.png`) | **FAIL** |
| S01-06 | After cursor 0, `Replay events` sweep | strictly increasing page, next_cursor advances | no page ever renders; `Event Cursor` projection advanced 1→1054 (monotonic but not page-verified) (`S01-06-sweep.png`) | **FAIL** |
| S01-07 | After cursor 999999, `Replay events` | empty table, next cursor echoes 999999 | cursor input could not be changed (see BLOCKED); replay errored (`S01-07-empty-page.png`) | **FAIL** |
| S01-cleanup | `Shutdown Daemon` | STOPPED, no OS daemon | STOPPED, `os_daemons=[]` | PASS |

### CLIENT-TASK-I1.1-006-02 — same event_id dedupe (AC-02) — **FAIL** (2 PASS / 5 FAIL)

| Step | GUI action | Expected | Actual | Result |
|---|---|---|---|---|
| S02-01 | `Start / Reconnect Daemon`, read first append of the instance | `Last Append Outcome = inserted` | always `duplicate` on screen: the client's own post-start `system.getStatus` consumes the insert before the page settles (daemon log shows the single `outcome=inserted` for `inst-20f4-…` then duplicates) | **FAIL** |
| S02-02 | After cursor 0, `Replay events`; locate EV1 | EV1 exactly one row, N1 recorded | replay errored, 0 rows (`S02-02-replay.png`) | **FAIL** |
| S02-03 | `Refresh Health` ×2 | both `duplicate`, same EV1 | `duplicate`, `duplicate`; `Last Append Event ID` constant `evt-0a7adcbe…`; `Event Cursor` constant 1091 (`S02-03-refresh-1.png`, `S02-03-refresh-2.png`) | PASS |
| S02-04 | After cursor 0, `Replay events` again | EV1 still one row, count N1 | replay errored, no table (`S02-04-replay-again.png`) | **FAIL** |
| S02-05 | After cursor=e1, `Replay events` | no EV1 after e1 | blocked (input cannot be edited) + replay errored (`S02-05-after-e1.png`) | **FAIL** |
| S02-06 | Read EV1 fields from the replay page | type/aggregate/prev/state consistent | unreadable without the table (`S02-06-identity.png`) | **FAIL** |
| S02-cleanup | `Shutdown Daemon` | stopped, no OS daemon | STOPPED, `os_daemons=[]` | PASS |

### CLIENT-TASK-I1.1-006-03 — outbox recoverable / unknown action not re-sent (AC-03) — **FAIL** (6 PASS / 1 FAIL)

Authoritative run = iteration 2 (`logs/scenario-steps.ndjson`, S03 steps 2nd block). Iteration 1 is also archived: its S03-05 FAIL was a criterion bug on my side (I counted rows that had merely fallen out of the daemon's bounded 10-row outbox projection as “lost”); the criterion now evaluates the pre-shutdown `processing` rows still inside the window. No client behaviour changed between the two runs.

| Step | GUI action | Expected | Actual | Result |
|---|---|---|---|---|
| S03-01 | `Refresh Health`, `Replay events` | RUNNING, IA/PID, event appended | IA `inst-24b3-9ea22af25bc4386c`, PID 9395, one OS daemon; replay errored (`S03-01-replay.png`) | PASS (replay part in S03-07) |
| S03-02 | Read the enqueue-time outbox row | `processing`, lease present, attempts 0, delivered empty | `obx-evt-ea59f015…` = `processing / 0 / yes / —` (`S03-02-outbox-enqueued.png`) | PASS |
| S03-03 | `Shutdown Daemon`, process table | old PID gone, STOPPED | PID 9395 gone, `os_daemons=[]`, state STOPPED (`S03-03-stopped.png`, `logs/proctable-after-shutdown.json`) | PASS |
| S03-04 | `Start / Reconnect Daemon` | IB≠IA, one daemon | IB `inst-2528-9486dc72ef2cbc3c`, PID 9512 (`S03-04-restarted.png`, `logs/proctable-after-restart.json`) | PASS |
| S03-05 | `Refresh Health` ×3, read Outbox | stranded row → `dispatch_unknown`, attempts 1, lease cleared, delivered empty | every pre-shutdown `processing` row still in the window is `dispatch_unknown / 1 / no / —` (`S03-05-outbox-recovered.png`) | PASS |
| S03-06 | `Refresh Health` ×3 more | state/attempts unchanged, no new row | row set and `(state, attempts, lease)` tuples identical across ticks (`S03-06-stable.png`) | PASS |
| S03-07 | Read `outbox.dispatch.unknown` from the replay page | exactly one per outbox id, payload has outbox_id/idempotency_key/reason | replay errored, page never rendered (`S03-07-unknown-events.png`) | **FAIL** |
| S03-cleanup | `Shutdown Daemon` | no orphan daemon | `os_daemons=[]` (`logs/proctable-final.json`) | PASS |

## BLOCKED sub-steps (exact commands and errors)

1. Editing `After cursor` / `Replay limit` from this host is impossible: `osascript -e 'tell application "System Events" to keystroke "9"'` → `execution error: … 发生权限违例。 (-10004)`; `CGEventPost` is TCC-blocked; `AXUIElementPostKeyboardEvent` is marked unavailable in the SDK; `AXUIElementSetAttributeValue(field, AXValue, "12345")` writes but the controlled React input reverts on the next poll (`SETVALUE … readback=[12345]` then `readback=[50]`), and `AXSelectedText` writes report `result=0` with no effect (`SETTEXT[Replay limit]=0 … readback=[50]`). Consequence: the `after=n1/n2`, `after=e1` and `after=999999` steps (S01-04…07, S02-05) could not be parameterised. This does **not** weaken the verdict: the default `0 / 50` page failed identically.
2. AC-03 “exactly one `outbox.dispatch.unknown` event per outbox id” needs the event table, which the defect above prevents; it is reported as FAIL/S03-07 rather than fabricated.

## Observations worth the implementer's attention

- Cursor values are monotonic but sparse: `events` uses AUTOINCREMENT and a rejected duplicate insert still consumes the sequence (`13` rows, `max(cursor)=1085` at one point; `Event Cursor` 1 → 1054 while only a handful of rows exist). Strictly increasing holds, but “cursor == row index” does not.
- Outbox rows are enqueued already leased by the producing instance, so they only become claimable after the lease expires; two rows stayed `processing / 0 / yes` across several ticks while others turned `dispatch_unknown / 1`.
- Once, a GUI `Shutdown Daemon` was followed by an automatic client restart within ~5 s (S01-04 shows a new instance); later shutdowns stayed STOPPED with no daemon. This is recorded as observed, not scored.
- `Event Cursor`/`outbox` projections are read before the dispatch pass, so a screenshot always shows the pre-dispatch state of the newest row.

## Sanitized logs / artifacts (all under `tests/evidence/TASK-I1.1-006/verifier/round-20261212/`)

- Report/session: `SUMMARY.md`, `tester-session-id.txt`, `logs/session-start-utc.txt`, `logs/session-end-utc.txt`, `logs/final-facts.json`, `logs/actions.log`, `logs/scenario-steps.ndjson` (31 records incl. both S03 iterations), `logs/cid-reconciliation.json` (all 31 GUI cids found in the client log).
- Logs: `logs/client-stdout.raw.log` (4266), `logs/client-stderr.raw.log` (0), `logs/client-stdout.sanitized.log`, `logs/client-stderr.sanitized.log`, `logs/daemon-stdout.sanitized.log` (3351 `[maestro-daemon]` lines).
- Security: `logs/secret-scan.json` — 66 files, `total_hits=0`, `verdict=PASS` (runtime token redacted before any evidence file was written; no token, key, or bearer material in the evidence tree).
- Build identity: `logs/frontend-build.log`, `logs/build-exact-head.log`, `logs/build-identity.txt`.
- GUI snapshots: `logs/snapshot-*.json` (full AX field dumps per step).
- Process tables: `logs/proctable-before.json`, `-after-shutdown.json`, `-after-restart.json`, `-final.json`.
- Screenshots whose numbers matter: `S01-01-build-runtime.png`, `S01-03-replay-first.png`, `S01-04-after-shutdown.png`, `S01-05-after-restart.png`, `S01-06-sweep.png`, `S01-07-empty-page.png`, `S02-02-replay.png`, `S02-03-refresh-1.png`, `S02-03-refresh-2.png`, `S02-04-replay-again.png`, `S03-02-outbox-enqueued.png`, `S03-03-stopped.png`, `S03-04-restarted.png`, `S03-05-outbox-recovered.png`, `S03-06-stable.png`, `S03-07-unknown-events.png`.
- Reproducible driver: `scripts/axgui.swift`, `scripts/gx006.py`, `scripts/launch_client.py`, `scripts/preflight.py`, `scripts/run01.py`, `scripts/run02.py`, `scripts/run03.py`, `scripts/sanitize_and_reconcile.py`.

## Required fix before G-CLIENT can be re-run

Stop serialising absent envelope optionals as `null` (e.g. `#[serde(skip_serializing_if = "Option::is_none")]` on `contract_version` / `schema_version` in `src-tauri/desktop/src/lib.rs:507-510`) — or make `ipc.ts:478-483` accept `null` exactly as the daemon omits it — then re-run the same three frozen scenarios on a new head SHA.
