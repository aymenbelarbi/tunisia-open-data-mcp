# Current-state architecture

> The README was reorganised on 2026-12-19 (#405). The section numbers (`§ N`) and line numbers it is cited by below are those of the text of the audit date, and are kept as written. Install and connect steps are now in README sections 1 to 4, the tool and portal overview in `## The tools you will use most` and `## The portals`, configuration and remote mode under `## Configuration`, and per-tool detail in [`TOOL-REFERENCE.md`](../../04-ops-reference/TOOL-REFERENCE.md).

<!-- refuted-endpoint-documented: this record cites the transport portal API host, which the unanchored pattern in check-docs.sh also matches, and quotes refuted endpoints only as evidence. -->

This document describes the repository as it is at the audit commit `ce34489844a60e6f81ae974727da98f8d1a5994b` (audit date 2026-12-11). It records observed behaviour only. It makes no recommendation and describes no target state.

Every statement carries an evidence level in words:

- test-verified: a named test exists and passed in the single full-workspace run recorded for this audit (`cargo test --workspace --all-targets --no-fail-fast --locked`, exit 0; `cargo test --workspace --doc`, exit 0; `cargo clippy --workspace --all-targets --all-features --locked -- -D warnings`, exit 0; `cargo fmt --all --check`, exit 0; `./scripts/check-docs.sh`, exit 0). A passing test shows the behaviour the test checks, not that the behaviour is right in every case.
- code-verified: a repository path and line range was opened and read.
- documented-only: a repository document says so and the code was not found to do it, or was not read.
- unknown: not established.

Limitation that applies throughout: the Tunisian government hosts are not reachable from the audit environment, so nothing here is evidence about live portal behaviour. Live suites (gated behind the `live-tests` cargo feature) were not run. Portal figures quoted below are constants written into the code on a stated date, not measurements made by this audit.

## What the system is today

The repository ships Model Context Protocol (MCP) servers that let an AI model read Tunisian open government data. A user installs one or more server programs, registers them with an MCP-capable client (an assistant application or an agent framework), and asks questions in natural language. The model calls the servers' tools, which fetch data from public government portals at the moment of the call and return structured, size-bounded results. The system holds no copy of portal data between runs, apart from in-memory caches and one optional on-disk cache of the statistics catalogue.

What a user can do (code-verified through the tool definitions, `crates/tn-ckan-server/src/server.rs:354-1259`, `crates/tn-ins-client/src/server.rs:499-1222`, `crates/tn-html-crawl/src/interieur_server.rs`, `crates/tn-html-crawl/src/environnement_server.rs`):

- Search and read the metadata of datasets in four CKAN catalogues (the national catalogue, the agriculture portal, the transport portal and the culture portal), read DataStore rows, read spreadsheet files (XLSX, XLS, CSV, TSV) and extract text from PDF files that those catalogues link.
- Use a few purpose-built lookups on top of CKAN data: climate stations and observations, places with coordinates (cultural sites, events, transport stops), collective taxi lines, and "which tables cover crops, water or cooperatives" discovery.
- Browse the National Institute of Statistics (INS) data portal: list cubes, describe a cube, search indicators and fetch observations with mandatory attribution.
- Search the Interior ministry open-data site (by crawling its HTML, because it has no API) and obtain a merged view of governorates, delegations and imadas (the smallest administrative units, sometimes translated as sectors).
- List and read the Environment ministry inventory workbooks (XLSX or XLS files linked from its open-data page; discovery fails if fewer than seven are found, `crates/tn-html-crawl/src/environnement.rs:126-147`).

Programs. There are 8 server binaries in `servers/` and 11 library crates in `crates/` (counted with `ls servers | wc -l` and `ls crates | wc -l` at the audit commit). The binaries are:

| Binary | Serves | Tools advertised |
|---|---|---|
| `tn-opendata-mcp` | all four CKAN portals in one process | 20 |
| `tn-datagovtn-mcp` | national catalogue only | 11 |
| `tn-agridata-mcp` | agriculture portal only | 16 |
| `tn-transport-mcp` | transport portal only | 13 |
| `tn-openculture-mcp` | culture portal only | 13 |
| `tn-ins-mcp` | INS statistics portal | 6 |
| `tn-interieur-mcp` | Interior ministry site | 5 |
| `tn-environnement-mcp` | Environment ministry workbooks | 4 |

Evidence for the tool counts: the golden files `tests/conformance/golden/tool-surface.txt` (35 entries: 20 + 6 + 5 + 4) and `tests/conformance/golden/single-portal-surface.txt` (53 entries: 16 + 11 + 13 + 13) were counted with `grep -v '^#' <file> | grep -c .`; the number of tool definitions in the source was counted with `grep -rc '#\[tool(' crates --include=*.rs` (20 in `crates/tn-ckan-server/src/server.rs`, 6 in `crates/tn-ins-client/src/server.rs`, 5 in `crates/tn-html-crawl/src/interieur_server.rs`, 4 in `crates/tn-html-crawl/src/environnement_server.rs`, total 35). The per-binary counts are test-verified by the conformance suite (`tests/conformance/tests/documented_counts.rs`, `tests/conformance/tests/single_portal.rs`) and by the real-binary test `servers/tn-opendata-mcp/tests/first_response.rs`, which asserts 20 tools.

The five CKAN binaries are thin: each calls `init_tracing` and `run_binary` with a list of portals (`servers/tn-opendata-mcp/src/main.rs:18-22`; `crates/tn-ckan-server/src/runtime.rs:116-124`). The single implementation lives in `crates/tn-ckan-server` and filters its tool list per binary through `PORTAL_TOOLS` (`crates/tn-ckan-server/src/server.rs:236-246`).

Sources reached (code-verified from `crates/tn-http/src/allowlist.rs:65-95` and `crates/tn-ckan-server/src/profile.rs:205-270`):

- CKAN portals: `catalog.data.gov.tn`, `catalog.agridata.tn`, `catalogue-data.transport.tn`, `www.openculture.gov.tn` (plain HTTP; only this one).
- INS statistics portal `dataportal.ins.tn` over plain HTTP, using an XML request protocol.
- `opendata.interieur.gov.tn` (HTML pages) and `www.environnement.gov.tn` (HTML page that links workbooks).
- Resource download hosts that appear in CKAN metadata, from a fixed list (`crates/tn-http/src/allowlist.rs:78-95`).
- Parked sources: `registre.data.gov.tn` is on the allowlist and has retry settings, but no tool or module reads it; `openbaladiati.tn` and `app.openbaladiati.tn` appear only as permitted resource-download hosts; the industry catalogue host `catalog.industrie.gov.tn` appears only in the `ORPHANED_HOSTS` table of resource hosts recorded as not serving files (`crates/tn-ckan-server/src/catalog.rs:822`), in the harvest-origin comment above `harvested_from` (`crates/tn-ckan-server/src/catalog.rs:982-990`), in other comments and in tests. No code in `crates` or `servers` fetches data from any of these as a source (code-verified by `grep -rnE 'registre\.data|industrie|openbaladiati' crates servers`).

How they are run. Two transports exist (`crates/tn-mcp-remote/src/config.rs`, `crates/tn-mcp-remote/src/runtime.rs:173-192`): standard input and output (the default) and Streamable HTTP, selected by `TN_MCP_TRANSPORT=http`. In HTTP mode the program starts a bearer-token-protected endpoint at `/mcp` with unauthenticated `/healthz` and `/readyz` probes. TLS termination is not done by the program (documented in `docs/01-program/TRANSPORTS.md`, with the library note at `crates/tn-mcp-remote/src/lib.rs:56-65`). The program is released as per-platform archives and a container image definition (`scripts/package-release.sh`, `Dockerfile`); how it is hosted is outside this audit.

The conformance suite (`tests/conformance`, 36 integration-test files counted with `ls tests/conformance/tests/*.rs | wc -l`) and six fuzz targets (`ls fuzz/fuzz_targets`: `ins_xml`, `interieur_html`, `pdf_text`, `tabular_csv`, `tabular_xls`, `tabular_xlsx`) are part of the repository but are not shipped programs. There are 8 workflow files under `.github/workflows`.

Questions: [Q001](01-product-boundary-and-value-proposition.md#q001) to [Q008](01-product-boundary-and-value-proposition.md#q008), [Q021](03-source-integration-and-data-acquisition.md#q021) to [Q024](03-source-integration-and-data-acquisition.md#q024)

## Components and what each owns

| Component | Path | Responsibility | Depends on | Evidence |
|---|---|---|---|---|
| tn-mcp-common | `crates/tn-mcp-common` | Shared protocol glue: tool dispatch with deadline, panic catch, cancellation, argument policing and a 1 MiB response check (`crates/tn-mcp-common/src/instrument.rs`); result envelope and caveats (`crates/tn-mcp-common/src/envelope.rs`); error kinds (`crates/tn-mcp-common/src/error.rs`); paging windows (`crates/tn-mcp-common/src/window.rs`); `search`/`fetch` wire types and document ids (`crates/tn-mcp-common/src/discovery.rs`, `crates/tn-mcp-common/src/id.rs`); text folding and the 24-governorate table (`crates/tn-mcp-common/src/text.rs`, `crates/tn-mcp-common/src/governorates.rs`); the two-slot blocking-parse gate (`crates/tn-mcp-common/src/blocking.rs`); server identity (`crates/tn-mcp-common/src/identity.rs`) | tn-mcp-security, tn-observability, rmcp | code-verified |
| tn-mcp-security | `crates/tn-mcp-security` | Payload budget, portal-text sanitiser, the definition of a hidden format character, cache-key and CKAN-identifier validation, URL redaction | serde_json, thiserror, url | code-verified; test-verified by in-file unit tests (for example `exactly_the_default_ignorables_are_removed_but_five`) |
| tn-observability | `crates/tn-observability` | Stderr logging setup, per-call correlation id, in-process metrics, capability-drift baseline on disk | no workspace crates | code-verified |
| tn-http | `crates/tn-http` | The only outbound HTTP client for portals: host and port allowlist, public-address check at DNS resolution, TLS profiles including a pinned intermediate and a vendored TunTrust anchor, per-host rate limit, retry with backoff, redirect policy, 32 MiB body cap | tn-observability, tn-mcp-security, optional tn-mcp-common | code-verified; test-verified (`crates/tn-http/tests/redirect_allowlist.rs`, `crates/tn-http/tests/tuntrust_chain.rs`) |
| tn-cache | `crates/tn-cache` | Keyed cache of shared values: memory with optional disk persistence, TTL plus stale grace, per-key single-flight refresh, entry and byte bounds | tn-observability, tn-mcp-security | code-verified |
| tn-ckan-client | `crates/tn-ckan-client` | Read-only CKAN Action API client with capability detection from `status_show` | tn-http, optional tn-mcp-common and tn-mcp-security | code-verified |
| tn-ckan-server | `crates/tn-ckan-server` | The CKAN MCP server: 20 tools, the per-portal registry with background health checks, compiled-in portal profiles, catalogue search, DataStore row queries, file and PDF reads, climate, places, taxi and agriculture lookups, pinned resource maps | tn-ckan-client, tn-http, tn-cache, tn-tabular, tn-mcp-common, tn-mcp-security, tn-observability, tn-mcp-remote, rmcp | code-verified; test-verified (in-file tests, `crates/tn-ckan-server/tests/column_properties.rs`, conformance suite) |
| tn-tabular | `crates/tn-tabular` | Parse bytes into typed tables (XLSX, XLS, CSV, TSV) and extract PDF text, with ingestion limits and a PDF cost guard | calamine, zip, csv, pdf-extract, lopdf; optional tn-mcp-common and tn-mcp-security | code-verified; fuzz targets exist for it |
| tn-ins-client | `crates/tn-ins-client` | INS XML client, parsers, attribution and series model, and the whole INS MCP server (6 tools) | tn-http, tn-cache, tn-mcp-common, tn-mcp-security, tn-observability, rmcp, quick-xml | code-verified; test-verified (server.rs tests, conformance suite) |
| tn-html-crawl | `crates/tn-html-crawl` | HTML crawlers for the Interior and Environment sites, administrative-division assembly, and two MCP server types (5 and 4 tools) | tn-http, tn-cache, tn-tabular, tn-mcp-common, tn-mcp-security, tn-observability, rmcp, scraper | code-verified |
| tn-mcp-remote | `crates/tn-mcp-remote` | Transport choice, remote HTTP edge (bearer auth, global rate limit, probes, slow-client defences, drain), and the common start-up path for all eight binaries | tn-observability, rmcp, hyper, governor, subtle; not tn-mcp-common | code-verified; test-verified (`crates/tn-mcp-remote/tests/edge.rs`) |
| Server binaries | `servers/*` | Each `main` initialises logging and runs one server | one server crate each; the three non-CKAN binaries also depend on tn-mcp-remote and tn-observability directly | code-verified |
| Conformance suite | `tests/conformance` | Protocol, tool-surface, sanitisation, provenance, paging, routing and repository-consistency checks; drift-report state machine | all server crates | code-verified; it is a test crate |
| Fuzz targets | `fuzz` | Six libFuzzer targets over the parsers | tn-tabular, tn-ins-client, tn-html-crawl | code-verified |
| Build, CI and release | `.github/workflows`, `scripts`, `deny.toml`, `rust-toolchain.toml`, `Dockerfile` | Format, lint, test, dependency policy, weekly security scan, weekly live-portal drift suites, weekly fuzzing, release packaging with checksums, SBOM and attestations | not applicable | code-verified (workflow text); not executed by this audit |
| Documentation | `docs`, `README.md`, `Claude.md`, `CONTRIBUTING.md`, `SECURITY.md` | Normative and descriptive prose, tied to the tree by guards (`scripts/check-docs.sh`, conformance tests documented_counts.rs, documented_tree.rs) | not applicable | test-verified for the guarded counts |

Ownership boundaries (code-verified): no crate other than `tn-http` builds a portal HTTP client; the MCP tool bodies for INS, Interior and Environment live inside library crates (`tn-ins-client`, `tn-html-crawl`), not in the `servers/` directory; the claim in `docs/05-architecture/dependency-matrix.md:97` that `tn-mcp-common` is the only crate naming `rmcp` is false, because `crates/tn-ckan-server/Cargo.toml:13`, `crates/tn-html-crawl/Cargo.toml:12`, `crates/tn-ins-client/Cargo.toml:13` and `crates/tn-mcp-remote/Cargo.toml:26` depend on it directly (prior audit item CODE-24, still present).

Questions: [Q009](02-capability-architecture-and-mcp-surface.md#q009) to [Q013](02-capability-architecture-and-mcp-surface.md#q013), [Q096](09-evolution-versioning-and-extensibility.md#q096) to [Q102](09-evolution-versioning-and-extensibility.md#q102)

## System context and trust boundaries

```mermaid
flowchart LR
  subgraph host["Client or model host"]
    M["AI model"]
    C["MCP client"]
  end
  subgraph edge["Remote edge, HTTP mode only"]
    E["tn-mcp-remote: bearer token, global rate limit, then rmcp Host, Origin and body-size checks"]
  end
  subgraph proc["MCP server process"]
    S["Server binary: dispatch, validation, sanitiser, response budget"]
    H["tn-http: allowlist, TLS, rate limit, retry"]
    K["In-memory caches and optional INS catalogue file"]
  end
  subgraph gov["Government portals"]
    P1["CKAN portals"]
    P2["INS portal over plain HTTP"]
    P3["Interior and Environment sites"]
  end
  M --> C
  C -->|"stdio, no authentication"| S
  C -->|"Streamable HTTP"| E
  E --> S
  S --> K
  S --> H
  H --> P1
  H --> P2
  H --> P3
```

Legend: solid arrows are request direction; every response travels back along the same path. The remote edge exists only when `TN_MCP_TRANSPORT=http`. There is no component for identity, billing or storage of portal data because none exists.

Questions: [Q112](11-security-architecture.md#q112) to [Q116](11-security-architecture.md#q116), [Q134](11-security-architecture.md#q134) to [Q139](11-security-architecture.md#q139)

Boundaries and what crosses each (code-verified unless marked):

1. Model host to server over stdio. The server trusts the parent process; there is no authentication (documented in `docs/01-program/COMPATIBILITY.md:216-218`; no code path exists for it). What crosses: JSON-RPC tool calls with arguments; back come tool results. Arguments are untrusted input and are policed in `dispatch` (see the request section).
2. Client to remote edge over HTTP. For the `/mcp` path the edge's own router checks the bearer token, then the global rate limit, and only then hands the request to rmcp's service (`crates/tn-mcp-remote/src/serve.rs:455-482`); the `Host` and `Origin` checks and the request-body size cap are configured on that rmcp service, with `Origin` validation forced on, so they run after authentication and rate limiting (`crates/tn-mcp-remote/src/serve.rs:199-208`). TLS is not terminated here. Probes `/healthz` and `/readyz` need no token; detailed readiness content is withheld from callers without a valid token unless an operator switch is set (`crates/tn-mcp-remote/src/serve.rs:411-444`).
3. Server process to portals. Every outbound request goes through `tn-http`: host and port must be on an allowlist, redirect hops are re-checked, resolved addresses must be public for allowlisted names, TLS is verified (platform roots, a pinned intermediate for one host family, a vendored anchor for another), and a plaintext request is allowed only for hosts classed plaintext (`crates/tn-http/src/client.rs:395-478`, `crates/tn-http/src/tls.rs:495-538`, `crates/tn-http/src/resolve.rs:53-101`). What crosses outbound: read-only GET requests, and XML POSTs to the INS portal's `/WebApi/` operations (`crates/tn-http/src/client.rs:339-348`; `crates/tn-ins-client/src/client.rs:145-155`). What comes back is untrusted: it is bounded to 32 MiB, parsed with limits, and every portal-authored string is passed through the sanitiser before it reaches the model.
4. Portal content to the model. This is the prompt-injection boundary. The code strips control, bidirectional, zero-width and tag characters, caps text length, and labels results with a `portal_sourced_text` caveat; it does not detect injected instructions (`crates/tn-mcp-security/src/budget.rs:96-107`). Test-verified by the hostile-portal sweep `tests/conformance/tests/sanitisation_behaviour.rs` and the lexical ledger `tests/conformance/tests/sanitisation.rs`.
5. Server process to disk. Only the optional INS catalogue cache directory (`TN_INS_CACHE_DIR`, `crates/tn-ins-client/src/server.rs:396-425`) and the capability-drift baseline file (path resolution `crates/tn-observability/src/drift.rs:220-254`, write `:297-312`); a search for file writes in `crates/*/src` and `servers/*/src` finds no other writer outside tests. Logs go to standard error only.

Two portals are reached in plaintext: the INS portal and the culture portal are reached over `http://`. Envelope-shaped results from them carry a `plaintext_transport` caveat (every INS envelope, `crates/tn-ins-client/src/server.rs:1290-1301`; culture results where the catalogue, places and rows code add it, `crates/tn-ckan-server/src/catalog.rs:654-655`, `crates/tn-ckan-server/src/places.rs:642-643`, `crates/tn-ckan-server/src/rows.rs:1001-1002`); the deep-research `search` hit shape has no caveat field. `TN_REFUSE_PLAINTEXT=1` makes the client refuse them (`crates/tn-http/src/client.rs:57-105`, `crates/tn-ckan-server/src/registry.rs:716-731`).

Questions: [Q147](11-security-architecture.md#q147) to [Q153](11-security-architecture.md#q153), [Q158](11-security-architecture.md#q158) to [Q162](11-security-architecture.md#q162)

## Logical components and dependencies

```mermaid
flowchart TD
  subgraph bins["Binaries in servers"]
    B1["tn-opendata-mcp and four single-portal CKAN binaries"]
    B2["tn-ins-mcp"]
    B3["tn-interieur-mcp"]
    B4["tn-environnement-mcp"]
  end
  CKS["tn-ckan-server"]
  CKC["tn-ckan-client"]
  INS["tn-ins-client"]
  HTC["tn-html-crawl"]
  TAB["tn-tabular"]
  HTTP["tn-http"]
  CACHE["tn-cache"]
  REM["tn-mcp-remote"]
  COM["tn-mcp-common"]
  SEC["tn-mcp-security"]
  OBS["tn-observability"]
  B1 --> CKS
  B2 --> INS
  B3 --> HTC
  B4 --> HTC
  CKS --> CKC
  CKS --> TAB
  HTC --> TAB
  CKS --> HTTP
  CKC --> HTTP
  INS --> HTTP
  HTC --> HTTP
  CKS --> CACHE
  INS --> CACHE
  HTC --> CACHE
  CKS --> REM
  B2 --> REM
  B3 --> REM
  B4 --> REM
  CKS --> COM
  INS --> COM
  HTC --> COM
  HTTP -.->|"mcp feature"| COM
  COM --> SEC
  COM --> OBS
  HTTP --> OBS
  CACHE --> OBS
  CACHE --> SEC
  REM --> OBS
```

Legend: an arrow points from a crate to a crate it depends on. Dotted means an optional cargo feature. Edges were read from the crate manifests (`crates/*/Cargo.toml`, `servers/*/Cargo.toml`). Of the library crates only `tn-ckan-server` depends on `tn-mcp-remote`; `tn-ins-client` and `tn-html-crawl` do not, and the three non-CKAN binaries depend on it directly, as drawn. `tn-mcp-remote` does not depend on `tn-mcp-common`. To stay readable the diagram omits these manifest edges: `tn-ckan-server`, `tn-ins-client` and `tn-html-crawl` to `tn-mcp-security` and `tn-observability`; `tn-http` to `tn-mcp-security`; the optional edges from `tn-ckan-client` and `tn-tabular` to `tn-mcp-common` and `tn-mcp-security`; and the three non-CKAN binaries to `tn-observability`. Questions: [Q009](02-capability-architecture-and-mcp-surface.md#q009) to [Q013](02-capability-architecture-and-mcp-surface.md#q013), [Q096](09-evolution-versioning-and-extensibility.md#q096) to [Q102](09-evolution-versioning-and-extensibility.md#q102)

Observations on the shape (code-verified): the dependency direction is leaf-ward (`tn-observability` has no workspace dependencies, `crates/tn-observability/src/lib.rs:30-35`); the four server types in the three server-bearing libraries (`tn-ckan-server`, `tn-ins-client`, and two in `tn-html-crawl`) each implement `ServerHandler` by hand with the same five overridden methods (`list_tools`, `get_tool`, `discover`, `get_info`, `call_tool`) and all route calls through `tn_mcp_common::dispatch` (`crates/tn-ckan-server/src/server.rs:1689-1757`, `crates/tn-ins-client/src/server.rs:1359-1423`, `crates/tn-html-crawl/src/interieur_server.rs:1507-1587`, `crates/tn-html-crawl/src/environnement_server.rs:684-755`). The Interior binary compiles the spreadsheet and PDF parser crates through `tn-tabular` even though only the Environment half of `tn-html-crawl` reads workbooks (prior audit item CODE-27, which also records that link-time optimisation removes the unused code from the binary).

## How a request is handled

```mermaid
sequenceDiagram
  participant Cl as MCP client
  participant Ed as Remote edge
  participant Rt as rmcp service
  participant Dp as dispatch
  participant Tl as Tool handler
  participant Ht as tn-http
  participant Pt as Portal
  Cl->>Ed: POST /mcp with bearer token, HTTP mode only
  Ed->>Ed: check bearer token, then global rate limit
  Ed->>Rt: forward timed body, rmcp checks Host, Origin and body size
  Cl->>Rt: tools/call over stdio, no edge
  Rt->>Dp: call_tool name and arguments
  Dp->>Dp: refuse undeclared arguments, clamp or refuse out of range numbers
  Dp->>Tl: run under 600 s deadline, cancellation and panic guard
  Tl->>Tl: validate identifiers, resolve portal, check cache
  Tl->>Ht: GET or POST, allowlist, rate limit, retry
  Ht->>Pt: HTTP request
  Pt-->>Ht: bytes, capped at 32 MiB
  Ht-->>Tl: body
  Tl->>Tl: parse off the async workers, sanitise strings, build envelope with caveats
  Tl-->>Dp: structured result or ToolFailure
  Dp->>Dp: refuse any result over 1 MiB
  Dp-->>Rt: CallToolResult
  Rt-->>Cl: result, isError true for failures
```

Legend: dotted-head arrows are returns. In stdio mode the edge steps do not occur. Questions: [Q014](02-capability-architecture-and-mcp-surface.md#q014) to [Q020](02-capability-architecture-and-mcp-surface.md#q020), [Q074](07-workflow-orchestration-results-and-failure-semantics.md#q074) to [Q086](07-workflow-orchestration-results-and-failure-semantics.md#q086), [Q087](08-mcp-protocol-client-interoperability-and-developer-experience.md#q087) to [Q089](08-mcp-protocol-client-interoperability-and-developer-experience.md#q089), [Q140](11-security-architecture.md#q140) to [Q146](11-security-architecture.md#q146)

Entry. Over stdio, `tn_mcp_remote::run` serves the handler on standard input and output (`crates/tn-mcp-remote/src/runtime.rs:184-192`). Over HTTP it serves rmcp's `StreamableHttpService` in stateless mode: sessions off (`legacy_session_mode = false`) and plain JSON responses (`json_response = true`) at the single path `/mcp` (`crates/tn-mcp-remote/src/serve.rs:189-210`; code-verified). Any other path returns 404 except `/healthz` and `/readyz` (`crates/tn-mcp-remote/src/serve.rs:88-92`, `:405-453`). The older, deprecated HTTP+SSE transport is not implemented (documented in `docs/01-program/TRANSPORTS.md:33-37`; consistent with only the `transport-io` and `transport-streamable-http-server` rmcp features being enabled, `crates/tn-mcp-remote/Cargo.toml:26-30`). Within Streamable HTTP, answers are plain JSON; the comment at `crates/tn-mcp-remote/src/serve.rs:194-197` says rmcp falls back to an event stream when a tool emits a notification, such as progress, before its result (documented-only: that fallback is rmcp behaviour and was not exercised by this audit).

Protocol revisions. Every server pins protocol revision `2026-07-28` as preferred, a revision the code treats as having no `initialize` handshake and probes with `server/discover` (`crates/tn-mcp-common/src/identity.rs:96-135`; test-verified by `every_server_pins_the_same_protocol_version` in `tests/conformance/tests/protocol.rs`). Clients at `2024-11-05`, `2025-03-26`, `2025-06-18` and `2025-11-25` are answered at their own revision (test-verified, `tests/conformance/tests/client_simulation.rs`). The only declared capability is `tools`, with no `listChanged` (code-verified, `crates/tn-mcp-common/src/identity.rs:96`; unit test `only_the_tools_capability_is_declared`, `crates/tn-mcp-common/src/identity.rs:139`). Unadvertised methods such as `resources/list` and `prompts/list` are answered with JSON-RPC method-not-found (test-verified, `tests/conformance/tests/client_simulation.rs`, attributed by the test comment to rmcp behaviour).

Authentication and authorisation. They happen in exactly one place, the remote edge, and only in HTTP mode: `Authenticator::check` compares the `Authorization` bearer value against the configured token list in constant time across tokens; a failure returns 401 with `WWW-Authenticate: Bearer realm="mcp"` and logs the reason server-side only; then a single global token bucket is consulted, returning 429 with `Retry-After` (`crates/tn-mcp-remote/src/serve.rs:455-482`, `crates/tn-mcp-remote/src/auth.rs:176-214`; test-verified by `crates/tn-mcp-remote/tests/edge.rs`). An explicit unauthenticated "public" mode exists behind two agreeing environment variables (`crates/tn-mcp-remote/src/config.rs:138-144`, `:418-445`). They do not happen anywhere else: no tool checks who is calling, no tool differs by caller, and the token carries no identity, scope, audience or expiry. Over stdio there is no authentication at all.

Argument validation. Three layers (code-verified). First, the JSON schema generated for each tool declares the accepted arguments; `dispatch` refuses an argument the tool does not declare, naming it, and enforces numeric bounds: an integer property that has both a maximum and a default (a "count") is clamped into range and a `partial_coverage` caveat records the clamp; any other out-of-range number is refused (`crates/tn-mcp-common/src/instrument.rs:196-215`, `:486-551`; test-verified in `tests/conformance/tests/instrumentation.rs`, for example the `limit=9999` clamp case). A clamp note is attached only when the result is envelope-shaped; for `fetch` results a clamped number is applied silently (`crates/tn-mcp-common/src/instrument.rs:558-575`). Second, handlers validate identifiers before any network use: CKAN names and UUIDs through `tn-mcp-security` validators, Interior slugs against `[a-z0-9-]+`, INS years against four digits (`crates/tn-mcp-security/src/validate.rs:152-207`, `crates/tn-html-crawl/src/interieur_server.rs:1178-1195`, `crates/tn-ins-client/src/server.rs:1452-1464`). Third, filter maps accept only scalar values and refuse null (`crates/tn-mcp-common/src/filters.rs:29-90`). Free-text query, sort and field arguments to CKAN are not validated by the server, and CKAN's own validation applies; a query containing search syntax is forwarded exactly as written, and any other query is expanded into accent spellings (`crates/tn-ckan-server/src/catalog.rs:236-256`).

Tool execution. The call runs under a ten-minute deadline (`TOOL_DEADLINE`, `crates/tn-mcp-common/src/instrument.rs:139`), raced against the client's cancellation token, with panics caught and reported as an internal protocol error (`crates/tn-mcp-common/src/instrument.rs:254-266`, `:659-679`). If the request carried a progress token, a progress notification is sent every five seconds (`crates/tn-mcp-common/src/progress.rs:42-46`; test-verified by `a_long_call_reports_progress_before_its_result`). Handlers fetch through `tn-http`, parse on a blocking pool behind two process-wide slots with 30 s to obtain a slot and 30 s to run (`crates/tn-mcp-common/src/blocking.rs:47-53`), sanitise every portal string, and assemble a `ResultEnvelope`.

Response construction and bounds. Successful structured tools return `ResultEnvelope<T>` with `data`, `source` (portal, optional URL, `retrieved_at`), `caveats` and a `warnings` copy as sentences (`crates/tn-mcp-common/src/envelope.rs:302-440`). Output is bounded by per-tool windows (for example catalogue search 10 default and 50 maximum, table rows 50 and 500, PDF pages 10 and 50), by sanitiser budgets (1 MiB, 1,000 rows, 4,000 characters per text), and finally by a hard check in `dispatch` that refuses any result whose serialised size, counted over the whole result including the text mirror of structured content, exceeds 1 MiB; an oversize result is refused, never cut (`crates/tn-mcp-common/src/instrument.rs:688-738`, `:756-786`; test-verified in `tests/conformance/tests/instrumentation.rs`). Failures are tool results with `isError: true` and a JSON body of error kind, message, retryability and optional suggestion; protocol errors are reserved for an unknown tool and internal faults (`crates/tn-mcp-common/src/error.rs:106-108`, `:240-281`).

## How sources are acquired

Nothing is ingested ahead of a request. The code contains no dataset crawl, no scheduled synchronisation and no local store of portal records (verified absences below). The only work done before the first tool call is, for the CKAN family, one capability probe per portal started at process start (`crates/tn-ckan-server/src/registry.rs:732-738`); the server answers `tools/list` before any portal answers (test-verified by `servers/tn-opendata-mcp/tests/first_response.rs`, which runs the real binary behind a proxy that never answers). Everything else is fetched on demand and held, if at all, in a bounded cache.

```mermaid
flowchart LR
  subgraph boot["At process start"]
    ST["status_show probe per CKAN portal"]
    DB["capability drift baseline file"]
  end
  subgraph call["During a tool call"]
    CK["cache lookup by key"]
    FE["fetch through tn-http"]
    PA["parse: JSON, XML, HTML, XLSX, CSV, PDF"]
    SA["sanitise strings, label caveats"]
    EN["envelope, window, size check"]
  end
  PO["Portal"]
  ST --> PO
  ST --> DB
  CK -->|"hit within TTL"| EN
  CK -->|"miss or stale"| FE
  FE --> PO
  FE --> PA
  PA -->|"complete values only"| CK
  PA --> SA
  SA --> EN
```

Legend: the cache stores only complete parsed values; a failed refresh serves the previous value if it is inside the stale grace period. Metadata, DataStore rows and INS observations are not cached in the code paths read (see per-family notes). Questions: [Q021](03-source-integration-and-data-acquisition.md#q021) to [Q032](03-source-integration-and-data-acquisition.md#q032), [Q206](12-performance-architecture.md#q206) to [Q218](12-performance-architecture.md#q218)

CKAN portals (national catalogue, agriculture, transport, culture).

- Discovery: portals are compiled-in constants with dated counts and coverage (`crates/tn-ckan-server/src/profile.rs:205-270`); no portal URL can be configured at run time. At start each portal is probed with `status_show`, which yields a `Capabilities` record (DataStore installed, DCAT bulk, scheming, fluent and others) held for the life of the connection (`crates/tn-ckan-client/src/client.rs:112-117`). A portal that does not answer is rechecked on a jittered 60 s timer once its last check is older than five minutes, or when a call needs it (`crates/tn-ckan-server/src/registry.rs:74-118`, `:376-387`, `:522-539`).
- Fetch: `package_search`, `package_show`, `resource_show`, `datastore_search` through `tn-http`; `datastore_search_sql` is deliberately not offered (`crates/tn-ckan-client/src/lib.rs`, documented in `docs/04-ops-reference/ENDPOINT-REFERENCE.md`). For files, `read_tabular_resource` takes the file URL from portal metadata, checks the format hint before downloading, and downloads through a per-host client created only after the allowlist check (`crates/tn-ckan-server/src/rows.rs:387-431`, `:912-942`).
- Parse and normalise: CKAN JSON is deserialised into models that keep unknown fields; strings are cleaned, not translated; spreadsheets are parsed into typed tables by `tn-tabular` with column types inferred from data (`crates/tn-ckan-client/src/models.rs`, `crates/tn-tabular/src/table.rs:217-272`). A few families add pinned knowledge: two compiled-in TOML resource maps for culture and transport coordinates (`crates/tn-ckan-server/src/resource_map.rs:36-38`, validated against live column lists at call time), a prefix rule for climate stations (`crates/tn-ckan-server/src/climate.rs:85-93`), and subject queries for agriculture discovery (`crates/tn-ckan-server/src/agri.rs:139-205`).
- Hold: parsed spreadsheet tables in an in-memory cache keyed by resource id (and sheet), 24 h freshness plus 24 h stale grace, at most 64 entries and 256 MiB (`crates/tn-ckan-server/src/rows.rs:419-431`, `:1107-1112`; `crates/tn-cache/src/policy.rs:146-172`). Catalogue metadata and DataStore rows are not cached (documented in `docs/05-architecture/state-and-cache-policy.md`; no cache call was found in catalog.rs). PDFs are downloaded and parsed on every call with no cache (`crates/tn-ckan-server/src/rows.rs:710-794`).
- Query: portal-side only. Filters, text query, sort and field projection are sent to CKAN; the server itself filters and sorts only inside a few typed tools (climate observations, places, taxi lines), on at most the rows it just fetched.
- Refresh: time-based expiry in the cache, nothing else. Capabilities are read once per connection and not refreshed on a live client. Capability drift between runs is detected by comparing extension fingerprints with a baseline file and emitting a drift signal (`crates/tn-ckan-server/src/runtime.rs:143-202`, `crates/tn-observability/src/drift.rs:321-365`).
- Cross-portal behaviour: the bundle binary can route to any of four portals, but there is no automatic fallback between portals. A failing portal produces an error that suggests another portal; several documents and module comments say "fall back" and the code only suggests (`crates/tn-ckan-server/src/registry.rs:1017-1040`; documented-only for fallback in `README.md` and `docs/01-program/ARCHITECTURE.md:84-85`, code not found to do it). The deep-research `search` tool queries every configured portal concurrently under a 20 s budget and silently omits portals that failed or timed out, returning an empty list rather than an error if all fail (`crates/tn-ckan-server/src/server.rs:1110-1203`, `:1499-1523`).

INS statistics portal.

- Discovery: a catalogue of cubes and dimensions from a `GetStructure` POST, cached 24 h plus 12 h grace, optionally persisted to disk when `TN_INS_CACHE_DIR` names a writable directory (`crates/tn-ins-client/src/server.rs:396-425`, `:1232-1247`; `crates/tn-cache/src/policy.rs:178-183`). Dimension element trees are fetched on demand and cached in memory under a 128 MiB budget.
- Fetch: XML request bodies over POST to the portal's web service; the portal answers HTTP 200 even for failures, so each parser checks for its expected root (`crates/tn-ins-client/src/xml.rs:122-145`). DTD declarations are refused (error variant `DtdRefused`, `crates/tn-ins-client/src/error.rs`).
- Parse and normalise: observations become `f64` values with a period (`YEARS:2000` becomes annual `2000`), coordinates keyed by dimension; the indicator's attribution (sources, unit, methodology, timestamp) is mandatory and a missing attribution fails the whole call (`crates/tn-ins-client/src/observations.rs:1131-1224`, `:1155-1168`). Observations themselves are not cached in the code read; every observation call issues portal requests.
- Query: the server builds a selection of indicators, region and dimension filters, validates it against the cube's dimensions, and lets the portal compute. The server pages and sorts what comes back (`crates/tn-ins-client/src/server.rs:712-1080`).

Interior ministry site.

- Discovery: there is no API. The listing is crawled page by page, up to the page count the portal's paginator states (21 when it cannot be read) and never more than 60 pages per locale, the first time any search needs it; the index is then cached 12 h plus 12 h grace, one entry per locale (`crates/tn-html-crawl/src/interieur_server.rs:636-698`; `crates/tn-html-crawl/src/interieur.rs:128`, `:143`; `crates/tn-cache/src/policy.rs:194-199`).
- Fetch and parse: dataset pages are fetched on demand and the raw HTML is cached per locale and slug (24 h plus 24 h, 256 MiB, `crates/tn-html-crawl/src/interieur_server.rs:386-393`, `:731`); parsing uses CSS selectors on a blocking worker. Parsers fail loudly rather than return an empty result when a page's shape changes (`ShapeChanged`; zero listing rows is an error, `crates/tn-html-crawl/src/interieur.rs:472-479`).
- Administrative divisions: `get_administrative_divisions` fetches four fixed datasets and joins governorates, delegations and imadas by folded governorate name; it reports disagreements between sources and any sources that were unavailable (`crates/tn-html-crawl/src/divisions.rs:288-515`, `crates/tn-html-crawl/src/interieur_server.rs:926-985`).

Environment ministry workbooks.

- Discovery: the open-data page is fetched, every `a[href]` with an `.xlsx` or `.xls` extension is harvested, and the harvest fails if fewer than seven workbooks are found (`crates/tn-html-crawl/src/environnement.rs:126-147`, `crates/tn-html-crawl/src/harvest.rs:102-152`). The list is cached 12 h plus 12 h.
- Fetch, parse, hold, query: a workbook is downloaded on demand, parsed by `tn-tabular` into a table, cached by agency (and sheet) and windowed by `limit` and `offset` (`crates/tn-html-crawl/src/environnement_server.rs:326-386`). Selector mismatches emit a drift signal (`crates/tn-html-crawl/src/environnement_server.rs:618-639`); the Interior server does not.

Parked sources. `registre.data.gov.tn` has host-level handling (allowlist entry, retry budget of eight attempts marked "unvalidated against the live host", `crates/tn-http/src/retry.rs:40-76`) and no server; industry and municipal portals have no code. Documents that describe them describe intent, not behaviour.

Is anything stored ahead of a request? Only three things persist or run outside a call: the per-portal health state (in memory), the capability-drift baseline file, and, when configured, the INS catalogue cache directory. No portal records are copied. Per-key single-flight refresh runs in a detached task, so a cancelled caller does not cancel a cache refresh in progress (`crates/tn-cache/src/cache.rs:587-612`).

## Data model and semantics

There is no data model of the Tunisian data owned by this system. Each source family keeps its own shapes, and the server hands them to the model with light cleaning. What is shared is the response vocabulary (envelope, caveats, error kinds, document ids), not the content.

Entities and identifiers (code-verified):

| Entity | Identifier and where defined | Notes |
|---|---|---|
| Portal | `PortalId` enum: `data-gov-tn`, `agridata`, `transport`, `openculture` (`crates/tn-ckan-server/src/profile.rs:17-79`); `ins`, `interieur`, `environnement` appear as portal names in document ids | A fixed, compiled-in list; no run-time registration |
| CKAN dataset | slug (`name`) and UUID (`id`); `search`/`fetch` ids always use the UUID (`crates/tn-ckan-server/src/server.rs:1180-1190`, `:1229`) | A slug can exist on two portals; the UUID plus portal prevents cross-resolution |
| CKAN resource | UUID, validated by `validate::ckan_uuid` (`crates/tn-mcp-security/src/validate.rs:186-207`) | Cache key `tabular-{resource_id}` does not include portal or URL (`crates/tn-ckan-server/src/rows.rs:425-431`) |
| INS cube, dimension, indicator element | cube id (default `C_NSO`), dimension id, element key, all opaque strings (`crates/tn-ins-client/src/catalogue.rs`, elements.rs) | Region keys are opaque numeric strings; a five-level region tree exists in fixtures |
| Interior dataset | slug, the same for both locales (`crates/tn-html-crawl/src/interieur.rs:248-252`), accepted only as `[a-z0-9-]+` (`crates/tn-html-crawl/src/interieur_server.rs:1178-1195`) | The French and Arabic listings are indexed separately |
| Environment workbook | agency acronym derived from file name (`crates/tn-html-crawl/src/environnement.rs:51-62`) | At least seven workbooks expected |
| Document | `DocumentId{portal, kind, key}` rendered `portal:kind:key`, kinds Dataset, Resource, Sheet, Cube (`crates/tn-mcp-common/src/id.rs:81-235`) | Used only by the `search`/`fetch` pair |
| Governorate | `Governorate{french, arabic, also, catalogue spellings}`, 24 entries (`crates/tn-mcp-common/src/governorates.rs:64`) | The only cross-source reference table in the code |

What is normalised across sources, and what is not.

- Normalised: the response envelope and caveats; error kinds; paging (`limit`, `offset`, `next_offset`); document ids; text cleaning (control, bidirectional, zero-width and tag characters removed); URL forms (the provenance URL of a CKAN action has credentials, query and fragment removed by `redact_url`, `crates/tn-ckan-server/src/catalog.rs:688-691`; a resource link is re-serialised by the URL parser so unusual characters are percent-encoded, but its query string is kept, `crates/tn-ckan-server/src/catalog.rs:917-931`); comparison folding (`fold`, below).
- Not normalised: dates (passed as the portal's strings: CKAN timestamps are naive ISO text without time zone, Interior dates are `YYYY/MM/DD` text, INS periods are `YEARS:2000` style codes turned into labels), numbers (DataStore rows are returned as the portal sent them; a spreadsheet number that the XLSX reader reports as a float stays a float even when whole, so a year can be serialised as `2011.0`, `crates/tn-tabular/src/parse.rs:565-571`, `crates/tn-tabular/src/mcp.rs:166-175`), units (carried as the portal's text per reading or per indicator; there is no unit conversion or scale normalisation, although INS exposes a separate scale dimension), currencies (none handled), column names (verbatim, including trailing spaces and legacy-encoding damage), licences (the CKAN search summary carries no licence field, `crates/tn-ckan-server/src/catalog.rs:168-210`; `get_dataset_metadata` returns the portal's licence text cleaned but unmapped, `crates/tn-ckan-server/src/server.rs:930`; the models note that an absent licence means the portal recorded none, `crates/tn-ckan-client/src/models.rs:133-139`), and categories or themes (each portal's own vocabulary).
- There is no canonical cross-source schema, no record linkage and no join across datasets (verified absences below). The nearest cross-source semantics are the governorate table and the Interior division join.

Arabic and French text (code-verified, with the tests named).

- Storage and display: portal text is kept as sent. `title_ar`, `notes_ar` and similar are flat sibling fields on CKAN packages (`crates/tn-ckan-client/src/models.rs:114-122`); they are not guaranteed to be Arabic: in the recorded fixture `fixtures/ckan/data-gov-tn/package_show_harvested_2026-12-11.json` the `title_ar` value is identical to the French `title` (read with a short script at the audit commit). Legacy-encoded Arabic transliterated into Latin letters appears in some column names and is returned unchanged and unflagged. No transliteration, translation or language detection exists in the code.
- Folding for comparison only (`fold`, `crates/tn-mcp-common/src/text.rs:138-176`): trimming; lower-casing; French accent removal; the ligatures `œ` and `æ`; two CP850 control bytes (`\x82`, `\x8a`) mapped to `e` to repair spreadsheet exports; Arabic vowel marks, superscript alef and tatweel dropped; alef variants unified to bare alef; ta-marbuta to ha; alef-maqsura and hamza-on-ya to ya; hamza-on-waw to waw; Persian ya and kaf to Arabic forms; Arabic-Indic and extended digits to ASCII. The folded form is never displayed. Test-verified by the doctests on `fold`, which include Arabic hamza, vowel-mark, tatweel and digit cases.
- Where folding is applied: column-name matching (`crates/tn-ckan-server/src/columns.rs:129-134`), name filters in places, climate, taxi and INS search, Interior and Environment search, governorate matching. It is not applied to the free-text query sent to CKAN: instead a table of accented catalogue words (154 quoted entries in `CATALOGUE_SPELLINGS`, counted at the audit commit) is expanded into spelling variants (`crates/tn-mcp-common/src/text.rs:381-527`, `crates/tn-ckan-server/src/catalog.rs:236-256`) and CKAN's own Solr analysis does the rest. A query containing Solr syntax characters is sent exactly as written; the function's comment says this is intended (`crates/tn-ckan-server/src/catalog.rs:236-251`).
- Language of queries: the server instructions tell the model to translate English queries to French or Arabic before searching and quote counts measured on 2026-12-11 as evidence (`crates/tn-ckan-server/src/server.rs:37-40`); the server does not translate. The Interior server searches the Arabic listing only when the query contains Arabic-script characters (`crates/tn-html-crawl/src/interieur_server.rs:787`, `:1366-1370`), and reads a dataset's Arabic page only when the French page is a placeholder with no tables or files (`crates/tn-html-crawl/src/interieur_server.rs:1210-1232`).
- Governorate matching (`crates/tn-mcp-common/src/governorates.rs:128-160`): `governorate(name)` returns the entry for any French, Arabic or listed Latin spelling, matched folded and without spaces, hyphens, apostrophes, the Arabic article or a leading `ولاية`; `same_place` matches two names as the same place when both are governorates, else falls back to folded substring containment. Test-verified by `every_name_finds_its_own_governorate_and_no_other` and `a_name_matches_across_scripts_spellings_and_articles`. The catalogue filter `spatial_geoName` is exact-match, so the search tool sends an OR of the French, Arabic and the publisher's own spelling (`crates/tn-ckan-server/src/catalog.rs:377-388`).

Administrative geography (code-verified, with the stated limitation). Three representations coexist and are not unified. (1) The governorate table of 24 entries above. (2) The Interior division join: governorates (24 expected), delegations (listed and counted from two datasets, and the tool reports the disagreement rather than choosing), and imadas as counts per governorate, with names only from an Arabic page; capital coordinates are parsed from the source with a decimal comma accepted (`crates/tn-html-crawl/src/divisions.rs:288-515`, `:635-705`). (3) The INS region dimension, a tree whose keys are opaque (no code maps INS region keys to the governorate table). There is no versioning or validity period for any administrative unit, and no delegation-level gazetteer in the CKAN tools: place filtering for taxi, culture and transport is by folded text or by a coordinate radius with a haversine distance (`crates/tn-ckan-server/src/places.rs:228-234`, `:554-560`), and coordinates outside a Tunisia bounding box are dropped with a debug log (`crates/tn-ckan-server/src/places.rs:320-378`).

Numbers, dates and units (code-verified). Climate observations parse the value as `f64` after replacing a comma with a point and reject non-finite numbers; the unit defaults to the text `unknown` when missing; date bounds are four accepted shapes (year, year-month, date, date-time) compared as text (`crates/tn-ckan-server/src/climate.rs:339-392`, `:581-646`). Monument coordinates may be degrees-minutes-seconds and are parsed (`crates/tn-ckan-server/src/places.rs:239-305`). Spreadsheet date cells become ISO text; no time zone or day-month ordering normalisation exists (`crates/tn-tabular/src/parse.rs:618-646`). INS values are `f64` only if finite, with the raw text kept (`crates/tn-ins-client/src/observations.rs:109-161`, `:314-318`); only annual periods have been observed, and the monthly form is parsed but never seen in fixtures (`crates/tn-ins-client/src/observations.rs:78-81`). Unknown: how any of this behaves on live portal data newer than the fixtures.

Questions: [Q033](04-canonical-data-model-and-semantic-interoperability.md#q033) to [Q043](04-canonical-data-model-and-semantic-interoperability.md#q043), [Q060](06-data-representation-query-model-and-analytical-execution.md#q060) to [Q063](06-data-representation-query-model-and-analytical-execution.md#q063), [Q239](04-canonical-data-model-and-semantic-interoperability.md#q239) to [Q246](04-canonical-data-model-and-semantic-interoperability.md#q246), [Q251](04-canonical-data-model-and-semantic-interoperability.md#q251)

## Results, failures, provenance and freshness

The envelope. Structured tools return `ResultEnvelope<T>` carrying `data`, `source` (`Provenance`: portal name, optional redacted URL, `retrieved_at` as RFC 3339 UTC), `caveats` (a tagged list) and `warnings` (the same caveats as sentences) (`crates/tn-mcp-common/src/envelope.rs:264-317`, `:302-440`; test-verified by `every_record_is_cited_by_a_url_that_names_it` (`crates/tn-ckan-server/src/server.rs:2330`), and by the lexical check `no_server_builds_its_own_provenance` (`tests/conformance/tests/provenance.rs:146`), which checks source text, not behaviour). The `search` and `fetch` tools are the exception: they return the deep-research shapes `{results:[{id,title,text,url}]}` and `{id,title,text,url,metadata}`, with provenance in `metadata` for `fetch` and none for `search` hits (`crates/tn-mcp-common/src/discovery.rs:52-167`). Server-level answers such as `list_portals` use `for_server`, which carries no upstream URL.

Caveat vocabulary (six, code-verified at `crates/tn-mcp-common/src/envelope.rs:23-78`): `stale` (age in seconds), `truncated` (returned and limit), `uncertain_header` (spreadsheet header guessed), `partial_coverage` (free-text detail), `plaintext_transport` (host), `portal_sourced_text` (the free text came from a portal and is untrusted). `partial_coverage` is also used for events that are not coverage, such as a clamped limit (`crates/tn-mcp-common/src/instrument.rs:578-585`).

Error taxonomy. Nine kinds (code-verified at `crates/tn-mcp-common/src/error.rs:66-98`): `unknown_tool`, `internal` (these two are protocol errors), `invalid_arguments`, `portal_unavailable` (the only kind retryable by default), `not_found`, `unsupported_resource`, `host_not_allowed`, `budget_exceeded`, `upstream_rejected`. A failure is a tool result with `isError: true`, a text body of `{error, message, retryable, suggestion?}`, and the same content under the metadata key `tn-gov-data/error`, with no `structuredContent` (documented in `docs/01-program/COMPATIBILITY.md:95-120`; test-verified in `tests/conformance/tests/protocol.rs` and instrumentation.rs). Failure messages are passed through the sanitiser and capped at 4,000 characters (`crates/tn-mcp-common/src/error.rs:244-247`), so portal text quoted in an error is cleaned. HTTP-level failures map as: transport, 5xx and rate-limited to `portal_unavailable`; 404 to `not_found`; other 4xx, firewall block pages, certificate and pin failures, malformed JSON to `upstream_rejected`; allowlist, port, address, redirect and plaintext refusals to `host_not_allowed`; oversize body to `budget_exceeded`; a URL without a host or a client that cannot be built to `internal` (`crates/tn-http/src/mcp.rs:50-151`). A deadline overrun is reported as `portal_unavailable` even if the tool, not the portal, was slow (`crates/tn-mcp-common/src/instrument.rs:639-652`).

Paging and truncation. A `Window::new(default, max)` per tool; `limit` is clamped silently into range (with a caveat only when `dispatch` clamps, see above); `next_offset` is present only when more remains; an offset at or beyond the end is an `invalid_arguments` error in `page`-based tools and an empty page in `query_tabular_dataset` and `read_tabular_resource` (`crates/tn-mcp-common/src/window.rs:60-68`, `:234-240`; `crates/tn-ckan-server/src/rows.rs`, where `check_offset` is not called). A `truncated` caveat is added only when something was dropped (`crates/tn-mcp-common/src/envelope.rs:185-194`, `:231-241`). The Environment `fetch` renders only the first page of the read tool (its default 50 rows) and drops `next_offset`, so it gives no signal that more rows remain; it does pass the read tool's caveats into its metadata (`crates/tn-html-crawl/src/environnement_server.rs:546-583`).

Partial results (code-verified, by tool).

- `list_portals` degrades: portals that are connecting, unavailable or refused are listed with reasons and a `partial_coverage` caveat; it never fails (`crates/tn-ckan-server/src/server.rs:650-742`).
- `search` (CKAN deep search) omits portals that failed or timed out, logs at info level only, and returns an empty list if all fail, without an error or caveat (`crates/tn-ckan-server/src/server.rs:1163-1175`). The `SearchHits` type has no caveat field (`crates/tn-mcp-common/src/discovery.rs:76-80`).
- `get_resource_schema` turns a failing `datastore_search` into an empty field list with a caveat (`crates/tn-ckan-server/src/server.rs:1013-1018`, `:1041-1047`).
- `list_climate_stations` lists a station whose vocabulary request failed with empty measurements and names it in a `partial_coverage` caveat, discarding the error (`crates/tn-ckan-server/src/climate.rs:532-552`).
- `get_administrative_divisions` degrades when some of four source datasets fail, but a changed page shape in a source that did answer fails the whole call (`crates/tn-html-crawl/src/divisions.rs:289-298`).
- Caches never store a partial value (`crates/tn-cache/src/cache.rs:21-34`).

Provenance a caller receives. Portal name; the URL of the portal action or page the data came from (credentials and query removed by `redact_url`, `crates/tn-mcp-security/src/redact.rs:98-110`); `retrieved_at`; for INS, per-indicator attribution (sources, unit, methodology, comment, timestamp) and the oldest age among the catalogue cache and the dimension-element cache, which also supplies the labels (`crates/tn-ins-client/src/server.rs:912-934`, `:1295-1301`); for the national catalogue, a harvest caveat naming the original publisher host when a record is a harvested copy (`harvested_from` and `harvest_caveat`, `crates/tn-ckan-server/src/catalog.rs:990-1161`; test-verified by `a_harvested_copy_says_where_its_original_is`, `crates/tn-ckan-server/src/server.rs:2215`, and `a_harvested_dataset_names_its_original`, `crates/tn-ckan-server/src/catalog.rs:1769`). A caller does not receive: a licence in search results or for INS, Interior or Environment data, any structured statement of reuse conditions, the portal's own last-update time as freshness (CKAN `metadata_modified` is passed through as `last_modified` and is a metadata date, `crates/tn-ckan-client/src/models.rs:123-132`), a checksum of the fetched file, or a version of the source.

Freshness. A fresh fetch stamps `retrieved_at` with the time of the call. When data comes from a cache after a failed refresh, `retrieved_at` is back-dated by the cache age and a `stale` caveat is added (`crates/tn-mcp-common/src/envelope.rs:389-406`; test-verified by the unit test `a_stale_value_dates_itself_from_the_fetch_and_not_from_the_answer`, `crates/tn-mcp-common/src/envelope.rs:645`; `tests/conformance/tests/cache_freshness.rs` is a lexical ledger that each cache call site contains `stale_age()`, not a behavioural test). When data comes from a cache entry that is still inside its freshness window (up to 24 hours for parsed files, 12 hours for crawl indexes), the freshness value is `Fresh`, whose `stale_age()` is `None` (`crates/tn-cache/src/entry.rs:46-51`), so the envelope is built as a fresh fetch: `retrieved_at` shows the call time and no caveat marks the cached age (code-verified; whether callers can detect this is unknown). The generic `search` of the Interior and Environment servers cannot report staleness and says so in a comment (`crates/tn-html-crawl/src/interieur_server.rs:451-461`).

Questions: [Q044](05-data-quality-provenance-temporal-semantics-and-usage-rights.md#q044) to [Q059](05-data-quality-provenance-temporal-semantics-and-usage-rights.md#q059), [Q078](07-workflow-orchestration-results-and-failure-semantics.md#q078) to [Q086](07-workflow-orchestration-results-and-failure-semantics.md#q086), [Q225](12-performance-architecture.md#q225) to [Q230](12-performance-architecture.md#q230), [Q249](05-data-quality-provenance-temporal-semantics-and-usage-rights.md#q249), [Q250](05-data-quality-provenance-temporal-semantics-and-usage-rights.md#q250)

## Identity, entitlements and usage accounting

What exists (code-verified):

- One shared secret scheme on the remote edge. Tokens come from `TN_MCP_TOKEN` (comma-separated list) or a file named by `TN_MCP_TOKEN_FILE` (comma- or line-separated; setting both is refused); each token must be at least 32 bytes with at least 8 distinct characters; they are read once at start-up, so changing them needs a restart (`crates/tn-mcp-remote/src/config.rs:310-392`, `crates/tn-mcp-remote/src/auth.rs:110-215`). A token identifies no person, customer or client: the edge records no subject and attaches none to a call.
- A public, unauthenticated mode behind `TN_MCP_AUTH=public` plus `TN_MCP_PUBLIC_ACK=yes-serve-unauthenticated` (`crates/tn-mcp-remote/src/config.rs:138-144`).
- One global rate limiter for the whole HTTP edge (default 10 requests per second, burst 20, changeable with `TN_MCP_RPS` and `TN_MCP_BURST`), shared by all callers; a fixed 512-connection cap; a 4 MiB default body cap (`TN_MCP_MAX_BODY_BYTES`) (`crates/tn-mcp-remote/src/serve.rs:222-225`, `crates/tn-mcp-remote/src/config.rs:210`, `:253-257`).
- Per-call correlation identifiers of the form process id and sequence (`crates/tn-observability/src/correlation.rs:46-50`), and in-process per-tool counters and latency buckets (`crates/tn-observability/src/metrics.rs:31`). These are operational telemetry, not usage records: they are not tied to a caller and are not persisted.
- Upstream traffic is anonymous: the portals are public and keyless, and the edge's token is never forwarded (`Authenticator::check` returns only a pass or a failure reason, `crates/tn-mcp-remote/src/auth.rs:176-214`, and the request handed on to rmcp is not given any caller value, `crates/tn-mcp-remote/src/serve.rs:476-482`; no forwarding code was found).

What does not exist: customer or account records, tenants, subscriptions or plans, entitlements, per-caller quotas, metering or usage records, billing, per-user keys, OAuth or OpenID Connect, roles or permissions. The code's own comments state the boundary: the library lists per-client rate limiting, OAuth 2.1 and multi-tenancy as out of scope (`crates/tn-mcp-remote/src/lib.rs:56-65`) and the auth module says that if the service ever serves per-user data that is the point to reconsider shared tokens (`crates/tn-mcp-remote/src/auth.rs:16-26`). The verified-absences table below records the searches.

Protocol-level position. The MCP authorization framework is not implemented: the 401 carries no resource-metadata parameter and no `/.well-known/oauth-protected-resource` document is served (any path other than `/mcp`, `/healthz`, `/readyz` returns 404) (`crates/tn-mcp-remote/src/serve.rs:421-453`, `:504`). Inference: a client that supports only the MCP OAuth flow cannot obtain a token from this server.

Questions: [Q103](10-commercial-access-entitlements-and-usage-accounting.md#q103) to [Q111](10-commercial-access-entitlements-and-usage-accounting.md#q111), [Q117](11-security-architecture.md#q117) to [Q133](11-security-architecture.md#q133)

## Security controls in place

Each control, where it lives, and the test or check that guards it. "Guard" names the test when one was found; absence of a guard is stated.

| Control | Where it lives | Guard | Evidence |
|---|---|---|---|
| Read-only by construction: every tool is annotated read-only, idempotent, non-destructive and open-world; no code builds a write request to a portal; the Interior portal's rating endpoint, a GET that writes, is never built | tool attributes in each server file; `crates/tn-html-crawl/src/interieur.rs:76-79` | `no_code_in_this_family_can_write_to_a_portal` (`tests/conformance/tests/read_only.rs:119`); `every_tool_is_annotated_read_only_and_titled` (`tests/conformance/tests/protocol.rs`) | test-verified |
| Outbound host and port allowlist (9 API hosts, 8 resource-download hosts; the bare agriculture host is denied) | `crates/tn-http/src/allowlist.rs:65-126`, check at `:249-277` | `a_non_default_port_is_refused` (`crates/tn-http/src/allowlist.rs:377`); `crates/tn-http/tests/redirect_allowlist.rs` | test-verified |
| Redirect policy: at most 5 hops, each hop re-checked against the allowlist and for downgrade to plaintext before the request is sent | `crates/tn-http/src/tls.rs:495-538` | `crates/tn-http/tests/redirect_allowlist.rs` | test-verified. A chain longer than 5 hops, and any 3xx that is not followed, is returned as a successful body without an error: the policy calls `attempt.stop()` at the cap (`crates/tn-http/src/tls.rs:495-498`) and only 429, 4xx and 5xx statuses become errors; this audit reproduced it with a scratch loopback server, recorded as [CR-037](code-review.md#cr-037) |
| Public-address resolution: for allowlisted names, loopback, private, link-local, NAT64 and similar addresses are dropped; not covered for non-allowlisted names, IP literals or behind an HTTP proxy | `crates/tn-http/src/resolve.rs:53-205` (non-coverage documented at `:17-27`) | `a_permitted_name_that_resolves_to_loopback_is_never_contacted` (`crates/tn-http/tests/redirect_allowlist.rs:300`); unit tests in `crates/tn-http/src/resolve.rs:218-325` | test-verified for the covered cases |
| TLS: platform verification; a pinned Sectigo intermediate merged with platform roots for one host family; a vendored TunTrust anchor with one name-constraint subtree removed for another; pin expiry checked at client build; never disabled | `crates/tn-http/src/tls.rs:106-144`, `:276-305`, `:372-407`, `:551-557` | `crates/tn-http/tests/tuntrust_chain.rs`; `tests/conformance/tests/pinned_intermediate.rs`; weekly `scripts/check-pinned-intermediate.sh` in `security-scan.yml` | test-verified |
| Plaintext handling: two hosts are plaintext; every result carries a `plaintext_transport` caveat; `TN_REFUSE_PLAINTEXT=1` (exact value) refuses them | `crates/tn-http/src/client.rs:57-105`, `:416-424`; `crates/tn-ckan-server/src/registry.rs:716-731` | `exactly_one_portal_is_plaintext` (`crates/tn-ckan-server/src/profile.rs:360`); `a_refused_plaintext_portal_is_never_checked_and_says_why` (`crates/tn-ckan-server/src/registry.rs:1794`); `crates/tn-http/tests/plaintext_refusal.rs`; `a_plaintext_portal_adds_its_caveat_to_every_result` (`crates/tn-ckan-server/src/rows.rs:1380`) | test-verified |
| Response body cap 32 MiB (Content-Length pre-check and per-chunk) | `crates/tn-http/src/client.rs:32`, `:617-641` | `crates/tn-http` observer and client tests | code-verified; test-verified in part |
| Portal text sanitiser: removes control, bidirectional override, zero-width, tag and other default-ignorable characters except ZWNJ, ZWJ, LRM, RLM and ALM (kept for Arabic and French); caps text at 4,000 characters; walks JSON to depth 32 | `crates/tn-mcp-security/src/budget.rs:144-174`, `crates/tn-mcp-security/src/hidden.rs:54-186`, `crates/tn-mcp-security/src/sanitise.rs` | `exactly_the_default_ignorables_are_removed_but_five`, `unicode_tag_smuggling_is_stripped`; hostile-portal sweep `tests/conformance/tests/sanitisation_behaviour.rs`, sanitisation_behaviour_others.rs; lexical ledger `tests/conformance/tests/sanitisation.rs` | test-verified. The five kept characters are a documented accepted steganography risk (hidden.rs:62-70). No prompt-injection detector exists by design |
| Untrusted-content labelling: `portal_sourced_text` caveat on results that carry portal text; server instructions tell the model to treat free text as untrusted | `crates/tn-ckan-server/src/server.rs:1531-1540`, `:24-44` | sanitisation suites above. `search` hits carry no caveat field | test-verified; gap noted |
| Identifier and link hardening: CKAN names and UUIDs validated; Interior slugs `[a-z0-9-]+`; citation URL segments percent-encoded | `crates/tn-mcp-security/src/validate.rs:152-207`; `crates/tn-html-crawl/src/interieur_server.rs:1178-1195` | `a_citation_cannot_be_steered_by_its_identifier` (`crates/tn-ckan-server/src/server.rs`); slug tests including `../etc/passwd` (interieur_server.rs:1844-1858) | test-verified. `InterieurClient::dataset_page_in` interpolates a slug unescaped and relies on callers (`crates/tn-html-crawl/src/interieur.rs:908-913`) |
| Argument policing and clamping | `crates/tn-mcp-common/src/instrument.rs:196-215`, `:486-551` | `tests/conformance/tests/instrumentation.rs` | test-verified |
| Response budget 1 MiB hard refusal; deadline 600 s; panic containment; cancellation | `crates/tn-mcp-common/src/instrument.rs:139`, `:254-286`, `:688-738` | `tests/conformance/tests/instrumentation.rs` (budget, deadline, cancellation, panic that leaves the connection usable) | test-verified |
| Parser limits (defaults): input 64 MiB, expanded 256 MiB, ratio 200, 100,000 rows, 512 columns, 32 KiB per cell, 5,000,000 cells; XLSX archive and style-multiplication checks; PDF raw-byte cost guard before parsing; parse slots (2) and deadline (30 s) | `crates/tn-tabular/src/limits.rs:51-74`, `crates/tn-tabular/src/parse.rs:107-171`, `crates/tn-tabular/src/pdf_guard.rs`, `crates/tn-mcp-common/src/blocking.rs:47-53` | `tn-tabular` unit and integration tests; six fuzz targets in `fuzz/fuzz_targets` (weekly in `fuzz.yml`, not run by this audit) | test-verified in part; fuzzing documented-only here |
| XML hardening: DTD declarations refused | `crates/tn-ins-client/src/error.rs:39`, parsers in `crates/tn-ins-client/src/xml.rs` | fuzz target `ins_xml`; unit tests | code-verified |
| Remote edge: constant-time bearer check, fail-closed empty list, minimum token strength, one 401 for all failures, Host and Origin enforcement, global rate limit, 4 MiB body cap, 512 connections, slow-header, slow-body and slow-write timeouts | `crates/tn-mcp-remote/src/auth.rs:110-215`, `crates/tn-mcp-remote/src/serve.rs:222-305`, `:405-483`, `crates/tn-mcp-remote/src/slow.rs` | `crates/tn-mcp-remote/tests/edge.rs` (for example `a_wrong_token_is_refused_exactly_like_a_missing_one`, `the_rate_limit_returns_429_with_retry_after`, `an_unauthenticated_flood_does_not_consume_the_quota`, `an_origin_nobody_listed_is_refused_with_403`, `a_connection_past_the_limit_is_closed_at_once`) | test-verified. No test found for graceful drain on SIGTERM |
| Probe detail withheld from anonymous callers | `crates/tn-mcp-remote/src/serve.rs:411-444` | `an_anonymous_readiness_probe_gets_status_only` (`crates/tn-mcp-remote/tests/edge.rs:270`) | test-verified |
| Log hygiene: stderr only; rmcp held at INFO unless `TN_LOG_UNTRUSTED=1`; URLs redacted | `crates/tn-observability/src/logging.rs:40-49`, `crates/tn-mcp-security/src/redact.rs:98-110` | `debug_logging_does_not_write_rmcp_payloads` (`crates/tn-observability/src/logging.rs:253`) | test-verified |
| Dependency and supply-chain policy: cargo-deny (advisories, bans, licences, sources), weekly cargo-audit, lockfile floors for fixed advisories, SBOM and provenance attestation on release, SHA-256 checksums for release archives | `deny.toml`, `.github/workflows/security-scan.yml`, `.github/workflows/release.yml`, `scripts/package-release.sh`, `tests/conformance/tests/security_floors.rs`, `tests/conformance/tests/sbom.rs` | security_floors.rs; in the audit's own run, `cargo deny check` reported advisories FAILED (yanked `serde`, `serde_core`, `serde_derive` 1.0.229 in `Cargo.lock`) with bans, licences and sources passing; `cargo audit` reported yanked warnings only | test-verified for floors; scan results from the audit run |

Statement of what is not controlled: no per-caller limits, no allow or deny list of tools per caller, no detection of personal data (the code and docs searched contain no personal-data handling), no check of fetched data against a checksum or signature (checksums exist only for release archives, `scripts/package-release.sh`), and no audit log of tool calls.

Questions: [Q112](11-security-architecture.md#q112) to [Q116](11-security-architecture.md#q116), [Q134](11-security-architecture.md#q134) to [Q146](11-security-architecture.md#q146), [Q154](11-security-architecture.md#q154) to [Q157](11-security-architecture.md#q157), [Q163](11-security-architecture.md#q163) to [Q167](11-security-architecture.md#q167)

## Performance-relevant mechanisms

Mechanisms only. No latency or throughput figure is claimed; none was measured by this audit.

Timeouts and deadlines (code-verified):

- Outbound HTTP: connect 10 s, whole request 60 s, except the INS host at 180 s (`crates/tn-http/src/client.rs:110-125`, `crates/tn-http/src/rate.rs:241-251`, `crates/tn-http/src/tls.rs:543`).
- Tool call deadline 600 s (`crates/tn-mcp-common/src/instrument.rs:139`); parse slot wait 30 s and parse run 30 s (`crates/tn-mcp-common/src/blocking.rs:47-53`); a parse that overruns keeps its thread and slot until it ends (`crates/tn-mcp-common/src/blocking.rs:130-134`, admitted in `docs/04-ops-reference/KNOWN-LIMITATIONS.md:243-247`).
- Registry: first check wait 10 s, recheck wait 3 s, check budget 10 min, recheck every 5 min, stopped-answering after 3 abandoned requests (`crates/tn-ckan-server/src/registry.rs:74-118`); `list_portals` waits up to 3 s (`crates/tn-ckan-server/src/server.rs:1469`); deep `search` budget 20 s (`:1477`).
- Remote edge: one 10 s constant bounds a silent new connection, the arrival of request headers and a stalled body (`SLOW_CLIENT_TIMEOUT`, `crates/tn-mcp-remote/src/config.rs:212-216`); the drain window defaults to 20 s and can be changed with `TN_MCP_DRAIN_SECONDS` (`:382-386`).

Retry and backoff: default five attempts, 250 ms initial, 8 s maximum backoff with full jitter, a server-sent retry-after honoured up to 30 s; only transport errors, 5xx and 429 are retried; policy refusals are not; the registry's own host has eight attempts and 20 s, marked unvalidated (`crates/tn-http/src/retry.rs:40-76`, `:118-134`; `crates/tn-http/src/client.rs:445-453`). Documented constants cite the portal behaviour that motivated them in code comments (for example registre answering 502 about ten times in a row, `crates/tn-http/src/retry.rs:7`); that behaviour was not re-observed by this audit.

Rate limiting. Outbound: a process-wide token bucket per host, shared by every client for that host, with the first builder's quota winning; defaults 5 requests per second and burst 10; national catalogue 10 per second and burst 20; INS 2 per second and burst 3; every attempt including retries waits for a token with 50 ms jitter (`crates/tn-http/src/client.rs:128-165`, `:432-434`; `crates/tn-http/src/rate.rs:189-349`). The per-host numbers carry a `RateEvidence` record saying how each was obtained; a manual live ladder test measures latency against concurrency and halts at the first refusal (`crates/tn-http/tests/portal_characterisation.rs`, recorded in `fixtures/portals/characterisation-2026-08-06.json` and `characterisation-2026-08-15.json`; the workflow is deliberately not scheduled, `.github/workflows/portal-characterisation.yml`). Inbound: one global limiter for the whole remote edge (see identity section).

Caches (code-verified; all in `crates/tn-cache` and the call sites named):

| Cache | Key | Freshness | Bound | Persistence |
|---|---|---|---|---|
| Parsed CKAN spreadsheets | `tabular-{resource_id}` or `tabular-{resource_id}-sheet-{hash}` (`crates/tn-ckan-server/src/rows.rs:425-431`) | 24 h plus 24 h stale grace (`crates/tn-cache/src/policy.rs:146-157`) | 64 entries, 256 MiB | memory |
| INS catalogue | `ins-catalogue` | 24 h plus 12 h (policy.rs:178-183) | 256 entries default | memory, or disk when `TN_INS_CACHE_DIR` is set and lockable |
| INS dimension elements | `ins-dim-{cube}-{dimension}` | 24 h plus 12 h | 128 MiB byte budget | memory |
| Interior listing index | `interieur-index`, `interieur-index-ar` | 12 h plus 12 h (policy.rs:194-199) | 256 entries default | memory |
| Interior raw dataset pages | `interieur-fr-{slug}` and `interieur-ar-{slug}` (`crates/tn-html-crawl/src/interieur_server.rs:731`) | 24 h plus 24 h | 256 MiB | memory |
| Environment workbook list and parsed workbooks | `env-workbooks`, `env-{agency}[-sheet-{hash}]` | 12 h plus 12 h list; 24 h plus 24 h tables | 256 MiB | memory |

Cache behaviour: per-key single-flight refresh, so concurrent callers of one key trigger one fetch; the refresh runs in a detached task and is not cancelled with the caller; a stale value inside the grace period is served when the refresh fails; a failed disk write is logged and swallowed (`crates/tn-cache/src/cache.rs:540-624`). An `invalidate` method exists (`crates/tn-cache/src/cache.rs:272-279`), but no code outside the `tn-cache` tests calls it, so no server invalidates an entry explicitly. Not cached in the code read: CKAN metadata, DataStore rows, PDFs, INS observations.

Response budgets and AI-context efficiency: windows per tool, a 1 MiB hard limit, 4,000-character text cap, and a guard that the window cannot exceed the sanitiser's row budget (test at `crates/tn-ckan-server/src/rows.rs:1604`). The deep `search` returns the default 10-item catalogue window per portal, concatenated portal by portal, with no total, no offset and no ranking across portals (`crates/tn-ckan-server/src/server.rs:1130-1202`). Tool lists are served as a single complete page with `ttlMs` 300000 and public cache scope for 2026-07-28 clients (`crates/tn-mcp-common/src/surface.rs:53-88`).

Concurrency and blocking work. Portal work is async on a multi-thread tokio runtime (`crates/tn-ckan-server/src/runtime.rs:116-124`). CPU-bound parsing (spreadsheets, PDFs, HTML, XML) runs on the blocking pool through `off_the_workers`, limited to two permits process-wide. Fan-out exists in the deep `search` (one job per portal, `join_all`), in `list_climate_stations` (one request per station, bounded only by the outbound limiter) and in the taxi and agriculture discovery tools that issue many requests sequentially or concurrently; there is no cap on concurrent tool calls beyond the remote edge's global rate and connection limits. The notification write for progress is awaited inside the select arm, so while it is being written the call, deadline and cancellation are not polled (`crates/tn-mcp-common/src/instrument.rs:269-273`).

Questions: [Q175](12-performance-architecture.md#q175) to [Q238](12-performance-architecture.md#q238), [Q252](12-performance-architecture.md#q252)

## Tests and observability

Baseline. The single full-workspace run recorded for this audit passed: `cargo test --workspace --all-targets` reported 1,289 passed, 0 failed, 0 ignored (summed from the `test result` lines of `logs/test_all.log`); doc tests exit 0; clippy with all features and warnings denied exit 0; `cargo fmt --check` exit 0; `scripts/check-docs.sh` exit 0. Live suites gated by `live-tests` and the weekly drift workflow were not run.

What is tested where:

- Unit tests live beside the code in most crates; the largest are in `crates/tn-ckan-server/src/server.rs` (tool surface, instructions, `list_portals`, `search` concurrency and abandonment, citations), `crates/tn-ckan-server/src/registry.rs` (paused-clock tests with a scripted connector), `crates/tn-ckan-server/src/catalog.rs`, rows.rs and columns.rs, plus `crates/tn-ckan-server/tests/column_properties.rs` (a recorded corpus of 807 resources).
- `crates/tn-http/tests`: redirect and address policy, TunTrust chain, observer behaviour, firewall block pages, plaintext refusal and rate evidence offline; live TLS and portal characterisation suites gated.
- The DataStore rows path of `query_tabular_dataset` is exercised offline with a scripted `datastore_search` answer inside `every_record_is_cited_by_a_url_that_names_it` (`crates/tn-ckan-server/src/server.rs:2330`, rows part at about `:2463-2508`).
- `crates/tn-mcp-remote/tests/edge.rs` and unknown_tools.rs: the remote edge over real sockets.
- `servers/tn-opendata-mcp/tests/first_response.rs`: the real binary answers `tools/list` within 5 s with 20 tools while every portal is blackholed, and exits when standard input closes.
- `tests/conformance` (36 test files): protocol and client simulation at five revisions, tool-surface goldens, read-only, sanitisation (behavioural and lexical), provenance, cache freshness, paging, routing, the one-implementation rule, instrumentation, remote lifecycle over HTTP, release-script behaviour, workflow hygiene, CI parity, security floors, and prose guards that compare documented counts and dated figures to the tree.
- Fuzz targets (6) over INS XML, Interior HTML, PDF text, CSV, XLS and XLSX.
- Not covered by an offline test (as found): `read_tabular` and `read_pdf` end to end, `search` with zero answering portals, `get_resource_schema` with a failing DataStore, `fetch` of a resource id, graceful drain on SIGTERM, concurrent baseline writes from two processes.
- Fixtures: recorded portal bytes under `fixtures/ckan`, `fixtures/ins`, `fixtures/xlsx`, `fixtures/portals`. Hostile variants are produced by poisoning recorded strings.

Logging (code-verified): structured `tracing` to standard error, JSON when stderr is not a terminal unless `TN_LOG_FORMAT` chooses (`crates/tn-observability/src/logging.rs:64-95`), `RUST_LOG` honoured (an unparsable value silently falls back to `info`), per-call span `tool_call{server, tool, call_id}` (`crates/tn-observability/src/logging.rs:110`, `crates/tn-observability/src/correlation.rs:62-69`). No `tracing` call exists in catalog.rs, rows.rs, columns.rs or resource_map.rs.

Metrics (code-verified): in-process only, per tool call counts, total and maximum microseconds, latency buckets of 10, 50, 250, 1,000, 5,000, 30,000 ms and overflow, plus cache hit, miss, stale-served and incomplete-refresh counters and upstream retry and failure counters (`crates/tn-observability/src/metrics.rs:31-137`). They are logged at stdio exit and at remote drain and exposed in `/readyz` to authorised callers. There is no Prometheus endpoint and no trace exporter (documented in `docs/04-ops-reference/OBSERVABILITY.md`). Unknown tool names fold into one `<unknown>` bucket so a caller cannot grow the map (`crates/tn-observability/src/metrics.rs:232-244`).

Drift detection: capability fingerprints per CKAN portal compared with a baseline file (`crates/tn-ckan-server/src/runtime.rs:143-202`); the Environment server emits a selector-mismatch drift signal and the Interior server does not (`crates/tn-html-crawl/src/environnement_server.rs:618-639`); a weekly workflow runs live suites and a state machine that opens, updates or closes a tracking issue (`.github/workflows/portal-drift.yml`, `tests/conformance/src/drift.rs`; state machine test-verified in `tests/conformance/tests/drift_report.rs`).

Questions: [Q168](11-security-architecture.md#q168) to [Q174](11-security-architecture.md#q174), [Q231](12-performance-architecture.md#q231) to [Q238](12-performance-architecture.md#q238), [Q087](08-mcp-protocol-client-interoperability-and-developer-experience.md#q087) to [Q095](08-mcp-protocol-client-interoperability-and-developer-experience.md#q095)

## Coupling, duplication and undocumented contracts

Concentration (code-verified):

- One 2,797-line file holds the CKAN tool registrations, deep search, fetch and about 1,000 lines of tests (`crates/tn-ckan-server/src/server.rs`); the registry is 1,870 lines. Four server types each hand-write the same five `ServerHandler` methods.
- All outbound policy is concentrated in `tn-http`; all response shaping in `tn-mcp-common`. A change in either reaches every binary.
- The 20 CKAN tools are one router filtered by `PORTAL_TOOLS`, whose nine portal-tied entries are written by hand beside the tool macros. The test `every_fixed_portal_is_asked_for_through_pinned` reads the source text with `include_str!` and asserts a hard-coded count of nine `registry.pinned(PortalId::` calls and no `registry.client(PortalId::` call (`crates/tn-ckan-server/src/server.rs:2113-2138`); it does not compare against `PORTAL_TOOLS` itself. The per-binary surfaces are pinned separately by the single-portal golden file.

Repetition of facts:

- Measured portal figures (coverage percentages, row counts, organisation counts) are written by hand in tool descriptions, server instructions, the profile and the README rather than computed from the profile (`crates/tn-ckan-server/src/server.rs:29-34`, `:416-418`, `:530`; `crates/tn-ckan-server/src/profile.rs:222-226`). A prose-guard test (`tests/conformance/tests/dated_figures.rs`) checks dated stamps, not equality across copies.
- A portal's host appears as a `host()` literal, a `base_url` literal and a TLS-profile argument (`crates/tn-ckan-server/src/profile.rs:276-297`), pinned together by `base_urls_match_their_hosts_and_schemes`.
- The place-name filter, the folding and the governorate table are used by several tools, but each tool decides separately whether to fold (column resolution folds; the CKAN query does not).

Undocumented or implicit contracts (code-verified unless stated):

- The deep `search` assumes `catalog::search` returns dataset ids that are CKAN UUIDs (`crates/tn-ckan-server/src/server.rs:1180-1190`); `fetch` rejects anything else.
- `FIRST_CHECKS_WAIT` is tuned, according to its comment, to a five-second drain that rmcp 3.12 applies after standard input closes (`crates/tn-ckan-server/src/server.rs:1462-1469`); the rmcp behaviour itself was not checked by this audit.
- The deep-search budget of 20 s sits against a shared per-host token bucket and a retry budget; their interaction was not measured (derived from reading, not run).
- The pinned culture and transport resource maps encode column names as of their `validated` dates (2026-12-11 and 2026-10-05); the transport portal is recorded as not answering since 2026-10-12 (comment at `crates/tn-ckan-server/resources/transport.toml:33`; open issue [#66](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/66)), so that map's validity against the live portal is unknown.
- Interior pages: tables are chosen by selector `table[id^='datatable']` (`crates/tn-html-crawl/src/interieur.rs:696`); a "soft 404" is recognised by the page containing `/pages/` (`crates/tn-html-crawl/src/interieur.rs:214-216`).
- `title_ar` and `notes_ar` are treated as Arabic by name only; the data does not always conform.
- A deadline overrun is reported as `portal_unavailable`, so a model that retries on that kind will retry slow tools.
- Documentation says "fall back" between portals in several places while the code only suggests another portal (documented-only for fallback).

Doc-versus-code differences recorded: schema text "Defaults to `data-gov-tn`" is false for single-portal binaries (`crates/tn-ckan-server/src/server.rs:1545`, `:1553`); `docs/06-runbooks/startup.md:24-26` lists start-up checks the CKAN path does not perform; the README's `get_ins_observations` row omits the `filters` argument the schema has (`README.md:915` against `crates/tn-ins-client/src/server.rs:229-242`); a misplaced doc comment merges the descriptions of two functions (`crates/tn-ckan-server/src/runtime.rs:143-157`).

Questions: [Q009](02-capability-architecture-and-mcp-surface.md#q009) to [Q013](02-capability-architecture-and-mcp-surface.md#q013), [Q018](02-capability-architecture-and-mcp-surface.md#q018) to [Q020](02-capability-architecture-and-mcp-surface.md#q020), [Q096](09-evolution-versioning-and-extensibility.md#q096) to [Q102](09-evolution-versioning-and-extensibility.md#q102)

## Verified absences

Every search below was run by this audit from the repository root at the audit commit. `--include` limits the file type; the searched directories are named in each command. A hit count of 0 means no matching line. Where a hit exists the table says what it is. The conclusion is limited to what the search covers: it shows that no code in the named directories uses these terms, not that a capability could not be built from other parts. Each search was re-run, and a broader search tried for each, during the verification of this document; no counter-example was found except where a row says so.

| Capability | Exact search | Result | Conclusion |
|---|---|---|---|
| Customers or accounts | `grep -rniE '\b(customer\|account_id\|user_id\|tenant\|organi[sz]ation_id)\b' --include=*.rs crates servers` | 1 line: a comment in `crates/tn-mcp-remote/src/lib.rs:58` listing multi-tenancy as out of scope | Absent. Code-verified |
| Tenants or organisations as isolation units | `grep -rniE 'multi-tenant\|tenant' crates servers --include=*.rs --include=*.toml` | the same single comment | Absent; the library states it as out of scope |
| Plans, subscriptions, entitlements | `grep -rniE '\b(subscription\|entitlement\|pricing plan\|tier)s?\b' --include=*.rs crates servers` | 3 lines: two comments about MCP list-changed subscriptions (`crates/tn-mcp-common/src/identity.rs:86`, `crates/tn-mcp-common/src/surface.rs:25`) and the word "Tier-3" in a crate doc (`crates/tn-tabular/src/lib.rs:3`) | None relate to commercial plans. Absent |
| Quotas or per-caller rate limits | `grep -rniE 'per-client\|per_client\|per-caller\|per-user\|client_id\|api_key\|apikey\|x-api-key' --include=*.rs crates servers` | 6 lines: comments in `crates/tn-mcp-common/src/surface.rs:16`, `crates/tn-mcp-remote/src/auth.rs:18`, `:21` and `crates/tn-mcp-remote/src/lib.rs:58`, `:62` (the last two state per-client limits are out of scope), and a URL-redaction test string with `api_key` (`crates/tn-mcp-security/src/redact.rs:148`) | No per-caller limit exists. One global inbound limiter and per-host outbound limiters exist instead (`crates/tn-mcp-remote/src/serve.rs:222-225`, `crates/tn-http/src/client.rs:128-165`). Verified absence of per-caller limits |
| Metering, usage records, billing | `grep -rniE 'billing\|invoice\|metering\|usage record\|usage_record\|chargeable' --include=*.rs crates servers` | 0 | Absent. In-process operational counters exist (`crates/tn-observability/src/metrics.rs`) and are not usage records |
| Per-user API keys | same search as quotas (`api_key`, `apikey`, `x-api-key`) | only the redaction test string | Absent. Shared bearer tokens exist (`crates/tn-mcp-remote/src/auth.rs:110-215`) |
| OAuth or OIDC | `grep -rniE 'oauth\|oidc\|openid\|jwks\|\bjwt\b' --include=*.rs --include=*.toml crates servers` | 4 lines, all comments or test comments stating OAuth is not implemented (`crates/tn-mcp-remote/src/auth.rs:16,26`, `crates/tn-mcp-remote/src/lib.rs:58`, `crates/tn-mcp-remote/tests/edge.rs:419`) | Absent. The prior open issue about OAuth 2.1 is [#57](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/57) |
| Roles or permissions | `grep -rniE '\b(rbac\|roles?\|permissions?\|authori[sz]ation policy\|allowed_tools\|acl)\b' --include=*.rs crates/tn-mcp-remote/src crates/tn-mcp-common/src servers` | 1 line, an unrelated comment about "roles" of window parameters (`crates/tn-mcp-common/src/window.rs:138`) | Absent |
| Canonical cross-source data model | `grep -rniE 'canonical (model\|schema)\|unified (model\|schema)\|common schema' --include=*.rs crates servers` | 0 | Absent. Shared response vocabulary exists (envelope, caveats); no shared content schema |
| Entity resolution or record linkage | `grep -rniE 'record linkage\|entity resolution\|levenshtein\|jaro\|strsim\|edit distance' --include=*.rs --include=Cargo.toml crates servers` | 0 (`Cargo.lock` does contain `strsim`, but only as a dependency of the `darling_core` macro helper; no workspace code names it) | Absent. What does exist: a 24-entry governorate name table (`crates/tn-mcp-common/src/governorates.rs:64`), folded name matching, INS cube-name suggestions (`crates/tn-ins-client/src/catalogue.rs:145-169`) and a join of Interior division datasets by governorate name (`crates/tn-html-crawl/src/divisions.rs:288-515`) |
| Query planner or query engine | `grep -rniE 'query planner\|query engine\|datafusion\|polars\|sql parser\|sqlparser' --include=*.rs --include=Cargo.toml crates servers` | 0 | Absent. Queries are forwarded to the portal (CKAN `datastore_search`, INS `GetData`); `datastore_search_sql` is deliberately not offered |
| Joins or aggregation across datasets | `grep -rniE '\bjoin(s\|ed)? (across\|between) datasets\|group_by\|groupby\|aggregat' --include=*.rs crates servers` | 8 lines, all comments (for example `crates/tn-ckan-server/src/columns.rs:187`, `crates/tn-ckan-server/src/climate.rs:7`) | Absent. The tools return rows or table descriptions, never computed aggregates; the single join is the Interior division assembly named above |
| Local database, index or materialised store | `grep -rniE 'sqlite\|rusqlite\|sqlx\|postgres\|duckdb\|tantivy\|rocksdb\|redb\|sled\|lmdb\|diesel' --include=Cargo.toml --include=*.rs crates servers Cargo.toml` | 2 lines, both the words "misled" in comments | Absent. What exists: in-memory caches, an optional JSON-file-per-key cache for the INS catalogue (`crates/tn-cache/src/disk.rs`), and a drift baseline file |
| Scheduled synchronisation or background ingestion | `grep -rniE 'cron\|scheduler\|tokio_cron\|background (sync\|ingest)\|periodic(ally)? (sync\|refresh)' --include=*.rs crates servers` | 2 lines, the substring "cron" inside the word "acronym" (`crates/tn-html-crawl/src/environnement_server.rs:34,123`) | No data ingestion. What does exist: a portal health re-check timer (`crates/tn-ckan-server/src/registry.rs:522-539`) and the progress heartbeat (`crates/tn-mcp-common/src/progress.rs:109`) |
| Benchmarks, load tests or performance budgets | `grep -rniE 'benchmark\|criterion\|load test' --include=*.rs --include=Cargo.toml --include=*.yml crates servers tests/conformance fuzz .github`; and `ls -d benches crates/*/benches` | 5 lines, none a benchmark (address-range comments and the phrase "exit criterion"); `benches` directory does not exist | No benchmark suite and no performance budget. A manual, live, concurrency-ladder characterisation of portal tolerance exists (`crates/tn-http/tests/portal_characterisation.rs`, fixtures `fixtures/portals/characterisation-2026-08-06.json` and `characterisation-2026-08-15.json`); it measures portals, not this system, and was not run |
| Service-level objectives | `grep -rniE '\bslo\b\|service.level objective\|error budget\|latency budget' --include=*.rs --include=*.yml --include=*.md crates servers tests/conformance .github docs/01-program docs/04-ops-reference docs/05-architecture` | 0 | Absent |
| Classification, detection or masking of personal data | `grep -rniE 'personal data\|\bpii\b\|personally identif\|données personnelles\|loi organique' --include=*.rs crates servers`; and `grep -rniE 'personal data\|données personnelles' docs README.md SECURITY.md -l` | 0 and 0 | Absent in code and in the documents searched. The sanitiser removes hidden characters, not personal data |
| Checksums or signatures on fetched data | `grep -rniE 'sha2\|sha256\|checksum\|hmac\|blake3' --include=*.rs --include=Cargo.toml crates servers` | 1 line, an unrelated test comment (`crates/tn-tabular/tests/common/mod.rs:292`) | Absent for fetched data. Checksums exist only for release archives (`scripts/package-release.sh`, `.github/workflows/release.yml`, `scripts/check-pinned-intermediate.sh`) |
| MCP resources, prompts, sampling, elicitation, roots, logging, completions, tasks | `grep -rnE 'enable_resources\|enable_prompts\|enable_logging\|enable_completions\|enable_tasks\|create_message\|elicit\|list_roots\|#\[prompt\|task_support' --include=*.rs crates servers tests` | 0 | Absent. Only `tools` is declared (`crates/tn-mcp-common/src/identity.rs:96`) |
| Audit log of tool calls | `grep -rniE 'audit.?log\|audit trail\|usage record\|access log' --include=*.rs crates servers` | 0 | Absent. Per-call tracing spans to standard error exist but are operational logs with no caller identity |
| Data retention rules | `grep -rniE 'retention\|retain_for\|purge\|expire_after\|gdpr' --include=*.rs crates servers` | 0 | Absent as a rule. Cache lifetimes exist (see performance section). The drift baseline file is never deleted by the code. On-disk INS cache files are deleted only for entries evicted over the entry bound; expired files are skipped when the cache is opened but not deleted (`crates/tn-cache/src/cache.rs:303-337`) |

Where a related capability does exist, the section that cites it is: identity and shared token (identity section), cache bounds (performance section), governorate table and folding (data model section), division join (sources section), live characterisation (performance section and the benchmarks row).

## What could not be established

| Unknown | Why it is unknown | What would settle it |
|---|---|---|
| Behaviour against live portals: reachability, response times, current dataset counts, whether the transport portal answers | The Tunisian hosts are unreachable from the audit environment and live suites were not run; portal facts in the code are dated constants (for example the national catalogue count 2,946 on 2026-12-11, `crates/tn-ckan-server/src/profile.rs:205-222`) | Run the `live-tests` suites and the weekly drift workflow from a network that can reach the portals |
| Real latency and throughput of any tool, and how deep `search` behaves under the shared per-host token bucket | No measurement exists in the repository for this system, and none was made | A loopback test with a counting fake portal and many concurrent `search` calls, then a measured run on a reachable network |
| Whether a hostile portal-derived reason that the registry interpolates into `portal_unavailable` messages reaches the caller cleaned | Code reading says yes: a tool returning `ToolFailure` is converted by `ToolFailure::into_tool_response`, which sanitises the message and suggestion (`crates/tn-mcp-common/src/error.rs:240-247`, `:297-300`); but the registry path was not exercised with a hostile reason, so this is code-verified only | A test that feeds a reason containing a bidirectional override through `registry.client` and reads the wire result |
| Whether `catalog::build_filters` bounds query length or term count | The deep `search` passes a free string; the bound was not located in the filter builder | Reading and testing `build_filters` with a very long query |
| Whether any tool's output ever approaches the 1 MiB hard limit in normal use | Only tests against fixtures were run | Calls against live portals with maximal windows |
| How cached-but-fresh answers are perceived by callers, since `retrieved_at` shows call time for them | Code-verified that no caveat is added; the effect on a model's reasoning is not testable offline | A conformance test that fetches twice and compares `retrieved_at` and caveats |
| The licence and reuse terms of each source | The code carries portal licence text for CKAN detail only; legal terms are a matter for qualified legal review, outside this document | Legal review per source; Data Steward record of terms |
| Whether the pinned transport resource map still matches the live portal | Last validated 2026-10-05; the portal is recorded as dark since 2026-10-12 | The transport live suite on a reachable network |
| Whether the monthly-period path in the INS client works on live data | Only annual periods occur in fixtures (`crates/tn-ins-client/src/observations.rs:78-81`) | A live `GetData` call for a monthly indicator |
| Graceful-drain behaviour on SIGTERM in remote mode | No test found (a grep for drain and SIGTERM in tests finds only a comment) | A process-level test that sends the signal during a long call |
| Fuzzing results | Targets exist; the weekly fuzz workflow was not run here | The recorded results of `.github/workflows/fuzz.yml` |

Questions: [Q175](12-performance-architecture.md#q175) to [Q180](12-performance-architecture.md#q180), [Q247](05-data-quality-provenance-temporal-semantics-and-usage-rights.md#q247) to [Q252](12-performance-architecture.md#q252)
