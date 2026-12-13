#!/usr/bin/env python3
"""Merge every review file with its verification verdicts into one register.

Reads   review/{U01..U13,X1..X5}.json and the matching *.verified.json
        synth/review_dedupe.json (optional): {"merge": [{"keep": "<id>", "drop": ["<id>", ...], "reason": "..."}]}
Writes  synth/review_all.json : {"findings": [...], "debt": [...], "what_looks_good": [...], "stats": {...}}

Rules: REFUTED items are dropped (kept in stats). An item with no verdict is kept and marked UNVERIFIED so that
nothing unverified is ever presented as verified. The verifier's corrected severity replaces the reviewer's.
Debt priority = (impact + risk) x (6 - effort), as the tech-debt method defines it.
"""
import json, os, sys, glob, collections
A = os.environ.get('AUDIT_DIR', '/tmp/claude-0/s/915362962993/scratchpad/audit')
SEV_ORDER = {'critical': 0, 'high': 1, 'medium': 2, 'low': 3}
def load(p):
    try: return json.load(open(p, encoding='utf-8'))
    except Exception: return None
findings, debt, good, stats = [], [], [], collections.Counter()
sources = {}
for p in sorted(glob.glob(os.path.join(A, 'review', '*.json'))):
    if p.endswith('.verified.json'): continue
    unit = os.path.basename(p)[:-5]
    r = load(p)
    if not r: stats['unreadable_review_files'] += 1; continue
    v = load(p[:-5] + '.verified.json') or {}
    verdicts = {x.get('id'): x for x in v.get('verdicts', [])}
    sources[unit] = {'complete': r.get('complete') is True, 'verified': bool(verdicts), 'summary': r.get('summary', '')}
    for g in r.get('what_looks_good', []): good.append({'unit': unit, 'text': g})
    for f in r.get('findings', []):
        vd = verdicts.get(f['id'])
        verdict = vd['verdict'] if vd else 'UNVERIFIED'
        stats['findings_' + verdict] += 1
        if verdict == 'REFUTED': continue
        f = dict(f); f['unit'] = unit; f['verdict'] = verdict
        f['reviewer_severity'] = f['severity']
        if vd and vd.get('corrected_severity'): f['severity'] = vd['corrected_severity']
        f['verifier_reasoning'] = vd.get('reasoning', '') if vd else ''
        f['how_checked'] = vd.get('how_checked', '') if vd else ''
        findings.append(f)
    for t in r.get('debt', []):
        vd = verdicts.get(t['id'])
        verdict = vd['verdict'] if vd else 'UNVERIFIED'
        stats['debt_' + verdict] += 1
        if verdict == 'REFUTED': continue
        t = dict(t); t['unit'] = unit; t['verdict'] = verdict
        t['priority_score'] = (t['impact'] + t['risk']) * (6 - t['effort'])
        t['verifier_reasoning'] = vd.get('reasoning', '') if vd else ''
        debt.append(t)
# optional de-duplication decided by a reviewer and recorded in a file
dd = load(os.path.join(A, 'synth', 'review_dedupe.json')) or {'merge': []}
drop = {}
for m in dd.get('merge', []):
    for d in m.get('drop', []): drop[d] = m['keep']
known = {x['id'] for x in findings} | {x['id'] for x in debt}
bad = [k for k in list(drop) + list(drop.values()) if k not in known]
if bad: print('dedupe file names unknown ids: ' + ', '.join(sorted(set(bad))), file=sys.stderr)
def apply(items):
    keep = {x['id']: x for x in items if x['id'] not in drop}
    for x in items:
        if x['id'] in drop and drop[x['id']] in keep:
            keep[drop[x['id']]].setdefault('also_reported_as', []).append(x['id'])
    for m in dd.get('merge', []):
        if m.get('residual') and m['keep'] in keep: keep[m['keep']]['merged_residual'] = m['residual']   # a point the dropped report made that the kept one does not
    return list(keep.values())
n0 = (len(findings), len(debt))
findings, debt = apply(findings), apply(debt)
stats['findings_merged_as_duplicates'] = n0[0] - len(findings); stats['debt_merged_as_duplicates'] = n0[1] - len(debt)
findings.sort(key=lambda f: (SEV_ORDER[f['severity']], f['file'], f['line_start']))
debt.sort(key=lambda t: (-t['priority_score'], -t['impact'] - t['risk'], t['id']))
for i, f in enumerate(findings, 1): f['n'] = i
for i, t in enumerate(debt, 1): t['n'] = i
stats['findings_kept'] = len(findings); stats['debt_kept'] = len(debt)
for s in SEV_ORDER: stats['severity_' + s] = sum(1 for f in findings if f['severity'] == s)
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from scrub_review import scrub_item  # paths of throwaway reproduction programs become plain descriptions
for x in findings + debt: scrub_item(x)
out = {'findings': findings, 'debt': debt, 'what_looks_good': good, 'stats': dict(stats), 'sources': sources}
os.makedirs(os.path.join(A, 'synth'), exist_ok=True)
json.dump(out, open(os.path.join(A, 'synth', 'review_all.json'), 'w', encoding='utf-8'), indent=1, ensure_ascii=False)
print(json.dumps(dict(stats), indent=1))
print('sources:', ', '.join(f"{k}{'' if v['complete'] else '(incomplete)'}{'' if v['verified'] else '(unverified)'}" for k, v in sources.items()))
