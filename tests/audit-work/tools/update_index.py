#!/usr/bin/env python3
"""Add (or refresh) the audit and decision-record sections of docs/00-index/DOCS-INDEX.md.

  update_index.py [--repo <dir>] [--check]

Idempotent: the two sections are replaced as a whole each time. The entries are built from
the files on disk, so a document that is rendered later is picked up by running this again.
"""
import os, re, sys
REPO = '/home/user/tn-gov-data-mcp'
if '--repo' in sys.argv: REPO = sys.argv[sys.argv.index('--repo') + 1]
INDEX = os.path.join(REPO, 'docs/00-index/DOCS-INDEX.md')
AUDIT = 'docs/05-architecture/audit-2026-12'
ADR = 'docs/05-architecture/decisions'
DESC = {
 'README.md': 'where to start: summary, document map and how to read the status fields',
 '00-audit-method-and-scope.md': 'what was inspected, how answers were checked, and what was not assessed',
 'current-state-architecture.md': 'the system as built at the audited commit, with diagrams',
 'target-architecture.md': 'the recommended direction, and the decisions it depends on',
 'question-register.csv': 'one row per question, for filtering and sorting',
 'coverage-traceability.md': 'every question mapped to its category document, issues and the earlier audit',
 'architecture-risk-register.md': 'architecture risks with likelihood, impact and the issue tracking each',
 'quality-assessment.md': 'thirteen quality attributes rated from the evidence',
 'github-roadmap.md': 'the milestones and issues the audit opened or reused, in sequence',
 'code-review.md': 'repository-wide code review: confirmed findings by severity',
 'tech-debt-register.md': 'technical debt scored by impact, risk and effort, with a phased plan',
}
def title(path):
    for line in open(path, encoding='utf-8'):
        if line.startswith('# '): return line[2:].strip()
    return os.path.basename(path)
def entries(rel, special_first=('README.md',)):
    d = os.path.join(REPO, rel)
    if not os.path.isdir(d): return []
    names = sorted(n for n in os.listdir(d) if n.endswith('.md') or n.endswith('.csv'))
    names = [n for n in special_first if n in names] + [n for n in names if n not in special_first]
    out = []
    for n in names:
        sub = rel[len('docs/'):] + '/' + n
        if n in DESC and rel == AUDIT: d2 = DESC[n]
        elif re.match(r'\d\d-', n): d2 = 'category ' + n[:2].lstrip('0') + ': ' + re.sub(r'^(Category )?\d+\s*[.—:-]\s*', '', title(os.path.join(d, n))).lower().replace('mcp', 'MCP').rstrip('.')
        elif n == 'README.md': d2 = 'how decision records work here, and the list of records with their status'
        else: d2 = re.sub(r'^ADR-\d+\s*[—:-]\s*', '', title(os.path.join(d, n))).rstrip('.')
        out.append(f'- {sub} — {d2}')
    return out
def section(heading, intro, lines):
    return f'## {heading}\n\n{intro}\n\n' + '\n'.join(lines) + '\n\n'
H1, H2 = 'Architecture audit, December 2026', 'Architecture decision records'
a, b = entries(AUDIT), entries(ADR)
text = open(INDEX, encoding='utf-8').read()
for h in (H1, H2):
    text = re.sub(r'## ' + re.escape(h) + r'\n.*?(?=^## )', '', text, flags=re.S | re.M)
new = ''
if a:
    new += section(H1, 'A dated record of an architecture audit of the whole repository: 252 questions answered\n'
                       'against one commit, with the evidence for each answer. It describes the repository as it\n'
                       'was on that date and is not kept current; the documents above are.', a)
if b:
    new += section(H2, 'Decisions the audit proposes. Each record stays proposed until the owner named in it\n'
                       'accepts or rejects it in the linked issue.', b)
m = re.search(r'^## Runbooks\n', text, flags=re.M)
if not m: sys.exit('DOCS-INDEX.md has no "## Runbooks" heading to insert before')
text2 = text[:m.start()] + new + text[m.start():]
if '--check' in sys.argv:
    cur = open(INDEX, encoding='utf-8').read()
    print('index is current' if cur == text2 else 'index would change'); sys.exit(0 if cur == text2 else 1)
open(INDEX, 'w', encoding='utf-8').write(text2)
print(f'DOCS-INDEX.md: {len(a)} audit entries, {len(b)} decision entries')
