#!/usr/bin/env bash
# Build the TASK-I1.1-017 head (318ef595) as a Windows MSI with the MSVC toolchain.
set -u
ROUND="C:/Users/xuesh/.maestro/worktrees/w-client-017/docs/iterations/i1.1/TASK-I1.1-017/evidence/verifier/round-20261212T043038Z"
WT="C:/Users/xuesh/.maestro/worktrees/w-client-017"
LOG="$ROUND/logs/tauri-build.log"
export PATH="/c/Users/xuesh/.cargo/bin:$PATH"
export CARGO_TARGET_DIR="D:/maestro-build/client017"
export RUSTUP_TOOLCHAIN=stable-x86_64-pc-windows-msvc
cd "$WT" || exit 9
{
  echo "BUILD_START $(date -u +%Y-%m-%dT%H:%M:%SZ)"
  echo "BUILD_HEAD $(git rev-parse HEAD)"
  echo "BUILD_TOOLCHAIN $(rustup show active-toolchain)"
  echo "BUILD_CARGO_TARGET_DIR=$CARGO_TARGET_DIR"
} >> "$LOG"
pnpm install --frozen-lockfile --dir src >> "$LOG" 2>&1
echo "PNPM_INSTALL_EXIT=$?" >> "$LOG"
TAURI_APP_PATH='../src-tauri/desktop' pnpm --dir src exec tauri build >> "$LOG" 2>&1
RC=$?
echo "BUILD_EXIT=$RC at $(date -u +%Y-%m-%dT%H:%M:%SZ)" >> "$LOG"
echo "BUILD_EXIT=$RC"
exit $RC
