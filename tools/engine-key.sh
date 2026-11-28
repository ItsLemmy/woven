#!/bin/bash
# The engine's key, and the release that has it (#4136). Engines were found by commit ancestry, so a
# batch landed by rebase, whose commits on main descend from none of the batch's, was served an older
# engine than main's core. The key is a hash of what the published engine is built from: every pin
# in engine/pins.ini (the Chromium version and each ungoogled-chromium tag, but not its comments),
# engine/args.gn, and core/, engine/series and engine/patches without their Markdown, with the C,
# C++ and Objective-C as the compiler reads it (core-strip.pl, as core-same.sh compares it), so a
# comment-only edit keeps it (#2195). A key's first engine stays, so an input left out would make a
# real change to the engine a build nobody publishes. args.dev.gn builds no published engine, and
# the platforms' build scripts change how an engine is made, not what it is, so they're left out. Every engine release since is named for its key and the commit
# it was built from, engine-<os>-<key12>-<commit12>, and found by the key from any history. The
# releases before were named for their commit alone, engine-<os>-<commit12>, and are found as they
# were: by the commit, in the checkout's history, the nearest whose key is the checkout's.
# engine/fetch.sh, the engines' publishers (tools/mac-engine-publish.sh and the engine workflows),
# release.yml through fetch.sh, and tools/cut-checks.sh, engine-changed.sh and nightly-commit.sh
# all ask this, so they can't disagree on an engine.
#   engine-key.sh [<rev>]                     prints <rev>'s key, HEAD's by default
#   engine-key.sh find <mac|linux|windows> [<rev>]
#     prints "<tag> <commit> exact|near": the release with <rev>'s key, or with none, the nearest
#     engine in <rev>'s history, which a core branch builds against until its own is out. <commit>
#     is one whose key the engine has, <rev> itself for a release named for the key, or the one a
#     near engine was built from. Exits 2 when there's no engine at all, 1 when it can't tell.
#   engine-key.sh tag <mac|linux|windows> [<rev>]
#     prints the tag a publish of <rev>'s engine uploads to: the release already named for its key,
#     whose first engine stays, or a new one.
# ENGINE_TAGS, when set, is the engine repository's git ls-remote --tags, so a caller asking many
# times lists it once.
# bash 3.2 runs it on the Mac, where perl is the system's, as on Linux and in Git Bash.
set -uo pipefail
here=$(cd "$(dirname "$0")" && pwd)
cd "$here/.." || exit 1

fail() {
  echo "engine-key: $*" >&2
  exit 1
}

# The key of commit $1.
key() {
  local pins
  # Its pins as git reads them, one per line, without the file's comments and spacing.
  pins=$(git config --blob "$1:engine/pins.ini" --list) && [ -n "$pins" ] ||
    fail "${1:0:12} has no pins in engine/pins.ini."
  git ls-tree -r -z "$1" -- core engine/series engine/patches engine/args.gn |
    STRIP="$here/core-strip.pl" PINS=$pins perl -e '
      use strict;
      use warnings;
      use Digest::SHA qw(sha256_hex);
      use IPC::Open2;
      require $ENV{STRIP};
      local $/ = "\0";
      my @files;
      while (my $entry = <STDIN>) {
        chomp $entry;
        my ($mode, $type, $oid, $path) = $entry =~ /^(\S+) (\S+) (\S+)\t(.*)$/s or die "ls-tree: $entry\n";
        next if $type ne "blob" || $path =~ /\.md$/;
        push @files, [$path, $oid];
      }
      my $pid = open2(my $out, my $in, "git", "cat-file", "--batch");
      binmode $out;
      my $all = "$ENV{PINS}\n";
      for my $file (@files) {
        my ($path, $oid) = @$file;
        my $digest = $oid;
        if ($path =~ /\.(h|hh|hpp|c|cc|cpp|m|mm)$/) {
          print $in "$oid\n";
          $in->flush;
          local $/ = "\n";
          my $header = <$out>;
          my ($size) = $header =~ /^\S+ blob (\d+)$/ or die "cat-file: $header";
          my $content = "";
          while (length($content) < $size) {
            read($out, $content, $size - length($content), length($content)) or die "cat-file: short read\n";
          }
          read($out, my $newline, 1);
          $digest = sha256_hex(strip($content));
        }
        $all .= "$path $digest\n";
      }
      close $in;
      waitpid $pid, 0;
      print sha256_hex($all), "\n";
    ' || fail "couldn't hash ${1:0:12}'s engine inputs."
}

# The engine repository's engine-$1 tags, one name after engine-$1- per line.
tags() {
  local repo listed ref
  if [ -n "${ENGINE_TAGS+set}" ]; then
    listed=$ENGINE_TAGS
  else
    repo=$(git config -f engine/prebuilt.ini prebuilt.repository) || fail "no engine/prebuilt.ini."
    listed=$(git ls-remote --tags "$repo.git" "refs/tags/engine-$1-*") ||
      fail "couldn't list $repo's engine-$1 releases."
  fi
  printf '%s\n' "$listed" | while read -r _ ref; do
    case $ref in refs/tags/engine-"$1"-*) ;; *) continue ;; esac
    case $ref in *"^{}") continue ;; esac
    echo "${ref#refs/tags/engine-"$1"-}"
  done
}

hex12='[0-9a-f][0-9a-f][0-9a-f][0-9a-f][0-9a-f][0-9a-f][0-9a-f][0-9a-f][0-9a-f][0-9a-f][0-9a-f][0-9a-f]'

# Of engine-$1's tag names $3, the release named for key $2, if there is one.
named() {
  local name
  for name in $3; do
    case $name in "${2:0:12}"-$hex12) echo "engine-$1-$name" && return 0 ;; esac
  done
  return 1
}

platform() {
  case ${1:-} in
  mac | linux | windows) ;;
  *) echo "usage: engine-key.sh [<rev>] | find|tag mac|linux|windows [<rev>]" >&2 && exit 2 ;;
  esac
}

case ${1:-} in
find)
  platform "${2:-}"
  os=$2
  rev=$(git rev-parse -q --verify "${3:-HEAD}^{commit}") || fail "no commit ${3:-HEAD}."
  want=$(key "$rev") || exit 1
  names=$(tags "$os") || exit 1
  if tag=$(named "$os" "$want" "$names"); then
    echo "$tag $rev exact"
    exit 0
  fi
  # By commit, from the names: a release before keys names it alone, one since after its key. The
  # nearest in this history with the key wins, or with none, the nearest: by commit count alone, an
  # engine built on main after a batch branched is nearer than the batch's own once a merge lands
  # it, and lacks its core (#2913). An engine the nearest was built over has the key, when the
  # nearest hasn't, only if a later commit reverted the core, where the nearest serves anyway, so
  # only engines off the nearest's history are compared.
  built=
  for name in $names; do
    case $name in
    $hex12) commit=$name ;;
    $hex12-$hex12) commit=${name#*-} ;;
    *) continue ;;
    esac
    tagged=$(git rev-parse -q --verify "$commit^{commit}" 2>/dev/null) || continue
    git merge-base --is-ancestor "$tagged" "$rev" 2>/dev/null || continue
    built+="$(git rev-list --count "$tagged..$rev") $tagged engine-$os-$name"$'\n'
  done
  [ -n "$built" ] || {
    echo "engine-key: no $os engine has ${rev:0:12}'s key, and none was built from its history." >&2
    exit 2
  }
  nearest=
  found=
  while read -r _ tagged tag; do
    [ -n "$tagged" ] || continue
    if [ -z "$nearest" ]; then
      nearest=$tagged found="$tag $tagged near"
    elif git merge-base --is-ancestor "$tagged" "$nearest"; then
      continue
    fi
    if [ "$(key "$tagged")" = "$want" ]; then
      found="$tag $tagged exact"
      break
    fi
  done <<EOF
$(printf '%s' "$built" | sort -n)
EOF
  echo "$found"
  ;;
tag)
  platform "${2:-}"
  rev=$(git rev-parse -q --verify "${3:-HEAD}^{commit}") || fail "no commit ${3:-HEAD}."
  want=$(key "$rev") || exit 1
  names=$(tags "$2") || exit 1
  named "$2" "$want" "$names" || echo "engine-$2-${want:0:12}-${rev:0:12}"
  ;;
*)
  rev=$(git rev-parse -q --verify "${1:-HEAD}^{commit}") || fail "no commit ${1:-HEAD}."
  key "$rev"
  ;;
esac
