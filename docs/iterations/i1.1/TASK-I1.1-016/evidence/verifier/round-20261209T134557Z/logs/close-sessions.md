# Graceful close timeline (real title-bar close button)

| Session | Client PID | Daemon PID | Daemon instance | Started (UTC) | Closed (UTC) | Orphan daemon |
| --- | --- | --- | --- | --- | --- | --- |
| 016-01 + 016-02 first leg | 12092 | 16284 | inst-3f9c-ce742e1ac77d0d20 | 14:48:43Z | 14:56:08Z | no |
| 016-02 restart + 016-03 | 4340 | 19436 | inst-4bec-a724600243b40629 | 14:56:35Z | 14:59:12Z | no |
| 005-01 + 005-02 first leg | 28300 | 10188 | inst-27cc-ec5fd9f8a8677fd | 14:59:41Z | 15:03:14Z | no |
| 005-02 restart | 5672 | 14624 | inst-3920-7ee059898cd01ca8 | 15:03:34Z | 15:03:57Z | no |

All four closes were real mouse clicks on the `关闭` title-bar button via `close_client.py`.
The final `process/final-close.json` snapshot shows 0 `maestro-desktop.exe` processes and 0
WebView2 renderers using the app profile. `daemon.json` is `stopped: true` after the final close.
