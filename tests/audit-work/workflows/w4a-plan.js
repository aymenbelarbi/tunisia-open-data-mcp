export const meta = {
  name: 'audit-w4a-issue-plan',
  description: 'Plan the GitHub backlog: group gaps, findings and debt into milestones, parent issues, child issues and dependencies; adversarially verify the plan; write the roadmap narrative (resumable)',
  phases: [
    { title: 'Plan', detail: 'planner groups the gaps and decisions, then assigns review findings and debt' },
    { title: 'Verify', detail: 'adversarial check of merges, reuse, priorities and dependencies' },
    { title: 'Narrate', detail: 'roadmap narrative from the verified plan' },
  ],
}
const A = '/tmp/claude-0/s/915362962993/scratchpad/audit'
const OPT = (args && args.model) ? { model: args.model } : {}
const VOPT = (args && args.verifyModel) ? { model: args.verifyModel } : {}
const NOPT = (args && args.narrateModel) ? { model: args.narrateModel } : {}
const skip = (args && args.skip) || []
const DONE = { type: 'object', properties: { summary: { type: 'string', description: 'At most 80 words' }, complete: { type: 'boolean' } }, required: ['summary', 'complete'] }

const PRE = `First read ${A}/CONTEXT.md completely and obey it, including the "Interruption safety" section.

You are planning the GitHub engineering backlog that results from an architecture audit of this repository. Read "Stage 8", "Stage 9" and section 6 of the governing brief ${A}/BRIEF.md now: they are binding. The purpose is a usable, dependency-aware roadmap — not a ticket per question.

Working records (all verified):
- ${A}/gh/gap_groups.md — every gap the 252 answer records raise, pre-grouped by near-identical title (a suggestion only). Full gap records: ${A}/synth/gaps.json. To see everything about one item run: python3 ${A}/tools/show.py q Q045 | gap G-Q045-1 | finding U05-F02 | risk R-03.
- ${A}/synth/review_digest.md — verified code-review findings (ids like U05-F02) and technical-debt items (ids like U05-D01), with severity or scores.
- ${A}/synth/risks.json — the risk register (R-01 ...). ${A}/synth/adr/index.json — the proposed decision records (ADR-0001 ...), each listing the Decision gaps it would settle.
- ${A}/synth/target-architecture.md — the proposed target and its transition plan. ${A}/synth/category/*.md — category narratives with their decision tables.
- Existing GitHub issues: ${A}/existing_issues_index.md (all 85, open and closed) and ${A}/existing_issues_open.md (bodies of the open ones). Read the open ones before planning: notably #55 first release, #57 OAuth, #67 the repository's own roadmap, #68 owner decisions, #76-#83 its open epics, #92, #93 open items. Issue #94 is this audit's own tracking issue and is not part of the backlog.

THE PLAN FILE: ${A}/gh/issue_plan.json
{ "milestones": [ { "key": "M1", "title": "...", "goal": "the outcome, at least a sentence", "success_criteria": ["observable criterion", "..."], "sequence_note": "what must be settled first, and what this milestone unblocks" } ],
  "issues": [
    { "key": "I-001", "title": "outcome-style title, 15-110 chars, no bracketed prefix", "type": "Epic | Decision | Investigation | Bug | Engineering | Validation | Documentation",
      "priority": "P0 | P1 | P2 | P3", "labels": ["area:security"], "milestone": "M1", "owner_role": "Product Owner | Technical Lead | Data Steward | Security Owner | Commercial Owner | Legal Counsel",
      "summary": "the deliverable in one to three sentences", "qids": ["Q0xx"], "gap_ids": ["G-Q0xx-1"], "finding_ids": [], "debt_ids": [], "risk_ids": ["R-01"], "adr_ids": ["ADR-0001"],
      "parent": "I-0xx or null", "blocked_by": ["I-0xx"] },
    { "key": "X-57", "reuse": 57, "title": "the existing title, copied", "type": "...", "priority": "...", "owner_role": "...", "milestone": "M3",
      "reuse_note": "why the existing issue's root cause, scope, owner, deliverable and acceptance genuinely match, and what this audit adds to it", "qids": [], "gap_ids": [], "risk_ids": [], "adr_ids": [], "parent": null, "blocked_by": [] } ],
  "not_tracked": [ { "id": "G-Q0xx-1 or a finding or debt id", "reason": "precisely why no GitHub work is warranted" } ] }
Labels: only these existing ones, where they fit: area:ci, area:ckan, area:crawl, area:docs, area:foundation, area:ins, area:release, area:security, area:tabular, area:testing, portal:agridata, portal:data-gov-tn, portal:environnement, portal:industrie, portal:ins, portal:interieur, portal:openculture, portal:registre, portal:transport, blocked:upstream. The script adds the type and priority labels. Do not invent labels.

PLANNING RULES
1. One issue per independently actionable outcome. Merge gaps only when they share the same underlying gap AND the same deliverable AND the same accountable role; several questions may then map to one issue. Split when the decision, the investigation, the implementation and the validation have different owners or can be delivered independently.
2. Decisions first. Every proposed decision record gets exactly one issue of type Decision that lists it in adr_ids, owned by the record's owner role, carrying the Decision gaps the record names. An implementation issue that cannot responsibly start before a decision is blocked_by that Decision issue. Never plan an implementation ticket that lacks its prerequisite decision. Commercial, legal and risk-acceptance choices are Decision issues for their owners — do not pre-decide them in a title or summary.
3. Parents. Group substantial themes under issues of type Epic (each with at least three children, one level only). An Epic states the theme's outcome; it may list the questions and risks of its children. Reuse one of the repository's open epics as a parent only where the theme truly matches; otherwise create a new Epic and name the related existing epic in its summary.
4. Reuse before create. Reuse an existing open issue only if its root cause, scope, accountable role, deliverable and acceptance criteria genuinely match (rule from the brief). If it merely overlaps, plan a new issue and name the related issue number in the summary. Never reuse a closed issue.
5. Milestones are outcome groupings, four to seven of them, created only where issues justify them. Start from the brief's suggested themes and adapt to the findings. The repository already uses "M14 — ..." style titles for its own roadmap epics, so give these milestones plain outcome titles that do not start with a letter-number code (the keys M1, M2 are internal only). No dates. Every issue gets a milestone; an Epic takes the milestone of its theme.
6. Priority: P0 only for a confirmed critical exposure, integrity failure or blocked core workflow (then add "p0_justification"); P1 significant security, privacy, correctness, reliability or commercial risk; P2 meaningful improvement; P3 useful and non-blocking. Unknown is not low. Base it on the evidence in the records, not on the gap's first guess alone.
7. Coverage is checked by a validator: every gap, every finding and every debt item must appear in exactly one non-Epic issue, or in not_tracked with a real reason; every risk must be listed by at least one issue; every decision record by exactly one Decision issue.
8. No speculative work, no vague umbrellas, no duplicates, no dates, no people's names.`

const plan1 = `${PRE}

YOUR STEP (1 of 2): plan the milestones, the Decision issues, the Epics, and all issues that arise from the GAPS (questions), risks and decision records. Leave finding_ids and debt_ids for step 2 unless a finding is plainly the same work as a gap you are placing.
Work in this order and SAVE the plan file after each part (valid JSON every time): milestones; Decision issues from ${A}/synth/adr/index.json; reused existing issues; then category by category (1 to 12) through ${A}/gh/gap_groups.md, creating or extending issues and recording not_tracked entries; then Epics and parent links; then blocked_by links; then risk_ids on the issues that treat each risk.
Check as you go with:  python3 ${A}/tools/validate_plan.py --draft   (it lists structural errors and what is still unassigned). Finish when it reports no problems and no gap, risk or decision record is unassigned. Expect on the order of 50 to 110 new issues; let the evidence decide.
Return the structured result (summary: counts of milestones, epics, issues by type, reused issues, not-tracked gaps; complete = true only when the draft validator reports no problems and no unassigned gaps, risks or decision records).`

const plan2 = `${PRE}

YOUR STEP (2 of 2): the plan file already holds milestones and the issues that arise from the audit questions. Now place every verified CODE-REVIEW FINDING and TECHNICAL-DEBT ITEM from ${A}/synth/review_digest.md (full records: ${A}/synth/review_all.json; python3 ${A}/tools/show.py finding <id>).
For each item choose one: (a) add it to an existing planned issue whose deliverable already covers it (same root cause and fix); (b) create a new issue — type Bug for a defect, Engineering for debt or an improvement, Validation for a missing test, Documentation for a documentation defect — with an existing Epic as parent where one fits, the right milestone, and the questions it bears on in qids; (c) reuse an existing open GitHub issue under the reuse rule; (d) not_tracked with a precise reason (use sparingly: an informational note with no action, or an item its verifier marked refuted or already fixed).
Grouping: a Critical or High finding gets its own issue unless several share one root cause and one fix. Medium and lower findings may be grouped by subsystem and theme when one person would fix them together — at most about eight per issue, and the title must say what gets fixed, not "miscellaneous". Items marked as already tracked name an existing issue: check it and reuse it if the rule allows. Items whose verdict is UNVERIFIED keep that word in mind: plan an Investigation or Validation issue rather than a Bug.
Also make sure the two repository-health facts in ${A}/logs/SUMMARY.txt are planned: cargo deny fails on three yanked serde releases, and GitHub Actions is not starting any job because of the account's billing block (the second is an owner action — check issues #68 and #93 before creating anything).
Save after every few items. Check with  python3 ${A}/tools/validate_plan.py  (the final mode): finish only when it prints OK.
Return the structured result (summary: findings and debt items placed by route a/b/c/d, issues added; complete = true only when the final validator prints OK).`

const verify = `${PRE}

You are the ADVERSARIAL VERIFIER of the plan in ${A}/gh/issue_plan.json, written by other agents. Assume it has errors; find and fix them IN PLACE (keep the shape; keep keys stable — never renumber an existing key; you may add issues with new keys, change fields, or move items).
Check, issue by issue (python3 ${A}/tools/show.py issue <key> prints everything an issue carries):
1. Merges: do all gaps, findings and debt items in the issue really share one deliverable and one accountable role? Split false merges. Are two issues really the same work? Merge them (keep the lower key, delete the other, move its ids).
2. Reuse: open the existing issue's body in ${A}/existing_issues_open.md. Does scope, owner, deliverable and acceptance genuinely match? If not, convert to a new issue that names the related one. Is there an existing open issue that a NEW planned issue duplicates? Search the index by keyword for each new title.
3. Decisions and dependencies: every implementation issue whose questions have decision status UNDECIDED or CONFLICTING must be blocked_by the Decision issue that settles them (or be itself the Decision). No Decision is pre-decided by a title. No cycle. Dependencies run from foundations to dependants, not the reverse.
4. Type, priority, owner: is the type right (a missing test is Validation, not Bug)? Is each P0 and P1 justified by evidence in the records, and is anything serious rated P3? Is the owner role the role that can actually approve or deliver it (legal questions: Legal Counsel; commercial model: Commercial Owner)?
5. Milestones: outcome titles, real goals and success criteria, every issue in the right one, foundations before dependants in the sequence notes.
6. not_tracked: is each reason real? Anything actionable there must become an issue.
7. Titles and summaries: outcome-style, specific, self-contained for a maintainer who never saw the audit; no internal working labels (unit ids, chunk ids), no dates, no names, no invented numbers, no legal conclusions.
Run  python3 ${A}/tools/validate_plan.py  until it prints OK. Write ${A}/gh/plan_verification.json: { "changes": [ { "key": "I-0xx", "change": "...", "why": "..." } ], "checked": "what you examined", "remaining_concerns": ["..."] }.
Return the structured result (summary: number of issues changed, split, merged, converted from reuse, re-prioritised; complete = true only when the validator prints OK).`

const narrate = `First read ${A}/CONTEXT.md completely and obey it. Then read ${A}/DOCRULES.md completely: what you write is published in the repository and checked by its guards.

Write ${A}/synth/roadmap-narrative.md — the opening narrative of the published roadmap document. A script appends the totals, each milestone with its goal, success criteria and issue table (type, priority, owner, blocked by, parent, questions). Do not write those tables.
Read ${A}/gh/issue_plan.json (python3 ${A}/tools/show.py issue <key> for detail), ${A}/gh/plan_verification.json, ${A}/synth/target-architecture.md (transition plan), and issues #67, #68 and #93 in ${A}/existing_issues_open.md.
Second-level sections, 400-700 words in all: "How to read this roadmap" (issues and milestones live in GitHub; this file mirrors them; milestones are outcome groupings without dates; roles not people); "Sequence" (the order of the milestones and why; which decisions come first); "Decision prerequisites" (the decisions that block the most work: name the planned issue by its key written as a token like [[I-012]], the owner role and what it unblocks); "Blockers outside the backlog" (GitHub Actions is not starting any job because of the account's billing block, so no issue can be shown green by continuous integration until that is resolved; portal reachability; anything else the records evidence); "Relation to the existing roadmap" (how this backlog relates to the repository's own roadmap in [[#67]] and its epics, which existing issues were reused and why, and that the repository's milestone labels are a separate, older convention).
Reference tokens only; no hand-written links. Finish with a last line containing only: <!-- ROADMAP-COMPLETE -->
Run  grep -n ']('  on the file (must print nothing). Return the structured result.`

const out = {}
if (!skip.includes('plan1')) out.plan1 = await agent(plan1, { label: 'plan:gaps-and-decisions', phase: 'Plan', schema: DONE, ...OPT })
if (!skip.includes('plan2') && (!out.plan1 || out.plan1.complete)) out.plan2 = await agent(plan2, { label: 'plan:findings-and-debt', phase: 'Plan', schema: DONE, ...OPT })
if (!skip.includes('verify') && (!out.plan2 || out.plan2.complete)) out.verify = await agent(verify, { label: 'verify:plan', phase: 'Verify', schema: DONE, ...VOPT })
if (!skip.includes('narrate') && (!out.verify || out.verify.complete)) out.narrate = await agent(narrate, { label: 'narrate:roadmap', phase: 'Narrate', schema: DONE, ...NOPT })
return out
