export const meta = {
  name: 'audit-w4b-issue-details',
  description: 'Write the full content of every planned GitHub issue in batches, then adversarially verify each batch (resumable; nothing is sent to GitHub by this workflow)',
  phases: [
    { title: 'Write', detail: 'one writer per batch of planned issues' },
    { title: 'Verify', detail: 'one adversarial verifier per batch checks evidence and acceptance criteria' },
  ],
}
const A = '/tmp/claude-0/s/915362962993/scratchpad/audit'
const OPT = (args && args.model) ? { model: args.model } : {}
const VOPT = (args && args.verifyModel) ? { model: args.verifyModel } : {}
const NOVERIFY = !!(args && args.noVerify)
const SKIPWRITE = !!(args && args.skipWrite)
const batches = (args && args.batches) || []
const DONE = { type: 'object', properties: { summary: { type: 'string', description: 'At most 60 words' }, complete: { type: 'boolean' } }, required: ['summary', 'complete'] }

const SHAPE = `{ "key": "I-012",
  "outcome": "the specific decision, investigation result or deliverable this issue exists to produce — two to four sentences a maintainer can act on",
  "priority_rationale": "why this priority, from the evidence",
  "current_state": "markdown. What exists today, as observed: behaviour, components, tests, documents. Mark each statement that is not directly observed with 'Assumption:' or 'Inference:'. 120-300 words.",
  "evidence": ["\`crates/tn-http/src/client.rs:446-479\` — what these lines show", "\`tests/conformance/tests/read_only.rs::test_name\` — what the test demonstrates", "command run and its result", "external source title and URL in angle brackets"],
  "gap_and_impact": "what is missing, undecided or deficient, and why it matters to users, operators or the business — without overstating",
  "tasks": ["concrete task", "..."],
  "acceptance": ["observable, testable criterion", "..."],
  "dependencies_note": "sequencing a reader needs beyond the blocked-by links, or 'None'",
  "risks_tradeoffs": "considerations, assumptions and trade-offs of doing (and of not doing) this work" }`

const RULES = `RULES FOR ISSUE CONTENT
- The reader is a maintainer who has never seen the audit. The issue must stand alone: say what, where and why in plain sentences. No internal working labels (unit ids such as U05, chunk ids, gap ids, "the digest", "the map"). Refer to audit questions as plain ids like Q045, to existing issues as #57, to code as backticked repo-relative paths with line ranges. Do not write markdown links — a script adds them. To cite a code-review finding or a technical-debt item, write its reference token exactly as the show tool prints it, for example [[CR:X2-F01]] or [[TD:X1-D03]]; the script publishes it under its public number with a link. Never write a gap id (G-Q…) or a planned-issue key (I-…, X-…): name another planned issue by its title, an existing GitHub issue by its number (#77). The small programs and generated files the audit used to reproduce findings are not in the repository: describe the input and the observed output, never a path to them.
- Facts must be true today. Open the main evidence locations before you cite them (the validator checks that paths and line ranges exist). Take facts from the answer records and review findings shown by the show tool; where the code differs from a record, follow the code and say so in your returned summary.
- Tasks by type. Decision: prepare the options and their consequences for the owner; the owner decides; the decision is recorded where the repository records decisions and the proposed decision record is updated by its owner — the tasks must not presuppose which option wins. Investigation: a bounded question, the method, and the artefact that records the result. Bug: reproduce with a failing test, fix, regression test. Engineering: design note if needed, implementation, tests, documentation. Validation: the test, measurement or review to add and where its result is recorded. Documentation: which document, which statements, which guard keeps it true. Epic: tasks may be an empty list (its children are listed by the script); its acceptance says when the theme is done.
- Acceptance criteria are observable and testable: a named test passes, a command prints a stated result, a document contains a stated section, an owner's decision is recorded in a stated place. Not "is improved", not "is robust". Two to six per issue.
- Where work depends on an undecided decision, say which planned issue decides it (by its title) and write the tasks so they hold whichever way the decision goes, or state the assumption.
- Respect the repository's hard rules: read-only towards the portals, never disable TLS verification, no live portal tests by default (live checks are opt-in), every commit references an issue. Never propose hosting, deployment or infrastructure design (out of scope) — state an application-level requirement and the assumption instead.
- No dates, no people's names, no invented numbers, thresholds or guarantees (where a target number is needed, the task is to measure and have the owner set it). No legal conclusions: legal questions are tasks for qualified legal review, owner Legal Counsel. No credentials or secret values, ever.`

const writePrompt = (keys, n) => `First read ${A}/CONTEXT.md completely and obey it, including the "Interruption safety" section. Do not read the governing brief (BRIEF.md): everything you need from it is in this prompt. Be economical with tool calls: one show call per key; open only the evidence locations you rely on, with a line range (sed -n) rather than a whole file; write each file once; run the validator once for the whole batch at the end.

You are writing the content of planned GitHub issues that result from an architecture audit of this repository. The plan (titles, types, priorities, milestones, parents, dependencies) is fixed in ${A}/gh/issue_plan.json; you write the substance. A script will assemble each body with the brief's required sections and create the issue; you send nothing to GitHub.

Your batch (${n}): ${keys.join(', ')}.
For each key run:  python3 ${A}/tools/show.py issue <key>   — it prints the plan entry, its parent, what blocks it and what it blocks, the full gap records, the answer records of its questions (current state, evidence, assessment, proposed target, validation), its review findings and debt items, its risks and its decision record. For a decision record read the file under ${A}/synth/adr/ too.

Write one file per key: ${A}/gh/issues/<key>.json, shape:
${SHAPE}

${RULES}

Work one issue at a time and save each file as you finish it (files may already exist from an interrupted run: keep the sound ones). When all are written run:
  python3 ${A}/tools/validate_plan.py --details ${keys.join(',')}
and fix until it prints OK. Return the structured result (complete = true only when it prints OK).`

const verifyPrompt = (keys, n) => `First read ${A}/CONTEXT.md completely and obey it, including the "Interruption safety" section. Do not read the governing brief (BRIEF.md): everything you need from it is in this prompt. Be economical with tool calls: one show call per key; open only the evidence locations you rely on, with a line range (sed -n) rather than a whole file; write each file once; run the validator once for the whole batch at the end.

You are the ADVERSARIAL VERIFIER of the content of planned GitHub issues, written by another agent: ${keys.map(k => `${A}/gh/issues/${k}.json`).join(', ')}. These will be published as GitHub issues under the repository owner's name, so an untrue statement or an untestable criterion is a real defect. For each key run  python3 ${A}/tools/show.py issue <key>  to see what the issue is supposed to carry.

${RULES}

For EVERY file: (1) open each cited path and line range and confirm it shows what is claimed; correct or remove what does not hold; (2) check every factual sentence in current_state against the code or the answer record — mark what is inference; (3) check the outcome matches the plan entry's type and summary, and that a Decision does not presuppose its answer; (4) rewrite any acceptance criterion that is not observable and testable; (5) check tasks are concrete, complete for the type, and do not break the repository's hard rules or drift into infrastructure; (6) remove internal working labels, dates, names, invented numbers, legal conclusions, anything resembling a credential; (7) check the text stands alone for a reader who never saw the audit.
Correct the files IN PLACE. Then write ${A}/gh/issues/_verified_${n}.json: { "batch": "${n}", "items": [ { "key": "I-0xx", "verdict": "UPHELD | CORRECTED | NEEDS_HUMAN", "changes": "what and why, or 'none'" } ] }.
Run  python3 ${A}/tools/validate_plan.py --details ${keys.join(',')}  until it prints OK. Return the structured result (summary: verdict counts and the most significant corrections; complete = true only when it prints OK and every key has a verdict).`

const results = await pipeline(
  batches.map((keys, i) => ({ keys, n: 'B' + String((args && args.offset || 0) + i + 1).padStart(2, '0') })),
  b => SKIPWRITE ? { summary: 'already written', complete: true } : agent(writePrompt(b.keys, b.n), { label: `write:${b.n}`, phase: 'Write', schema: DONE, ...OPT }),
  (prev, b) => (prev && prev.complete && !NOVERIFY)
    ? agent(verifyPrompt(b.keys, b.n), { label: `verify:${b.n}`, phase: 'Verify', schema: DONE, ...VOPT }).then(v => ({ write: prev, verify: v }))
    : { write: prev, verify: null },
)
return results
