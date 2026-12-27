#!/usr/bin/env bash
# Spec 07, AC2 and plan decision P4: in a clean container with only the Rust toolchain of
# `rust-version`, installs the unpacked package of package-check.sh with --locked, checks that
# --help lists the five subcommands, and runs `check` on the ACME example. Needs Docker.
set -euo pipefail

# The official Rust image, pinned by digest (looked up on Docker Hub, 2026-12-27). Not -slim
# (rust:1.97.1-slim@sha256:8e8cf8f7fd54a2d23d5a743b3a03f56e26b6c774276c33fa0595111704ebb15c):
# it has no C compiler, and the default build compiles aws-lc-sys with `cc` (plan P4).
IMAGE=rust:1.97.1@sha256:b1b3c9c0d921d7fa0a6d1f9ec7e4eab87f8c8ec97644c3d791450f131dec813f

cd "$(git rev-parse --show-toplevel)"
version=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -n 1)
package=target/package/ontoform-$version

fail() {
  printf 'install-check: %s\n' "$1" >&2
  exit 1
}

command -v docker >/dev/null 2>&1 || fail "Docker is needed and \`docker\` is not on PATH"
docker info >/dev/null 2>&1 || fail "Docker is needed and its daemon does not answer (docker info failed)"
[ -f "$package/Cargo.toml" ] || fail "$package is missing: run scripts/release/package-check.sh first"

work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
cp -R "$package" "$work/ontoform-$version"
rm -rf "$work/ontoform-$version/target"
cp examples/acme/ontology.toml "$work/ontology.toml"
cp bench/acme/DDL/ACME_small.ddl "$work/ACME_small.ddl"

printf 'image: %s\n' "$IMAGE"
docker run --rm -v "$work:/work:ro" -e VERSION="$version" "$IMAGE" bash -euo pipefail -c '
  cp -R /work /tmp/w && cd /tmp/w
  cargo install --locked --path "ontoform-$VERSION" --root /tmp/inst
  export PATH=/tmp/inst/bin:$PATH
  help=$(ontoform --help)
  printf "%s\n" "$help"
  for cmd in check extract serve export diff; do
    printf "%s\n" "$help" | grep -Eq "^  $cmd( |$)" || { echo "--help lacks $cmd"; exit 1; }
  done
  ontoform --version
  ontoform check ontology.toml --ddl ACME_small.ddl
  echo "check: exit 0"
'
printf 'install-check: passed\n'
