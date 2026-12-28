#!/usr/bin/env bash
# Spec 07, AC4 and plan decision P5: the stripped release binary on this machine, in bytes, with
# the default features and with --no-default-features, each built in its own target directory.
set -euo pipefail

cd "$(git rev-parse --show-toplevel)"
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT

printf 'date: %s\n' "$(date -u +%F)"
printf 'commit: %s\n' "$(git rev-parse HEAD)"
printf 'target: %s\n' "$(rustc -vV | sed -n 's/^host: //p')"
for build in default no-default-features; do
  flags=()
  [ "$build" = no-default-features ] && flags=(--no-default-features)
  # The empty-array form works under `set -u` in bash 3.2 too.
  cargo build --quiet --locked --release ${flags[@]+"${flags[@]}"} --target-dir "$work/$build"
  cp "$work/$build/release/ontoform" "$work/ontoform-$build"
  strip "$work/ontoform-$build"
  printf '%s: %s bytes\n' "$build" "$(wc -c <"$work/ontoform-$build" | tr -d ' ')"
done
