#!/usr/bin/env python3
"""Remove internal working labels from the answer records (answers/C*.json), in place and idempotently.

Bare review ids (U05-F02, X3-D01) become reference tokens ([[CR:...]] / [[TD:...]]), following the
de-duplication map; research-note names, batch ids and scratch paths become plain descriptions.
Run it after any stage that edits the answer records; then re-run extract_digest.py and group_gaps.py."""
import glob, json, os, re, sys
A = '/tmp/claude-0/s/915362962993/scratchpad/audit'
rv = json.load(open(f'{A}/synth/review_all.json'))
F = {f['id'] for f in rv['findings']}; D = {d['id'] for d in rv['debt']}
REMAP = {}
for m in json.load(open(f'{A}/synth/review_dedupe.json')).get('merge', []):
    for d in m['drop']: REMAP[d] = m['keep']
ID = re.compile(r'(?<!\[\[CR:)(?<!\[\[TD:)(?<![\w-])((?:U(?:0[1-9]|1[0-3])|X[1-5])-([FD])\d{2})(?![\w-])')
unknown = set()
def ids(s):
    def rep(m):
        x = REMAP.get(m.group(1), m.group(1))
        if x in F: return f'[[CR:{x}]]'
        if x in D: return f'[[TD:{x}]]'
        unknown.add(m.group(1)); return m.group(0)
    s = ID.sub(rep, s)
    s = re.sub(r'(\[\[(?:CR|TD):[^\]]+\]\])(,? and |, | / )\1', r'\1', s)   # "A and A" after a merge
    return s
SUBS = [
 (r'\s*\(via research note R[1-4]\)', ''),
 (r'\(research note R1; not re-verified here\)', '(from the client documentation read for this audit; not re-verified here)'),
 (r',? per research note R1\.', ', according to the MCP specification (see the external sources).'),
 (r'Per research note R1: ', 'Per the MCP specification: '),
 (r'\(per research note, French half legible\)', '(read from the source PDF; only the French half was legible)'),
 (r'per the research note the PDF lists', 'the PDF lists'),
 (r'\((?:per )?research note R1 B[0-9.]+\)', '(as read in the MCP specification for this audit)'),
 (r'\(research note B4\.6\)', '(MCP specification, authorization section, as read for this audit)'),
 (r'the research note records 3\.13\.0 published 2026-12-09', 'the crate registry listed 3.13.0 as published on 2026-12-09 when it was checked for this audit'),
 (r'the research note could not confirm it for non-SSE responses', 'reading the code and tests could not confirm it for non-SSE responses, and no wire capture was made'),
 (r'\(see R3 research on source licences via Legal Counsel\)', '(see the licence questions [[Q057]] to [[Q059]], which need Legal Counsel)'),
 (r'\(see the R3 licence questions\)', '(see the licence questions [[Q057]] to [[Q059]])'),
 (r'\(see R3 source licences category\)', '(see the licence questions [[Q057]] to [[Q059]])'),
 (r'MCP guidance \(R1\)', 'MCP guidance'),
 (r'\(per the research note, read from the PDF\)', '(read from the PDF for this audit)'),
 (r'Inference from R4-type external evidence', 'Inference from external reference sources'),
 (r'Per the research notes: ', 'Per the MCP specification: '),
 (r'\(retrieval and check per the research notes, (2026-12-1\d)\)', r'(retrieved and checked for this audit, \1)'),
 (r'Risk reported by the research notes from fixture data', 'Risk seen in fixture data while reading the reference sources for this audit'),
 (r'\(see Q123 in C11b\)', '(see [[Q123]])'),
 (r'the crafted XLS and PDF from U06 under', 'the crafted XLS and PDF of [[CR:U06-F02]] and [[CR:U06-F01]] under'),
 (r'the crafted U06 inputs are', 'the crafted XLS and PDF inputs of [[CR:U06-F02]] and [[CR:U06-F01]] are'),
 (r'\(U10 finding, #93\)', '([[CR:U10-F07]], #93)'),
 (r'cd scratch/C04b/verify && cargo run --offline -q \(probe (calling|of) ([^)]*)\)', r'a small probe program written for this audit and run with cargo run --offline, \1 \2'),
 (r" -not -path '\./tests/audit-work/\*'", ''),
 (r'grep -niE "privacy\|personal\|PII\|retention" /tmp/claude-0/s/\d+/scratchpad/audit/existing_issues_open\.md', 'grep -niE "privacy|personal|PII|retention" over the bodies of every open GitHub issue, as fetched on 2026-12-11'),
 (r'tail -n 12 /tmp/claude-0/s/\d+/scratchpad/audit/logs/cargo_deny\.tail\.log', 'cargo deny check, run for this audit on 2026-12-11 (last 12 lines of its output)'),
 (r'head -20 /tmp/claude-0/s/\d+/scratchpad/audit/logs/cargo_audit\.log', 'cargo audit, run for this audit on 2026-12-11 (first 20 lines of its output)'),
]
GAP = re.compile(r'(?<!\[\[)(?<![\w-])(G-Q\d{3}-\d+)(?![\w-])')
def fix(s):
    for a, b in SUBS: s = re.sub(a, b, s)
    if ' ' in s: s = GAP.sub(r'[[\1]]', s)   # a gap id in prose becomes a reference to the issue that carries it
    return ids(s)
def walk(o, key=None):
    if isinstance(o, str): return fix(o) if key not in ('question_id', 'gap_id', 'decision_status', 'implementation_status', 'evidence_status', 'investigation_class') else o
    if isinstance(o, list): return [walk(x, key) for x in o]
    if isinstance(o, dict): return {k: walk(v, k) for k, v in o.items()}
    return o
changed = 0
for p in sorted(glob.glob(f'{A}/answers/C*.json')):
    if p.endswith('.verified.json'): continue
    d = json.load(open(p, encoding='utf-8')); before = json.dumps(d, ensure_ascii=False, sort_keys=True)
    d['records'] = [walk(r) for r in d['records']]
    if json.dumps(d, ensure_ascii=False, sort_keys=True) != before:
        json.dump(d, open(p, 'w', encoding='utf-8'), ensure_ascii=False, indent=1); changed += 1
print(f'{changed} answer file(s) changed; ids that could not be mapped: {sorted(unknown) or "none"}')
LEFT = re.compile(r'research note|\bR[1-4]\b(?![-0-9])|scratchpad|/tmp/claude|audit-work|\bC(?:0[1-9]|1[0-2])[a-f]\b|\bU(?:0[1-9]|1[0-3])\b(?!-)|scratch/')
n = 0
for p in sorted(glob.glob(f'{A}/answers/C*.json')):
    if p.endswith('.verified.json'): continue
    for r in json.load(open(p, encoding='utf-8'))['records']:
        for m in LEFT.finditer(json.dumps(r, ensure_ascii=False)):
            n += 1; s = json.dumps(r, ensure_ascii=False); print('LEFT', r['question_id'], s[max(0, m.start() - 70):m.end() + 50])
print(f'{n} internal label(s) left in the answer records')
