#!/bin/bash
set -euo pipefail
# Maintainer build only; users receive the composed archive, not a compiler step.
root=$(cd "$(dirname "$0")/.." && pwd)
source_dir=$(cd "${1:?provide a clean pinned ds4 checkout}" && pwd)
revision=0aaea5a238fb41a35106a551e73c8409dfb751ac
[[ $(git -C "$source_dir" rev-parse HEAD) == "$revision" ]]
[[ -z $(git -C "$source_dir" status --porcelain) ]]

# Keep the binaries portable across CPUs within each target architecture.
case "$(uname -s):$(uname -m)" in
  Darwin:arm64)
    target=aarch64-apple-darwin
    backend=ds4-server
    native_cpu_flag=-mcpu=apple-m1
    ;;
  Linux:x86_64)
    target=x86_64-unknown-linux-gnu
    backend=cpu
    native_cpu_flag=-march=x86-64
    ;;
  Linux:aarch64)
    target=aarch64-unknown-linux-gnu
    backend=cpu
    native_cpu_flag=-march=armv8-a
    ;;
  *)
    echo "Unsupported package target: $(uname -s):$(uname -m)" >&2
    exit 1
    ;;
esac

cd "$root"
mkdir -p dist
stage=$(mktemp -d "$root/dist/package.XXXXXX")
trap 'rm -rf "$stage"; make -C "$source_dir" clean >/dev/null' EXIT
make -C "$source_dir" -j4 "$backend" NATIVE_CPU_FLAG="$native_cpu_flag" DEBUG_FLAGS=
cargo build --locked --release
mkdir -p "$stage/ds4/runtime"
cp target/release/ds4 plugin.toml README.md LICENSE "$stage/ds4/"
cp "$source_dir/ds4-server" "$stage/ds4/runtime/"
# Upstream downloader: plugin `serve --model NAME` runs it; no bespoke catalog.
cp "$source_dir/download_model.sh" "$stage/ds4/runtime/"
cp "$source_dir/LICENSE" "$stage/ds4/runtime/LICENSE"
printf '%s\n' "$revision" > "$stage/ds4/runtime/UPSTREAM_REVISION"
if [[ $target == aarch64-apple-darwin ]]; then
  cp -R "$source_dir/metal" "$stage/ds4/runtime/"
  codesign --force --sign - "$stage/ds4/ds4"
  codesign --force --sign - "$stage/ds4/runtime/ds4-server"
  codesign --verify --strict "$stage/ds4/ds4"
  codesign --verify --strict "$stage/ds4/runtime/ds4-server"
fi
"$stage/ds4/ds4" serve --help >/dev/null
sh "$stage/ds4/runtime/download_model.sh" --help >/dev/null
"$stage/ds4/runtime/ds4-server" --help >/dev/null
(cd "$stage/ds4" && find runtime -type f -exec shasum -a 256 {} \; > RUNTIME.sha256)
version=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)
archive="$root/dist/ds4-v$version-$target.tar.gz"
tar -czf "$archive" -C "$stage" ds4
(cd dist && shasum -a 256 "$(basename "$archive")" > "$(basename "$archive").sha256")
printf 'Release archive: %s\n' "$archive"

python3 scripts/github_package.py "$archive" "$root/dist/ds4-plugin-$target.tar.gz"
