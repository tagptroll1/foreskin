#!/bin/sh
# Installs the unpacked Foreskin folder with a menu entry, for the current user.
# PREFIX=/usr/local (as root) installs for everyone. `--uninstall` removes it.
# Settings, imported presets and saved graphs are never touched.
set -eu

here=$(cd -- "$(dirname -- "$0")" && pwd -P)
prefix=${PREFIX:-$HOME/.local}
case "$prefix" in
  /*) ;;
  *) prefix=$PWD/$prefix ;;
esac
# Not share/foreskin: below ~/.local that is where the user's own files live.
app=$prefix/lib/foreskin
bin=$prefix/bin/foreskin
desktop=$prefix/share/applications/foreskin.desktop
icon=$prefix/share/icons/hicolor/256x256/apps/foreskin.png

case "${1:-}" in
  '') ;;
  --uninstall)
    rm -rf "$app"
    rm -f "$bin" "$desktop" "$icon"
    echo "Foreskin removed from $prefix"
    exit 0
    ;;
  *)
    echo "usage: $0 [--uninstall]" >&2
    exit 2
    ;;
esac

# -ef also matches through symlinks; removing $app below would delete the source.
if [ "$here" -ef "$app" ]; then
  echo "Run install.sh from a freshly unpacked download, not from $app" >&2
  exit 1
fi

rm -rf "$app"
mkdir -p "$app" "$prefix/bin" "$prefix/share/applications"
cp -R "$here/." "$app/"
ln -sf "$app/foreskin" "$bin"

if [ -f "$here/foreskin.png" ]; then
  mkdir -p "$(dirname -- "$icon")"
  cp "$here/foreskin.png" "$icon"
fi

# Desktop Entry spec: inside the quoted Exec arg escape " ` $ \ with \, then the value's
# own string escaping doubles every \; a literal % is %%.
exec_bin=$(printf '%s' "$bin" | sed -e 's/[\\"`$]/\\&/g' -e 's/\\/\\\\/g' -e 's/%/%%/g')

cat >"$desktop" <<EOF
[Desktop Entry]
Type=Application
Name=Foreskin
GenericName=Factorio Production Planner
Comment=Factorio production flowchart planner
Exec="$exec_bin"
Icon=foreskin
Terminal=false
Categories=Game;StrategyGame;
StartupWMClass=Foreskin
EOF

echo "Foreskin installed: $bin"
