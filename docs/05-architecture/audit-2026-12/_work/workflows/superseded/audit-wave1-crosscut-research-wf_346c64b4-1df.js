export const meta = {
  name: 'audit-wave1-crosscut-research',
  description: 'Cross-cutting review sweeps (security, concurrency, data correctness, architecture, dependencies) with adversarial verification, plus external-evidence research',
  phases: [
    { title: 'Sweep', detail: 'five cross-cutting finders over the whole repository' },
    { title: 'Verify', detail: 'one adversarial verifier per sweep' },
    { title: 'Research', detail: 'external evidence: MCP spec, Tunisian law, licences, reference data' },
  ],
}

const A = '/tmp/claude-0/s/915362962993/scratchpad/audit'

const DONE = {
  type: 'object',
  properties: {
    summary: { type: 'string', description: 'At most 80 words: what you produced and the 2-3 most important things in it' },
    output_file: { type: 'string' },
    validator_passed: { type: 'boolean' },
  },
  required: ['summary', 'output_file', 'validator_passed'],
}

const JSON_SHAPE = id => `{
  "unit": "${id}",
  "summary": "2-4 sentences",
  "what_looks_good": ["specific positive observations with a path"],
  "findings": [{
    "id": "${id}-F01", "kind": "security|correctness|performance|maintainability|test-gap|doc-drift",
    "title": "...", "file": "repo-relative path", "line_start": 1, "line_end": 2,
    "severity": "critical|high|medium|low",
    "description": "what is wrong and why", "failure_scenario": "concrete inputs/state -> wrong output/crash",
    "evidence": "quoted lines or command + output", "suggested_fix": "concrete change", "already_tracked": null
  }],
  "debt": [{
    "id": "${id}-D01", "type": "code|architecture|test|dependency|documentation|infrastructure",
    "title": "...", "locations": ["path:line"], "description": "...",
    "impact": 3, "risk": 3, "effort": 2,
    "business_justification": "why paying this down matters", "remediation": "what to do", "already_tracked": null
  }]
}`

const SWEEPS = [
  { id: 'X1', name: 'Security across crate boundaries',
    brief: `Trace security-relevant flows END TO END across crates rather than file by file:
- every place a URL, host, resource id, file path or portal-supplied link becomes a network request (SSRF, allowlist coverage, redirect handling, scheme downgrade, DNS rebinding, IP literals) — start at the tool handlers and follow into crates/tn-http;
- the remote edge (crates/tn-mcp-remote): bearer-token handling, constant-time comparison, token file, public mode, Host/Origin checks, session handling, slow-client and flood defences, health endpoints, what an unauthenticated caller can reach;
- untrusted-content containment: is EVERY string that originates from a portal (titles, descriptions, cell values, error bodies, file names, XML/HTML text) sanitised before it reaches the model, on every tool and every error path? Find the paths that skip crates/tn-mcp-security;
- hostile files and payloads: XLSX/XLS/CSV/PDF/XML/HTML parsing limits, decompression, entity expansion, memory and time budgets, panics reachable from input;
- secrets and logs: what gets logged, redaction coverage, tokens in errors or metrics labels;
- cache poisoning or cross-caller leakage through crates/tn-cache keys;
- supply chain: deny.toml exceptions, pinned vs floating versions, build scripts.
Authorization/tenancy does not exist beyond the bearer token as far as the docs say — confirm what is actually there and report design-level absences as debt items, not findings.` },
  { id: 'X2', name: 'Async, concurrency and performance across the workspace',
    brief: `Hunt performance and concurrency defects that span crates:
- blocking or CPU-heavy work on the tokio runtime (parsing, decompression, regex, sorting, file IO) that is not wrapped by the blocking helper in crates/tn-mcp-common/src/blocking.rs — grep every parser entry point and every handler;
- locks held across .await, Mutex contention, unbounded channels/queues/collections, per-request allocations proportional to upstream payloads, clones of large structures;
- timeouts: which network and parse operations have none; cancellation: what happens to in-flight upstream work when an MCP request is cancelled or the client disconnects;
- cache behaviour: stampede on concurrent identical misses, single-flight (or its absence), eviction and size bounds, disk IO on the hot path, TTL semantics;
- repeated work: the same resource fetched/parsed more than once per request or per page, N+1 upstream calls, O(n^2) loops over rows/columns/datasets;
- rate limiting and concurrency limits: where they exist, what they are keyed by, whether one slow portal starves others;
- the absence of benchmarks, load tests or latency budgets (report as debt with evidence that they are absent: grep for benches, criterion, \`#[bench]\`).
Give measured evidence where cheap (e.g. time an existing test, count calls by reading code paths).` },
  { id: 'X3', name: 'Data correctness and semantics across all sources',
    brief: `This project's worst failure is confidently wrong data. Across CKAN, INS, the Interior crawl, Environment workbooks, tabular and PDF ingestion, hunt for it:
- number parsing: decimal comma vs point, thousands separators (space, NBSP, narrow NBSP, dot, comma), percent signs, Arabic-Indic digits, negative formats, scientific notation, cells typed as text;
- date/time parsing: DD/MM vs MM/DD, year-only and period labels, Excel serial dates, time zones, Hijri or Arabic month names, sorting dates as strings;
- text: encoding detection (UTF-8, Windows-1252, CP850 mojibake), Unicode normalisation, accent folding, Arabic letter variants/diacritics/tatweel, bidirectional marks, matching that silently equates different things or misses equal ones;
- geography: governorate/delegation/imada name matching, duplicates, renamed or split units, hardcoded lists vs sources;
- paging and windows: offsets, limits, totals, "has more" flags, truncation that is not reported, row counts that disagree with what is returned;
- header detection, merged cells, multi-sheet workbooks, empty-vs-missing-vs-zero, units and currency lost in transformation;
- provenance: is every returned record/figure attributed to its real source, URL, retrieval time and (where known) measurement date? Are cached answers labelled with their age?
- statistical semantics for INS: units, scale, period type, series identity, empty-result meaning.
For each suspected defect construct a concrete input (prefer a real value from a fixture) and, where cheap, prove it with a scratch test.` },
  { id: 'X4', name: 'Architecture and design debt',
    brief: `Assess the architecture as built against what docs/01-program/ARCHITECTURE.md, docs/05-architecture/*.md and Claude.md say it should be ("protocol adapter, tool registry, domain services, and infrastructure adapters are separate concerns"). Mostly debt items; findings only for demonstrable defects.
- layering and dependency direction: run \`cargo metadata --no-deps --format-version 1\` or read the Cargo.toml files; find violations, cycles avoided by duplication, portal quirks living in shared crates and shared logic living in portal crates;
- oversized modules (e.g. files over ~1,500 lines) and mixed responsibilities inside them (protocol + domain + IO in one file);
- duplicated logic across the four server families (CKAN, INS, Interior, Environment): search/fetch, envelope building, paging, error mapping, caching glue;
- extensibility: what it takes to add a new portal or a new tool today (count the places to touch), what is table-driven vs hand-written, the absence of a common source-adapter trait or source registry;
- the absence of architectural components the audit brief asks about (canonical cross-source data model, entity resolution, query engine, identity/tenancy, entitlements, metering): confirm absence by grep and record each as a clearly-labelled design-level observation (debt of type architecture) with evidence of absence — do not recommend building them, just establish the fact;
- versioning and compatibility mechanics: how tool contracts are frozen (golden files), what is not covered;
- configuration sprawl, feature flags, dead or parked code (industrie, registre, openbaladiati), test architecture cost (prose-policing tests).` },
  { id: 'X5', name: 'Dependency, toolchain and build debt',
    brief: `Assess dependency and build health with commands, not opinion:
- read ${A}/logs/SUMMARY.txt; if cargo_audit.log / cargo_deny.log exist there, use them (they are produced centrally and may arrive while you work — check again before finishing; if they never appear, say so and try \`cargo audit\` / \`cargo deny check\` yourself only if the binaries exist in ~/.cargo/bin);
- \`cargo tree -d --locked\` for duplicate versions; \`cargo tree --locked -e features -i <crate>\` where a duplicate matters;
- \`cargo update --dry-run\` (must not modify Cargo.lock: use --dry-run and confirm with \`git -C /home/user/tn-gov-data-mcp status --short\` afterwards) to see how far behind the lockfile is; compare with the open Dependabot PRs #84-#91 (see existing_issues files) and with deny.toml's accepted advisories and their stated revisit conditions;
- MSRV (1.89) vs build toolchain (1.94) vs CI pins; edition 2024 features; fuzz/Cargo.lock divergence from the root lockfile;
- direct dependencies that are unmaintained, pre-1.0 and security-critical (PDF, XLSX, HTML, XML parsers), or pinned for a reason that has expired (read the comments in Cargo.toml);
- default-features and feature unification surprises; build scripts; crates pulled in but unused (the suite has a guard — check what it covers);
- licence policy in deny.toml vs the licences actually in the tree.
crates.io's API is not reachable from this container (HTTP 403), but the cargo registry index used by cargo itself is. Report each item with the exact command and its relevant output.` },
]

const sweepPrompt = s => `First read ${A}/CONTEXT.md and obey its hard rules.

You are a CROSS-CUTTING REVIEWER for the whole repository: "${s.name}". Thirteen other reviewers are each reading one unit of the code file by file; your job is the view they cannot have — defects and debt that only show up when you follow a concern across crate boundaries.

${s.brief}

The workspace passes fmt, clippy -D warnings (unwrap/expect/panic/indexing denied) and all 1,289 tests, so skip lint-level issues. For every finding give a concrete failure scenario and evidence; if you cannot construct one it is a debt item. Before reporting, grep docs/07-reference/AUDIT-2026-11-27.md and ${A}/existing_issues_index.md and set already_tracked to the prior finding ID or issue number when it is already known (say whether it is still present), else null. Debt items are scored impact 1-5, risk 1-5, effort 1-5 (1 = trivial fix).

Write ${A}/review/${s.id}.json with this exact shape:
${JSON_SHAPE(s.id)}
Severity: critical = wrong data returned as correct, a crash/abort, or an exploitable exposure reachable now; high = serious but conditional; medium = real but bounded; low = minor. No cap on the number of real findings; no padding with speculative ones.

Run \`python3 ${A}/tools/validate_review.py ${A}/review/${s.id}.json\` and fix the file until it prints OK. Then return the structured result.`

const verifyPrompt = s => `First read ${A}/CONTEXT.md and obey its hard rules.

You are the ADVERSARIAL VERIFIER for the cross-cutting review ${s.id} ("${s.name}"). Another agent wrote ${A}/review/${s.id}.json. Try to REFUTE every finding and every debt item in it.

For each item: open the cited file and lines yourself; read enough surrounding code (callers, guards, tests) to see whether something already prevents the failure scenario; where cheap, reproduce it (a targeted existing test, a command, or a scratch program under ${A}/scratch/${s.id}-verify/ — never inside the repo). For "absence" claims (no benchmark, no tenancy, no adapter trait...), try to find a counter-example by grep before accepting. For debt items check the facts and whether the scores are defensible.
Verdicts: CONFIRMED (verified real), PLAUSIBLE (consistent with the code but not fully proven), REFUTED (wrong, already handled, or unsubstantiated). When torn between PLAUSIBLE and REFUTED for a claim with no concrete evidence, choose REFUTED. Set corrected_severity when the severity is wrong, else null.

Write ${A}/review/${s.id}.verified.json:
{ "unit": "${s.id}", "verdicts": [ { "id": "<finding or debt id>", "verdict": "CONFIRMED|PLAUSIBLE|REFUTED", "reasoning": "...", "how_checked": "files/lines read, commands run and their output", "corrected_severity": null } ] }
Exactly one verdict per finding id and per debt id.

Run \`python3 ${A}/tools/validate_verified.py ${A}/review/${s.id}.json ${A}/review/${s.id}.verified.json\` and fix until it prints OK. Then return the structured result (summary: counts per verdict, the most important confirmed and refuted items).`

const RESEARCH_RULES = `Rules for external evidence (they come from the audit brief, section "Stage 3"):
- Prefer primary or authoritative sources (the standards body, the government publisher, the official legal gazette/portal, the regulator). For each external claim record: title, publisher/authority, URL, retrieval date (2026-12-11), and the relevant section/article.
- Distinguish what the source explicitly states from your interpretation. Quote sparingly and exactly.
- Do not give legal advice or legal conclusions. Anything involving Tunisian law, personal data, commercial redistribution or licence compatibility must be flagged "requires qualified legal review".
- If a source cannot be reached from here, say so plainly (which URL, what happened) and mark the claim UNVERIFIED rather than filling in from memory. Knowledge from memory may be included only when clearly labelled "from model knowledge, not verified against a source on 2026-12-11".
- Tools: load WebSearch (and WebFetch if offered) with ToolSearch ("select:WebSearch"); you can also use curl from Bash. From this container, modelcontextprotocol.io and legislation-securite.tn respond; catalog.data.gov.tn, dataportal.ins.tn and www.inpdp.tn did not respond to curl (try the search/fetch tools as they may use a different route; try web.archive.org copies where a primary site is unreachable and say that you did).
- Also record what the REPOSITORY itself says or contains on the topic (with repo-relative path:line citations), clearly separated from the external evidence.`

const RESEARCH = [
  { id: 'R1', name: 'MCP protocol and ecosystem facts',
    brief: `Establish the protocol facts the audit needs (categories 8, 9, 11, 12):
1. From the repository: which MCP protocol revision(s) the servers negotiate/advertise, which rmcp version is used, which capabilities are declared (tools, resources, prompts, logging, completions, tasks, etc.), which transports exist, which authorization model is implemented. Cite code (crates/tn-mcp-common/src/identity.rs, crates/tn-mcp-remote, tests/conformance/tests/protocol.rs, remote_lifecycle.rs, handshake_examples.rs) and docs/01-program/{COMPATIBILITY,TRANSPORTS}.md, docs/07-reference/RECON-2026-08.md.
2. From the specification site (modelcontextprotocol.io/specification — find the list of revisions and the latest): the published protocol revisions and dates, what the latest revision requires for lifecycle/initialisation and version negotiation, transports (stdio, Streamable HTTP; status of HTTP+SSE), the authorization framework (OAuth 2.1 resource-server role, protected resource metadata, resource indicators/audience binding, token passthrough prohibition), tool annotations and structured output/outputSchema, resources, prompts, pagination, cancellation, progress, tasks/long-running operations if present, sampling/elicitation/roots, and the security best-practices page (confused deputy, session hijacking, SSRF, prompt injection guidance).
3. A table: protocol feature -> spec status in the latest revision -> what this repository does (cite) -> gap or note.
Write ${A}/research/R1-mcp-protocol.md.` },
  { id: 'R2', name: 'Tunisian legal and regulatory framework for open data, personal data and reuse',
    brief: `Identify the Tunisian legal and regulatory instruments that may govern collecting, processing, combining, redistributing and commercialising open government data, and personal data inside public datasets (audit questions Q057-Q059, Q147-Q153, Q247-Q250, Q248). Candidates to verify against authoritative sources (do not assume they are current or complete): the organic law on personal data protection (Loi organique n° 2004-63 du 27 juillet 2004) and its regulator (INPDP), including any reform bill and Tunisia's accession to Council of Europe Convention 108/108+; the organic law on the right of access to information (Loi organique n° 2016-22 du 24 mars 2016) and the access authority (INAI); the earlier Décret-loi n° 2011-41; the government decree on open public data (Décret gouvernemental n° 2021-3 du 6 janvier 2021 relatif aux données publiques ouvertes); statistical law governing INS data (Loi n° 99-32 du 13 avril 1999 relative au système national de la statistique) and statistical confidentiality; copyright law (Loi n° 94-36) as it bears on databases; any national open-data licence text. For each: official title, number/date, issuing authority, where the authoritative text is published, what it explicitly covers that matters to this product (purpose limitation, lawful basis, retention, data-subject rights, cross-border transfer, prior declaration/authorisation regimes, reuse conditions, commercial reuse, attribution duties), and the open questions for counsel.
Also record what the repository says about privacy, personal data and legal compliance (grep README.md, SECURITY.md, docs/ for "personal", "privacy", "INPDP", "GDPR", "licence", "license", "legal") with citations, and whether any dataset the servers expose could contain personal data according to the repo's own fixtures and docs (for example Interior ministry datasets, cooperative lists with named persons, taxi licence holders) — cite the fixture or doc.
Write ${A}/research/R2-tunisian-law.md, ending with a list "Questions requiring qualified legal review".` },
  { id: 'R3', name: 'Per-source licence, attribution and terms-of-use inventory',
    brief: `Build a source-by-source inventory of licence, attribution and reuse conditions for every data source the servers reach: catalog.data.gov.tn (national CKAN), catalog.agridata.tn, catalogue-data.transport.tn, www.openculture.gov.tn, dataportal.ins.tn (INS), opendata.interieur.gov.tn, environnement.gov.tn workbooks, and the parked ones (data.industrie.gov.tn, registre.data.gov.tn, openbaladiati.tn), plus harvested/third-party resource hosts named in the code.
For each source record separately:
(a) Repository evidence: what licence metadata the captured fixtures actually contain (grep fixtures/ and crates/*/fixtures for license_id, license_title, license_url, "licence", "Licence", "رخصة", "conditions", "CC-BY", "ODbL", "LNDPO"); count the distinct values per portal with a small script; what the code does with licence fields (grep crates/ for license/licence — are they parsed, returned to the model, surfaced in tool output, dropped?); what the docs claim (docs/02-server-specs, docs/04-ops-reference/PORTAL-MATRIX.md, docs/07-reference/RECON-2026-08.md, README.md).
(b) External evidence: the portal's published licence / terms-of-use page and the national open data licence text, if reachable (see rules), with URL and retrieval date; what it explicitly says about attribution, redistribution, commercial reuse, derivative works, and liability.
(c) Gaps: sources with no machine-readable licence, per-dataset licences that differ from the portal default, licences the code never shows the caller, and anything that needs legal review before paid/commercial redistribution.
Write ${A}/research/R3-source-licences.md with one table row per source and a section of raw evidence (commands and counts).` },
  { id: 'R4', name: 'Tunisian reference data, administrative geography and language conventions',
    brief: `Establish the Tunisia-specific reference facts the audit needs (questions Q239-Q246, Q251, Q252), separating external authority from what the repository contains:
1. Administrative geography: the levels (gouvernorat/ولاية, délégation/معتمدية, secteur or imada/عمادة, commune/municipalité/بلدية), current counts and the authority that publishes them, known boundary or count changes over time (for example the 2016-2017 generalisation of municipalities, newly created delegations), official code systems (INS geographic codes, postal codes, ISO 3166-2:TN) and where authoritative reference files are published. Mark every figure with its source and date, or UNVERIFIED.
2. What the repository hardcodes or derives: read crates/tn-mcp-common/src/governorates.rs, crates/tn-html-crawl/src/divisions.rs, crates/tn-ckan-server/src/places.rs, crates/tn-mcp-common/src/text.rs and their tests; list every hardcoded place list, spelling/alias table, Arabic-French mapping, and the stated source and date of each; say what is date-valid/versioned and what is a fixed assumption.
3. Authoritative registries and identifiers relevant to public-sector data: the national business register (RNE) and its identifier, the tax identifier (matricule fiscal), public procurement (TUNEPS/ONMP), budget nomenclature, the list of ministries/public institutions, the official gazette (JORT). For each: authority, what it identifies, whether an open reference dataset exists. Note which of these appear anywhere in the repository (grep) and which do not.
4. Language and locale conventions in the actual captured data: scan fixtures/ and crates/*/fixtures for Arabic-script vs Latin-script content, French accents, mixed-script fields, transliteration variants of the same place (e.g. Sfax/Safaqis/صفاقس, Kef/Le Kef/الكاف, Manouba/Mannouba), date formats (DD/MM/YYYY, YYYY, Arabic month names), decimal and thousands separators, currency mentions (TND, DT, د.ت, millimes), units. Give counts and concrete examples with file paths (write small scripts under ${A}/scratch/R4/).
5. Standards relevant to normalisation: Unicode NFC/NFKC, Arabic letter variants (alef forms, ya/alef maqsura, ta marbuta, hamza), tatweel, diacritics; common romanisation practices for Tunisian place names. State what the repository implements (cite) and what it does not.
Write ${A}/research/R4-tunisia-reference-data.md.` },
]

const researchPrompt = r => `First read ${A}/CONTEXT.md and obey its hard rules.

You are a RESEARCHER gathering external evidence for the architecture audit: "${r.name}".

${RESEARCH_RULES}

Task:
${r.brief}

The note must be self-contained, structured with headings and tables, and every claim must be labelled as one of: REPO-VERIFIED (with path:line), SOURCE-VERIFIED (with URL + retrieval date + section), UNVERIFIED (say why), or INTERPRETATION. Finish with "Limitations of this research" (what could not be reached or established). Return the structured result (validator_passed = true once the file exists).`

const sweepResults = pipeline(
  SWEEPS,
  s => agent(sweepPrompt(s), { label: `sweep:${s.id}`, phase: 'Sweep', schema: DONE }),
  (prev, s) => agent(verifyPrompt(s), { label: `verify:${s.id}`, phase: 'Verify', schema: DONE }).then(v => ({ sweep: prev, verify: v })),
)
const researchResults = parallel(RESEARCH.map(r => () => agent(researchPrompt(r), { label: `research:${r.id}`, phase: 'Research', schema: DONE })))

const [sw, rs] = [await sweepResults, await researchResults]
return { sweeps: sw.map((r, i) => ({ id: SWEEPS[i].id, result: r })), research: rs.map((r, i) => ({ id: RESEARCH[i].id, result: r })) }
