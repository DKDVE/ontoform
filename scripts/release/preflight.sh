#!/usr/bin/env bash
# Spec 07, "Release sequence", and item 17: the checks that must pass on the commit to be
# released before any step that cannot be undone. Runs every check, prints PASS or FAIL for
# each, and exits 1 if any failed. Publishes nothing, tags nothing and pushes nothing.
set -uo pipefail

cd "$(git rev-parse --show-toplevel)" || exit 1
failed=0

check() {
  local name=$1
  shift
  printf '==> %s\n' "$name"
  if "$@"; then
    printf 'PASS: %s\n\n' "$name"
  else
    printf 'FAIL: %s\n\n' "$name"
    failed=1
  fi
}

clean_tree() {
  [ -z "$(git status --porcelain)" ] || { git status --short; return 1; }
}

head_is_origin_main() {
  git fetch --quiet origin main || return 1
  local head main
  head=$(git rev-parse HEAD)
  main=$(git rev-parse origin/main)
  [ "$head" = "$main" ] || { printf 'HEAD %s is not origin/main %s\n' "$head" "$main"; return 1; }
}

version_is_0_1_0() {
  local version
  version=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -n 1)
  [ "$version" = 0.1.0 ] || { printf 'Cargo.toml has version %s\n' "$version"; return 1; }
}

no_tag_yet() {
  if git rev-parse --verify --quiet refs/tags/v0.1.0 >/dev/null; then
    printf 'tag v0.1.0 exists locally\n'
    return 1
  fi
  local remote
  remote=$(git ls-remote --tags origin refs/tags/v0.1.0) || return 1
  [ -z "$remote" ] || { printf 'tag v0.1.0 exists on origin\n'; return 1; }
}

gate() {
  VERIFY_CARGO_FLAGS=--locked bash .claude/scripts/verify.sh
}

# crates.io's data-access policy asks for an identifying User-Agent. Only a 404 means the name
# is free; any other answer, a refusal included, fails the check.
name_free_on_crates_io() {
  local code
  code=$(curl -sS -o /dev/null -w '%{http_code}' \
    -H 'User-Agent: ontoform-release-preflight (https://github.com/DKDVE/ontoform)' \
    https://crates.io/api/v1/crates/ontoform) || return 1
  [ "$code" = 404 ] || { printf 'crates.io answered HTTP %s for the crate ontoform\n' "$code"; return 1; }
}

# Decision 1 of the plan: dag-agent's README states that key derivation changes only in a minor
# version.
dag_agent_states_key_policy() {
  local readme
  readme=$(curl -fsSL https://raw.githubusercontent.com/DKDVE/dag-agent/HEAD/README.md) || return 1
  printf '%s\n' "$readme" | tr '\n' ' ' | tr -s ' ' |
    grep -Eiq 'key derivation[^.]*only in a minor (version|release)' ||
    { printf "dag-agent's README does not state that key derivation changes only in a minor version\n"; return 1; }
}

check "clean tree" clean_tree
check "HEAD equals origin/main" head_is_origin_main
check "version is 0.1.0" version_is_0_1_0
check "no tag v0.1.0 locally or on origin" no_tag_yet
check "gate with --locked" gate
check "package check (AC1)" bash scripts/release/package-check.sh
check "install check (AC2)" bash scripts/release/install-check.sh
check "replay check (AC9)" bash scripts/release/replay-check.sh
check "crate name free on crates.io" name_free_on_crates_io
check "dag-agent states its key-derivation policy" dag_agent_states_key_policy

if [ "$failed" = 0 ]; then
  printf 'preflight: every check passed\n'
else
  printf 'preflight: a check failed; take no step that cannot be undone\n'
fi
exit "$failed"
