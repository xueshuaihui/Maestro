# Evidence directory — TASK-I1.1-012 (Windows installer packaging)

This directory collects the evidence produced for **TASK-I1.1-012 — 安装包 Smoke Test 与首启数据目录**
(authoritative title from `docs/tasks/tasks.yaml`; the card header in `docs/tasks/cards/` carries a known
copy-paste defect and is NOT authoritative). It lives under `tests/` (an 012 write scope).

## Expected structure

```
tests/evidence/TASK-I1.1-012/
├── README.md            # this file — what goes where
├── result.json          # implementer result contract (WP status, tests, msi hash, guards)
├── installer/           # build-installer.ps1 outputs: <msi>.sha256 sidecar, build log, HEAD sha
│                        #   (the .msi itself is git-ignored under target/; only its hash is recorded)
├── smoke/               # smoke-install.ps1 / smoke-uninstall.ps1 run logs (install.log, launch-report.txt)
└── verifier/            # RESERVED for the independent Client Operation Verifier (round-<ts>/)
```

Directories are created on demand by the scripts/verifiers; only `README.md` and `result.json`
are committed by the implementer. `result.json` is the machine-readable contract the orchestrator
consumes.

## Implementer-owned evidence (offline / headless)

- `result.json` — per-WP status, test commands + exit codes, the MSI path+SHA256 if a real build
  completed, guard results, and any `controller_actions_required`.
- The MSI is NOT committed (it is a build artifact under git-ignored `target/`); its identity is
  recorded as `path` + `sha256` + source `head_sha` in `result.json`.

## Independent real-client scenarios (NOT implementer self-tests)

Per `docs/44` and `client_validation.required=true`, the two frozen scenarios must be executed by an
independent **Client Operation Verifier** against a real installed client built from the PR Head SHA.
The implementer's smoke scripts are only repeatable drivers / auxiliary evidence — they never
substitute for G-CLIENT:

| Scenario | Acceptance | What the verifier must capture |
|---|---|---|
| `CLIENT-TASK-I1.1-012-01` | AC-01 | Clean-env silent install → launch main window (1280×800, "Maestro Desktop Client") → navigate to Dev/Diagnostics → real daemon attached (alive) → normal exit → uninstall → uninstaller entry gone. Screenshots/recording + sanitized logs + installer SHA256. |
| `CLIENT-TASK-I1.1-012-02` | AC-02 | First launch on a fresh profile → confirm `%LOCALAPPDATA%\local.maestro.desktop\` layout (`runtime\`, `maestro.db`, `backups\`, `migrations\`, `diagnostics\`) → trigger `db.backup` → file lands in `backups\` → confirm NO data in Roaming/ProgramData → sanitized logs carry `log_schema=maestro.log/1.6.0` + correlation, no token/secret. |

Verifier artifacts go under `verifier/round-<timestamp>/` with `tested_commit_sha` equal to the PR
head recorded in `result.json`. Any fix producing a new Head SHA invalidates prior evidence and the
full required matrix is re-run on the new SHA (TC-106).

## Machine / platform notes

- Primary OS: Windows 11 x64 (10.0.26200), dev-machine-b. macOS/Linux bundling is **NOT_TESTED**
  (no such host); it must be recorded NOT_TESTED, never PASS.
- Uninstall intentionally RETAINS the user data dir (retention policy tracked to TASK-I1.1-003),
  matching the TASK-I1.1-017 finding.
