#!/usr/bin/env python3
"""Validate synthesis records. Usage: validate_synth.py risks|quality <file.json>"""
import json, os, re, sys
A = os.environ.get('AUDIT_DIR', '/tmp/claude-0/s/915362962993/scratchpad/audit')
Q = {q['question_id'] for q in json.load(open(f'{A}/questions.json', encoding='utf-8'))}
kind, path = sys.argv[1], sys.argv[2]
try: d = json.load(open(path, encoding='utf-8'))
except Exception as e: print('INVALID JSON:', e); sys.exit(1)
errs = []
def text(o, k, mn, w):
    if not isinstance(o.get(k), str) or len(o[k].strip()) < mn: errs.append(f'{w}: {k} missing or shorter than {mn} chars')
def badlink(s, w):
    if re.search(r'\]\(', s): errs.append(f'{w}: contains a closing bracket directly before an opening parenthesis (write tokens, not links)')
gaps = set()
gp = f'{A}/synth/gaps.json'
if os.path.isfile(gp): gaps = {g['gap_id'] for g in json.load(open(gp, encoding='utf-8'))}
if kind == 'risks':
    seen = set()
    text(d, 'introduction', 100, 'top level')
    for i, r in enumerate(d.get('risks', [])):
        w = f"risks[{i}] ({r.get('risk_id')})"
        if not re.fullmatch(r'R-\d{2}', str(r.get('risk_id'))): errs.append(f'{w}: risk_id must look like R-01')
        if r.get('risk_id') in seen: errs.append(f'{w}: duplicate id')
        seen.add(r.get('risk_id'))
        if r.get('rating') not in ('Critical', 'High', 'Medium', 'Low', 'Unknown'): errs.append(f'{w}: rating must be Critical, High, Medium, Low or Unknown')
        if r.get('likelihood') not in ('High', 'Medium', 'Low', 'Unknown'): errs.append(f'{w}: likelihood must be High, Medium, Low or Unknown')
        if r.get('impact') not in ('Critical', 'High', 'Medium', 'Low', 'Unknown'): errs.append(f'{w}: impact must be Critical, High, Medium, Low or Unknown')
        if r.get('confidence') not in ('High', 'Medium', 'Low'): errs.append(f'{w}: confidence must be High, Medium or Low')
        if r.get('owner_role') not in ('Product Owner', 'Technical Lead', 'Data Steward', 'Security Owner', 'Commercial Owner', 'Legal Counsel'): errs.append(f'{w}: owner_role is not one of the six roles')
        for k, mn in (('title', 15), ('likelihood_rationale', 40), ('impact_rationale', 40), ('confidence_rationale', 30), ('cause', 60), ('consequence', 60), ('existing_controls', 30), ('treatment', 60)): text(r, k, mn, w)
        if not isinstance(r.get('affected_qids'), list) or not r['affected_qids']: errs.append(f'{w}: affected_qids must be a non-empty list')
        for q in r.get('affected_qids') or []:
            if q not in Q: errs.append(f'{w}: unknown question {q}')
        if not isinstance(r.get('evidence'), list) or not r['evidence']: errs.append(f'{w}: evidence must be a non-empty list of strings')
        ids = (r.get('gap_ids') or []) + (r.get('finding_ids') or []) + (r.get('debt_ids') or [])
        if not ids: errs.append(f'{w}: give at least one gap_ids, finding_ids or debt_ids entry so the risk can be tied to GitHub work')
        for g in r.get('gap_ids') or []:
            if gaps and g not in gaps: errs.append(f'{w}: unknown gap id {g}')
        badlink(json.dumps(r, ensure_ascii=False), w)
    if len(d.get('risks', [])) < 8: errs.append('fewer than 8 risks: a whole-system audit of this size has more material risks than that')
elif kind == 'quality':
    text(d, 'introduction', 100, 'top level')
    for i, x in enumerate(d.get('qualities', [])):
        w = f"qualities[{i}] ({x.get('name')})"
        if x.get('rating') not in ('STRONG', 'ADEQUATE', 'NEEDS_IMPROVEMENT', 'CRITICAL_GAP', 'NOT_ASSESSED'): errs.append(f'{w}: rating not on the scale')
        if not re.fullmatch(r'[a-z0-9-]+', str(x.get('anchor'))): errs.append(f'{w}: anchor must be lowercase letters, digits and hyphens')
        for k, mn in (('name', 5), ('summary', 40), ('criteria', 60), ('risks', 30), ('not_assessed', 10)): text(x, k, mn, w)
        for k in ('strengths', 'weaknesses'):
            if not isinstance(x.get(k), list) or not x[k]: errs.append(f'{w}: {k} must be a non-empty list of strings, each with its evidence')
        if not isinstance(x.get('qids'), list) or not x['qids']: errs.append(f'{w}: qids must be a non-empty list')
        for q in x.get('qids') or []:
            if q not in Q: errs.append(f'{w}: unknown question {q}')
        badlink(json.dumps(x, ensure_ascii=False), w)
    if len(d.get('qualities', [])) != 13: errs.append(f"expected the 13 qualities the brief lists, got {len(d.get('qualities', []))}")
else: errs.append('kind must be risks or quality')
if errs: print(f'{len(errs)} problem(s):'); print('\n'.join(errs)); sys.exit(1)
print('OK')
