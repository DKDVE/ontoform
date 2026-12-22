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

# TODO: add a replay step once ontoform has its own committed replay cache and expected
# output (the spec for item 00 or 02 decides where they live). It must run without an API
# key and fail on any byte difference.

printf '\nverify: all checks passed (fmt, clippy, tests)\n'
