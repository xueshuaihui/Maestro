# TASK-I0.1-004 — ACP v1/v2 negotiation probe

## Reproduce (machine A, macOS x86_64)

```bash
cd /Users/xuesh/www/Maestro/docs
cargo test --manifest-path spikes/i0.1/TASK-I0.1-004/Cargo.toml
cargo clippy --manifest-path spikes/i0.1/TASK-I0.1-004/Cargo.toml --all-targets -- -D warnings
cargo build --manifest-path spikes/i0.1/TASK-I0.1-004/Cargo.toml

# live initialize only (never sends prompt)
ACP_PROBE_HOST="$HOME/.local/bin/codebuddy" \
  spikes/i0.1/TASK-I0.1-004/target/debug/acp-probe --probe 1
ACP_PROBE_HOST="$HOME/.local/bin/codebuddy" \
  spikes/i0.1/TASK-I0.1-004/target/debug/acp-probe --probe 2

# deterministic evidence line used by the Harness adapter
spikes/i0.1/TASK-I0.1-004/target/debug/acp-probe --print-build-info
```

## Client verification

Open the I0.1 Harness from `spikes/i0.1/TASK-I0.1-001/client-harness/`, set the
spike root to `<repo>/docs/spikes/i0.1`, load
`spikes/i0.1/TASK-I0.1-004/client-scenario.yaml`, and have an **independent**
`client_operation_verifier` run scenarios 01–03. The Harness discovers this
task's `adapter.json` from the spike root; 001 source is untouched.

## Honesty notes

- The app-bundled lite-wb CLI cannot serve as the ACP host on this machine;
  the full CLI was installed to `~/.local/bin/codebuddy` via the official
  `codebuddy install latest` command.
- initialize only. No prompt/session capability was exercised, so every
  capability remains `host_advertised` with `host_verified=false` and
  `maestro_enabled=false`.
- A v2 request was downgraded to protocolVersion 1 by the real host; v2
  lifecycle fixtures are documentation-derived and not host-verified.
- `result.json` client scenarios stay `NOT_TESTED` until the independent
  verifier's real GUI run.
