#!/usr/bin/env bash
# Spec 07, "Release sequence", items 17 and 19: the checks that must pass on the commit to be
# released before any step that cannot be undone. Runs every check, prints PASS or FAIL for
# each, and exits 1 if any failed. Publishes nothing, tags nothing and pushes nothing. The
# version is Cargo.toml's (spec 19, 19.3), so a release needs no edit here.
set -uo pipefail

cd "$(git rev-parse --show-toplevel)" || exit 1
failed=0

version=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -n 1)
if [ -z "$version" ]; then
  printf 'FAIL: version read from Cargo.toml\n\n'
  printf 'preflight: a check failed; take no step that cannot be undone\n'
  exit 1
fi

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

# Spec 19, the person's plan input: tags are fetched first, then read locally.
fetch_tags() {
  git fetch --quiet --tags origin
}

# Spec 19, 19.7: strictly higher than the newest v* tag, by semver.
version_newer_than_tags() {
  git tag --list 'v*' | bash scripts/release/version-newer.sh "$version"
}

no_tag_yet() {
  if git rev-parse --verify --quiet "refs/tags/v$version" >/dev/null; then
    printf 'tag v%s exists locally\n' "$version"
    return 1
  fi
  local remote
  remote=$(git ls-remote --tags origin "refs/tags/v$version") || return 1
  [ -z "$remote" ] || { printf 'tag v%s exists on origin\n' "$version"; return 1; }
}

gate() {
  VERIFY_CARGO_FLAGS=--locked bash .claude/scripts/verify.sh
}

# Spec 19, 19.7: this version is not on crates.io yet (the name is ours since the first release).
version_not_on_crates_io() {
  bash scripts/release/crates-io-version-free.sh "$version"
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

check "tags fetched from origin" fetch_tags
check "clean tree" clean_tree
check "HEAD equals origin/main" head_is_origin_main
check "version $version higher than the newest v* tag" version_newer_than_tags
check "no tag v$version locally or on origin" no_tag_yet
check "gate with --locked" gate
check "package check (AC1)" bash scripts/release/package-check.sh
check "install check (AC2)" bash scripts/release/install-check.sh
check "replay check (AC9)" bash scripts/release/replay-check.sh
check "version $version not yet on crates.io" version_not_on_crates_io
check "dag-agent states its key-derivation policy" dag_agent_states_key_policy

if [ "$failed" = 0 ]; then
  printf 'preflight: every check passed\n'
else
  printf 'preflight: a check failed; take no step that cannot be undone\n'
fi
exit "$failed"
