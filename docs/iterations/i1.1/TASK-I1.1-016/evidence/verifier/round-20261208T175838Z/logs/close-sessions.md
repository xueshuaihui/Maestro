# Client session close timeline (verifier record)

`scripts/close_client.py` always writes `process/close-session.json`, so each close overwrote the previous file. The table
below is the verifier's record of the four real close-button clicks observed during this round; the surviving
`process/close-session.json` is the **final** close (client 5700 / daemon 4176). Every close was a real mouse click on the
window's title-bar close button, followed by a bounded wait for both `maestro-desktop.exe` processes (client + `--daemon`
child) to disappear.

| Session | Client PID | Daemon PID | Close observed at (UTC) | Orphan daemon | Evidence |
| --- | --- | --- | --- | --- | --- |
| S01 + first S02 attempt | 26864 | 17296 | 2026-12-08T18:15:57Z | no | `run-metadata.json` → sessions[0]; `process/S01-final.json` (both alive before close) |
| S02 restart + S03 | 14508 | 14412 | 2026-12-08T18:19:36Z | no | `run-metadata.json` → sessions[1]; `process/S02-restart-process.json`, `process/S02-restart-after-start.json` |
| 005-01 + first 005-02 leg | 25152 | 21552 | 2026-12-08T18:21:21Z | no | `run-metadata.json` → sessions[2]; `process/B01-final.json` |
| 005-02 restart (final) | 5700 | 4176 | 2026-12-08T18:22:34Z | no | `process/close-session.json`; `run-metadata.json` → sessions[3] |

After the final close a clean process check (`Get-Process maestro-desktop`) returned **NONE**, and no
`msedgewebview2.exe` child carrying the app's command line remained. Nothing was uninstalled; the app remains installed at
`C:\Users\xuesh\AppData\Local\Programs\Maestro Desktop Client\maestro-desktop.exe`
(sha256 `13B4EBCE092CB7C202A74B9FBC3B7406C996A544B1D4D06133331D42837061E8`).
