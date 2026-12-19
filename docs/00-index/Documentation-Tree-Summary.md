# Documentation Tree Summary

What each numbered directory is *for*, and in what order to read them.

The list of files is not here — it is in [`DOCS-INDEX.md`](./DOCS-INDEX.md), which
`scripts/check-docs.sh` enforces in both directions. This document answers "which layer do
I need?"; the index answers "which file?".

## The layers

| Layer | Directory | Holds | Read it when |
|---|---|---|---|
| 0 | `00-index/` | This file, `DOCS-INDEX.md`, and the family manifest | You are looking for something and do not know its name |
| 1 | `01-program/` | Cross-family policy: architecture, transports, security model, compatibility, testing strategy | **Before any implementation.** These constrain every server. |
| 2 | `02-server-specs/` | One spec per portal, `MCP-01` … `MCP-10`, each with an implementation-status block | Before building or changing one portal's server |
| 3 | `03-build-playbook/` | Guidance that spans more than one MCP: the crate list and the resource-map workflow | While coding |
| 4 | `04-ops-reference/` | Deployment, operations, observability, portal matrix, endpoint and data-model references, the tool reference and user guide, known limitations, release | When deploying, monitoring or troubleshooting, or to look up a tool |
| 5 | `05-architecture/` | Repo-wide technical decisions too large for `ARCHITECTURE.md`: the crate inventory, dependency rules, cache policy, the architecture decision records, and the dated architecture audit of 2026-12 | When adding a crate, a dependency edge, or a cache |
| 6 | `06-runbooks/` | Procedures a human executes: startup, smoke tests, troubleshooting, cache refresh, incident response, the local merge gate, reading a workflow result, building a release locally | When something is wrong at 3 a.m. |
| 7 | `07-reference/` | **Measured evidence** — `RECON-2026-08.md` — and the compact lookups derived from it | **Before trusting any endpoint claim anywhere else** |
| 9 | `09-archive/` | Superseded material, kept discoverable and clearly inactive. The only directory exempt from the index check. | Rarely |

There is no layer 8.

**One document is in no numbered directory:**
[`../MCP-Server-Engineering-Handbook.md`](../MCP-Server-Engineering-Handbook.md), at the root
of `docs/`. It is general MCP engineering practice rather than anything about Tunisia, which
is why it belongs to no layer — and being in none of them is how it stayed unreachable from
`DOCS-INDEX.md` for two milestones. A reader using this table as the map would not find it,
so it is named here.

Nothing is generated into the doc tree as whole files: the generated content lives in marked
regions inside documents that already exist, and diagrams are mermaid blocks inside the
document that needs them, so a diagram cannot drift from its prose.

## Precedence, when two documents disagree

1. **`07-reference/RECON-2026-08.md`** — a dated live probe beats any claim derived from
   it. Five endpoints that earlier specs labelled "Confirmed" turned out to be wrong; this
   ordering is why that is now findable rather than load-bearing.
2. **The tree itself** for inventories — `Cargo.toml`, `scripts/`, `.github/workflows/`,
   and `tests/conformance/golden/tool-surface.txt`. Any document listing crates, binaries,
   tools or scripts is derived and is regenerated, never hand-edited.
3. **`01-program/`** for policy.
4. **`02-server-specs/`** for one portal's design intent, with its implementation-status
   block for what actually shipped.

## One repository

This is a monorepo and stays one. An earlier draft of this file proposed splitting into
eight repositories — separate docs, specs, shared crates, servers, ops, eval and examples.
That would have been wrong here for a concrete reason rather than a stylistic one: the
conformance suite builds every server in-process and compares them *against each other*,
and the golden tool surface spans every server. Both checks require one
workspace. Splitting would trade the family's only cross-server guarantees for repository
boundaries nobody needs — there is one maintainer group, one release cadence, and one
access boundary.
