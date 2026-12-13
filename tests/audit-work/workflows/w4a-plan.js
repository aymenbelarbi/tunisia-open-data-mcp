export const meta = {
  name: 'audit-w4a-issue-plan',
  description: 'Plan the GitHub backlog in resumable steps: decisions and milestones, then gaps, then review findings and debt; adversarially verify the plan in parts; write the roadmap narrative',
  phases: [
    { title: 'Plan', detail: 'decisions and milestones, then the gaps by category, then findings and debt' },
    { title: 'Verify', detail: 'adversarial check of merges, reuse, priorities and dependencies, in parts' },
    { title: 'Narrate', detail: 'roadmap narrative from the verified plan' },
  ],
}
const A = '/tmp/claude-0/s/915362962993/scratchpad/audit'
const OPT = (args && args.model) ? { model: args.model } : {}
const POPT = (args && args.placeModel) ? { model: args.placeModel } : OPT
const VOPT = (args && args.verifyModel) ? { model: args.verifyModel } : {}
const NOPT = (args && args.narrateModel) ? { model: args.narrateModel } : {}
const only = args && args.only
const skip = (args && args.skip) || []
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

const STEPS = [
  { id: 'P1', label: 'plan:decisions-and-milestones', opt: OPT, prompt: `${PRE}

YOUR STEP (decisions, milestones and themes). If the plan does not exist run  ${T} init .
(a) Read ${A}/synth/adr/index.json, skim each decision record beside it (context, options, owner), read the transition plan in ${A}/synth/target-architecture.md, the risk titles in ${A}/synth/risks.json, and the open existing issues (#55, #57, #67, #68, #76-#83, #92, #93).
(b) Create the milestones (four to seven; rule 5), each with a goal, at least two observable success criteria and a sequence note (${T} milestone M1 --title ... --goal ... --criteria "..." "..." --sequence-note "...").
(c) For each of the 13 decision records create its primary Decision issue (rule 2) and place ALL Decision-type gaps:  ${T} unassigned gaps --type Decision --full  lists them by group; the record index says which record each belongs to. Split off supporting Decision issues for other accountable roles as rule 2 says. A Decision gap that no record covers still needs a Decision issue.
(d) Decide reuse for the decision-related existing issues: #68 collects unticked owner decisions and #57 describes OAuth; reuse one only under rule 4, otherwise name it in the new issue's summary.
(e) Create the Epics for the themes the backlog will need (rule 3) so that later steps can attach children: look at the gap groups of every category ( ${T} unassigned gaps --not-type Decision ) and the review digest headings to choose them, and give each Decision issue its Epic as parent where one fits. Do not place non-Decision gaps: later steps do that.
(f) Add blocked-by links between decisions where one needs another's answer first, and list on each Decision issue the risks its record names (--risks).
Finish when  ${T} unassigned gaps --type Decision  prints 0,  ${T} unassigned adrs  prints nothing, and  ${T} check  shows no problem lines (warnings about items not yet assigned and about Epics without children are expected at this step).
Return the structured result (summary: milestones, Decision issues (primary and supporting), Epics, reused issues; complete = true only when those three conditions hold).` },

  ...[['P2', '1 2 3 4 5 6 7', 'categories 1 to 7'], ['P3', '8 9 10 11', 'categories 8 to 11'], ['P4', '12', 'category 12 (performance)']].map(([id, cats, name]) => ({ id, label: `plan:gaps-${id}`, opt: OPT, prompt: `${PRE}

YOUR STEP (gaps of ${name}). Milestones, Decision issues and Epics already exist: run  ${T} list  and read them, and  ${T} show <key>  for the Decision issues your categories depend on.
List your work:  ${T} unassigned gaps --not-type Decision --category ${cats} --full   (Decision gaps are already placed; if that command with --type Decision still lists any for your categories, place them under rule 2).
Go group by group. For each: read the gap records (and  python3 ${A}/tools/show.py q <qid>  when you need the evidence), then either create an issue (type Engineering, Bug, Investigation, Validation or Documentation — a missing test is Validation, an unknown that must be measured or researched first is Investigation), or add the gap to an existing planned issue that already delivers it, or reuse an existing open GitHub issue under rule 4, or mark it not-tracked with a precise reason (rare). Give every new issue a milestone, an Epic parent where one fits (create a further Epic only if a theme has at least three children and none fits), the right owner role, existing labels, and blocked-by links to the Decision issues it depends on (an implementation whose question is UNDECIDED or CONFLICTING must be blocked by the Decision issue that settles it) and to engineering foundations it builds on.
Where a verified review finding or debt item is plainly the same work as a gap you are placing, add it to that issue now (--findings / --debt); the rest are placed in later steps.
Other agents are placing the gaps of other categories at the same moment, through the same tool: before creating an issue, run  ${T} list  again to see whether one that delivers the same thing has just been created, and extend that one instead.
Finish when  ${T} unassigned gaps --category ${cats}  prints 0 and  ${T} check  shows no problem lines.
Return the structured result (summary: gaps placed, issues created, gaps added to existing planned issues, reused, not tracked; complete = true only when both conditions hold).` })),

  { id: 'PX', label: 'plan:gaps-completion', opt: OPT, prompt: `${PRE}

YOUR STEP (completing the placement of gaps). Other agents have placed the gaps category by category. Finish the cross-cutting checks for the whole plan:
(a)  ${T} unassigned gaps  must print 0: place anything left over under the planning rules.
(b)  ${T} unassigned risks  must print nothing: add each remaining risk to the issue or issues that treat it (--risks), reading the risk with  python3 ${A}/tools/show.py risk R-0x .
(c)  ${T} list --orphans  shows non-Epic issues without a parent: give each an Epic where one truly fits.
(d) Read the whole list once for duplicates created by agents working at the same time: where two issues deliver the same thing for the same owner, merge them ( ${T} delete <higher key> --move-to <lower key> ) and repair the summary.
(e) Every implementation issue whose question is UNDECIDED or CONFLICTING is blocked by the Decision issue that settles it: spot-check with  ${T} show <key>  and add missing links (--add-blocked-by).
Finish when (a) and (b) hold and  ${T} check  shows no problem lines. Return the structured result (summary: what you placed, linked and merged; complete = true only when (a) and (b) hold and check shows no problems).` },

  ...[['P5', 'findings', 'U01 U02 U03 U04 U05 U06', 'F'], ['P6', 'findings', 'U07 U08 U09 U10 U11', 'F'], ['P7', 'findings', 'U12 U13 X1 X2 X3 X4 X5', 'F'], ['P8', 'debt', 'U01 U02 U03 U04 U05 U06 U07 U08', 'D'], ['P9', 'debt', 'U09 U10 U11 U12 U13 X1 X2 X3 X4 X5', 'D']].map(([id, what, units, k]) => ({ id, label: `plan:${what}-${id}`, opt: POPT, prompt: `${PRE}

YOUR STEP (placing verified ${what === 'findings' ? 'code-review findings' : 'technical-debt items'}). The plan already holds the milestones, the Decision issues, the Epics and the issues that arise from the audit questions: run  ${T} list  and read it carefully first — most items below belong in an issue that already exists.
List your work:  ${T} unassigned ${what} --unit ${units}   (add --full for descriptions;  python3 ${A}/tools/show.py finding <id>  prints the whole record, for debt items too). The "unit" names are internal groupings of the review; never write them in a title or summary.
For each item choose one: (a) add it to an existing planned issue whose deliverable already covers it — same root cause and same fix ( ${T} issue I-0xx --${what} <id> ); (b) create a new issue — type Bug for a defect, Engineering for debt or an improvement, Validation for a missing test, Documentation for a documentation defect — with an Epic parent where one fits, the right milestone, owner role and labels, the questions it bears on (--qids, from the record or the matching category), and blocked-by links where a decision must come first; (c) reuse an existing open GitHub issue under rule 4 — items marked "already tracked" name an earlier audit id or an issue number: look the issue up in ${A}/existing_issues_index.md and ${A}/existing_issues_open.md and reuse it only if it is open and genuinely the same work; (d) not-tracked with a precise reason (sparingly: an informational note with no action).
Grouping: a High finding gets its own issue unless several share one root cause and one fix. Medium and lower items may be grouped by subsystem and theme when one person would fix them together — at most about eight per issue, and the title must say what gets fixed, never "miscellaneous". An item whose verdict is PLAUSIBLE or UNVERIFIED is planned as an Investigation or Validation issue, or joined to one, not asserted as a Bug.
Other agents are placing other items at the same moment, through the same tool: before creating an issue, run  ${T} list  again to see whether one that delivers the same thing has just been created, and extend that one instead.
Finish when  ${T} unassigned ${what} --unit ${units}  prints 0 and  ${T} check  shows no problem lines.
Return the structured result (summary: items placed by route a/b/c/d and issues created; complete = true only when those conditions hold).` })),
  { id: 'PZ', label: 'plan:final-completion', opt: OPT, prompt: `${PRE}

YOUR STEP (completing the plan). Other agents have placed every gap, review finding and debt item. Finish the plan as a whole:
(a) Make sure the two repository-health facts in ${A}/logs/SUMMARY.txt are planned: the dependency licence-and-advisory check fails on three yanked serde releases, and GitHub Actions starts no job because of the account's billing block (the second is an owner action — check issues #68 and #93 in ${A}/existing_issues_open.md before creating anything).
(b)  ${T} unassigned findings  and  ${T} unassigned debt  must each print 0; place anything left over.
(c) Read the whole list once ( ${T} list ) for duplicates created by agents working at the same time, for issues that grew beyond one piece of work (more than about eight items: split by deliverable), and for Epics with fewer than three children (attach children that fit, or turn the Epic's children loose and delete it).
(c2) The plan is large. Look at the P3 issues that carry a single item (a script over ${A}/gh/issue_plan.json finds them: one id across gap_ids, finding_ids and debt_ids). Where another issue with the same parent Epic and the same component delivers closely related work that one person would do in the same change, merge the small one into it ( ${T} delete <key> --move-to <key> ) and widen that issue's title and summary to say both things. Do not merge unrelated work just to lower the count, never merge into a Decision, and keep every High finding in an issue of its own or with its true siblings.
(d) Run the FINAL check:  python3 ${A}/tools/validate_plan.py  must print OK. Fix what it reports.
Return the structured result (summary: what you added, merged and split, and the final counts; complete = true only when the final validator prints OK).` },
]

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

const VERIFY = [
  { id: 'V1', label: 'verify:decisions-epics-milestones', prompt: `${VPRE}

YOUR PART (step id V1): the milestones, every issue of type Decision, every Epic, every reused existing issue (keys starting X-), and the not-tracked list ( ${T} list --type Decision ,  ${T} list --type Epic ; the plan file's "milestones" and "not_tracked" arrays may be read, not edited by hand).
${VCHECKS}
Also: every decision record has exactly one primary Decision issue owned by the record's owner; supporting decisions for other roles exist where the record's gaps have other owners; milestone titles are outcomes without a letter-number code and without dates, with real goals, observable success criteria and sequence notes that put foundations first; each Epic has at least three children and a real outcome; each not-tracked reason is real — anything actionable there becomes an issue.
Finish with  ${T} check  showing no problem lines. Return the structured result (summary: issues changed, split, merged, converted from reuse, re-prioritised; complete = true when every item of your part was examined).` },
  ...[['V2', 'the FIRST third'], ['V3', 'the SECOND third'], ['V4', 'the LAST third']].map(([id, part]) => ({ id, label: `verify:issues-${id}`, prompt: `${VPRE}

YOUR PART (step id ${id}): run  ${T} list  and take every issue whose key starts with I- and whose type is not Epic and not Decision, in key order; you verify ${part} of that list (split it into three equal parts by count). Other verifiers take the other parts.
${VCHECKS}
${id === 'V4' ? `When your part is done, do the whole-plan checks: no dependency cycle and no dependency that runs from a foundation to its dependant the wrong way; no two issues anywhere in the plan that are the same work; every issue has a milestone; the plan as a whole has no speculative issue. Then run the FINAL validator:  python3 ${A}/tools/validate_plan.py  must print OK — fix what it reports.
` : ''}Finish with  ${T} check  showing no problem lines${id === 'V4' ? ' and the final validator printing OK' : ''}. Return the structured result (summary: issues examined, changed, split, merged, re-prioritised; complete = true when every issue of your part was examined${id === 'V4' ? ' and the final validator prints OK' : ''}).` })),
]

const narrate = `First read ${A}/CONTEXT.md completely and obey it. Then read ${A}/DOCRULES.md completely: what you write is published in the repository and checked by its guards.

Write ${A}/synth/roadmap-narrative.md — the opening narrative of the published roadmap document. A script appends the totals, each milestone with its goal, success criteria and issue table (type, priority, owner, blocked by, parent, questions). Do not write those tables.
Read the plan with  ${T} list  and  python3 ${A}/tools/show.py issue <key>  for detail (${A}/gh/issue_plan.json may be read), ${A}/gh/plan_verification.jsonl, ${A}/synth/target-architecture.md (transition plan), and issues #67, #68 and #93 in ${A}/existing_issues_open.md.
Second-level sections, 400-700 words in all: "How to read this roadmap" (issues and milestones live in GitHub; this file mirrors them; milestones are outcome groupings without dates; roles not people); "Sequence" (the order of the milestones and why; which decisions come first); "Decision prerequisites" (the decisions that block the most work: name the planned issue by its key written as a token like [[I-012]], the owner role and what it unblocks); "Blockers outside the backlog" (GitHub Actions is not starting any job because of the account's billing block, so no issue can be shown green by continuous integration until that is resolved; portal reachability; anything else the records evidence); "Relation to the existing roadmap" (how this backlog relates to the repository's own roadmap in [[#67]] and its epics, which existing issues were reused and why, and that the repository's milestone labels are a separate, older convention).
Reference tokens only; no hand-written links. Finish with a last line containing only: <!-- ROADMAP-COMPLETE -->
Run  grep -n ']('  on the file (must print nothing). Return the structured result.`

const want = id => (!only || only.includes(id)) && !skip.includes(id)
const out = []
let ok = true
for (const s of STEPS) {
  if (!want(s.id)) continue
  if (!ok) { out.push({ id: s.id, skipped: 'an earlier step did not complete' }); continue }
  const r = await agent(s.prompt, { label: s.label, phase: 'Plan', schema: DONE, ...s.opt }).then(x => x, e => ({ summary: String(e && e.message || e), complete: false }))
  out.push({ id: s.id, result: r })
  if (!r || !r.complete) ok = false
}
for (const v of VERIFY) {
  if (!want(v.id)) continue
  if (!ok) { out.push({ id: v.id, skipped: 'an earlier step did not complete' }); continue }
  const r = await agent(v.prompt, { label: v.label, phase: 'Verify', schema: DONE, ...VOPT }).then(x => x, e => ({ summary: String(e && e.message || e), complete: false }))
  out.push({ id: v.id, result: r })
  if (!r || !r.complete) ok = false
}
if (want('narrate') && ok) out.push({ id: 'narrate', result: await agent(narrate, { label: 'narrate:roadmap', phase: 'Narrate', schema: DONE, ...NOPT }).then(x => x, e => ({ summary: String(e && e.message || e), complete: false })) })
return out
