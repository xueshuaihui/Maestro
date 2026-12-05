#!/bin/bash
# Remove the Maestro Spike Harness I0.1-001.app from ~/Applications.
# Only an app whose bundle id matches this spike is ever deleted.
# Usage: uninstall.sh [--purge-data]
set -euo pipefail

APP_NAME="Maestro Spike Harness I0.1-001.app"
BUNDLE_ID="com.maestro.spike.i0.1-001"
DEST="$HOME/Applications/$APP_NAME"
DATA_DIR="$HOME/Library/Application Support/$BUNDLE_ID"
PLIST_BUDDY="/usr/libexec/PlistBuddy"

if [ -d "$DEST" ]; then
  DEST_ID="$("$PLIST_BUDDY" -c 'Print :CFBundleIdentifier' "$DEST/Contents/Info.plist" 2>/dev/null || true)"
  if [ "$DEST_ID" = "$BUNDLE_ID" ]; then
    rm -rf "$DEST"
    echo "removed: $DEST"
  else
    echo "refusing to remove $DEST — bundle id '${DEST_ID:-<missing>}' != $BUNDLE_ID" >&2
    exit 1
  fi
else
  echo "not installed: $DEST"
fi

if [ "${1:-}" = "--purge-data" ]; then
  rm -rf "$DATA_DIR"
  echo "removed: $DATA_DIR"
else
  echo "kept evidence data: $DATA_DIR (pass --purge-data to delete)"
fi

if [ -d "/Applications/Maestro.app" ]; then
  echo "production app untouched: $(ls -ld /Applications/Maestro.app)"
fi
