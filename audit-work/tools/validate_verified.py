#!/usr/bin/env python3
"""Validate a verification file against its review file.
Usage: validate_verified.py <review.json> <review.verified.json>"""
import json, sys
V = {'CONFIRMED','PLAUSIBLE','REFUTED'}
SEV = {'critical','high','medium','low'}
r = json.load(open(sys.argv[1], encoding='utf-8'))
try: v = json.load(open(sys.argv[2], encoding='utf-8'))
except Exception as e: print(f"INVALID JSON: {e}"); sys.exit(1)
errs = []
want = [f['id'] for f in r['findings']] + [t['id'] for t in r['debt']]
got = {x.get('id'): x for x in v.get('verdicts', [])}
for i in want:
    if i not in got: errs.append(f"missing verdict for {i}")
for i, x in got.items():
    if i not in want: errs.append(f"verdict for unknown id {i}")
    if x.get('verdict') not in V: errs.append(f"{i}: verdict must be one of {sorted(V)}")
    if not isinstance(x.get('reasoning'), str) or len(x['reasoning'].strip()) < 20: errs.append(f"{i}: reasoning missing/too short")
    if not isinstance(x.get('how_checked'), str) or len(x['how_checked'].strip()) < 10: errs.append(f"{i}: how_checked missing/too short")
    if x.get('corrected_severity') not in (None, *SEV): errs.append(f"{i}: corrected_severity must be null or one of {sorted(SEV)}")
if errs: print(f"{len(errs)} problem(s):"); print('\n'.join(errs)); sys.exit(1)
from collections import Counter
print('OK', dict(Counter(x['verdict'] for x in got.values())))
