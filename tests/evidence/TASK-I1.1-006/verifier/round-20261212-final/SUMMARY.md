# G-CLIENT Independent Client Operation Verifier — TASK-I1.1-006 / PR #93 — final round 20261212

## Verdict: **PASS_WITH_NON_BLOCKING_RESIDUAL**

All three frozen scenarios were executed end-to-end on the real Maestro Desktop Client built
from the exact PR #93 head `16928d44fa1ecdaa31294efe1fc49bae2feac74c`, driven only through the
GUI (`AXUIElement` reads, `AXPress` on real controls, the application's own Edit menu for text
entry, `screencapture`). **25/25 steps PASS** (`logs/scenario-steps.ndjson`, 8 + 6 + 11).

The `1feeadbe` blocker is gone: every `Replay events` click now returns a page
(`events=N first_cursor=… last_cursor=… next_cursor=…`) and the event table renders real rows;
no step in this round produced `IPC_ERROR`. The non-blocking residuals (one UI anomaly, one
pre-existing LOW security item, one verifier host constraint) are recorded below and none of them
blocks AC-01/AC-02/AC-03.

No repository source was modified, nothing was committed or merged; `git rev-parse HEAD` stayed
`16928d44fa1ecdaa31294efe1fc49bae2feac74c` before and after the session.

## Identity / environment

| Field | Value |
|---|---|
| tested_commit_sha | `16928d44fa1ecdaa31294efe1fc49bae2feac74c` (`== git rev-parse HEAD == PR #93 head`, `logs/tested-commit.txt`) |
| Client binary actually tested | `src-tauri/desktop/target/release/maestro-desktop`, rebuilt from this head in this session: `pnpm --dir src build` rc=0 (`logs/frontend-build.log`, asset `index-mg7YGwmy.js`), `cargo build --release` rc=0 (`logs/build-exact-head.log`); sha256 `b9b62075a00bc42251fdbc6055e77cfedd24fd364c34df7ab910de47ad37f75e`, 14,193,408 bytes (`logs/build-identity.txt`) |
| GUI Build & Runtime (AX verbatim, `logs/snapshot-S01-01-identity.json`, `screenshots/S01-01-identity.png`) | App `maestro-desktop`; Version `0.1.0`; Build Channel `stable`; **Build ID `6b1d650d-16928d4`**; **Commit `16928d44fa1ecdaa31294efe1fc49bae2feac74c`**; **Contract Version `1.6.0`**; Data Source `TAURI_IPC_REAL`; Mock Mode `DISABLED` |
| OS / arch / runtime | macOS 26.6.2 (25G83), x86_64, Darwin 25.6.0; native Tauri v2 / WKWebView |
| tester_session_id | `GC-CLIENT-I11006-20261212T152723Z-33445` (`tester-session-id.txt`) |
| Session start / end (UTC) | `2026-12-12T15:27:23Z` / `2026-12-12T15:54:34Z` (`logs/session-start-utc.txt`, `logs/session-end-utc.txt`) |
| Client PID | `33445` (GUI child of `scripts/launch_client.py`) |
| Daemons seen this round | `inst-98c1` pid 39105, `inst-9b1f` pid 39711, `inst-9db8` pid 40376, `inst-9fa3` pid 40867, `inst-a051` pid 41041 (SIGKILLed), `inst-a061` pid 41057; final process table `logs/proctable-final.json` (`maestro_daemons: []`) |
| GUI automation | `scripts/axgui.swift` → `/tmp/axgui006f` (sha256 `2c01d78a0efb33fa2a8cf02939ae535cab50a3fe7687f896f1e1539b3269bd3e`); driver `scripts/gx006.py`; scenario drivers `scripts/run01.py`, `run02.py`, `run03.py` |
| Runtime state | the same long-lived runtime DB as the previous round (`~/Library/Application Support/local.maestro.desktop`), i.e. real accumulated event log (cursors 1…~4536 with AUTOINCREMENT gaps); nothing was reset or seeded for this report |

## How the two numeric inputs were actuated (and the residual limit)

Keystrokes and `CGEventPost` remain TCC-blocked on this host, and `AXUIElementSetAttributeValue`
on a controlled antd `Input` returns `.success` while the DOM value does not move
(`SETVALUE[After cursor] result=0 readback=[0]`). The working method — used for every
`after`/`limit` value in all three scenarios — is:

1. `pbcopy` the digits (a local clipboard write, no keystroke);
2. `AXUIElementSetAttributeValue(field, AXFocusedAttribute, true)` (readback `focused=[1]`);
3. `AXUIElementPerformAction` on the application's own **Edit ▸ Select All** and **Edit ▸ Paste**
   menu items (`scripts/axgui.swift` `menu` command) — a real editing command that fires the
   React `onChange` (readback then shows the pasted value and it survives re-render).

Proved end-to-end, not assumed: `after=1100 → first_cursor=1185`, `after=999999 → events=0
next_cursor=999999`, `after=4000 → cursors=[4001,4003]`, `after=4xxx → events=0`. No paging step
needed a button that does not exist; **"Next Cursor" is a read-only field in this UI**, so
paging was performed by feeding the previous `next_cursor` back into `After cursor` (the frozen
"S01-06 follow Next Cursor" action). `Replay limit` stayed at the default `50` throughout.

## CLIENT-TASK-I1.1-006-01 — event cursor monotonic (AC-01) — **PASS** (8/8)

| Step | GUI action | Expected | Actual | Result |
|---|---|---|---|---|
| S01-01 | Read Build & Runtime | Commit==head, 1.6.0, TAURI_IPC_REAL, DISABLED | all match; Build ID `6b1d650d-16928d4` (`S01-01-identity.png`) | PASS |
| S01-02 | `Refresh Health` | RUNNING, real `--daemon`, UI PID == OS PID | IA `inst-98c1-18d5fc512696a524`, PID 39105, heartbeat 94 | PASS |
| S01-03 | `After cursor=0`, `Replay events` (limit 50) | rows render, cursors strictly increasing, next==last | **50 rows**, cursors `1…1645`, `next_cursor=1645`, table renders (`S01-03-replay-first.png`) | PASS |
| S01-04a | `Shutdown Daemon`, then 6 s idle (4 health polls) | STOPPED, no OS daemon, poll must not resurrect | STOPPED, `daemons=[]`, reason `shutdown_completed` | PASS |
| S01-04b | `Replay events` with `after=1645` | only cursors > n1, strictly increasing | 50 rows `1647…3265`; first row is the STOPPED transition (cursor 1647), next row the new instance's RUNNING | PASS |
| S01-05 | `Start / Reconnect Daemon`, `Replay events` with `after=3265` | IB ≠ IA, one daemon, rows > n2 | IB `inst-9b1f-b0cc1dcced093731` PID 39711; 42 rows `3266…4003` | PASS |
| S01-06 | Full sweep: replay from `0`, follow `next_cursor` until empty | every page > its after, strictly increasing, disjoint, terminates empty | 3 pages (50 / 50 / 42 rows, 142 events), `strict=True disjoint=True starts=True next_matches=True tail_empty=True`, `overlap=[]` (`S01-06-sweep-page2.png`, `S01-06-sweep-final.png`) | PASS |
| S01-07 | `after=999999`, `Replay events` | empty page, next echoes 999999 | `events=0 … next_cursor=999999`, 0 rows, no error | PASS |

## CLIENT-TASK-I1.1-006-02 — same event_id dedupe (AC-02) — **PASS** (6/6)

| Step | GUI action | Expected | Actual | Result |
|---|---|---|---|---|
| S02-01 | `Refresh Health` ×2 on one instance | both `duplicate`, identical event_id + cursor | `duplicate` / `evt-f9a7e1f4…73ff` / `4000` twice, instance `inst-9b1f…` | PASS |
| S02-02 | `after=3999` (just before EV1), `Replay events` | EV1 exactly once, N1 recorded | 3 rows, `EV1_rows=1` | PASS |
| S02-03 | `Refresh Health` ×2 more | still duplicate, same EV1/cursor | identical tuple `(duplicate, evt-f9a7e1f4…73ff, 4000)` twice | PASS |
| S02-04 | same `after=3999`, `Replay events` again | row count did not grow, EV1 once | `N1=3 N2=3`, `identical_set=True`, `EV1_rows=1` — the rendered row count did not grow | PASS |
| S02-05 | `after=4000` (EV1 cursor) | EV1 absent after its own cursor | `EV1_rows=0`, cursors `[4001, 4003]` | PASS |
| S02-06 | Read the EV1 row | type `daemon.health.changed`, cursor == Last Append Cursor | row `{Cursor 4000, Event ID evt-f9a7e1f4…, Event Type daemon.health.changed, Correlation ID cid-18f08c58152c3000-3a0, Occurred At 2026-12-12T…}` | PASS |

Note: the first observation the GUI can ever show for a fresh instance is already `duplicate` —
the client's own post-start `system.getStatus` inserts the transition before the page settles
(same behaviour as the previous round, previously scored as a step-level FAIL there). Here the
scenario is scored on its stated criterion (two observations of the same state ⇒ `duplicate`
with identical `event_id`/cursor and a non-growing row count), which holds.

## CLIENT-TASK-I1.1-006-03 — outbox recoverable, unknown action not re-sent (AC-03) — **PASS** (11/11)

| Step | GUI action | Expected | Actual | Result |
|---|---|---|---|---|
| S03-01 | `Refresh Health`; read the enqueue-time outbox rows | RUNNING, ≥1 row `processing / 0 / lease yes` | IA `inst-9db8-cfcf2db73df1a3f`, c0=4275; two rows `obx-evt-4979f2…`, `obx-evt-06b521…` at `processing / 0 / yes` (`S03-01-enqueued.png`) | PASS |
| S03-02 | `Replay events` with `after=4275` | empty tail page, no error | `events=0 … next_cursor=4275` | PASS |
| S03-03 | `Shutdown Daemon` (real graceful stop) | STOPPED, no OS daemon, rows stay leased by the dead instance | STOPPED, `daemons=[]`, publication `stopped: true`, instance `inst-9db8…` (`S03-03-stopped.png`) | PASS |
| S03-04 | `Start / Reconnect Daemon` | IB ≠ IA, IA's leased rows become `dispatch_unknown` | IB `inst-9fa3-7d703f0cad492861`; both rows `dispatch_unknown / 1 / no / —`; daemon log `outbox.recovery … reclaimed=3 instance_id=inst-9fa3…` (`S03-04-recovered.png`) | PASS |
| S03-05 | `Refresh Health` ×2 | tuple stable at `dispatch_unknown / 1 / no / —` | both tuples identical | PASS |
| S03-06 | `Replay events` from c0 | exactly one `outbox.dispatch.unknown` per outbox_id, payload complete | `obx-4979f2…`→cursor 4448, `obx-06b521…`→cursor 4446, each exactly 1, `reason=action_not_registered`, payload `outbox_id`/`idempotency_key`/`reason` present (`S03-06-unknown-events.png`) | PASS |
| S03-07 | `Refresh Health` ×3 | state/attempts unchanged | all tuples `(dispatch_unknown, 1)` on every tick | PASS |
| S03-08 | `Replay events` with `after=4450` | no second unknown event for the same ids | `later=[]`, page `events=1` (a different row's event) | PASS |
| S03-09 | `Start / Reconnect`, then **`kill -9`** the fresh daemon (`inst-a051-79270e5b0394bdbe`, pid 41041) | abnormal death, client reports DISCONNECTED, no OS daemon | `state=DISCONNECTED`, `daemons=[]`, killed instance visible in publication with `heartbeat_seq: 0` | PASS |
| S03-10 | `Start / Reconnect Daemon` | IC ≠ killed instance; the killed instance's rows recover | IC `inst-a061-4e0d91c46afa80b4`; `obx-ca40497b…`, `obx-542f0865…` → `dispatch_unknown / 1 / no / —`; daemon log `reclaimed=2 instance_id=inst-a061…` (`S03-10-crash-recovered.png`) | PASS |
| S03-11 | `Replay events` from c0 + `Refresh Health` ×2 | exactly one unknown event per recovered id, stable terminal state | one each (cursors 4536, 4534), stable `(dispatch_unknown, 1)` | PASS |

`attempts=1` everywhere, `lease_owner_present=no`, `delivered_at=—`, and no row ever returns to a
retryable state — the unknown action is **not** re-sent (no second `outbox.dispatch.unknown` for
any outbox id, verified twice, also across the SIGKILL pass).

Observation worth stating: a `STOPPED` `system.getStatus` carries **no** outbox projection
(`Outbox Rows 0`), so the leased rows can only be read before the shutdown and after the restart.
That matches the frozen read order and is not scored as a defect.

## The earlier "daemon auto-restarted ~5 s after shutdown" — explained, not a defect

It was neither a timer nor a supervisor side effect of the health poll; it was the operator's own
`Replay events` click. The client's `event.replay` path may start a real daemon when the runtime
state is `no_runtime_file | shutdown_completed | heartbeat_stale` (`src-tauri/desktop/src/lib.rs`
`replay_may_start_daemon`), which is exactly the LOW residual **L2** already documented in
`tests/evidence/TASK-I1.1-006/security/SEC-I1.1-006-20261212.md:37`.

Evidence at this head:

- Client log records each such click: `[maestro-desktop] command=event.replay
  outcome=starting_daemon correlation_id=… reason=shutdown_completed` immediately followed by
  `outcome=ok_after_start` (`logs/client-stdout.sanitized.log:24,28` and four more pairs at
  756/760, 3258/3262, 4372/4376, 5681/5685) — one pair per replay-after-shutdown, no pair without
  a `Replay events` action.
- The health poll alone never resurrects it: S01-04a waited 6 s (four `1500 ms`
  `HEALTH_POLL_INTERVAL_MS` ticks, `src/src/app/App.tsx:49,477-479`) after the GUI shutdown and
  the state stayed `STOPPED` with `daemons=[]`, reason `shutdown_completed`.
- Therefore "shutdown then replay ⇒ new instance within ~5 s" is the same L2 spawn seen from the
  outside; S01-04b uses it deliberately and shows the STOPPED transition (cursor 1647) followed
  by the spawned instance's RUNNING transition in one page.

## Non-blocking residuals

1. **First-paint partial render of `Dev / Diagnostics` (unexplained root cause).** On both fresh
   launches of this head the first paint settled on the shell plus `State Matrix`/`StatusPanel`
   only — the AX tree and the window showed nothing below it (`screenshots/P00-first-paint-partial.png`,
   `P00-first-paint-fullscreen-partial.png`, `P00-first-paint-after-scroll.png`; the page did not
   scroll, so the DOM really was short, and only one `system.getStatus` was logged). Re-entering
   the route with the sidebar (`运行队列` → `Dev / Diagnostics`, two real `AXPress` actions)
   rebuilt the full page (`531`-line AX dump) and it then behaved normally for the rest of the
   session. I could not attribute it (renderer vs WKWebView first-layout) without instrumenting
   the webview, which is outside a GUI-only gate. It does not affect any frozen criterion —
   `scripts/gx006.py:ensure_page()` performs the same route re-entry before each scenario so every
   recorded step ran on a fully rendered page — but it is a real usability anomaly at this head
   and is reported rather than hidden.
2. **L2 semantics** (`event.replay` may start a daemon): pre-existing, documented, exploited
   deliberately by scenario 03. Not a defect for this gate; recommend making the "read-only but
   may spawn" semantics explicit in 1.7.0.
3. **Verifier host constraint** (kept out of the verdict): numeric entry only possible through
   clipboard + the app's own Edit menu; keystrokes/`CGEventPost` remain TCC-blocked. All
   parameter changes were still verified through the rendered `first_cursor`/`last_cursor`/
   `next_cursor`, and no scenario step was skipped or marked not-applicable.

For completeness, four earlier passes of this round were superseded by verifier-side criterion
bugs only — no client behaviour differed, and no superseded record is counted in the 25/25:
(1) the paging step demanded a non-empty page after an already exhausted tail cursor;
(2) the stopped-state assertion read the wrong publication path (`daemon.json` instead of
`runtime/daemon.json`); (3) the "not re-sent" check paged from the *first* unknown-event cursor
instead of the last, so a sibling row's event legitimately appeared; (4) the SIGKILL sub-pass
killed the daemon before it had published a runtime record, so no per-instance row existed to
recover — fixed by waiting for the publication record and then killing. The authoritative run
reported above is the last pass; its S03 block was re-executed after S01/S02 in the same session.
Records are kept under `logs/superseded-attempt*-scenario-steps.ndjson`, `logs/superseded*/` and
`screenshots/superseded/`.

## Sanitized logs / artifacts (all under `tests/evidence/TASK-I1.1-006/verifier/round-20261212-final/`)

- Report/session: `SUMMARY.md`, `tester-session-id.txt`, `logs/session-start-utc.txt`,
  `logs/session-end-utc.txt`, `logs/tested-commit.txt`, `logs/actions.log` (675 AX actions with
  UTC stamps), `logs/scenario-steps.ndjson` (25 authoritative step records).
- Logs: `logs/client-stdout.raw.log` (7,537 lines, raw), `logs/client-stdout.sanitized.log`
  (7,537 lines after sanitizing), `logs/client-stderr.sanitized.log` (0 bytes),
  `logs/daemon-stdout.sanitized.log` (6,238 `[maestro-daemon]` lines incl. every
  `outbox.recovery`, `event=started`, `outbox.dispatch`, `event.replay` line cited above).
- Security: `logs/secret-scan.json` — 247 files, `total_hits=0`, `absolute_paths_left=0`,
  `verdict=PASS` (runtime token replaced by `[REDACTED]`; home paths rewritten to `$HOME`).
- Build identity: `logs/frontend-build.log`, `logs/build-exact-head.log`, `logs/build-identity.txt`.
- GUI snapshots: `logs/snapshot-*.json` — full AX field dumps (kv lists, both tables, raw
  `event.replay` JSON, publication record) for every step.
- Process tables: `logs/proctable-final.json`; per-step `os_daemon_processes` in every snapshot.
- Screenshots whose numbers matter: `S01-01-identity`, `S01-03-replay-first`, `S01-04a-stopped`,
  `S01-04b-replay-after-stop`, `S01-05-replay-after-restart`, `S01-06-sweep-page2`,
  `S01-06-sweep-final`, `S01-07-empty-page`, `S02-01-two-observations`, `S02-02-replay`,
  `S02-04-replay-again`, `S02-05-after-e1`, `S02-06-row-identity`, `S03-01-enqueued`,
  `S03-03-stopped`, `S03-04-recovered`, `S03-06-unknown-events`, `S03-07-unchanged`,
  `S03-09-killed`, `S03-10-crash-recovered`, `S03-11-crash-stable` (all `.png`, window-cropped).
- Reproducible driver: `scripts/axgui.swift` (AX read/press/menu/focus/scroll-to-value),
  `scripts/gx006.py` (GUI driver + clipboard/menu text entry + `ensure_page`), `scripts/run01.py`,
  `scripts/run02.py`, `scripts/run03.py`, `scripts/launch_client.py`,
  `scripts/sanitize_and_scan.py`.

## Integrity

Read-only with respect to the product: no file outside this evidence directory was created or
modified, `git status --short` lists only the five untracked evidence directories that already
existed, `git rev-parse HEAD` is `16928d44fa1ecdaa31294efe1fc49bae2feac74c`, nothing was
committed, merged or pushed. All builds were made in this worktree from this head.
