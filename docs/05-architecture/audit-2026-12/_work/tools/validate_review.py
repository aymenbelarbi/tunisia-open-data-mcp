#!/usr/bin/env python3
"""Validate a review findings file. Usage: validate_review.py <file.json>"""
import json, sys, os, re
REPO = '/home/user/tn-gov-data-mcp'
KINDS = {'security','correctness','performance','maintainability','test-gap','doc-drift'}
SEV = {'critical','high','medium','low'}
DEBT = {'code','architecture','test','dependency','documentation','infrastructure'}
def lines_of(path):
    with open(path, 'rb') as f: return sum(1 for _ in f)
def check_loc(errs, where, file, ls, le):
    p = os.path.join(REPO, file)
    if not os.path.isfile(p):
        errs.append(f"{where}: file does not exist in repo: {file}"); return
    n = lines_of(p)
    if not (isinstance(ls,int) and isinstance(le,int) and 1 <= ls <= le <= n):
        errs.append(f"{where}: line range {ls}-{le} invalid for {file} ({n} lines)")
def main():
    path = sys.argv[1]
    errs = []
    try: d = json.load(open(path, encoding='utf-8'))
    except Exception as e:
        print(f"INVALID JSON: {e}"); sys.exit(1)
    for k in ('unit','summary','what_looks_good','findings','debt'):
        if k not in d: errs.append(f"missing top-level key: {k}")
    if errs: print('\n'.join(errs)); sys.exit(1)
    if not isinstance(d['what_looks_good'], list) or not d['what_looks_good']:
        errs.append('what_looks_good must be a non-empty list of strings')
    ids = set()
    for i, f in enumerate(d['findings']):
        w = f"findings[{i}] ({f.get('id')})"
        for k in ('id','kind','title','file','line_start','line_end','severity','description','failure_scenario','evidence','suggested_fix','already_tracked'):
            if k not in f: errs.append(f"{w}: missing {k}")
        if f.get('id') in ids: errs.append(f"{w}: duplicate id")
        ids.add(f.get('id'))
        if f.get('kind') not in KINDS: errs.append(f"{w}: kind must be one of {sorted(KINDS)}")
        if f.get('severity') not in SEV: errs.append(f"{w}: severity must be one of {sorted(SEV)}")
        for k in ('title','description','failure_scenario','evidence','suggested_fix'):
            if not isinstance(f.get(k), str) or len(f.get(k,'').strip()) < 10: errs.append(f"{w}: {k} too short/empty")
        if 'file' in f: check_loc(errs, w, f['file'], f.get('line_start'), f.get('line_end'))
    for i, t in enumerate(d['debt']):
        w = f"debt[{i}] ({t.get('id')})"
        for k in ('id','type','title','locations','description','impact','risk','effort','business_justification','remediation','already_tracked'):
            if k not in t: errs.append(f"{w}: missing {k}")
        if t.get('id') in ids: errs.append(f"{w}: duplicate id")
        ids.add(t.get('id'))
        if t.get('type') not in DEBT: errs.append(f"{w}: type must be one of {sorted(DEBT)}")
        for k in ('impact','risk','effort'):
            if not (isinstance(t.get(k), int) and 1 <= t[k] <= 5): errs.append(f"{w}: {k} must be an integer 1-5")
        if not isinstance(t.get('locations'), list) or not t.get('locations'): errs.append(f"{w}: locations must be a non-empty list")
        for loc in t.get('locations') or []:
            m = re.match(r'^([^:]+?)(?::(\d+)(?:-(\d+))?)?$', str(loc))
            if not m or not os.path.exists(os.path.join(REPO, m.group(1))):
                errs.append(f"{w}: location does not exist in repo: {loc}")
            elif m.group(2) and os.path.isfile(os.path.join(REPO, m.group(1))):
                n = lines_of(os.path.join(REPO, m.group(1)))
                if int(m.group(3) or m.group(2)) > n: errs.append(f"{w}: line beyond end of file: {loc} ({n} lines)")
    if errs:
        print(f"{len(errs)} problem(s):"); print('\n'.join(errs)); sys.exit(1)
    print(f"OK: {len(d['findings'])} findings, {len(d['debt'])} debt items")
main()
