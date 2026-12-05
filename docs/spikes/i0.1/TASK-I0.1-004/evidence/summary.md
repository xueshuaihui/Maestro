# TASK-I0.1-004 — ACP initialize negotiation evidence

## 1. Host repair (grounded)

The WorkBuddy.app-bundled CLI wrapper at
`/Applications/WorkBuddy.app/Contents/Resources/app.asar.unpacked/cli/bin/codebuddy`
ships only `dist/codebuddy-lite-wb.mjs`. Its dispatcher requires
`../dist/codebuddy` when no `CODEBUDDY_FORCE_*` flag is set, and
`../dist/codebuddy-headless` for `--acp`; neither file exists. With
`CODEBUDDY_FORCE_LITE_WB_BUNDLE=1` the lite-wb bundle loads but explicitly
refuses interactive TUI (`Interactive mode is unavailable: this process loaded
the headless bundle (no TUI)`), so `/login` is unreachable there.

Repair: official `codebuddy install latest` installed the full native build
`~/.local/bin/codebuddy` v2.189.0. `auth status` still reports
`Authentication required. Please use /login command to sign in to your
account`; no login was attempted and no credential is stored in this evidence
package. initialize negotiation itself works without a login and returns
`authMethods` as metadata only.

## 2. Real initialize negotiation

Both requests were sent over stdio NDJSON to `codebuddy --acp` with a minimal
environment and no prompt:

| requested | response protocolVersion | outcome |
|---|---|---|
| 1 | 1 | accepted |
| 2 | 1 | downgraded by host |

Response capabilities include `promptCapabilities.image`,
`promptCapabilities.embeddedContext`, `mcpCapabilities.http`,
`mcpCapabilities.sse`, `loadSession`, `delegateToolsSupport`,
`multitaskSupport`, `metaPromptSupport` as true; `mainAgentSupport`,
`toolModeSupport`, `codeModeSupport` as false. All are recorded as
`host_advertised` only. No capability is `host_verified` or `maestro_enabled`.

## 3. Honest gaps

- v1/v2 prompt lifecycle differences in `fixtures/*-prompt-semantics.json` are
  derived from `docs/06_CLI扫描与ACP适配器方案.md` §7, not from a live v2 host.
- ACP v2 was not negotiated; any v2-only behavior is untested.
- `TASK-I0.1-003` DSH Host Profile was absent; comparison deferred per D-6.
- client scenarios in `result.json` are `NOT_TESTED` until the independent
  verifier runs them in the real Harness GUI.

## 4. Independent client verification (D-15)

Run `VERIF004-20261205T181032Z`: an independent `client_operation_verifier` session set the spike root through the real Harness GUI, loaded `client-scenario.yaml`, and ran all three scenarios. Each result panel reported `HARNESS_OBSERVED — not a client PASS`; the verifier itself issued **PASS / PASS / PASS** and `VERIFIER VERDICT: PASS`.

- Evidence: `evidence/runs/VERIF004-20261205T181032Z/VERIFIER-REPORT.md`, `obs/result-01..03.txt`, `12 resized screenshots with sha256 manifest.
- Binary fingerprint `fe54cd5c…589458f`, verified head `12448fe5…5c5a960`, macOS 26.6.2 x86_64.
- Gaps: AX-emulated clicks, no screen recording, GUI `goto` failure followed by a cancelled accidental New Folder dialog, overlapping TextEdit windows compensated with read-only file-line checks.
