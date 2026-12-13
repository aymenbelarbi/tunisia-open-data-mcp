export const meta = {
  name: 'audit-w4c-verify-plan',
  description: 'Adversarially verify the planned GitHub backlog in fixed parts (key lists passed in args), then run whole-plan checks; resumable, nothing is sent to GitHub',
  phases: [
    { title: 'Verify', detail: 'one adversarial verifier per fixed list of planned issues' },
    { title: 'Whole plan', detail: 'cycles, duplicates across parts, milestones, final validator' },
  ],
}
const A = '/tmp/claude-0/s/915362962993/scratchpad/audit'
const OPT = (args && args.model) ? { model: args.model } : {}
const parts = (args && args.parts) || []
const whole = !!(args && args.whole)
const DONE = { type: 'object', properties: { summary: { type: 'string', description: 'At most 80 words' }, complete: { type: 'boolean' } }, required: ['summary', 'complete'] }
const T = `python3 ${A}/tools/plan.py`

const PRE = `First read ${A}/CONTEXT.md completely and obey it, including the "Interruption safety" section.

You are planning the GitHub engineering backlog that results from an architecture audit of this repository. Read "Stage 8", "Stage 9" and section 6 of the governing brief ${A}/BRIEF.md now: they are binding. The purpose is a usable, dependency-aware roadmap — not a ticket per question.

Working records (all verified by a second reader):
- Gaps: every gap the 252 answer records raise (ids like G-Q045-1), pre-grouped by near-identical title (groups GG-001 ..., a suggestion only). List them with the plan tool (below). Everything about one item:  python3 ${A}/tools/show.py q Q045 | gap G-Q045-1 | finding U05-F02 | risk R-03 | issue I-012
- ${A}/synth/review_digest.md — verified code-review findings (ids like U05-F02) and technical-debt items (ids like U05-D01), with severity or scores.
- ${A}/synth/risks.json — the risk register (R-01 ...). ${A}/synth/adr/index.json and the files beside it — the proposed decision records (ADR-0001 ...), each listing the Decision gaps it would settle.
- ${A}/synth/target-architecture.md — the proposed target and its transition plan. ${A}/synth/category/*.md — category narratives with their decision tables.
- Existing GitHub issues: ${A}/existing_issues_index.md (all, open and closed) and ${A}/existing_issues_open.md (bodies of the open ones): notably #55 first release, #57 OAuth, #67 the repository's own roadmap, #68 owner decisions, #76-#83 its open epics, #92, #93 open items. Issue #94 is this audit's own tracking issue and is not part of the backlog.

THE PLAN lives in ${A}/gh/issue_plan.json. NEVER edit that file by hand and never rewrite it: change it only through the plan tool, which saves after every command, so nothing is lost if you are cut off. Run  ${T} help  once to see every command. The ones you need most:
  ${T} list [--milestone M1] [--type Decision] [--parent I-0xx] [--orphans]        one line per issue (g/f/d/r/a/b = counts of gaps, findings, debt items, risks, decision records, blockers)
  ${T} unassigned gaps|findings|debt|risks|adrs [--category 4 5] [--type Decision | --not-type Decision] [--unit U05 U06] [--full]
  ${T} issue new --title "..." --type Engineering --priority P2 --owner "Technical Lead" --milestone M2 --summary "..." --labels area:security --parent I-0xx --blocked-by I-0aa I-0bb --gaps G-Q045-1 G-Q046-2 --findings U05-F02 --debt U05-D01 --risks R-03
  ${T} issue I-012 --gaps G-Q047-1 --add-blocked-by I-003         (list options ADD to an existing issue; single-value options replace)
  ${T} reuse 57 --type Engineering --priority P2 --owner "Security Owner" --milestone M3 --note "why it genuinely matches and what the audit adds" --gaps ...
  ${T} move ID ... --to I-012      ${T} drop ID ... --from I-012      ${T} not-tracked ID ... --reason "..."      ${T} delete I-012 [--move-to I-013]
  ${T} show I-012      ${T} where G-Q045-1      ${T} check            (check lists structural problems; coverage that is still missing is only a warning until the final check)
An issue's related questions (qids) are filled in from its gaps automatically; add others with --qids when a finding or debt item bears on a question. The tool refuses an id that another issue already carries.
START every step by running  ${T} list  and the relevant  ${T} unassigned ...  command: an earlier run of your step may have been cut off, and other steps have already planned part of the backlog. Never recreate something that exists; extend it.

PLANNING RULES
1. One issue per independently actionable outcome. Merge items only when they share the same underlying gap AND the same deliverable AND the same accountable role; several questions may then map to one issue. Split when the decision, the investigation, the implementation and the validation have different owners or can be delivered independently. Keep an issue small enough to finish and review as one piece of work.
2. Decisions first. Every proposed decision record has exactly one PRIMARY issue of type Decision that lists it (--adrs), owned by the record's owner role; it carries the record's Decision gaps that belong to that owner and are settled by that same decision. A Decision gap that the record lists but that is accountable to a different role (for example Legal Counsel inside a Product Owner record), or that can be decided independently of the record's main choice, gets its own Decision issue for that role (merge those of the same role and subject); that issue names the record in its summary, has the same parent, and does not take --adrs. An implementation issue that cannot responsibly start before a decision is blocked by that Decision issue. Never plan an implementation issue without its prerequisite decision. Commercial, legal and risk-acceptance choices are Decision issues for their owners — never pre-decide them in a title or summary.
3. Parents. Group substantial themes under issues of type Epic (each with at least three children, one level only). An Epic states the theme's outcome and carries no gaps of its own. Reuse one of the repository's open epics as a parent only where the theme truly matches; otherwise create a new Epic and name the related existing epic in its summary.
4. Reuse before create. Reuse an existing open issue only if its root cause, scope, accountable role, deliverable and acceptance criteria genuinely match (rule from the brief). If it merely overlaps, plan a new issue and name the related issue number in the summary. Never reuse a closed issue.
5. Milestones are outcome groupings, four to seven of them, created only where issues justify them. Start from the brief's suggested themes and adapt them to the findings. The repository already uses "M14 — ..." style titles for its own roadmap epics, so give these milestones plain outcome titles that do not start with a letter-number code (the keys M1, M2 are internal only). No dates. Every issue gets a milestone; an Epic takes the milestone of its theme.
6. Priority: P0 only for a confirmed critical exposure, integrity failure or blocked core workflow (then add --p0-justification); P1 significant security, privacy, correctness, reliability or commercial risk; P2 meaningful improvement; P3 useful and non-blocking. Unknown is not low. Base it on the evidence in the records, not on the gap's first guess alone.
7. Coverage is checked by a validator: every gap, every finding and every debt item must end up in exactly one non-Epic issue, or in not-tracked with a real reason; every risk must be listed by at least one issue; every decision record by exactly one Decision issue.
8. Titles are outcome-style, 15 to 110 characters, specific and self-contained for a maintainer who never saw the audit, with no bracketed prefix (the script adds the type). Summaries state the deliverable in one to three sentences. No internal working labels (unit ids such as U05, group ids such as GG-012, chunk ids), no dates, no people's names, no invented numbers, no legal conclusions.
9. Labels: only these existing ones, where they fit: area:ci, area:ckan, area:crawl, area:docs, area:foundation, area:ins, area:release, area:security, area:tabular, area:testing, portal:agridata, portal:data-gov-tn, portal:environnement, portal:industrie, portal:ins, portal:interieur, portal:openculture, portal:registre, portal:transport, blocked:upstream. The script adds the type and priority labels.
10. No speculative work, no vague umbrellas, no duplicates.`

const VPRE = `${PRE}

You are an ADVERSARIAL VERIFIER of the plan, which other agents wrote. Assume it has errors; find them and fix them through the plan tool (keys stay stable — never renumber; you may add issues, change fields, move or drop ids, delete an issue with --move-to).  python3 ${A}/tools/show.py issue <key>  prints everything an issue carries: its gaps with summaries and acceptance, its questions with their statuses, its findings, debt items and risks.
Append what you change to ${A}/gh/plan_verification.jsonl, one JSON object per line: { "verifier": "<your step id>", "key": "I-0xx", "change": "...", "why": "..." } (create the file if it does not exist; if you find nothing wrong with an issue write nothing for it). If the file already has lines from your step id, an earlier run was cut off: continue after the last issue it mentions.`
const VCHECKS = `Check each of your issues for:
1. Merges: do all gaps, findings and debt items in the issue really share one deliverable and one accountable role? Split false merges into a new issue. Is it the same work as another planned issue? Then merge (keep the lower key:  ${T} delete <higher> --move-to <lower> ).
2. Reuse: for an X- issue open the existing issue's body in ${A}/existing_issues_open.md: do scope, owner, deliverable and acceptance genuinely match? If not, delete it and plan a new issue that names the related one. For a new issue: search ${A}/existing_issues_index.md by keyword — does an OPEN existing issue already cover exactly this? Then reuse it instead.
3. Decisions and dependencies: an implementation issue whose questions have decision status UNDECIDED or CONFLICTING must be blocked by the Decision issue that settles them. No Decision is pre-decided by a title or summary. Dependencies run from foundations to dependants.
4. Type, priority, owner: is the type right (a missing test is Validation, an unknown is Investigation, a PLAUSIBLE finding is not a Bug)? Is each P0 and P1 justified by evidence in the records, and is anything serious rated P3? Is the owner the role that can actually approve or deliver it (legal questions: Legal Counsel; commercial model: Commercial Owner)?
5. Milestone and parent: the right outcome grouping; an Epic parent only where the theme fits.
6. Title and summary: outcome-style, specific, self-contained; no internal working labels (U05, GG-012, X3), no dates, no names, no invented numbers, no legal conclusions.`

const partPrompt = (p) => `${VPRE}

YOUR PART (step id ${p.id}): exactly these planned issues, and no others — other verifiers are checking the rest at the same moment through the same tool:
${p.keys.join(' ')}
Read them in groups of about eight with the compact view:  python3 ${A}/tools/show.py brief ${p.keys.slice(0, 3).join(' ')} ...  (title, summary, type, priority, owner, milestone, parent, blockers, and one line per gap, question, finding and debt item). Use  python3 ${A}/tools/show.py issue <key>  only where the compact view leaves a doubt, and  ${T} list  to look for the same work elsewhere in the plan. A key the compact view reports as no longer in the plan was merged by another verifier: skip it.
${VCHECKS}
${p.kind === 'structure' ? `Your part holds the Decision issues, the Epics and the reused existing issues (keys starting X-). Also check: every decision record has exactly one primary Decision issue owned by the record's owner; supporting decisions for other roles exist where the record's gaps have other owners; each Epic has at least three children and a real outcome; the milestones (read the plan file's "milestones" array, do not edit it by hand: use  ${T} milestone ) have outcome titles without a letter-number code and without dates, real goals, observable success criteria and sequence notes that put foundations first; each not-tracked reason is real — anything actionable there becomes an issue.
` : ''}When you merge, keep the lower key ( ${T} delete <higher> --move-to <lower> ) and rewrite the surviving title and summary so they state everything the issue now delivers. Only merge one of your issues into another, or another's issue into yours when it is plainly the same work.
Finish with  ${T} check  showing no problem lines for your issues. Return the structured result (summary: issues examined, changed, split, merged, re-prioritised; complete = true when every issue of your part was examined).`

const wholePrompt = `${VPRE}

YOUR PART (step id VZ): the plan as a whole, after other verifiers have checked every issue in parts. Run  ${T} list  and read all of it.
1. Same work twice: two issues anywhere in the plan that deliver the same thing (verifiers of different parts could not see each other's lists). Merge, keeping the lower key, and rewrite the surviving title and summary.
2. Dependencies: no cycle; none that runs from a foundation to its dependant the wrong way; every implementation issue whose questions are UNDECIDED or CONFLICTING is blocked by the Decision issue that settles them (a script over ${A}/gh/issue_plan.json and the answer records under ${A}/answers finds candidates quickly; judge each).
3. Every issue has a milestone and, where a theme fits, an Epic parent; every Epic has at least three children; no speculative issue; no title with an internal working label, a date, a person's name or an invented number.
4. Priorities across the plan are consistent: compare the P1 list and the P3 list side by side and correct what is out of line with the evidence. A High review finding is not P3; nothing is P0 without a confirmed critical exposure.
5. Run the FINAL validator:  python3 ${A}/tools/validate_plan.py  must print OK — fix what it reports.
Return the structured result (summary: what you merged, re-linked, re-prioritised, and the final counts by type; complete = true only when the final validator prints OK).`

phase('Verify')
const out = await parallel(parts.map(p => () => agent(partPrompt(p), { label: `verify:${p.id}`, phase: 'Verify', schema: DONE, ...OPT }).then(r => ({ id: p.id, result: r }))))
let wz = null
if (whole) { phase('Whole plan'); wz = await agent(wholePrompt, { label: 'verify:whole-plan', phase: 'Whole plan', schema: DONE, ...OPT }) }
return { parts: out, whole: wz }
