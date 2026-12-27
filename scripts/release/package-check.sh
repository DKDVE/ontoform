#!/usr/bin/env bash
# Spec 07, AC1 and plan decision P3: builds and verifies the crate archive on the declared
# toolchain, then checks what it holds. Prints the file list, the file count and the `.crate`
# size in bytes. Never publishes: `cargo publish --dry-run` is the person's step.
set -euo pipefail

cd "$(git rev-parse --show-toplevel)"
toolchain=$(sed -n 's/^rust-version = "\(.*\)"/\1/p' Cargo.toml)
version=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -n 1)
name=ontoform-$version
unpacked=target/package/$name

fail() {
  printf 'package-check: %s\n' "$1" >&2
  exit 1
}

rustup run "$toolchain" cargo --version >/dev/null 2>&1 ||
  fail "the $toolchain toolchain is missing: rustup toolchain install $toolchain"

mkdir -p target
# Builds the archive, unpacks it into target/package/<name>/ and builds it from there.
cargo "+$toolchain" package --locked 2>&1 | tee target/package-check.log
list=$(cargo "+$toolchain" package --locked --list)

problems=0
while IFS= read -r path; do
  [ -z "$path" ] && continue
  case $path in
    bench/* | tests/* | benches/* | docs/* | examples/* | .github/* | .claude/* | *.jsonl | src/lib.rs)
      printf 'packaged but must not be: %s\n' "$path" >&2
      problems=1
      ;;
  esac
  file=$unpacked/$path
  if [ -f "$file" ] && [ "$(wc -c <"$file")" -gt 1000000 ]; then
    printf 'larger than 1,000,000 bytes: %s\n' "$path" >&2
    problems=1
  fi
done <<<"$list"

# A dropped [[test]], [[bench]] or library target leaves no section in the published manifest.
if grep -Eq '^\[(lib|\[test\]|\[bench\])\]' "$unpacked/Cargo.toml"; then
  printf 'the packaged Cargo.toml has a [lib], [[test]] or [[bench]] section\n' >&2
  problems=1
fi
grep -q 'Verifying ' target/package-check.log || fail "cargo package did not verify the archive"
[ "$problems" = 0 ] || fail "the package holds files or targets it must not"

printf '\nfiles:\n%s\n' "$list"
printf 'file count: %s\n' "$(printf '%s\n' "$list" | grep -c .)"
printf '.crate size: %s bytes (target/package/%s.crate)\n' "$(wc -c <"target/package/$name.crate")" "$name"
printf 'toolchain: %s\n' "$toolchain"
