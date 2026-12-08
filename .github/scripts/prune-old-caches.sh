#!/usr/bin/env bash
# Delete the caches under a key prefix that a fresh save has superseded, so they stop
# counting against the repository's cache quota. Best effort: never fails a build.
# Needs GH_TOKEN with `actions: write`.
set -u
prefix=${1:?usage: prune-old-caches.sh <key-prefix> <keep-key>}
keep=${2:?usage: prune-old-caches.sh <key-prefix> <keep-key>}

ids=$(gh api --paginate "repos/$GITHUB_REPOSITORY/actions/caches?key=$prefix&ref=refs/heads/main&per_page=100" \
  --jq ".actions_caches[] | select(.key != \"$keep\") | .id" 2> /dev/null) || ids=
for id in $ids; do
  gh api -X DELETE "repos/$GITHUB_REPOSITORY/actions/caches/$id" > /dev/null 2>&1 &&
    echo "Deleted superseded cache $id" || echo "::warning::Could not delete cache $id"
done
exit 0
