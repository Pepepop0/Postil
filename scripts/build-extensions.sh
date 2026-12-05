#!/usr/bin/env bash
# Builds the bundled extensions to wasm and installs them under the Postil extensions dir.
set -euo pipefail

command -v cargo >/dev/null 2>&1 || PATH="$HOME/.cargo/bin:$PATH"

repo="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
root="${POSTIL_HOME:-${XDG_DATA_HOME:-$HOME/.local/share}/postil}"
ids=(notes jira gitlab)

cd "$repo"
cargo build --release --target wasm32-wasip2 -p notes -p jira -p gitlab --target-dir target/wasm

for id in "${ids[@]}"; do
  dest="$root/extensions/$id"
  mkdir -p "$dest"
  cp "target/wasm/wasm32-wasip2/release/$id.wasm" "$dest/$id.wasm"
  cp "extensions/$id/manifest.toml" "$dest/manifest.toml"
  [ -e "$dest/config.toml" ] || cp "extensions/$id/config.example.toml" "$dest/config.toml"
done
echo "installed ${ids[*]} into $root/extensions"
