export const meta = {
  name: 'audit-w1-units',
  description: 'Per code unit: one analyst writes the subsystem map and the review findings, then one adversarial verifier checks every finding (resumable; outputs go to the audit scratchpad)',
  phases: [
    { title: 'Analyse', detail: 'map + code review + tech debt for one unit, saved incrementally' },
    { title: 'Verify', detail: 'adversarial verification of every finding and debt item' },
  ],
}

const A = '/tmp/claude-0/s/915362962993/scratchpad/audit'
const units = args.units

const DONE = {
  type: 'object',
  properties: {
    summary: { type: 'string', description: 'At most 60 words: what you produced and the two most important things in it' },
    complete: { type: 'boolean' },
  },
  required: ['summary', 'complete'],
}

const scopeText = u => `Unit ${u.id} — ${u.name}\nIn scope (read every file in scope completely, not excerpts):\n${u.paths.map(p => '  - ' + p).join('\n')}\n${u.focus ? 'Unit-specific focus: ' + u.focus + '\n' : ''}`

const analystPrompt = u => `First read ${A}/CONTEXT.md completely and obey it, including the "Interruption safety" section.

You are the ANALYST for one unit of this repository. In ONE pass over the code you produce two outputs:
  (1) a subsystem MAP  -> ${A}/maps/${u.id}.md
  (2) a CODE REVIEW and TECH-DEBT list -> ${A}/review/${u.id}.json
Both may already exist in part from an interrupted run: check first and continue.

${scopeText(u)}
How to work: go through the files in scope one at a time, reading each from top to bottom (Read with offsets for long files; never rely on grep excerpts for code you report on). After each file, immediately update BOTH outputs with what that file taught you. Follow calls into other crates only as far as needed to confirm a claim. Also grep docs/ and README.md for this unit's crate and tool names so you can record doc-vs-code contradictions. This is a review of the code as it stands at the audit commit, not of a diff.

=== OUTPUT 1: the map (${A}/maps/${u.id}.md) ===
It is the evidence base later agents use to answer 252 architecture-audit questions, so it must be accurate and cited. Use exactly these 13 numbered headings ("## 1. Purpose and ownership" ... "## 13. Open unknowns"); every factual statement carries a citation such as \`crates/tn-http/src/client.rs:446-479\` that you have opened:
1. Purpose and ownership — what this unit owns and does not own; which crates depend on it and which it depends on (from Cargo.toml).
2. Public surface — key types, traits, functions; every MCP tool/resource/prompt registered here (name, arguments with types/defaults/limits, output shape, annotations, which binaries serve it).
3. Execution traces — for each important request or data path: entry point -> parameter validation -> authorization (if any) -> handler -> source/network/file access -> parsing/transformation -> result shaping -> serialization. One numbered trace per path, each hop cited.
4. Data model and semantics — record/dataset structs, identifiers, how dates, numbers, units, languages (Arabic/French), encodings and geography are represented or normalised; what is source-faithful vs transformed vs derived.
5. State and resource control — caches (keys, TTLs, invalidation, persistence), files, concurrency primitives, limits, budgets, timeouts, retries, backoff, cancellation.
6. Failure semantics — error types, mapping to MCP protocol/tool errors, partial results, truncation flags, warnings/caveats, fallbacks.
7. Security-relevant behaviour — input validation, allowlists, TLS, sanitisation of untrusted portal content, redaction, authentication, rate limiting, resource limits.
8. Observability and performance hooks — logging, metrics, tracing, instrumentation, benchmarks (or their absence).
9. Configuration — environment-variable names, feature flags, important constants with their values.
10. Tests — which test files and named tests cover which behaviour; what important behaviour has no test.
11. Tunisia-specific handling — what the code AND the fixtures in scope actually contain: Arabic/French text, transliteration or spelling variants, governorate/delegation/imada handling, date and number formats, currency and units. Quote short real examples with their file path.
12. Stubs, dead code, duplication, implicit contracts, hidden coupling, doc-vs-code contradictions (name the document and line).
13. Open unknowns — what you could not establish and exactly how someone could establish it.
Precise, not padded: typically 1,500-3,500 words, no large code blocks. When all 13 sections are finished, end the file with the line <!-- MAP-COMPLETE -->.

=== OUTPUT 2: the review (${A}/review/${u.id}.json) ===
The workspace already passes cargo fmt, cargo clippy -D warnings (unwrap/expect/panic/indexing denied) and all 1,289 tests, so do not report style or lint-level issues: hunt for what tools cannot see.
- Security: injection, SSRF/allowlist bypass, redirect handling, authn/authz flaws, secret handling, unsafe deserialisation, path traversal, containment of untrusted portal content (prompt injection), resource exhaustion by hostile input.
- Correctness: wrong data returned as if correct (the failure this project cares about most), edge cases (empty, null, overflow, Unicode, Arabic/French text), off-by-one in paging/windows, error handling and propagation, races, date/number parsing, truncation that is not reported.
- Performance: blocking work on the async runtime, unbounded memory or loops, O(n^2) on hot paths, repeated parsing/fetching, lock contention, missing cancellation, leaks.
- Maintainability: unclear responsibilities, duplication, oversized files/functions, implicit contracts, misleading names/comments, dead code.
- Test gaps: important behaviour with no test, tests that cannot fail or assert the wrong thing.
- Doc drift: documentation that contradicts the code in scope.
Each FINDING needs a concrete failure scenario (inputs/state -> wrong output or crash); if you cannot construct one it is a DEBT item instead. Where cheap, confirm with a targeted existing test or a small scratch reproduction (CONTEXT.md rule 6). Before reporting, grep docs/07-reference/AUDIT-2026-11-27.md and ${A}/existing_issues_index.md: set already_tracked to the prior finding ID or issue number if it is already known (and say whether it is still present), else null.
Debt items are scored impact 1-5 (how much it slows the team), risk 1-5 (what happens if left), effort 1-5 (1 = trivial fix). Types: code, architecture, test, dependency, documentation, infrastructure.
Exact shape:
{
  "unit": "${u.id}", "complete": false,
  "summary": "2-4 sentences on overall quality",
  "what_looks_good": ["specific positive observations with a path"],
  "findings": [{ "id": "${u.id}-F01", "kind": "security|correctness|performance|maintainability|test-gap|doc-drift", "title": "...", "file": "repo-relative path", "line_start": 1, "line_end": 2, "severity": "critical|high|medium|low", "description": "what is wrong and why", "failure_scenario": "concrete inputs/state -> wrong output/crash", "evidence": "quoted lines or command + output", "suggested_fix": "concrete change", "already_tracked": null }],
  "debt": [{ "id": "${u.id}-D01", "type": "code|architecture|test|dependency|documentation|infrastructure", "title": "...", "locations": ["path:line"], "description": "...", "impact": 3, "risk": 3, "effort": 2, "business_justification": "why paying this down matters", "remediation": "what to do", "already_tracked": null }]
}
Severity: critical = wrong data returned as correct, a crash/abort, or an exploitable exposure reachable now; high = serious but conditional; medium = real but bounded; low = minor. No cap on real findings; no padding with speculative ones.
Keep the file valid JSON at every save. When finished, set "complete": true and run \`python3 ${A}/tools/validate_review.py ${A}/review/${u.id}.json\` until it prints OK.

Return the structured result with complete = true only if the map ends with <!-- MAP-COMPLETE --> and the review validates with "complete": true.`

const verifyPrompt = u => `First read ${A}/CONTEXT.md completely and obey it, including the "Interruption safety" section.

You are the ADVERSARIAL VERIFIER for the review of ${u.id} (${u.name}). Another agent wrote ${A}/review/${u.id}.json. Try to REFUTE every finding and every debt item in it; you owe them nothing. Your output is ${A}/review/${u.id}.verified.json — if it already exists from an interrupted run, keep its verdicts and continue with the ids that have none. Save after every few verdicts.

For each item:
- Open the cited file and lines yourself. Check the code says what the item claims, and read enough surrounding code (callers, guards, tests) to see whether something already prevents the failure scenario. The unit's map at ${A}/maps/${u.id}.md may help you navigate.
- Findings: decide whether the failure scenario can really happen. Where cheap, reproduce it (a targeted existing test, or a small scratch program/test under ${A}/scratch/${u.id}-verify/ that depends on the crate by path with its own target dir — never inside the repo). Say exactly how you checked.
- Debt items: check the description is factually right and the impact/risk/effort scores are defensible.
- Verdicts: CONFIRMED (you verified it is real), PLAUSIBLE (consistent with the code but not fully proven), REFUTED (wrong, already handled, or unsubstantiated). When torn between PLAUSIBLE and REFUTED for a claim with no concrete evidence, choose REFUTED.
- Set corrected_severity when the severity is wrong, else null. If line numbers are wrong but the item is real, give the right ones in the reasoning.

Shape: { "unit": "${u.id}", "verdicts": [ { "id": "<finding or debt id>", "verdict": "CONFIRMED|PLAUSIBLE|REFUTED", "reasoning": "...", "how_checked": "files/lines read, commands run and their output", "corrected_severity": null } ] }
Exactly one verdict per finding id and per debt id. Run \`python3 ${A}/tools/validate_verified.py ${A}/review/${u.id}.json ${A}/review/${u.id}.verified.json\` until it prints OK.

Return the structured result (summary: counts per verdict and the most important confirmed and refuted items; complete = true only when the validator prints OK).`

const results = await pipeline(
  units,
  u => u.skipAnalysis
    ? { summary: 'analysis already complete', complete: true }
    : agent(analystPrompt(u), { label: `analyse:${u.id}`, phase: 'Analyse', schema: DONE }),
  (prev, u) => (prev && prev.complete)
    ? agent(verifyPrompt(u), { label: `verify:${u.id}`, phase: 'Verify', schema: DONE }).then(v => ({ analyse: prev, verify: v }))
    : { analyse: prev, verify: null },
)

return results.map((r, i) => ({ unit: units[i].id, result: r }))
