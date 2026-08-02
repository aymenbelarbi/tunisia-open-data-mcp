# Documentation Index

## Program-level docs
- README.md
- ARCHITECTURE.md
- TRANSPORTS.md
- SECURITY-MODEL.md
- COMPATIBILITY.md
- TESTING-STRATEGY.md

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
- MCP-10-openbaladiati-10.md (parked — no API; reached via MCP-01)

## Evidence
- 07-reference/RECON-2026-08.md — measured portal ground truth. **Read this before trusting
  any endpoint claim in a spec.**

## Build/playbook docs
- CLAUDE-CODE-PLAYBOOK.md
- CLAUDE-CODE-SETUP.md
- CLAUDE-CODE-TASK-SPEC.md
- CLAUDE-CODE-CHECKLIST.md
- CLAUDE-CODE-REVIEW-RUBRIC.md
- IMPLEMENTATION-WALKTHROUGH.md
- PORTAL-BY-PORTAL-IMPLEMENTATION.md
- RUST-SHARED-CRATES.md
- RESOURCE-MAP-WORKFLOW.md

## Ops/reference docs
- DEPLOYMENT.md
- OPERATIONS.md
- OBSERVABILITY.md
- PORTAL-MATRIX.md
- ENDPOINT-REFERENCE.md
- DATA-MODEL-REFERENCE.md
- KNOWN-LIMITATIONS.md
- RELEASE.md

## Architecture
Repo-wide technical decisions too large for `ARCHITECTURE.md`.
- 05-architecture/repo-architecture.md
- 05-architecture/crate-boundaries.md
- 05-architecture/dependency-matrix.md — who may depend on whom, and the `mcp` feature
- 05-architecture/state-and-cache-policy.md — where state lives, and what callers are told about its age

## Runbooks
- 06-runbooks/startup.md
- 06-runbooks/smoke-tests.md
- 06-runbooks/troubleshooting.md
- 06-runbooks/cache-refresh.md
- 06-runbooks/incident-response.md
