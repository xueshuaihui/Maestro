#!/bin/bash
# Thin wrapper: the installer lives with the client harness it installs.
# See client-harness/install.sh for the bundle-id guards and fingerprint output.
set -euo pipefail
HERE="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
exec "$HERE/../client-harness/install.sh" "$@"
