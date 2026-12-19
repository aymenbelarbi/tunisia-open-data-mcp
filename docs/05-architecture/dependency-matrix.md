# Dependency Matrix

Who may depend on whom, and why the graph has the shape it does.

**Hand-maintained, and checked against the manifests.**
`the_dependency_matrix_names_every_internal_edge` in
`tests/conformance/tests/documented_tree.rs` fails the build if the second column of the
Matrix below is not exactly the `tn-*` entries in that crate's `[dependencies]`. Nothing
regenerates this file: `scripts/regenerate-inventories.sh` does not write it. The tool
counts in it are checked by the count guards in `tests/conformance/tests/documented_counts.rs`;
the crate and tool inventory is [`repo-architecture.md`](./repo-architecture.md) § 4.

## Layers

```mermaid
flowchart TD
    BIN["servers/tn-*-mcp<br/><i>8 binaries, 19–44 lines each</i>"]

    BIN --> CKS["tn-ckan-server<br/><i>20 tools</i>"]
    BIN --> INS["tn-ins-client<br/><i>6 tools</i>"]
    BIN --> HTML["tn-html-crawl<br/><i>two servers: 4 and 5</i>"]
    BIN --> REM["tn-mcp-remote"]

    CKS --> CKC["tn-ckan-client"]
    CKS --> TAB["tn-tabular"]
    CKS --> REM
    HTML --> TAB

    CKC --> HTTP["tn-http"]
    INS --> HTTP
    HTML --> HTTP
    REM --> HTTP
    CKC --> SEC
    TAB --> SEC

    CKS --> CACHE["tn-cache"]
    INS --> CACHE
    HTML --> CACHE
    CACHE --> SEC["tn-mcp-security"]

    HTTP --> COMMON["tn-mcp-common<br/><i>owns and re-exports rmcp</i>"]
    TAB --> COMMON
    COMMON --> OBS["tn-observability"]
    COMMON --> SEC
    HTTP --> OBS
    HTTP --> SEC
    CACHE --> OBS
    REM --> OBS
    OBS --> SEC
```

Edges point from dependant to dependency. Nothing points back up.

The diagram is a sketch of the shape; **the Matrix below is the checked copy.** The guard
reads the table, not the mermaid, so an edge added here and not there would pass — said
explicitly because an unstated boundary is how the last one was missed.

## Matrix

| Crate | Depends on (internal) | Notes |
|---|---|---|
| `tn-observability` | `tn-mcp-security` | Logging, metrics, drift signals. Everything may depend on it. Its one edge is for the single definition of hidden formatting characters, which the human log format escapes (#222). |
| `tn-mcp-security` | — | The one leaf: it depends on nothing in this repository. Validators, redaction, output budgets. No async, no I/O. |
| `tn-mcp-common` | `tn-observability`, `tn-mcp-security` | Owns and re-exports `rmcp`. Deliberately knows nothing about CKAN, HTTP or spreadsheets. Neither dependency depends on this crate (`tn-observability` depends only on `tn-mcp-security`, which depends on nothing here), so this stays acyclic; the security edge is what lets `dispatch` enforce the response-byte budget once for the whole family. |
| `tn-cache` | `tn-mcp-security`, `tn-observability` | Keys become filenames, so they are validated rather than trusted. The observability edge is for `Cache::counted_in`: hits, misses, stale answers and discarded refreshes reach the process counters. |
| `tn-mcp-remote` | `tn-http`, `tn-observability` | Streamable HTTP, edge auth, health probes. Transport only — no tools. |
| `tn-tabular` | `tn-mcp-common`, `tn-mcp-security` *(the second, feature `mcp`)* | Parsing only. Takes bytes, returns a table; never fetches. The common edge is for the one number grammar (`tn_mcp_common::number`) that cell reading and column typing share with the other crates (#314). The security edge is for the error path: a parser message quotes the file it failed on. |
| `tn-http` | `tn-mcp-common` *(feature `mcp`)*, `tn-mcp-security`, `tn-observability` | The only crate that opens a socket to a portal. The observability edge is for the transport observer: `Metrics` counts the retries and failures a client reports. The security edge is for the 4xx excerpt a model reads, cleaned with the same list of hidden characters as result text. |
| `tn-ckan-client` | `tn-http`, `tn-mcp-common`, `tn-mcp-security` *(the last two, feature `mcp`)* | CKAN Action API, capability-detected. The security edge is for the error path: CKAN's own message reaches the model. |
| `tn-ins-client` | `tn-cache`, `tn-http`, `tn-mcp-common`, `tn-mcp-security`, `tn-observability` | Six tools over the INS SDMX portal. |
| `tn-html-crawl` | `tn-cache`, `tn-http`, `tn-mcp-common`, `tn-mcp-security`, `tn-observability`, `tn-tabular` | Two servers: four tools for environment, five for interior. |
| `tn-ckan-server` | `tn-cache`, `tn-ckan-client`, `tn-http`, `tn-mcp-common`, `tn-mcp-remote`, `tn-mcp-security`, `tn-observability`, `tn-tabular` | Twenty tools; four portals share it by profile. |
| `servers/tn-*-mcp` | one server-side crate, plus `tn-mcp-remote` / `tn-observability` where the binary drives them | Binaries only. |

Three crates carry tools — `tn-ckan-server`, `tn-ins-client`, `tn-html-crawl` — and they
sit at the same level, above the clients and below the binaries. `tn-ins-client` and
`tn-html-crawl` hold their own tools rather than each gaining a one-portal server crate
that would exist only for symmetry; each has exactly one consumer.

## Rules

1. **The SDK boundary is `tn-mcp-common`.** It owns and re-exports `rmcp`. The crates that
   define tools or host the transport (`tn-ckan-server`, `tn-html-crawl`, `tn-ins-client`,
   `tn-mcp-remote`) also name `rmcp` in their own manifests, because the `#[tool]` macros
   and the Streamable HTTP service expand against it; the clients, `tn-http`, `tn-cache` and
   the parsers do not. It is *not* a leaf — it depends on `tn-observability` and
   `tn-mcp-security` — but it has no **domain** dependency, and that is the property being
   protected. Giving it one would make "domain logic must not depend on `rmcp`"
   unenforceable, because the glue crate would itself be domain code. Both permitted edges
   go to leaves that know nothing about a portal: counters, and limits.
2. **Only `tn-http` performs outbound network I/O.** Certificate trust, retry policy, rate
   limiting and the host allowlist are decided once. A client crate reaching for `reqwest`
   directly has bypassed all four. (`tn-mcp-remote` *listens*, which is the other
   direction, and does not fetch. Three crates list `reqwest` as a dev-dependency for live
   tests that need a client with none of that policy.)
3. **Two crates write to disk: `tn-cache` and `tn-observability`.** `tn-cache` stores
   fetched answers; `tn-observability` writes the drift baseline
   (`crates/tn-observability/src/drift.rs`). Release tooling writes to `dist/`, which is not
   committed and is outside the crate graph.
4. **Nothing depends on `servers/`.** Anything two binaries need moves down into a crate;
   that is how `tn-ckan-server` came to exist, and it is why five binaries are about 20
   lines long. Note the distinction from the crate *named* `tn-ckan-server`, which lives in
   `crates/` precisely so that it can be depended upon — the rule is about the `servers/`
   directory, not about the word "server".
5. **No cycles**, including through features. `tn-http/mcp` enables `tn-mcp-common`, so
   `tn-mcp-common` must never depend on `tn-http`.

## The `mcp` feature, and why it exists

`impl From<HttpError> for ToolFailure` has to live in the crate that owns one of the two
types — the orphan rule allows nowhere else. Both placements have a cost:

- in `tn-mcp-common`: the protocol-glue crate acquires HTTP and CKAN dependencies, and
  rule 1 is gone;
- in `tn-http` unconditionally: every consumer of an HTTP client compiles the MCP SDK.

So the mapping lives in the client crates behind an **optional `mcp` feature, off by
default**. Servers turn it on. `tn-ckan-client/mcp` enables `tn-http/mcp` transitively, so
the two mappings cannot be pulled in separately and drift apart.

The alternative — each of the eight binaries mapping transport errors to tool errors
itself — is exactly the drift the shared crates exist to prevent, and it would be
invisible: a portal outage misclassified as a *protocol* error still compiles, still
returns, and merely stops the model from ever learning the portal is down.

CI builds, lints and documents the workspace with `--all-features`, which turns the
feature on. To check `tn-http` and `tn-ckan-client` with the feature alone:

```sh
cargo check -p tn-http -p tn-ckan-client --features mcp
```

## Third-party dependencies

Kept deliberately small; every addition is a supply-chain decision, gated by `cargo-deny`
and `cargo-audit` and recorded in the SBOM.

Three choices worth recording because they look like omissions:

- **No cache crate.** `moka` offers TTL and async eviction, but not the complete/partial
  distinction or the single-owner disk lock — the parts that carry the design. The
  remainder is small enough that the dependency would buy nothing.
- **No date library.** `tn-mcp-common` formats one RFC 3339 field, using Hinnant's
  `civil_from_days`, pinned by tests against known dates including a leap day and a
  year boundary.
- **No web framework.** `tn-mcp-remote` uses hyper and hyper-util directly rather than
  axum. `StreamableHttpService` is already a tower `Service`; a framework would add a
  router for three routes (`/mcp`, `/healthz`, `/readyz`).

`rustls-pemfile` was removed in `39f6f10` after RUSTSEC-2025-0134 marked it unmaintained;
its functionality is in `rustls-pki-types`, which was already in the tree. Removing a
dependency is the preferred way to fix an advisory.
