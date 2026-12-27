#!/usr/bin/env bash
# Step 3 of the ontoform Action (spec 06, plan decisions P10, P14, P15): runs `ontoform check`,
# fetches the ontology at the base ref, runs `ontoform diff`, writes the job summary, and posts
# or updates one comment on the pull request.
#
# Reads only these variables, set by action.yml's `env:` (P17), besides the runner's own
# GITHUB_REPOSITORY, GITHUB_OUTPUT, GITHUB_STEP_SUMMARY and RUNNER_TEMP:
#   ONTOFORM_ONTOLOGY       the `ontology` input (checked by resolve.sh)
#   ONTOFORM_DDL            the `ddl` input
#   ONTOFORM_BASE_REF       the `base-ref` input (checked by resolve.sh)
#   ONTOFORM_DENY_WARNINGS  the `deny-warnings` input, `true` or not
#   ONTOFORM_COMMENT        the `comment` input, `true` or not
#   ONTOFORM_EVENT_NAME     github.event_name
#   ONTOFORM_HEAD_REPO      the pull request's head repository, owner/name
#   ONTOFORM_PR_NUMBER      the pull request's number
#   GH_TOKEN                the job's token, for `gh` only
set -uo pipefail

# Only `gh` gets the token: `ontoform` runs without it (decided by the person, 2026-12-27).
gh_token=${GH_TOKEN:-}
unset GH_TOKEN
gh() {
  GH_TOKEN=$gh_token command gh "$@"
}

ontology=${ONTOFORM_ONTOLOGY:?}
ddl=${ONTOFORM_DDL:-}
base_ref=${ONTOFORM_BASE_REF:?}
deny_warnings=${ONTOFORM_DENY_WARNINGS:-false}
comment=${ONTOFORM_COMMENT:-true}
event=${ONTOFORM_EVENT_NAME:-}
head_repo=${ONTOFORM_HEAD_REPO:-}
pr_number=${ONTOFORM_PR_NUMBER:-}
repo=${GITHUB_REPOSITORY:?}
tmp=${RUNNER_TEMP:?}

if [ -z "$ddl" ]; then
  printf '::error::ontoform: the `ddl` input is required\n'
  exit 1
fi

# Text written by the pull request's author is printed with workflow commands stopped, so no
# line of it is read as one (P10, "Untrusted text in the log").
token=$(od -An -tx1 -N16 /dev/urandom | tr -d ' \n')
untrusted() {
  printf '::stop-commands::%s\n' "$token"
  cat -- "$1"
  # A last line without a newline would swallow the end marker.
  if [ -s "$1" ] && [ "$(tail -c 1 -- "$1" | od -An -c | tr -d ' ')" != '\n' ]; then
    printf '\n'
  fi
  printf '::%s::\n' "$token"
}

# 1. check, with the DDL (06.17, P18: before diff).
check_args=(check "$ontology" --ddl "$ddl")
if [ "$deny_warnings" = true ]; then
  check_args+=(--deny-warnings)
fi
ontoform "${check_args[@]}" >"$tmp/ontoform-check.txt" 2>&1
check_code=$?
printf 'ontoform check: exit code %s\n' "$check_code"
untrusted "$tmp/ontoform-check.txt"

# 2. The ontology at the base ref (Answer 1): each path segment and the ref percent-encoded.
uri() {
  jq -rn --arg s "$1" '$s|@uri'
}
path=${ontology#./}
encoded=""
IFS=/ read -r -a segments <<<"$path"
for segment in "${segments[@]}"; do
  encoded+="${encoded:+/}$(uri "$segment")"
done
base="$tmp/ontoform-base.toml"
if ! gh api -H "Accept: application/vnd.github.raw" \
  "repos/$repo/contents/$encoded?ref=$(uri "$base_ref")" >"$base" 2>"$tmp/ontoform-gh.txt"; then
  if grep -q 'HTTP 404' "$tmp/ontoform-gh.txt"; then
    # A 404 is either a ref that is not a commit, or a file not present at that commit. A ref
    # that does not resolve fails with exit 2 (decided by the person, 2026-12-27).
    encoded_ref=""
    IFS=/ read -r -a ref_segments <<<"$base_ref"
    for segment in "${ref_segments[@]}"; do
      encoded_ref+="${encoded_ref:+/}$(uri "$segment")"
    done
    if ! gh api "repos/$repo/commits/$encoded_ref" --jq .sha >/dev/null 2>"$tmp/ontoform-gh-ref.txt"; then
      if grep -Eq 'HTTP (404|422)' "$tmp/ontoform-gh-ref.txt"; then
        shown=${base_ref//[$'\r\n']/ }
        printf '::error::ontoform: base-ref `%s` does not resolve to a commit of %s\n' "$shown" "$repo"
        exit 2
      fi
      untrusted "$tmp/ontoform-gh-ref.txt"
      printf '::error::ontoform: could not look up the base ref; see the lines above\n'
      exit 1
    fi
    # P14: the file is not at that commit, as in a pull request that adds the ontology; it is
    # diffed against an empty file.
    : >"$base"
    printf '::notice::ontoform: %s does not exist at the base ref; every entry shows as added\n' "$path"
  else
    untrusted "$tmp/ontoform-gh.txt"
    printf '::error::ontoform: could not fetch the ontology at the base ref; see the lines above\n'
    exit 1
  fi
fi

# 3. diff: JSON decides success (exit 0 or 1) or failure (exit 2); Markdown is the comment.
json="$tmp/ontoform-diff.json"
markdown="$tmp/ontoform-diff.md"
ontoform diff "$base" "$ontology" --format json >"$json" 2>"$tmp/ontoform-diff-err.txt"
diff_code=$?
printf 'diff-json=%s\n' "$json" >>"${GITHUB_OUTPUT:?}"
printf 'ontoform diff: exit code %s\n' "$diff_code"
# Only 0 (no change) and 1 (changes) are results; 2 is an error, anything else a crash.
diff_failed=false
if [ "$diff_code" -ne 0 ] && [ "$diff_code" -ne 1 ]; then
  diff_failed=true
fi
if [ "$diff_failed" = true ]; then
  untrusted "$tmp/ontoform-diff-err.txt"
  printf '::error::ontoform diff failed; see the lines above\n'
  : >"$markdown"
else
  ontoform diff "$base" "$ontology" --format markdown >"$markdown" 2>/dev/null
  ontoform diff "$base" "$ontology" >"$tmp/ontoform-diff.txt" 2>>"$tmp/ontoform-diff-err.txt"
  cat -- "$tmp/ontoform-diff-err.txt" >>"$tmp/ontoform-diff.txt"
  untrusted "$tmp/ontoform-diff.txt"
fi

# The body: a hidden marker, whether check passed, and the diff; cut to fit a comment.
marker="<!-- ontoform-diff: $path -->"
content="$tmp/ontoform-content.md"
{
  if [ "$check_code" -eq 0 ]; then
    printf '`ontoform check` passed.\n\n'
  else
    printf '**`ontoform check` failed** (exit code %s); see the run log.\n\n' "$check_code"
  fi
  if [ "$diff_failed" = true ]; then
    printf '**`ontoform diff` failed** (exit code %s); see the run log.\n' "$diff_code"
  elif [ -s "$markdown" ]; then
    cat -- "$markdown"
  else
    printf 'No changes to the ontology.\n'
  fi
} >"$content"
limit=60000
if [ "$(wc -c <"$content")" -gt "$limit" ]; then
  LC_ALL=C awk -v limit="$limit" '{ n += length($0) + 1; if (n > limit) exit; print }' \
    "$content" >"$content.cut"
  printf '\n_The diff is cut here; the full diff is in the run log._\n' >>"$content.cut"
  mv -- "$content.cut" "$content"
fi
body="$tmp/ontoform-comment.md"
{
  printf '%s\n' "$marker"
  cat -- "$content"
} >"$body"

# P15: the job summary always holds the diff.
if [ -n "${GITHUB_STEP_SUMMARY:-}" ]; then
  cat -- "$content" >>"$GITHUB_STEP_SUMMARY"
fi

# The comment: only on a pull request from this repository, and only when asked for.
result=0
if [ "$check_code" -ne 0 ] || [ "$diff_failed" = true ]; then
  result=1
fi
if [ "$comment" != true ]; then
  printf '::notice::ontoform: `comment` is not true, so no comment is posted\n'
elif [ "$event" != pull_request ] || [ -z "$pr_number" ]; then
  printf '::notice::ontoform: not a pull request, so no comment is posted; the diff is in the job summary\n'
elif [ "$head_repo" != "$repo" ]; then
  printf '::notice::ontoform: pull request from a fork, the diff is in the job summary instead of a comment\n'
elif ! [[ $pr_number =~ ^[0-9]+$ ]]; then
  printf '::error::ontoform: the pull request number is not a number\n'
  result=1
else
  # Every comment, so more than 30 still finds ours; the first by the bot with the marker.
  listing="$tmp/ontoform-comments.tsv"
  if ! gh api --paginate "repos/$repo/issues/$pr_number/comments" \
    --jq '.[] | [.id, .user.login, (.body | split("\n") | .[0])] | @tsv' >"$listing"; then
    printf '::error::ontoform: could not list the pull request comments\n'
    exit 1
  fi
  existing=""
  while IFS=$'\t' read -r id login first; do
    if [ "$login" = "github-actions[bot]" ] && [ "$first" = "$marker" ]; then
      existing=$id
      break
    fi
  done <"$listing"
  if [ -n "$existing" ]; then
    gh api -X PATCH "repos/$repo/issues/comments/$existing" -F "body=@$body" >/dev/null
  else
    gh api -X POST "repos/$repo/issues/$pr_number/comments" -F "body=@$body" >/dev/null
  fi
  if [ $? -ne 0 ]; then
    printf '::error::ontoform: could not post the comment; see the message above\n'
    exit 1
  fi
fi
exit "$result"
