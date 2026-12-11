export const meta = {
  name: 'audit-wave1-units',
  description: 'Map, review and adversarially verify each code unit of the repository (writes files to the audit scratchpad)',
  phases: [
    { title: 'Map', detail: 'one mapper per unit writes a subsystem map' },
    { title: 'Review', detail: 'one reviewer per unit writes findings and debt items' },
    { title: 'Verify', detail: 'one adversarial verifier per unit checks every finding' },
  ],
}

const A = '/tmp/claude-0/s/915362962993/scratchpad/audit'
const units = args.units

const DONE = {
  type: 'object',
  properties: {
    summary: { type: 'string', description: 'At most 80 words: what you produced and the 2-3 most important things in it' },
    output_file: { type: 'string' },
    validator_passed: { type: 'boolean' },
  },
  required: ['summary', 'output_file', 'validator_passed'],
}

const scopeText = u => `Unit ${u.id} — ${u.name}\nIn scope (read every file in scope completely, not excerpts):\n${u.paths.map(p => '  - ' + p).join('\n')}\n${u.focus ? 'Unit-specific focus: ' + u.focus + '\n' : ''}`

const mapPrompt = u => `First read ${A}/CONTEXT.md and obey its hard rules.

You are the MAPPER for one unit of this repository. Your map will be the primary evidence base that later agents use to answer architecture-audit questions, so it must be accurate, complete and cited.

${scopeText(u)}
Read every source file in scope from top to bottom (use Read with offsets for long files; do not rely on grep excerpts). Also read the docs that describe this unit (grep docs/ and README.md for its crate/tool names) so you can record contradictions.

Write the map to ${A}/maps/${u.id}.md with exactly these sections (every factual statement carries a citation such as \`crates/tn-http/src/client.rs:446-479\`; open the lines before citing):

1. **Purpose and ownership** — what this unit owns and does not own; which crates depend on it and which it depends on (from the Cargo.toml files).
2. **Public surface** — key types, traits and functions; every MCP tool/resource/prompt registered here (name, arguments with types/defaults/limits, output shape, annotations, which binaries serve it).
3. **Execution traces** — for each important request or data path through this unit: entry point -> parameter validation -> authorization (if any) -> handler -> source/network/file access -> parsing/transformation -> result shaping -> serialization. One numbered trace per path, each hop cited.
4. **Data model and semantics** — record/dataset structs, identifiers, how dates, numbers, units, languages (Arabic/French), encodings and geography are represented or normalised; what is source-faithful vs transformed vs derived.
5. **State and resource control** — caches (keys, TTLs, invalidation, persistence), files, concurrency primitives, limits, budgets, timeouts, retries, backoff, cancellation.
6. **Failure semantics** — error types, mapping to MCP protocol/tool errors, partial results, truncation flags, warnings/caveats, fallbacks.
7. **Security-relevant behaviour** — input validation, allowlists, TLS, sanitisation of untrusted portal content, redaction, authentication, rate limiting, resource limits.
8. **Observability and performance hooks** — logging, metrics, tracing, instrumentation, benchmarks (or their absence).
9. **Configuration** — environment-variable names, feature flags, important constants with their values.
10. **Tests** — which test files and named tests cover which behaviour; what important behaviour has no test. Cross-check against ${A}/logs/test_all.log where useful.
11. **Tunisia-specific handling** — what the code AND the fixtures in scope actually contain: Arabic/French text, transliteration or spelling variants, governorate/delegation/imada handling, date and number formats, currency and units. Quote short real examples with their file path.
12. **Stubs, dead code, duplication, implicit contracts, hidden coupling, and doc-vs-code contradictions** (name the document and line).
13. **Open unknowns** — what you could not establish and exactly how someone could establish it.

Be precise rather than long-winded, but do not omit anything a security, data-quality or performance auditor would need. Typical length: 1,500-3,500 words. Do not paste large code blocks.

When the file is written, return the structured result (validator_passed = true once the file exists and has all 13 sections).`

const reviewPrompt = u => `First read ${A}/CONTEXT.md and obey its hard rules.

You are the CODE REVIEWER and TECH-DEBT ASSESSOR for one unit of this repository. This is a whole-repository review (not a diff review): review the code as it stands at the audit commit.

${scopeText(u)}
Read every file in scope from top to bottom. Follow calls into other crates when you need to confirm a defect. The workspace already passes \`cargo fmt\`, \`cargo clippy -D warnings\` (with unwrap/expect/panic/indexing denied) and all 1,289 tests, so do not report style nits or lint-level issues: hunt for things tools cannot see.

Review dimensions (cover all four, plus tests and docs):
- **Security**: injection, SSRF/allowlist bypass, redirect handling, authn/authz flaws, secret handling, unsafe deserialisation, path traversal, prompt-injection containment of untrusted portal content, resource exhaustion by hostile input.
- **Correctness**: wrong data returned as if correct (the failure this project cares most about), edge cases (empty, null, overflow, Unicode, Arabic/French text), off-by-one in paging/windows, error handling and propagation, race conditions, time/date/number parsing, truncation that is not reported.
- **Performance**: blocking work on the async runtime, unbounded memory or loops, O(n^2) on hot paths, repeated parsing/fetching, lock contention, missing cancellation, resource leaks.
- **Maintainability**: unclear responsibilities, duplication, oversized files/functions, implicit contracts, misleading names/comments, dead code.
- **Test gaps**: important behaviour with no test, tests that cannot fail, tests that assert the wrong thing.
- **Doc drift**: documentation that contradicts the code in scope.

For each finding give a concrete failure scenario (inputs/state -> wrong output or crash). If you cannot construct one, it is a debt item, not a finding. Where cheap, confirm by running a targeted existing test or a small scratch reproduction (see CONTEXT.md rule 6). Before reporting, grep \`docs/07-reference/AUDIT-2026-11-27.md\` and ${A}/existing_issues_index.md: put the prior finding ID or issue number in \`already_tracked\` when it is already known (and say in the description whether it is still present), otherwise null.

Then list tech debt for this unit, each scored: impact 1-5 (how much it slows the team), risk 1-5 (what happens if left), effort 1-5 (how hard the fix is; 1 = trivial). Types: code, architecture, test, dependency, documentation, infrastructure.

Write ${A}/review/${u.id}.json with this exact shape:
{
  "unit": "${u.id}",
  "summary": "2-4 sentences on overall quality",
  "what_looks_good": ["specific positive observations with a path"],
  "findings": [{
    "id": "${u.id}-F01", "kind": "security|correctness|performance|maintainability|test-gap|doc-drift",
    "title": "...", "file": "repo-relative path", "line_start": 1, "line_end": 2,
    "severity": "critical|high|medium|low",
    "description": "what is wrong and why", "failure_scenario": "concrete inputs/state -> wrong output/crash",
    "evidence": "quoted lines or command + output", "suggested_fix": "concrete change", "already_tracked": null
  }],
  "debt": [{
    "id": "${u.id}-D01", "type": "code|architecture|test|dependency|documentation|infrastructure",
    "title": "...", "locations": ["path:line"], "description": "...",
    "impact": 3, "risk": 3, "effort": 2,
    "business_justification": "why paying this down matters", "remediation": "what to do", "already_tracked": null
  }]
}
Severity: critical = wrong data returned as correct, a crash/abort, or an exploitable exposure reachable now; high = serious but conditional; medium = real but bounded; low = minor.
Prefer fewer, well-evidenced findings over many speculative ones, but be exhaustive about real ones: there is no cap.

Run \`python3 ${A}/tools/validate_review.py ${A}/review/${u.id}.json\` and fix the file until it prints OK. Then return the structured result.`

const verifyPrompt = u => `First read ${A}/CONTEXT.md and obey its hard rules.

You are the ADVERSARIAL VERIFIER for the review of ${u.id} (${u.name}). Another agent wrote ${A}/review/${u.id}.json. Your job is to try to REFUTE every finding and every debt item in it. You did not write them and you owe them nothing.

For each item:
- Open the cited file and lines yourself. Check the code actually says what the item claims, and read enough surrounding code (callers, guards, tests) to see whether something else already prevents the failure scenario.
- For findings: decide whether the stated failure scenario can really happen. Where it is cheap, reproduce it (a targeted existing test, or a small scratch program/test under ${A}/scratch/${u.id}-verify/ that depends on the crate by path with its own target dir — never inside the repo). State exactly how you checked.
- For debt items: check the description is factually right and the impact/risk/effort scores are defensible.
- Verdicts: CONFIRMED (you verified it is real), PLAUSIBLE (consistent with the code but you could not fully prove the scenario), REFUTED (wrong, already handled, or not substantiated). When uncertain between PLAUSIBLE and REFUTED for a claim with no concrete evidence, choose REFUTED.
- If the severity is wrong, set corrected_severity; otherwise null. If line numbers are wrong but the finding is real, give the right ones in the reasoning.

Write ${A}/review/${u.id}.verified.json:
{ "unit": "${u.id}", "verdicts": [ { "id": "<finding or debt id>", "verdict": "CONFIRMED|PLAUSIBLE|REFUTED", "reasoning": "...", "how_checked": "files/lines read, commands run and their output", "corrected_severity": null } ] }
There must be exactly one verdict per finding id and per debt id.

Run \`python3 ${A}/tools/validate_verified.py ${A}/review/${u.id}.json ${A}/review/${u.id}.verified.json\` and fix until it prints OK. Then return the structured result (summary: counts per verdict and the most important confirmed and refuted items).`

const items = units.flatMap(u => [{ u, role: 'map' }, { u, role: 'review' }])

const results = await pipeline(
  items,
  it => it.role === 'map'
    ? agent(mapPrompt(it.u), { label: `map:${it.u.id}`, phase: 'Map', schema: DONE })
    : agent(reviewPrompt(it.u), { label: `review:${it.u.id}`, phase: 'Review', schema: DONE }),
  (prev, it) => it.role === 'review'
    ? agent(verifyPrompt(it.u), { label: `verify:${it.u.id}`, phase: 'Verify', schema: DONE })
        .then(v => ({ review: prev, verify: v }))
    : prev,
)

return results.map((r, i) => ({ unit: items[i].u.id, role: items[i].role, result: r }))
