# Releasing

`mesh-llm plugins install Mesh-LLM/ds4-plugin` installs the archive for your platform
from the latest GitHub release, with a `.sha256` file alongside each archive.

- `ds4-plugin-<target>.tar.gz` bundles the engine on `aarch64-apple-darwin`,
  `x86_64-unknown-linux-gnu`, and `aarch64-unknown-linux-gnu`.
- `ds4-plugin-<target>.zip` contains the connector on `x86_64-pc-windows-msvc`
  and `aarch64-pc-windows-msvc`.

Merging a PR prepares the source. A version tag builds and ships the archives.

1. PR bumping `version` in `Cargo.toml` and `plugin.toml` (and `Cargo.lock`,
   via `cargo check`). Merge it.
2. Tag the merge commit and push the tag:
   ```sh
   git tag v0.3.0 <merge-sha> && git push origin v0.3.0
   ```
   `.github/workflows/release.yml` (also run as a no-publish dry run on PRs that touch packaging) checks the tag matches the version, builds
   the plugin on all five targets, bundles the upstream `ds4-server` on macOS
   and Linux, smoke-tests the archives, and publishes them to the release.
3. Check: `mesh-llm plugins install Mesh-LLM/ds4-plugin` in a clean `HOME`
   reports the new version.

Users update by re-running the same install command. To bump upstream ds4,
change `revision=` in `scripts/package-native.sh`.

For a manual build, run `just package-macos /path/to/ds4` or
`just package-linux /path/to/ds4` on each target, using a clean DwarfStar
checkout at the pinned revision. Collect each archive and checksum before
creating the release.

On a native Windows runner, run `python scripts/package-windows.py <target>`
using the Rust toolchain for that architecture.
