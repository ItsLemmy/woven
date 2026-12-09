#!/bin/bash
# The Mac engine's build tree, kept between stages and runs as a static base plus a small overlay,
# not one tarball of everything.
#
#   engine-mac-tree.sh base    TREE OUT              pack the tree as a base, once per Chromium version
#   engine-mac-tree.sh overlay TREE BASE_DIR OUT     pack what differs from the base, plus out/
#   engine-mac-tree.sh restore TREE BASE_DIR OVERLAY_DIR
#
# TREE is the engine directory (holding .deps). BASE_DIR and OVERLAY_DIR are directories a base and
# an overlay were downloaded to; either may be empty or missing. An overlay packed with no base
# holds the whole tree, and restores alone.
#
# A base is `base.tar.zst.part-*` (a pax tar, so nanosecond mtimes, zstd'd and split to
# ENGINE_TREE_PART_BYTES), `manifest.jsonl.zst` and `meta.txt`. An overlay is the same as
# `overlay.tar.zst.part-*`, plus `deleted.nul` (base files that are gone) and, when
# ENGINE_TREE_EXTERNAL names directories (Xcode's SDK, say), `external.jsonl.zst`.
#
# Restore checks every part's sha256, unpacks the base and then the overlay over it, deletes what the
# overlay lists, then runs tools/engine-mtime-rescue.py: a file whose content is what the manifest
# records gets the recorded mtime back, outside the tree too (ENGINE_TREE_SUDO=1 for root-owned
# files), so ninja doesn't rebuild what didn't change. It then checks every file is there at its size.
#
# Environment: ENGINE_TREE_TOP (.deps), ENGINE_TREE_EXCLUDE (.deps/downloads, never packed),
# ENGINE_TREE_ALWAYS (.deps/src/out:.deps/tree.txt, never in a base, always in an overlay), both
# colon-separated paths with no spaces; ENGINE_TREE_VERSION, ENGINE_TREE_BASE_RUN and
# ENGINE_TREE_BASE_NAME, which an overlay records so a later stage finds its base.
#
# Written for the Mac's bash 3.2: no arrays, no mapfile.
set -euo pipefail

here=$(cd "$(dirname "$0")" && pwd)
top=${ENGINE_TREE_TOP:-.deps}
exclude=${ENGINE_TREE_EXCLUDE:-.deps/downloads}
always=${ENGINE_TREE_ALWAYS:-.deps/src/out:.deps/tree.txt}
part_bytes=${ENGINE_TREE_PART_BYTES:-4294967296}
export COPYFILE_DISABLE=1

die() {
  echo "engine-mac-tree: $*" >&2
  exit 1
}

rescue() { python3 -I "$here/engine-mtime-rescue.py" "$@"; }

# `--flag a --flag b` from a colon-separated list.
flags() {
  local flag=$1 list=$2 item out=
  local IFS=:
  for item in $list; do
    out="$out $flag $item"
  done
  echo "$out"
}

meta_get() { sed -n "s/^$2=//p" "$1" | head -n 1; }

sha_of() {
  local line
  line=$(rescue sha256 "$1")
  echo "${line%% *}"
}

# pack ROOT LISTFILE OUT KIND: the listed files, as OUT/KIND.tar.zst.part-*; their sha256s on stdout.
pack() {
  local root=$1 list=$2 out=$3 kind=$4 part
  if [ -s "$list" ]; then
    tar --format pax -C "$root" --null -T "$list" -cf - | zstd -3 -T0 -q | split -b "$part_bytes" - "$out/$kind.tar.zst.part-"
  fi
  for part in "$out/$kind.tar.zst.part-"*; do
    [ -e "$part" ] || continue
    echo "part=$(sha_of "$part") $(basename "$part")"
  done
}

squeeze() { zstd -3 -T0 -q -f "$1" -o "$2"; }

write_meta() { # FILE KIND MANIFEST_ZST PARTS EXTRA
  {
    echo "kind=$2"
    echo "version=${ENGINE_TREE_VERSION:-}"
    echo "manifest_sha256=$(sha_of "$3")"
    printf '%s\n' "$5"
    [ -z "$4" ] || printf '%s\n' "$4"
  } >"$1"
}

cmd_base() {
  local tree=$1 out=$2 work parts
  [ -d "$tree/$top" ] || die "$tree/$top isn't there to pack"
  mkdir -p "$out"
  work=$(mktemp -d)
  # shellcheck disable=SC2046
  rescue manifest "$tree" "$top" "$work/manifest.jsonl" --list "$work/list.nul" \
    $(flags --exclude "$exclude:$always")
  squeeze "$work/manifest.jsonl" "$out/manifest.jsonl.zst"
  parts=$(pack "$tree" "$work/list.nul" "$out" base)
  write_meta "$out/meta.txt" base "$out/manifest.jsonl.zst" "$parts" ""
  rm -rf "$work"
  du -sh "$out" | sed 's/^/base: /'
}

cmd_overlay() {
  local tree=$1 base=$2 out=$3 work parts root extra= base_sha= ext= n=0
  [ -d "$tree/$top" ] || die "$tree/$top isn't there to pack"
  mkdir -p "$out"
  work=$(mktemp -d)
  if [ -n "$base" ] && [ -f "$base/manifest.jsonl.zst" ]; then
    zstd -dc -q "$base/manifest.jsonl.zst" >"$work/base.jsonl"
    base_sha=$(meta_get "$base/meta.txt" manifest_sha256)
  else
    : >"$work/base.jsonl"
  fi
  # shellcheck disable=SC2046
  rescue diff "$tree" "$top" "$work/base.jsonl" "$work/manifest.jsonl" "$work/list.nul" \
    "$out/deleted.nul" $(flags --exclude "$exclude") $(flags --always "$always")
  squeeze "$work/manifest.jsonl" "$out/manifest.jsonl.zst"
  parts=$(pack "$tree" "$work/list.nul" "$out" overlay)
  rm -f "$out/external.jsonl.zst"
  if [ -n "${ENGINE_TREE_EXTERNAL:-}" ]; then
    : >"$work/external.jsonl"
    for root in $(echo "$ENGINE_TREE_EXTERNAL" | tr ':' ' '); do
      [ -d "$root" ] || continue
      n=$((n + 1))
      rescue manifest / "${root#/}" "$work/external.$n" >/dev/null
      cat "$work/external.$n" >>"$work/external.jsonl"
    done
    squeeze "$work/external.jsonl" "$out/external.jsonl.zst"
  fi
  extra="base_manifest_sha256=$base_sha
base_run=${ENGINE_TREE_BASE_RUN:-}
base_name=${ENGINE_TREE_BASE_NAME:-}"
  write_meta "$out/meta.txt" overlay "$out/manifest.jsonl.zst" "$parts" "$extra"
  rm -rf "$work"
  du -sh "$out" | sed 's/^/overlay: /'
}

# check_parts DIR: every part meta.txt names is there at its sha256.
check_parts() {
  local dir=$1 line sha name
  while read -r line; do
    sha=${line%% *}
    name=${line#* }
    [ -f "$dir/$name" ] || die "$dir lacks $name"
    [ "$(sha_of "$dir/$name")" = "$sha" ] || die "$dir/$name isn't what was packed"
  done < <(sed -n 's/^part=//p' "$dir/meta.txt")
}

unpack() { # DIR TREE: nothing to unpack when the pack held no files
  local line name
  grep -q '^part=' "$1/meta.txt" || return 0
  while read -r line; do
    name=${line#* }
    cat "$1/$name"
  done < <(sed -n 's/^part=//p' "$1/meta.txt") | zstd -dc -q | tar -xf - -C "$2"
}

has() { [ -n "$1" ] && [ -f "$1/meta.txt" ]; }

cmd_restore() {
  local tree=$1 base=$2 overlay=$3 work want
  has "$base" || base=
  has "$overlay" || overlay=
  [ -n "$base$overlay" ] || die "no base and no overlay to restore"
  if [ -d "$tree/$top" ] && [ -n "$(ls -A "$tree/$top")" ]; then
    die "$tree/$top isn't empty; a restore goes into a fresh tree"
  fi
  if [ -n "$overlay" ]; then
    want=$(meta_get "$overlay/meta.txt" base_manifest_sha256)
    if [ -n "$want" ]; then
      [ -n "$base" ] || die "the overlay is of a base that isn't here"
      [ "$(meta_get "$base/meta.txt" manifest_sha256)" = "$want" ] ||
        die "the overlay is of another base than the one given"
    fi
  fi
  [ -z "$base" ] || check_parts "$base"
  [ -z "$overlay" ] || check_parts "$overlay"
  mkdir -p "$tree"
  work=$(mktemp -d)
  : >"$work/base.jsonl"
  : >"$work/overlay.jsonl"
  : >"$work/deleted.nul"
  if [ -n "$base" ]; then
    zstd -dc -q "$base/manifest.jsonl.zst" >"$work/base.jsonl"
    unpack "$base" "$tree"
  fi
  if [ -n "$overlay" ]; then
    zstd -dc -q "$overlay/manifest.jsonl.zst" >"$work/overlay.jsonl"
    cp "$overlay/deleted.nul" "$work/deleted.nul"
    (cd "$tree" && xargs -0 -n 1000 rm -f -- <"$work/deleted.nul")
    unpack "$overlay" "$tree"
  fi
  rescue merge "$work/base.jsonl" "$work/overlay.jsonl" "$work/deleted.nul" "$work/state.jsonl"
  rescue rescue "$work/state.jsonl" --root "$tree"
  rescue verify "$work/state.jsonl" --root "$tree"
  if [ -n "$overlay" ] && [ -f "$overlay/external.jsonl.zst" ]; then
    zstd -dc -q "$overlay/external.jsonl.zst" >"$work/external.jsonl"
    # shellcheck disable=SC2086
    ${ENGINE_TREE_SUDO:+sudo} python3 -I "$here/engine-mtime-rescue.py" rescue "$work/external.jsonl" --root / ||
      echo "engine-mac-tree: the external mtimes weren't all restored" >&2
  fi
  rm -rf "$work"
}

case ${1:-} in
base) [ $# = 3 ] || die "usage: base TREE OUT"; cmd_base "$2" "$3" ;;
overlay) [ $# = 4 ] || die "usage: overlay TREE BASE_DIR OUT"; cmd_overlay "$2" "$3" "$4" ;;
restore) [ $# = 4 ] || die "usage: restore TREE BASE_DIR OVERLAY_DIR"; cmd_restore "$2" "$3" "$4" ;;
*) die "usage: base TREE OUT | overlay TREE BASE_DIR OUT | restore TREE BASE_DIR OVERLAY_DIR" ;;
esac
