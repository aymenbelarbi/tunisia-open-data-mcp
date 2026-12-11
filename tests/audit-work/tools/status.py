#!/usr/bin/env python3
"""Derive audit progress from the files that exist. Prints a table; with --json prints machine-readable state.
State is derived, never hand-maintained: an item is done when its output exists and validates."""
import json, os, re, subprocess, sys
A = os.environ.get('AUDIT_DIR', '/tmp/claude-0/s/915362962993/scratchpad/audit')
T = os.path.join(A, 'tools')
UNITS = ['U%02d' % i for i in range(1, 14)]
SWEEPS = ['X1', 'X2', 'X3', 'X4', 'X5']
RESEARCH = {'R1': 'R1-mcp-protocol.md', 'R2': 'R2-tunisian-law.md', 'R3': 'R3-source-licences.md', 'R4': 'R4-tunisia-reference-data.md'}
def run(*cmd):
    try:
        p = subprocess.run(cmd, capture_output=True, text=True, timeout=120)
        return p.returncode == 0, (p.stdout + p.stderr).strip().splitlines()[-1] if (p.stdout + p.stderr).strip() else ''
    except Exception as e:
        return False, str(e)
def map_state(u):
    p = os.path.join(A, 'maps', u + '.md')
    if not os.path.isfile(p): return 'missing'
    txt = open(p, encoding='utf-8', errors='replace').read()
    have = {int(m) for m in re.findall(r'^#{1,4}\s*(\d{1,2})[.)]', txt, re.M)}
    missing = [i for i in range(1, 14) if i not in have]
    if '<!-- MAP-COMPLETE -->' in txt and not missing: return 'done'
    return 'partial (sections missing: %s)' % (','.join(map(str, missing)) or 'none, no completion marker')
def review_state(u):
    p = os.path.join(A, 'review', u + '.json')
    if not os.path.isfile(p): return 'missing'
    ok, msg = run(sys.executable, os.path.join(T, 'validate_review.py'), p)
    try: complete = json.load(open(p, encoding='utf-8')).get('complete') is True
    except Exception: complete = False
    if ok and complete: return 'done (%s)' % msg
    return 'partial (%s%s)' % (msg, '' if complete else '; not marked complete')
def verify_state(u):
    r = os.path.join(A, 'review', u + '.json'); v = os.path.join(A, 'review', u + '.verified.json')
    if not os.path.isfile(v): return 'missing'
    ok, msg = run(sys.executable, os.path.join(T, 'validate_verified.py'), r, v)
    return ('done (%s)' % msg) if ok else ('partial (%s)' % msg)
def research_state(k):
    p = os.path.join(A, 'research', RESEARCH[k])
    if not os.path.isfile(p): return 'missing'
    txt = open(p, encoding='utf-8', errors='replace').read()
    return 'done' if '<!-- RESEARCH-COMPLETE -->' in txt else 'partial (%d chars, no completion marker)' % len(txt)
def answers_state():
    d = os.path.join(A, 'answers'); out = {}
    if os.path.isdir(d):
        for f in sorted(os.listdir(d)):
            if f.endswith('.json') and not f.endswith('.verified.json'):
                ok, msg = run(sys.executable, os.path.join(T, 'validate_answers.py'), os.path.join(d, f))
                vf = os.path.join(d, f[:-5] + '.verified.json'); nv = 0
                if os.path.isfile(vf):
                    try: nv = len(json.load(open(vf, encoding='utf-8')).get('verdicts', []))
                    except Exception: nv = -1
                try: nr = len(json.load(open(os.path.join(d, f), encoding='utf-8')).get('records', []))
                except Exception: nr = 0
                ver = 'not verified' if nv == 0 else ('verification file unreadable' if nv < 0 else ('verified' if nv >= nr else 'verification partial (%d of %d)' % (nv, nr)))
                out[f] = ('valid: ' if ok else 'INVALID: ') + msg + '; ' + ver
    return out
state = {
    'units': {u: {'map': map_state(u), 'review': review_state(u), 'verify': verify_state(u)} for u in UNITS},
    'sweeps': {s: {'review': review_state(s), 'verify': verify_state(s)} for s in SWEEPS},
    'research': {k: research_state(k) for k in RESEARCH},
    'answers': answers_state(),
    'synth': sorted(os.listdir(os.path.join(A, 'synth'))) if os.path.isdir(os.path.join(A, 'synth')) else [],
}
if '--json' in sys.argv:
    print(json.dumps(state, indent=1)); sys.exit(0)
print('| Item | Map | Review | Verification |'); print('|---|---|---|---|')
for u, s in state['units'].items(): print(f"| {u} | {s['map']} | {s['review']} | {s['verify']} |")
for x, s in state['sweeps'].items(): print(f"| {x} (sweep) | n/a | {s['review']} | {s['verify']} |")
print(); print('| Research note | State |'); print('|---|---|')
for k, s in state['research'].items(): print(f"| {k} | {s} |")
print(); print('| Answer file | State |'); print('|---|---|')
for k, s in state['answers'].items(): print(f"| {k} | {s} |")
if not state['answers']: print('| (none yet) | |')
print(); print('Synthesis files: ' + (', '.join(state['synth']) or '(none yet)'))
