#!/usr/bin/env python3
"""Condense the working records into small digests that synthesis agents can read whole.
Writes synth/answers_digest.md, synth/gaps.json, synth/review_digest.md."""
import glob, json, os
A = os.environ.get('AUDIT_DIR', '/tmp/claude-0/s/915362962993/scratchpad/audit')
Q = {q['question_id']: q for q in json.load(open(f'{A}/questions.json', encoding='utf-8'))}
recs = {}
for p in sorted(glob.glob(f'{A}/answers/C*.json')):
    if p.endswith('.verified.json'): continue
    try:
        for r in json.load(open(p, encoding='utf-8')).get('records', []): recs[r['question_id']] = (os.path.basename(p), r)
    except Exception as e: print('unreadable', p, e)
os.makedirs(f'{A}/synth', exist_ok=True)
out, gaps, cat = [], [], None
for q in Q:
    if Q[q]['primary_category'] != cat:
        cat = Q[q]['primary_category']; out.append(f'\n## {cat}\n')
    if q not in recs: out.append(f'### {q} — NOT ANSWERED YET\n'); continue
    f, r = recs[q]; c = r.get('csv_summary', {})
    out.append(f"### {q} ({f}) — {Q[q]['question']}\n"
               f"- statuses: decision {r['decision_status']}; implementation {r['implementation_status']}; evidence {r['evidence_status']}; class {r['investigation_class']}; owner {r['decision_owner']}\n"
               f"- current state: {c.get('current_state_summary', '')}\n- assessment: {c.get('assessment', '')}\n- proposed: {c.get('target_recommendation', '')}")
    for g in r.get('gaps', []):
        out.append(f"- gap {g['gap_id']} [{g['type']}, {g['priority']}, {g['owner_role']}]: {g['title']}")
        gaps.append(dict(g, question_id=q, category=Q[q]['category_number'], question=Q[q]['question'],
                         decision_status=r['decision_status'], implementation_status=r['implementation_status'], evidence_status=r['evidence_status']))
    if not r.get('gaps'): out.append(f"- no gap: {(r.get('no_issue_reason') or '')[:200]}")
    out.append('')
open(f'{A}/synth/answers_digest.md', 'w', encoding='utf-8').write('# Digest of the answer records (working file, not published)\n' + '\n'.join(out))
json.dump(gaps, open(f'{A}/synth/gaps.json', 'w', encoding='utf-8'), indent=1, ensure_ascii=False)
rv = f'{A}/synth/review_all.json'
if os.path.isfile(rv):
    d = json.load(open(rv, encoding='utf-8')); o = ['# Digest of the verified review findings and debt items (working file, not published)\n', '## Findings\n']
    for x in d['findings']:
        o.append(f"- {x['id']} [{x['severity']}, {x['kind']}, {x['verdict']}] {x['file']}:{x['line_start']} — {x['title']}" + (f" (already tracked: {x['already_tracked']})" if x.get('already_tracked') and str(x['already_tracked']).lower() not in ('no', 'none', 'false') else ''))
    o.append('\n## Debt items\n')
    for x in d['debt']:
        o.append(f"- {x['id']} [{x['type']}, impact {x['impact']}, risk {x['risk']}, effort {x['effort']}, priority {x['priority_score']}, {x['verdict']}] {x['title']}" + (f" (already tracked: {x['already_tracked']})" if x.get('already_tracked') and str(x['already_tracked']).lower() not in ('no', 'none', 'false') else ''))
    open(f'{A}/synth/review_digest.md', 'w', encoding='utf-8').write('\n'.join(o) + '\n')
print(f'answers: {len(recs)}/{len(Q)}; gaps: {len(gaps)}')
