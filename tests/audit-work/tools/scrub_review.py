#!/usr/bin/env python3
"""Replace references to this audit's throwaway reproduction programs (paths under scratch/) in the
consolidated review with plain descriptions. Idempotent. The programs are not part of the repository;
each finding keeps the command line and the output it observed.
  python3 scrub_review.py            # rewrite synth/review_all.json in place
  python3 scrub_review.py --check    # report leftovers only
"""
import json, os, re, sys, tempfile
A = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
PATH = os.path.join(A, 'synth', 'review_all.json')
P = r'(?:/tmp/claude-0/s/\d+/scratchpad/)?(?:audit/)?scratch/[A-Za-z0-9_.\-/]+[A-Za-z0-9_]'
RULES = [
    (re.compile(r'\s*Source: ' + P + r'\.?'), ''),
    (re.compile(r'Scratch: ' + P + r' mode'), 'Measured with a reproduction program written for this audit, mode'),
    (re.compile(r'\(the technique of ([^;()]+); script ' + P + r'\)'), r'(the technique of \1; driven by a script written for this audit)'),
    (re.compile(r'\(' + P + r'\.py, run_i\.py\)'), '(a harness script written for this audit)'),
    (re.compile(r'Reproduced offline \(' + P + r'\.py; '), 'Reproduced offline with a script written for this audit ('),
    (re.compile(r'Reproduced(?: offline)? \(' + P + r'\.py\)'), 'Reproduced offline with a script written for this audit'),
    (re.compile(r'Scratch run \(' + P + r'\.rs, fold copied verbatim\)'), 'Run of a test program written for this audit (the `fold` function copied verbatim)'),
    (re.compile(r'\s*\(' + P + r'\.rs\)'), ' (test program written for this audit)'),
    (re.compile(r'Scratch run \(' + P + r'\.xlsx: '), 'Run on a workbook generated for this audit ('),
    (re.compile(r'scratch run \(' + P + r'\)'), 'Run of a test crate written for this audit, built against the real types'),
    (re.compile(P + r'\.py \+ ' + P + r'\.'), 'a generator script and a probe program written for this audit.'),
    (re.compile(r'(?m)^' + P + r'\.py N \+ `u06-probe pdf`'), 'Generated N-page files with a script written for this audit and ran the probe program (`u06-probe pdf`)'),
    (re.compile(r'(?m)^' + P + r'\.py \+ probe'), 'Generator script and probe program written for this audit'),
    (re.compile(r'(?m)^' + P + r'\.py (\w+\.xlsx)'), r'Generated workbook `\1` (script written for this audit)'),
    (re.compile(r'(?m)^' + P + r' probe'), 'Probe program written for this audit'),
    (re.compile(r'(?m)^' + P + r'/(\w+\.xlsx)'), r'Generated workbook `\1`'),
    (re.compile(r'Probes: ' + P + r'/(\w+\.csv), (\w+\.csv)\.'), r'Probed with generated files `\1` and `\2`.'),
]
LEFT = re.compile(r'(?:audit/)?scratch/[A-Za-z0-9_.\-/]+|/tmp/claude[^\s]*|scratchpad')
FIELDS = ('title', 'description', 'evidence', 'failure_scenario', 'suggested_fix', 'how_checked', 'verifier_reasoning',
          'business_justification', 'remediation', 'merged_residual')
HOW = [(re.compile(r"Rebuilt the author's scratch repro under " + P + r' \(own target dir\)'), "Rebuilt the author's reproduction program in a separate build directory"),
       (re.compile(r'Re-ran the existing scratch probe \(' + P + r', built against the audit commit\)'), 'Re-ran the probe program written for this audit (built against the audit commit)'),
       (re.compile(r'cargo run of scratch program parse\(\) in ' + P), 'ran the test program written for this audit'),
       (re.compile(r'ran scratch program in ' + P), 'ran a test program written for this audit'),
       (re.compile(r'ran scratch binary ' + P), 'ran the test program written for this audit'),
       (re.compile(r'ran ' + P + r' ->'), 'ran the test program ->'),
       (re.compile(r'Ran cargo run in ' + P + r' \(depends on tn-ckan-client by path\)'), 'Ran a test crate written for this audit (depends on tn-ckan-client by path)'),
       (re.compile(r'Re-ran ' + P + r'\.py'), 'Re-ran the harness script written for this audit'),
       (re.compile(P + r' program output'), 'test program output'),
       (re.compile(P + r' run output'), 'test program output')]
def scrub(text, extra=()):
    for rx, rep in list(RULES) + list(extra):
        text = rx.sub(rep, text)
    return text
def scrub_item(x):
    changed = 0
    for k in FIELDS:
        v = x.get(k)
        if isinstance(v, str):
            new = scrub(v, HOW if k in ('how_checked', 'verifier_reasoning') else ())
            if new != v:
                x[k] = new; changed += 1
    return changed
def leftovers(rv):
    out = []
    for x in rv['findings'] + rv['debt']:
        for k in FIELDS:
            v = x.get(k)
            if isinstance(v, str):
                for m in LEFT.finditer(v):
                    out.append(f"{x['id']}.{k}: ...{v[max(0, m.start() - 60):m.end() + 40]!r}")
    return out
if __name__ == '__main__':
    rv = json.load(open(PATH, encoding='utf-8'))
    if '--check' not in sys.argv:
        n = sum(scrub_item(x) for x in rv['findings'] + rv['debt'])
        fd, tmp = tempfile.mkstemp(dir=os.path.dirname(PATH))
        with os.fdopen(fd, 'w', encoding='utf-8') as f:
            json.dump(rv, f, ensure_ascii=False, indent=1)
        os.replace(tmp, PATH)
        print(f'{n} field(s) rewritten')
    left = leftovers(rv)
    for l in left: print('LEFT', l)
    print('OK: no scratch path left' if not left else f'{len(left)} leftover(s)')
    sys.exit(1 if left else 0)
