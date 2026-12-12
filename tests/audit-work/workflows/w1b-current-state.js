export const meta = {
  name: 'audit-w1b-current-state',
  description: 'Write the current-state architecture document from the unit maps, with verified absences, then adversarially verify its citations (resumable)',
  phases: [
    { title: 'Write', detail: 'one writer synthesises the unit maps into the current-state architecture document' },
    { title: 'Verify', detail: 'one adversarial verifier re-opens every citation and re-runs every absence check' },
  ],
}

const A = '/tmp/claude-0/s/915362962993/scratchpad/audit'
const OPT = (args && args.model) ? { model: args.model } : {}
const VOPT = (args && args.verifyModel) ? { model: args.verifyModel } : {}
const SKIPWRITE = !!(args && args.skipWrite)
const NOVERIFY = !!(args && args.noVerify)
const OUT = `${A}/synth/current-state-architecture.md`

const DONE = {
  type: 'object',
  properties: { summary: { type: 'string', description: 'At most 60 words' }, complete: { type: 'boolean' } },
  required: ['summary', 'complete'],
}

const writePrompt = `First read ${A}/CONTEXT.md and ${A}/DOCRULES.md completely and obey both (including "Interruption safety" in the first).

You are writing ONE document of an architecture audit: the CURRENT-STATE ARCHITECTURE of this repository at the audit commit. It will be published in the repository, and it is also the shared factual base that other agents will use to answer 252 audit questions, so precision matters more than elegance. The governing brief is ${A}/BRIEF.md: read "Stage 6 — Synthesize the current-state and target architectures" and the paragraph headed current-state-architecture.md under Stage 10. You do not need the rest.

Your sources are the subsystem maps ${A}/maps/U01.md … U13.md (CKAN server core; CKAN data access; CKAN domain tools; CKAN client and cache; HTTP client; tabular and PDF ingestion; HTML crawl servers and administrative divisions; INS statistics client and server; MCP common layer; security primitives, observability and the remote edge; conformance suite; build, CI and release; documentation set), ${A}/research/R1-mcp-protocol.md Part A (what the repository implements of the protocol), and ${A}/logs/SUMMARY.txt (the test baseline). The maps are a guide: for every statement you publish, open the cited code and confirm it. Do not cite the maps.

Output: ${OUT} . It may exist in part from an interrupted run: keep what is sound and continue. Save after each section.

Present ONLY observed behaviour. No recommendations, no target state, no "should". Give each statement its evidence level in words: test-verified (name the test), code-verified (cite path:line), documented-only (cite the document; say the code was not found to do it), or unknown. In tables use an "Evidence" column.

Required structure (first line is the title, exactly "# Current-state architecture"):
1. "## What the system is today" — one page: what it does for a user, which programs exist, which sources they reach, how they are run. Counts only if you counted them in the tree, with the command.
2. "## Components and what each owns" — a table: component, path, responsibility, depends on, evidence.
3. "## System context and trust boundaries" — a Mermaid diagram (client or model host, the MCP server process, the remote edge when used, the government portals), then prose on each boundary and what crosses it.
4. "## Logical components and dependencies" — a Mermaid diagram of the crates and binaries and their dependency direction.
5. "## How a request is handled" — a Mermaid sequence diagram and prose: how a request enters (stdio and Streamable HTTP), where authentication and authorisation happen and where they do not, how arguments are validated, how a tool runs, how the response is built and bounded.
6. "## How sources are acquired" — per source family (CKAN portals, the INS statistics portal, the Interior ministry site, the Environment ministry workbooks, parked sources): how data is discovered, fetched, parsed, normalised, held, queried and refreshed. One Mermaid diagram of the data lifecycle. Say plainly whether anything is ingested or stored ahead of a request.
7. "## Data model and semantics" — what entities and identifiers exist, what is normalised across sources and what is not, how Arabic and French text is handled (folding, matching, transliteration), how administrative geography is modelled, how numbers, dates and units are parsed.
8. "## Results, failures, provenance and freshness" — the response envelope, paging and truncation, the error taxonomy, partial results, what provenance and freshness information a caller receives.
9. "## Identity, entitlements and usage accounting" — exactly what exists (for example a shared bearer token on the remote edge) and what does not.
10. "## Security controls in place" — each control, where it lives, what test guards it.
11. "## Performance-relevant mechanisms" — timeouts, retry and backoff, rate limiting, caches and their keys and lifetimes, response budgets, concurrency and blocking work. Mechanisms only; no numbers that were not measured.
12. "## Tests and observability" — what is tested where, what is logged and measured.
13. "## Coupling, duplication and undocumented contracts" — where logic is concentrated or repeated and where behaviour depends on an unwritten assumption.
14. "## Verified absences" — a table: capability, the exact search you ran (a grep or rg command over crates, servers and docs), its result, conclusion. Run every search yourself. Cover at least: customers or accounts; tenants or organisations as isolation units; plans, subscriptions, entitlements; quotas or per-caller rate limits; metering, usage records, billing; per-user API keys; OAuth or OIDC; roles or permissions; a canonical cross-source data model; entity resolution or record linkage; a query planner or query engine; joins or aggregation across datasets; a local database, index or materialised store; scheduled synchronisation or background ingestion; benchmarks, load tests or performance budgets; service-level objectives; classification, detection or masking of personal data; checksums or signatures on fetched data; MCP resources, prompts, sampling, elicitation, roots; an audit log of tool calls; data retention rules. Where something DOES exist, say so and cite it instead.
15. "## What could not be established" — unknowns, and what would settle each.

Link sections to the audit questions they inform with question tokens (the question list is ${A}/questions.json), for example a line "Questions: [[Q112]] to [[Q122]]" under a section. Aim for 5,000 to 8,000 words. End the file with the line <!-- CURRENT-STATE-COMPLETE --> only when every section is written. Return the structured result (complete = true only then).`

const verifyPrompt = `First read ${A}/CONTEXT.md and ${A}/DOCRULES.md completely and obey both.

You are the ADVERSARIAL VERIFIER of ${OUT}, the current-state architecture document of an audit. Another agent wrote it from second-hand notes. Other agents will treat it as fact, so an error here is copied into hundreds of answers. Assume it contains errors and find them.

Work through the document section by section:
- Open every cited path and line range. Does the code say what the sentence claims? Is the evidence level honest (a test named as proof must exist and must test that behaviour; "code-verified" must not rest on a comment or a document)?
- Re-run every search in "Verified absences", then try at least one broader search for each to find a counter-example (other spellings, other directories, feature-gated code, tests, docs).
- Hunt for target-state or evaluative language presented as fact, counts nobody counted, behaviour described for all servers that only some implement, and anything that contradicts another section.
- Check the Mermaid diagrams against the code: no component, arrow or step that the code does not have.
- Check the document obeys DOCRULES.md (no hand-written links, no forbidden phrases, quoted Mermaid labels).
Correct the document IN PLACE as you go, saving after each section; keep its structure and the final completion line. Record what you did in ${A}/synth/current-state-architecture.verification.json:
{ "sections": [ { "section": "<heading>", "claims_checked": <number>, "corrections": ["<what was wrong and what it says now>"], "unresolved": ["<what you could not settle>"] } ], "complete": true }
(one entry per section; this file may exist in part from an interrupted run — continue with the sections it lacks). Return the structured result (summary: how many claims checked, how many corrected, the most significant corrections; complete = true only when every section has an entry).`

phase('Write')
const w = SKIPWRITE ? { summary: 'already written', complete: true } : await agent(writePrompt, { label: 'write:current-state', phase: 'Write', schema: DONE, ...OPT })
let v = null
if (w && w.complete && !NOVERIFY) {
  phase('Verify')
  v = await agent(verifyPrompt, { label: 'verify:current-state', phase: 'Verify', schema: DONE, ...VOPT })
}
return { write: w, verify: v }
