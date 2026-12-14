#!/usr/bin/env bash
# Resume the interrupted Tauri MSI build for TASK-I1.1-016 round-20261209T134557Z.
# Reuses the intact CARGO_TARGET_DIR cache at D:/maestro-build/client3 (release profile).
# Appends all output to the same round's tauri-build.log so the round has one build log.
set -u
ROUND="C:/Users/xuesh/.maestro/worktrees/w-client-016c/docs/iterations/i1.1/TASK-I1.1-016/evidence/verifier/round-20261209T134557Z"
WT="C:/Users/xuesh/.maestro/worktrees/w-client-016c"
LOG="$ROUND/logs/tauri-build.log"
# mingw64 bin MUST precede cargo: parking_lot_core's build script calls dlltool.exe.
# The first resume attempt omitted it and failed at `error calling dlltool 'dlltool.exe': program not found`.
export PATH="/c/msys64/mingw64/bin:/c/Users/xuesh/.cargo/bin:/c/Users/xuesh/.maestro/bin:$PATH"
cd "$WT" || exit 9
{
  echo "RESUME $(date -u +%Y-%m-%dT%H:%M:%SZ) attempt=2 reason=first-resume-failed-missing-dlltool-in-PATH (error calling dlltool 'dlltool.exe': program not found)"
  echo "RESUME command=TAURI_APP_PATH='../src-tauri/desktop' CARGO_TARGET_DIR='D:/maestro-build/client3' pnpm --dir src exec tauri build"
  echo "RESUME worktree_head=$(git rev-parse HEAD) cache=D:/maestro-build/client3/release PATH_prefix=C:/msys64/mingw64/bin"
} >> "$LOG"
TAURI_APP_PATH='../src-tauri/desktop' CARGO_TARGET_DIR='D:/maestro-build/client3' \
  pnpm --dir src exec tauri build >> "$LOG" 2>&1
RC=$?
echo "RESUME_EXIT=$RC at $(date -u +%Y-%m-%dT%H:%M:%SZ)" >> "$LOG"
echo "RESUME_EXIT=$RC"
exit $RC
