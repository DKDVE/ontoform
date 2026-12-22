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

printf '\nverify: all checks passed (fmt, clippy, tests, replay)\n'
