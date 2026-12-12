#!/usr/bin/env bash
# Stage 11 checks over the rendered audit documents. Usage: validate_docs.sh  (run from anywhere)
# Prints one line per check; details go to logs/validate_docs.log.
REPO=/home/user/tn-gov-data-mcp; A=/tmp/claude-0/s/915362962993/scratchpad/audit; N=/tmp/claude-0/s/915362962993/scratchpad/node-tools
D=$REPO/docs/05-architecture/audit-2026-12; ADR=$REPO/docs/05-architecture/decisions; L=$A/logs/validate_docs.log; : > $L
run() { local name="$1"; shift; echo "== $name: $*" >> $L; if "$@" >> $L 2>&1; then echo "PASS  $name"; else echo "FAIL  $name (see $L)"; fi; }
run "question register parses as CSV with 252 unique rows and no blank status" python3 - <<PY
import csv, sys
rows = list(csv.DictReader(open('$D/question-register.csv', encoding='utf-8', newline='')))
ids = [r['question_id'] for r in rows]; want = [f'Q{i:03d}' for i in range(1, 253)]
bad = [r['question_id'] for r in rows if not all(r[k].strip() for k in ('decision_status', 'implementation_status', 'evidence_status', 'investigation_class', 'primary_category', 'current_state_summary', 'assessment', 'target_recommendation', 'decision_owner', 'validation'))]
print(len(rows), 'rows;', len(set(ids)), 'unique; blank required fields in', bad[:10])
sys.exit(0 if ids == want and not bad else 1)
PY
run "Mermaid blocks parse" bash -c "cd $N && node $A/tools/validate_mermaid.js $D/*.md $ADR/*.md"
run "Markdown lint (default rules; line length, inline HTML, first-line heading and table style off)" bash -c "cd $N && ./node_modules/.bin/markdownlint-cli2 '$D/*.md' '$ADR/*.md'"
run "repository docs check (index, links, refuted endpoints)" bash -c "cd $REPO && ./scripts/check-docs.sh"
run "no hand-written working labels or scratch paths in published docs" bash -c "! grep -rnE 'tests/audit-work|/tmp/claude|scratchpad|\\[\\[[A-Z#]' $D $ADR"
run "every decision record is PROPOSED" bash -c "for f in $ADR/ADR-*.md; do grep -qE '\\| *Status *\\| *\`?PROPOSED' \$f || { echo \$f; exit 1; }; done"
