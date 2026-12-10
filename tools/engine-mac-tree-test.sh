#!/bin/bash
# tools/engine-mac-tree.sh and tools/engine-mtime-rescue.py: a base and an overlay restore the tree
# they were packed from, exactly, down to the mtime in nanoseconds. BASH_UNDER_TEST=<bash> runs the
# script under another bash (CI's 3.2.57).
set -uo pipefail
here=$(cd "$(dirname "$0")" && pwd)
scratch=$(mktemp -d)
trap 'rm -rf "$scratch"' EXIT
bash=${BASH_UNDER_TEST:-bash}
tree_sh() { "$bash" "$here/engine-mac-tree.sh" "$@"; }
py() { python3 -I "$here/engine-mtime-rescue.py" "$@"; }
unset ENGINE_TREE_TOP ENGINE_TREE_EXCLUDE ENGINE_TREE_ALWAYS ENGINE_TREE_EXTERNAL ENGINE_TREE_SUDO \
  ENGINE_TREE_BASE_RUN ENGINE_TREE_BASE_NAME ENGINE_TREE_VERSION
export ENGINE_TREE_PART_BYTES=2048
failed=0

fail() {
  echo "engine-mac-tree-test: $*"
  failed=1
}

# stamp FILE SECONDS NANOS
stamp() { python3 -I -c 'import os,sys; ns=int(sys.argv[2])*10**9+int(sys.argv[3]); os.utime(sys.argv[1], ns=(ns, ns), follow_symlinks=False)' "$1" "$2" "$3"; }
mtime() { python3 -I -c 'import os,sys; print(os.lstat(sys.argv[1]).st_mtime_ns)' "$1"; }

# A small tree shaped like the engine's: sources, an out/, downloads that are never packed.
make_tree() {
  local t=$1 i
  mkdir -p "$t/.deps/src/chrome" "$t/.deps/src/base" "$t/.deps/src/out/Release" "$t/.deps/downloads"
  for i in 1 2 3 4 5 6; do
    head -c $((1500 * i)) /dev/urandom >"$t/.deps/src/base/file$i.cc"
    stamp "$t/.deps/src/base/file$i.cc" 1700000000 "12345678$i"
  done
  printf 'MAJOR=158\n' >"$t/.deps/src/chrome/VERSION"
  stamp "$t/.deps/src/chrome/VERSION" 1700000001 5
  printf 'path with space\n' >"$t/.deps/src/base/a b.cc"
  stamp "$t/.deps/src/base/a b.cc" 1700000002 7
  chmod +x "$t/.deps/src/base/file2.cc"
  ln -s file1.cc "$t/.deps/src/base/link.cc"
  stamp "$t/.deps/src/base/link.cc" 1700000003 9
  head -c 5000 /dev/urandom >"$t/.deps/src/out/Release/obj.o"
  printf 'stage=1\n' >"$t/.deps/tree.txt"
  head -c 100 /dev/urandom >"$t/.deps/downloads/pgo.profdata"
}

# same A B: the two trees hold the same files, at the same sizes, mtimes, modes and contents.
same() {
  py manifest "$1" .deps "$scratch/same-a.jsonl" --exclude .deps/downloads >/dev/null
  py manifest "$2" .deps "$scratch/same-b.jsonl" --exclude .deps/downloads >/dev/null
  cmp -s "$scratch/same-a.jsonl" "$scratch/same-b.jsonl"
}

# --- base + overlay (add, modify, delete, out/) restore the tree exactly -------------------------
t=$scratch/one
make_tree "$t/src"
tree_sh base "$t/src" "$t/base" >/dev/null || fail "packing the base failed"
[ "$(ls "$t/base" | grep -c 'base.tar.zst.part-')" -gt 1 ] || fail "the base wasn't split into parts"
for f in manifest.jsonl.zst meta.txt; do [ -f "$t/base/$f" ] || fail "the base lacks $f"; done
grep -q '^kind=base$' "$t/base/meta.txt" || fail "the base's meta doesn't say it's a base"
if zstd -dc -q "$t/base/manifest.jsonl.zst" | grep -q '"p":".deps/src/out\|downloads'; then
  fail "the base holds out/ or downloads"
fi
zstd -dc -q "$t/base/manifest.jsonl.zst" | grep -q '"h":"[0-9a-f]\{64\}"' || fail "the manifest has no sha256"

# Stage 1 of the build: modify, add, delete, touch without changing, rewrite out/, change tree.txt.
printf 'changed\n' >"$t/src/.deps/src/base/file3.cc"
stamp "$t/src/.deps/src/base/file3.cc" 1700005000 1
printf 'new\n' >"$t/src/.deps/src/base/new.cc"
rm "$t/src/.deps/src/base/file4.cc" "$t/src/.deps/src/base/link.cc"
stamp "$t/src/.deps/src/base/file5.cc" 1800000000 42
head -c 7000 /dev/urandom >"$t/src/.deps/src/out/Release/obj.o"
head -c 300 /dev/urandom >"$t/src/.deps/src/out/Release/new.o"
printf 'stage=2\n' >"$t/src/.deps/tree.txt"
ENGINE_TREE_BASE_RUN=77 ENGINE_TREE_BASE_NAME=engine-mac-base-158.0.1 ENGINE_TREE_VERSION=158.0.1 \
  tree_sh overlay "$t/src" "$t/base" "$t/overlay" >/dev/null || fail "packing the overlay failed"
grep -q '^base_run=77$' "$t/overlay/meta.txt" || fail "the overlay doesn't record its base's run"
grep -q '^base_name=engine-mac-base-158.0.1$' "$t/overlay/meta.txt" || fail "the overlay doesn't record its base's name"
packed=$(zstd -dc -q "$t/overlay/manifest.jsonl.zst" | python3 -I -c 'import json,sys; print(" ".join(sorted(json.loads(l)["p"] for l in sys.stdin)))')
expect=".deps/src/base/file3.cc .deps/src/base/new.cc .deps/src/out/Release/new.o .deps/src/out/Release/obj.o .deps/tree.txt"
[ "$packed" = "$expect" ] || fail "the overlay holds '$packed', not '$expect'"
tr '\0' ' ' <"$t/overlay/deleted.nul" | grep -q '^.deps/src/base/file4.cc .deps/src/base/link.cc $' ||
  fail "the overlay's deletions are $(tr '\0' ' ' <"$t/overlay/deleted.nul")"

stamp "$t/src/.deps/src/base/file5.cc" 1700000000 123456785 # the touch isn't kept, so the packed tree has it undone
tree_sh restore "$t/out" "$t/base" "$t/overlay" >"$t/restore.log" 2>&1 || { fail "restore failed"; cat "$t/restore.log"; }
same "$t/src" "$t/out" || fail "the restored tree isn't the packed one"
[ ! -e "$t/out/.deps/src/base/file4.cc" ] || fail "a deleted file came back"
[ ! -L "$t/out/.deps/src/base/link.cc" ] || fail "a deleted symlink came back"
[ ! -e "$t/out/.deps/downloads" ] || fail "downloads were packed"
cmp -s "$t/src/.deps/src/out/Release/obj.o" "$t/out/.deps/src/out/Release/obj.o" || fail "out/ differs"
[ -x "$t/out/.deps/src/base/file2.cc" ] || fail "the exec bit was lost"
# The touched file has its base mtime back, not the touch's.
[ "$(mtime "$t/out/.deps/src/base/file5.cc")" = 1700000000123456785 ] ||
  fail "file5.cc is at $(mtime "$t/out/.deps/src/base/file5.cc"), not its base mtime"

# --- the overlay is small beside the base ---------------------------------------------------------
over=$(cat "$t"/overlay/overlay.tar.zst.part-* | wc -c)
baseb=$(cat "$t"/base/base.tar.zst.part-* | wc -c)
[ "$over" -lt "$baseb" ] || fail "the overlay ($over bytes) isn't smaller than the base ($baseb)"

# --- a restore into a tree that has files, a base that isn't the overlay's, a corrupt part ------
tree_sh restore "$t/out" "$t/base" "$t/overlay" >/dev/null 2>&1 && fail "restore went into a tree with files"
make_tree "$t/other"
printf 'x' >>"$t/other/.deps/src/base/file1.cc"
tree_sh base "$t/other" "$t/otherbase" >/dev/null || fail "packing another base failed"
tree_sh restore "$t/out2" "$t/otherbase" "$t/overlay" >/dev/null 2>&1 && fail "an overlay restored on another base"
cp -R "$t/base" "$t/badbase"
first=$(ls "$t"/badbase/base.tar.zst.part-* | head -n 1)
printf 'garbage' >>"$first"
tree_sh restore "$t/out3" "$t/badbase" "" >/dev/null 2>&1 && fail "a corrupt part restored"

# --- the base alone, and an overlay with no base --------------------------------------------------
tree_sh restore "$t/out4" "$t/base" "" >/dev/null 2>&1 || fail "the base alone didn't restore"
[ -f "$t/out4/.deps/src/base/file4.cc" ] || fail "the base alone lacks file4.cc"
tree_sh overlay "$t/src" "" "$t/full" >/dev/null || fail "packing an overlay with no base failed"
tree_sh restore "$t/out5" "" "$t/full" >/dev/null 2>&1 || fail "a full overlay didn't restore alone"
same "$t/src" "$t/out5" || fail "the full overlay's tree isn't the packed one"
tree_sh restore "$t/out6" "" "" >/dev/null 2>&1 && fail "restore with nothing succeeded"

# --- no changes: an overlay of just out/ and tree.txt ---------------------------------------------
tree_sh base "$t/out" "$t/outbase" >/dev/null || fail "packing the restored tree's base failed"
tree_sh overlay "$t/out" "$t/outbase" "$t/again" >/dev/null || fail "packing an unchanged tree's overlay failed"
n=$(zstd -dc -q "$t/again/manifest.jsonl.zst" | grep -vc '"p":".deps/\(src/out/\|tree.txt\)')
[ "$n" = 0 ] || fail "an unchanged tree's overlay holds $n sources"

# --- mtime rescue: same content gets its time back, other content doesn't ------------------------
r=$scratch/rescue
mkdir -p "$r/tree"
printf 'same\n' >"$r/tree/a"
printf 'other\n' >"$r/tree/b"
stamp "$r/tree/a" 1600000000 11
stamp "$r/tree/b" 1600000000 22
py manifest "$r" tree "$r/m.jsonl" >/dev/null
stamp "$r/tree/a" 1650000000 0
printf 'diff!\n' >"$r/tree/b"
stamp "$r/tree/b" 1650000000 0
py rescue "$r/m.jsonl" --root "$r" >/dev/null
[ "$(mtime "$r/tree/a")" = 1600000000000000011 ] || fail "a file of the same content kept the new mtime"
[ "$(mtime "$r/tree/b")" = 1650000000000000000 ] || fail "a file of other content had its mtime changed"
rm "$r/tree/a"
py verify "$r/m.jsonl" --root "$r" >/dev/null 2>&1 && fail "verify passed with a file gone"

# --- outside the tree (Xcode's SDK): recorded with the overlay, restored by content ---------------
x=$scratch/ext
make_tree "$x/src"
mkdir -p "$x/sdk"
printf 'header\n' >"$x/sdk/h.h"
stamp "$x/sdk/h.h" 1500000000 5
ENGINE_TREE_EXTERNAL=$x/sdk tree_sh overlay "$x/src" "" "$x/overlay" >/dev/null || fail "packing with an external root failed"
stamp "$x/sdk/h.h" 1900000000 0
tree_sh restore "$x/out" "" "$x/overlay" >/dev/null 2>&1 || fail "restore with an external root failed"
[ "$(mtime "$x/sdk/h.h")" = 1500000000000000005 ] || fail "the SDK file's mtime wasn't restored"

[ "$failed" = 0 ] && echo "engine-mac-tree-test: ok"
exit "$failed"
