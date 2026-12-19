#!/usr/bin/env bash
# Builds the bundled extensions to wasm and installs them under the Postil extensions dir.
set -euo pipefail

command -v cargo >/dev/null 2>&1 || PATH="$HOME/.cargo/bin:$PATH"

# Resolve the install root against the caller's cwd before changing directory.
root="${POSTIL_HOME:-${XDG_DATA_HOME:-$HOME/.local/share}/postil}"
mkdir -p "$root"
root="$(cd "$root" && pwd)"
repo="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
ids=(notes jira gitlab tasks)

packages=()
for id in "${ids[@]}"; do packages+=(-p "$id"); done

cd "$repo"
cargo build --release --target wasm32-wasip2 "${packages[@]}" --target-dir target/wasm

mkdir -p "$root/extensions"
for id in "${ids[@]}"; do
  dest="$root/extensions/$id"
  staging="$(mktemp -d "$root/extensions/.$id.XXXXXX")"
  trap 'rm -rf "$staging"' EXIT
  cp "target/wasm/wasm32-wasip2/release/$id.wasm" "$staging/$id.wasm"
  cp "extensions/$id/manifest.toml" "$staging/manifest.toml"
  if [ -e "$dest/config.toml" ]; then
    cp "$dest/config.toml" "$staging/config.toml"
  else
    cp "extensions/$id/config.example.toml" "$staging/config.toml"
  fi
  # Swap the finished folder in; the old one is moved aside first so a failure never leaves a partial install.
  [ -d "$dest" ] && mv "$dest" "$staging/old"
  mv "$staging" "$dest"
  rm -rf "$dest/old"
  trap - EXIT
done
echo "installed ${ids[*]} into $root/extensions"
