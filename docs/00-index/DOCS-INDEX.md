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
- COMPATIBILITY.md — protocol version, tools-as-API versioning, breaking-change procedure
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
- 07-reference/AUDIT-2026-11-27.md — the read-only whole-repository audit of 2026-11-27, and the first CI verdict on main since August that followed it: 203 findings with evidence, each assigned to one roadmap milestone (M7–M21)
- 07-reference/portal-matrix.md — the M0 portal comparison; superseded by
  `04-ops-reference/PORTAL-MATRIX.md`, kept for its dated first-contact record
- 07-reference/endpoint-catalog.md — every endpoint probed, with verdicts
- 07-reference/data-model-catalog.md — the response shapes each portal returns
- 07-reference/limitation-log.md — dated log of limitations as they were found and resolved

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

- DEPLOYMENT.md — installing, and remote mode
- OPERATIONS.md
- OBSERVABILITY.md — logs, metrics, drift signals
- PORTAL-MATRIX.md — current per-portal comparison
- ENDPOINT-REFERENCE.md
- DATA-MODEL-REFERENCE.md
- KNOWN-LIMITATIONS.md
- RELEASE.md — cutting a release, and verifying one

## Architecture

Repo-wide technical decisions too large for `ARCHITECTURE.md`.

- 05-architecture/repo-architecture.md — crates, binaries, layout
- 05-architecture/crate-boundaries.md — what may live where
- 05-architecture/dependency-matrix.md — who may depend on whom, and the `mcp` feature
- 05-architecture/state-and-cache-policy.md — where state lives, and what callers are told about its age

## Runbooks

- 06-runbooks/startup.md
- 06-runbooks/smoke-tests.md
- 06-runbooks/troubleshooting.md
- 06-runbooks/cache-refresh.md
- 06-runbooks/incident-response.md
- 06-runbooks/after-pushing.md — reading the workflow result, and telling a failing job from
  one that never ran
