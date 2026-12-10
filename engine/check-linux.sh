#!/bin/bash
set -euo pipefail
[ $# -eq 1 ] || { echo "usage: check-linux.sh <work directory>" >&2 && exit 2; }

src=$("$(dirname "$0")/linux/prepare.sh" "$1")
cd "$src"
export RUSTC_BOOTSTRAP=1
export RUSTFLAGS="${RUSTFLAGS:-} -Clink-args=-Wl,-z,origin -Clink-args=-Wl,-rpath,\$ORIGIN/../lib"
# Opt in with CCACHE_DIR: compiles go through ccache, so a CI runner that restores the directory skips what it built before.
if [ -n "${CCACHE_DIR:-}" ]; then
  command -v ccache >/dev/null || { echo "check-linux: CCACHE_DIR is set but ccache is missing" >&2; exit 1; }
  # ccache can't cache clang module compiles ("Could not use modules" was 80% of the calls), and a syntax check gains nothing from them.
  grep -q '^cc_wrapper' out/Default/args.gn || printf '%s\n' 'cc_wrapper="ccache"' 'use_clang_modules=false' >> out/Default/args.gn
  # The tree is checked out fresh on each runner: hash contents, not mtimes, and not the build directory.
  export CCACHE_BASEDIR=$src CCACHE_NOHASHDIR=1 CCACHE_COMPILERCHECK=content CCACHE_CPP2=yes
  export CCACHE_SLOPPINESS=${CCACHE_SLOPPINESS:-time_macros,include_file_mtime,include_file_ctime,pch_defines,modules}
  export CCACHE_COMPRESS=1 CCACHE_COMPRESSLEVEL=${CCACHE_COMPRESSLEVEL:-6} CCACHE_MAXSIZE=${CCACHE_MAXSIZE:-3.5G}
  ccache -z >/dev/null
  trap 'ccache -sv' EXIT
fi
out/Default/gn gen out/Default --root-target=//browser_core
objects=$(ninja -C out/Default -t targets all | sed -n 's#^\(obj/browser_core/[^:]*\.o\):.*#\1#p')
[ -n "$objects" ] || { echo "check-linux: the build has no objects for //browser_core" >&2; exit 1; }
# shellcheck disable=SC2086
ninja -C out/Default $objects
