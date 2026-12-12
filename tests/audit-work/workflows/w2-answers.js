export const meta = {
  name: 'audit-w2-answers',
  description: 'Answer the canonical audit questions in chunks, one authoritative evidence-backed record per question, then adversarially verify and correct each chunk (resumable)',
  phases: [
    { title: 'Answer', detail: 'one agent per chunk of questions, saved after every question' },
    { title: 'Verify', detail: 'one adversarial verifier per chunk re-checks evidence and statuses and corrects the records' },
  ],
}

const A = '/tmp/claude-0/s/915362962993/scratchpad/audit'
const OPT = (args && args.model) ? { model: args.model } : {}
const VOPT = (args && args.verifyModel) ? { model: args.verifyModel } : {}
const NOVERIFY = !!(args && args.noVerify)
const q = (a, b) => { const out = []; for (let i = a; i <= b; i++) out.push('Q' + String(i).padStart(3, '0')); return out }

const CHUNKS = [
  { id: 'C01', cat: '1. Product boundary and value proposition', qids: q(1, 8), maps: 'U13, U01, U09, then skim the others', notes: 'Expect several questions about customers, value unit and segments to have no evidenced decision: say so; do not invent a customer strategy.' },
  { id: 'C02', cat: '2. Capability architecture and MCP surface design', qids: q(9, 20), maps: 'U01, U09, U03, U07, U08, U11', notes: 'The golden tool-surface files under tests/conformance/golden/ are the contract. Check tools vs resources vs prompts actually registered.' },
  { id: 'C03', cat: '3. Source integration and data acquisition', qids: q(21, 32), maps: 'U02, U04, U05, U07, U08, U06, U13', notes: 'Build the source-by-source inventory from code and the evidence docs (docs/07-reference/RECON-2026-08.md, REVERIFY-*.md, docs/04-ops-reference/PORTAL-MATRIX.md). research/R3 has licence facts.' },
  { id: 'C04a', cat: '4. Canonical data model and semantic interoperability', qids: q(33, 43), maps: 'U02, U03, U07, U08, U09', notes: 'Establish whether any canonical cross-source model or entity resolution exists at all (grep before claiming absence). research/R4 has reference-data facts.' },
  { id: 'C04b', cat: '4. Canonical data model and semantic interoperability (Tunisia-specific supplement)', qids: [...q(239, 246), 'Q251'], maps: 'U09, U07, U03, U02, U08', notes: 'Arabic/French handling, folding, transliteration, administrative geography, reference registries, locale conventions, localized fixtures. research/R4 is the main external note. Cite real fixture examples.' },
  { id: 'C05a', cat: '5. Data quality, provenance, temporal meaning, and usage rights', qids: q(44, 52), maps: 'U02, U06, U07, U08, U09', notes: 'Quality signals, validation behaviour, provenance fields in the response envelope, attribution.' },
  { id: 'C05b', cat: '5. Data quality, provenance, temporal meaning, and usage rights (temporal, licensing, Tunisia-specific legal)', qids: [...q(53, 59), 'Q247', 'Q249', 'Q250'], maps: 'U02, U08, U09, U13', notes: 'research/R2 (Tunisian law) and research/R3 (per-source licences) are the external evidence. No legal conclusions: state what sources say, flag everything interpretive for qualified legal review, owner Legal Counsel.' },
  { id: 'C06', cat: '6. Data representation, query model, and analytical execution', qids: q(60, 73), maps: 'U02, U04, U08, U06, U03', notes: 'Establish what query capability really exists (CKAN datastore_search pass-through, in-memory windows over parsed files, INS GetData) and what does not (joins, aggregation, planner, engine). The project forbids datastore_search_sql: cite the decision.' },
  { id: 'C07', cat: '7. Workflow orchestration, results, and failure semantics', qids: q(74, 86), maps: 'U09, U01, U02, U06, U08, U07', notes: 'Response envelope, paging/continuation, truncation flags, error taxonomy, partial results, retries and fallbacks.' },
  { id: 'C08', cat: '8. MCP protocol, client interoperability, and developer experience', qids: q(87, 95), maps: 'U09, U10, U11, U13, U01', notes: 'research/R1 has the specification facts. Client compatibility must be tested not assumed: check what tests and recorded evidence exist.' },
  { id: 'C09', cat: '9. Evolution, versioning, and extensibility', qids: q(96, 102), maps: 'U11, U13, U01, U12, U09', notes: 'docs/01-program/COMPATIBILITY.md tools-as-API policy, golden files, how a new portal or tool is added today.' },
  { id: 'C10', cat: '10. Commercial access, entitlements, and usage accounting', qids: q(103, 111), maps: 'U10, U13, U09', notes: 'Verify by grep whether ANY customer, tenant, plan, entitlement, quota, metering or billing concept exists in code or docs (LICENSE is Apache-2.0; issue #57 and #68 discuss hosted/public mode). Absence is the finding: record it precisely, mark decisions UNDECIDED and HUMAN_DECISION_REQUIRED with owner Commercial Owner or Product Owner, and do not design a billing system. One or two well-formed decision gaps are better than nine near-duplicates: reuse the same gap wording across related questions so they can be merged.' },
  { id: 'C11a', cat: '11. Security architecture (11.1 security model, 11.2 authentication and identity)', qids: q(112, 122), maps: 'U10, U05, U13, U09', notes: 'docs/01-program/SECURITY-MODEL.md, SECURITY.md, crates/tn-mcp-remote auth. research/R1 for the MCP authorization framework; issue #57 for OAuth.' },
  { id: 'C11b', cat: '11. Security architecture (11.3 authorization, 11.4 tenant isolation)', qids: q(123, 133), maps: 'U10, U04, U09, U13', notes: 'Expect: a single shared bearer token or stdio with no identity; no tenants. Verify, including the cache keys in crates/tn-cache (shared across callers?).' },
  { id: 'C11c', cat: '11. Security architecture (11.5 protocol and client-interaction security, 11.6 tool execution and query security)', qids: q(134, 146), maps: 'U10, U09, U05, U01, U02, U06, U11', notes: 'Input validation, schema enforcement, SSRF/allowlist, read-only guarantees (tests/conformance/tests/read_only.rs), temp files and cleanup.' },
  { id: 'C11d', cat: '11. Security architecture (11.7 data confidentiality and privacy, Tunisia-specific privacy)', qids: [...q(147, 153), 'Q248'], maps: 'U10, U07, U02, U13', notes: 'research/R2 for Tunisian data-protection instruments. Check whether any dataset classification, PII detection, masking or retention policy exists; check what is logged. Q153: application/data-layer protections only; name infrastructure and key-management dependencies as out of scope. No legal conclusions.' },
  { id: 'C11e', cat: '11. Security architecture (11.8 source integrity and supply chain, 11.9 AI-specific threats)', qids: q(154, 162), maps: 'U05, U10, U12, U06, U09, U11', notes: 'TLS pinning, allowlists, checksums or signatures on data (or none), cargo-deny/audit, sanitisation of untrusted portal content, untrusted-content markers in output, tool-poisoning defences. logs/cargo_audit.log and cargo_deny.tail.log are the scan results.' },
  { id: 'C11f', cat: '11. Security architecture (11.10 abuse prevention, 11.11 audit, monitoring, incident response)', qids: q(163, 174), maps: 'U10, U05, U12, U13', notes: 'Rate limiting (edge and upstream), budgets, logs and metrics as security audit trail, docs/06-runbooks/incident-response.md, SECURITY.md, release security review practice.' },
  { id: 'C12a', cat: '12. Performance architecture (12.1 workload and objectives, 12.2 protocol and request-processing efficiency)', qids: q(175, 186), maps: 'U09, U10, U11, U13, U01', notes: 'Many questions ask for MEASURED results. If no benchmark or measurement exists, the answer is that none exists (evidence_status INSUFFICIENT or CODE_VERIFIED absence) — never estimate numbers. review/X2 has the concurrency/performance sweep if present.' },
  { id: 'C12b', cat: '12. Performance architecture (12.3 invocation topology, 12.4 data layout and retrieval efficiency)', qids: q(187, 198), maps: 'U01, U02, U04, U06, U09', notes: 'No local store or index may exist at all: verify. Issue #93 records that each page re-reads the portal. Never estimate numbers.' },
  { id: 'C12c', cat: '12. Performance architecture (12.5 query planning and computation, 12.6 external-source latency and freshness)', qids: q(199, 211), maps: 'U02, U04, U05, U08, U06', notes: 'Retry/backoff, timeouts, connection reuse, conditional requests, pushdown to CKAN. Where a question presupposes a query engine that does not exist, say so and keep the record (it may be NOT_APPLICABLE for implementation with a clear reason, while the decision stays UNDECIDED).' },
  { id: 'C12d', cat: '12. Performance architecture (12.7 caching and reuse, 12.8 concurrency and scheduling)', qids: q(212, 224), maps: 'U04, U09, U10, U05, U06', notes: 'docs/05-architecture/state-and-cache-policy.md vs crates/tn-cache as used; single-flight or not; blocking pool and semaphores; cancellation; backpressure.' },
  { id: 'C12e', cat: '12. Performance architecture (12.9 response delivery and AI-context efficiency, 12.10 observability, benchmarking and testing, Tunisia-specific benchmark)', qids: [...q(225, 238), 'Q252'], maps: 'U09, U10, U11, U13', notes: 'Response budget, envelope size, metrics and tracing that exist, absence of benchmarks/load tests (verify by grep), issue #83 (evaluation) and #79 (test foundation).' },
]

const only = args && args.only
const chunks = only ? CHUNKS.filter(c => only.includes(c.id)) : CHUNKS
const skipAnswer = (args && args.skipAnswer) || []

const DONE = {
  type: 'object',
  properties: {
    summary: { type: 'string', description: 'At most 60 words' },
    complete: { type: 'boolean' },
  },
  required: ['summary', 'complete'],
}

const RECORD_SHAPE = `{
  "records": [
    {
      "question_id": "Q001",
      "decision_status": "DECIDED | UNDECIDED | CONFLICTING | NOT_APPLICABLE",
      "implementation_status": "IMPLEMENTED | PARTIAL | NOT_IMPLEMENTED | NOT_APPLICABLE",
      "evidence_status": "TEST_VERIFIED | CODE_VERIFIED | DOCUMENTED_ONLY | INSUFFICIENT | CONFLICTING | NOT_APPLICABLE",
      "investigation_class": "CODE_VERIFIABLE | EXTERNALLY_VERIFIABLE | HUMAN_DECISION_REQUIRED | NOT_APPLICABLE",
      "status_rationale": "one or two sentences: why each of the four statuses was chosen (mandatory explanation for any NOT_APPLICABLE)",
      "current_state": "FACT only: what exists or can be substantiated today, with inline citations; say 'Not established' where evidence is insufficient. Markdown allowed.",
      "evidence": [
        { "type": "code | test | doc | command | absence | external | issue", "ref": "see rules below", "note": "what this item shows" }
      ],
      "assessment": "adequacy, limitations, contradictions, edge cases and risk; label inference as inference",
      "target_recommendation": "PROPOSAL (not an approved decision): direction, rationale, alternatives considered, trade-offs, assumptions, dependencies. Or 'No change proposed because ...'.",
      "decision_owner": "Product Owner | Technical Lead | Data Steward | Security Owner | Commercial Owner | Legal Counsel",
      "validation": "the specific way to prove the answer, the decision or the implementation (a test, a measurement, a review, a sign-off)",
      "related_questions": ["Q0xx"],
      "external_sources": ["Title — publisher — URL — retrieved 2026-12-11"],
      "gaps": [
        { "gap_id": "G-Q001-1", "type": "Decision | Investigation | Bug | Engineering | Validation | Documentation", "priority": "P0 | P1 | P2 | P3", "owner_role": "one of the six roles", "title": "issue-style title", "summary": "what is missing or undecided and why it matters; name an existing issue (#57, #68 item 19, #81 ...) if it already tracks this", "acceptance": "observable, testable acceptance criterion" }
      ],
      "no_issue_reason": "required when gaps is empty: precisely why no GitHub work is warranted",
      "csv_summary": { "current_state_summary": "one line, 20-400 chars", "assessment": "one line, 20-400 chars", "target_recommendation": "one line, 20-400 chars" }
    }
  ]
}`

const RULES = `STATUS RULES (from the audit brief; the four statuses are independent — do not collapse them):
- decision_status: DECIDED only when an explicit authoritative decision is evidenced: a repository document that states it as a rule, policy or decision (for example Claude.md, CONTRIBUTING.md "Hard rules", docs/01-program/COMPATIBILITY.md, SECURITY-MODEL.md, a spec's status block) or a GitHub issue recording the owner's decision. Cite it as evidence type "doc" or "issue". Code that happens to behave some way is NOT a decision. Otherwise UNDECIDED; CONFLICTING when authoritative sources disagree; NOT_APPLICABLE only if the question genuinely needs no decision (explain).
- implementation_status: IMPLEMENTED (the behaviour or mechanism exists), PARTIAL (some exists, important cases missing), NOT_IMPLEMENTED (absent), NOT_APPLICABLE (explain).
- evidence_status: TEST_VERIFIED only when a named automated test that passed in ${A}/logs/test_all.log (or a command you ran yourself) demonstrates the claimed behaviour — cite it as type "test" with ref path::test_fn_name, or type "command"; it means the tested behaviour passed, not that the design is good. CODE_VERIFIED when you inspected and traced the implementation path, or verified an ABSENCE by searching the code (give the exact grep as an evidence item of type "absence"). DOCUMENTED_ONLY when only documents or configuration claim it — and then implementation_status must not be IMPLEMENTED. INSUFFICIENT when evidence cannot establish the state — never guess. CONFLICTING when code, tests and docs materially disagree.
- investigation_class: CODE_VERIFIABLE (determinable from code/tests/config), EXTERNALLY_VERIFIABLE (needs an authoritative protocol, provider, dataset, standards or regulatory source), HUMAN_DECISION_REQUIRED (needs an accountable product, technical, data, security, commercial or legal owner), NOT_APPLICABLE (explain). Classify by what it would take to RESOLVE the question, not by how you answered it.

EVIDENCE RULES:
- type code/test/doc: ref is ONE repo-relative path, optionally with a line range or a test name: "crates/tn-http/src/client.rs:446-479", "docs/01-program/COMPATIBILITY.md:45-72", "tests/conformance/tests/read_only.rs::no_code_in_this_family_can_write_to_a_portal". One location per evidence item. Open the lines before citing; the validator checks the path, the range and that the test function exists.
- type absence/command: ref is the exact command you ran (for example grep -rniE "tenant|entitlement|quota" crates servers --include=*.rs), note is its result.
- type external: ref is a URL; note says what the source explicitly states. Take these from the research notes unless you fetched the source yourself.
- type issue: ref like "#57"; note says what the issue records.
- Never cite the maps, the review files or the research notes as evidence: they are your guide to the evidence, not evidence. Re-open the underlying file and cite that.

CONTENT RULES:
- Current state is not target state. current_state holds only observed fact; recommendations go in target_recommendation and are labelled proposals. Never describe a recommendation as implemented.
- Do not make decisions reserved for people: commercial strategy, product trade-offs, legal interpretation, data stewardship, risk acceptance. Propose options, name the owner role, and raise a Decision gap.
- No legal conclusions; no invented licence permissions; no invented performance numbers or guarantees. Where the brief asks for measurements that do not exist, the fact is that they do not exist.
- Out of scope: hosting, deployment topology, network, containers/IaC, infrastructure sizing, platform operations. Where a question depends on infrastructure, state the application-level requirement and the external assumption only.
- MECE: answer only the questions assigned to you. Where a topic belongs to another category, give the neighbouring question IDs in related_questions instead of answering it here.
- Gaps become GitHub issues later, so write them as real work: one gap per independently actionable outcome, not one per question by reflex. A gap is REQUIRED when the decision is UNDECIDED/CONFLICTING and a decision is needed, when implementation is PARTIAL/NOT_IMPLEMENTED for behaviour the product needs, when an important claim is DOCUMENTED_ONLY or INSUFFICIENT, or when you found a defect or risk. If several of your questions share one underlying gap, give each question a gap with the SAME title so they can be merged. If an existing open issue already tracks it, say so in the summary. If nothing is warranted, leave gaps empty and explain in no_issue_reason.
- Priority: P0 only for a confirmed critical exposure, integrity failure or blocked core workflow; P1 significant security/privacy/correctness/reliability/commercial risk; P2 meaningful improvement; P3 useful, non-blocking.`

const answerPrompt = c => `First read ${A}/CONTEXT.md completely and obey it, including the "Interruption safety" section.

You are answering part of an architecture audit of this repository. The governing brief is ${A}/BRIEF.md (read section 3 "Non-negotiable operating principles", section 4 "MECE architecture ownership model" and "Stage 4 — Answer all canonical questions"; you do not need the rest).

Your chunk: ${c.id} — primary category "${c.cat}".
Your questions (exact wording is in ${A}/questions.json — look each one up by question_id and answer exactly what it asks): ${c.qids.join(', ')}.

Where to find the evidence (a guide — the evidence itself is the repository):
- ${A}/synth/current-state-architecture.md — the verified current-state description: components, flows and a table of verified absences. Read it first.
- Subsystem maps in ${A}/maps/ (U01 CKAN server core, U02 CKAN data access, U03 CKAN domain tools, U04 CKAN client + cache, U05 HTTP client, U06 tabular/PDF, U07 HTML crawl + administrative divisions, U08 INS, U09 MCP common layer, U10 security + observability + remote edge, U11 conformance suite, U12 CI/release, U13 documentation set and stated decisions). Most relevant for you: ${c.maps}.
- Review findings in ${A}/review/*.json with verdicts in *.verified.json (use only CONFIRMED or PLAUSIBLE items; X1 security, X2 performance, X3 data correctness, X4 architecture, X5 dependencies).
- External evidence notes in ${A}/research/ (R1 MCP protocol, R2 Tunisian law, R3 source licences, R4 Tunisian reference data).
- Existing GitHub issues: ${A}/existing_issues_index.md and ${A}/existing_issues_open.md (notably #57 OAuth, #67 roadmap, #68 owner decisions, #76-#83 open epics, #93 open items). Prior audit: docs/07-reference/AUDIT-2026-11-27.md.
- Baseline results: ${A}/logs/SUMMARY.txt and test_all.log.
Chunk-specific guidance: ${c.notes}

${RULES}

OUTPUT: ${A}/answers/${c.id}.json, exactly this shape (one record per assigned question, no others):
${RECORD_SHAPE}

Work one question at a time: gather evidence, open and check every cited location, write the record, save the file (valid JSON at every save), then move to the next. The file may already exist in part from an interrupted run: keep sound records and continue with the missing questions. Depth matters more than speed: a typical record has 3-8 evidence items and a current_state of 80-250 words.

When all records are written run:
  python3 ${A}/tools/validate_answers.py ${A}/answers/${c.id}.json ${c.qids.join(',')}
and fix the file until it prints OK. Return the structured result (complete = true only when the validator prints OK for all assigned questions).`

const verifyPrompt = c => `First read ${A}/CONTEXT.md completely and obey it, including the "Interruption safety" section.

You are the ADVERSARIAL VERIFIER for one chunk of audit answers: ${A}/answers/${c.id}.json (category "${c.cat}", questions ${c.qids.join(', ')}). Another agent wrote it. The brief is ${A}/BRIEF.md (section 3, section 4 and "Stage 4"); question wording is in ${A}/questions.json.

${RULES}

For EVERY record:
1. Re-read the question and check the record answers exactly what is asked.
2. Open each evidence location and check it says what the note claims. Check that "absence" greps are sound (try a broader search to find a counter-example). Remove or replace evidence that does not hold.
3. Challenge the four statuses against the rules above. Typical errors to hunt: DECIDED with no document that states a decision; IMPLEMENTED on the strength of a document; TEST_VERIFIED where the cited test does not demonstrate the claim or is not in ${A}/logs/test_all.log as passed; CODE_VERIFIED for something nobody traced; NOT_APPLICABLE used to avoid an uncomfortable "not implemented"; a recommendation phrased as current fact; an invented number, guarantee or legal conclusion; a gap that duplicates an existing open issue without saying so; a missing gap where the statuses demand one.
4. Correct the record IN PLACE in ${A}/answers/${c.id}.json (keep the shape). Save after each record.
5. Record what you did in ${A}/answers/${c.id}.verified.json:
   { "chunk": "${c.id}", "verdicts": [ { "question_id": "Q001", "verdict": "UPHELD | CORRECTED | NEEDS_HUMAN", "changes": "what you changed and why, or 'none'", "checked": "which evidence items you opened and what you ran" } ] }
   (one entry per question; this file may exist in part from an interrupted run — continue with the questions it lacks).
Then run: python3 ${A}/tools/validate_answers.py ${A}/answers/${c.id}.json ${c.qids.join(',')}  and fix until it prints OK.
Return the structured result (summary: counts of UPHELD/CORRECTED/NEEDS_HUMAN and the most significant corrections; complete = true only when every question has a verdict and the validator prints OK).`

const results = await pipeline(
  chunks,
  c => skipAnswer.includes(c.id)
    ? { summary: 'answers already complete', complete: true }
    : agent(answerPrompt(c), { label: `answer:${c.id}`, phase: 'Answer', schema: DONE, ...OPT }),
  (prev, c) => (prev && prev.complete && !NOVERIFY)
    ? agent(verifyPrompt(c), { label: `verify:${c.id}`, phase: 'Verify', schema: DONE, ...VOPT }).then(v => ({ answer: prev, verify: v }))
    : { answer: prev, verify: null },
)
return results.map((r, i) => ({ chunk: chunks[i].id, result: r }))
