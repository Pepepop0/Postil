#!/usr/bin/env bash
# Assembles the release archive: the binary, the ready-made extensions and the licenses.
# Usage: package-release.sh <version> <binary> <wasm-dir> <out-dir>
#   <wasm-dir> holds the release `.wasm` files (target/wasm/wasm32-wasip2/release).
set -euo pipefail

[ "$#" -eq 4 ] || { echo "usage: $0 <version> <binary> <wasm-dir> <out-dir>" >&2; exit 2; }
version="$1"; binary="$2"; wasm_dir="$3"; out_dir="$4"

repo="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
ids=(notes tasks jira gitlab)
name="postil-${version}-linux-x86_64"
stage="$(mktemp -d)"
trap 'rm -rf "$stage"' EXIT
root="$stage/$name"

mkdir -p "$root/extensions" "$out_dir"
install -m 755 "$binary" "$root/postil"
for id in "${ids[@]}"; do
  install -d "$root/extensions/$id"
  install -m 644 "$wasm_dir/$id.wasm" "$root/extensions/$id/$id.wasm"
  install -m 644 "$repo/extensions/$id/manifest.toml" "$root/extensions/$id/manifest.toml"
  install -m 644 "$repo/extensions/$id/config.example.toml" "$root/extensions/$id/config.toml"
done
install -m 755 "$repo/scripts/release/install.sh" "$root/install.sh"
install -m 644 "$repo/LICENSE-MIT" "$repo/LICENSE-APACHE" "$root/"

tar -C "$stage" -czf "$out_dir/$name.tar.gz" "$name"
(cd "$out_dir" && sha256sum "$name.tar.gz" > "$name.tar.gz.sha256")
echo "$out_dir/$name.tar.gz"
