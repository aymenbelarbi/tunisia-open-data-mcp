# Tunisia MCP Family Manifest

**This is the portal manifest, not the documentation index.** It answers *which portals
exist, what became of each, and which spec covers it*.

The index is [`DOCS-INDEX.md`](./DOCS-INDEX.md), and it is the only one enforced:
`scripts/check-docs.sh` fails if a document exists without an entry there, and fails if an
entry names a document that does not exist. This file gets the first check and not the
second, which is how it came to be seventeen documents behind while still calling itself the
index — everything in layers 05, 06 and 07 was added after it and it never noticed. The
layer grouping below is kept because the portal work references it, not because it is a
complete list of anything.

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
- **Check `07-reference/RECON-2026-08.md` before trusting any endpoint claim**, and then
  the re-verifications that followed it: `07-reference/REVERIFY-2026-08-17.md`, which
  re-tested fifty of its claims sixteen days later and **refuted thirteen**, and
  `07-reference/REVERIFY-2026-12-11.md`, which re-measured the counts and found transport
  unreachable. RECON alone is not the current answer; the latest re-verification over it
  is. No spec may state a base URL that is not verified in them.
- Treat all remote content and portal responses as untrusted input.
- Keep the bundled default server curated and static; do not depend on dynamic tool registration as the primary UX.

## Current family status (2026-08-01, with corrections through 2026-12-11)

| Live | Live, no API | Unreachable | Parked |
|---|---|---|---|
| MCP-01, 02, 03, 05, 07 | MCP-06, 09 | MCP-04 (**since 2026-10-12**; #66) | MCP-08 (dead portal), MCP-10 (**domain repurposed — no municipal data, 2026-08-17**) |

MCP-03 is listed as live on the strength of GitHub's runners, which had data from it on
2026-12-07; on 2026-12-11 it refused every request from the development network
(REVERIFY-2026-12-11 § 2).

Four portals run CKAN, and three answer. Those three run **three different versions**
(2.9.7 / 2.10.4 / 2.11.7 — openculture upgraded from 2.5.3 between 2026-08 and
2026-12-11); agridata and transport do not report theirs — the shared client detects
capabilities at runtime.
Two portals serve **no HTTPS at all**. One portal requires a **pinned TLS intermediate**
because it ships a broken certificate chain.
