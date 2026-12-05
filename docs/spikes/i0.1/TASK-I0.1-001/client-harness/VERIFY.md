# Client Harness — VERIFY (TASK-I0.1-001)

This directory is the `entrypoint` of the real client operation gate
(`spikes/i0.1/TASK-I0.1-001/client-harness/`, see the task card and DOC-044 §9).
It contains the install/uninstall scripts and the human runbook pointer; the
Tauri project itself lives one level up so that the frozen card commands
(`pnpm --dir spikes/i0.1/TASK-I0.1-001 test|lint|typecheck`) run directly on it.

## Roles — read this before claiming a result

| Step | Who may perform it |
|---|---|
| `install.sh` self-check | implementer (not evidence) |
| `CLIENT-TASK-I0.1-001-01..04` | **independent `client_operation_verifier` only** |

The implementer running these steps produces `NOT_TESTED`, not `PASS`
(DOC-044 §7-8). The authoritative, step-by-step GUI script lives in
`../client-scenario.yaml`.

## Preconditions

- macOS 26.6.2 (25G83), x86_64. No Apple Silicon evidence is claimed.
- Rust toolchain with the rsproxy source replacement, because the default
  crates.io index is unreachable from this host:

  ```bash
  export CARGO_SOURCE_CRATES_IO_REPLACE_WITH=rsproxy-sparse
  export CARGO_SOURCE_RSPROXY_SPARSE_REGISTRY="sparse+https://rsproxy.cn/index/"
  ```

- The app is ad-hoc signed (`codesign -s -`), **not notarized and with the
  runtime flag** (`CodeDirectory v=20500 flags=0x10002(adhoc,runtime)`, identical
  on the build output and the installed bundle because the installer no longer
  re-signs), and `spctl -a -vvv -t exec` returns `rejected` (exit code 3). The
  first launch therefore **must** be allowed by hand
  (系统设置 → 隐私与安全性 → 仍要打开, or right-click → Open). Record the exact
  dialog text; never bypass it with `xattr -d com.apple.quarantine`.

## Install

```bash
cd <repo>/docs
pnpm --dir spikes/i0.1/TASK-I0.1-001 install
pnpm --dir spikes/i0.1/TASK-I0.1-001 icons   # generated, git-ignored (repo-wide UTF-8 rule)
bash spikes/i0.1/TASK-I0.1-001/client-harness/install.sh
```

The script prints the resolved `.app` path, the installed bundle's
`codesign -dvvv` flags line and `spctl` verdict, the bundle id
(`com.maestro.spike.i0.1-001`), the codesign summary, the binary SHA-256 and the
build fingerprint reported by the binary itself. Those are the values the
verifier compares against the app's status bar and About panel.

## Uninstall

```bash
bash spikes/i0.1/TASK-I0.1-001/client-harness/uninstall.sh            # keep evidence data
bash spikes/i0.1/TASK-I0.1-001/client-harness/uninstall.sh --purge-data
```

`/Applications/Maestro.app` (bundle id `com.maestro.desktop`) is never touched;
both scripts refuse to act on an app whose bundle id differs from this spike.
