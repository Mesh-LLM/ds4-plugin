#!/bin/bash
set -euo pipefail
archive=$(cd "$(dirname "$1")" && pwd)/$(basename "$1")
(cd "$(dirname "$archive")" && shasum -a 256 -c "$(basename "$archive").sha256")
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
python3 - "$archive" "$work" <<'PY'
import sys
import tarfile

with tarfile.open(sys.argv[1]) as archive:
    archive.extractall(sys.argv[2], filter="data")
PY
pkg="$work/ds4-plugin"
(
  cd "$pkg"
  shasum -a 256 -c RUNTIME.sha256
  grep -qx 'command = "ds4-plugin"' plugin.toml
  ./ds4-plugin serve --help >/dev/null
  ./runtime/ds4-server --help >/dev/null
  sh ./runtime/download_model.sh --help >/dev/null
)
