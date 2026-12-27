#!/usr/bin/env bash
# Step 1 of the ontoform Action (spec 06, plan decision P10): resolves the version to install,
# checks the inputs, and finds out whether that version is already on PATH.
#
# Reads only these variables, set by action.yml's `env:` (P17):
#   ONTOFORM_VERSION     the `version` input, possibly empty
#   ONTOFORM_ACTION_REF  the ref the Action is used at (github.action_ref)
#   ONTOFORM_ONTOLOGY    the `ontology` input
#   ONTOFORM_BASE_REF    the `base-ref` input, empty outside a pull request unless given
# Writes `version` and `installed` to $GITHUB_OUTPUT.
set -euo pipefail

fail() {
  printf '::error::ontoform: %s\n' "$1"
  exit 1
}

version=${ONTOFORM_VERSION:-}
ref=${ONTOFORM_ACTION_REF:-}
ontology=${ONTOFORM_ONTOLOGY:-}
base_ref=${ONTOFORM_BASE_REF:-}

# 06.10, 06.11: the version defaults to the Action's own release tag.
if [ -z "$version" ]; then
  release='^v([0-9]+\.[0-9]+\.[0-9]+(-[0-9A-Za-z.-]+)?)$'
  if [[ $ref =~ $release ]]; then
    version=${BASH_REMATCH[1]}
  else
    fail "the \`version\` input is required when the Action is not used at a release tag (it was used at \`$ref\`)"
  fi
fi
if ! [[ $version =~ ^[0-9]+\.[0-9]+\.[0-9]+(-[0-9A-Za-z.-]+)?$ ]]; then
  fail "the \`version\` input must be a version such as 0.1.0, not \`$version\`"
fi

# 06.18: outside a pull request there is no default base.
if [ -z "$base_ref" ]; then
  fail "the \`base-ref\` input is required outside a pull request"
fi

# P10: the path goes into an HTML comment, which `--` or a newline could end.
if [ -z "$ontology" ]; then
  fail "the \`ontology\` input is empty"
fi
case $ontology in
  *--* | *$'\n'* | *$'\r'* | *$'\t'* | *\\*)
    # `--` or a line break could end the HTML comment of the marker; a tab or a backslash would
    # not survive the comment listing, so the marked comment would never be found again.
    fail "the \`ontology\` path must not contain \`--\`, a line break, a tab or a backslash"
    ;;
esac

# Answer 3: an ontoform of exactly this version on PATH is used as it is.
installed=false
if command -v ontoform >/dev/null 2>&1 && [ "$(ontoform --version 2>/dev/null)" = "ontoform $version" ]; then
  installed=true
  printf 'ontoform %s is already on PATH; skipping the install\n' "$version"
fi

{
  printf 'version=%s\n' "$version"
  printf 'installed=%s\n' "$installed"
} >>"${GITHUB_OUTPUT:?GITHUB_OUTPUT is not set}"
