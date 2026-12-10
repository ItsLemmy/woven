#!/bin/bash
# Puts Chromium's siso (a ninja-compatible builder; engine/tree.sh's engine_build uses it when it's on
# PATH) in DIR, from Chrome infra's package server. It never fails a build: siso is only a speedup, so
# any problem is a warning and the build goes on with ninja.
#
#   engine-siso.sh PLATFORM DIR     PLATFORM is linux-amd64 or mac-arm64
#
# ENGINE_SISO_VERSION is the CIPD version (default latest; pin a tag or instance id to stop it moving),
# ENGINE_SISO_URL replaces the whole download URL (the tests give it a file:// one).
#
# Written for the Mac's bash 3.2.
set -uo pipefail

[ $# -eq 2 ] || { echo "usage: engine-siso.sh <linux-amd64|mac-arm64> <dir>" >&2 && exit 2; }
platform=$1 dir=$2
case $platform in linux-amd64 | mac-arm64) ;; *) echo "engine-siso: no siso for $platform" >&2 && exit 2 ;; esac

warn() { echo "::warning::engine-siso: $*; the build uses ninja" >&2; }

url=${ENGINE_SISO_URL:-https://chrome-infra-packages.appspot.com/dl/build/siso/$platform/+/${ENGINE_SISO_VERSION:-latest}}
tmp=$(mktemp -d) || exit 0
trap 'rm -rf "$tmp"' EXIT
mkdir -p "$dir" || { warn "can't make $dir"; exit 0; }
curl -fsSL --retry 3 -o "$tmp/siso.zip" "$url" || { warn "couldn't download $url"; exit 0; }
unzip -q -o "$tmp/siso.zip" -d "$tmp/out" 2>/dev/null || { warn "the download isn't a zip"; exit 0; }
[ -f "$tmp/out/siso" ] || { warn "the package has no siso binary"; exit 0; }
cp "$tmp/out/siso" "$dir/siso.part" && chmod +x "$dir/siso.part" && mv "$dir/siso.part" "$dir/siso" ||
  { warn "couldn't install into $dir"; exit 0; }
# A binary that won't start (wrong platform, blocked) is no better than none.
"$dir/siso" version >/dev/null 2>&1 || "$dir/siso" --help >/dev/null 2>&1 ||
  { rm -f "$dir/siso"; warn "the downloaded siso doesn't run"; exit 0; }
echo "$dir"
