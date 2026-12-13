#!/usr/bin/env python3
"""Render the audit documents from the working records.

  render_docs.py [--strict] [--out <dir>]

Everything a reader sees is produced here from the same records, so the category documents,
the CSV register, the index counts and the roadmap cannot disagree.

Inputs (all under the audit working directory):
  questions.json                         the 252 canonical questions
  answers/C*.json                        one authoritative record per question
  synth/review_all.json                  verified code-review findings and tech-debt items
  synth/review_narrative.json            summary, verdict and phased plan for the two review reports
  synth/category/NN.md                   narrative sections of category document NN (01..12)
  synth/risks.json, synth/quality.json   risk register and quality assessment
  synth/*.md, synth/adr/ADR-*.md         documents passed through with reference tokens resolved
  gh/issue_plan.json, gh/issue_map.json  planned issues and the numbers GitHub gave them

Reference tokens that authors write and this script resolves into links:
  [[Q123]]  [[G-Q123-1]]  [[I-012]]  [[M-A]]  [[R-07]]  [[ADR-0003]]  [[CR:U05-F02]]  [[TD:U05-D01]]  [[#57]]

--strict fails (exit 1) when anything is missing or unresolved; without it, gaps are listed and
placeholders are written, so a partial render can be inspected.
"""
import csv, glob, io, json, os, re, sys, collections

A = os.environ.get('AUDIT_DIR', '/tmp/claude-0/s/915362962993/scratchpad/audit')
REPO = '/home/user/tn-gov-data-mcp'
SLUG = 'aymenbelarbi/tn-gov-data-mcp'
GH = f'https://github.com/{SLUG}'
STRICT = '--strict' in sys.argv
OUT = os.path.join(REPO, 'docs/05-architecture/audit-2026-12')
if '--out' in sys.argv: OUT = sys.argv[sys.argv.index('--out') + 1]
ADR_OUT = os.path.join(os.path.dirname(OUT), 'decisions')
AUDIT_COMMIT = 'ce34489844a60e6f81ae974727da98f8d1a5994b'
AUDIT_DATE = '2026-12-11'
# The repository's count guards (tests/conformance/tests/documented_counts.rs) allow very few documents to
# opt out, so the audit documents carry no historical-count marker: every count they state has to be a real one.
# A file named in COUNT_OPT_OUT (normally none) gets the marker; use it only as a last resort.
COUNT_OPT_OUT = set(a for a in (os.environ.get('AUDIT_COUNT_OPT_OUT') or '').split(',') if a)
HIST_MARKER = ('<!-- historical-count: a dated audit record. Its counts are quoted as they were measured on '
               f'{AUDIT_DATE} at commit {AUDIT_COMMIT[:7]}, so checking them against a later tree would report the record, not a defect. -->\n')
REFUTED_MARKER = ('<!-- refuted-endpoint-documented: this record cites the transport portal API host, which the unanchored pattern in '
                  'check-docs.sh also matches, and quotes refuted endpoints only as evidence. -->')
MARKERS = REFUTED_MARKER
CAT_FILES = {
    1: '01-product-boundary-and-value-proposition.md',
    2: '02-capability-architecture-and-mcp-surface.md',
    3: '03-source-integration-and-data-acquisition.md',
    4: '04-canonical-data-model-and-semantic-interoperability.md',
    5: '05-data-quality-provenance-temporal-semantics-and-usage-rights.md',
    6: '06-data-representation-query-model-and-analytical-execution.md',
    7: '07-workflow-orchestration-results-and-failure-semantics.md',
    8: '08-mcp-protocol-client-interoperability-and-developer-experience.md',
    9: '09-evolution-versioning-and-extensibility.md',
    10: '10-commercial-access-entitlements-and-usage-accounting.md',
    11: '11-security-architecture.md',
    12: '12-performance-architecture.md',
}
DEC = ['DECIDED', 'UNDECIDED', 'CONFLICTING', 'NOT_APPLICABLE']
IMP = ['IMPLEMENTED', 'PARTIAL', 'NOT_IMPLEMENTED', 'NOT_APPLICABLE']
EVI = ['TEST_VERIFIED', 'CODE_VERIFIED', 'DOCUMENTED_ONLY', 'INSUFFICIENT', 'CONFLICTING', 'NOT_APPLICABLE']
INV = ['CODE_VERIFIABLE', 'EXTERNALLY_VERIFIABLE', 'HUMAN_DECISION_REQUIRED', 'NOT_APPLICABLE']
problems = []
def problem(msg):
    if msg not in problems: problems.append(msg)
def delink(x):
    """Inputs are written by agents and must not carry hand-written Markdown links: a relative target would resolve
    against the wrong folder. Keep the label (as code when it is a path); keep links to external addresses."""
    if isinstance(x, str):
        def rep(m):
            label, target = m.group(1), m.group(2)
            if target.startswith(('http://', 'https://')): return m.group(0)
            if '`' in label: return label
            return f'`{label}`' if re.search(r'[/.]', label) and ' ' not in label else label
        return re.sub(r'\[([^\]\n]+)\]\(([^)\s]+)\)', rep, x)
    if isinstance(x, list): return [delink(v) for v in x]
    if isinstance(x, dict): return {k: delink(v) for k, v in x.items()}
    return x
def load_json(path, default=None):
    p = os.path.join(A, path)
    if not os.path.isfile(p):
        problem(f'missing input: {path}'); return default
    try: return delink(json.load(open(p, encoding='utf-8')))
    except Exception as e:
        problem(f'unreadable input: {path}: {e}'); return default
def read(path):
    p = os.path.join(A, path)
    if not os.path.isfile(p):
        problem(f'missing input: {path}'); return None
    return delink(open(p, encoding='utf-8').read())

# ---------------------------------------------------------------- data
QUESTIONS = json.load(open(os.path.join(A, 'questions.json'), encoding='utf-8'))
QMAP = {q['question_id']: q for q in QUESTIONS}
QIDS = [q['question_id'] for q in QUESTIONS]
RECORDS = {}
for p in sorted(glob.glob(os.path.join(A, 'answers', 'C*.json'))):
    if p.endswith('.verified.json'): continue
    try: d = delink(json.load(open(p, encoding='utf-8')))
    except Exception as e:
        problem(f'unreadable answers file {os.path.basename(p)}: {e}'); continue
    for r in d.get('records', []):
        q = r.get('question_id')
        if q in RECORDS: problem(f'{q} answered twice ({RECORDS[q]["_file"]} and {os.path.basename(p)})')
        r['_file'] = os.path.basename(p); RECORDS[q] = r
for q in QIDS:
    if q not in RECORDS: problem(f'no answer record for {q}')
PLAN = load_json('gh/issue_plan.json', {'milestones': [], 'issues': []}) or {'milestones': [], 'issues': []}
IMAP = load_json('gh/issue_map.json', {'issues': {}, 'milestones': {}}) or {'issues': {}, 'milestones': {}}
ISSUES = {i['key']: i for i in PLAN.get('issues', [])}
MILESTONES = {m['key']: m for m in PLAN.get('milestones', [])}
GAP_TO_ISSUE, FIND_TO_ISSUE, DEBT_TO_ISSUE, RISK_TO_ISSUE, ADR_TO_ISSUE = {}, {}, {}, {}, {}
QID_TO_ISSUES = collections.defaultdict(list)
for i in PLAN.get('issues', []):
    for g in i.get('gap_ids', []): GAP_TO_ISSUE.setdefault(g, []).append(i['key'])
    for g in i.get('finding_ids', []): FIND_TO_ISSUE.setdefault(g, []).append(i['key'])
    for g in i.get('debt_ids', []): DEBT_TO_ISSUE.setdefault(g, []).append(i['key'])
    for g in i.get('risk_ids', []): RISK_TO_ISSUE.setdefault(g, []).append(i['key'])
    for g in i.get('adr_ids', []): ADR_TO_ISSUE.setdefault(g, []).append(i['key'])
    for q in i.get('qids', []): QID_TO_ISSUES[q].append(i['key'])
REVIEW = load_json('synth/review_all.json', {'findings': [], 'debt': [], 'what_looks_good': [], 'stats': {}, 'sources': {}})
CR = {f['id']: f for f in REVIEW['findings']}
TD = {t['id']: t for t in REVIEW['debt']}
for f in REVIEW['findings']:
    for alias in f.get('also_reported_as', []): CR.setdefault(alias, f)
for t in REVIEW['debt']:
    for alias in t.get('also_reported_as', []): TD.setdefault(alias, t)
RISKS = load_json('synth/risks.json', {'risks': []}) or {'risks': []}
RISK_IDS = {r['risk_id'] for r in RISKS.get('risks', [])}
ADR_FILES = {}
for p in sorted(glob.glob(os.path.join(A, 'synth', 'adr', 'ADR-*.md'))):
    m = re.match(r'(ADR-\d{4})', os.path.basename(p))
    if m: ADR_FILES[m.group(1)] = os.path.basename(p)

# ---------------------------------------------------------------- links
def issue_number(key):
    m = IMAP.get('issues', {}).get(key)
    return m.get('number') if m else None
def issue_link(key, with_title=False):
    i = ISSUES.get(key)
    n = issue_number(key)
    if not i: problem(f'unknown issue key {key}'); return f'(unknown issue {key})'
    if n is None:
        problem(f'issue {key} has no GitHub number yet'); return f'(issue pending: {i["title"]})'
    s = f'[#{n}]({GH}/issues/{n})'
    return f'{s} {i["title"]}' if with_title else s
def milestone_link(key):
    m = MILESTONES.get(key); n = IMAP.get('milestones', {}).get(key)
    if not m: problem(f'unknown milestone key {key}'); return f'(unknown milestone {key})'
    if not n: problem(f'milestone {key} has no GitHub number yet'); return f'{m["title"]} (milestone pending)'
    return f'[{m["title"]}]({GH}/milestone/{n["number"]})'
def qlink(q, here_cat_file=None, prefix=''):
    if q not in QMAP: problem(f'reference to unknown question {q}'); return q
    f = CAT_FILES[QMAP[q]['category_number']]
    return f'[{q}]({prefix}{"" if f == here_cat_file else f}#{q.lower()})'
def issues_for_question(q):
    """Issue keys that track a question: via its gaps, or by naming the question directly."""
    keys = []
    for g in (RECORDS.get(q) or {}).get('gaps', []):
        ks = GAP_TO_ISSUE.get(g['gap_id'])
        if not ks: problem(f'gap {g["gap_id"]} is not assigned to any issue in the plan')
        for k in ks or []:
            if k not in keys: keys.append(k)
    for k in QID_TO_ISSUES.get(q, []):
        if k not in keys: keys.append(k)
    return keys
TOKEN = re.compile(r'\[\[(?!(?:bench|bin|test|example)\]\]|:)([^\[\]]+)\]\]')
def resolve(text, here, adr=False):
    """Replace [[...]] tokens. `here` is the output file name; ADR files live one directory away."""
    to_audit = '../audit-2026-12/' if adr else ''
    to_adr = '' if adr else '../decisions/'
    def rep(m):
        t = m.group(1).strip()
        if re.fullmatch(r'Q\d{3}', t): return qlink(t, None if adr else here, to_audit)
        if re.fullmatch(r'G-Q\d{3}-\d+', t):
            ks = GAP_TO_ISSUE.get(t)
            if not ks: problem(f'{here}: gap {t} is not assigned to any issue'); return f'(no issue for {t})'
            return ', '.join(issue_link(k) for k in ks)
        if t in ISSUES: return issue_link(t)
        if t in MILESTONES: return milestone_link(t)
        if re.fullmatch(r'R-\d{2,3}', t):
            if t not in RISK_IDS: problem(f'{here}: unknown risk {t}')
            return f'[{t}]({to_audit}architecture-risk-register.md#{t.lower()})'
        if re.fullmatch(r'ADR-\d{4}', t):
            if t not in ADR_FILES: problem(f'{here}: unknown ADR {t}'); return t
            return f'[{t}]({to_adr}{ADR_FILES[t]})'
        if t.startswith('CR:'):
            f = CR.get(t[3:])
            if not f: problem(f'{here}: unknown or refuted review finding {t}'); return f'(finding {t[3:]})'
            return f'[CR-{f["n"]:03d}]({to_audit}code-review.md#cr-{f["n"]:03d})'
        if t.startswith('TD:'):
            d = TD.get(t[3:])
            if not d: problem(f'{here}: unknown or refuted debt item {t}'); return f'(debt item {t[3:]})'
            return f'[TD-{d["n"]:03d}]({to_audit}tech-debt-register.md#td-{d["n"]:03d})'
        if re.fullmatch(r'#\d+', t): return f'[{t}]({GH}/issues/{t[1:]})'
        if t.startswith('ISSUES-FOR:'):
            ref = t[len('ISSUES-FOR:'):]
            ks = list(ADR_TO_ISSUE.get(ref, [])) + list(RISK_TO_ISSUE.get(ref, []))
            if not ks: problem(f'{here}: no issue in the plan is linked to {ref}'); return '(no issue yet)'
            return ', '.join(issue_link(k, True) for k in ks)
        problem(f'{here}: unresolved token [[{t}]]'); return m.group(0)
    text = re.sub(r'`(\[\[[^\[\]`]+\]\])`', r'\1', text)   # a token inside a code span would not become a link
    return TOKEN.sub(rep, text)
def cell(s):
    return str(s).replace('|', '\\|').replace('\n', ' ').strip()
def code(s):
    return '`' + str(s).replace('`', "'") + '`'
LIST_RE = re.compile(r'^\s*([-*+]|\d+[.)])\s+\S')
def _outside_code(line, fn):
    """Apply fn to the parts of a line that are not inside backtick code spans."""
    parts = re.split(r'(`+[^`]*`+)', line)
    return ''.join(x if i % 2 else fn(x) for i, x in enumerate(parts))
def _inside_code(line, fn):
    parts = re.split(r'(`+[^`]*`+)', line)
    return ''.join(fn(x) if i % 2 else x for i, x in enumerate(parts))
def tidy(text):
    """Make generated and agent-written Markdown render reliably on GitHub: escape pipes inside code spans in
    table rows, keep headings and lists apart from surrounding text, and bracket bare addresses."""
    out, fence = [], False
    for line in text.split('\n'):
        if re.match(r'^\s*(```|~~~)', line):
            if not fence and out and out[-1].strip(): out.append('')
            fence = not fence; out.append(line); continue
        if fence: out.append(line); continue
        prev = out[-1] if out else ''
        if line.lstrip().startswith('|'):
            line = _inside_code(line, lambda c: re.sub(r'(?<!\\)\|', r'\\|', c))
        elif re.match(r'^#{1,6}\s', line):
            if prev.strip(): out.append('')
        elif LIST_RE.match(line):
            if prev.strip() and not LIST_RE.match(prev) and not prev.startswith((' ', '\t')): out.append('')
        elif line.strip() and not line.startswith((' ', '\t')):
            if re.match(r'^#{1,6}\s', prev): out.append('')
        line = _outside_code(line, lambda t: re.sub(r'(?<![<(\["\'])\bhttps?://[^\s<>()\[\]|]+[^\s<>()\[\]|.,;:!?\'"]', lambda m: '<' + m.group(0) + '>', t))
        # a bare host name or address is auto-linked by GitHub and flagged by the linter: show it as code
        line = _outside_code(line, lambda t: re.sub(r'(?<![\w/.@<:-])(www\.[A-Za-z0-9-]+(?:\.[A-Za-z0-9-]+)+|[A-Za-z0-9._%+-]+@[A-Za-z0-9-]+(?:\.[A-Za-z0-9-]+)+)(?![\w>/@-])', lambda m: '`' + m.group(1) + '`', t))
        out.append(line)
    return '\n'.join(out)
written = []
BARE_ID = re.compile(r'(?<![\w#-])((?:U(?:0[1-9]|1[0-3])|X[1-5])-[FD]\d{2})(?![\w-])')
def publish_ids(text, adr=False, plain=False, where=''):
    """A review item is published under its CR- or TD- number; a working id that slipped into any text becomes that reference."""
    to_audit = '../audit-2026-12/' if adr else ''
    def rep(m):
        x = m.group(1)
        if x in CR: n = CR[x]['n']; return f'CR-{n:03d}' if plain else f'[CR-{n:03d}]({to_audit}code-review.md#cr-{n:03d})'
        if x in TD: n = TD[x]['n']; return f'TD-{n:03d}' if plain else f'[TD-{n:03d}]({to_audit}tech-debt-register.md#td-{n:03d})'
        problem(f'{where}: review id {x} is not a published finding or debt item'); return 'a review item that was not confirmed'
    text = re.sub(r'`((?:U(?:0[1-9]|1[0-3])|X[1-5])-[FD]\d{2})`', r'\1', text)
    return BARE_ID.sub(rep, text)
def plain_tokens(text):
    """For the CSV: reference tokens become plain published identifiers."""
    def rep(m):
        t = m.group(1).strip()
        if t.startswith('CR:') and t[3:] in CR: return f'CR-{CR[t[3:]]["n"]:03d}'
        if t.startswith('TD:') and t[3:] in TD: return f'TD-{TD[t[3:]]["n"]:03d}'
        if re.fullmatch(r'G-Q\d{3}-\d+', t):
            ns = [f'#{issue_number(k)}' for k in GAP_TO_ISSUE.get(t, []) if issue_number(k) is not None]
            return ', '.join(ns) if ns else 'the gap recorded for ' + t[2:6]
        if t in ISSUES: return f'#{issue_number(t)}' if issue_number(t) is not None else ISSUES[t].get('title', t)
        return t
    return publish_ids(TOKEN.sub(rep, text), plain=True, where='question-register.csv')
NOT_PUBLISHABLE = re.compile(r'(?<![\w-])G-Q\d{3}-\d+(?![\w-])|\bGG-\d{3}\b|(?<![\w-])I-\d{3}(?![\w-])|research note R[1-4]|scratchpad|/tmp/claude|tests/audit-work|(?<![\w-])C(?:0[1-9]|1[0-2])[a-f](?![\w-])|\[\[(?!(?:bench|bin|test|example)\]\]|:)[^\]]*\]\]|(?<![\w/.-])(?:audit/)?scratch/[A-Za-z0-9_.-]+|\b(?:the digest|answers digest|review digest)\b')
def check_publishable(name, text):
    for m in NOT_PUBLISHABLE.finditer(text):
        problem(f'{name}: internal label or unresolved token in published text: ...{text[max(0, m.start() - 40):m.end() + 30]!r}')
def write(name, text, adr=False):
    d = ADR_OUT if adr else OUT
    os.makedirs(d, exist_ok=True)
    text = re.sub(r'<!-- [A-Z0-9-]+-COMPLETE -->\n?', '', text)
    text = publish_ids(text, adr=adr, where=name)
    check_publishable(name, text)
    text = tidy(text)
    text = re.sub(r'\n{3,}', '\n\n', text).rstrip() + '\n'
    open(os.path.join(d, name), 'w', encoding='utf-8').write(text)
    written.append(os.path.join(os.path.relpath(d, REPO), name))
def head(title, intro=''):
    return f'# {title}\n\n{MARKERS}\n\n{intro}\n\n' if intro else f'# {title}\n\n{MARKERS}\n\n'
def counts(recs, key, order):
    c = collections.Counter(r.get(key) for r in recs)
    return [c.get(k, 0) for k in order]
def status_table(groups):
    """groups: list of (label, records). One table per status dimension, rows are groups."""
    out = []
    for title, key, order in (('Decision status', 'decision_status', DEC), ('Implementation status', 'implementation_status', IMP),
                              ('Evidence status', 'evidence_status', EVI), ('Investigation class', 'investigation_class', INV)):
        out.append(f'{title}:\n')
        out.append('| Scope | Questions | ' + ' | '.join(code(k) for k in order) + ' |')
        out.append('|---|---:|' + '---:|' * len(order))
        for label, recs in groups:
            out.append(f'| {label} | {len(recs)} | ' + ' | '.join(str(n) for n in counts(recs, key, order)) + ' |')
        out.append('')
    return '\n'.join(out)

# ---------------------------------------------------------------- category documents
def evidence_line(e):
    t, ref, note = e['type'], e['ref'].strip(), e['note'].strip()
    if t == 'external': shown = f'<{ref}>'
    elif t == 'issue': shown = f'[{ref}]({GH}/issues/{ref[1:]})'
    else: shown = code(ref)
    return f'- {t} — {shown} — {note}'
def github_work(q, r):
    keys = issues_for_question(q)
    if keys:
        lines = []
        for k in keys:
            i = ISSUES[k]
            ms = f' — milestone {milestone_link(i["milestone"])}' if i.get('milestone') else ''
            reuse = ' (existing issue, reused)' if i.get('reuse') else ''
            lines.append(f'- {issue_link(k, True)}{reuse} — {i.get("type", "")} {i.get("priority", "")}{ms}')
        return '\n'.join(lines)
    reason = (r.get('no_issue_reason') or '').strip()
    if not reason: problem(f'{q}: no issue and no reason given'); reason = '(reason not recorded)'
    return f'No issue: {reason}'
def render_record(q, here):
    Q = QMAP[q]; r = RECORDS.get(q)
    out = [f'<a id="{q.lower()}"></a>', f'### {q} — {Q["question"]}', '']
    if not r:
        out.append('_No answer record yet._'); return '\n'.join(out)
    out += ['| Field | Value |', '|---|---|',
            f'| Subcategory | {cell(Q["subcategory"])} |',
            f'| Decision status | {code(r["decision_status"])} |',
            f'| Implementation status | {code(r["implementation_status"])} |',
            f'| Evidence status | {code(r["evidence_status"])} |',
            f'| Investigation class | {code(r["investigation_class"])} |',
            f'| Decision owner (role) | {cell(r["decision_owner"])} |', '',
            f'**Why these statuses.** {r["status_rationale"].strip()}', '',
            '**Current state (fact).**', '', r['current_state'].strip(), '',
            '**Evidence.**', ''] + [evidence_line(e) for e in r['evidence']] + ['',
            '**Assessment.**', '', r['assessment'].strip(), '',
            '**Target recommendation (proposal, not an approved decision).**', '', r['target_recommendation'].strip(), '',
            f'**Validation.** {r["validation"].strip()}', '']
    if r.get('external_sources'):
        out += ['**External sources.**', ''] + [f'- {s}' for s in r['external_sources']] + ['']
    if r.get('related_questions'):
        out += ['**Related questions.** ' + ', '.join(qlink(x, here) for x in r['related_questions']), '']
    out += ['**GitHub work.**', '', github_work(q, r), '']
    return resolve('\n'.join(out), here)
def render_category(n):
    here = CAT_FILES[n]
    qs = [q for q in QIDS if QMAP[q]['category_number'] == n]
    name = QMAP[qs[0]]['primary_category']
    recs = [RECORDS[q] for q in qs if q in RECORDS]
    narrative = read(f'synth/category/{n:02d}.md') or '_Narrative sections not written yet._'
    narrative = re.sub(r'^# .*\n', '', narrative.strip(), count=1)  # the title is ours
    parts = [head(f'{name}',
                  f'Audit of {AUDIT_DATE} at commit `{AUDIT_COMMIT[:7]}`. This document is the single authoritative home of '
                  f'questions {qs[0]} to {qs[-1] if int(qs[-1][1:]) - int(qs[0][1:]) == len(qs) - 1 else "…"}'
                  f'{"" if int(qs[-1][1:]) - int(qs[0][1:]) == len(qs) - 1 else " (" + ", ".join(qs) + ")"}: {len(qs)} questions. '
                  'Facts, inferences, recommendations and decisions are kept apart: every recommendation here is a proposal '
                  'until an accountable owner approves it. Index: [README](README.md).')]
    parts.append(resolve(narrative, here))
    parts.append('\n## Status of the questions in this category\n')
    subs = []
    for q in qs:
        if QMAP[q]['subcategory'] not in subs: subs.append(QMAP[q]['subcategory'])
    groups = [('All', recs)] + [(s, [RECORDS[q] for q in qs if q in RECORDS and QMAP[q]['subcategory'] == s]) for s in subs]
    parts.append(status_table(groups))
    parts.append('\n## Answer records\n')
    last = None
    for q in qs:
        if QMAP[q]['subcategory'] != last:
            last = QMAP[q]['subcategory']; parts.append(f'\n## {last}\n')
        parts.append(render_record(q, here)); parts.append('\n---\n')
    # GitHub work index for the category
    keys = []
    for q in qs:
        for k in issues_for_question(q):
            if k not in keys: keys.append(k)
    parts.append('\n## GitHub issues and milestones for this category\n')
    if keys:
        parts.append('| Issue | Type | Priority | Milestone | Questions in this category |\n|---|---|---|---|---|')
        for k in keys:
            i = ISSUES[k]
            mine = [q for q in qs if k in issues_for_question(q)]
            parts.append(f'| {issue_link(k, True)} | {i.get("type", "")} | {i.get("priority", "")} | '
                         f'{milestone_link(i["milestone"]) if i.get("milestone") else "—"} | {", ".join(qlink(q, here) for q in mine)} |')
    else:
        parts.append('_No issue is linked to this category yet._')
    write(here, '\n'.join(parts))

# ---------------------------------------------------------------- CSV register
def render_csv():
    cols = ['question_id', 'primary_category', 'subcategory', 'question', 'decision_status', 'implementation_status', 'evidence_status',
            'investigation_class', 'current_state_summary', 'assessment', 'target_recommendation', 'decision_owner', 'evidence_paths',
            'external_sources', 'validation', 'github_issue_urls', 'milestone', 'authoritative_answer', 'related_questions']
    buf = io.StringIO(newline='')
    w = csv.writer(buf, quoting=csv.QUOTE_ALL, lineterminator='\n')
    w.writerow(cols)
    for q in sorted(QIDS):   # the register is in question-id order; the category documents keep the bank's order
        Q = QMAP[q]; r = RECORDS.get(q)
        if not r: continue
        keys = issues_for_question(q)
        urls = [f'{GH}/issues/{issue_number(k)}' for k in keys if issue_number(k) is not None]
        ms = []
        for k in keys:
            m = ISSUES[k].get('milestone')
            if m and MILESTONES.get(m) and MILESTONES[m]['title'] not in ms: ms.append(MILESTONES[m]['title'])
        ext = list(r.get('external_sources') or []) + [e['ref'] for e in r['evidence'] if e['type'] == 'external']
        ext = list(dict.fromkeys(ext))
        one = lambda s: plain_tokens(re.sub(r'\s+', ' ', str(s)).strip())
        w.writerow([q, Q['primary_category'], Q['subcategory'], Q['question'], r['decision_status'], r['implementation_status'],
                    r['evidence_status'], r['investigation_class'], one(r['csv_summary']['current_state_summary']),
                    one(r['csv_summary']['assessment']), one(r['csv_summary']['target_recommendation']), r['decision_owner'],
                    '; '.join(e['ref'].strip() for e in r['evidence'] if e['type'] in ('code', 'test', 'doc')), '; '.join(one(x) for x in ext),
                    one(r['validation']), '; '.join(urls) if urls else 'none: ' + one(r.get('no_issue_reason') or ''),
                    '; '.join(ms), f'{CAT_FILES[Q["category_number"]]}#{q.lower()}', '; '.join(r.get('related_questions') or [])])
    os.makedirs(OUT, exist_ok=True)
    open(os.path.join(OUT, 'question-register.csv'), 'w', encoding='utf-8', newline='').write(buf.getvalue())
    written.append(os.path.join(os.path.relpath(OUT, REPO), 'question-register.csv'))

# ---------------------------------------------------------------- traceability
CONSOLIDATION = '''| Earlier question set/theme | Canonical coverage |
|---|---|
| Initial general architecture questions: product abstraction, tool organization, normalization, cross-dataset relationships, canonical model, quality, synchronization, versioning, provenance, MCP primitives, query features, large responses, identity, metering, abuse and tenant separation | Categories 1–10; especially Q001–Q111, with relevant security controls in Q112–Q174 and performance considerations in Q175–Q238 |
| Refined general architecture questions: abstraction boundaries, capability decomposition, primitives, semantic layer, entity resolution, ingestion, quality, lineage, temporal meaning, query model, large-result handling, protocol, security, entitlements, versioning, extensibility | Q001–Q111 and Tunisia-specific supplements Q239–Q251 |
| Security question iterations: threat model, identity, authentication, authorization, privilege, tenant isolation, protocol/client security, tool/query security, privacy, source/software integrity, AI threats, abuse, audit, incident response | Q112–Q174, plus Tunisia-specific privacy question Q248 |
| Performance question iterations: workload characterization, request handling, data/query efficiency, orchestration overhead, source latency, freshness trade-offs, caching, concurrency, response/payload/token efficiency, observability and benchmarking | Q175–Q238, plus Tunisia-specific benchmark question Q252 |
| Tunisia-specific gaps made explicit in the final review | Q239–Q252 |'''
def render_traceability():
    here = 'coverage-traceability.md'
    p = [head('Coverage and traceability',
              f'Audit of {AUDIT_DATE} at commit `{AUDIT_COMMIT[:7]}`. Every canonical question has exactly one primary category and one '
              'authoritative answer record. This document shows where each one lives, what it relates to, and which GitHub work tracks it. '
              'Index: [README](README.md).')]
    answered = [q for q in QIDS if q in RECORDS]
    p.append('## Completeness\n')
    p.append(f'- Canonical questions: {len(QIDS)} (`Q001` to `Q252`).')
    p.append(f'- Questions with an authoritative answer record: {len(answered)}.')
    p.append(f'- Questions with no record: {len(QIDS) - len(answered)}.')
    p.append('- Each question appears in exactly one category document and in exactly one row of '
             '[question-register.csv](question-register.csv); the renderer that writes both refuses a question answered twice.')
    p.append('\n## Questions per category\n')
    p.append('| Category | Document | Questions | Question IDs |\n|---|---|---:|---|')
    for n, f in CAT_FILES.items():
        qs = [q for q in QIDS if QMAP[q]['category_number'] == n]
        ids = f'{qs[0]}–{qs[-1]}' if int(qs[-1][1:]) - int(qs[0][1:]) == len(qs) - 1 else None
        if ids is None:
            runs, start, prev = [], qs[0], qs[0]
            for q in qs[1:] + [None]:
                if q is None or int(q[1:]) != int(prev[1:]) + 1:
                    runs.append(start if start == prev else f'{start}–{prev}'); start = q
                prev = q
            ids = ', '.join(runs)
        p.append(f'| {QMAP[qs[0]]["primary_category"]} | [{f}]({f}) | {len(qs)} | {ids} |')
    p.append('\n## Source-set consolidation map\n')
    p.append('How the earlier question iterations are represented in the canonical bank, as the audit brief states it:\n')
    p.append(CONSOLIDATION)
    p.append('\nNo prior subject area has been dropped: the five groupings above cover `Q001` to `Q252` without a gap, and the table '
             'below accounts for every one of those identifiers individually.')
    cross = read('synth/prior-audit-crosswalk.md')
    if cross: p.append('\n' + resolve(re.sub(r'^# .*\n', '', cross.strip(), count=1), here))
    p.append('\n## Question-by-question traceability\n')
    p.append('| Question | Primary category | Authoritative answer | Related questions | GitHub issues | Milestones |\n|---|---|---|---|---|---|')
    for q in QIDS:
        Q = QMAP[q]; r = RECORDS.get(q) or {}
        keys = issues_for_question(q) if r else []
        ms = []
        for k in keys:
            m = ISSUES[k].get('milestone')
            if m and m not in ms: ms.append(m)
        p.append(f'| {q} | {Q["category_number"]} | {qlink(q, here)} | '
                 f'{", ".join(qlink(x, here) for x in r.get("related_questions", [])) or "—"} | '
                 f'{", ".join(issue_link(k) for k in keys) or "none (reason in the record)"} | '
                 f'{", ".join(milestone_link(m) for m in ms) or "—"} |')
    write(here, '\n'.join(p))

# ---------------------------------------------------------------- risk register and quality assessment
def render_risks():
    here = 'architecture-risk-register.md'
    risks = RISKS.get('risks', [])
    p = [head('Architecture risk register',
              f'Audit of {AUDIT_DATE} at commit `{AUDIT_COMMIT[:7]}`. One record per material risk. Ratings are qualitative and are given '
              'only where the evidence supports one; an unknown is recorded as unknown, never as low. Index: [README](README.md).')]
    intro = RISKS.get('introduction')
    if intro: p.append(resolve(intro, here) + '\n')
    p.append('## Summary\n')
    p.append('| Risk | Title | Rating | Likelihood | Impact | Confidence | Owner (role) | Issues |\n|---|---|---|---|---|---|---|---|')
    def risk_issues(r):
        keys = list(RISK_TO_ISSUE.get(r['risk_id'], []))
        for g in r.get('gap_ids', []):
            for k in GAP_TO_ISSUE.get(g, []):
                if k not in keys: keys.append(k)
        for k in r.get('issue_keys', []):
            if k not in keys: keys.append(k)
        return keys
    for r in risks:
        keys = risk_issues(r)
        if not keys: problem(f'risk {r["risk_id"]} has no linked issue')
        p.append(f'| [{r["risk_id"]}](#{r["risk_id"].lower()}) | {cell(r["title"])} | {r["rating"]} | {r["likelihood"]} | {r["impact"]} | '
                 f'{r["confidence"]} | {r["owner_role"]} | {", ".join(issue_link(k) for k in keys) or "—"} |')
    p.append('\n## Records\n')
    for r in risks:
        keys = risk_issues(r)
        ms = []
        for k in keys:
            m = ISSUES.get(k, {}).get('milestone')
            if m and m not in ms: ms.append(m)
        p += [f'<a id="{r["risk_id"].lower()}"></a>', f'### {r["risk_id"]} — {r["title"]}', '',
              '| Field | Value |', '|---|---|',
              f'| Rating | {r["rating"]} |',
              f'| Likelihood | {r["likelihood"]} — {cell(r["likelihood_rationale"])} |',
              f'| Impact | {r["impact"]} — {cell(r["impact_rationale"])} |',
              f'| Confidence in the assessment | {r["confidence"]} — {cell(r.get("confidence_rationale", ""))} |',
              f'| Accountable role | {r["owner_role"]} |',
              f'| Affected questions | {", ".join(qlink(q, here) for q in r["affected_qids"])} |',
              f'| GitHub issues | {", ".join(issue_link(k, True) for k in keys) or "none yet"} |',
              f'| Milestone | {", ".join(milestone_link(m) for m in ms) or "—"} |', '',
              f'**Cause and contributing conditions.** {r["cause"]}', '',
              f'**Potential consequence.** {r["consequence"]}', '',
              '**Evidence.**', ''] + [f'- {e}' for e in r['evidence']] + ['',
              f'**Existing controls and their evidence.** {r["existing_controls"]}', '',
              f'**Proposed treatment.** {r["treatment"]}', '', '---', '']
    write(here, resolve('\n'.join(p), here))
def render_quality():
    here = 'quality-assessment.md'
    qa = load_json('synth/quality.json', None)
    p = [head('Architecture quality assessment',
              f'Audit of {AUDIT_DATE} at commit `{AUDIT_COMMIT[:7]}`. Each quality is rated on a qualitative scale, with the evidence for the '
              'rating. No numerical maturity score is used. Index: [README](README.md).')]
    p.append('## Scale\n')
    p.append('| Rating | Meaning |\n|---|---|\n'
             '| `STRONG` | Coherent design, important properties implemented, and relevant validation supports suitability. |\n'
             '| `ADEQUATE` | Broadly fit for evidenced current needs, without a material known gap. |\n'
             '| `NEEDS_IMPROVEMENT` | A material weakness, missing validation, coupling, inconsistency, or maintainability or performance concern exists. |\n'
             '| `CRITICAL_GAP` | An evidenced condition creates unacceptable risk or blocks a core requirement. |\n'
             '| `NOT_ASSESSED` | Evidence is insufficient for a responsible assessment. |\n')
    if not qa:
        p.append('_Assessment not written yet._'); write(here, '\n'.join(p)); return
    if qa.get('introduction'): p.append(qa['introduction'] + '\n')
    p.append('## Summary\n')
    p.append('| Quality | Rating | In one sentence |\n|---|---|---|')
    for x in qa['qualities']:
        p.append(f'| [{cell(x["name"])}](#{x["anchor"]}) | {code(x["rating"])} | {cell(x["summary"])} |')
    p.append('\n## Assessments\n')
    for x in qa['qualities']:
        p += [f'<a id="{x["anchor"]}"></a>', f'### {x["name"]} — {code(x["rating"])}', '',
              f'**Criteria applied.** {x["criteria"]}', '',
              '**Strengths.**', ''] + [f'- {s}' for s in x['strengths']] + ['',
              '**Weaknesses.**', ''] + [f'- {s}' for s in x['weaknesses']] + ['',
              f'**Risks.** {x["risks"]}', '',
              f'**Not assessed.** {x["not_assessed"]}', '',
              f'**Questions.** {", ".join("[[" + q + "]]" for q in x["qids"])}', '', '---', '']
    write(here, resolve('\n'.join(p), here))

# ---------------------------------------------------------------- review reports
def loc(f):
    return code(f'{f["file"]}:{f["line_start"]}' + (f'-{f["line_end"]}' if f['line_end'] != f['line_start'] else ''))
def tracked(keys):
    return ', '.join(issue_link(k) for k in keys) if keys else '—'
def render_code_review():
    here = 'code-review.md'
    nar = load_json('synth/review_narrative.json', {}) or {}
    fs = REVIEW['findings']; st = REVIEW.get('stats', {})
    p = [head('Code review: whole repository',
              f'Review of {AUDIT_DATE} at commit `{AUDIT_COMMIT[:7]}`, covering every crate, binary, test suite, script, workflow and '
              'document. Each finding was written by a reviewer who read the code and then re-checked by a second, adversarial reviewer; '
              'findings the second reviewer refuted are not listed. Index: [README](README.md).')]
    p.append('## Code Review: tn-gov-data-mcp at ' + code(AUDIT_COMMIT[:7]) + '\n')
    p.append('### Summary\n')
    p.append(resolve(nar.get('code_review_summary', '_Summary not written yet._'), here) + '\n')
    p.append(f'Findings kept: {len(fs)} ('
             + ', '.join(f'{sum(1 for f in fs if f["severity"] == s)} {s}' for s in ('critical', 'high', 'medium', 'low')) + '). '
             f'Refuted on verification and dropped: {st.get("findings_REFUTED", 0)}. '
             f'Merged as duplicates: {st.get("findings_merged_as_duplicates", 0)}. '
             + (f'Not yet verified by a second reviewer: {st.get("findings_UNVERIFIED", 0)}.' if st.get('findings_UNVERIFIED') else
                'Every finding listed was checked by a second reviewer.') + '\n')
    p.append('| Verdict of the second reviewer | Meaning |\n|---|---|\n| CONFIRMED | Reproduced or traced to the cited lines. |\n'
             '| PLAUSIBLE | Consistent with the code, not fully demonstrated. |\n')
    crit = [f for f in fs if f['severity'] in ('critical', 'high')]
    rest = [f for f in fs if f['severity'] in ('medium', 'low')]
    p.append('### Critical Issues\n')
    p.append('Severity critical and high.\n')
    if crit:
        p.append('| # | File | Line | Issue | Severity |\n|---|---|---|---|---|')
        for f in crit:
            p.append(f'| [CR-{f["n"]:03d}](#cr-{f["n"]:03d}) | {code(f["file"])} | {f["line_start"]}'
                     + (f'–{f["line_end"]}' if f['line_end'] != f['line_start'] else '') + f' | {cell(f["title"])} | {f["severity"]} |')
    else: p.append('None.')
    p.append('\n### Suggestions\n')
    p.append('Severity medium and low.\n')
    if rest:
        p.append('| # | File | Line | Suggestion | Category |\n|---|---|---|---|---|')
        for f in rest:
            p.append(f'| [CR-{f["n"]:03d}](#cr-{f["n"]:03d}) | {code(f["file"])} | {f["line_start"]}'
                     + (f'–{f["line_end"]}' if f['line_end'] != f['line_start'] else '') + f' | {cell(f["title"])} | {f["kind"]} ({f["severity"]}) |')
    else: p.append('None.')
    p.append('\n### What Looks Good\n')
    good = nar.get('what_looks_good') or [g['text'] for g in REVIEW.get('what_looks_good', [])][:20]
    p += [f'- {resolve(g, here)}' for g in good]
    p.append('\n### Verdict\n')
    p.append(resolve(nar.get('code_review_verdict', '_Verdict not written yet._'), here))
    p.append('\n## Findings in detail\n')
    for f in fs:
        keys = FIND_TO_ISSUE.get(f['id'], [])
        p += [f'<a id="cr-{f["n"]:03d}"></a>', f'### CR-{f["n"]:03d} — {f["title"]}', '',
              '| Field | Value |', '|---|---|',
              f'| Location | {loc(f)} |', f'| Category | {f["kind"]} |', f'| Severity | {f["severity"]} |',
              f'| Second reviewer | {f["verdict"]} |',
              f'| Independent reports merged here | {1 + len(f.get("also_reported_as") or [])} |',
              f'| Already tracked before this review | {cell(f.get("already_tracked") or "no")} |',
              f'| GitHub issue | {tracked(keys)} |', '',
              f'**What is wrong.** {f["description"].strip()}', '',
              f'**How it fails.** {f["failure_scenario"].strip()}', '',
              f'**Evidence.** {f["evidence"].strip()}', '',
              f'**Suggested fix.** {f["suggested_fix"].strip()}', ''] + ([f'**Also noted.** {f["merged_residual"].strip()}', ''] if f.get('merged_residual') else [])
        if f.get('verifier_reasoning'): p += [f'**Second reviewer.** {f["verifier_reasoning"].strip()}', '']
        p += ['---', '']
    write(here, '\n'.join(p))
def render_tech_debt():
    here = 'tech-debt-register.md'
    nar = load_json('synth/review_narrative.json', {}) or {}
    ds = REVIEW['debt']; st = REVIEW.get('stats', {})
    p = [head('Technical debt register: whole repository',
              f'Assessment of {AUDIT_DATE} at commit `{AUDIT_COMMIT[:7]}`. Each item is scored for impact, risk and effort from 1 to 5; '
              'priority is (impact + risk) × (6 − effort), so high-impact, low-effort work comes first. Items were re-checked by a second, '
              'adversarial reviewer and refuted items are not listed. Index: [README](README.md).')]
    p.append('## Summary\n')
    p.append(resolve(nar.get('tech_debt_summary', '_Summary not written yet._'), here) + '\n')
    by = collections.Counter(d['type'] for d in ds)
    p.append(f'Items kept: {len(ds)} (' + ', '.join(f'{by.get(t, 0)} {t}' for t in ('code', 'architecture', 'test', 'dependency', 'documentation', 'infrastructure')) + '). '
             f'Refuted on verification and dropped: {st.get("debt_REFUTED", 0)}. Merged as duplicates: {st.get("debt_merged_as_duplicates", 0)}.\n')
    p.append('## Prioritised list\n')
    p.append('| # | Item | Type | Impact | Risk | Effort | Priority | Issue |\n|---|---|---|---:|---:|---:|---:|---|')
    for d in ds:
        p.append(f'| [TD-{d["n"]:03d}](#td-{d["n"]:03d}) | {cell(d["title"])} | {d["type"]} | {d["impact"]} | {d["risk"]} | {d["effort"]} | '
                 f'{d["priority_score"]} | {tracked(DEBT_TO_ISSUE.get(d["id"], []))} |')
    p.append('\n## Phased remediation plan\n')
    p.append(resolve(nar.get('tech_debt_plan', '_Plan not written yet._'), here))
    p.append('\n## Items in detail\n')
    for d in ds:
        p += [f'<a id="td-{d["n"]:03d}"></a>', f'### TD-{d["n"]:03d} — {d["title"]}', '',
              '| Field | Value |', '|---|---|',
              f'| Type | {d["type"]} |',
              f'| Impact, risk, effort | {d["impact"]}, {d["risk"]}, {d["effort"]} |',
              f'| Priority score | {d["priority_score"]} |',
              f'| Locations | {", ".join(code(x) for x in d["locations"])} |',
              f'| Second reviewer | {d["verdict"]} |',
              f'| Independent reports merged here | {1 + len(d.get("also_reported_as") or [])} |',
              f'| Already tracked before this review | {cell(d.get("already_tracked") or "no")} |',
              f'| GitHub issue | {tracked(DEBT_TO_ISSUE.get(d["id"], []))} |', '',
              f'**What it is.** {d["description"].strip()}', '',
              f'**Why it matters.** {d["business_justification"].strip()}', '',
              f'**Remediation.** {d["remediation"].strip()}', ''] + ([f'**Also noted.** {d["merged_residual"].strip()}', ''] if d.get('merged_residual') else []) + ['---', '']
    write(here, '\n'.join(p))

# ---------------------------------------------------------------- roadmap
def render_roadmap():
    here = 'github-roadmap.md'
    p = [head('GitHub roadmap',
              f'Audit of {AUDIT_DATE}. This file mirrors the issues and milestones that exist in GitHub; it is an index of them, not a '
              'substitute. Every number below was returned by the GitHub API when the issue or milestone was created or reused. '
              'Index: [README](README.md).')]
    nar = read('synth/roadmap-narrative.md')
    if nar: p.append(resolve(re.sub(r'^# .*\n', '', nar.strip(), count=1), here) + '\n')
    issues = PLAN.get('issues', [])
    new = [i for i in issues if not i.get('reuse')]; reused = [i for i in issues if i.get('reuse')]
    p.append('## Totals\n')
    p.append(f'- Issues created by this audit: {len(new)}.\n- Existing issues reused: {len(reused)}.\n- Milestones: {len(MILESTONES)}.')
    p.append('\n## Milestones\n')
    for m in PLAN.get('milestones', []):
        mine = [i for i in issues if i.get('milestone') == m['key']]
        p += [f'### {milestone_link(m["key"])}', '', f'**Goal.** {m["goal"]}', '', '**Success criteria.**', '']
        p += [f'- {c}' for c in m.get('success_criteria', [])]
        if m.get('sequence_note'): p += ['', f'**Sequence and prerequisites.** {m["sequence_note"]}']
        p += ['', '| Issue | Type | Priority | Owner (role) | Blocked by | Parent | Questions |', '|---|---|---|---|---|---|---|']
        order = {'P0': 0, 'P1': 1, 'P2': 2, 'P3': 3}
        for i in sorted(mine, key=lambda i: (order.get(i.get('priority'), 9), i['key'])):
            p.append(f'| {issue_link(i["key"], True)}{" (reused)" if i.get("reuse") else ""} | {i.get("type", "")} | {i.get("priority", "")} | '
                     f'{i.get("owner_role", "")} | {", ".join(issue_link(k) for k in i.get("blocked_by", [])) or "—"} | '
                     f'{issue_link(i["parent"]) if i.get("parent") else "—"} | {", ".join(qlink(q, here) for q in i.get("qids", [])) or "—"} |')
        p.append('')
    none = [i for i in issues if not i.get('milestone')]
    if none:
        p += ['### Issues without a milestone', '']
        for i in none:
            p.append(f'- {issue_link(i["key"], True)} — {i.get("no_milestone_reason", "reason not recorded")}')
            if not i.get('no_milestone_reason'): problem(f'issue {i["key"]} has no milestone and no reason')
    write(here, resolve('\n'.join(p), here))

# ---------------------------------------------------------------- index
def render_readme():
    here = 'README.md'
    recs = [RECORDS[q] for q in QIDS if q in RECORDS]
    nar = read('synth/readme-narrative.md') or '_Narrative not written yet._'
    nar = re.sub(r'^# .*\n', '', nar.strip(), count=1)
    p = [head('Architecture audit, December 2026',
              f'An evidence-based audit of the Tunisian open government data MCP servers in this repository: what exists, how it is built, '
              f'what is decided and what is not, and what should change. Repository `{SLUG}`, commit `{AUDIT_COMMIT}`. The snapshot was taken on {AUDIT_DATE} and the audit ran until 2026-12-13.')]
    p.append(resolve(nar, here))
    p.append('\n## Documents\n')
    p.append('| Document | What it holds |\n|---|---|')
    p.append('| [00-audit-method-and-scope.md](00-audit-method-and-scope.md) | Method, commit, commands, status definitions, evidence standards, exclusions and limitations |')
    for n, f in CAT_FILES.items():
        qs = [q for q in QIDS if QMAP[q]['category_number'] == n]
        p.append(f'| [{f}]({f}) | {QMAP[qs[0]]["primary_category"]}: {len(qs)} questions |')
    for f, d in (('current-state-architecture.md', 'What exists today: components, flows, trust boundaries, coupling and verified limits, with diagrams'),
                 ('target-architecture.md', 'The proposed target architecture, its trade-offs and transition plan, with diagrams'),
                 ('question-register.csv', 'One row per question: statuses, summaries, evidence paths, issues and milestones'),
                 ('coverage-traceability.md', 'Where each question is answered, what it relates to and which work tracks it'),
                 ('architecture-risk-register.md', 'Material risks with evidence, ratings, treatment, owners and issues'),
                 ('quality-assessment.md', 'Qualitative assessment of each architecture quality'),
                 ('github-roadmap.md', 'Milestones, issues, priorities, dependencies and sequence, mirroring GitHub'),
                 ('code-review.md', 'Whole-repository code review: verified findings by severity'),
                 ('tech-debt-register.md', 'Technical debt items scored and prioritised, with a phased plan'),
                 ('../decisions/README.md', 'Architecture decision records, all proposed until an owner approves them')):
        p.append(f'| [{f}]({f}) | {d} |')
    p.append('\n## Question coverage and status counts\n')
    p.append(f'{len(recs)} of {len(QIDS)} questions have an authoritative answer record. The four statuses are independent: a question can be '
             'implemented but undecided, decided but unimplemented, or documented without implementation evidence.\n')
    groups = [('All categories', recs)]
    for n in CAT_FILES:
        groups.append((f'{n}', [RECORDS[q] for q in QIDS if q in RECORDS and QMAP[q]['category_number'] == n]))
    p.append(status_table(groups))
    p.append('Row labels are category numbers; the documents table above names them.\n')
    issues = PLAN.get('issues', [])
    p.append('## Highest-priority GitHub issues\n')
    top = [i for i in issues if i.get('priority') in ('P0', 'P1')]
    if top:
        p.append('| Issue | Type | Priority | Milestone |\n|---|---|---|---|')
        for i in sorted(top, key=lambda i: (i['priority'], i['key'])):
            p.append(f'| {issue_link(i["key"], True)} | {i.get("type", "")} | {i["priority"]} | {milestone_link(i["milestone"]) if i.get("milestone") else "—"} |')
    else: p.append('_None recorded yet._')
    p.append('\nThe full list, with dependencies and sequence, is in [github-roadmap.md](github-roadmap.md).')
    write(here, '\n'.join(p))

def verification_section():
    st = REVIEW.get('stats', {}) or {}
    p = ['## Verification results', '', 'Counts are taken from the working records at the time the documents were generated.', '']
    p.append(f"- **Code review.** {st.get('findings_CONFIRMED', 0)} findings confirmed, {st.get('findings_PLAUSIBLE', 0)} plausible, {st.get('findings_REFUTED', 0)} refuted and dropped, "
             f"{st.get('findings_UNVERIFIED', 0)} left unverified; {st.get('findings_merged_as_duplicates', 0)} merged as duplicates; {st.get('findings_kept', 0)} reported in `code-review.md`. "
             f"Technical debt: {st.get('debt_CONFIRMED', 0)} confirmed, {st.get('debt_PLAUSIBLE', 0)} plausible, {st.get('debt_REFUTED', 0)} refuted, {st.get('debt_UNVERIFIED', 0)} unverified; "
             f"{st.get('debt_kept', 0)} reported in `tech-debt-register.md`.")
    c = collections.Counter()
    for f in sorted(glob.glob(os.path.join(A, 'answers', 'C*.verified.json'))):
        try:
            for v in json.load(open(f, encoding='utf-8')).get('verdicts', []): c[v.get('verdict')] += 1
        except Exception: pass
    p.append(f"- **Answers.** {len(RECORDS)} of {len(QIDS)} questions have a record; second readers upheld {c.get('UPHELD', 0)}, corrected {c.get('CORRECTED', 0)} and "
             f"marked {c.get('NEEDS_HUMAN', 0)} as needing a person's judgement. A corrected record is published in its corrected form.")
    c = collections.Counter()
    for f in sorted(glob.glob(os.path.join(A, 'synth', 'verification', '*.json'))):
        try:
            for v in json.load(open(f, encoding='utf-8')).get('items', []): c[v.get('verdict')] += 1
        except Exception: pass
    if c: p.append(f"- **Synthesis documents.** Second readers upheld {c.get('UPHELD', 0)}, corrected {c.get('CORRECTED', 0)} and marked {c.get('NEEDS_HUMAN', 0)} as needing a person's judgement.")
    c = collections.Counter()
    for f in sorted(glob.glob(os.path.join(A, 'gh', 'issues', '_verified_*.json'))):
        try:
            for v in json.load(open(f, encoding='utf-8')).get('items', []): c[v.get('verdict')] += 1
        except Exception: pass
    vr = load_json('gh/verify_report.json', None); pv = None
    pvp = os.path.join(A, 'gh', 'plan_verification.jsonl')
    if os.path.isfile(pvp):
        keys = set()
        for ln in open(pvp, encoding='utf-8'):
            try: keys.add(json.loads(ln).get('key'))
            except Exception: pass
        pv = {'changes': sorted(k for k in keys if k)}
    if c or pv or vr:
        t = f"- **Backlog.** Issue text: {c.get('UPHELD', 0)} upheld, {c.get('CORRECTED', 0)} corrected, {c.get('NEEDS_HUMAN', 0)} needing a person's judgement."
        if pv: t += f" The grouping check changed {len(pv.get('changes', []))} planned issues."
        if vr: t += f" The final pass re-read {len(vr.get('issues', {}))} issues and {len(vr.get('milestones', {}))} milestones from GitHub on {vr.get('checked_at', '')[:10]} and found {len(vr.get('problems', []))} problems."
        p.append(t)
    return '\n'.join(p)
def external_sources_section():
    seen = {}
    for q in QIDS:
        for x in (RECORDS.get(q) or {}).get('external_sources', []) or []:
            k = re.sub(r'\s+', ' ', str(x)).strip()
            if k: seen.setdefault(k, []).append(q)
    if not seen: return '_No external source was recorded._'
    out = []
    for k in sorted(seen, key=str.lower):
        t = re.sub(r'(?<![<(\[`])(https?://[^\s>)\]]+)', r'<\1>', k).replace('|', '/')
        out.append(f'- {t} (cited by {", ".join(seen[k][:12])}{" and others" if len(seen[k]) > 12 else ""})')
    return '\n'.join(out)

# ---------------------------------------------------------------- pass-through documents
def passthrough():
    for name in ('00-audit-method-and-scope.md', 'current-state-architecture.md', 'target-architecture.md'):
        t = read(f'synth/{name}')
        if t is None: continue
        m = re.match(r'# (.*)\n', t)
        title = m.group(1) if m else name
        body = t[m.end():] if m else t
        if name.startswith('00-'):
            body = body.replace('<!-- VERIFICATION-RESULTS -->', verification_section())
            body = body.replace('<!-- EXTERNAL-SOURCES -->', external_sources_section())
            fc = read('synth/final-checks.md')
            body = body.replace('<!-- FINAL-CHECKS -->', fc.strip() if fc else '')
        write(name, head(title) + resolve(body.strip(), name))
    idx = read('synth/adr/README.md')
    if idx is not None:
        m = re.match(r'# (.*)\n', idx); body = idx[m.end():] if m else idx
        write('README.md', head(m.group(1) if m else 'Architecture decision records') + resolve(body.strip(), 'README.md', adr=True), adr=True)
    for adr, fname in ADR_FILES.items():
        t = delink(open(os.path.join(A, 'synth', 'adr', fname), encoding='utf-8').read())
        m = re.match(r'# (.*)\n', t); body = t[m.end():] if m else t
        if not re.search(r'\*\*Status[:.]?\*\*[:.]?\s*`?PROPOSED`?|\|\s*Status\s*\|\s*`?PROPOSED`?', t):
            problem(f'{fname}: status is not PROPOSED (no owner has approved any decision record)')
        write(fname, head(m.group(1) if m else adr) + resolve(body.strip(), fname, adr=True), adr=True)

# ---------------------------------------------------------------- run
for n in CAT_FILES: render_category(n)
render_csv(); render_traceability(); render_risks(); render_quality(); render_code_review(); render_tech_debt(); render_roadmap(); render_readme(); passthrough()
# every gap must be planned; every planned gap must exist
all_gaps = {g['gap_id'] for r in RECORDS.values() for g in r.get('gaps', [])}
for g in GAP_TO_ISSUE:
    if g not in all_gaps: problem(f'issue plan names gap {g}, which no answer record carries')
print(f'wrote {len(written)} files under {os.path.relpath(OUT, REPO)} and {os.path.relpath(ADR_OUT, REPO)}')
print(f'questions answered: {len(RECORDS)}/{len(QIDS)}; gaps: {len(all_gaps)}; planned issues: {len(ISSUES)}; problems: {len(problems)}')
if problems:
    kinds = collections.Counter(re.sub(r'(Q\d{3}|G-Q\d{3}-\d+|I-\d+|[A-Z]\d{2}-[FD]\d+)', '#', x)[:60] for x in problems)
    for x in problems[:(400 if '--all' in sys.argv else 25)]: print('  -', x)
    if len(problems) > 25 and '--all' not in sys.argv: print(f'  … and {len(problems) - 25} more (use --all)')
    if STRICT: sys.exit(1)
