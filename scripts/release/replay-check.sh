#!/usr/bin/env bash
# Spec 07, AC9: runs the README's replay command from a clean clone of HEAD, offline and with no
# API key, through the ignored test tests/readme.rs::results_replay_from_readme_command. Takes
# minutes: the clone builds the release binary with LTO.
set -euo pipefail

cd "$(git rev-parse --show-toplevel)"
cargo test --locked --test readme -- --ignored --exact results_replay_from_readme_command
