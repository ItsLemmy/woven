#!/bin/bash
set -uo pipefail
head=${1:-HEAD}
git rev-parse -q --verify origin/dev/rework > /dev/null ||
  git fetch -q --no-tags --filter=blob:none origin +refs/heads/dev/rework:refs/remotes/origin/dev/rework ||
  { echo "rework-head: no origin/dev/rework to compare with" >&2; exit 2; }
own=$(git rev-list --first-parent origin/dev/rework ^origin/main) ||
  { echo "rework-head: couldn't list dev/rework's own line" >&2; exit 2; }
first=$(printf '%s\n' "$own" | tail -n 1)
short=$(git rev-parse --short=12 "$head") || exit 2
if [ -n "$first" ] && git merge-base --is-ancestor "$first" "$head"; then
  echo "$short is on the rework line: it has $(git rev-parse --short=12 "$first"), where dev/rework's own line leaves main."
  exit 0
fi
echo "$short isn't on the rework line."
exit 1
