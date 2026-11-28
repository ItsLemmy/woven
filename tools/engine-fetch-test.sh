#!/bin/bash
# Proves which engine engine/fetch.sh takes (#2913, #4136): the release named for the commit's engine
# key from any history, as a batch's at its rebased landing on main, whose commits descend from none
# of the batch's, and across a comment-only edit, and none other with ENGINE_EXACT=1, as release.yml
# runs it. Releases from before keys, named for their commit, still serve: one built at the commit,
# one built a commit behind on the same core, and at a batch's merged landing, the batch's engine
# over one built on main since the batch branched, which is nearer by commit count but lacks the
# batch's core. A branch whose key no engine has still gets the nearest, and an engine the nearest
# was built over isn't compared, so a core branch doesn't compare every engine since the first. Each
# builds its history in a scratch repository, whose engines are tags in a bare one beside it, and
# changes nothing here.
# CI's Changes job runs it on every push.
# Usage: tools/engine-fetch-test.sh
set -uo pipefail
here=$(cd "$(dirname "$0")/.." && pwd)
scratch=$(mktemp -d)
trap 'rm -rf "$scratch"' EXIT
# The scratch histories are the same whoever runs it, whatever their git config says.
export GIT_CONFIG_GLOBAL=/dev/null GIT_CONFIG_NOSYSTEM=1
export GIT_AUTHOR_NAME=check GIT_AUTHOR_EMAIL=check@example.test
export GIT_COMMITTER_NAME=check GIT_COMMITTER_EMAIL=check@example.test
failed=0

# A new repository, in the current directory from then on, whose engines are $PWD-engines.git's.
history() {
  local dir
  dir=$(mktemp -d "$scratch/history.XXXX")
  git init -q --bare "$dir-engines.git"
  cd "$dir" || exit 1
  git init -q -b main
  mkdir -p tools core engine/patches
  cp "$here/tools/core-same.sh" "$here/tools/core-strip.pl" "$here/tools/engine-key.sh" tools/
  cp "$here/engine/fetch.sh" engine/
  printf '[prebuilt]\n\trepository = %s\n' "$dir-engines" > engine/prebuilt.ini
  printf '[chromium]\n\tversion = 157.0.1.1\n' > engine/pins.ini
  echo 'int a = 1;' > core/a.cc
  echo 'int b = 1;' > core/b.cc
  echo 'one.patch' > engine/series
}

# Commits everything as $1, after writing $3 to the file $2 when given, and names the commit $1.
commit() {
  [ $# -lt 3 ] || echo "$3" > "$2"
  git add -A
  git commit -q -m "$1"
  eval "$1=$(git rev-parse HEAD)"
}

# Tags an engine built from commit $1, for each OS, as the engine repository does: fetch.sh asks
# for the one it runs on.
engine() {
  local os
  for os in mac linux windows; do
    git push -q "$PWD-engines.git" "$1:refs/tags/engine-$os-$(git rev-parse --short=12 "$1")"
  done
}

# Tags an engine built from commit $1 as the publishers do since #4136, for its key and commit.
keyed() {
  local os
  for os in mac linux windows; do
    git push -q "$PWD-engines.git" "$1:refs/tags/$(tools/engine-key.sh tag "$os" "$1")"
  done
}

# Runs fetch.sh commit at HEAD and expects it to name commit $1, for $2, and when $3 is given,
# fetch.sh tag to name the Linux release $3, the one fetch.sh takes here.
expect() {
  local got
  got=$(engine/fetch.sh commit 2> "$scratch/why") || {
    echo "engine-fetch-test: $2: it failed: $(cat "$scratch/why")"
    failed=1
    return
  }
  if [ "$got" != "$1" ]; then
    echo "engine-fetch-test: $2: it took the engine of ${got:0:12}, not ${1:0:12}."
    failed=1
    return
  fi
  [ $# -ge 3 ] || return 0
  got=$(engine/fetch.sh tag 2> "$scratch/why")
  if [ "$got" != "$3" ]; then
    echo "engine-fetch-test: $2: it took the release ${got:-none: $(cat "$scratch/why")}, not $3."
    failed=1
  fi
}

# Expects fetch.sh commit with ENGINE_EXACT=1 to refuse HEAD, which no engine has the key of, for $1.
refused() {
  if ENGINE_EXACT=1 engine/fetch.sh commit > /dev/null 2>&1; then
    echo "engine-fetch-test: $1: ENGINE_EXACT=1 took an engine without the commit's key."
    failed=1
  fi
}

# The release a publish of $1 makes for Linux, which the tests expect fetch.sh to take.
release() {
  tools/engine-key.sh tag linux "$1"
}

history
commit c0
engine "$c0"
commit c1 core/a.cc 'int a = 2;'
engine "$c1"
expect "$c1" "an engine built at the commit, named for it before keys" "engine-linux-${c1:0:12}"

history
commit c0
engine "$c0"
commit c1 engine/series 'two.patch'
engine "$c1"
commit c2 app.txt app
expect "$c1" "an engine a commit behind, on the same core"

# The batch branches, changes core/b.cc and builds its engine. Main goes on three commits and builds
# an engine of its own core. At the landing's merge, an engine is as far as the commits on the other
# side: main's two, the batch's four.
history
commit c0
engine "$c0"
git checkout -q -b batch
commit b1 core/b.cc 'int b = 2;'
engine "$b1"
git checkout -q main
commit m1 app.txt main
commit m2 app2.txt main
commit m3 app3.txt main
engine "$m3"
git merge -q --no-ff -m landing batch
expect "$b1" "a landing's merge, where main's own engine is nearer but lacks the batch's core"

history
commit c0
engine "$c0"
commit c1 app.txt app
engine "$c1"
commit c2 core/a.cc 'int a = 2;'
expect "$c1" "a branch whose core no engine has, which takes the nearest"

# The core goes back to c0's, whose engine the nearest, c1's, was built over: it isn't compared,
# though it has the core, as only a revert brings an older engine's core back.
history
commit c0
engine "$c0"
commit c1 core/a.cc 'int a = 2;'
engine "$c1"
commit c2 core/a.cc 'int a = 1;'
expect "$c1" "an engine the nearest was built over, which isn't compared"

# A batch's engine, built on its own branch, and the batch landed on main by rebase: main's commits
# have the batch's content and descend from none of its commits, so by ancestry main had only the
# older engine (#4136). By the key it has the batch's, and keeps it across a comment-only edit.
history
commit c0
engine "$c0"
git checkout -q -b batch
commit b1 core/b.cc 'int b = 2;'
keyed "$b1"
batch=$(release "$b1")
git checkout -q main
commit m1 app.txt main
git cherry-pick "$b1" > /dev/null
landed=$(git rev-parse HEAD)
expect "$landed" "a batch landed by rebase, which descends from none of its engine's commits" "$batch"
ENGINE_EXACT=1 expect "$landed" "the same with ENGINE_EXACT=1" "$batch"
commit c2 core/b.cc 'int b = 2; // two'
expect "$c2" "a comment-only edit, which keeps the key" "$batch"
# Another Chromium is another engine, though the core is the same: none has its key, so a release
# refuses it, and a branch gets the nearest by its history, the one before keys.
commit c3 engine/pins.ini "$(printf '[chromium]\n\tversion = 157.0.1.2')"
expect "$c0" "another Chromium, whose key no engine has, which takes the nearest" "engine-linux-${c0:0:12}"
refused "another Chromium"

# An engine is built from all of pins.ini and from args.gn too, so a bump of a platform's
# ungoogled-chromium tag on the same Chromium, or a GN args edit, is another engine: a release refuses
# the old one, as a publish of the old key would be discarded. A comment in pins.ini isn't.
history
commit c0
echo 'is_debug = false' > engine/args.gn
commit c1
keyed "$c1"
commit c2 engine/pins.ini "$(printf '; the pins\n[chromium]\n\tversion = 157.0.1.1')"
expect "$c2" "a comment added to pins.ini, which keeps the key" "$(release "$c1")"
commit c3 engine/pins.ini "$(printf '[chromium]\n\tversion = 157.0.1.1\n[ungoogled-chromium]\n\ttag = 157.0.1.1-2')"
expect "$c1" "an ungoogled-chromium tag bump on the same Chromium, which takes the nearest" "$(release "$c1")"
refused "an ungoogled-chromium tag bump"
git checkout -q "$c1"
commit c4 engine/args.gn 'is_debug = false
symbol_level = 1'
expect "$c1" "an args.gn edit, which takes the nearest" "$(release "$c1")"
refused "an args.gn edit"

# A release named for its key is found by its commit too, as the nearest for a branch whose core
# no engine has.
history
commit c0
keyed "$c0"
commit c1 core/a.cc 'int a = 2;'
expect "$c0" "a branch whose key no engine has, near a release named for its key" "$(release "$c0")"
refused "a branch whose key no engine has"

# A second commit with a key that has an engine publishes to that engine's release, whose first
# engine stays.
history
commit c0
keyed "$c0"
first=$(release "$c0")
commit c1 app.txt app
if [ "$(release "$c1")" != "$first" ]; then
  echo "engine-fetch-test: a publish of a key that has a release made another, $(release "$c1"), not $first."
  failed=1
fi

[ "$failed" = 0 ] && echo "engine-fetch-test: fetch.sh takes the engine with the commit's key, from any history, and else the nearest."
exit "$failed"
