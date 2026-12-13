## Purpose and product boundary

Today the repository ships a family of read-only Model Context Protocol (MCP) servers. MCP is the protocol an AI assistant uses to list and call a server's tools. These servers let an assistant look things up in Tunisian open government data and return bounded, cited results. The README states this purpose and says the programs are read-only by design (`README.md:1-13`). The code backs the read-only claim: a conformance test fails if any code in the family could write to a portal (`tests/conformance/tests/read_only.rs::no_code_in_this_family_can_write_to_a_portal`). The golden tool-surface file lists 35 tools (`tests/conformance/golden/tool-surface.txt`).

The product is a thin access and lookup layer. Data is fetched at call time. Portal data is held only in in-memory caches and one optional on-disk statistics catalogue cache; the only other file the servers write is a capability-drift baseline. It is not a normalised data service, an analytical engine or a product with accounts. The code has no tenants, entitlements, quotas or metering, and no caller identity: remote mode accepts shared bearer tokens that do not say who is calling ([[Q001]], [[Q008]], [[Q103]]). No document records the product definition, so [[ADR-0001]] proposes one for the Product Owner to confirm.

## Architecture in one page

The workspace holds library crates in `crates/`, eight server binaries in `servers/`, a conformance suite in `tests/conformance` and fuzz targets in `fuzz`. The crate and binary counts and their sources are given in `current-state-architecture.md`. Five CKAN binaries share one implementation in `tn-ckan-server`.

A call enters over standard input and output, or over Streamable HTTP through the remote edge in `tn-mcp-remote`, which checks a bearer token and a global rate limit. It then reaches one dispatch function in `tn-mcp-common`. That function polices arguments, applies a deadline, contains panics and refuses responses over 1 MiB. Tool handlers fetch only through `tn-http`, the single outbound client, which enforces a host allowlist, a public-address check, TLS profiles, per-host rate limits and a body cap. Results come back in a shared envelope with source, caveats and warnings, and portal text is sanitised before it reaches the model.

Diagrams of the system context, crate dependencies and request path are in `current-state-architecture.md`. The proposed target, an evolution rather than a rewrite, is in `target-architecture.md`.

## Key current-state findings

- Spreadsheet and CSV handling can alter content with no caveat, for example merged-cell labels dropped and decimal-comma CSV garbled ([[Q045]], [[Q048]], [[Q155]], [[CR:X3-F02]], [[CR:U06-F03]]).
- The deep-research `search` tool drops failed portals and can return an empty success when all fail, and the README's sibling-portal fallback is not what the code does ([[Q019]], [[Q031]], [[Q081]], [[CR:U01-F01]]).
- Cache hits can be stamped as retrieved now, and source period is not separated from retrieval time ([[Q026]], [[Q044]], [[Q053]], [[CR:X3-F01]]).
- Hostile or corrupted files can exceed the documented memory and time bounds ([[Q146]], [[Q155]], [[Q221]]).
- Portal text is sanitised per tool, with no uniform success-path backstop, and no injected-instruction detection exists ([[Q158]], [[Q161]]).
- Remote mode offers only shared bearer tokens that identify no caller, one global rate bucket, no security audit trail, and revocation only by restarting the server ([[Q121]], [[Q128]], [[Q168]]).
- Reuse, attribution and commercial terms of the data are not established; one tool returns the portal's free-text licence string, and rows and derived results carry no terms ([[Q057]], [[Q249]]).
- The dependency scan fails and continuous integration gives no verdict; no performance measurement exists ([[Q157]], [[Q176]]).

## Proposed target-state themes

All of these are proposed and none is approved.

- Proposed: keep the read-only, provenance-first access layer and write the boundary down ([[ADR-0001]], [[ADR-0005]]).
- Proposed: honest results, with one completeness vocabulary, truthful cache age and per-source status ([[ADR-0004]], [[ADR-0006]]).
- Proposed: a thin shared reference layer for places, periods and units, with code-based, no-false-merge matching ([[ADR-0002]], [[ADR-0003]]).
- Proposed: make parser bounds true and add a central sanitisation backstop ([[ADR-0009]]).
- Proposed: harden the shared-bearer edge now and accept external OAuth tokens only if the conditions in [[#57]] hold ([[ADR-0007]]).
- Proposed: publish performance figures only after an offline measurement base exists ([[ADR-0012]]).

## Open decisions

- Product definition, value unit and v1 scope: Product Owner, [[ADR-0001]]. Audience decisions are open in [[#68]].
- Reuse terms of each source and the handling of person-level rows: Legal Counsel, with the Data Steward for rows, [[ADR-0013]] and the rights part of [[ADR-0004]]. No legal conclusion is drawn here.
- Authoritative reference data for administrative geography: Data Steward, [[ADR-0003]].
- Parser isolation and the content-integrity limit: Security Owner, [[ADR-0009]].
- Identity model for remote mode: Security Owner, [[ADR-0007]].
- Whether any commercial access model exists: Commercial Owner, [[ADR-0008]].

## Major risks

- [[R-01]] High: silent alteration of tabular content.
- [[R-02]] High: silent omission and partial failure shown as complete results.
- [[R-04]] High: yanked `serde` releases fail the dependency scan and no GitHub Actions job ran.
- [[R-05]] High: hostile files can exhaust memory or time, or abort the serving process.

No risk is rated Critical. [[R-03]], [[R-22]] and [[R-23]] are rated Unknown because they await owner or legal input.

## Limitations and matters needing human confirmation

- No live portal test was run and no portal's data was queried. The repository forbids live calls by default, and most portal hosts could not be reached from the audit environment. A small number of public licence and terms pages, and the licence lists of two catalogues, were read for the usage-rights questions; they are listed in the method document. Nothing here is evidence about how the portals behave today.
- GitHub Actions ran no job because of the account's billing block. The continuous-integration results quoted are local runs at the audit commit: 1,289 tests passed, the documentation tests passed with two ignored, formatting and lints were clean, and the `cargo deny` dependency scan was the one failing step.
- The audit was carried out by an AI coding agent directing sub-agents, over several interrupted sessions. Each answer, finding and issue text had one independent second reading, which reduces error and does not remove it; the external research notes had none. The method document gives the detail.
- Legal and licence questions are flagged for qualified legal review. No legal conclusion is drawn.
- Performance has no measurements because no benchmark exists.
- Hosting and infrastructure were out of scope.
- Every decision record is a proposal awaiting its owner.

<!-- README-COMPLETE -->
