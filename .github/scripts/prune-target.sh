#!/usr/bin/env bash
# Trim a Cargo target dir before it is saved as a CI cache: keep the compiled third-party
# dependencies (the slow part), drop what the next build rewrites anyway or what only bloats
# the cache (final binaries, incremental state, debug symbols, the workspace's own outputs,
# the downloaded crate tarballs).
set -u
target=${1:?usage: prune-target.sh <cargo-target-dir>}

for profile in release fast debug ci; do
  dir=$target/$profile
  [ -d "$dir" ] || continue
  find "$dir" -maxdepth 1 -type f ! -name '.*' -delete
  rm -rf "$dir/incremental" \
    "$dir"/build/browser "$dir"/build/browser-* "$dir"/build/woven-* \
    "$dir"/deps/*browser* "$dir"/deps/*woven_* \
    "$dir"/deps/*.pdb "$dir"/deps/*.exe "$dir"/deps/*.d \
    "$dir"/.fingerprint/browser* "$dir"/.fingerprint/woven-*
done
rm -rf "$HOME/.cargo/registry/cache"
