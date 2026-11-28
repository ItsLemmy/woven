#!/bin/bash
# Whether a night's engine build has anything to build (#871). It compares this commit's engine
# inputs with those of the engine-<os> release built from its history, in the repository
# engine/prebuilt.ini names, the one engine/fetch.sh would download. It exits 3 when they're the
# same, so the night builds nothing, and 0 when they differ, when there's no such release or its
# package isn't uploaded, or when it can't tell: a night it can't read builds.
# The inputs are each workflow's push paths, and the core, which the night builds too. Comments in
# the core's C++ don't count. A release with this commit's key has them all as this commit has them,
# as it stands for this commit.
# engine-linux.yml and engine-windows-cross.yml ask it on their schedules; a push or a dispatch
# always builds. It's in tools/, not engine/, so a change to it doesn't start Core on Linux
# (ci-changes.cjs). mac-nightly.sh beside it makes the same call for the Mac's.
# Usage: engine-changed.sh linux|windows
build() {
  echo "engine-changed: $*"
  exit 0
}
same() {
  echo "engine-changed: $*"
  exit 3
}

case ${1:-} in
linux) own=engine/linux asset=Chromium-linux-x64.tar.xz ;;
windows) own=engine/windows/cross asset=Chromium-windows-x64.zip ;;
*) build "usage: engine-changed.sh linux|windows; building, as it can't tell." ;;
esac
platform=$1
inputs=(core engine/pins.ini engine/series engine/patches engine/tree.sh "$own" engine/icons.py
  app/platform/windows/package/Assets/ilo.ico ':(exclude)*.md')

cd "$(dirname "$0")/.." || build "no checkout to read."
repo=$(git config -f engine/prebuilt.ini prebuilt.repository) || build "no engine/prebuilt.ini."
# The release engine/fetch.sh would take (tools/engine-key.sh): the one with this commit's key, or
# with none, the nearest in this history, which this compares the night's other inputs with.
found=$(tools/engine-key.sh find "$platform") || found=
tag=${found%% *} commit=${found#* }
commit=${commit%% *}
head=$(git rev-parse --short=12 HEAD)
[ -n "$found" ] || build "no engine-$platform release has $head's key or was built from its history."
# A build that failed between making its release and uploading to it left a tag with no engine.
curl -fsSIL -o /dev/null "$repo/releases/download/$tag/$asset.sha256" ||
  build "$tag has no $asset."
# A change to the core's comments alone is the same to the compiler (core-same.sh, #2195).
tools/core-same.sh "$commit" HEAD "${inputs[@]}"
case $? in
0) same "$head has the core and engine of $tag, to the compiler." ;;
1) build "$head's core or engine differs from $tag's." ;;
*) build "couldn't compare $head with $tag." ;;
esac
