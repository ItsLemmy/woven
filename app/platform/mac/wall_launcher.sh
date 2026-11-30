#!/bin/bash
set -euo pipefail
[ $# -eq 1 ] || { echo "usage: wall_launcher.sh <out>" >&2; exit 2; }
here=$(cd "$(dirname "$0")" && pwd)
target=${MACOSX_DEPLOYMENT_TARGET:-15.0}
cache=${XDG_CACHE_HOME:-$HOME/.cache}/ilo-tools
key=$({ cat "$here/wall_launcher.c" "$0"; echo "$target"; cc --version; } | shasum -a 256)
built=$cache/wall-launcher-${key%% *}
if [ ! -x "$built" ]; then
  mkdir -p "$cache"
  work=$(mktemp -d "$cache/build.XXXXXX")
  trap 'rm -rf "$work"' EXIT
  cc -std=c11 -O2 -Wall -Wextra -Werror -fno-builtin -fstack-protector-strong \
    -D_FORTIFY_SOURCE=2 -mmacosx-version-min="$target" \
    -o "$work/wall-launcher" "$here/wall_launcher.c"
  mv -f "$work/wall-launcher" "$built"
fi
if ! cmp -s "$built" "$1"; then
  mkdir -p "$(dirname "$1")"
  cp "$built" "$1.tmp.$$"
  mv -f "$1.tmp.$$" "$1"
fi
