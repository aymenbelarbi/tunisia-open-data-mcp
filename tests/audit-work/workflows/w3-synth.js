export const meta = {
  name: 'audit-w3-synthesis',
  description: 'Synthesise the verified answer records into category narratives, a risk register, a quality assessment, decision records, the target architecture and the review narratives, then adversarially verify each (resumable)',
  phases: [
    { title: 'Write', detail: 'one writer per document, saved section by section' },
    { title: 'Verify', detail: 'adversarial verifiers re-check claims against the answer records and the code, and correct in place' },
  ],
}

const A = '/tmp/claude-0/s/915362962993/scratchpad/audit'
const OPT = (args && args.model) ? { model: args.model } : {}
const VOPT = (args && args.verifyModel) ? { model: args.verifyModel } : {}
const NOVERIFY = !!(args && args.noVerify)
const only = args && args.only
const skip = (args && args.skip) || []

const DONE = { type: 'object', properties: { summary: { type: 'string', description: 'At most 60 words' }, complete: { type: 'boolean' } }, required: ['summary', 'complete'] }

const PRE = `First read ${A}/CONTEXT.md completely and obey it, including the "Interruption safety" section. Then read ${A}/DOCRULES.md completely: what you write will be published in the repository and is checked by the repository's guards, so every rule there is binding.

You are writing one part of the published output of an architecture audit of this repository. The audit's working records already exist; your job is synthesis from them, re-checking against the code where a claim matters. Sources, in order of authority:
1. The repository itself at the audit commit (the evidence).
2. ${A}/answers/C*.json — the verified authoritative answer record for each of the 252 audit questions (statuses, current state, evidence, assessment, proposed target, owner, gaps). ${A}/synth/answers_digest.md is a one-screen-per-question digest of all of them; ${A}/synth/gaps.json lists every gap the records raise (gap_id, type, priority, owner_role, title, summary, acceptance, question_id, category).
3. ${A}/synth/current-state-architecture.md — the verified current-state description with diagrams and a table of verified absences.
4. ${A}/synth/review_digest.md — verified code-review findings (ids like U05-F02) and technical-debt items (ids like U05-D01); full records in ${A}/synth/review_all.json.
5. ${A}/research/R1..R4 — external evidence notes (MCP specification, Tunisian law, source licences, Tunisian reference data), each claim with its source URL.
6. ${A}/existing_issues_index.md and ${A}/existing_issues_open.md — GitHub issues that already exist (#57 OAuth, #67 roadmap, #68 owner decisions, #76-#83 open epics, #93 open items). The prior audit is docs/07-reference/AUDIT-2026-11-27.md.
The governing brief is ${A}/BRIEF.md; question wording is in ${A}/questions.json.

Standing rules: current state is observed fact only; every recommendation is a PROPOSAL until an accountable owner approves it and must be worded so; never invent numbers, guarantees, licence permissions or legal conclusions; do not make decisions that belong to people (commercial strategy, product trade-offs, legal interpretation, data stewardship, risk acceptance) — set out options, name the owner role, and point to the gap that asks for the decision; hosting, deployment, network and infrastructure design are out of scope. Do not contradict an answer record: if you believe a record is wrong, follow the code, and list the disagreement in your returned summary.`

const CATS = [
  { n: 1, name: 'Product boundary and value proposition', chunks: 'C01', adjacent: 'capability and tool design belongs to category 2; commercial access to category 10' },
  { n: 2, name: 'Capability architecture and MCP surface design', chunks: 'C02', adjacent: 'protocol and client behaviour belongs to category 8; result shapes and errors to category 7; versioning to category 9' },
  { n: 3, name: 'Source integration and data acquisition', chunks: 'C03', adjacent: 'the canonical model belongs to category 4; quality, provenance and licences to category 5; source latency to category 12; source integrity to category 11' },
  { n: 4, name: 'Canonical data model and semantic interoperability', chunks: 'C04a and C04b (the Tunisia-specific supplement)', adjacent: 'acquisition belongs to category 3; quality and temporal meaning to category 5; query execution to category 6' },
  { n: 5, name: 'Data quality, provenance, temporal meaning, and usage rights', chunks: 'C05a and C05b', adjacent: 'privacy belongs to category 11; canonical semantics to category 4; result envelopes to category 7' },
  { n: 6, name: 'Data representation, query model, and analytical execution', chunks: 'C06', adjacent: 'query performance belongs to category 12; query security to category 11; result paging to category 7' },
  { n: 7, name: 'Workflow orchestration, results, and failure semantics', chunks: 'C07', adjacent: 'protocol-level errors belong to category 8; capability design to category 2; response size efficiency to category 12' },
  { n: 8, name: 'MCP protocol, client interoperability, and developer experience', chunks: 'C08', adjacent: 'protocol security belongs to category 11; versioning to category 9; protocol efficiency to category 12' },
  { n: 9, name: 'Evolution, versioning, and extensibility', chunks: 'C09', adjacent: 'the tool surface itself belongs to category 2; source adapters to category 3' },
  { n: 10, name: 'Commercial access, entitlements, and usage accounting', chunks: 'C10', adjacent: 'identity and authorisation belong to category 11; product boundary to category 1' },
  { n: 11, name: 'Security architecture', chunks: 'C11a to C11f', adjacent: 'entitlements belong to category 10; usage rights and licences to category 5; resource efficiency to category 12' },
  { n: 12, name: 'Performance architecture', chunks: 'C12a to C12e', adjacent: 'abuse prevention belongs to category 11; query semantics to category 6; result shape to category 7' },
]
const pad = n => String(n).padStart(2, '0')

const catPrompt = c => `${PRE}

YOUR DOCUMENT: the narrative sections of the category document for category ${c.n}, "${c.name}". The per-question answer records are rendered into the same document by a script, directly after your text, so do NOT restate the questions one by one: synthesise across them.

Read every answer record of this category (files ${c.chunks} under ${A}/answers/), the matching parts of the current-state description, and the review digest entries that touch this subject.

Write ${A}/synth/category/${pad(c.n)}.md with exactly these second-level headings, in this order:

## Scope, ownership and boundaries
What this category owns and what it leaves to its neighbours (${c.adjacent}). Which question ranges it answers (use tokens). One short paragraph plus a short list.

## Current-state architecture
What exists today for this subject and which component is responsible for what — fact only, each claim with a backticked path and line range you opened, or a token to the question whose record carries the evidence. Say plainly what does not exist (and how that was verified). 250-500 words. A small Mermaid diagram only if it shows something the current-state document's diagrams do not.

## Assessment
Adequacy, edge cases, contradictions between code, tests and documents, and the material gaps and risks. Tie each point to question tokens, and to code-review or tech-debt tokens where a verified finding supports it. Give the status picture in words (how many of this category's questions are decided, implemented, test-verified — count them from the records). 200-400 words.

## Target direction (proposed)
The proposed direction for this category as a coherent whole: what should change, why, the alternatives considered and the trade-offs. Each proposal names the gap it addresses with a gap token (the token becomes a link to the GitHub issue). Label everything as proposed. Do not design infrastructure. 200-400 words.

## Decisions required and their owners
A table: Decision needed | Owner role | Questions | Tracked by (gap tokens). Only real open decisions taken from the records (decision status UNDECIDED or CONFLICTING).

## Validation plan
How the important claims and the proposed changes would be proved: named tests that exist today (path::test name), tests or measurements that do not exist yet (say so), reviews and sign-offs needed.

## Cross-references
Related questions in other categories (tokens) and what each neighbour owns, in one line each. Do not duplicate their answers.

Save after each section. Finish the file with a last line containing only: <!-- CATEGORY-COMPLETE -->
Before returning, check your file against ${A}/DOCRULES.md: run  grep -n ']('  on it (must print nothing) and re-open every path you cited. Return the structured result.`

const QUALITIES = [
  ['Functional correctness and data correctness', 'functional-and-data-correctness'],
  ['Source reliability and workflow resilience', 'source-reliability-and-resilience'],
  ['Data quality, provenance, lineage and temporal integrity', 'data-quality-provenance-temporal-integrity'],
  ['Privacy and security', 'privacy-and-security'],
  ['Performance and scalability at the application and query level', 'performance-and-scalability'],
  ['Maintainability, modularity and separation of concerns', 'maintainability-and-modularity'],
  ['Extensibility and evolvability', 'extensibility-and-evolvability'],
  ['Protocol interoperability and developer experience', 'protocol-interoperability-and-developer-experience'],
  ['Testability and validation quality', 'testability-and-validation'],
  ['Observability and auditability', 'observability-and-auditability'],
  ['Entitlement and usage-accounting integrity', 'entitlement-and-usage-accounting'],
  ['Cost and computational efficiency', 'cost-and-computational-efficiency'],
  ['Multilingual and Tunisia-specific data interoperability', 'multilingual-and-tunisia-specific-interoperability'],
]

const TASKS = [
  ...CATS.map(c => ({ id: `CAT${pad(c.n)}`, group: 'A', out: `synth/category/${pad(c.n)}.md`, prompt: catPrompt(c) })),

  { id: 'RISKS', group: 'A', out: 'synth/risks.json', prompt: `${PRE}

YOUR DOCUMENT: the architecture risk register, as data: ${A}/synth/risks.json. A script renders it; you write only the JSON.

Derive the MATERIAL risks from the answer records, their gaps, and the verified review findings. A risk is a condition with a cause and a consequence for the product or its users — not a restatement of a single gap. Merge related gaps into one risk; expect roughly 15 to 30 risks across: data correctness and silent wrong answers; source fragility and unverified portals; provenance, freshness and licence or usage-rights uncertainty (legal items owned by Legal Counsel, with no legal conclusion); identity, authorisation and the remote edge; absence of tenant, entitlement and metering concepts if the product is to be sold; untrusted portal content reaching a model; supply chain and CI (the yanked serde releases that make cargo deny fail, and GitHub Actions not running because of the account's billing block — see ${A}/logs/SUMMARY.txt and ${A}/gh/pr_comment_ci.md); unmeasured performance; undecided product boundary; documentation or decision drift; single-maintainer and process risks only where the repository evidences them.

Shape:
{ "introduction": "2-4 sentences: how risks were derived, the rating scale, that Unknown is not Low",
  "risks": [ { "risk_id": "R-01", "title": "...", "rating": "Critical | High | Medium | Low | Unknown",
    "likelihood": "High | Medium | Low | Unknown", "likelihood_rationale": "...",
    "impact": "Critical | High | Medium | Low | Unknown", "impact_rationale": "...",
    "confidence": "High | Medium | Low", "confidence_rationale": "what the evidence does and does not establish",
    "owner_role": "Product Owner | Technical Lead | Data Steward | Security Owner | Commercial Owner | Legal Counsel",
    "affected_qids": ["Q0xx"], "gap_ids": ["G-Q0xx-1"], "finding_ids": ["U05-F02"], "debt_ids": ["U05-D01"],
    "cause": "cause and contributing conditions", "consequence": "what could happen and to whom",
    "evidence": ["backticked path:line — what it shows", "question token and what its record established"],
    "existing_controls": "controls that exist today and the evidence for each, or that none exist",
    "treatment": "PROPOSED treatment, naming the gap tokens whose issues carry the work" } ] }
Rules: rate Critical or High only where the evidence justifies it and say why; use Unknown where likelihood or impact cannot be responsibly judged (for example where it depends on an undecided hosted offering) and say what would settle it. Every risk needs at least one gap, finding or debt id so it can be linked to GitHub work; ids must exist in ${A}/synth/gaps.json or the review digest. Order by rating, then by id; number R-01, R-02, ... in that order. Text fields may use the reference tokens from the doc rules. Save after every few risks (valid JSON each time).
When done run:  python3 ${A}/tools/validate_synth.py risks ${A}/synth/risks.json  and fix until it prints OK. Return the structured result (complete = true only when it prints OK).` },

  { id: 'REVIEW', group: 'A', out: 'synth/review_narrative.json', prompt: `${PRE}

YOUR DOCUMENTS: the narrative parts of two reports rendered from ${A}/synth/review_all.json — a whole-repository code review and a technical-debt register. Read review_all.json completely (findings and debt items already verified; each has an id such as U05-F02 or U05-D01, a verdict CONFIRMED, PLAUSIBLE or UNVERIFIED, a severity or impact/risk/effort scores, and priority_score = (impact + risk) x (6 - effort)).

1. De-duplication. Different reviewers may have reported the same defect or debt item. Write ${A}/synth/review_dedupe.json:
   { "merge": [ { "keep": "U05-F02", "drop": ["U09-F04"], "reason": "same defect: ..." } ] }
   Merge only true duplicates (same root cause AND same place or same fix). Open the cited code if unsure. An empty list is a valid result.
   Then run  python3 ${A}/tools/consolidate_review.py  to rebuild review_all.json and re-read the totals.
2. Narrative. Write ${A}/synth/review_narrative.json:
   { "code_review_summary": "markdown, 150-300 words: scope (the whole workspace at the audit commit, by subsystem), method (one analyst and one independent verifier per subsystem; what CONFIRMED, PLAUSIBLE and UNVERIFIED mean), counts by severity taken from review_all.json stats, and the overall picture across the four dimensions security, performance, correctness, maintainability",
     "what_looks_good": ["8-15 specific strengths, each with a backticked path or test that shows it"],
     "code_review_verdict": "markdown: one of 'Approve', 'Request changes' or 'Needs discussion' for the codebase as it stands, with the reasons and the findings that must be fixed first (tokens like [[CR:U05-F02]])",
     "tech_debt_summary": "markdown, 150-300 words: what the register covers (code, architecture, test, dependency, documentation, infrastructure debt), how items are scored (impact 1-5, risk 1-5, effort 1-5; priority = (impact + risk) x (6 - effort)), the headline items and the business reason each matters",
     "tech_debt_plan": "markdown: a phased remediation plan — Phase 1 quick wins that fit alongside feature work, Phase 2 structural work, Phase 3 longer investments — each phase listing items by token ([[TD:U05-D01]]) with effort and the business justification, and what each phase unblocks. No dates." }
   Use only items present in review_all.json. Do not invent findings. Mention plainly that GitHub Actions is not running any job because of an account billing block and that  cargo deny check  fails on three yanked serde releases, if the records include them (see ${A}/logs/SUMMARY.txt).
Check both files parse as JSON and contain no closing square bracket directly followed by an opening parenthesis. Return the structured result.` },

  { id: 'XWALK', group: 'A', out: 'synth/prior-audit-crosswalk.md', prompt: `${PRE}

YOUR DOCUMENT: ${A}/synth/prior-audit-crosswalk.md — a crosswalk from the repository's earlier audit to this audit's canonical questions. It is included in the coverage and traceability document.

The earlier audit is docs/07-reference/AUDIT-2026-11-27.md (and any companion files it names; check docs/07-reference/ and docs/09-archive/ for earlier question banks or audits too, and say what you found). Read it fully. Then:
- "## What the earlier audit covered": its date, scope, method and how its findings are numbered and grouped, with path citations. State that it is a findings audit, not a question bank, if that is what it is.
- "## Crosswalk": a table with one row per finding GROUP or section of the earlier audit (use its own identifiers and headings exactly; where its findings carry individual ids, give the id range per row): Earlier audit section and finding ids | Subject | Canonical questions that now own the subject (tokens) | Tracking epic or issue today (existing-issue tokens such as [[#76]]) | Note. Where a section maps to several categories, list each. Do not invent a mapping where the earlier wording is unclear: write "no exact counterpart" and explain.
- "## Subjects in the earlier audit with no counterpart here" and "## Subjects this audit adds": short lists, each with a reason (for example findings about hosting, which this audit excludes by its brief).
- "## Confirmation": one paragraph stating whether any subject area of the earlier audit has been dropped, and where each surviving subject is now owned.
Write no heading above the second level (the script places this text under its own heading). Finish with a last line containing only: <!-- CROSSWALK-COMPLETE -->
Run  grep -n ']('  on the file (must print nothing). Return the structured result.` },

  { id: 'ADR', group: 'B', out: 'synth/adr/README.md', prompt: `${PRE}

YOUR DOCUMENTS: architecture decision records under ${A}/synth/adr/ — one file per coherent, significant decision, plus an index. They will be published under docs/05-architecture/decisions/.

First check whether the repository already records decisions anywhere (search docs/ for decision logs, "Decision" sections, spec status blocks, Claude.md rules, issue #68 "owner decisions") and describe that convention honestly in the index: these records do not replace it.

Then choose the decisions. A record is warranted for a choice that shapes interfaces, data contracts, security boundaries, query semantics, data governance or long-term maintainability, and that the answer records show to be UNDECIDED or CONFLICTING, or decided only implicitly by code. Do not write one per question. Expect about 8 to 14, for example (only where the records support them): the product boundary and supported operating modes; the canonical data model and semantic layer; multilingual text and Tunisian reference data (administrative divisions, identifiers); provenance, quality, freshness and usage-rights metadata in the response envelope; the query and analytical execution model (pass-through versus a local engine); result paging, continuation and failure semantics; identity and authorisation for the remote edge (see issue #57 and research note R1); tenancy, entitlements and metering; handling of untrusted portal content; caching and persistence; contract versioning and deprecation; performance objectives and benchmarking. Read ${A}/synth/risks.json and the category narratives under ${A}/synth/category/ if they exist, and stay consistent with them.

File names: ADR-0001-short-title.md, ADR-0002-..., numbered in the order above. Each file:
# ADR-000N: Title
| Field | Value |
|---|---|
| Status | PROPOSED |
| Date | 2026-12-12 |
| Decision owner | one of the six roles |
| Questions | question tokens |
| Decision issue | [[ISSUES-FOR:ADR-000N]] |
then these second-level sections: Context and problem; Decision drivers; Constraints and requirements; Options considered (each with what it gains and costs, and why it is or is not proposed); Proposed decision and rationale; Consequences and trade-offs (positive and negative); Affected components, contracts, questions and data domains; Security, privacy, performance, migration, compatibility and Tunisia-specific implications (only those that apply); Validation; Review this decision when (a list of observable conditions — use exactly this wording, never the word "revisit"); Related work (gap tokens, risk tokens, existing-issue tokens).
Status is PROPOSED in every record: no owner has approved anything, and code that happens to behave one way is not an approved decision. Where the code already embodies one option, say so as fact and still leave the decision proposed. Where the choice is commercial, legal or about risk acceptance, set out the options and do NOT pick for the owner: the "Proposed decision" section then states what is recommended for the owner to decide and what information they need.

Index: ${A}/synth/adr/README.md with a first-level title "Architecture decision records", a paragraph on what these are and that all are proposed, the existing decision conventions you found, and a table: Record (token) | Title | Status | Owner | Questions | Decision issue ([[ISSUES-FOR:ADR-000N]]).
Also write ${A}/synth/adr/index.json: [ { "adr_id": "ADR-0001", "title": "...", "owner_role": "...", "qids": ["Q0xx"], "gap_ids": ["G-Q0xx-1"], "risk_ids": ["R-01"], "summary": "one sentence" } ] — the gap ids are the Decision-type gaps this record would settle (they must exist in ${A}/synth/gaps.json).
Save each file as you finish it. Run  grep -n '](' ${A}/synth/adr/*.md  (must print nothing) and  grep -il 'revisit' ${A}/synth/adr/*.md  (must print nothing). Return the structured result.` },

  { id: 'TARGET', group: 'C', out: 'synth/target-architecture.md', prompt: `${PRE}

YOUR DOCUMENT: ${A}/synth/target-architecture.md — the PROPOSED target architecture. Read first: ${A}/synth/current-state-architecture.md, every category narrative under ${A}/synth/category/, ${A}/synth/risks.json, and the decision records under ${A}/synth/adr/ (index.json lists them). The target must follow from evidenced gaps; do not introduce a component because it is fashionable, and keep what already works (say what is kept and why).

First-level title "Target architecture (proposed)". Open with a short status note: everything here is a proposal; nothing is approved; each proposal names the decision record or GitHub issue that tracks approval. Then these second-level sections:
Goals and principles; What is kept from the current architecture; Proposed logical components and responsibilities (a table: Component | Responsibility | Gap it addresses (gap tokens) | Trade-off introduced | Questions | Tracked by (decision-record or gap tokens)); Capability and MCP interface boundaries; Source adapter and acquisition model; Canonical and semantic model, multilingual approach, entity resolution and Tunisian reference data; Provenance, quality, temporal and usage-rights model; Query and analytical execution model; Orchestration, response and failure model; Identity, authorisation and tenant boundaries; Commercial entitlement and metering flow (options for the Commercial Owner — not a decision); Performance principles and workload classes (no invented numbers: objectives are to be set by measurement); Versioning, extensibility and migration; Transition plan (ordered steps, each naming the decisions it waits for and the gap tokens that carry the work; no dates); Alternatives considered; Assumptions; Unresolved decisions (table: Decision | Owner role | Decision record).
Diagrams (Mermaid, each followed by a legend line and a line of related question tokens, each titled "Proposed target"): (5) target logical component diagram; (6) target identity, authorisation and entitlement flow; (7) target acquisition, query and provenance flow. Follow the diagram rules in the doc rules exactly.
Hosting, deployment topology, networks and infrastructure are out of scope: where the target depends on them, state the application-level requirement and the assumption only.
Save after each section. Finish with a last line containing only: <!-- TARGET-COMPLETE -->
Run  grep -n ']('  on the file (must print nothing). Return the structured result.` },

  { id: 'QUALITY', group: 'C', out: 'synth/quality.json', prompt: `${PRE}

YOUR DOCUMENT: the quality assessment, as data: ${A}/synth/quality.json (a script renders it). Read ${A}/synth/risks.json and the category narratives under ${A}/synth/category/ first and stay consistent with them.

Assess exactly these 13 qualities, in this order, each with this anchor:
${QUALITIES.map(([n, a], i) => `${i + 1}. ${n} — anchor "${a}"`).join('\n')}

Scale (no numeric scores): STRONG — coherent design, important properties implemented, and relevant validation supports suitability. ADEQUATE — broadly fit for evidenced current needs, without a material known gap. NEEDS_IMPROVEMENT — material weakness, missing validation, coupling, inconsistency, or maintainability or performance concern exists. CRITICAL_GAP — evidenced condition creates unacceptable risk or blocks a core requirement. NOT_ASSESSED — evidence is insufficient for a responsible assessment (for example a quality that only matters once an undecided hosted or commercial offering exists: say what would be needed to assess it).

Shape: { "introduction": "how the assessment was made and what the scale means",
  "qualities": [ { "name": "...", "anchor": "...", "rating": "...", "summary": "two or three sentences justifying the rating",
    "criteria": "what was looked at to judge this quality", "strengths": ["each with evidence: backticked path:line, named test, or question token"],
    "weaknesses": ["each with evidence, and risk or gap tokens where they exist"], "risks": "the risk tokens that bear on it and why",
    "not_assessed": "what could not be assessed and why, or 'Nothing material.'", "qids": ["Q0xx"] } ] }
Be even-handed: the baseline run passed 1,289 tests with clean formatting and lints (${A}/logs/SUMMARY.txt), and a passing test shows the tested behaviour, not that the design is right. Save after each quality.
When done run:  python3 ${A}/tools/validate_synth.py quality ${A}/synth/quality.json  and fix until it prints OK. Return the structured result (complete = true only when it prints OK).` },

  { id: 'README', group: 'C', out: 'synth/readme-narrative.md', prompt: `${PRE}

YOUR DOCUMENT: ${A}/synth/readme-narrative.md — the narrative part of the audit's index page. A script adds, after your text, the documents table, the status counts by category, and the table of highest-priority issues: do not write those. Read first: ${A}/synth/current-state-architecture.md, ${A}/synth/target-architecture.md, ${A}/synth/risks.json, ${A}/synth/quality.json, ${A}/synth/adr/index.json, ${A}/synth/answers_digest.md and ${A}/STATUS.md (the "Baseline" and limitations parts).

Second-level sections, in this order, 600-900 words in all:
## Purpose and product boundary — what the product is today, from evidence (cite the documents and code that state it), and what it is not.
## Architecture in one page — the shape of the system in a few paragraphs, pointing to the current-state document for diagrams (write the file name in backticks: \`current-state-architecture.md\`).
## Key current-state findings — 6 to 10 bullets, each with question tokens.
## Proposed target-state themes — 5 to 8 bullets, each labelled proposed, with decision-record tokens.
## Open decisions — the decisions that block the most work, each with owner role and decision-record token.
## Major risks — the Critical and High risks by token with one line each.
## Limitations and matters needing human confirmation — what the audit could not do or verify: no live portal calls were made (the repository forbids them by default and the audit environment cannot reach the portals); GitHub Actions ran no job because of the account's billing block, so the continuous-integration results quoted are local runs; legal and licence questions are flagged for qualified legal review and no legal conclusion is drawn; performance has no measurements because no benchmark exists; hosting and infrastructure were out of scope; every decision record is a proposal awaiting its owner.
Finish with a last line containing only: <!-- README-COMPLETE -->
Run  grep -n ']('  on the file (must print nothing). Return the structured result.` },
]

const VERIFY = [
  ...[[1, 2, 3], [4, 5, 6], [7, 8, 9, 10], [11, 12]].map((ns, i) => ({ id: `VCAT${i + 1}`, needs: ns.map(n => `CAT${pad(n)}`), files: ns.map(n => `synth/category/${pad(n)}.md`), extra: 'For each category, recount the status picture from the answer records and correct any number in the text. Check each row of the decisions table against the records (decision status UNDECIDED or CONFLICTING) and each gap token against synth/gaps.json.' })),
  { id: 'VRISK', needs: ['RISKS', 'QUALITY'], files: ['synth/risks.json', 'synth/quality.json'], extra: 'Challenge every rating: is Critical or High justified by the evidence cited, is anything rated Low that is really Unknown, is any quality rated STRONG without validation evidence or NOT_ASSESSED to avoid a hard judgement. Check that every id listed exists. After corrections run python3 ' + A + '/tools/validate_synth.py risks ' + A + '/synth/risks.json and the same with quality; both must print OK.' },
  { id: 'VADR', needs: ['ADR', 'TARGET'], files: ['synth/adr/ (all files)', 'synth/target-architecture.md'], extra: 'Every decision record must have Status PROPOSED and must not pick an option on behalf of a commercial, legal or risk owner. Check that each "current code does X" statement is true in the code. Check that every proposed component in the target names an evidenced gap and a trade-off, that no diagram shows a proposal as existing fact, that Mermaid labels follow the doc rules, and that nothing designs hosting or infrastructure. No use of the word "revisit".' },
  { id: 'VMISC', needs: ['REVIEW', 'XWALK', 'README'], files: ['synth/review_narrative.json', 'synth/review_dedupe.json', 'synth/prior-audit-crosswalk.md', 'synth/readme-narrative.md'], extra: 'Check the counts in the review narrative against synth/review_all.json stats; check every merge in the dedupe file is a true duplicate by opening both items; check crosswalk rows against the earlier audit document section by section (identifiers and headings must be exact); check each README bullet against the answer records.' },
]

const verifyPrompt = v => `${PRE}

You are the ADVERSARIAL VERIFIER of these synthesis outputs, written by other agents: ${v.files.map(f => `${A}/${f}`).join(', ')}.
Assume they contain errors. For each file: (1) open every repository path and line range cited and confirm it shows what the text says; (2) compare every factual statement with the answer records it rests on and with the code — follow the code where they differ; (3) look for a recommendation worded as current fact, an invented number or guarantee, a legal conclusion, a decision made on an owner's behalf, a claim that something was approved or accepted; (4) check every reference token names something that exists (question ids in questions.json, gap ids in synth/gaps.json, finding and debt ids in synth/review_all.json, risk ids in synth/risks.json, decision records under synth/adr/); (5) check the doc rules: no hand-written links (grep -n ']('), no forbidden phrases or figures, no internal working labels (unit ids such as U05 outside reference tokens, chunk ids, "the map", "the digest"), required headings present, completion marker present.
${v.extra}
Correct the files IN PLACE (keep structure and shape). Then write ${A}/synth/verification/${v.id}.json: { "verifier": "${v.id}", "items": [ { "file": "...", "verdict": "UPHELD | CORRECTED | NEEDS_HUMAN", "changes": "what you changed and why, or 'none'", "checked": "what you opened and ran" } ] } — one entry per file. Return the structured result (summary: verdict counts and the most significant corrections; complete = true only when every file has an entry).`

const want = id => (!only || only.includes(id)) && !skip.includes(id)
const run = t => agent(t.prompt, { label: `write:${t.id}`, phase: 'Write', schema: DONE, ...OPT }).then(r => ({ id: t.id, result: r }), e => ({ id: t.id, error: String(e && e.message || e) }))

const out = []
for (const g of ['A', 'B', 'C']) {
  const ts = TASKS.filter(t => t.group === g && want(t.id))
  if (ts.length) out.push(...await parallel(ts.map(t => () => run(t))))
}
if (!NOVERIFY) {
  const ok = id => { const r = out.find(o => o.id === id); return !r || (r.result && r.result.complete) }
  const vs = VERIFY.filter(v => want(v.id) && v.needs.every(ok) && (!only || v.needs.some(n => only.includes(n)) || only.includes(v.id)))
  if (vs.length) out.push(...await parallel(vs.map(v => () => agent(verifyPrompt(v), { label: `verify:${v.id}`, phase: 'Verify', schema: DONE, ...VOPT }).then(r => ({ id: v.id, result: r }), e => ({ id: v.id, error: String(e && e.message || e) })))))
}
return out
