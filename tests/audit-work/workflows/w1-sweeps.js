export const meta = {
  name: 'audit-w1-sweeps',
  description: 'Cross-cutting review sweeps (security, concurrency/performance, data correctness, architecture debt, dependency debt), each adversarially verified (resumable)',
  phases: [
    { title: 'Sweep', detail: 'one cross-cutting finder per concern, starting from the unit maps' },
    { title: 'Verify', detail: 'one adversarial verifier per sweep' },
  ],
}

const A = '/tmp/claude-0/s/915362962993/scratchpad/audit'
const OPT = (args && args.model) ? { model: args.model } : {}
const VOPT = (args && args.verifyModel) ? { model: args.verifyModel } : {}
const NOVERIFY = !!(args && args.noVerify)
const DONE = {
  type: 'object',
  properties: {
    summary: { type: 'string', description: 'At most 60 words: what you produced and the two most important things in it' },
    complete: { type: 'boolean' },
  },
  required: ['summary', 'complete'],
}

const JSON_SHAPE = id => `{
  "unit": "${id}", "complete": false,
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


const wanted = (args && args.only) ? SWEEPS.filter(s => args.only.includes(s.id)) : SWEEPS
const skip = (args && args.skipSweep) || []

const sweepPrompt = s => `First read ${A}/CONTEXT.md completely and obey it, including the "Interruption safety" section.

You are a CROSS-CUTTING REVIEWER for the whole repository: "${s.name}". Thirteen unit analysts have each read one unit of the code file by file. Their subsystem maps are in ${A}/maps/U01.md ... U13.md and their findings in ${A}/review/U01.json ... U13.json (some may be missing if their run was interrupted — use what exists). START by reading the maps: they tell you where things are, so you can spend your effort on the code paths that cross crate boundaries. Your job is the view the unit analysts could not have — defects and debt that only show up when a concern is followed across crates. Do not repeat a finding a unit analyst already recorded unless you add something material (say which one you extend).

Your output is ${A}/review/${s.id}.json. It may exist in part from an interrupted run: check first and continue.

${s.brief}

The workspace passes fmt, clippy -D warnings (unwrap/expect/panic/indexing denied) and all 1,289 tests, so skip lint-level issues. For every finding give a concrete failure scenario and evidence; if you cannot construct one it is a debt item. Before reporting, grep docs/07-reference/AUDIT-2026-11-27.md and ${A}/existing_issues_index.md and set already_tracked to the prior finding ID or issue number when it is already known (say whether it is still present), else null. Debt items are scored impact 1-5, risk 1-5, effort 1-5 (1 = trivial fix).

Exact shape:
${JSON_SHAPE(s.id)}
Severity: critical = wrong data returned as correct, a crash/abort, or an exploitable exposure reachable now; high = serious but conditional; medium = real but bounded; low = minor. No cap on real findings; no padding with speculative ones.
Keep the file valid JSON at every save. When finished set "complete": true and run \`python3 ${A}/tools/validate_review.py ${A}/review/${s.id}.json\` until it prints OK. Return the structured result (complete = true only then).`

const verifyPrompt = s => `First read ${A}/CONTEXT.md completely and obey it, including the "Interruption safety" section.

You are the ADVERSARIAL VERIFIER for the cross-cutting review ${s.id} ("${s.name}"). Another agent wrote ${A}/review/${s.id}.json. Try to REFUTE every finding and every debt item in it. Your output is ${A}/review/${s.id}.verified.json — if it exists from an interrupted run, keep its verdicts and continue with the ids that have none. Save after every few verdicts.

For each item: open the cited file and lines yourself; read enough surrounding code (callers, guards, tests) to see whether something already prevents the failure scenario; where cheap, reproduce it (a targeted existing test, a command, or a scratch program under ${A}/scratch/${s.id}-verify/ — never inside the repo). For "absence" claims (no benchmark, no tenancy, no adapter trait...), try to find a counter-example by grep before accepting. For debt items check the facts and whether the scores are defensible.
Verdicts: CONFIRMED (verified real), PLAUSIBLE (consistent with the code but not fully proven), REFUTED (wrong, already handled, or unsubstantiated). When torn between PLAUSIBLE and REFUTED for a claim with no concrete evidence, choose REFUTED. Set corrected_severity when the severity is wrong, else null.

Shape: { "unit": "${s.id}", "verdicts": [ { "id": "<finding or debt id>", "verdict": "CONFIRMED|PLAUSIBLE|REFUTED", "reasoning": "...", "how_checked": "files/lines read, commands run and their output", "corrected_severity": null } ] }
Exactly one verdict per finding id and per debt id. Run \`python3 ${A}/tools/validate_verified.py ${A}/review/${s.id}.json ${A}/review/${s.id}.verified.json\` until it prints OK. Return the structured result (complete = true only then).`

const results = await pipeline(
  wanted,
  s => skip.includes(s.id)
    ? { summary: 'sweep already complete', complete: true }
    : agent(sweepPrompt(s), { label: `sweep:${s.id}`, phase: 'Sweep', schema: DONE, ...OPT }),
  (prev, s) => (prev && prev.complete && !NOVERIFY)
    ? agent(verifyPrompt(s), { label: `verify:${s.id}`, phase: 'Verify', schema: DONE, ...VOPT }).then(v => ({ sweep: prev, verify: v }))
    : { sweep: prev, verify: null },
)
return results.map((r, i) => ({ id: wanted[i].id, result: r }))
