#!/bin/bash
set -euo pipefail
[ $# -eq 1 ] || { echo "usage: build.sh <work directory>" >&2 && exit 2; }
out=$1/src/out/Default
. "$(dirname "$0")/../../tree.sh"
[ -f "$out/build.ninja" ] || (cd "$1/src" && out/Default/gn gen out/Default --fail-on-unused-args)
ninja -C "$out" build.ninja >/dev/null
sccache_build_env "$out/args.gn"
export PYTHON_CPU_COUNT=2
jobs=${BUILD_JOBS:-$(($(awk '/^MemTotal:/ { print $2 }' /proc/meminfo) / (3 << 20)))}
exec ninja -C "$out" -j "$jobs" chrome
