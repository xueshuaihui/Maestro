#!/bin/bash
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

/usr/bin/ditto "$SRC" "$DEST"

# Keep the ad-hoc signature valid after the copy (no Developer ID on this host).
/usr/bin/codesign --force --deep --sign - "$DEST" >/dev/null 2>&1 || {
  echo "install.sh: warning — codesign --sign - failed; Gatekeeper behaviour may differ" >&2
}

EXECUTABLE="$("$PLIST_BUDDY" -c 'Print :CFBundleExecutable' "$DEST/Contents/Info.plist")"
BIN="$DEST/Contents/MacOS/$EXECUTABLE"

echo "installed: $DEST"
echo "bundle_id: $BUNDLE_ID"
echo "executable: $BIN"
echo "codesign: $(/usr/bin/codesign -dv --verbose=2 "$DEST" 2>&1 | grep -E 'Signature|Identifier' | tr '\n' ' ')"
echo "sha256(binary): $(/usr/sbin/shasum -a 256 "$BIN" | awk '{print $1}')"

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
