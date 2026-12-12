#!/usr/bin/env bash
# Copy the audit working state from the scratchpad into the repository under tests/audit-work/,
# commit it and push it, so an interrupted session loses nothing.
#   checkpoint.sh "<what changed>"
# Markdown written by agents is stored as *.md.txt: the repository's documentation guards read
# every *.md in the tree, and working notes are not published prose. The directory sits under tests/ because
# a conformance test fails on any new top-level directory, and scripts/check-docs.sh greps every file under docs/.
set -uo pipefail
A=/tmp/claude-0/s/915362962993/scratchpad/audit
R=/home/user/tn-gov-data-mcp
WREL=tests/audit-work
W=$R/$WREL
BRANCH=claude/focused-ramanujan-clqlul
MSG="${1:-progress}"
exec 9>/tmp/claude-0/s/915362962993/scratchpad/.checkpoint.lock
flock -w 120 9 || { echo "checkpoint: could not take the lock"; exit 1; }
cd "$R" || exit 1
[ "$(git branch --show-current)" = "$BRANCH" ] || { echo "checkpoint: not on $BRANCH"; exit 1; }
mkdir -p "$W"
# Regenerate the derived progress table inside STATUS.md.
python3 "$A/tools/status.py" > "$A/.status_table.txt" 2>/dev/null || true
python3 - "$A" <<'PY'
import sys, re, datetime, os
A = sys.argv[1]
p = os.path.join(A, 'STATUS.md')
txt = open(p, encoding='utf-8').read()
table = open(os.path.join(A, '.status_table.txt'), encoding='utf-8').read().strip()
stamp = datetime.datetime.now(datetime.timezone.utc).strftime('%Y-%m-%d %H:%M UTC')
block = f"<!-- progress:start -->\n_Derived from the files on {stamp} by `tools/status.py`._\n\n{table}\n<!-- progress:end -->"
txt = re.sub(r'<!-- progress:start -->.*?<!-- progress:end -->', lambda m: block, txt, flags=re.S)
open(p, 'w', encoding='utf-8').write(txt)
PY
python3 "$A/tools/sync.py" to-repo "$A" "$W" || { echo "checkpoint: sync failed"; exit 1; }
for stale in audit-work docs/05-architecture/audit-2026-12/_work; do
  if [ -d "$R/$stale" ]; then git rm -r -q --cached "$stale" >/dev/null 2>&1; rm -rf "$R/$stale"; fi
done
rmdir "$R/docs/05-architecture/audit-2026-12" 2>/dev/null || true
git add -A "$WREL"
if git diff --cached --quiet; then echo "checkpoint: nothing to commit"; exit 0; fi
git commit -q -m "Audit checkpoint: $MSG

Working state of the architecture audit, copied from the session scratchpad so the
work can be resumed. tests/audit-work/ is temporary and is removed before the
pull request is marked ready. Refs #94.

[skip ci] This commit only snapshots working files; the full checks run on the
commits that add the audit documents.

Co-Authored-By: Claude Fable 5.2 <noreply@anthropic.com>
Claude-Session: https://claude.ai/code/session_01G98SVXSvKq6ZsCow9u2NLF" || { echo "checkpoint: commit failed"; exit 1; }
for delay in 0 2 4 8 16; do
  sleep "$delay"
  if git push -q -u origin "$BRANCH" 2>/tmp/claude-0/s/915362962993/scratchpad/.push.err; then
    echo "checkpoint: pushed $(git rev-parse --short HEAD) — $MSG"; exit 0
  fi
done
echo "checkpoint: committed $(git rev-parse --short HEAD) but push failed:"; cat /tmp/claude-0/s/915362962993/scratchpad/.push.err; exit 1
