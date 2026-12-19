# Documentation Index

Every document under `docs/` appears here. That is enforced, not a convention:
`scripts/check-docs.sh` fails if a document exists on disk without an entry, and fails if
an entry names a document that does not exist. The two directions catch different
mistakes, and only having the first one is how a 530-line handbook stayed unreachable
from this file for two milestones.

No directory is exempt. A removed document stays readable in git history.

## Index files

- 00-index/DOCS-INDEX.md — this file

## Program-level docs

- README.md — orientation for the program docs
- ARCHITECTURE.md — shared architecture across the family
- TRANSPORTS.md — stdio and Streamable HTTP
- SECURITY-MODEL.md — threat model and controls
- THREAT-MODEL.md — assets, threat actors, trust boundaries and abuse cases for each published capability, with the control and the test for each; awaiting sign-off by the Security Owner
- COMPATIBILITY.md — protocol version, tools-as-API versioning, breaking-change procedure
- QUERY-CAPABILITIES.md — the filter, sort, projection, range, paging and search each tool offers, where each runs and the cap
- TESTING-STRATEGY.md — what is tested where, and what live tests are for

## Server specs

- MCP-01-data-gov-tn.md
- MCP-02-agridata-tn-2.md
- MCP-03-ins-dataportal-3.md
- MCP-04-data-transport-tn-4.md
- MCP-05-openculture-gov-tn-5.md
- MCP-06-opendata-interieur-gov-tn-6.md
- MCP-07-environnement-gov-tn-7.md
- MCP-08-data-industrie-gov-tn-8.md
- MCP-09-registre-data-gov-tn-9.md
- MCP-10-openbaladiati-10.md (parked permanently — the domain no longer publishes municipal data)

Each spec carries an **Implementation status** block naming what shipped, under what tool
names, and what did not.

## Evidence

- 07-reference/RECON-2026-08.md — measured portal ground truth (2026-08-01). **Read this
  before trusting any endpoint claim in a spec.**
- 07-reference/REVERIFY-2026-08-17.md — every "dead / unreachable / empty / no API" claim in
  the above, re-tested sixteen days later. **13 refuted, 18 partly wrong.** Read it with
  RECON, not instead of it
- 07-reference/REVERIFY-2026-12-11.md — the portal facts re-measured four months on: new
  counts, transport dark since 2026-10-12, openculture upgraded to CKAN 2.11.7, INS refusing
  every request from the development network, and the weekly drift runs tabulated
- 07-reference/CLIENT-VERIFICATION.md — dated log of which client products were run against these servers; no run is recorded yet, and the "Tested." label in COMPATIBILITY.md needs a row here
- 07-reference/SECOND-CLIENT-RUN.md — one non-rmcp client (TypeScript SDK 1.32.3) run against the stdio binary and the HTTP edge: how to re-run it, the recorded output and what it found; a pre-release step, not a CI job
- 07-reference/HOSTED-CLIENT-CREDENTIALS.md — which hosted MCP clients accept a static header credential: the question, what the server needs, and a findings table that is still entirely "Not read" because no vendor page could be read
- 07-reference/PERSONAL-DATA-REGISTER-2026-12-18.md — dated register of portal datasets and columns that may hold person-level data, from recorded fixtures: method, coverage, what was not examined; no legal conclusion
- 07-reference/reuse-conditions-register.md — what each served source and allowlisted host states about reuse of its data, where it was read, and its review status (the register itself is `crates/tn-mcp-common/data/reuse-conditions.json`)
- 07-reference/fold-rules.md — the comparison rules of `fold`: every Unicode normalisation and letter rule, each marked lossless or lossy, with the gaf policy
- 07-reference/gazetteer.md — the governorate gazetteer: the file, its columns, where the institute's and ISO codes come from, what is out of scope (delegations), which results carry the codes, and how to update it
- 07-reference/value-conventions.md — the data-semantics reference: each tool's result family; per family the type model, null and empty rules, number reading (digit grouping, ambiguous `1,234`), precision, dates (Excel serials, patterns seen), units and currency, each tied to code and a test; what is done at parse time, at call time and never; the Africa/Tunis UTC+1 assumption; no per-client quotas, tenants or billing; all values as published
- 07-reference/value-states.md — the five value states (`missing`, `empty`, `not_applicable`, `suppressed`, `unknown`), which the code emits, and for each source family the recorded fixture that shows a state or `not observed`; checked by a conformance test
- 07-reference/glossary.md — the interface's own vocabulary (every enumerated value in an output schema) with its field and defining document, plus the first source-only terms; checked by a conformance test
- 07-reference/crosswalk.md — how two institutions' words relate (`exact`, `broader`, `narrower`, `related`, `not-equivalent`), with evidence and a `reviewed` or `unresolved` status; first entries: the climate temperature vocabularies and the two Interior delegation datasets

## Ops/reference docs

- BUNDLES.md — MCP Bundles: installing a server from one file, building one, and how a bundle is checked
- DEPLOYMENT.md — installing, and remote mode
- OPERATIONS.md
- OBSERVABILITY.md — logs, metrics, drift signals
- DATA-HANDLING.md — what the servers keep, log and cache by data class, the fields logged, and the controls an operator must provide; no legal conclusion
- PORTAL-MATRIX.md — current per-portal comparison
- ENDPOINT-REFERENCE.md
- DATA-MODEL-REFERENCE.md
- KNOWN-LIMITATIONS.md
- PERFORMANCE.md — the offline performance harness: the command, what it measures, the committed baselines, the heaviest legal call per tool with its CPU and memory budgets, and what is not measured
- RESPONSE-SIZES.md — serialised response bytes per tool and envelope part on the recorded fixtures, with the command that regenerates the table
- RELEASE.md — cutting a release, and verifying one
- TABLE-PREVIEW.md — the table an assistant that supports MCP Apps shows for `read_tabular_resource`: what it shows, what it cannot do, how it was checked
- TOOL-REFERENCE.md — every tool by server: what it does, its arguments and limits, what every result carries, paging and failures
- USER-GUIDE.md — background for a first-time user: what MCP is, why these servers read files, and one question followed through a recorded session

## Architecture

Repo-wide technical decisions too large for `ARCHITECTURE.md`.

- 05-architecture/repo-architecture.md — crates, binaries, layout
- 05-architecture/crate-boundaries.md — what may live where
- 05-architecture/dependency-matrix.md — who may depend on whom, and the `mcp` feature
- 05-architecture/state-and-cache-policy.md — where state lives, and what callers are told about its age
- 05-architecture/parser-worker.md — legacy XLS and PDF parsed in a worker process: how it is killed, the measurements and the memory ceiling
- 05-architecture/ins-request-checks.md — what INS returns is checked against what was asked: dimension ids, returned coordinates and periods, empty dimension answers

## Architecture decision records

Decisions the audit proposed, all decided on 2026-12-13. Each record states its status;
"accepted in part" names the points still open and what each waits for.

- 05-architecture/decisions/README.md — how decision records work here, and the list of records with the status each was decided with
- 05-architecture/decisions/ADR-0001-product-boundary-and-operating-modes.md — Product boundary and supported operating modes
- 05-architecture/decisions/ADR-0002-canonical-data-model-and-semantic-layer.md — Canonical data model and semantic layer
- 05-architecture/decisions/ADR-0003-multilingual-text-and-tunisian-reference-data.md — Multilingual text and Tunisian reference data
- 05-architecture/decisions/ADR-0004-provenance-quality-freshness-and-usage-rights-metadata.md — Provenance, quality, freshness and usage-rights metadata in the response envelope
- 05-architecture/decisions/ADR-0005-query-and-analytical-execution-model.md — Query and analytical execution model
- 05-architecture/decisions/ADR-0006-result-paging-completeness-and-failure-semantics.md — Result paging, continuation, completeness and failure semantics
- 05-architecture/decisions/ADR-0007-remote-edge-identity-and-authorisation.md — Identity and authorisation for the remote edge
- 05-architecture/decisions/ADR-0008-tenancy-entitlements-and-metering.md — Tenancy, entitlements and metering
- 05-architecture/decisions/ADR-0009-handling-untrusted-portal-content.md — Handling of untrusted portal content
- 05-architecture/decisions/ADR-0010-caching-persistence-and-history.md — Caching, persistence and history
- 05-architecture/decisions/ADR-0011-contract-versioning-capability-surface-and-mcp-features.md — Contract versioning, capability surface and MCP feature adoption
- 05-architecture/decisions/ADR-0012-performance-objectives-and-benchmarking.md — Performance objectives and benchmarking
- 05-architecture/decisions/ADR-0013-personal-data-in-relayed-portal-rows.md — Personal data in relayed portal rows
- 05-architecture/decisions/ADR-0014-table-preview-page-for-mcp-apps.md — A table preview page for assistants that support MCP Apps

## Runbooks

- 06-runbooks/startup.md
- 06-runbooks/smoke-tests.md
- 06-runbooks/troubleshooting.md
- 06-runbooks/cache-refresh.md
- 06-runbooks/incident-response.md
- 06-runbooks/after-pushing.md — the local gate is the verdict on a commit: the check to make
  before pushing, and what a local run cannot see
- 06-runbooks/local-gate.md — the local run that decides a merge, and what replaces each workflow
- 06-runbooks/resource-map.md — pinning upstream resources, and revalidating when they drift
- 06-runbooks/release-local.md — building, checking and packaging a release without GitHub Actions
