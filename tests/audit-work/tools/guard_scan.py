#!/usr/bin/env python3
"""Python replica of the repository documentation guards that the audit documents trip.

Scans docs/05-architecture/audit-2026-12/*.md and docs/05-architecture/decisions/*.md and lists
EVERY offender (the Rust tests panic at the first one for the count guards).

Guards replicated (tests/conformance/tests/):
  SUPERSEDED   documented_counts.rs the_figures_superseded_on_the_twentieth_appear_only_where_corrected
  COVERAGE     documented_counts.rs the_superseded_coverage_figure_appears_only_where_its_correction_is_recorded
  TOOLS        documented_counts.rs every_document_that_states_a_tool_count_states_a_real_one
  PROGRAMS     documented_counts.rs every_document_that_states_a_program_count_states_a_real_one
  SRCPATH      documented_counts.rs every_source_path_a_document_names_exists
  TESTINFILE   documented_counts.rs every_test_a_document_places_in_a_file_is_defined_there
  MODPATH      read_only.rs every_module_path_a_document_names_exists
  SCRIPT       read_only.rs every_script_this_repository_names_exists
  SQL          read_only.rs the_reason_datastore_search_sql_is_banned_is_not_a_defect_that_was_fixed
  REVISIT      revisit_triggers.rs every_revisit_trigger_names_what_checks_it
  OPTOUT       the literal HISTORICAL_COUNT marker (audit docs must contain it zero times)
"""
import glob, os, re, sys

ROOT = '/home/user/tn-gov-data-mcp'
DOCS = sorted(glob.glob(f'{ROOT}/docs/05-architecture/audit-2026-12/*.md') +
              glob.glob(f'{ROOT}/docs/05-architecture/decisions/*.md'))
HISTORICAL_COUNT = '<!-- historical-count:'

TOOL_COUNTS = [20, 6, 4, 5]          # tn-opendata-mcp, tn-ins-mcp, tn-environnement-mcp, tn-interieur-mcp
SINGLE_PORTAL = [11, 16, 13, 13]      # README table, held real by every_tool_count_written_as_a_bare_numeral_is_real


def rel(p):
    return os.path.relpath(p, ROOT)


def collapse(text):
    out = []
    in_space = False
    for c in text:
        if c.isspace():
            in_space = True
            continue
        if c == '*':
            continue
        if in_space and out:
            out.append(' ')
        in_space = False
        out.append(c.lower())
    return ''.join(out)


ONES = ['zero', 'one', 'two', 'three', 'four', 'five', 'six', 'seven', 'eight', 'nine', 'ten', 'eleven',
        'twelve', 'thirteen', 'fourteen', 'fifteen', 'sixteen', 'seventeen', 'eighteen', 'nineteen']
TENS = ['twenty', 'thirty', 'forty', 'fifty', 'sixty']


def spelled(n):
    if n < 20:
        return ONES[n]
    i = n // 10 - 2
    if i >= len(TENS):
        return str(n)
    return TENS[i] if n % 10 == 0 else f'{TENS[i]}-{ONES[n % 10]}'


def states_count_at(ctext, phrase):
    """Positions in collapsed text where phrase is stated (left-boundary aware)."""
    phrase = collapse(phrase)
    hits = []
    start = 0
    while True:
        at = ctext.find(phrase, start)
        if at < 0:
            break
        before = ctext[at - 1] if at > 0 else None
        if before is None or (not before.isalnum() and before != '-'):
            hits.append(at)
        start = at + 1
    return hits


def spellings_of(n):
    plain = str(n)
    def grouped(sep):
        d = plain[::-1]
        out = []
        for i, c in enumerate(d):
            if i > 0 and i % 3 == 0:
                out.append(sep)
            out.append(c)
        return ''.join(out[::-1])
    out = []
    for s in [plain, grouped(','), grouped('_')]:
        if s not in out:
            out.append(s)
    return out


def states_number(line, spelling):
    chars = line
    digit = lambda i: 0 <= i < len(chars) and chars[i].isdigit() and chars[i].isascii()
    sep = lambda i: 0 <= i < len(chars) and chars[i] in ',_'
    start = 0
    while True:
        at = line.find(spelling, start)
        if at < 0:
            return False
        start = at + 1
        s, e = at, at + len(spelling)
        lo = s
        while lo > 0 and (digit(lo - 1) or (lo >= 2 and sep(lo - 1) and digit(lo - 2))):
            lo -= 1
        hi = e
        while digit(hi) or (sep(hi) and digit(hi + 1)):
            hi += 1
        if lo != s or hi != e:
            continue
        outside = lambda c: c is None or (not c.isalnum() and c != '_')
        left = chars[lo - 1] if lo - 1 >= 0 else None
        right = chars[hi] if hi < len(chars) else None
        if outside(left) and outside(right):
            return True


def locate(text, ctext, pos, length):
    """Best-effort line number for a match in collapsed text."""
    snippet = ctext[max(0, pos - 60): pos + length + 60]
    lines = text.splitlines()
    needle = ctext[pos: pos + length]
    for i, l in enumerate(lines):
        if needle in collapse(l):
            return i + 1, snippet
    return 0, snippet


offenders = []


def add(guard, path, line, what):
    offenders.append((guard, rel(path), line, what))


# ------------------------------------------------------------------ scheduled live tests
def scheduled_tests():
    wf = open(f'{ROOT}/.github/workflows/portal-drift.yml').read()
    suites = []
    for d in ['crates', 'servers', 'tests']:
        for dp, dn, fn in os.walk(f'{ROOT}/{d}'):
            dn[:] = [x for x in dn if x != 'target']
            for f in fn:
                if f.endswith('_live.rs'):
                    suites.append(os.path.join(dp, f))
    tests = set()
    for s in suites:
        stem = os.path.basename(s)[:-3]
        if stem not in wf:
            continue
        attributed = False
        for line in open(s).read().splitlines():
            line = line.lstrip()
            if line.startswith('#[test]') or line.startswith('#[tokio::test'):
                attributed = True
                continue
            if line.startswith('#[') or line.startswith('///') or line == '':
                continue
            rest = None
            if line.startswith('async fn '):
                rest = line[len('async fn '):]
            elif line.startswith('fn '):
                rest = line[3:]
            if attributed and rest is not None:
                tests.add(rest.split('(')[0].strip())
            attributed = False
    return tests


TESTS = scheduled_tests()
assert 'industrie_still_answers_only_503' in TESTS


def states_a_trigger(line):
    lower = line.lower()
    return ((line.lstrip().startswith('#') and 're-check trigger' in lower)
            or '**re-check trigger' in lower or 're-check trigger:**' in lower
            or 'revisit when' in lower or 'revisit if' in lower or 'revisit trigger' in lower
            or '| Revisit |' in line)


def window(lines, at):
    first = lines[at] if at < len(lines) else ''
    table = first.lstrip().startswith('|')
    header = table and '| Revisit |' in first
    out = [first]
    blanks = 0
    for line in lines[at + 1:]:
        if table and not header:
            break
        if header and not line.lstrip().startswith('|'):
            break
        if line.lstrip().startswith('#'):
            break
        if line.strip() == '':
            blanks += 1
            if blanks == 2:
                break
        out.append(line)
    return out


def backed(text):
    spans = text.split('`')[1::2]
    for sp in spans:
        name = sp
        if name.endswith('()'):
            name = name.rstrip(')').rstrip('(') if False else re.sub(r'(\(\))+$', '', name)
        name = name.rsplit('::', 1)[-1]
        if name in TESTS:
            return True
    for m in re.finditer('manual, checked ', text):
        d = text[m.end(): m.end() + 10]
        if re.fullmatch(r'\d{4}-\d{2}-\d{2}', d):
            return True
    return False


# ------------------------------------------------------------------ legitimate tool counts
legit = set()
n = len(TOOL_COUNTS)
for mask in range(1, 1 << n):
    legit.add(sum(c for i, c in enumerate(TOOL_COUNTS) if mask & (1 << i)))
legit.update(SINGLE_PORTAL)
floor = min(TOOL_COUNTS)

servers = sum(1 for e in os.scandir(f'{ROOT}/servers') if e.is_dir())
crates = sum(1 for e in os.scandir(f'{ROOT}/crates') if e.is_dir())
SUBJECTS = [(servers, 'servers/', ['binaries', 'programs', 'server programs']),
            (crates, 'crates/', ['crates', 'library crates', 'shared crates'])]

# rust sources for TESTINFILE
RUST = []
for dp, dn, fn in os.walk(ROOT):
    dn[:] = [x for x in dn if x != 'target' and not x.startswith('.')]
    for f in fn:
        if f.endswith('.rs'):
            RUST.append(os.path.join(dp, f))

PATHCH = re.compile(r'[A-Za-z0-9/\-_.]')


def pathchar(c):
    return c.isalnum() or c in '/-_.'


for path in DOCS:
    text = open(path, encoding='utf-8').read()
    lines = text.splitlines()
    ctext = collapse(text)
    base = os.path.basename(path)

    # OPTOUT
    for i, l in enumerate(lines):
        if HISTORICAL_COUNT in l:
            add('OPTOUT', path, i + 1, l.strip()[:160])
    opted_out = HISTORICAL_COUNT in text

    # SUPERSEDED (phrases over collapsed text; numbers per line)
    for stale in ['39 datasets', '1,251 lines across 24 governorates', '92%']:
        cs = collapse(stale)
        st = 0
        while True:
            at = ctext.find(cs, st)
            if at < 0:
                break
            ln, snip = locate(text, ctext, at, len(cs))
            add('SUPERSEDED', path, ln, f'`{stale}` … {snip}')
            st = at + 1
    for i, l in enumerate(lines):
        for sp in spellings_of(2898):
            if states_number(l, sp):
                add('SUPERSEDED', path, i + 1, f'`{sp}` … {l.strip()[:160]}')

    if not opted_out:
        # COVERAGE (raw text contains)
        for i, l in enumerate(lines):
            for s in ['7.5%', '73 of 971']:
                if s in l:
                    add('COVERAGE', path, i + 1, f'`{s}` … {l.strip()[:160]}')
        # TOOLS
        for wrong in range(floor, 41):
            if wrong in legit:
                continue
            for phrase in [f'{wrong} tools', f'{spelled(wrong)} tools']:
                for at in states_count_at(ctext, phrase):
                    ln, snip = locate(text, ctext, at, len(phrase))
                    add('TOOLS', path, ln, f'`{phrase}` … {snip}')
        # PROGRAMS
        for real, d, nouns in SUBJECTS:
            for wrong in range(real + 1, 25):
                for noun in nouns:
                    for phrase in [f'{wrong} {noun}', f'{spelled(wrong)} {noun}']:
                        for at in states_count_at(ctext, phrase):
                            ln, snip = locate(text, ctext, at, len(phrase))
                            add('PROGRAMS', path, ln, f'`{phrase}` (real {real}) … {snip}')
            for wrong in range(1, 25):
                if wrong == real:
                    continue
                for noun in nouns:
                    for w in [str(wrong), spelled(wrong)]:
                        for shape in [f'all {w} {noun}', f'the {w} {noun}', f'there are {w} {noun}',
                                      f'{w} {noun} are built', f'{w} {noun} in `{d}`']:
                            for at in states_count_at(ctext, shape):
                                ln, snip = locate(text, ctext, at, len(shape))
                                add('PROGRAMS', path, ln, f'`{shape}` (real {real}) … {snip}')

    # SRCPATH (all documents, marker or not)
    for span in text.split('`')[1::2]:
        if (span.endswith('.rs') and '/' in span and not re.search(r'\s', span)
                and not any(c in span for c in '*<{') and '::' not in span):
            if not os.path.isfile(os.path.join(ROOT, span)):
                add('SRCPATH', path, 0, f'`{span}`')
    # TESTINFILE
    joined = ' '.join(text.split())
    spans = joined.split('`')[1::2]
    for a, b in zip(spans, spans[1:]):
        if not (a and re.fullmatch(r'[a-z0-9_]+', a)) or not b.endswith('.rs'):
            continue
        if f'`{a}` in `{b}`' not in joined:
            continue
        cands = [os.path.join(ROOT, b)] if '/' in b else [p for p in RUST if os.path.basename(p) == b]
        ok = False
        for c in cands:
            try:
                if f'fn {a}(' in open(c, encoding='utf-8', errors='replace').read():
                    ok = True
            except OSError:
                pass
        if not ok:
            add('TESTINFILE', path, 0, f'`{a}` in `{b}`')

    # MODPATH and SCRIPT (per line)
    for i, l in enumerate(lines):
        for prefix in ['crates/', 'servers/', 'tests/']:
            st = 0
            while True:
                at = l.find(prefix, st)
                if at < 0:
                    break
                st = at + 1
                if at > 0 and pathchar(l[at - 1]):
                    continue
                name = ''
                for c in l[at:]:
                    if pathchar(c):
                        name += c
                    else:
                        break
                if not name.endswith('.rs'):
                    continue
                if not os.path.isfile(os.path.join(ROOT, name)):
                    add('MODPATH', path, i + 1, f'`{name}`')
        st = 0
        while True:
            at = l.find('scripts/', st)
            if at < 0:
                break
            st = at + 1
            name = ''
            for c in l[at:]:
                if pathchar(c):
                    name += c
                else:
                    break
            if name.endswith('.sh') and not os.path.isfile(os.path.join(ROOT, name)):
                add('SCRIPT', path, i + 1, f'`{name}`')

    # SQL
    STALE = ['HTTP 500', 'unusable', 'must still 500', '500 with an HTML', '500, HTML']
    FIXED = ['2026-08-17', 'HTTP 200', 'Corrected', 'Re-tested']
    named = [i for i, l in enumerate(lines) if 'datastore_search_sql' in l]
    for i, l in enumerate(lines):
        if not any(s in l for s in STALE):
            continue
        if not any(abs(i - j) <= 8 for j in named):
            continue
        beside = '\n'.join(lines[max(0, i - 3): min(len(lines), i + 4)])
        if not any(f in beside for f in FIXED):
            add('SQL', path, i + 1, l.strip()[:200])

    # REVISIT (docs/, name must not contain 'AUDIT-')
    if 'AUDIT-' not in rel(path):
        for at, line in enumerate(lines):
            if '| Revisit |' in line:
                for j in range(at + 1, len(lines)):
                    row = lines[j]
                    if not row.lstrip().startswith('|'):
                        break
                    if row.lstrip().startswith('|---'):
                        continue
                    if not backed(row):
                        add('REVISIT', path, j + 1, row.strip()[:200])
                continue
            if not states_a_trigger(line):
                continue
            if not backed('\n'.join(window(lines, at))):
                add('REVISIT', path, at + 1, line.strip()[:200])

for g, p, l, w in offenders:
    print(f'{g}\t{p}:{l}\t{w}')
print(f'# {len(offenders)} offenders; scheduled live tests: {len(TESTS)}; servers={servers} crates={crates}; '
      f'legit tool counts={sorted(legit)}', file=sys.stderr)
sys.exit(1 if offenders else 0)
