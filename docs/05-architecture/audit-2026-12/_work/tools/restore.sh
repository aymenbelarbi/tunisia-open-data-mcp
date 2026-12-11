#!/usr/bin/env bash
# Rebuild the scratchpad working directory from the repository copy in docs/05-architecture/audit-2026-12/_work/.
# Run this first when a new session finds the scratchpad empty.
set -euo pipefail
A=/tmp/claude-0/s/915362962993/scratchpad/audit
W=/home/user/tn-gov-data-mcp/docs/05-architecture/audit-2026-12/_work
[ -d "$W" ] || { echo "no working copy in the repository at $W"; exit 1; }
mkdir -p "$A"
python3 "$W/tools/sync.py" from-repo "$W" "$A"
mkdir -p "$A"/{maps,review,research,answers,synth,scratch,logs,gh,workflows}
cd "$A"
for p in 1 2; do gh api "repos/aymenbelarbi/tn-gov-data-mcp/issues?state=all&per_page=100&page=$p" > issues_p$p.json; done
python3 - <<'PY'
import json
allv = []
for p in (1, 2): allv += json.load(open(f'issues_p{p}.json'))
issues = [i for i in allv if 'pull_request' not in i]
json.dump(issues, open('existing_issues.json', 'w'), indent=1)
with open('existing_issues_open.md', 'w') as f:
    for i in sorted(issues, key=lambda x: x['number']):
        if i['state'] == 'open':
            f.write(f"\n\n# ISSUE #{i['number']} [{i['state']}] {i['title']}\nlabels: {', '.join(l['name'] for l in i['labels'])}\nurl: {i['html_url']}\n\n{i['body'] or ''}\n")
print(len(issues), 'issues restored')
PY
echo "restored to $A"; python3 "$A/tools/status.py"
