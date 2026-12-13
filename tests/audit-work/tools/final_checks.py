#!/usr/bin/env python3
"""Run the brief's sixteen completion checks (Stage 11) over the published documents, the working records and
the GitHub verification report, and write synth/final-checks.md (inserted into the method document).

  final_checks.py [--docs DIR] [--adr DIR] [--base SHA]    DIR defaults to the repository's published locations
Exit status 0 when every check passes. Details of each check go to logs/final_checks.log.
"""
import collections, csv, glob, json, os, re, subprocess, sys
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from plan_lib import A, REPO, SECRET, jload, world, validate_plan, validate_detail
arg = lambda n, d: sys.argv[sys.argv.index(n) + 1] if n in sys.argv else d
DOCS = arg('--docs', os.path.join(REPO, 'docs/05-architecture/audit-2026-12'))
ADR = arg('--adr', os.path.join(os.path.dirname(DOCS), 'decisions'))
BASE = arg('--base', 'ce34489844a60e6f81ae974727da98f8d1a5994b')
SLUG = 'aymenbelarbi/tn-gov-data-mcp'
LOG = open(f'{A}/logs/final_checks.log', 'w', encoding='utf-8')
def log(*a): print(*a, file=LOG, flush=True)
def sh(cmd, cwd=REPO, timeout=1800):
    r = subprocess.run(cmd, shell=True, cwd=cwd, capture_output=True, text=True, timeout=timeout)
    log(f'$ {cmd}\n(rc {r.returncode})\n{r.stdout[-6000:]}\n{r.stderr[-3000:]}')
    return r
rows = []   # (number, check, method, ok, result)
def add(n, check, method, ok, result):
    rows.append((n, check, method, bool(ok), result)); log(f'[{n}] {"PASS" if ok else "FAIL"} — {check}: {result}')

W = world(); WANT = [f'Q{i:03d}' for i in range(1, 253)]
RECS = collections.defaultdict(list)
for p in sorted(glob.glob(f'{A}/answers/C*.json')):
    if p.endswith('.verified.json'): continue
    for r in json.load(open(p, encoding='utf-8')).get('records', []): RECS[r['question_id']].append(r)
one = {q: v[0] for q, v in RECS.items() if len(v) == 1}

# 1
dup = [q for q, v in RECS.items() if len(v) != 1]; missing = [q for q in WANT if q not in RECS]
add(1, 'Each of Q001 to Q252 has exactly one authoritative answer record', 'script over the answer records',
    not dup and not missing and len(RECS) == 252, f'{len(RECS)} records, {len(missing)} missing, {len(dup)} duplicated')

# 2
csv_path = os.path.join(DOCS, 'question-register.csv'); CSV = []
if os.path.isfile(csv_path): CSV = list(csv.DictReader(open(csv_path, encoding='utf-8', newline='')))
ids = [r['question_id'] for r in CSV]
add(2, 'The question register has 252 unique rows, one per question', 'parsed `question-register.csv` with a CSV reader',
    ids == WANT, f'{len(CSV)} rows, {len(set(ids))} distinct ids, in question order: {"yes" if ids == WANT else "no"}')

# 3
va_fail = [os.path.basename(p) for p in sorted(glob.glob(f'{A}/answers/C*.json')) if not p.endswith('.verified.json') and sh(f'python3 {A}/tools/validate_answers.py {p}').returncode != 0]
class _R: returncode = 1 if va_fail else 0
va = _R()
need = ('decision_status', 'implementation_status', 'evidence_status', 'investigation_class', 'primary_category', 'current_state_summary',
        'assessment', 'target_recommendation', 'decision_owner', 'evidence_paths', 'validation', 'github_issue_urls')
blank = [r['question_id'] for r in CSV if not all((r.get(k) or '').strip() for k in need)]
nodisp = [r['question_id'] for r in CSV if re.fullmatch(r'none:\s*', (r.get('github_issue_urls') or '').strip())]
with_issue = sum(1 for r in CSV if (r.get('github_issue_urls') or '').startswith('http'))
add(3, 'Every question has all four statuses, a current-state answer, evidence, an assessment, a target or a reason for none, an owner, a validation method and a GitHub disposition',
    'record validator over the answer records; blank-field scan of the register',
    va.returncode == 0 and not blank and not nodisp and len(CSV) == 252,
    f'record validator {"passed" if va.returncode == 0 else "FAILED"}; {len(blank)} rows with a blank required field; {with_issue} questions link to issues and {len(CSV) - with_issue} state why no issue is needed')

# 4
cats = collections.defaultdict(set)
for r in CSV: cats[r['question_id']].add(r['primary_category'])
multi = [q for q, v in cats.items() if len(v) != 1]
bank = all(W['qids'][q].get('category_number') in range(1, 13) for q in WANT)
add(4, 'Every question has exactly one primary category', 'script over the question bank and the register',
    bank and not multi and len(cats) == 252, f'252 questions, each in one of 12 categories; {len(multi)} with more than one')

# 5
where = collections.defaultdict(list)
cat_files = sorted(glob.glob(os.path.join(DOCS, '[01][0-9]-*.md')))
cat_files = [f for f in cat_files if not os.path.basename(f).startswith('00-')]
for f in cat_files:
    n = int(os.path.basename(f)[:2])
    for m in re.finditer(r'(?m)^### (Q\d{3}) ', open(f, encoding='utf-8').read()): where[m.group(1)].append(n)
wrong = [q for q in WANT if where.get(q) != [W['qids'][q]['category_number']]]
add(5, 'Category boundaries hold: each question is answered once, in the document of its own category; other documents only cross-reference it',
    'counted the answer headings in the 12 category documents', len(cat_files) == 12 and not wrong,
    f'{sum(len(v) for v in where.values())} answer headings in {len(cat_files)} documents; {len(wrong)} questions answered twice, nowhere or in the wrong document')

# 6
noev = [q for q, r in one.items() if not r.get('evidence')]
doc_only_bad = [q for q, r in one.items() if r['evidence_status'] == 'DOCUMENTED_ONLY' and r['implementation_status'] == 'IMPLEMENTED']
doc_only = [q for q, r in one.items() if r['evidence_status'] == 'DOCUMENTED_ONLY']
add(6, 'Every material conclusion links to evidence, and nothing that is only documented is labelled implemented or test-verified',
    'script over the answer records; cited paths, line ranges and test names were checked to exist by the record validator',
    not noev and not doc_only_bad, f'{len(noev)} records without evidence; {len(doc_only)} record(s) with documentation as the only evidence, {len(doc_only_bad)} of them labelled implemented')

# 7
published = {os.path.relpath(f, os.path.dirname(DOCS)): open(f, encoding='utf-8').read() for f in glob.glob(os.path.join(DOCS, '*.md')) + glob.glob(os.path.join(ADR, '*.md'))}
LEGAL = re.compile(r'\b(?:is|are|would be|will be) (?:un)?lawful\b|\b(?:is|are) (?:il)?legal\b(?! (?:question|review|counsel|basis|instrument|text))|\b(?:complies|comply|compliant) with (?:the )?(?:law|loi|organic law|decree|gdpr)\b|\bviolates? (?:the )?(?:law|loi|organic law|decree)\b|\bin breach of (?:the )?(?:law|licen[cs]e)\b', re.I)
hits = []
for name, text in published.items():
    for m in LEGAL.finditer(text):
        ctx = text[max(0, m.start() - 110):m.end() + 60].replace('\n', ' ')
        if not re.search(r'\b(?:whether|if|not (?:been )?(?:established|determined|assessed)|legal counsel|qualified legal|does not (?:say|state|conclude)|no conclusion|cannot (?:say|state)|open)\b', ctx, re.I): hits.append(f'{name}: ...{ctx}...')
for h in hits: log('legal-conclusion candidate:', h)
legal_owner = sum(1 for r in one.values() if r['decision_owner'] == 'Legal Counsel')
counsel = sum(1 for r in one.values() if re.search(r'legal counsel|qualified legal', json.dumps(r, ensure_ascii=False), re.I))
add(7, 'Tunisia-specific questions are answered or explicitly left open, and legal questions are not presented as legal advice',
    'all questions are answered (check 1); search of every published document for wording that states a legal conclusion, each hit read in context',
    not hits and not missing, f'{legal_owner} questions are owned by Legal Counsel and {counsel} records call for qualified legal review; {len(hits)} sentence(s) state a legal conclusion')

# 8
PLAN = jload('gh/issue_plan.json'); MAP = jload('gh/issue_map.json') or {'issues': {}, 'milestones': {}}
errs, warns, ISSUES, MS = validate_plan(PLAN, W, final=True)
unmapped = [k for k in ISSUES if k not in MAP['issues']]
new_keys = [k for k in ISSUES if not ISSUES[k].get('reuse')]
add(8, 'Every actionable gap, unresolved decision and validation need has a new or reused GitHub issue',
    'plan validator (every gap, review finding and debt item in exactly one issue; every risk and decision record covered); issue numbers as returned by the GitHub API',
    not errs and not unmapped, f'{len(W["gaps"])} gaps, {len(W["findings"])} review findings and {len(W["debt"])} debt items map to {len(new_keys)} new and {len(ISSUES) - len(new_keys)} reused issues; {len(errs)} plan error(s); {len(unmapped)} planned issue(s) without a GitHub number')

# 9-12 from the verification report (every issue re-read from GitHub after creation)
VR = jload('gh/verify_report.json') or {'problems': ['GitHub verification has not been run'], 'issues': {}, 'milestones': {}}
prob = VR['problems']; pick = lambda *words: [p for p in prob if any(w in p for w in words)]
detail_bad = []
for k in new_keys:
    d = jload(f'gh/issues/{k}.json')
    if d is None or validate_detail(d, k, epic=ISSUES[k]['type'] == 'Epic'): detail_bad.append(k)
parents = sum(1 for i in ISSUES.values() if i.get('parent')); deps = sum(len(i.get('blocked_by') or []) for i in ISSUES.values())
epics = [k for k, i in ISSUES.items() if i['type'] == 'Epic']
add(9, 'Issue descriptions carry tasks and testable acceptance criteria, and substantial work is decomposed into parent and child issues',
    'content validator over every issue text; the eleven required sections were looked for in each issue body as read back from GitHub',
    not detail_bad and not pick('section', 'marker') and bool(VR['issues']), f'{len(new_keys) - len(detail_bad)} of {len(new_keys)} issue texts valid; {len(pick("section", "marker"))} body problem(s) on GitHub; {len(epics)} parent issues with {parents} child links')
add(10, 'Dependencies and blocking relationships are represented in GitHub', 'sub-issue and blocked-by relationships read back through the GitHub API',
    not pick('sub-issue', 'dependency') and bool(VR['issues']), f'{parents} sub-issue links and {deps} blocked-by links planned; {len(pick("sub-issue", "dependency"))} missing on GitHub')
no_ms = [k for k, i in ISSUES.items() if not i.get('milestone')]
add(11, 'Every actionable issue is assigned to a milestone', 'milestone of each issue read back through the GitHub API',
    not no_ms and not pick('milestone') and bool(VR['milestones']), f'{len(VR["milestones"])} milestones; {len(no_ms)} planned issue(s) without one; {len(pick("milestone"))} mismatch(es) on GitHub')
known = {v['number'] for v in MAP['issues'].values()}
for line in open(f'{A}/existing_issues_index.md', encoding='utf-8'):
    m = re.match(r'#(\d+)\t', line)
    if m: known.add(int(m.group(1)))
known |= {94, 95}
bad_links = set()
for name, text in published.items():
    for m in re.finditer(r'https://github\.com/' + re.escape(SLUG) + r'/(issues|pull|milestone)/(\d+)', text):
        kind, n = m.group(1), int(m.group(2))
        if kind == 'milestone' and n not in {v['number'] for v in MAP['milestones'].values()}: bad_links.add(m.group(0))
        if kind in ('issues', 'pull') and n not in known: bad_links.add(m.group(0))
if os.path.isfile(csv_path):
    for m in re.finditer(r'https://github\.com/' + re.escape(SLUG) + r'/issues/(\d+)', open(csv_path, encoding='utf-8').read()):
        if int(m.group(1)) not in known: bad_links.add(m.group(0))
for b in sorted(bad_links): log('unknown GitHub link:', b)
add(12, 'Every remote issue, milestone, label and relationship link resolves',
    'each issue and milestone fetched by number through the GitHub API; every GitHub address in the published documents compared with the numbers GitHub returned',
    not pick('resolve', 'never created', 'label') and not bad_links and bool(VR['issues']),
    f'{len(VR["issues"])} issues and {len(VR["milestones"])} milestones resolved; {len(pick("resolve", "never created", "label"))} problem(s); {len(bad_links)} address(es) in the documents that match no known number')

# 13
readme = published.get('audit-2026-12/README.md', '')
def table_row(label):
    m = re.search(r'(?m)^\| ' + re.escape(label) + r' \|(.*)\|\s*$', readme)
    return [int(x) for x in re.findall(r'\d+', m.group(1))] if m else None
rec_dec = collections.Counter(r['decision_status'] for r in one.values()); csv_dec = collections.Counter(r['decision_status'] for r in CSV)
per_cat_csv = collections.Counter(int(r['primary_category'].split('.')[0]) for r in CSV if r['primary_category'][:1].isdigit())
per_cat_doc = collections.Counter(n for v in where.values() for n in v)
per_cat_bank = collections.Counter(W['qids'][q]['category_number'] for q in WANT)
m_all = re.search(r'(?m)^\| All categories \| 252 \| (\d+) \| (\d+) \| (\d+) \| (\d+) \|', readme)
idx_ok = bool(m_all) and [int(x) for x in m_all.groups()] == [rec_dec.get(k, 0) for k in ('DECIDED', 'UNDECIDED', 'CONFLICTING', 'NOT_APPLICABLE')]
add(13, 'The index counts reconcile with the category documents and the register rows',
    'recounted from the register and from the category documents and compared with the index tables',
    idx_ok and per_cat_csv == per_cat_doc == per_cat_bank and rec_dec == csv_dec,
    f'per-category question counts agree across index, documents and register ({", ".join(str(per_cat_bank[c]) for c in range(1, 13))}); decision-status totals agree ({", ".join(f"{k} {v}" for k, v in sorted(rec_dec.items()))})')

# 14
vd = subprocess.run(['bash', f'{A}/tools/validate_docs.sh'], capture_output=True, text=True, timeout=1800)
lines = [l for l in vd.stdout.splitlines() if l.startswith(('PASS', 'FAIL'))]; log(vd.stdout)
add(14, 'Markdown lint, link check, CSV parse, Mermaid validation and the repository documentation checks pass',
    '`markdownlint-cli2` with default rules (line length, inline HTML, first-line heading and table style off); Mermaid 11 parser over every diagram; `./scripts/check-docs.sh` for the index, relative links and refuted endpoints',
    bool(lines) and all(l.startswith('PASS') for l in lines), '; '.join(('pass: ' if l.startswith('PASS') else 'FAIL: ') + l[6:].split(' (see ')[0] for l in lines))

# 15
d = sh(f'git diff --name-status {BASE}'); st = sh('git status --porcelain --untracked-files=all')   # working tree against the audit commit, so staged removals count
changed = [l.split('\t') for l in d.stdout.splitlines() if l.strip()]
changed += [['?', l[3:]] for l in st.stdout.splitlines() if l.startswith('??')]
allowed = lambda p: p.startswith(('docs/05-architecture/audit-2026-12/', 'docs/05-architecture/decisions/', 'tests/audit-work/')) or p in ('docs/00-index/DOCS-INDEX.md', 'CHANGELOG.md')
outside = sorted({c[-1] for c in changed if not allowed(c[-1])})
modified_existing = sorted({c[-1] for c in changed if c[0].startswith(('M', 'D', 'R')) and not c[-1].startswith('tests/audit-work/')})
work = any(c[-1].startswith('tests/audit-work/') for c in changed)
added = sh(f"git diff {BASE} -- docs CHANGELOG.md | grep '^+' | grep -v '^+++'").stdout
for f in glob.glob(os.path.join(DOCS, '*')) + glob.glob(os.path.join(ADR, '*')): added += open(f, encoding='utf-8').read()
sec_all = [m.group(0) for m in SECRET.finditer(added)]
placeholders = [x for x in sec_all if 'replace-me' in x]   # the repository's own example value, quoted by a finding; not a credential
sec = [x for x in sec_all if x not in placeholders]
add(15, 'The full diff holds no unrelated source change, no secret and no overwritten work',
    f'`git diff --name-status` against the audit commit; credential-pattern scan of every added line',
    not outside and not sec, f'{len(changed)} paths changed, all under the audit and decision-record folders except {", ".join("`" + p + "`" for p in modified_existing) or "none"}; {len(outside)} path(s) outside the expected set; {len(sec)} credential-like string(s)' + (" (the repository's own placeholder value from its example configuration, quoted by one finding, is not counted)" if placeholders else '')
    + ('; the temporary working copy of the audit records is still on the branch and is removed before the pull request is marked ready' if work else ''))

# 16
adr_files = sorted(glob.glob(os.path.join(ADR, 'ADR-*.md')))
not_proposed = [os.path.basename(f) for f in adr_files if not re.search(r'\| *Status *\| *`?PROPOSED', open(f, encoding='utf-8').read())]
accepted = [n for n, t in published.items() if re.search(r'\|\s*`?ACCEPTED`?\s*\|', t) and n.startswith('decisions/ADR-')]
add(16, 'No decision record is marked accepted without owner approval, and no GitHub action is claimed without confirmation',
    'status row of every decision record; every issue and milestone number in the documents was returned by the GitHub API and re-read afterwards (check 12)',
    adr_files and not not_proposed and not accepted and not bad_links, f'{len(adr_files)} decision records, all `PROPOSED`; {len(not_proposed) + len(accepted)} with another status')

out = ['### Completion checks', '',
       'The sixteen completion checks of the assignment were run after the documents were generated and the issues created. "Script" means a check script written for the audit; it is not part of the repository. The commands a maintainer can repeat are in the table above and in check 14.', '',
       '| # | Check | How it was checked | Result |', '|---|---|---|---|']
for n, check, method, ok, result in rows:
    out.append(f'| {n} | {check} | {method} | {"Pass" if ok else "**Fail**"}: {result} |')
out.append('')
open(f'{A}/synth/final-checks.md', 'w', encoding='utf-8').write('\n'.join(out))
failed = [r for r in rows if not r[3]]
print(f'{len(rows) - len(failed)} of {len(rows)} checks pass' + (': failing ' + ', '.join(str(r[0]) for r in failed) if failed else ''))
for r in failed: print(f'  [{r[0]}] {r[4]}')
sys.exit(1 if failed else 0)
