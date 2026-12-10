# Host launch history — `round-20261209T134557Z`

## Host-launch failures (not product failures)

Two clean attempts used the verbatim recipe: `launch.cmd` + `forward.cmd` copied from the committed
round-1 scripts with only the worktree/round path substituted, launched from Git Bash as
`cmd //c start "" "<round>\scripts\forward.cmd"` at **14:43:27Z** and **14:45:10Z**.
Neither attempt created a `maestro-desktop.exe` process, an app WebView2 `--type=renderer`,
or a `Tauri Window`; `logs/client-stdout.log` stayed empty. The process census is preserved in
`process/pre-launch-current.json` (287 processes; no app processes). These are recorded as
host-launch failures and are **not** evidence about the client under test.

A marker probe at **14:46:28Z** (`scripts/_probe-forward.cmd` → `_probe_explorer.cmd`) wrote
`logs/_probe-explorer.txt = PROBE_RAN`, proving that the `cmd start` → `explorer.exe` → `.cmd`
forwarding channel itself works on this host.

## Working launch channel

At **14:47:25Z** the same forwarding channel was used with a marked pair
(`scripts/_probe-forward2.cmd` → `scripts/_probe-launch.cmd`). It sets the same `EXE`, the same
round log path and the same `WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS=--remote-debugging-port=9222`;
only a marker line was added. This produced:

- `maestro-desktop.exe` PID 12092 and WebView2 `--type=renderer` PID 3888, both with the app profile;
- window class `Tauri Window`, title `Maestro Desktop Client`, HWND 1705618;
- after real navigation to Dev / Diagnostics, `uia/launch-health-navigated.json` reports
  `total_nodes=351`, `uia_text_item_count=229` (>100);
- UI Build & Runtime: Commit `36e7ea8709b672f01394f798d203f07ef3d4497c`, Contract `1.5.0`,
  Data Source `TAURI_IPC_REAL`, Mock `DISABLED`.

All later launches used this same `explorer.exe`-forwarded `.cmd` channel. No scenario evidence was
collected from a blank-window launch. The earlier blank-window screenshot
`screenshots/launch-00-blank.png` belongs to the pre-round direct-launch failure and is retained
only as a record of the host issue.
