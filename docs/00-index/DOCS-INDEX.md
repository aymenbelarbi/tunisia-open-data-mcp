# Documentation Index

Every document under `docs/` appears here. That is enforced, not a convention:
`scripts/check-docs.sh` fails if a document exists on disk without an entry, and fails if
an entry names a document that does not exist. The two directions catch different
mistakes, and only having the first one is how a 530-line handbook stayed unreachable
from this file for two milestones.

`docs/09-archive/` is exempt — it holds superseded material deliberately.

## Index files

- 00-index/DOCS-INDEX.md — this file
- 00-index/00-MCP-FAMILY-MANIFEST.md — the ten portals and their spec numbers
- 00-index/Documentation-Tree-Summary.md — what lives in each numbered directory

## Program-level docs

- README.md — orientation for the program docs
- ARCHITECTURE.md — shared architecture across the family
- TRANSPORTS.md — stdio and Streamable HTTP
- SECURITY-MODEL.md — threat model and controls
- THREAT-MODEL.md — assets, threat actors, trust boundaries and abuse cases for each published capability, with the control and the test for each; awaiting sign-off by the Security Owner
- COMPATIBILITY.md — protocol version, tools-as-API versioning, breaking-change procedure
- QUERY-CAPABILITIES.md — the filter, sort, projection, range, paging and search each tool offers, where each runs and the cap
- TESTING-STRATEGY.md — what is tested where, and what live tests are for
- ROADMAP-TO-1.0.md — the plan to version 1.0: the rules of work, the order, the checkpoints reached and what only a person can do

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
- 07-reference/AUDIT-2026-11-27.md — the read-only whole-repository audit of 2026-11-27, and the first CI verdict on main since August that followed it: 203 findings with evidence, each assigned to one roadmap milestone (M7–M21)
- 07-reference/portal-matrix.md — the M0 portal comparison; superseded by
  `04-ops-reference/PORTAL-MATRIX.md`, kept for its dated first-contact record
- 07-reference/endpoint-catalog.md — every endpoint probed, with verdicts
- 07-reference/data-model-catalog.md — the response shapes each portal returns
- 07-reference/limitation-log.md — dated log of limitations as they were found and resolved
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

## Engineering handbook

- MCP-Server-Engineering-Handbook.md — how these servers are built and why: the tool-design
  rules, the error taxonomy, the envelope, and the failure modes that produced them

## Build/playbook docs

- RUST-SHARED-CRATES.md — the eleven library crates and what each owns
- RESOURCE-MAP-WORKFLOW.md — pinning upstream resources, and revalidating when they drift

The five `CLAUDE-CODE-*` documents that used to sit here were the instructions for building
this family, and the build finished. Four are in `09-archive/`, each naming what superseded
it; the checklist became `06-runbooks/after-pushing.md`, and the one measured claim among
them moved to `CONTRIBUTING.md`.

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

## Architecture audit, December 2026

A dated record of an architecture audit of the whole repository: 252 questions answered
against one commit, with the evidence for each answer. It describes the repository as it
was on that date and is not kept current; the documents above are.

- 05-architecture/audit-2026-12/README.md — where to start: summary, document map and how to read the status fields
- 05-architecture/audit-2026-12/00-audit-method-and-scope.md — what was inspected, how answers were checked, and what was not assessed
- 05-architecture/audit-2026-12/01-product-boundary-and-value-proposition.md — category 1: product boundary and value proposition
- 05-architecture/audit-2026-12/02-capability-architecture-and-mcp-surface.md — category 2: capability architecture and MCP surface design
- 05-architecture/audit-2026-12/03-source-integration-and-data-acquisition.md — category 3: source integration and data acquisition
- 05-architecture/audit-2026-12/04-canonical-data-model-and-semantic-interoperability.md — category 4: canonical data model and semantic interoperability
- 05-architecture/audit-2026-12/05-data-quality-provenance-temporal-semantics-and-usage-rights.md — category 5: data quality, provenance, temporal meaning, and usage rights
- 05-architecture/audit-2026-12/06-data-representation-query-model-and-analytical-execution.md — category 6: data representation, query model, and analytical execution
- 05-architecture/audit-2026-12/07-workflow-orchestration-results-and-failure-semantics.md — category 7: workflow orchestration, results, and failure semantics
- 05-architecture/audit-2026-12/08-mcp-protocol-client-interoperability-and-developer-experience.md — category 8: MCP protocol, client interoperability, and developer experience
- 05-architecture/audit-2026-12/09-evolution-versioning-and-extensibility.md — category 9: evolution, versioning, and extensibility
- 05-architecture/audit-2026-12/10-commercial-access-entitlements-and-usage-accounting.md — category 10: commercial access, entitlements, and usage accounting
- 05-architecture/audit-2026-12/11-security-architecture.md — category 11: security architecture
- 05-architecture/audit-2026-12/12-performance-architecture.md — category 12: performance architecture
- 05-architecture/audit-2026-12/architecture-risk-register.md — architecture risks with likelihood, impact and the issue tracking each
- 05-architecture/audit-2026-12/code-review.md — repository-wide code review: confirmed findings by severity
- 05-architecture/audit-2026-12/coverage-traceability.md — every question mapped to its category document, issues and the earlier audit
- 05-architecture/audit-2026-12/current-state-architecture.md — the system as built at the audited commit, with diagrams
- 05-architecture/audit-2026-12/github-roadmap.md — the milestones and issues the audit opened or reused, in sequence
- 05-architecture/audit-2026-12/quality-assessment.md — thirteen quality attributes rated from the evidence
- 05-architecture/audit-2026-12/question-register.csv — one row per question, for filtering and sorting
- 05-architecture/audit-2026-12/target-architecture.md — the recommended direction, and the decisions it depends on
- 05-architecture/audit-2026-12/tech-debt-register.md — technical debt scored by impact, risk and effort, with a phased plan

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
- 06-runbooks/release-local.md — building, checking and packaging a release without GitHub Actions
