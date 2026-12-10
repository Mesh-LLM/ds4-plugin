#!/bin/bash
set -euo pipefail
[[ $(uname -s) == Darwin && $(uname -m) == arm64 ]]
exec bash "$(dirname "$0")/package-native.sh" "$@"
