#!/usr/bin/env python3
"""Edit gh/issue_plan.json in small, safe steps. Every command loads the plan, changes it and saves it atomically.

  plan.py init
  plan.py milestone M1 --title "..." --goal "..." --criteria "..." "..." [--sequence-note "..."]
  plan.py issue new|I-012 [--title T] [--type Epic|Decision|Investigation|Bug|Engineering|Validation|Documentation]
                          [--priority P0..P3] [--owner "Product Owner"] [--milestone M1] [--summary S] [--labels area:x ...]
                          [--parent I-0xx|none] [--blocked-by K ...] [--add-blocked-by K ...] [--p0-justification S]
                          [--gaps ID ...] [--findings ID ...] [--debt ID ...] [--risks ID ...] [--adrs ID ...] [--qids ID ...]
                          (--gaps/--findings/--debt/--risks/--qids ADD to the issue; an id carried by another issue is
                           refused unless --steal is given, which moves it)
  plan.py reuse 57 --type T --priority P --owner ROLE --milestone M --note "why it genuinely matches, what the audit adds" [list flags]
  plan.py move ID [ID ...] --to KEY            move gap / finding / debt ids to another issue
  plan.py drop ID [ID ...] --from KEY          take ids (of any kind) off an issue
  plan.py not-tracked ID [ID ...] --reason "..."      (removes them from any issue)
  plan.py untrack ID [ID ...]
  plan.py delete KEY [--move-to KEY2]          delete an issue; its ids go to KEY2 or become unassigned; links are repaired
  plan.py show KEY            plan.py where ID            plan.py next
  plan.py list [--milestone M] [--type T] [--parent K] [--owner ROLE] [--orphans]
  plan.py unassigned gaps|findings|debt|risks|adrs [--category N ...] [--type T] [--not-type T] [--unit U05 ...] [--full]
  plan.py check [--final]
"""
import json, os, re, sys, tempfile
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from plan_lib import A, jload, world, validate_plan, ROLES, TYPES, ALLOWED_LABELS
P = os.path.join(A, 'gh/issue_plan.json')
LISTS = {'gaps': 'gap_ids', 'findings': 'finding_ids', 'debt': 'debt_ids', 'risks': 'risk_ids', 'adrs': 'adr_ids', 'qids': 'qids'}
EXCLUSIVE = ('gap_ids', 'finding_ids', 'debt_ids')

def die(msg): print('ERROR:', msg); sys.exit(2)
def load():
    if not os.path.isfile(P): die('no plan yet: run  plan.py init')
    return json.load(open(P, encoding='utf-8'))
def save(plan):
    plan['issues'].sort(key=lambda i: (0 if str(i['key']).startswith('I-') else 1, int(re.sub(r'\D', '', str(i['key'])) or 0)))
    fd, tmp = tempfile.mkstemp(dir=os.path.dirname(P), suffix='.tmp')
    with os.fdopen(fd, 'w', encoding='utf-8') as f: json.dump(plan, f, ensure_ascii=False, indent=1)
    os.replace(tmp, P)
def parse(argv, multi=(), single=(), flags=()):
    """Positional words first, then --options. Returns (positionals, {option: value})."""
    pos, opt, i = [], {}, 0
    while i < len(argv):
        a = argv[i]
        if a.startswith('--'):
            k = a[2:]
            if k in flags: opt[k] = True; i += 1
            elif k in single:
                if i + 1 >= len(argv): die(f'--{k} needs a value')
                opt[k] = argv[i + 1]; i += 2
            elif k in multi:
                vals = []; i += 1
                while i < len(argv) and not argv[i].startswith('--'): vals.append(argv[i]); i += 1
                opt.setdefault(k, []).extend(x for v in vals for x in v.replace(',', ' ').split() if x) if k != 'criteria' else opt.setdefault(k, []).extend(vals)
            else: die(f'unknown option --{k}')
        else: pos.append(a); i += 1
    return pos, opt
def kind_of(x, W):
    if x in W['gaps']: return 'gap_ids'
    if x in W['findings']: return 'finding_ids'
    if x in W['debt']: return 'debt_ids'
    if x in W['risks']: return 'risk_ids'
    if x in W['adrs']: return 'adr_ids'
    if x in W['qids']: return 'qids'
    die(f'{x} is not a known gap, finding, debt item, risk, decision record or question id')
def carriers(plan, x, fld):
    return [i for i in plan['issues'] if x in (i.get(fld) or []) and i.get('type') != 'Epic']
def qids_of(x, fld, W):
    if fld == 'gap_ids': return [W['gaps'][x]['question_id']]
    return []
def add_ids(plan, issue, fld, ids, W, steal):
    known = {'gap_ids': W['gaps'], 'finding_ids': W['findings'], 'debt_ids': W['debt'], 'risk_ids': W['risks'], 'adr_ids': W['adrs'], 'qids': W['qids']}[fld]
    for x in ids:
        if x not in known: die(f'{x} is not a known id for {fld}')
        if fld in EXCLUSIVE and issue.get('type') != 'Epic':
            for o in carriers(plan, x, fld):
                if o is issue: continue
                if not steal: die(f'{x} is already carried by {o["key"]} ({o["title"][:60]}); use  plan.py move {x} --to {issue["key"]}  or add --steal')
                o[fld].remove(x)
            plan['not_tracked'] = [n for n in plan.get('not_tracked', []) if n.get('id') != x]
        if fld == 'adr_ids':
            for o in plan['issues']:
                if o is not issue and x in (o.get('adr_ids') or []) and o.get('type') == 'Decision' and issue.get('type') == 'Decision':
                    die(f'{x} is already carried by Decision issue {o["key"]}; a decision record has exactly one Decision issue')
        cur = issue.setdefault(fld, [])
        if x not in cur: cur.append(x)
        for q in qids_of(x, fld, W):
            if q not in issue.setdefault('qids', []): issue['qids'].append(q)
def next_key(plan):
    n = max([int(i['key'][2:]) for i in plan['issues'] if str(i['key']).startswith('I-')] + [0]) + 1
    return f'I-{n:03d}'
def line(i):
    c = lambda f: len(i.get(f) or [])
    return (f'{i["key"]:6} {i.get("type", "?"):13} {i.get("priority", "?"):3} {i.get("milestone") or "-":3} {(i.get("owner_role") or "?")[:16]:16} '
            f'parent={i.get("parent") or "-":6} g{c("gap_ids")} f{c("finding_ids")} d{c("debt_ids")} r{c("risk_ids")} a{c("adr_ids")} b{c("blocked_by")} | {i.get("title", "")}')
def set_fields(plan, issue, opt, W):
    for k, f in (('title', 'title'), ('type', 'type'), ('priority', 'priority'), ('owner', 'owner_role'), ('milestone', 'milestone'), ('summary', 'summary'),
                 ('p0-justification', 'p0_justification'), ('note', 'reuse_note')):
        if k in opt: issue[f] = opt[k].strip()
    if 'type' in opt and issue['type'] not in TYPES: die(f'type must be one of {TYPES}')
    if 'priority' in opt and issue['priority'] not in ('P0', 'P1', 'P2', 'P3'): die('priority must be P0, P1, P2 or P3')
    if 'owner' in opt and issue['owner_role'] not in ROLES: die(f'owner must be one of {ROLES}')
    if 'milestone' in opt and issue['milestone'] not in {m['key'] for m in plan['milestones']}: die(f'unknown milestone {issue["milestone"]}; create it first with  plan.py milestone')
    if 'labels' in opt:
        bad = [l for l in opt['labels'] if l not in ALLOWED_LABELS]
        if bad: die(f'labels {bad} do not exist; allowed: {sorted(ALLOWED_LABELS)}')
        issue['labels'] = opt['labels']
    keys = {i['key'] for i in plan['issues']}
    if 'parent' in opt:
        p = opt['parent']
        if p.lower() in ('none', 'null', '-'): issue['parent'] = None
        else:
            if p not in keys: die(f'unknown parent {p}')
            issue['parent'] = p
    for k, replace in (('blocked-by', True), ('add-blocked-by', False)):
        if k in opt:
            bad = [b for b in opt[k] if b not in keys or b == issue['key']]
            if bad: die(f'blocked-by names unknown issues or the issue itself: {bad}')
            issue['blocked_by'] = list(dict.fromkeys(([] if replace else issue.get('blocked_by') or []) + opt[k]))
    for k, fld in LISTS.items():
        if k in opt: add_ids(plan, issue, fld, opt[k], W, opt.get('steal'))
    for f in ('labels', 'qids', 'gap_ids', 'finding_ids', 'debt_ids', 'risk_ids', 'adr_ids', 'blocked_by'): issue.setdefault(f, [])
    issue.setdefault('parent', None)

ISSUE_SINGLE = ('title', 'type', 'priority', 'owner', 'milestone', 'summary', 'parent', 'p0-justification', 'note')
ISSUE_MULTI = ('labels', 'blocked-by', 'add-blocked-by', 'gaps', 'findings', 'debt', 'risks', 'adrs', 'qids')

def main():
    if len(sys.argv) < 2 or sys.argv[1] in ('-h', '--help', 'help'): print(__doc__); return
    cmd, argv = sys.argv[1], sys.argv[2:]
    if cmd == 'init':
        if os.path.isfile(P): print('plan already exists:', P); return
        os.makedirs(os.path.dirname(P), exist_ok=True); save({'milestones': [], 'issues': [], 'not_tracked': []}); print('created', P); return
    plan = load(); W = world()
    plan.setdefault('milestones', []); plan.setdefault('issues', []); plan.setdefault('not_tracked', [])
    I = {i['key']: i for i in plan['issues']}
    if cmd == 'milestone':
        pos, opt = parse(argv, multi=('criteria',), single=('title', 'goal', 'sequence-note'))
        if len(pos) != 1 or not re.fullmatch(r'M\d{1,2}', pos[0]): die('usage: plan.py milestone M1 --title ... --goal ... --criteria "..." "..."')
        m = next((x for x in plan['milestones'] if x['key'] == pos[0]), None)
        if m is None: m = {'key': pos[0], 'title': '', 'goal': '', 'success_criteria': [], 'sequence_note': ''}; plan['milestones'].append(m)
        if 'title' in opt: m['title'] = opt['title'].strip()
        if 'goal' in opt: m['goal'] = opt['goal'].strip()
        if 'criteria' in opt: m['success_criteria'] = [c.strip() for c in opt['criteria']]
        if 'sequence-note' in opt: m['sequence_note'] = opt['sequence-note'].strip()
        plan['milestones'].sort(key=lambda x: int(x['key'][1:])); save(plan); print('saved', json.dumps(m, ensure_ascii=False)); return
    if cmd == 'issue':
        pos, opt = parse(argv, multi=ISSUE_MULTI, single=ISSUE_SINGLE, flags=('steal',))
        if len(pos) != 1: die('usage: plan.py issue new|I-012 [options]')
        k = pos[0]
        if k == 'new':
            for need in ('title', 'type', 'priority', 'owner', 'summary'):
                if need not in opt: die(f'a new issue needs --{need}')
            k = next_key(plan); issue = {'key': k}; plan['issues'].append(issue)
        elif k in I: issue = I[k]
        elif re.fullmatch(r'I-\d{3}', k): issue = {'key': k}; plan['issues'].append(issue)
        else: die(f'unknown issue {k}')
        if issue.get('reuse') and 'title' in opt: die('the title of a reused issue is the existing title; it cannot be changed here')
        set_fields(plan, issue, opt, W); save(plan); print('saved', line(issue)); return
    if cmd == 'reuse':
        pos, opt = parse(argv, multi=ISSUE_MULTI, single=ISSUE_SINGLE, flags=('steal',))
        if len(pos) != 1 or not pos[0].lstrip('#').isdigit(): die('usage: plan.py reuse 57 --type ... --priority ... --owner ... --milestone ... --note "..."')
        n = int(pos[0].lstrip('#')); k = f'X-{n}'
        if n not in W['existing']: die(f'issue #{n} does not exist in this repository')
        if W['existing'][n]['state'] != 'open': die(f'issue #{n} is closed; plan a new issue that names it instead')
        if n == 94: die('#94 is this audit\'s own tracking issue and is not part of the backlog')
        issue = I.get(k)
        if issue is None:
            for need in ('type', 'priority', 'owner', 'note'):
                if need not in opt: die(f'reusing an issue needs --{need}')
            issue = {'key': k, 'reuse': n, 'title': W['existing'][n]['title']}; plan['issues'].append(issue)
        opt.pop('title', None); set_fields(plan, issue, opt, W); save(plan); print('saved', line(issue)); return
    if cmd == 'move':
        pos, opt = parse(argv, single=('to',))
        if 'to' not in opt or opt['to'] not in I or not pos: die('usage: plan.py move ID [ID ...] --to KEY')
        for x in pos:
            fld = kind_of(x, W)
            add_ids(plan, I[opt['to']], fld, [x], W, True)
        save(plan); print('saved', line(I[opt['to']])); return
    if cmd == 'drop':
        pos, opt = parse(argv, single=('from',))
        if 'from' not in opt or opt['from'] not in I or not pos: die('usage: plan.py drop ID [ID ...] --from KEY')
        for x in pos:
            fld = kind_of(x, W)
            if x in (I[opt['from']].get(fld) or []): I[opt['from']][fld].remove(x)
        save(plan); print('saved', line(I[opt['from']])); return
    if cmd == 'not-tracked':
        pos, opt = parse(argv, single=('reason',))
        if not pos or len(opt.get('reason', '')) < 30: die('usage: plan.py not-tracked ID [ID ...] --reason "at least 30 characters saying why no GitHub work is warranted"')
        for x in pos:
            fld = kind_of(x, W)
            if fld not in EXCLUSIVE: die(f'{x}: only gaps, findings and debt items can be left untracked')
            for o in plan['issues']:
                if x in (o.get(fld) or []): o[fld].remove(x)
            plan['not_tracked'] = [n for n in plan['not_tracked'] if n.get('id') != x] + [{'id': x, 'reason': opt['reason'].strip()}]
        save(plan); print(f'not tracked: {len(plan["not_tracked"])} item(s) in all'); return
    if cmd == 'untrack':
        plan['not_tracked'] = [n for n in plan['not_tracked'] if n.get('id') not in argv]; save(plan); print('ok'); return
    if cmd == 'delete':
        pos, opt = parse(argv, single=('move-to',))
        if len(pos) != 1 or pos[0] not in I: die('usage: plan.py delete KEY [--move-to KEY2]')
        k = pos[0]; t = opt.get('move-to')
        if t and t not in I: die(f'unknown issue {t}')
        if t:
            for fld in ('gap_ids', 'finding_ids', 'debt_ids', 'risk_ids', 'qids'):
                for x in I[k].get(fld) or []:
                    if x not in I[t].setdefault(fld, []): I[t][fld].append(x)
        plan['issues'] = [i for i in plan['issues'] if i['key'] != k]
        for i in plan['issues']:
            if i.get('parent') == k: i['parent'] = t if (t and I[t].get('type') == 'Epic') else None
            if k in (i.get('blocked_by') or []): i['blocked_by'] = [b for b in i['blocked_by'] if b != k] + ([t] if t and t != i['key'] and t not in i['blocked_by'] else [])
        save(plan); print(f'deleted {k}' + (f'; its ids moved to {t}' if t else '; its ids are now unassigned')); return
    if cmd == 'show':
        if not argv or argv[0] not in I: die('usage: plan.py show KEY')
        print(json.dumps(I[argv[0]], ensure_ascii=False, indent=1))
        for c in plan['issues']:
            if c.get('parent') == argv[0]: print('child:', line(c))
            if argv[0] in (c.get('blocked_by') or []): print('blocks:', line(c))
        return
    if cmd == 'where':
        for x in argv:
            hits = [i['key'] for i in plan['issues'] if any(x in (i.get(f) or []) for f in LISTS.values())]
            nt = [n for n in plan['not_tracked'] if n.get('id') == x]
            print(x, '->', ', '.join(hits) or ('not tracked: ' + nt[0]['reason'] if nt else 'unassigned'))
        return
    if cmd == 'next': print(next_key(plan)); return
    if cmd == 'list':
        pos, opt = parse(argv, single=('milestone', 'type', 'parent', 'owner'), flags=('orphans',))
        print('milestones:')
        for m in plan['milestones']: print(f'  {m["key"]}: {m["title"]} — {sum(1 for i in plan["issues"] if i.get("milestone") == m["key"])} issues')
        rows = [i for i in plan['issues'] if all((k not in opt) or i.get(f) == opt[k] for k, f in (('milestone', 'milestone'), ('type', 'type'), ('parent', 'parent'), ('owner', 'owner_role')))]
        if opt.get('orphans'): rows = [i for i in rows if i.get('type') != 'Epic' and not i.get('parent')]
        for i in rows: print(line(i))
        print(f'{len(rows)} issue(s) shown of {len(plan["issues"])}; not tracked: {len(plan["not_tracked"])}'); return
    if cmd == 'unassigned':
        pos, opt = parse(argv, multi=('category', 'unit'), single=('type', 'not-type'), flags=('full',))
        what = pos[0] if pos else 'gaps'
        nt = {n.get('id') for n in plan['not_tracked']}
        def taken(fld, epic_counts=False):
            return {x for i in plan['issues'] if epic_counts or i.get('type') != 'Epic' for x in i.get(fld) or []} | nt
        if what == 'gaps':
            t = taken('gap_ids'); groups = jload('gh/gap_groups.json', []) or []; shown = 0; left = 0
            cats = {int(c) for c in opt.get('category', [])}
            for g in groups:
                ids = [x for x in g['gap_ids'] if x not in t and x in W['gaps']]
                if not ids: continue
                if 'type' in opt and g['type'] != opt['type']: continue
                if 'not-type' in opt and g['type'] == opt['not-type']: continue
                if cats and not (cats & set(g['categories'])): continue
                left += len(ids); shown += 1
                print(f'{g["group"]} [{g["type"]}; {"/".join(g["priorities"])}; {"/".join(g["owner_roles"])}; cat {",".join(map(str, g["categories"]))}] {g["title"]}\n   unassigned: {" ".join(ids)}')
                if opt.get('full'):
                    for x in ids:
                        G = W['gaps'][x]; print(f'   - {x} [{G["type"]}, {G["priority"]}, {G["owner_role"]}] {G["title"]}\n       summary: {G.get("summary", "")}\n       acceptance: {G.get("acceptance", "")}')
            print(f'{left} unassigned gap(s) in {shown} group(s) match'); return
        if what in ('findings', 'debt'):
            fld = 'finding_ids' if what == 'findings' else 'debt_ids'; t = taken(fld); n = 0
            for x, r in W[what].items():
                if x in t: continue
                if opt.get('unit') and r.get('unit') not in opt['unit']: continue
                n += 1
                if what == 'findings': print(f'{x} [{r.get("severity")}, {r.get("kind")}, {r.get("verdict")}] {r.get("file")}:{r.get("line_start")} — {r.get("title")}' + (f' (already tracked: {r["already_tracked"]})' if r.get('already_tracked') else ''))
                else: print(f'{x} [{r.get("type")}, score {r.get("priority_score")}, {r.get("verdict")}] {r.get("title")}' + (f' (already tracked: {r["already_tracked"]})' if r.get('already_tracked') else ''))
                if opt.get('full'): print('     ' + str(r.get('description', ''))[:600])
            print(f'{n} unassigned {what} item(s) match'); return
        if what == 'risks':
            t = {x for i in plan['issues'] for x in i.get('risk_ids') or []}
            for x, r in W['risks'].items():
                if x not in t: print(f'{x} [{r.get("rating")}] {r.get("title")}')
            return
        if what == 'adrs':
            for a, r in W['adrs'].items():
                ks = [i['key'] for i in plan['issues'] if a in (i.get('adr_ids') or []) and i.get('type') == 'Decision']
                if len(ks) != 1: print(f'{a} [{r.get("owner_role")}] {r.get("title")} — Decision issues: {ks or "none"}')
            return
        die('usage: plan.py unassigned gaps|findings|debt|risks|adrs')
    if cmd == 'check':
        errs, warns, issues, ms = validate_plan(plan, W, final='--final' in argv)
        for x in warns: print('warning:', x)
        if errs: print(f'{len(errs)} problem(s):'); print('\n'.join(errs)); sys.exit(1)
        new = [i for i in issues.values() if not i.get('reuse')]
        print(f'OK: {len(ms)} milestones, {len(new)} new issues, {len(issues) - len(new)} reused issues'); return
    die(f'unknown command {cmd}; run  plan.py help')
# Several planning agents may run at once: one command at a time holds the lock from load to save.
import fcntl
os.makedirs(os.path.dirname(P), exist_ok=True)
with open(os.path.join(os.path.dirname(P), '.plan.lock'), 'w') as _lock:
    fcntl.flock(_lock, fcntl.LOCK_EX)
    main()
