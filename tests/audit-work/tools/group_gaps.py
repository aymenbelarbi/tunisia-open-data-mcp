#!/usr/bin/env python3
"""Pre-group the gaps raised by the answer records, so the issue planner starts from candidates rather than a flat list.
Writes gh/gap_groups.json and gh/gap_groups.md."""
import json, os, re, sys
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from plan_lib import A, jload
gaps = jload('synth/gaps.json', [])
def norm(t): return re.sub(r'[^a-z0-9 ]+', ' ', t.lower()).split()
groups = []
for g in gaps:
    ws = set(norm(g['title'])) - {'the', 'a', 'an', 'of', 'for', 'and', 'to', 'in', 'on', 'is', 'no', 'or', 'by', 'with', 'decide', 'define', 'whether'}
    best, score = None, 0.0
    for gr in groups:
        if gr['type'] != g['type']: continue
        s = len(ws & gr['words']) / max(1, len(ws | gr['words']))
        if s > score: best, score = gr, s
    if best is not None and score >= 0.6: best['members'].append(g); best['words'] |= ws
    else: groups.append({'type': g['type'], 'words': set(ws), 'members': [g]})
out = []
for n, gr in enumerate(sorted(groups, key=lambda x: (min(m['category'] for m in x['members']), x['members'][0]['gap_id'])), 1):
    ms = gr['members']
    out.append({'group': f'GG-{n:03d}', 'type': gr['type'], 'title': ms[0]['title'], 'priorities': sorted({m['priority'] for m in ms}),
                'owner_roles': sorted({m['owner_role'] for m in ms}), 'categories': sorted({m['category'] for m in ms}),
                'gap_ids': [m['gap_id'] for m in ms], 'qids': sorted({m['question_id'] for m in ms}),
                'summary': ms[0].get('summary', ''), 'acceptance': ms[0].get('acceptance', ''), 'other_titles': sorted({m['title'] for m in ms[1:]} - {ms[0]['title']})})
os.makedirs(f'{A}/gh', exist_ok=True)
json.dump(out, open(f'{A}/gh/gap_groups.json', 'w', encoding='utf-8'), indent=1, ensure_ascii=False)
md = ['# Candidate groups of gaps (working file, not published)\n', f'{len(gaps)} gaps in {len(out)} candidate groups. A group is only a suggestion: gaps with near-identical titles and the same type.\n']
for g in out:
    md.append(f"## {g['group']} [{g['type']}; {'/'.join(g['priorities'])}; {', '.join(g['owner_roles'])}; categories {g['categories']}] {g['title']}")
    md.append(f"- gaps: {', '.join(g['gap_ids'])}\n- summary: {g['summary'][:500]}\n- acceptance: {g['acceptance'][:300]}")
    if g['other_titles']: md.append('- also titled: ' + ' | '.join(g['other_titles'][:6]))
    md.append('')
open(f'{A}/gh/gap_groups.md', 'w', encoding='utf-8').write('\n'.join(md))
print(f'{len(gaps)} gaps -> {len(out)} groups')
