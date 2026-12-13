#!/usr/bin/env python3
"""Print everything the working records hold about one planned issue, question, gap, finding or risk.
  show.py issue I-012     show.py q Q045     show.py gap G-Q045-1     show.py finding U05-F02     show.py risk R-03
  show.py brief I-012 I-013,I-014   compact blocks for checking the plan"""
import glob, json, os, sys
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from plan_lib import A, jload, world
W = world(); RECS = {}
for p in sorted(glob.glob(f'{A}/answers/C*.json')):
    if not p.endswith('.verified.json'):
        for r in json.load(open(p, encoding='utf-8')).get('records', []): RECS[r['question_id']] = r
def q(qid, full=True):
    Q = W['qids'][qid]; r = RECS.get(qid)
    print(f'\n=== {qid} [{Q["primary_category"]} / {Q["subcategory"]}] {Q["question"]}')
    if not r: print('(no answer record)'); return
    print(f'statuses: decision {r["decision_status"]}; implementation {r["implementation_status"]}; evidence {r["evidence_status"]}; class {r["investigation_class"]}; owner {r["decision_owner"]}')
    print('current state:', r['current_state'] if full else r['csv_summary']['current_state_summary'])
    print('assessment:', r['assessment'] if full else r['csv_summary']['assessment'])
    print('proposed target:', r['target_recommendation'] if full else r['csv_summary']['target_recommendation'])
    print('validation:', r.get('validation', ''))
    if full:
        print('evidence:')
        for e in r.get('evidence', []): print(f'  - [{e["type"]}] {e["ref"]} — {e.get("note", "")}')
def gap(g):
    x = W['gaps'][g]; print(f'\n--- gap {g} [{x["type"]}, {x["priority"]}, {x["owner_role"]}] (from {x["question_id"]}) {x["title"]}\n    summary: {x.get("summary", "")}\n    acceptance: {x.get("acceptance", "")}')
def finding(f):
    x = W['findings'].get(f) or W['debt'].get(f); print(f'\n--- {f}: ' + json.dumps(x, ensure_ascii=False, indent=1))
def risk(r): print(f'\n--- risk {r}: ' + json.dumps(W['risks'][r], ensure_ascii=False, indent=1))
def brief(keys):
    """Compact view for checking the plan: one block per issue, a few lines per item."""
    plan = jload('gh/issue_plan.json'); I = {i['key']: i for i in plan['issues']}
    for key in keys:
        i = I.get(key)
        if not i: print(f'\n##### {key}: no longer in the plan (merged or deleted)'); continue
        print(f'\n##### {key} [{i["type"]}, {i["priority"]}, {i["owner_role"]}] milestone {i.get("milestone")} parent {i.get("parent")}' + (f' REUSES #{i["reuse"]}' if i.get('reuse') else ''))
        print('title:', i['title']); print('summary:', i.get('summary') or i.get('reuse_note', ''))
        if i.get('labels'): print('labels:', ', '.join(i['labels']))
        for b in i.get('blocked_by') or []: print(f'blocked by {b} [{I[b]["type"]}] {I[b]["title"]}')
        kids = [k for k, c in I.items() if c.get('parent') == key]
        if kids: print('children:', ', '.join(kids))
        for g in i.get('gap_ids', []):
            x = W['gaps'][g]; print(f'  gap {g} [{x["type"]}, {x["priority"]}, {x["owner_role"]}] {x["title"]} :: {(x.get("summary") or "")[:260]}')
        for qid in i.get('qids', []):
            r = RECS.get(qid)
            if r: print(f'  {qid} decision {r["decision_status"]}, implementation {r["implementation_status"]}, owner {r["decision_owner"]} :: {W["qids"][qid]["question"][:150]}')
        for f in i.get('finding_ids', []):
            x = W['findings'][f]; print(f'  finding {f} [{x["severity"]}, {x["verdict"]}] {x["file"]}:{x["line_start"]} {x["title"]}')
        for f in i.get('debt_ids', []):
            x = W['debt'][f]; print(f'  debt {f} [{x["type"]}, priority score {x["priority_score"]}] {x["title"]}')
        if i.get('risk_ids'): print('  risks:', ', '.join(f'{r} ({W["risks"][r].get("level") or W["risks"][r].get("rating") or ""})' for r in i['risk_ids']))
        if i.get('adr_ids'): print('  decision records:', ', '.join(i['adr_ids']))
        if i.get('p0_justification'): print('  P0 justification:', i['p0_justification'])
if sys.argv[1] == 'brief': brief([k for a in sys.argv[2:] for k in a.split(',') if k]); sys.exit(0)
kind, key = sys.argv[1], sys.argv[2]
if kind == 'q': q(key)
elif kind == 'gap': gap(key)
elif kind == 'finding': finding(key)
elif kind == 'risk': risk(key)
elif kind == 'issue':
    plan = jload('gh/issue_plan.json'); I = {i['key']: i for i in plan['issues']}; i = I[key]
    print('PLAN ENTRY:', json.dumps(i, ensure_ascii=False, indent=1))
    ms = {m['key']: m for m in plan['milestones']}
    if i.get('milestone'): print('MILESTONE:', ms[i['milestone']]['title'], '—', ms[i['milestone']]['goal'])
    if i.get('parent'): print('PARENT:', i['parent'], I[i['parent']]['title'])
    for b in i.get('blocked_by') or []: print('BLOCKED BY:', b, f'[{I[b]["type"]}]', I[b]['title'], '—', I[b].get('summary', ''))
    for k, c in I.items():
        if c.get('parent') == key: print('CHILD:', k, f'[{c["type"]}, {c["priority"]}]', c['title'])
        if key in (c.get('blocked_by') or []): print('BLOCKS:', k, c['title'])
    for g in i.get('gap_ids', []): gap(g)
    for x in i.get('qids', []): q(x, full=len(i.get('qids', [])) <= 4)
    for f in i.get('finding_ids', []) + i.get('debt_ids', []): finding(f)
    for r in i.get('risk_ids', []): risk(r)
    for a in i.get('adr_ids', []): print(f'\n--- decision record {a}: ' + json.dumps(W['adrs'][a], ensure_ascii=False))
