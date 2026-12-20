#!/bin/sh
# Installs Postil for the current user, without root and without touching anything else.
# The binary goes to <data>/postil/bin and the extensions to <data>/postil/extensions;
# an extension that is already installed keeps its config.toml.
set -eu

here="$(cd "$(dirname "$0")" && pwd)"
data="${XDG_DATA_HOME:-$HOME/.local/share}/postil"

mkdir -p "$data/bin" "$data/extensions"
install -m 755 "$here/postil" "$data/bin/postil"

for source in "$here"/extensions/*/; do
  id="$(basename "$source")"
  dest="$data/extensions/$id"
  mkdir -p "$dest"
  cp "$source/$id.wasm" "$source/manifest.toml" "$dest/"
  [ -e "$dest/config.toml" ] || cp "$source/config.toml" "$dest/config.toml"
done

echo "Installed in $data"
echo "Run: $data/bin/postil"
