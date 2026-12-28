#!/usr/bin/env bash
# Step 2 of the ontoform Action (spec 07, 07.7, plan decision P10): downloads the prebuilt
# binary of the resolved version for this runner from the GitHub Release, checks it against the
# release's SHA256SUMS, and puts it on PATH.
#
# Reads ONTOFORM_VERSION (the resolved version, set by action.yml's `env:`) and RUNNER_OS,
# RUNNER_ARCH, RUNNER_TEMP, GITHUB_PATH and GITHUB_OUTPUT (set by the runner). Writes
# `downloaded` to $GITHUB_OUTPUT: `false` only for a runner with no prebuilt binary or a version
# with no release (HTTP 404), and the `cargo install` steps run instead. Any other download
# error, or a checksum mismatch, fails the run: neither is a fallback.
set -euo pipefail

fail() {
  printf '::error::ontoform: %s\n' "$1"
  exit 1
}

output=${GITHUB_OUTPUT:?GITHUB_OUTPUT is not set}
version=${ONTOFORM_VERSION:?ONTOFORM_VERSION is not set}
temp=${RUNNER_TEMP:?RUNNER_TEMP is not set}

not_downloaded() {
  printf '%s; installing with cargo install\n' "$1"
  printf 'downloaded=false\n' >>"$output"
  exit 0
}

pair="${RUNNER_OS:-}/${RUNNER_ARCH:-}"
case $pair in
  Linux/X64) target=x86_64-unknown-linux-gnu ;;
  macOS/X64) target=x86_64-apple-darwin ;;
  macOS/ARM64) target=aarch64-apple-darwin ;;
  Windows/X64) target=x86_64-pc-windows-msvc ;;
  *) not_downloaded "no prebuilt ontoform for $pair" ;;
esac
name=ontoform-$version-$target
if [ "$target" = x86_64-pc-windows-msvc ]; then
  archive=$name.zip
  binary=ontoform.exe
else
  archive=$name.tar.gz
  binary=ontoform
fi
base=https://github.com/DKDVE/ontoform/releases/download/v$version
work=$temp/ontoform-download
rm -rf "$work"
mkdir -p "$work"

# Prints the HTTP status of downloading $1 into $2; 000 when no response came at all.
fetch() {
  local code
  # No token: the release is public. With --fail, curl (7.x and 8.x, as on GitHub's runners)
  # still writes the status out for -w; item 17's live AC2 runs confirm it on each runner.
  code=$(curl -fsSL --retry 3 -o "$2" -w '%{http_code}' "$1") || true
  printf '%s' "${code:-000}"
}

code=$(fetch "$base/$archive" "$work/$archive")
case $code in
  200) ;;
  404) not_downloaded "no release asset $archive for ontoform $version (HTTP 404)" ;;
  *) fail "downloading $base/$archive failed (HTTP $code)" ;;
esac
code=$(fetch "$base/SHA256SUMS" "$work/SHA256SUMS")
[ "$code" = 200 ] || fail "downloading $base/SHA256SUMS failed (HTTP $code)"

expected=$(awk -v f="$archive" '$2 == f || $2 == "*" f { print $1; exit }' "$work/SHA256SUMS")
[ -n "$expected" ] || fail "SHA256SUMS of v$version has no line for $archive"
# The archive is hashed from standard input, so the tools print no file name. Given a name with
# a backslash, as $RUNNER_TEMP is on Windows, both escape it and start the line with a backslash,
# which then was compared as part of the hash (spec 19).
if command -v sha256sum >/dev/null 2>&1; then
  actual=$(sha256sum <"$work/$archive" | awk '{ print $1 }')
elif command -v shasum >/dev/null 2>&1; then
  actual=$(shasum -a 256 <"$work/$archive" | awk '{ print $1 }')
else
  fail "neither sha256sum nor shasum is available to check $archive"
fi
[ "$actual" = "$expected" ] || fail "$archive does not match SHA256SUMS (expected $expected, got $actual)"

bin_dir=$temp/ontoform-bin
rm -rf "$bin_dir"
mkdir -p "$bin_dir"
if [ "$target" = x86_64-pc-windows-msvc ]; then
  7z x -y "-o$bin_dir" "$work/$archive" >/dev/null
else
  tar -xzf "$work/$archive" -C "$bin_dir"
fi
# The archive holds one top-level directory, ontoform-<version>-<target>/ (plan, Answer 3). The
# path is $RUNNER_TEMP as the runner gives it, a Windows path on Windows: never converted.
[ -f "$bin_dir/$name/$binary" ] || fail "$archive has no $name/$binary"
printf '%s\n' "$bin_dir/$name" >>"${GITHUB_PATH:?GITHUB_PATH is not set}"
printf 'downloaded ontoform %s for %s\n' "$version" "$target"
printf 'downloaded=true\n' >>"$output"
