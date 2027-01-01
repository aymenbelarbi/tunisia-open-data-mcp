# Architecture overview

This document answers one question for a contributor: what do the nine programs share, and
what differs from portal to portal? Each property below can be checked, and where a test
checks it, the test is named. The inventory (which crates exist, which binaries, how many
tools, where the caches are) is in
[`repo-architecture.md`](../05-architecture/repo-architecture.md), which is generated from
the tree in eight marked regions, so its numbers are the ones to trust. This document does
not restate it.

Eleven sources are specified in [`../02-server-specs/`](../02-server-specs/). Nine binaries
are built, from three server-side crates.
[`PORTAL-MATRIX.md`](../04-ops-reference/PORTAL-MATRIX.md) records why the rest are not.

![Each program is served by one of five server implementations. All of them share the same dispatch, result envelope, transport entry point and HTTP client, and only the HTTP client reaches a portal.](../assets/diagrams/server-implementations.svg)

## The shape of the problem

Eight upstream data sources are served. Four run CKAN's Action API (three of them answer,
on three different CKAN versions), one is a Prognoz BI box answering plain XML over HTTP,
and three have no API at all: two are read as HTML, and the finance ministry's workbooks are
found on its pages. The transport portal has not answered since
2026-10-12. Two portals serve no HTTPS. One ships a broken TLS chain. Three are
intermittently flaky ([`PORTAL-MATRIX.md`](../04-ops-reference/PORTAL-MATRIX.md) has the
dated measurements).

A model asking a question should not have to know any of that. The architecture makes eight
unlike, unreliable sources answer in one shape, and shows in each answer the ways in which
they differ.

## What is identical in all nine binaries

Each property in this table holds today and lives in one place:

| Invariant | Where it lives | Notes |
|---|---|---|
| Protocol version `2026-07-28` | `ServerIdentity` in `tn-mcp-common` | Set explicitly rather than inherited from rmcp's `LATEST`, which was `2025-11-25` until rmcp 3.12, so the claimed revision moves with this repository, not with the SDK. `identity.rs` asserts the pin. |
| One result envelope, one caveat vocabulary | `ResultEnvelope` and `Caveat` in `tn-mcp-common` | Six variants, each a condition measured in this corpus. A model learns to read caveats once rather than eight phrasings of "approximately". |
| One error taxonomy | `ToolErrorKind` in `tn-mcp-common` | Nine kinds, each with a retryability answer, so a client can decide what to do without parsing prose. |
| One instrumented dispatch | `tn_mcp_common::dispatch` | Every tool call gets metrics, a `call_id` span and a response-byte budget. A server that bypasses it ships without all three. |
| One transport entry point | `tn_mcp_remote::run` | stdio or Streamable HTTP, chosen by `Transport::from_env`. |
| One HTTP client | `tn-http` | Host allowlist, pinned TLS intermediates, per-host rate and retry. Nothing else in the workspace opens a socket to a portal. |
| Read-only | everywhere | No write operation exists to be disabled. `tests/conformance/tests/read_only.rs` checks it where it can run. |

## What varies by portal

Most of what is portal-specific is a value looked up by host or by `PortalId`:

| What varies | Where it is looked up |
|---|---|
| The upstream protocol | CKAN Action API (`tn-ckan-client`), Prognoz XML (`tn-ins-client`), HTML (`tn-html-crawl`) |
| The portal profile | `PortalProfile::of`: dataset counts, DataStore coverage, whether the transport is plaintext |
| Rate and retry budgets | `RateProfile::for_host` and `RetryPolicy::for_host`. Both carry evidence at the point of definition; a host with a budget must be one the family contacts, and a guard fails the build otherwise |
| The TLS profile | `TlsProfile::for_host`. One portal needs a pinned intermediate, two serve no HTTPS at all, the rest take the default |
| Pinned resource maps | `crates/tn-ckan-server/resources/{openculture,transport}.toml`, committed rather than cached, revalidated by a live test |

The rest is code that names one portal. A task tool is bound to the portal whose data it
reads, a table says which tools a server may list, and one function recognises which portal
a copied dataset came from. The next section lists every such place.

### Where a new CKAN portal is added

A new CKAN portal touches each place below. `tests/conformance/tests/portal_places.rs`
fails when a source file names a CKAN portal outside its tests and is missing from this
table, and when a file or a name in the table no longer exists.

| Place | What it holds | What a new portal adds |
|---|---|---|
| `crates/tn-ckan-server/src/profile.rs` | `PortalId` and `PortalProfile::of` | A variant, its entry in `PortalId::ALL` and its name; a profile with the base address, the dataset count and the date it was counted, and the measured DataStore coverage |
| `crates/tn-http/src/allowlist.rs` | `API_HOSTS` and `RESOURCE_HOSTS` | Its API host, and every host its files are downloaded from |
| `crates/tn-http/src/rate.rs` | `RateProfile::for_host` | Its request rate with the evidence for it. A host with no entry gets the conservative default |
| `crates/tn-http/src/retry.rs` | `RetryPolicy::for_host` | A retry budget of its own, only if the default does not suit it |
| `crates/tn-http/src/tls.rs` | `TlsProfile::for_host` | A profile, only if its certificate chain does not verify against the platform store or it serves no HTTPS |
| `crates/tn-mcp-common/data/reuse-conditions.json` | The reuse conditions each result carries | An entry for its hosts |
| `crates/tn-ckan-server/src/server.rs` | `PORTAL_TOOLS` | Each task tool that can answer only from this portal, so that a server without the portal does not list the tool |
| `crates/tn-ckan-server/src/catalog.rs` | `harvested_from` | Its hosts, if the national catalog holds copies of its datasets |
| `crates/tn-ckan-server/src/agri.rs`, `crates/tn-ckan-server/src/climate.rs`, `crates/tn-ckan-server/src/places.rs`, `crates/tn-ckan-server/src/taxi.rs` | The task tools; each names its portal as `PortalId` | A module for its own task tools, if it has any |
| `crates/tn-ckan-server/resources/openculture.toml`, `crates/tn-ckan-server/resources/transport.toml` | The pinned resource maps | A map of its own, if a task tool reads pinned resources |
| `servers/tn-agridata-mcp/src/main.rs`, `servers/tn-openculture-mcp/src/main.rs`, `servers/tn-transport-mcp/src/main.rs`, `servers/tn-datagovtn-mcp/src/main.rs` | One program per portal, each a call to `run_binary` | A program of its own, if people would install it alone. The bundle `tn-opendata-mcp` serves `PortalId::ALL` and needs no change; the Humanitarian Data Exchange is read only there |
| `tests/conformance/src/lib.rs` | `SINGLE_PORTAL_BINARIES` | The new program's name |
| `tests/conformance/tests/common/mod.rs` | `BINARIES` | The new program and its portal |
| `tests/conformance/tests/protocol.rs` | `LIST_BUDGET` | The size budget of the new program's tool list |
| `tests/conformance/golden/single-portal-surface.txt` | The tool names each single-portal program lists | The new program's tools, with golden files beside it under `tool-schemas/` and `instructions/` |

## The five server implementations

Five server implementations stand behind the nine binaries. They differ in the state each
holds:

| Implementation | Binaries | State it holds |
|---|---|---|
| `tn-ckan-server` | 5: the bundled `tn-opendata-mcp` and four single-portal debug builds | One parsed-spreadsheet cache. Discovery and row queries hold nothing between calls. |
| `tn-ins-client`'s server | `tn-ins-mcp` | Catalogue and dimension-element caches. Only the catalogue goes to disk when `TN_INS_CACHE_DIR` is set; the dimension elements (the indicator dictionary) stay in memory. The two are 67 KB and 2.3 MB, from a slow portal. The program also ships the catalogue recorded on 2026-08-02, used when the portal refuses or does not answer and no cached copy is left. |
| `tn-html-crawl`'s interior server | `tn-interieur-mcp` | A dataset index and a page cache. The portal has no API, so the index is the product. |
| `tn-html-crawl`'s environment server | `tn-environnement-mcp` | A workbook list and parsed workbooks. |
| `tn-publications`' server | `tn-publications-mcp` | The address of each finance workbook, the pages of the lists of documents, the tables parsed from both kinds of file, and the text of the documents read. |

The five share one cache policy, in
[`state-and-cache-policy.md`](../05-architecture/state-and-cache-policy.md): a single owner,
complete-versus-partial publication, and staleness shown as a caveat, never swallowed.

The server layer (layer C in [`repo-architecture.md`](../05-architecture/repo-architecture.md))
is deliberately not uniform. The five CKAN portals differ only by profile, so one server
crate serves all of them. INS, the two ministries read as HTML and the publishers of files have a single
consumer each, so their tools live in their own client crate, and no one-portal server crate
exists for symmetry.

### The program for publishers of files

`tn-publications-mcp` is for public bodies that put workbooks, PDF reports and tables on their own
sites ([ADR-0025](../05-architecture/decisions/ADR-0025-one-program-for-publishers-of-files.md)). It
reads three. From the finance ministry: six yearly workbooks, a monthly bulletin in PDF, and the text of
its laws, reports and debt brochures. From the energy ministry: its monthly report, as text and as ten tables, and its
yearly balances. From the agriculture observatory: the wholesale food prices of each month, which are web pages, and its daily
rainfall reports, as tables and as text. Its code is the crate `tn-publications`, with one adapter per publisher
([design](../05-architecture/publications-program.md)).
[Roadmap #551](https://github.com/aymenbelarbi/tunisia-open-data-mcp/issues/551) gives the order.

## What the design excludes, and the evidence

Four exclusions were written down before the code existed. They held, and three of them are
properties you can check:

| Excluded | Evidence |
|---|---|
| Microservices | One process per binary. The bundled server reaches five portals from one process, which is what lets its error name a sibling portal to try when one is down. It does not re-run the call there: the caller does ([failure semantics](COMPATIBILITY.md#failure-semantics)) |
| Dynamic tool registration | Every tool is a typed `#[tool]` with a `JsonSchema` argument struct. The surface is a committed golden file, so a rename shows up as a reviewable diff |
| Domain logic that depends on the MCP SDK | `agri.rs`, `climate.rs`, `places.rs` and `taxi.rs` contain zero references to `rmcp`; in `tn-ckan-server` the references are in `server.rs`, the boundary, and in one test in `registry.rs` |
| Transport-bound state | A server value is built per session; nothing a tool returns depends on which transport carried the request |

## Related documents

| Question | Document |
|---|---|
| What is in the tree, exactly? | [`repo-architecture.md`](../05-architecture/repo-architecture.md) (generated) |
| What may depend on what? | [`crate-boundaries.md`](../05-architecture/crate-boundaries.md) |
| How does it get on a wire? | [`TRANSPORTS.md`](./TRANSPORTS.md) |
| What is untrusted, and what is done about it? | [`SECURITY-MODEL.md`](./SECURITY-MODEL.md) |
| What does a portal do today? | [`../07-reference/RECON-2026-08.md`](../07-reference/RECON-2026-08.md), then [`../07-reference/REVERIFY-2026-08-17.md`](../07-reference/REVERIFY-2026-08-17.md) |
