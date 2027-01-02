# Context for Claude

## Purpose
This file is the repository-aligned source of truth for how the MCP family docs must be organized and written.


## Repository contract
The repository is a monorepo rooted at `tunisia-open-data-mcp/` with top-level code, docs, fixtures, and release assets separated cleanly.
The doc tree is `docs/00-index/`, `docs/01-program/`, `docs/02-server-specs/`, `docs/04-ops-reference/`, `docs/05-architecture/`, `docs/06-runbooks/`, and `docs/07-reference/`. There is no build-playbook folder and no archive folder: a superseded document is removed, and git history keeps it.
The server specs live only in `docs/02-server-specs/`, and the per-MCP markdown files must stay there rather than in portal code folders or ad hoc locations.

Every document under `docs/` must be named in `docs/00-index/DOCS-INDEX.md`, the only index. `scripts/check-docs.sh` enforces both directions (an index entry with no file, and a file with no index entry), and no directory is exempt. A removed document is listed in the index's Removed documents table with the commit that still holds it.

## File placement rules
- Root only for high-trust repo files such as `README.md`, `LICENSE`, `DATA-NOTICES.txt`, `CHANGELOG.md`, `CONTRIBUTING.md`, `SECURITY.md`, `CODEOWNERS`, `.gitignore`, and `.editorconfig`.
- Design and implementation docs go in `docs/`.
- MCP spec files go in `docs/02-server-specs/`.
- Design that spans more than one MCP goes in `docs/01-program/` (policy) or
  `docs/05-architecture/` (structure and decision records). Operational procedures go in
  `docs/06-runbooks/`, and rules a contributor must follow go in `CONTRIBUTING.md`.
- Operational and runbook material goes in `docs/04-ops-reference/`, `docs/06-runbooks/`, and `docs/07-reference/`.
- A superseded document is removed with `git rm`, not archived, and added to the Removed documents table of `docs/00-index/DOCS-INDEX.md`.
- No generated folder exists in the doc tree (there is no `docs/08-generated/`); the only generated text is the marked `<!-- derived-* -->` regions that `scripts/regenerate-inventories.sh` rewrites inside documents (see the inventories rule below). A diagram is a source in `docs/assets/diagrams/<name>.dot`, rendered by `scripts/render-diagrams.sh`; both files are committed, and a page that draws with a fenced block fails the build.

## Canonical MCP spec files
The repository must contain these spec files in `docs/02-server-specs/`:
- `MCP-01-data-gov-tn.md`
- `MCP-02-agridata-tn-2.md`
- `MCP-03-ins-dataportal-3.md`
- `MCP-04-data-transport-tn-4.md`
- `MCP-05-openculture-gov-tn-5.md`
- `MCP-06-opendata-interieur-gov-tn-6.md`
- `MCP-07-environnement-gov-tn-7.md`
- `MCP-08-data-industrie-gov-tn-8.md`
- `MCP-09-registre-data-gov-tn-9.md`
- `MCP-10-openbaladiati-10.md`
- `MCP-11-finances-gov-tn-11.md`
- `MCP-12-energiemines-gov-tn-12.md`
- `MCP-13-onagri-nat-tn-13.md`
- `MCP-14-ins-tn-14.md`
- `MCP-15-bct-gov-tn-15.md`
- `MCP-16-marchespublics-gov-tn-16.md`
- `MCP-17-watchwater-tn-17.md`
- `MCP-18-isie-tn-18.md`
- `MCP-19-humanitarian-data-exchange-19.md`
- `MCP-20-partner-trade-records-20.md`
- `MCP-21-geography-21.md`

## Shared Rust architecture rules
All MCP implementations are Rust binaries in `servers/`, with shared crates in `crates/`. Every crate and binary is prefixed `tn-`.
CKAN-based MCPs share `tn-ckan-client` for the API and `tn-ckan-server` for the tools; INS uses `tn-ins-client`; file ingestion uses `tn-tabular`, with `tn-html-crawl` where a portal has no API and `tn-publications` for publishers of files.
The architecture should stay modular: protocol adapter, tool registry, domain services, and infrastructure adapters are separate concerns.

The authoritative lists are the tree itself: `crates/*/Cargo.toml`, `servers/*/Cargo.toml`, and `tests/conformance/golden/tool-surface.txt` for the tool surface. Any document repeating them is derived and must be regenerated from the tree, never edited by hand.
Run `./scripts/regenerate-inventories.sh` and commit the result; it rewrites the marked `<!-- derived-* -->` regions in place, and refuses rather than passing a document through when a marker is missing. `cargo test -p tn-conformance --test derived_docs` fails when a committed document differs from what it would render, so a stale inventory is a red build rather than a wrong page.
See `docs/05-architecture/repo-architecture.md` for the current inventory.

## MCP family grouping
### Tier 1
- `data.gov.tn`
- `agridata.tn`
- `dataportal.ins.tn`

### Tier 2
- `data.transport.tn`
- `openculture.gov.tn`
- `opendata.interieur.gov.tn`

### Tier 3
- `environnement.gov.tn`
- `data.industrie.gov.tn`
- `registre.data.gov.tn`

## Spec-writing constraints
Every MCP spec must state the exact portal, tier, purpose, base URLs, endpoint family, Rust crate layout, query patterns, cache policy, and forbidden operations.
Every spec must distinguish verified facts from reconnaissance items that still need confirmation.
No spec may assume a generic CKAN path prefix unless that portal was confirmed to use it.
No spec may invent endpoints, folder paths, or resource maps that are not supported by the source material.

## CKAN rule
For CKAN portals, the spec must explicitly list the Action API endpoints that are used and the ones that are excluded.
The spec must note whether the portal uses `/api/3/action/`, `/api/action/`, or a different prefix.
The shared client must support configurable base host and path prefix, because the portals in this family are not uniform.

## Non-CKAN rule
If the portal is not CKAN, the spec must say so clearly and must describe the correct ingestion method.
That means INS gets an XML/statistical API spec, and environment-style portals get a file-crawl and parse spec.
No file should pretend those portals are generic CKAN instances.

## Detail requirements for each MCP file
Each MCP markdown file must include:
- Document control.
- Domain and use cases.
- Base URLs and endpoints.
- Data model for Rust.
- Query patterns and higher-order logic.
- MCP tool definitions.
- Auth, rate limiting, and security.
- Error handling.
- Rust crate architecture.
- Testing plan.
- Deployment notes.

## Endpoint documentation rule
List endpoints as exact URLs or exact action names when they are verified.
If an endpoint is only partially verified, mark it as reconnaissance-required.
Always include links to any portal docs pages, API info pages, or public dataset pages that were observed.

## Evidence rule
An endpoint may be labelled "Confirmed" or "Verified" only if it is backed by a live probe
recorded in `docs/07-reference/RECON-2026-08.md` or in a re-verification that followed it
(`docs/07-reference/REVERIFY-2026-08-17.md`, `docs/07-reference/REVERIFY-2026-12-11.md`,
`docs/07-reference/REVERIFY-2026-12-21.md`, `docs/07-reference/REVERIFY-2027-01-01.md`), or, for the three first publishers of files, in
`docs/07-reference/RECON-2026-12-27.md`, for the sources after them in
`docs/07-reference/RECON-2027-01-01.md`, and for geographic sources in
`docs/07-reference/GEO-RECON-2027-01.md`.
Where they disagree, the latest re-verification wins over RECON and over any earlier one
(item 2 of the precedence rule below); `docs/04-ops-reference/ENDPOINT-REFERENCE.md` is the
derived summary, and the per-MCP specs derive from them.

This rule exists because the first generation of specs labelled five base URLs "Confirmed"
or "Verified" that live probing proved false. When a portal drifts, update the evidence
document first, then the endpoint reference, then the affected spec.

## Writing style rules
Use direct, implementation-oriented language.
Avoid vague language like "maybe", "probably", or "high-level" in sections that are supposed to be specifications.
Use those words only in reconnaissance sections where confirmation is genuinely missing.

Numbers in prose are claims, and the conformance suite reads them as claims. A tool or
program count written as a numeral must match the tree; a figure that has been superseded
is added to `SUPERSEDED_NUMBERS` in `tests/conformance/tests/documented_counts.rs` as a
number, so that every spelling of it is refused outside the places that record the
correction; and the README's `release-status` and `release-option-a` fences are read by
`scripts/readme-for-archive.sh`, so they are packaging rather than decoration. Describe a
banned phrase rather than quoting it: a changelog entry that quotes the wrong count is,
to the guard, the wrong count.

## The merge gate
A change merges only when `./scripts/ci-local.sh` passes every step on the exact commit, and the pull request records the result. It reads `ci.yml`, `docs-check.yml` and `security-scan.yml` and runs each `run:` step. GitHub Actions is not counted on. `docs/06-runbooks/local-gate.md` lists what replaces each workflow locally and what no local run covers; `CONTRIBUTING.md` has the commands.

## Update workflow
When adding or revising a spec:
1. Verify the repo location against this file.
2. Verify the MCP tier and portal type.
3. Verify the exact endpoint family.
4. Write the spec in `docs/02-server-specs/`.
5. Put guidance that applies across multiple MCPs in `docs/01-program/` or `docs/05-architecture/`, not in a spec.
6. Put generated assets elsewhere, never inside the spec directory.

## Precedence when documents disagree

![What exists and what the code does wins over everything. Then comes the latest dated measurement of a portal, then an accepted decision record, then the policies of the programme, then the specification of one portal, and last the rules on where documents go. The losing document is corrected in the same change.](docs/assets/diagrams/which-document-wins.svg)

This is the one precedence rule of the repository; other documents link here rather than
state their own. When two sources disagree, the first that applies below wins, and the other
document is corrected in the same change:

1. **What exists and what the code does**: the tree itself (`crates/*/Cargo.toml`,
   `servers/*/Cargo.toml`, `scripts/`, `.github/workflows/`) and the golden files under
   `tests/conformance/golden/`. A document that differs from them is a bug.
2. **What a portal does**: the latest dated live probe. A re-verification in
   `docs/07-reference/` wins over `RECON-2026-08.md` and over any earlier re-verification, and
   all of them win over the documents derived from them (the endpoint reference, the portal
   matrix, the server specifications).
3. **What was decided**: an accepted record in `docs/05-architecture/decisions/` wins over the
   prose of any other document. A point a record lists as open is not decided.
4. **Policy**: `docs/01-program/` wins over a server specification.
5. **One portal's design intent**: its specification in `docs/02-server-specs/`, read with its
   implementation-status block for what actually shipped.
6. **Where a document goes and how it is written**: this file.

Within one procedure, the runbook in `docs/06-runbooks/` wins over the reference document that
describes it.
