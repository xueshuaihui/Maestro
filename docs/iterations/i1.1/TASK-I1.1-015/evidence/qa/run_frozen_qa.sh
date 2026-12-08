#!/usr/bin/env bash
cd 'C:/Users/xuesh/.maestro/worktrees/maestro-i1.1-014' || exit 1
export PATH="$HOME/.cargo/bin:/c/msys64/mingw64/bin:$PATH"
Z="$(date -u +%Y%m%dT%H%M%SZ)"
LOG="docs/iterations/i1.1/TASK-I1.1-015/evidence/qa/commands-${Z}.log"
: > "$LOG"
{
  echo 'RAW COMMAND LOG — TASK-I1.1-015 FINAL G-AUTO/G-INT'
  echo "qa_id: QA-TASK-I1.1-015-${Z}"
  echo "reviewed_head_sha: $(git rev-parse HEAD)"
  echo "branch: $(git branch --show-current)"
  echo "run_at_utc: $(date -u +%Y-%m-%dT%H:%M:%SZ)"
  echo 'environment_setup: export PATH="$HOME/.cargo/bin:/c/msys64/mingw64/bin:$PATH"'
  echo "node: $(node --version); pnpm: $(pnpm --version); python: $(python --version 2>&1); rustc: $(rustc --version); cargo: $(cargo --version)"
  echo "platform: $(python -c 'import platform; print(platform.platform())')"
} >> "$LOG"
run() {
  label="$1"
  shift
  echo "===== [$label] START $(date -u +%Y-%m-%dT%H:%M:%SZ) COMMAND: $* =====" >> "$LOG"
  "$@" >> "$LOG" 2>&1
  rc=$?
  echo "EXIT_CODE[$label]: $rc" >> "$LOG"
  echo "===== [$label] END $(date -u +%Y-%m-%dT%H:%M:%SZ) =====" >> "$LOG"
  printf '%s exit=%s\n' "$label" "$rc"
}
run 01 pnpm --dir src install --frozen-lockfile
run 02 pnpm --dir src test
run 03 pnpm --dir src run typecheck
run 04 pnpm --dir src run lint
run 05 pnpm --dir src run build
run 06 cargo test --manifest-path src-tauri/desktop/Cargo.toml
run 07 python scripts/check_licenses.py
run 08 python tests/test_document_contracts.py
run 09 python tests/test_client_validation_contracts.py
run 10 python tests/test_task_readiness.py
run 11 python tests/test_doc_encoding.py
run 12 python tests/test_schema_invariants.py
run 13a git status --porcelain
run 13b git diff 3ef11ee..HEAD --stat -- src-tauri/desktop/Cargo.lock
run 13c git diff 3ef11ee..HEAD -- src-tauri/desktop/Cargo.lock
run 14 gh pr checks 65
echo "DONE_UTC: $(date -u +%Y-%m-%dT%H:%M:%SZ)" >> "$LOG"
printf 'LOG_FILE: %s\nZ: %s\n' "$LOG" "$Z"
