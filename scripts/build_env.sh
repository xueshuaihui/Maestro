#!/usr/bin/env bash
# build_env.sh - unified compile environment for Maestro workstations (PROC-001 P-011).
#
# All workstations share one CARGO_TARGET_DIR so cargo's file lock serializes
# builds and reuses incremental artifacts (PROC-001 §3.7 T7). pnpm uses its
# global store via `pnpm store path`; no per-worktree store is ever configured.
# No network access, no side effects unless --ensure is given.
set -euo pipefail

usage() {
  cat <<'EOF'
Usage: bash scripts/build_env.sh [OPTIONS]

Output/export unified compile environment variables so multiple workstations
serialize builds and reuse incremental artifacts. No network access.

Options:
  --check       Print current config and validate CARGO_TARGET_DIR path/writability.
  --export      Print shell-eval-able: export CARGO_TARGET_DIR=...
  --print       Print only the CARGO_TARGET_DIR value.
  --ensure      Optionally create CARGO_TARGET_DIR (default: never create).
  -h, --help    Show this help.

Environment:
  MAESTRO_CARGO_TARGET_DIR   Override the default "$HOME/maestro-target".

pnpm store policy: global store via `pnpm store path`; never a per-worktree store.

Exit codes: 0 OK; 2 argument error; 3 environment error (bad/unwritable path).
EOF
}

die() { printf 'build_env.sh: %s\n' "$2" >&2; exit "$1"; }
die_arg() { die 2 "$1"; }
die_env() { die 3 "$1"; }

mode=""
ensure_flag=0
mode_count=0

for arg in "$@"; do
  case "$arg" in
    --check)   mode="check";   mode_count=$((mode_count + 1)) ;;
    --export)  mode="export";  mode_count=$((mode_count + 1)) ;;
    --print)   mode="print";   mode_count=$((mode_count + 1)) ;;
    --ensure)  ensure_flag=1 ;;
    -h|--help) mode="help";    mode_count=$((mode_count + 1)) ;;
    *) die_arg "unknown argument: $arg (try --help)" ;;
  esac
done

if (( mode_count > 1 )); then
  die_arg "only one of --check/--export/--print/--help may be used at a time"
fi

if [[ -z "$mode" ]]; then
  usage
  exit 0
fi

[[ -n "${HOME:-}" ]] || die_env "HOME is not set"

target_dir() {
  if [[ -n "${MAESTRO_CARGO_TARGET_DIR:-}" ]]; then
    printf '%s\n' "$MAESTRO_CARGO_TARGET_DIR"
  else
    printf '%s\n' "${HOME}/maestro-target"
  fi
}

# Path must be absolute and its nearest existing ancestor must be a writable dir.
# This validates writability without creating anything (idempotent, side-effect free).
validate_target() {
  local dir="$1"
  [[ -n "$dir" ]] || die_env "empty CARGO_TARGET_DIR"
  case "$dir" in
    /*) ;;
    *) die_env "CARGO_TARGET_DIR must be an absolute path: $dir" ;;
  esac
  local probe="$dir"
  while [[ ! -e "$probe" && "$probe" != "/" ]]; do
    probe="$(dirname "$probe")"
  done
  [[ -d "$probe" ]] || die_env "no existing ancestor directory for: $dir"
  [[ -w "$probe" ]] || die_env "directory not writable: $probe"
}

pnpm_store() {
  if command -v pnpm >/dev/null 2>&1; then
    local store
    store="$(pnpm store path 2>/dev/null | head -n 1 || true)"
    if [[ -n "$store" ]]; then
      printf '%s\n' "$store"
    else
      printf 'unavailable (pnpm store path returned nothing)\n'
    fi
  else
    printf 'unavailable (pnpm not installed)\n'
  fi
}

dir="$(target_dir)"

if (( ensure_flag )); then
  validate_target "$dir"
  mkdir -p -- "$dir"
fi

case "$mode" in
  print)
    printf '%s\n' "$dir"
    ;;
  export)
    printf 'export CARGO_TARGET_DIR=%q\n' "$dir"
    ;;
  check)
    validate_target "$dir"
    printf 'build_env.sh: unified compile environment (PROC-001 P-011)\n'
    printf 'CARGO_TARGET_DIR=%s\n' "$dir"
    printf 'PNPM_STORE=%s\n' "$(pnpm_store)"
    printf 'PNPM_STORE_POLICY=global (no per-worktree store)\n'
    if [[ -d "$dir" ]]; then
      printf 'TARGET_DIR_STATE=exists\n'
    else
      printf 'TARGET_DIR_STATE=absent (created on first build; nearest writable ancestor confirmed)\n'
    fi
    ;;
  help)
    usage
    ;;
esac
