# Tunisia MCP Family Manifest

This manifest is the index for the Tunisia MCP documentation suite. It groups the docs into four layers: program-level, server-level, build/playbook, and ops/reference.

## Layer 1 — Program-level docs
- ARCHITECTURE.md
- TRANSPORTS.md
- SECURITY-MODEL.md
- COMPATIBILITY.md
- TESTING-STRATEGY.md
- README.md
- DOCS-INDEX.md

## Layer 2 — Server-level specs
- MCP-01-data-gov-tn.md
- MCP-02-agridata-tn-2.md
- MCP-03-ins-dataportal-3.md
- MCP-04-data-transport-tn-4.md
- MCP-05-openculture-gov-tn-5.md
- MCP-06-opendata-interieur-gov-tn-6.md
- MCP-07-environnement-gov-tn-7.md
- MCP-08-data-industrie-gov-tn-8.md
- MCP-09-registre-data-gov-tn-9.md
- MCP-10-openbaladiati-10.md

## Layer 2b — Evidence
- 07-reference/RECON-2026-08.md — measured portal ground truth (2026-08-01)

## Layer 3 — Build/playbook docs
- CLAUDE-CODE-PLAYBOOK.md
- CLAUDE-CODE-SETUP.md
- CLAUDE-CODE-TASK-SPEC.md
- CLAUDE-CODE-CHECKLIST.md
- CLAUDE-CODE-REVIEW-RUBRIC.md
- IMPLEMENTATION-WALKTHROUGH.md
- PORTAL-BY-PORTAL-IMPLEMENTATION.md
- RUST-SHARED-CRATES.md
- RESOURCE-MAP-WORKFLOW.md

## Layer 4 — Ops/reference docs
- DEPLOYMENT.md
- OPERATIONS.md
- OBSERVABILITY.md
- PORTAL-MATRIX.md
- ENDPOINT-REFERENCE.md
- DATA-MODEL-REFERENCE.md
- KNOWN-LIMITATIONS.md
- RELEASE.md

## Shared rules
- Read the program-level docs before any server-specific spec.
- Implement from the per-MCP spec only after checking the shared architecture and transport docs.
- **Check `07-reference/RECON-2026-08.md` before trusting any endpoint claim.** No spec may
  state a base URL that is not verified there.
- Treat all remote content and portal responses as untrusted input.
- Keep the bundled default server curated and static; do not depend on dynamic tool registration as the primary UX.

## Current family status (2026-08-01)

| Live | Live, no API | Parked |
|---|---|---|
| MCP-01, 02, 03, 04, 05, 07 | MCP-06, 09 | MCP-08 (dead portal), MCP-10 (**domain repurposed — no municipal data, 2026-08-17**) |

Four portals run CKAN across **three different versions** (2.5.3 / 2.9.7 / 2.10.4), two of
which do not report their version — the shared client detects capabilities at runtime.
Two portals serve **no HTTPS at all**. One portal requires a **pinned TLS intermediate**
because it ships a broken certificate chain.
