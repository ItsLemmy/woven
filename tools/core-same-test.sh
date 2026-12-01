#!/bin/bash
set -uo pipefail
here=$(cd "$(dirname "$0")/.." && pwd)
scratch=$(mktemp -d)
trap 'rm -rf "$scratch"' EXIT
header=core/public/browser_core.h
mkdir -p "$scratch/tools" "$scratch/core/public"
cp "$here/tools/core-same.sh" "$scratch/tools/"
cp "$here/$header" "$scratch/$header"
cd "$scratch" || exit 1
git init -q
git -c user.name=check -c user.email=check@example.test commit -q --allow-empty -m empty
git add -A
git -c user.name=check -c user.email=check@example.test commit -q -m header
base=$(git rev-parse HEAD)
cp "$header" "$scratch/base.h"
failed=0

check() {
  local mode=$1 want=$2 edit=$3 what=$4 got status
  git checkout -q -f "$base"
  perl -0777 -i -pe "$edit" "$header"
  if git diff --quiet; then
    echo "core-same-test: the edit for $what changed nothing:" \
      "the header no longer has what it edits"
    failed=1
    return
  fi
  for side in - commit files; do
    status=0
    case $side:$mode in
    files:same) continue ;;
    files:abi) tools/core-same.sh --abi-files "$scratch/base.h" "$header" 2> /dev/null || status=$? ;;
    *)
      if [ "$side" = commit ]; then
        git -c user.name=check -c user.email=check@example.test commit -q -am "$what"
        side=HEAD
      fi
      if [ "$mode" = abi ]; then
        tools/core-same.sh --abi "$base" "$side" "$header" 2> /dev/null || status=$?
      else
        tools/core-same.sh "$base" "$side" "$header" 2> /dev/null || status=$?
      fi
      ;;
    esac
    case $status in 0) got=same ;; 1) got=differs ;; *) got="can't tell ($status)" ;; esac
    [ "$mode" = same ] || case $got in same) got=fits ;; differs) got=refused ;; esac
    if [ "$got" = "$want" ]; then
      echo "ok: $mode: $what: $got ($side)"
    else
      echo "core-same-test: $mode: $what: $got against ${side}, not $want"
      failed=1
    fi
  done
}

try() {
  check same "$@"
}

abi() {
  check abi "$@"
}

pair() {
  local want=$1 old=$2 new=$3 what=$4 status=0 got
  printf '%b\n' "$old" > "$scratch/pair-old.h"
  printf '%b\n' "$new" > "$scratch/pair-new.h"
  tools/core-same.sh --abi-files "$scratch/pair-old.h" "$scratch/pair-new.h" 2> /dev/null || status=$?
  case $status in 0) got=fits ;; 1) got=refused ;; *) got="can't tell ($status)" ;; esac
  if [ "$got" = "$want" ]; then
    echo "ok: abi: $what: $got (files)"
  else
    echo "core-same-test: abi: $what: $got against files, not $want"
    failed=1
  fi
}

try same 's#//#// A reworded comment:#' "a line comment reworded"
try same 's#\n(typedef )#\n/* A block comment\n   over two lines. */\n$1#' "a block comment added"
try same 's#\n#\n\n\n#' "blank lines added"
try same 's#\n(typedef )#\n  $1#' "a declaration indented"
try same 's#(\S) (\S)#$1    $2#' "spaces between words widened"
try same 's#^//[^\n]*\n##m' "a comment line removed"
try same 's#(;)\n#$1 // A trailing comment.\n#' "a trailing comment added"
try differs 's#(typedef struct \w+ \{\n)#$1  int added_field;\n#' "a field added to a struct"
try differs 's#(typedef struct \w+ \{\n\s*)double#$1float#' "a field's type changed"
try differs 's#(\bbc_[a-z0-9_]+\()#$1int added_argument, #' "an argument added to a function"
try differs 's#(\#define BC_MODIFIER_SHIFT )1#${1}3#' "a #define's value changed"
try differs 's#\n(typedef )#\n/* unclosed\n$1#' "a block comment left unclosed"
try differs 's#visibility\("default"\)#visibility("default  //")#' \
  "a string's spacing, and a // in it, which is no comment"

abi fits 's#//#// A reworded comment:#' "a line comment reworded"
abi fits 's#\n#\n\n\n#' "blank lines added"
abi fits 's#(\n)(\} bc_host;)#$1  void (*added)(void* context, bc_id tab);\n$2#' \
  "a callback appended to bc_host"
abi fits 's#(\n)(\} bc_api;)#$1  void (*added)(bc_id tab);\n$2#' "an entry appended to bc_api"
abi fits 's#(\n)(\} bc_api;)#$1  void (*added)(bc_id tab);\n  bool (*more)(void);\n$2#' \
  "two entries appended to bc_api"
abi fits 's#(\n\#define BC_MODIFIER_META 8\n)#$1\#define BC_MODIFIER_ADDED 16\n#' "a constant added"
abi fits 's#(\ntypedef struct bc_api \{)#\ntypedef struct bc_added {\n  int count;\n} bc_added;\n$1#' \
  "a struct added"
abi fits 's#(\ntypedef struct bc_api \{)#\ntypedef void (*bc_added)(bc_id tab);\n$1#' \
  "a function type added"
abi fits 's#(\ntypedef struct bc_api \{)#\nstruct bc_added;\n$1#' "a struct declared ahead"
abi fits 's#typedef struct bc_rect \{#typedef struct bc_rect{#' "a struct's brace put against its name"
abi fits 's#(\n  BC_CLOSED_NEXT_WINDOW = 2,\n)#$1  BC_CLOSED_NEXT_SPACE = 3,\n#' "an enumerator appended"
abi fits 's#(\n  BC_CLOSED_NEXT_WINDOW = 2,\n)#$1  BC_CLOSED_NEXT_SPACE = 0x7fffffff,\n#' \
  "a hexadecimal enumerator appended at INT_MAX"
abi fits 's#(\n)(\} bc_api;)#$1  void (*added) (bc_id tab);\n$2#' "an entry spaced before its arguments"
abi fits 's#(\n\#define BC_MODIFIER_META 8\n)#$1\#define BC_MODIFIER_ADDED (BC_MODIFIER_SHIFT | 16)\n#' \
  "a constant added as an expression"
abi refused 's#(typedef struct bc_host \{\n)#$1  int added;\n#' "a field put first in bc_host"
abi refused 's#(\n  void \(\*launching\)\(void\* context\);\n)#$1  void (*added)(void* context);\n#' \
  "a callback put in the middle of bc_host"
abi refused 's#(typedef struct bc_api \{\n)#$1  void (*added)(bc_id tab);\n#' \
  "an entry put before bc_api's first"
abi refused 's#(\n  void \(\*started\)\(void\* context\);)(\n  void \(\*stopping\)\(void\* context\);)#$2$1#' \
  "two of bc_host's callbacks swapped"
abi refused 's#(\n  void \(\*started\)\(void\* context)\)#$1, int added)#' \
  "a bc_host callback's arguments changed"
abi refused 's#\n  void \(\*stopping\)\(void\* context\);##' "a bc_host callback removed"
abi refused 's#(\n)(\} bc_api;)#$1  void (*added)(bc_id tab);\n$2#; s#(\n  void \(\*started\)\(void\* context\);)##' \
  "an entry appended to bc_api while a bc_host callback goes"
abi refused 's#(\nBC_EXPORT void bc_quit\(void\);\n)#$1\nBC_EXPORT void bc_added(void);\n#' \
  "a new export outside bc_api"
abi refused 's#BC_EXPORT void bc_quit\(void\);#BC_EXPORT void bc_quit(int now);#' \
  "an export's arguments changed"
abi refused 's#\nBC_EXPORT void bc_restart\(void\);\n#\n#' "an export removed"
abi refused 's#(\n)(\} bc_rect;)#$1  double depth;\n$2#' "a field appended to another struct"
abi refused 's#(\#define BC_MODIFIER_SHIFT )1#${1}3#' "a constant's value changed"
abi refused 's#(\n\#define BC_MODIFIER_META 8\n)#$1\#define BC_MODIFIER_SHIFT 99\n#' "a constant defined again"
abi refused 's#(\n\#define BC_MODIFIER_META 8\n)#$1\#define bc_quit bc_quit_v2\n#' "a macro over an export's name"
abi refused 's#(\ntypedef struct bc_api \{)#\nstruct bc_added {\n  int count;\n} bc_added_export(void);\n$1#' \
  "a new export declared after a struct"
abi refused 's#typedef (enum bc_agent_failure \{)#$1#' "an enum's typedef dropped"
abi refused 's#(\n)(\} bc_api;)#$1  uint32_t flags;\n$2#' "a field that isn't a function appended to bc_api"
abi refused 's#(\n  BC_CLOSED_NEXT_WINDOW = 2,\n)#$1  BC_CLOSED_NEXT_HUGE = 4294967296,\n#' \
  "an enumerator appended past INT_MAX"
abi refused 's#(\n  BC_CLOSED_NEXT_WINDOW = 2,\n)#$1  BC_CLOSED_NEXT_BACK = -1,\n#' \
  "a negative enumerator appended to an enum without one"
abi refused 's#(\n  BC_CLOSED_NEXT_WINDOW = 2,\n)#$1  BC_CLOSED_NEXT_HUGE = 0x80000000,\n#' \
  "a hexadecimal enumerator appended past INT_MAX"
abi refused 's#(\n  BC_CLOSED_NEXT_WINDOW = 2,\n)#$1  BC_CLOSED_NEXT_BACK = -0x1,\n#' \
  "a negative hexadecimal enumerator appended"
abi refused 's#(\n  BC_CLOSED_NEXT_WINDOW = 2,\n)#$1  BC_CLOSED_NEXT_WRAP = -1U,\n#' \
  "a negated unsigned enumerator appended"
abi refused 's#(\ntypedef struct bc_api \{)#\nstruct bc_added {\n  int count;\n} bc_added_global = {1};\n$1#' \
  "a new variable declared with an initializer after a struct"
abi refused 's#(\n)(\} bc_api;)#$1  void (*added)(void) __attribute__((aligned(64)));\n$2#' \
  "a bc_api entry with an attribute after it"
abi refused 's#(\n)(\} bc_api;)#$1  int (*added)(void), flags, (*more)(void);\n$2#' \
  "a field among function pointers appended to bc_api"
abi refused 's#(\ntypedef struct bc_api \{)#\ntypedef struct bc_added {\n\#pragma pack(1)\n  int count;\n} bc_added;\n$1#' \
  "a pragma inside a new struct"
abi refused 's#(\ntypedef struct bc_api \{)#\ntypedef struct bc_added {\n  _Pragma("pack(1)")\n  int count;\n} bc_added;\n$1#' \
  "a _Pragma inside a new struct"
abi refused 's#(\n)(\} bc_host;)#$1\#ifdef _WIN32\n  void (*added)(void* context);\n\#endif\n$2#' \
  "a callback appended to bc_host under #ifdef"
abi refused 's#\#ifdef __cplusplus\nextern "C" \{\n\#endif\n##; s#\#ifdef __cplusplus\n\}\n\#endif\n##' \
  "extern \"C\" removed"
abi refused 's#\#ifdef __cplusplus(\nextern "C")#\#if 0$1#; s#\#ifdef __cplusplus(\n\}\n)#\#if 0$1#' \
  "extern \"C\" disabled"
abi refused 's#(\ntypedef struct bc_api \{)#\n\#define BC_ADDED int unused; BC_EXPORT void bc_added(void)\ntypedef BC_ADDED;\n$1#' \
  "a macro hiding a new export"
abi fits 's#(\n  BC_CLOSED_NEXT_WINDOW = 2,\n)#$1  BC_CLOSED_NEXT_SPACE = 017777777777,\n#' \
  "an octal enumerator appended at INT_MAX"
abi refused 's#(\n  BC_CLOSED_NEXT_WINDOW = 2,\n)#$1  BC_CLOSED_NEXT_HUGE = 020000000000,\n#' \
  "an octal enumerator appended past INT_MAX"
abi refused 's#(\n\#define BC_MODIFIER_META 8\n)#$1\#define BC_MODIFIER_ADDED(x) ((x) + 16)\n#' \
  "a function-like macro added"
abi refused 's#(\n\#define BC_MODIFIER_META 8\n)#$1\#define BC_ALIGNED __attribute__((aligned(64)))\n#; s#(\n)(\} bc_api;)#$1  BC_ALIGNED void (*added)(void);\n$2#' \
  "a macro aligning an entry appended to bc_api"
abi refused 's#(\n)(\} bc_host;)#$1  _Pragma("pack(1)") void (*added)(void* context);\n$2#' \
  "a _Pragma on a callback appended to bc_host"
abi refused 's#\nBC_EXPORT void bc_restart\(void\);\n#\n#; s#(\n\#ifdef __cplusplus\n\}\n\#endif\n)#$1BC_EXPORT void bc_restart(void);\n#' \
  "an export moved past extern \"C\"'s end"
pair fits 'typedef enum e {\n  A = -1,\n  B = 0,\n} e;' 'typedef enum e {\n  A = -1,\n  B = 0,\n  C = -5,\n} e;' \
  "a negative enumerator appended to an enum with one"
pair refused 'typedef enum e {\n  A = -1,\n  B = 0,\n} e;' 'typedef enum e {\n  A = -1,\n  B = 0,\n  C = -0x80000000,\n} e;' \
  "a negated unsigned hexadecimal enumerator appended to an enum with a negative one"
pair refused 'typedef enum e {\n  A = -1,\n  B = 0,\n} e;' 'typedef enum e {\n  A = -1,\n  B = 0,\n  C = -020000000000,\n} e;' \
  "a negated unsigned octal enumerator appended to an enum with a negative one"
abi refused 's#\nBC_EXPORT void bc_quit\(void\);\n#\n\#ifdef _WIN32\nBC_EXPORT void bc_quit(void);\n\#endif\n#' \
  "an export moved under #ifdef"
abi refused 's#(\#include <stdint.h>\n)#$1\#include <stdio.h>\n#' "an include added"
abi refused 's#\n(typedef )#\n/* unclosed\n$1#' "a block comment left unclosed"

[ "$failed" = 0 ] || exit 1
echo "ok: core-same.sh keeps the engine for comment edits and refuses it for changed declarations;" \
  "--abi keeps it for appends to bc_host, bc_api and enums and new constants and types."
