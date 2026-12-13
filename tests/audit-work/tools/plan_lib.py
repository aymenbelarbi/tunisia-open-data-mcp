"""Shared loading and validation for the GitHub issue plan (gh/issue_plan.json) and issue details (gh/issues/<key>.json)."""
import glob, json, os, re
A = os.environ.get('AUDIT_DIR', '/tmp/claude-0/s/915362962993/scratchpad/audit')
REPO = '/home/user/tn-gov-data-mcp'
ROLES = ('Product Owner', 'Technical Lead', 'Data Steward', 'Security Owner', 'Commercial Owner', 'Legal Counsel')
TYPES = ('Epic', 'Decision', 'Investigation', 'Bug', 'Engineering', 'Validation', 'Documentation')
TYPE_LABEL = {'Epic': 'type:epic', 'Decision': 'type:task', 'Investigation': 'type:spike', 'Bug': 'type:bug',
              'Engineering': 'type:enhancement', 'Validation': 'type:task', 'Documentation': 'type:task'}
ALLOWED_LABELS = set('area:ci area:ckan area:crawl area:docs area:foundation area:ins area:release area:security area:tabular area:testing '
                     'portal:agridata portal:data-gov-tn portal:environnement portal:industrie portal:ins portal:interieur portal:openculture '
                     'portal:registre portal:transport blocked:upstream'.split())
def jload(rel, default=None):
    p = os.path.join(A, rel)
    if not os.path.isfile(p): return default
    return json.load(open(p, encoding='utf-8'))
def world():
    w = {}
    w['qids'] = {q['question_id']: q for q in jload('questions.json')}
    w['gaps'] = {g['gap_id']: g for g in (jload('synth/gaps.json', []) or [])}
    rv = jload('synth/review_all.json', {'findings': [], 'debt': []})
    w['findings'] = {f['id']: f for f in rv['findings']}; w['debt'] = {d['id']: d for d in rv['debt']}
    w['risks'] = {r['risk_id']: r for r in (jload('synth/risks.json', {'risks': []}) or {'risks': []})['risks']}
    w['adrs'] = {a['adr_id']: a for a in (jload('synth/adr/index.json', []) or [])}
    ex = {}
    for p in sorted(glob.glob(os.path.join(A, 'issues_p*.json'))):
        for i in json.load(open(p, encoding='utf-8')):
            if 'pull_request' not in i: ex[i['number']] = i
    w['existing'] = ex
    return w
def validate_plan(plan, w, final=True):
    errs, warns = [], []
    ms = {}
    for i, m in enumerate(plan.get('milestones', [])):
        k = m.get('key'); wh = f'milestones[{i}] ({k})'
        if not re.fullmatch(r'M\d{1,2}', str(k)): errs.append(f'{wh}: key must look like M1')
        if k in ms: errs.append(f'{wh}: duplicate key')
        ms[k] = m
        if not (10 <= len(str(m.get('title', ''))) <= 80): errs.append(f'{wh}: title must be 10-80 chars')
        if len(str(m.get('goal', ''))) < 60: errs.append(f'{wh}: goal must say the outcome in at least 60 chars')
        if not isinstance(m.get('success_criteria'), list) or len(m['success_criteria']) < 2: errs.append(f'{wh}: at least 2 success_criteria')
    issues = {}
    for n, i in enumerate(plan.get('issues', [])):
        k = i.get('key'); wh = f'issues[{n}] ({k})'
        reuse = i.get('reuse')
        if reuse:
            if k != f'X-{reuse}': errs.append(f'{wh}: a reused issue must have key X-<number>, here X-{reuse}')
            if reuse not in w['existing']: errs.append(f'{wh}: issue #{reuse} does not exist in this repository')
            elif w['existing'][reuse]['state'] != 'open' and not i.get('reuse_closed_reason'): errs.append(f'{wh}: #{reuse} is closed; reuse an open issue, or plan a new one that links to it')
            if len(str(i.get('reuse_note', ''))) < 60: errs.append(f'{wh}: reuse_note must explain in at least 60 chars why scope, owner, deliverable and acceptance genuinely match, and what this audit adds')
        elif not re.fullmatch(r'I-\d{3}', str(k)): errs.append(f'{wh}: key must look like I-001')
        if k in issues: errs.append(f'{wh}: duplicate key')
        issues[k] = i
        if not reuse and not (15 <= len(str(i.get('title', ''))) <= 110): errs.append(f'{wh}: title must be 15-110 chars')
        if re.match(r'\s*\[', str(i.get('title', ''))): errs.append(f'{wh}: no bracketed prefix in the title; the script adds the type')
        if i.get('type') not in TYPES: errs.append(f'{wh}: type must be one of {TYPES}')
        if i.get('priority') not in ('P0', 'P1', 'P2', 'P3'): errs.append(f'{wh}: priority must be P0-P3')
        if i.get('owner_role') not in ROLES: errs.append(f'{wh}: owner_role must be one of the six roles')
        for l in i.get('labels', []) or []:
            if l not in ALLOWED_LABELS: errs.append(f'{wh}: label {l!r} is not an existing area/portal label ({sorted(ALLOWED_LABELS)})')
        if i.get('milestone'):
            if i['milestone'] not in ms: errs.append(f'{wh}: unknown milestone {i["milestone"]}')
        elif len(str(i.get('no_milestone_reason', ''))) < 30: errs.append(f'{wh}: give a milestone, or a no_milestone_reason of at least 30 chars')
        for fld, known, what in (('qids', w['qids'], 'question'), ('gap_ids', w['gaps'], 'gap'), ('finding_ids', w['findings'], 'finding'),
                                 ('debt_ids', w['debt'], 'debt item'), ('risk_ids', w['risks'], 'risk'), ('adr_ids', w['adrs'], 'decision record')):
            v = i.get(fld, [])
            if not isinstance(v, list): errs.append(f'{wh}: {fld} must be a list'); continue
            for x in v:
                if x not in known: errs.append(f'{wh}: unknown {what} {x}')
        if i.get('type') != 'Epic' and not (i.get('gap_ids') or i.get('finding_ids') or i.get('debt_ids') or i.get('adr_ids') or i.get('risk_ids')):
            errs.append(f'{wh}: carries no gap, finding, debt item, risk or decision record — speculative work is not allowed')
        if i.get('type') != 'Epic' and not i.get('qids'): warns.append(f'{wh}: no related questions')
        if not reuse and len(str(i.get('summary', ''))) < 60: errs.append(f'{wh}: summary must state the deliverable in at least 60 chars')
    for k, i in issues.items():
        p = i.get('parent')
        if p:
            if p not in issues: errs.append(f'{k}: unknown parent {p}')
            elif issues[p].get('type') != 'Epic': errs.append(f'{k}: parent {p} must be of type Epic')
            elif issues[p].get('parent'): errs.append(f'{k}: parent {p} itself has a parent; keep one level')
            if p == k: errs.append(f'{k}: is its own parent')
        for b in i.get('blocked_by', []) or []:
            if b not in issues: errs.append(f'{k}: blocked_by unknown issue {b}')
            if b == k: errs.append(f'{k}: blocks itself')
    state = {}
    def visit(k, path):
        if state.get(k) == 2: return
        if state.get(k) == 1: errs.append('dependency cycle: ' + ' -> '.join(path + [k])); return
        state[k] = 1
        for b in issues[k].get('blocked_by', []) or []:
            if b in issues: visit(b, path + [k])
        state[k] = 2
    for k in issues: visit(k, [])
    for k, i in issues.items():
        if i.get('type') == 'Epic' and not any(c.get('parent') == k for c in issues.values()): (errs if final else warns).append(f'{k}: an Epic with no child issue is a vague umbrella; give it children or change its type')
    nt = {x.get('id'): x for x in plan.get('not_tracked', []) or []}
    for x, v in nt.items():
        if len(str(v.get('reason', ''))) < 30: errs.append(f'not_tracked {x}: reason must be at least 30 chars')
    def cover(known, fld, what, exactly_one):
        owners = {}
        for k, i in issues.items():
            for x in i.get(fld, []) or []: owners.setdefault(x, []).append(k)
        missing = [x for x in known if x not in owners and x not in nt]
        if missing and final: errs.append(f'{len(missing)} {what}(s) are in no issue and not in not_tracked: ' + ', '.join(sorted(missing)[:40]) + (' ...' if len(missing) > 40 else ''))
        elif missing: warns.append(f'{len(missing)} {what}(s) not yet assigned')
        if exactly_one:
            for x, ks in owners.items():
                real = [k for k in ks if issues[k].get('type') != 'Epic']
                if len(real) > 1: errs.append(f'{what} {x} is carried by several issues {real}: give it to exactly one (an Epic may also list it)')
        for x in nt:
            if x in owners: errs.append(f'{x} is both in an issue and in not_tracked')
    cover(w['gaps'], 'gap_ids', 'gap', True)
    cover(w['findings'], 'finding_ids', 'finding', True)
    cover(w['debt'], 'debt_ids', 'debt item', True)
    risk_owned = {x for i in issues.values() for x in i.get('risk_ids', []) or []}
    for r in w['risks']:
        if r not in risk_owned and final: errs.append(f'risk {r} is linked to no issue')
    for a in w['adrs']:
        ks = [k for k, i in issues.items() if a in (i.get('adr_ids') or []) and i.get('type') == 'Decision']
        if len(ks) != 1 and final: errs.append(f'decision record {a} must be carried by exactly one Decision issue (found {ks})')
    for k, i in issues.items():
        if i.get('priority') == 'P0' and len(str(i.get('p0_justification', ''))) < 60: errs.append(f'{k}: P0 is reserved for a confirmed critical exposure, integrity failure or blocked core workflow; add p0_justification or lower it')
    return errs, warns, issues, ms
SECRET = re.compile(r'(ghp_[A-Za-z0-9]{20,}|github_pat_[A-Za-z0-9_]{20,}|sk-[A-Za-z0-9]{20,}|AKIA[0-9A-Z]{16}|-----BEGIN [A-Z ]*PRIVATE KEY-----|Bearer\s+[A-Za-z0-9._-]{24,})')
def validate_detail(d, key, epic=False):
    errs = []
    if d.get('key') != key: errs.append(f'key must be {key}')
    for f, mn in (('outcome', 60), ('priority_rationale', 40), ('current_state', 150), ('gap_and_impact', 100), ('risks_tradeoffs', 30), ('dependencies_note', 4)):
        if not isinstance(d.get(f), str) or len(d[f].strip()) < mn: errs.append(f'{f} missing or shorter than {mn} chars')
    for f, mn in ((('acceptance', 2),) if epic else (('tasks', 2), ('acceptance', 2))):
        v = d.get(f)
        if not isinstance(v, list) or len(v) < mn or any(not isinstance(x, str) or len(x.strip()) < 15 for x in v): errs.append(f'{f} must be a list of at least {mn} strings of 15+ chars')
    ev = d.get('evidence')
    if not isinstance(ev, list) or not ev: errs.append('evidence must be a non-empty list of strings'); ev = []
    for e in ev:
        for m in re.finditer(r'`([A-Za-z0-9_./-]+\.[A-Za-z0-9]+)(?::(\d+)(?:-(\d+))?)?(?:::[A-Za-z0-9_]+)?`', str(e)):
            path, a, b = m.group(1), m.group(2), m.group(3)
            if '/' not in path: continue
            fp = os.path.join(REPO, path)
            if not os.path.isfile(fp): errs.append(f'evidence cites a path that does not exist: {path}'); continue
            if a:
                n = sum(1 for _ in open(fp, encoding='utf-8', errors='replace'))
                if int(b or a) > n: errs.append(f'evidence cites {path}:{a}{"-" + b if b else ""} but the file has {n} lines')
    blob = json.dumps({k: v for k, v in d.items() if k != 'key'}, ensure_ascii=False)
    if SECRET.search(blob): errs.append('looks like it contains a credential; remove it')
    if re.search(r'\]\(', blob): errs.append('contains a hand-written link; write plain issue numbers (#57), question ids (Q012) and backticked paths, the script adds links')
    if re.search(r'tests/audit-work|/tmp/claude|scratchpad|(?<![\w/.-])(?:audit/)?scratch/[A-Za-z0-9_.-]+', blob): errs.append('refers to the audit working files; cite the repository or the published documents instead')
    if re.search(r'\[\[(?:G-Q|I-\d|ISSUES-FOR)|\bGG-\d{3}\b|\bG-Q\d{3}-\d+\b|(?<![\w-])I-\d{3}(?![\w-])|(?<![\w-])X-\d{2,3}(?![\w-])|research note R[1-4]', blob): errs.append('contains an internal working label (a gap id, a group id, a planned-issue key or a research-note name); say it in plain words')
    return errs
