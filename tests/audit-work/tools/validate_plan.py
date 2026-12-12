#!/usr/bin/env python3
"""Validate gh/issue_plan.json. Usage: validate_plan.py [--draft]   (--draft: coverage gaps are warnings)
       validate_plan.py --details KEY[,KEY...]   validate gh/issues/<KEY>.json files
       validate_plan.py --batches N              print the new-issue keys in batches of N as JSON"""
import json, os, sys
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from plan_lib import A, jload, world, validate_plan, validate_detail
plan = jload('gh/issue_plan.json')
if plan is None: print('gh/issue_plan.json does not exist'); sys.exit(1)
if '--details' in sys.argv:
    keys = sys.argv[sys.argv.index('--details') + 1].split(','); bad = 0
    for k in keys:
        d = jload(f'gh/issues/{k}.json')
        typ = {i['key']: i.get('type') for i in plan['issues']}.get(k)
        errs = ['file missing or not JSON'] if d is None else (['not a key in the plan'] if typ is None else validate_detail(d, k, epic=(typ == 'Epic')))
        if errs: bad += 1; print(f'{k}: ' + '; '.join(errs))
    print('OK' if not bad else f'{bad} file(s) with problems'); sys.exit(1 if bad else 0)
if '--batches' in sys.argv:
    n = int(sys.argv[sys.argv.index('--batches') + 1])
    keys = [i['key'] for i in plan['issues'] if not i.get('reuse') and not os.path.isfile(f"{A}/gh/issues/{i['key']}.json")] if '--missing' in sys.argv else [i['key'] for i in plan['issues'] if not i.get('reuse')]
    print(json.dumps([keys[i:i + n] for i in range(0, len(keys), n)])); sys.exit(0)
errs, warns, issues, ms = validate_plan(plan, world(), final='--draft' not in sys.argv)
for x in warns: print('warning:', x)
if errs: print(f'{len(errs)} problem(s):'); print('\n'.join(errs)); sys.exit(1)
new = [i for i in issues.values() if not i.get('reuse')]
print(f'OK: {len(ms)} milestones, {len(new)} new issues, {len(issues) - len(new)} reused issues')
