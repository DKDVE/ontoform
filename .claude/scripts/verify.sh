#!/usr/bin/env bash
# Full quality gate for ontoform. Used by /verify and safe to run in CI.
# Extra cargo flags can be passed with VERIFY_CARGO_FLAGS, e.g.
#   VERIFY_CARGO_FLAGS=--ignore-rust-version bash .claude/scripts/verify.sh
set -uo pipefail

cd "$(git rev-parse --show-toplevel 2>/dev/null || pwd)" || exit 1
flags=${VERIFY_CARGO_FLAGS:-}

if [ ! -f Cargo.toml ]; then
  printf 'verify: no Cargo.toml yet, nothing to check\n'
  exit 0
fi

step() {
  local name=$1
  shift
  printf '==> %s\n' "$name"
  if ! "$@"; then
    printf '\nverify: FAILED at "%s"\n' "$name"
    exit 1
  fi
}

# shellcheck disable=SC2086
step "cargo fmt --check" cargo fmt --all -- --check
# shellcheck disable=SC2086
step "cargo clippy" cargo clippy $flags --all-targets --quiet -- -D warnings
# shellcheck disable=SC2086
step "cargo clippy (eval)" cargo clippy $flags --all-targets --features eval --quiet -- -D warnings
# shellcheck disable=SC2086
step "cargo test" cargo test $flags --quiet
# shellcheck disable=SC2086
step "cargo test (eval)" cargo test $flags --features eval --quiet

# Spec 01, AC5: the build without features (the one `check` ships in) has no LLM client,
# MCP server or HTTP stack, and the `check` tests pass in it.
no_llm_in_default_build() {
  local tree
  # No $flags: `cargo tree` rejects the documented --ignore-rust-version.
  tree=$(cargo tree -e normal --no-default-features --prefix none) || return 1
  local found=0 name
  for name in dag-agent rmcp reqwest hyper; do
    if printf '%s\n' "$tree" | grep -q "^$name v"; then
      printf 'the --no-default-features build depends on %s\n' "$name"
      found=1
    fi
  done
  return "$found"
}
step "no LLM crates without features" no_llm_in_default_build
# shellcheck disable=SC2086
step "cargo test check (no default features)" cargo test $flags --no-default-features --test check --quiet

# Spec 05, AC8: no RDF crate in the normal dependencies of any shipped build; oxttl and
# oxrdf are dev-dependencies only. And `export`, which is in every build, passes its tests in
# the build without features.
no_rdf_in_builds() {
  local tree found=0 name features
  for features in "" "--no-default-features" "--no-default-features --features mcp"; do
    # No $flags: `cargo tree` rejects the documented --ignore-rust-version.
    # shellcheck disable=SC2086
    tree=$(cargo tree -e normal $features --prefix none) || return 1
    for name in oxttl oxrdf oxrdfio rio_api rio_turtle 'sophia[a-z_-]*'; do
      if printf '%s\n' "$tree" | grep -q "^$name v"; then
        printf 'the build with "%s" depends on %s\n' "${features:-default features}" "$name"
        found=1
      fi
    done
  done
  return "$found"
}
step "no RDF crates in the shipped builds" no_rdf_in_builds
# shellcheck disable=SC2086
step "cargo test export (no default features)" cargo test $flags --no-default-features --test export --quiet

# Spec 06: `diff` and the Action's scripts pass their tests in the build without features, the
# one the Action installs.
# shellcheck disable=SC2086
step "cargo test diff and action (no default features)" cargo test $flags --no-default-features --test diff --test action --quiet

# Spec 07, AC8: the build without features has no LLM, MCP or database crate, and no build
# ships dag-agent's terminal UI (dag-agent is used with default-features = false).
shipped_dependency_trees() {
  local tree found=0 name locked=()
  # Not all of $flags: `cargo tree` rejects the documented --ignore-rust-version. It does take
  # --locked, so a locked gate (CI, preflight) checks the trees of the committed Cargo.lock.
  case " $flags " in *" --locked "*) locked=(--locked) ;; esac
  tree=$(cargo tree ${locked[@]+"${locked[@]}"} -e normal --no-default-features --prefix none) || return 1
  for name in dag-agent ratatui crossterm rig rig-core rmcp rusqlite; do
    if printf '%s\n' "$tree" | grep -q "^$name v"; then
      printf 'the --no-default-features build depends on %s\n' "$name"
      found=1
    fi
  done
  tree=$(cargo tree ${locked[@]+"${locked[@]}"} -e normal --prefix none) || return 1
  for name in ratatui crossterm; do
    if printf '%s\n' "$tree" | grep -q "^$name v"; then
      printf 'the default build depends on %s\n' "$name"
      found=1
    fi
  done
  return "$found"
}
step "dependency tree of the shipped builds" shipped_dependency_trees

# Spec 04, AC5: the serve code path (`mcp` alone) has nothing that can call an LLM or query a
# database, and the serve tests pass in that build.
no_llm_in_mcp_build() {
  local tree
  # No $flags: `cargo tree` rejects the documented --ignore-rust-version.
  tree=$(cargo tree -e normal --no-default-features --features mcp --prefix none) || return 1
  local found=0 name
  for name in dag-agent rusqlite reqwest hyper; do
    if printf '%s\n' "$tree" | grep -q "^$name v"; then
      printf 'the --no-default-features --features mcp build depends on %s\n' "$name"
      found=1
    fi
  done
  return "$found"
}
step "no LLM or database crates with mcp alone" no_llm_in_mcp_build
# shellcheck disable=SC2086
step "cargo test serve (mcp only)" cargo test $flags --no-default-features --features mcp --test serve --quiet

# Spec 04, plan Answer 3: the library and binary build on the declared MSRV, with and without
# the default features. Ignores VERIFY_CARGO_FLAGS: --ignore-rust-version would defeat it.
# Dev-dependencies are not held to the MSRV.
msrv() {
  local version
  version=$(sed -n 's/^rust-version = "\(.*\)"/\1/p' Cargo.toml)
  if ! rustup run "$version" cargo --version >/dev/null 2>&1; then
    printf 'the %s toolchain is missing: rustup toolchain install %s\n' "$version" "$version"
    return 1
  fi
  cargo "+$version" check --quiet &&
    cargo "+$version" check --quiet --no-default-features --features mcp
}
step "MSRV check" msrv

# Spec 01, AC12: no diagnostic code of the latest release is renamed or removed. Local git
# only; skipped until the first `v*` tag exists.
codes_stable_since_release() {
  local tag
  tag=$(git tag --list 'v*' --sort=-version:refname | head -n 1)
  if [ -z "$tag" ]; then
    printf 'no release tag yet: skipped\n'
    return 0
  fi
  local released missing=0 code
  released=$(git show "$tag:tests/fixtures/codes.txt") || return 1
  while IFS= read -r code; do
    [ -z "$code" ] && continue
    if ! grep -qxF -- "$code" tests/fixtures/codes.txt; then
      printf 'code %s of %s is missing from tests/fixtures/codes.txt\n' "$code" "$tag"
      missing=1
    fi
  done <<<"$released"
  return "$missing"
}
step "codes stable since the last release" codes_stable_since_release

# Offline replay of the committed baseline (spec 00, AC6): no API key, no provider call
# (without --record the inner executor fails every call), and any byte difference from the
# committed report fails the gate.
replay_baseline() {
  local out
  out=$(mktemp) || return 1
  # shellcheck disable=SC2086
  if ! env -u OPENAI_API_KEY cargo run $flags --quiet --features eval -- eval --arm schema >"$out"; then
    rm -f "$out"
    return 1
  fi
  if ! cmp -s "$out" bench/results/schema/report.md; then
    printf 'replay differs from bench/results/schema/report.md:\n'
    diff "$out" bench/results/schema/report.md | head -20
    rm -f "$out"
    return 1
  fi
  rm -f "$out"
}
step "offline replay (schema)" replay_baseline

# Offline replay of all three arms (spec 03, AC2, plan step 10): Markdown and JSON must equal
# the committed reports byte for byte, with no API key and no provider call.
replay_eval() {
  local out format expected
  for format in markdown json; do
    if [ "$format" = markdown ]; then expected=bench/results/eval/report.md; else expected=bench/results/eval/report.json; fi
    out=$(mktemp) || return 1
    # shellcheck disable=SC2086
    if ! env -u OPENAI_API_KEY -u DAG_AGENT_BASE_URL cargo run $flags --quiet --features eval -- eval --format "$format" >"$out"; then
      rm -f "$out"
      return 1
    fi
    if ! cmp -s "$out" "$expected"; then
      printf 'replay differs from %s:\n' "$expected"
      diff "$out" "$expected" | head -20
      rm -f "$out"
      return 1
    fi
    rm -f "$out"
  done
}
step "offline replay (eval)" replay_eval

printf '\nverify: all checks passed (fmt, clippy, tests, check build, export build, diff build, shipped trees, serve build, MSRV, codes, replay)\n'
