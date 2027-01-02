#!/usr/bin/env bash
# Every commit in a range references the issue it serves, or says why it does not (ISS-20).
#
#   scripts/check-commit-refs.sh [<base>] [<head>]
#
# A reference is `#<number>` anywhere in the message — `Refs #73`, `Fixes #75` — or the
# marker `[no-issue]` followed by a reason. Merge commits are skipped: they carry the
# references of what they merge.
#
# CONTRIBUTING.md asked for this from the start, and nothing checked it: 133 of the 203
# commits on main between 2026-08-01 and 2026-11-27 named no issue, and only one used a
# closing keyword, so "why did this change" had to be reconstructed from the diff.
#
# With no arguments the range is what this branch has that `origin/main` does not, pushed or
# not: the commits that its pull request will show. It was once what the branch's own upstream
# did not have, and a gate run after a push then found nothing to check (#817). Without an
# `origin/main` the upstream is compared as before. An empty range passes, and the output says
# that it was empty. In CI the workflow passes the pushed range, or the pull request's.
set -euo pipefail

base="${1:-}"
head="${2:-HEAD}"

# A push that creates a branch reports an all-zero `before`; there is no range then,
# only the commit itself.
if [ -z "$base" ] || [ "$base" = "0000000000000000000000000000000000000000" ]; then
  if [ -n "${1:-}" ]; then
    range="$head -1"
  elif git rev-parse --verify --quiet refs/remotes/origin/main >/dev/null; then
    range="origin/main..$head"
  elif upstream=$(git rev-parse --abbrev-ref --symbolic-full-name '@{upstream}' 2>/dev/null); then
    range="$upstream..$head"
  else
    echo "No upstream and no range given: nothing to check."
    exit 0
  fi
else
  range="$base..$head"
fi

# shellcheck disable=SC2086 # `range` is one or two words on purpose.
commits=$(git rev-list --no-merges $range)
if [ -z "$commits" ]; then
  echo "No commits in ${range}: nothing to check."
  exit 0
fi

missing=0
checked=0
for commit in $commits; do
  checked=$((checked + 1))
  message=$(git log -1 --format=%B "$commit")
  if grep -Eq '#[0-9]+' <<<"$message"; then
    continue
  fi
  if grep -Eq '\[no-issue\][[:space:]]*[^[:space:]]' <<<"$message"; then
    continue
  fi
  missing=$((missing + 1))
  echo "::error::$(git log -1 --format='%h %s' "$commit") — references no issue. Add \`Refs #NN\`, or \`[no-issue] <reason>\`."
done

if [ "$missing" -gt 0 ]; then
  echo "$missing of $checked commit(s) in ${range} reference no issue. CONTRIBUTING.md (Commits and PRs) says how."
  exit 1
fi
echo "All $checked commit(s) in ${range} reference an issue."
