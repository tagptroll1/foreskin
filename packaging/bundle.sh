#!/usr/bin/env bash
# Usage: bundle.sh <linux|windows> <built binary> <destination folder>
# Lays out a shareable Foreskin folder: the binary with the bundled assets next to it.
set -euo pipefail

if [ "$#" -ne 3 ]; then
  echo "usage: $0 <linux|windows> <binary> <destination>" >&2
  exit 2
fi
os=$1
binary=$2
dest=$3
root=$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)

case "$os" in
  linux) name=foreskin ;;
  windows) name=foreskin.exe ;;
  *)
    echo "unknown system: $os" >&2
    exit 2
    ;;
esac

mkdir -p "$dest"
cp "$binary" "$dest/$name"
cp -R "$root/assets/." "$dest/"
cp "$root/LICENSE.md" "$root/README.md" "$dest/"
if [ "$os" = linux ]; then
  cp "$root/packaging/linux/install.sh" "$dest/"
  chmod +x "$dest/$name" "$dest/install.sh"
fi
