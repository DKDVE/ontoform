#!/usr/bin/env bash
# Spec 19, 19.7: passes only if the version given (X.Y.Z, digits only) is strictly higher than
# every tag read on standard input (one vX.Y.Z per line), comparing major, minor and patch as
# numbers. With no tag it passes. Any malformed tag or version fails; a component has at most
# 9 digits, so the arithmetic cannot overflow.
#
#   git tag --list 'v*' | bash scripts/release/version-newer.sh X.Y.Z
set -uo pipefail

version=${1:-}
if [[ ! $version =~ ^([0-9]{1,9})\.([0-9]{1,9})\.([0-9]{1,9})$ ]]; then
  printf 'the version %s is not X.Y.Z\n' "${version:-(empty)}"
  exit 1
fi
want=("${BASH_REMATCH[1]}" "${BASH_REMATCH[2]}" "${BASH_REMATCH[3]}")

# Succeeds if X.Y.Z $1..$3 is above $4..$6, fails otherwise.
above() {
  local i a b
  for i in 0 1 2; do
    a=$((10#${1:-0}))
    b=$((10#${4:-0}))
    if ((a > b)); then return 0; fi
    if ((a < b)); then return 1; fi
    shift
  done
  return 1
}

newest='' best=(0 0 0)
while IFS= read -r tag; do
  [ -z "$tag" ] && continue
  if [[ ! $tag =~ ^v([0-9]{1,9})\.([0-9]{1,9})\.([0-9]{1,9})$ ]]; then
    printf 'the tag %s is not vX.Y.Z\n' "$tag"
    exit 1
  fi
  this=("${BASH_REMATCH[1]}" "${BASH_REMATCH[2]}" "${BASH_REMATCH[3]}")
  if [ -z "$newest" ] || above "${this[@]}" "${best[@]}"; then
    newest=$tag
    best=("${this[@]}")
  fi
done

if [ -z "$newest" ]; then
  printf 'no v* tag yet\n'
  exit 0
fi
printf 'newest tag %s\n' "$newest"
if above "${want[@]}" "${best[@]}"; then
  exit 0
fi
printf 'the version %s is not higher than %s\n' "$version" "$newest"
exit 1
