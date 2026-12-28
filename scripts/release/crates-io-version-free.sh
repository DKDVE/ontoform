#!/usr/bin/env bash
# Spec 19, 19.7: passes only if crates.io answers HTTP 404 for ontoform at the version given,
# that is, this version is not published yet. Any other answer, or none within 30 seconds,
# fails. crates.io's
# data-access policy asks for an identifying User-Agent.
#
#   bash scripts/release/crates-io-version-free.sh X.Y.Z
set -uo pipefail

version=${1:?usage: crates-io-version-free.sh X.Y.Z}
code=$(curl -sS --max-time 30 -o /dev/null -w '%{http_code}' \
  -H 'User-Agent: ontoform-release-preflight (https://github.com/DKDVE/ontoform)' \
  "https://crates.io/api/v1/crates/ontoform/$version") || code=000
code=${code:-000}
[ "$code" = 404 ] && exit 0
printf 'crates.io answered HTTP %s for ontoform %s\n' "$code" "$version"
exit 1
