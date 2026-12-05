#!/bin/bash
# Platform guard added by TASK-I0.1-009: macOS logic below is copied verbatim
# from TASK-I0.1-001 and is deliberately NOT changed.
case "$(uname -s)" in
  MINGW*|MSYS*|CYGWIN*) echo "macOS-only installer — use install.ps1" >&2; exit 2 ;;
esac
# Install / refresh the Maestro Spike Harness I0.1-001.app into ~/Applications.
#
# Safety rules baked in (see docs/spikes/i0.1/TASK-I0.1-001/adr/):
#  - the bundle identifier MUST be com.maestro.spike.i0.1-001; the production
#    app /Applications/Maestro.app (com.maestro.desktop) is never touched;
#  - nothing is ever copied into /Applications;
#  - an existing destination is only replaced when its bundle id matches this
#    spike, so a mis-named app can never be deleted by accident.
set -euo pipefail

HERE="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
ROOT="$(cd "$HERE/.." && pwd)"
APP_NAME="Maestro Spike Harness I0.1-001.app"
BUNDLE_ID="com.maestro.spike.i0.1-001"
DEST_DIR="$HOME/Applications"
DEST="$DEST_DIR/$APP_NAME"
PLIST_BUDDY="/usr/libexec/PlistBuddy"

CANDIDATES=(
  "$ROOT/src-tauri/target/release/bundle/macos/$APP_NAME"
  "$ROOT/src-tauri/target/debug/bundle/macos/$APP_NAME"
)

SRC=""
for candidate in "${CANDIDATES[@]}"; do
  if [ -d "$candidate" ]; then SRC="$candidate"; break; fi
done

if [ -z "$SRC" ]; then
  cat >&2 <<EOF
install.sh: no built .app found. Expected one of:
  ${CANDIDATES[0]}
  ${CANDIDATES[1]}

Build it first (cargo needs the rsproxy source replacement on this machine):
  export CARGO_SOURCE_CRATES_IO_REPLACE_WITH=rsproxy-sparse
  export CARGO_SOURCE_RSPROXY_SPARSE_REGISTRY="sparse+https://rsproxy.cn/index/"
  cd "$ROOT" && pnpm build
EOF
  exit 1
fi

SRC_ID="$("$PLIST_BUDDY" -c 'Print :CFBundleIdentifier' "$SRC/Contents/Info.plist" 2>/dev/null || true)"
if [ "$SRC_ID" != "$BUNDLE_ID" ]; then
  echo "install.sh: refusing to install $SRC — CFBundleIdentifier is '${SRC_ID:-<missing>}', expected '$BUNDLE_ID'" >&2
  exit 1
fi

if [ ! -e "$DEST_DIR" ]; then
  mkdir -p "$DEST_DIR"
fi

if [ -e "$DEST" ]; then
  DEST_ID="$("$PLIST_BUDDY" -c 'Print :CFBundleIdentifier' "$DEST/Contents/Info.plist" 2>/dev/null || true)"
  if [ "$DEST_ID" != "$BUNDLE_ID" ]; then
    echo "install.sh: $DEST exists with bundle id '${DEST_ID:-<missing>}'; refusing to replace it" >&2
    exit 1
  fi
  echo "install.sh: refreshing existing $DEST"
  rm -rf "$DEST"
fi

# `ditto` copies the ad-hoc signature byte for byte (`cp -R` and most other
# copies can invalidate it). The copied bundle is deliberately NOT re-signed:
# `codesign --force --deep --sign -` rewrites the CodeDirectory
# (v=20500 -> v=20400) and strips the runtime flag (0x10002 -> 0x2), which would
# make the installed artifact differ from the one that was measured and built.
/usr/bin/ditto "$SRC" "$DEST"

EXECUTABLE="$("$PLIST_BUDDY" -c 'Print :CFBundleExecutable' "$DEST/Contents/Info.plist")"
BIN="$DEST/Contents/MacOS/$EXECUTABLE"
SRC_BIN="$SRC/Contents/MacOS/$EXECUTABLE"

# Signature and Gatekeeper state are measured on BOTH artifacts. They must be
# identical now that the copy preserves the signature; a divergence means the
# evidence would describe a different artifact than the one the verifier runs,
# so the installer fails instead of printing a misleading line.
signature_summary() {
  local out line version flags
  out="$(/usr/bin/codesign -dvvv "$1" 2>&1 || true)"
  line="$(printf '%s\n' "$out" | grep -E '^CodeDirectory ' | head -1)"
  if [ -z "$line" ]; then
    printf 'code_directory=<none> flags=<none>'
    return 0
  fi
  version="${line#CodeDirectory }"
  version="${version%% *}"
  flags="${line##*flags=}"
  flags="${flags%% *}"
  printf 'code_directory=%s flags=%s' "$version" "$flags"
}

SRC_SIG="$(signature_summary "$SRC")"
DEST_SIG="$(signature_summary "$DEST")"

echo "installed: $DEST"
echo "bundle_id: $BUNDLE_ID"
echo "executable: $BIN"
echo "sha256(binary, build output):    $(/usr/bin/shasum -a 256 "$SRC_BIN" | awk '{print $1}')"
echo "sha256(binary, installed bundle): $(/usr/bin/shasum -a 256 "$BIN" | awk '{print $1}')"
echo "signature(build output):     $SRC_SIG"
echo "signature(installed bundle): $DEST_SIG"

if [ "$SRC_SIG" != "$DEST_SIG" ]; then
  echo "install.sh: ERROR — the installed bundle's signature differs from the build output" >&2
  echo "  build output:     $SRC_SIG" >&2
  echo "  installed bundle: $DEST_SIG" >&2
  exit 1
fi

if [ "$(/usr/bin/shasum -a 256 "$SRC_BIN" | awk '{print $1}')" != "$(/usr/bin/shasum -a 256 "$BIN" | awk '{print $1}')" ]; then
  echo "install.sh: ERROR — the installed executable is not byte-identical to the build output" >&2
  exit 1
fi

# The full codesign output of the installed bundle, so the evidence can quote it.
CODESIGN_OUT="$(/usr/bin/codesign -dvvv "$DEST" 2>&1 || true)"
echo "codesign -dvvv (installed bundle):"
echo "$CODESIGN_OUT" | grep -E 'Identifier=|Format=|Signature=|TeamIdentifier=|Runtime Version|flags=|Sealed Resources' || echo "<no parsed lines>"
CODESIGN_FLAGS="$(echo "$CODESIGN_OUT" | grep -E '^CodeDirectory .*flags=' | head -1)"
echo "codesign_flags: ${CODESIGN_FLAGS:-<none>}"

# spctl lives in /usr/sbin on current macOS, /usr/bin on older ones.
SPCTL="$(command -v spctl 2>/dev/null || true)"
if [ -z "$SPCTL" ] && [ -x /usr/sbin/spctl ]; then SPCTL=/usr/sbin/spctl; fi
if [ -z "$SPCTL" ] && [ -x /usr/bin/spctl ]; then SPCTL=/usr/bin/spctl; fi

# Capture the status of the command that actually ran. (`set +e` around the
# call; `$?` is read immediately, never after an `if`/`fi` block.)
if [ -n "$SPCTL" ]; then
  set +e
  SPCTL_OUT="$("$SPCTL" -a -vvv -t exec "$DEST" 2>&1)"
  SPCTL_RC=$?
  set -e
else
  SPCTL_OUT="<spctl not found on this host>"
  SPCTL_RC=127
fi

echo "spctl -a -vvv -t exec (installed bundle) via ${SPCTL:-<none>}, exit=$SPCTL_RC:"
echo "${SPCTL_OUT:-<no output>}"
echo "spctl_verdict: $(echo "$SPCTL_OUT" | head -1)"

# Self-check (N-1): the printed exit code must match an independent re-run. A
# mismatch means the number above cannot be trusted, so fail loudly.
if [ -n "$SPCTL" ]; then
  set +e
  SPCTL_RECHECK_OUT="$("$SPCTL" -a -vvv -t exec "$DEST" 2>&1)"
  SPCTL_RECHECK_RC=$?
  set -e
  if [ "$SPCTL_RECHECK_RC" != "$SPCTL_RC" ]; then
    echo "install.sh: ERROR — printed spctl exit=$SPCTL_RC but a re-run returned $SPCTL_RECHECK_RC" >&2
    echo "  re-run output: ${SPCTL_RECHECK_OUT:-<no output>}" >&2
    exit 1
  fi
  echo "spctl_exit_code_recheck: $SPCTL_RECHECK_RC (matches the printed code)"
fi

echo "gatekeeper_first_launch_requirement: this bundle is ad-hoc signed and NOT notarized;"
echo "  Gatekeeper rejects it (see spctl_verdict above). The verifier must either"
echo "  系统设置 → 隐私与安全性 → 仍要打开, or right-click the app → 打开 → 打开."
echo "  No xattr/quarantine bypass is used anywhere in this repository."

# The build fingerprint is emitted by the built binary itself, which is also
# what the app displays in its status bar and About panel.
if [ -x "$BIN" ]; then
  FINGERPRINT="$("$BIN" --print-build-info 2>/dev/null || true)"
  if [ -n "$FINGERPRINT" ]; then
    echo "build_fingerprint:"
    echo "$FINGERPRINT"
  else
    echo "build_fingerprint: <binary did not answer --print-build-info>"
  fi
else
  echo "build_fingerprint: <executable not found>"
fi

echo "next: open \"$DEST\"   # or double-click in Finder"
