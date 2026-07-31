# Tunisia MCP Documentation Tree Summary

## Manifest
- `TUNISIA-MCP-MANIFEST.md`

## Layer 1 — Program-level docs
- `README.md`
- `DOCS-INDEX.md`
- `ARCHITECTURE.md`
- `TRANSPORTS.md`
- `SECURITY-MODEL.md`
- `COMPATIBILITY.md`
- `TESTING-STRATEGY.md`

## Layer 2 — Server-level specs
- `MCP-01-data-gov-tn.md`
- `MCP-02-agridata-tn-2.md`
- `MCP-03-ins-dataportal-3.md`
- `MCP-04-data-transport-tn-4.md`
- `MCP-05-openculture-gov-tn-5.md`
- `MCP-06-opendata-interieur-gov-tn-6.md`
- `MCP-07-environnement-gov-tn-7.md`
- `MCP-08-data-industrie-gov-tn-8.md`
- `MCP-09-registre-data-gov-tn-9.md`

## Layer 3 — Build/playbook docs
- `CLAUDE-CODE-PLAYBOOK.md`
- `CLAUDE-CODE-SETUP.md`
- `CLAUDE-CODE-TASK-SPEC.md`
- `CLAUDE-CODE-CHECKLIST.md`
- `CLAUDE-CODE-REVIEW-RUBRIC.md`
- `IMPLEMENTATION-WALKTHROUGH.md`
- `PORTAL-BY-PORTAL-IMPLEMENTATION.md`
- `RUST-SHARED-CRATES.md`
- `RESOURCE-MAP-WORKFLOW.md`

## Layer 4 — Ops/reference docs
- `DEPLOYMENT.md`
- `OPERATIONS.md`
- `OBSERVABILITY.md`
- `PORTAL-MATRIX.md`
- `ENDPOINT-REFERENCE.md`
- `DATA-MODEL-REFERENCE.md`
- `KNOWN-LIMITATIONS.md`
- `RELEASE.md`

## How to use the tree
- Read Layer 1 before any implementation.
- Read the relevant Layer 2 spec before each MCP build.
- Use Layer 3 while coding with Claude Code.
- Use Layer 4 when deploying, monitoring, or troubleshooting.

## Git repos to create

### 1. `tn-mcp-monorepo`
Primary Rust implementation workspace. This should be the main repo Claude works in.

### 2. `tn-mcp-docs`
Documentation-only repository if you want the docs separated from code.

### 3. `tn-mcp-specs`
Canonical per-MCP specification repository if you want specs versioned independently.

### 4. `tn-mcp-shared-crates`
Shared Rust crates for CKAN, INS, file ingestion, and common protocol logic.

### 5. `tn-mcp-servers`
Portal-specific server crates and binaries.

### 6. `tn-mcp-ops`
Deployment, observability, release, and operator automation.

### 7. `tn-mcp-eval`
Testing harnesses, fixtures, conformance checks, and benchmarks.

### 8. `tn-mcp-examples`
Sample client configs, example prompts, and minimal usage demos.

## Recommendation
If you want the cleanest workflow, use **one monorepo** for code and keep the docs either inside that repo or in a sibling docs repo. Only split into multiple repos if you need distinct maintainers, release cadences, or access boundaries.
