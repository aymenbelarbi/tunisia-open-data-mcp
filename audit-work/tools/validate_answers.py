#!/usr/bin/env python3
"""Validate an answers file. Usage: validate_answers.py <answers.json> [expected QIDs comma-separated]"""
import json, sys, os, re
REPO = '/home/user/tn-gov-data-mcp'
A = '/tmp/claude-0/s/915362962993/scratchpad/audit'
DEC = {'DECIDED','UNDECIDED','CONFLICTING','NOT_APPLICABLE'}
IMP = {'IMPLEMENTED','PARTIAL','NOT_IMPLEMENTED','NOT_APPLICABLE'}
EVI = {'TEST_VERIFIED','CODE_VERIFIED','DOCUMENTED_ONLY','INSUFFICIENT','CONFLICTING','NOT_APPLICABLE'}
INV = {'CODE_VERIFIABLE','EXTERNALLY_VERIFIABLE','HUMAN_DECISION_REQUIRED','NOT_APPLICABLE'}
ETYPE = {'code','test','doc','command','external','absence','issue'}
GTYPE = {'Decision','Investigation','Bug','Engineering','Validation','Documentation'}
PRI = {'P0','P1','P2','P3'}
ROLES = {'Product Owner','Technical Lead','Data Steward','Security Owner','Commercial Owner','Legal Counsel'}
QS = {q['question_id']: q for q in json.load(open(f'{A}/questions.json', encoding='utf-8'))}
def nlines(p):
    with open(p,'rb') as f: return sum(1 for _ in f)
def check_ref(errs, w, ref):
    # path[:start[-end]] or path::test_name ; several refs are NOT allowed in one string
    m = re.match(r'^([A-Za-z0-9_./\-]+?)(?:::([A-Za-z0-9_:]+)|:(\d+)(?:-(\d+))?)?$', ref.strip())
    if not m:
        errs.append(f"{w}: ref is not a single repo-relative path[:line[-line]] or path::test_name -> {ref!r}"); return
    p = os.path.join(REPO, m.group(1))
    if not os.path.exists(p):
        errs.append(f"{w}: path does not exist in repo: {m.group(1)}"); return
    if os.path.isfile(p):
        if m.group(3):
            n = nlines(p); s = int(m.group(3)); e = int(m.group(4) or m.group(3))
            if not (1 <= s <= e <= n): errs.append(f"{w}: line range {s}-{e} invalid for {m.group(1)} ({n} lines)")
        if m.group(2):
            name = m.group(2).split('::')[-1]
            src = open(p, encoding='utf-8', errors='replace').read()
            if not re.search(r'\bfn\s+' + re.escape(name) + r'\b', src):
                errs.append(f"{w}: no `fn {name}` in {m.group(1)}")
def main():
    path = sys.argv[1]
    expected = sys.argv[2].split(',') if len(sys.argv) > 2 else None
    try: d = json.load(open(path, encoding='utf-8'))
    except Exception as e: print(f"INVALID JSON: {e}"); sys.exit(1)
    recs = d.get('records')
    if not isinstance(recs, list): print("top-level must be {\"records\": [...]}"); sys.exit(1)
    errs = []; seen = set()
    for i, r in enumerate(recs):
        q = r.get('question_id'); w = f"records[{i}] ({q})"
        if q not in QS: errs.append(f"{w}: unknown question_id"); continue
        if q in seen: errs.append(f"{w}: duplicate question_id")
        seen.add(q)
        for k, allowed in (('decision_status',DEC),('implementation_status',IMP),('evidence_status',EVI),('investigation_class',INV)):
            if r.get(k) not in allowed: errs.append(f"{w}: {k} must be one of {sorted(allowed)}; got {r.get(k)!r}")
        for k, mn in (('current_state',80),('assessment',60),('target_recommendation',40),('validation',30),('status_rationale',30)):
            if not isinstance(r.get(k), str) or len(r[k].strip()) < mn: errs.append(f"{w}: {k} missing or shorter than {mn} chars")
        if r.get('decision_owner') not in ROLES: errs.append(f"{w}: decision_owner must be one of {sorted(ROLES)}")
        cs = r.get('csv_summary') or {}
        for k in ('current_state_summary','assessment','target_recommendation'):
            v = cs.get(k)
            if not isinstance(v, str) or not (20 <= len(v.strip()) <= 400): errs.append(f"{w}: csv_summary.{k} must be 20-400 chars (got {len(v) if isinstance(v,str) else v})")
            elif '\n' in v: errs.append(f"{w}: csv_summary.{k} must be a single line")
        ev = r.get('evidence')
        if not isinstance(ev, list) or not ev: errs.append(f"{w}: evidence must be a non-empty list"); ev = []
        types = set()
        for j, e in enumerate(ev):
            we = f"{w}.evidence[{j}]"
            t = e.get('type'); types.add(t)
            if t not in ETYPE: errs.append(f"{we}: type must be one of {sorted(ETYPE)}"); continue
            if not isinstance(e.get('note'), str) or len(e['note'].strip()) < 10: errs.append(f"{we}: note missing/too short")
            ref = e.get('ref')
            if not isinstance(ref, str) or not ref.strip(): errs.append(f"{we}: ref missing"); continue
            if t in ('code','test','doc'): check_ref(errs, we, ref)
            elif t == 'external':
                if not ref.startswith('http'): errs.append(f"{we}: external ref must be a URL")
            elif t == 'issue':
                if not re.match(r'^#\d+$', ref.strip()): errs.append(f"{we}: issue ref must look like #57")
            elif t in ('command','absence'):
                if len(ref.strip()) < 5: errs.append(f"{we}: ref must be the command that was run")
        es, im, de = r.get('evidence_status'), r.get('implementation_status'), r.get('decision_status')
        if es == 'TEST_VERIFIED' and not (types & {'test','command'}): errs.append(f"{w}: TEST_VERIFIED needs at least one evidence item of type test or command")
        if es == 'CODE_VERIFIED' and not (types & {'code','absence','test','command'}): errs.append(f"{w}: CODE_VERIFIED needs code/absence evidence")
        if es == 'DOCUMENTED_ONLY' and im == 'IMPLEMENTED': errs.append(f"{w}: DOCUMENTED_ONLY evidence cannot support implementation_status IMPLEMENTED")
        if de == 'DECIDED' and not (types & {'doc','issue','code'}): errs.append(f"{w}: DECIDED needs a doc or issue evidence item that records the decision")
        rq = r.get('related_questions')
        if not isinstance(rq, list): errs.append(f"{w}: related_questions must be a list")
        else:
            for x in rq:
                if x not in QS: errs.append(f"{w}: related question {x!r} unknown")
                if x == q: errs.append(f"{w}: related_questions must not include itself")
        gaps = r.get('gaps')
        if not isinstance(gaps, list): errs.append(f"{w}: gaps must be a list"); gaps = []
        for j, g in enumerate(gaps):
            wg = f"{w}.gaps[{j}]"
            if g.get('type') not in GTYPE: errs.append(f"{wg}: type must be one of {sorted(GTYPE)}")
            if g.get('priority') not in PRI: errs.append(f"{wg}: priority must be P0-P3")
            if g.get('owner_role') not in ROLES: errs.append(f"{wg}: owner_role must be one of {sorted(ROLES)}")
            for k, mn in (('title',15),('summary',40),('acceptance',30)):
                if not isinstance(g.get(k), str) or len(g[k].strip()) < mn: errs.append(f"{wg}: {k} missing or shorter than {mn} chars")
            if not re.match(rf'^G-{q}-\d+$', str(g.get('gap_id'))): errs.append(f"{wg}: gap_id must look like G-{q}-1")
        if not gaps and (not isinstance(r.get('no_issue_reason'), str) or len(r['no_issue_reason'].strip()) < 30):
            errs.append(f"{w}: no gaps listed, so no_issue_reason (>=30 chars) is required")
        needs = de in ('UNDECIDED','CONFLICTING') or im in ('PARTIAL','NOT_IMPLEMENTED') or es in ('DOCUMENTED_ONLY','INSUFFICIENT','CONFLICTING')
        if needs and not gaps and not (isinstance(r.get('no_issue_reason'), str) and len(r['no_issue_reason'].strip()) >= 80):
            errs.append(f"{w}: statuses ({de}/{im}/{es}) call for GitHub work: list at least one gap, or give a no_issue_reason of >=80 chars explaining precisely why none is warranted")
        if not isinstance(r.get('external_sources'), list): errs.append(f"{w}: external_sources must be a list (may be empty)")
    if expected is not None:
        miss = [q for q in expected if q not in seen]; extra = [q for q in seen if q not in expected]
        if miss: errs.append(f"missing records for: {', '.join(miss)}")
        if extra: errs.append(f"records for questions not assigned to this file: {', '.join(extra)}")
    if errs:
        print(f"{len(errs)} problem(s):"); print('\n'.join(errs)); sys.exit(1)
    print(f"OK: {len(recs)} records, {sum(len(r['gaps']) for r in recs)} gaps")
main()
