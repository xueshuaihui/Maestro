# SUPERSEDED — pre-fix client round (archival only)

This directory is a **byte-identical copy** of the client-operation verifier
round `round-20261208T175838Z` executed on
`e99a76e7da604012959697d3a6122d843e81dc85`.

That SHA was rejected by G-CR (`CR-I1.1-016-20261208T181057Z`, CHANGES_REQUESTED:
1 BLOCKER / 6 MAJOR). This directory is therefore a **pre-round superseded by the
post-fix round**. Its five scenario verdicts are preserved for provenance only and
must not be used as the G-CLIENT evidence for the current head SHA.

- `SUMMARY.md` and `run-metadata.json` (including `known_observations`) are kept
  verbatim; their caveat about `DB State NOT_CONFIGURED` and about daemon
  auto-start after relaunch describes the superseded build.
- The gate-owner ruling that accepts the relaunch/auto-start reading is recorded
  in `../../GATE-DECISIONS.md` (Decision D-1).
- The authoritative G-CLIENT round must be re-run on the new head SHA; old
  evidence on a superseded SHA is invalid per the plan's fix loop.
