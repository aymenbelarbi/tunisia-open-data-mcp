# Dependency matrix

This document answers one question for a contributor: which crate may depend on which, and
why the graph has this shape. It is maintained by hand and checked against the manifests.
`the_dependency_matrix_names_every_internal_edge` in
`tests/conformance/tests/documented_tree.rs` fails the build if the second column of the
Matrix below is not exactly the `tn-*` entries in that crate's `[dependencies]`.
Nothing regenerates this file: `scripts/regenerate-inventories.sh` does not write it. The count guards in
`tests/conformance/tests/documented_counts.rs` check the tool counts in it. The crate and
tool inventory is [`repo-architecture.md`](./repo-architecture.md) § 4.

## Layers

![Five layers, and a crate uses only layers below its own. Programs: five read catalogues through tn-ckan-server, tn-publications-mcp uses tn-publications, the environment and Interior programs use tn-html-crawl, tn-ins-mcp uses tn-ins-client, and tn-geo-mcp uses tn-geo-server. Tools: those five crates; tn-publications also uses tn-html-crawl. Ways in and out: tn-ckan-client reads the catalogues' interface, tn-mcp-remote serves MCP over HTTP, and tn-relay, a program for a machine in Tunisia, fetches pages for servers abroad with the help of tn-mcp-remote. Shared work: tn-http makes every request, tn-cache keeps answers, tn-tabular reads tables, tn-geo knows points and units, tn-geo-grid reads grids. Ground: tn-mcp-common, tn-observability and tn-mcp-security. Each box says what the crate does and which crates use it.](../assets/diagrams/crate-layers.svg)

A crate uses the layers below its own and never one above. Three cases inside a layer are drawn: the arrow from
`tn-publications` to `tn-html-crawl`, the one from `tn-relay` to `tn-mcp-remote`, and the bottom layer, where each
crate uses those to its right.

An arrow shows which crate holds a program's tools. Every other use is written in the box of the crate that is used,
after "used by". The programs also use `tn-mcp-remote`, `tn-observability` and, where they start a process that reads files, `tn-tabular` directly.
The Matrix below has the same facts as a table. The manifests check both: the Matrix through
`the_dependency_matrix_names_every_internal_edge`, the picture through
`the_crate_layers_picture_draws_the_declared_graph`, in the same file. How many binaries there are and how many tools
each crate serves is in [`repo-architecture.md`](./repo-architecture.md) § 4.

## Matrix

Read a row from left to right: a dot means that the crate on the left depends on the one above. Every dot is left of the
crate's own column, so there is no cycle.

| Depends on → | mcp-security | observability | cache | mcp-common | geo | geo-grid | http | tabular | ckan-client | mcp-remote | html-crawl |
|---|:-:|:-:|:-:|:-:|:-:|:-:|:-:|:-:|:-:|:-:|:-:|
| **tn-mcp-security** |  |  |  |  |  |  |  |  |  |  |  |
| **tn-observability** | ● |  |  |  |  |  |  |  |  |  |  |
| **tn-cache** | ● | ● |  |  |  |  |  |  |  |  |  |
| **tn-mcp-common** | ● | ● |  |  |  |  |  |  |  |  |  |
| **tn-geo** |  |  |  | ● |  |  |  |  |  |  |  |
| **tn-geo-grid** |  |  |  |  |  |  |  |  |  |  |  |
| **tn-http** | ● | ● |  | ● |  |  |  |  |  |  |  |
| **tn-tabular** | ● |  |  | ● |  |  |  |  |  |  |  |
| **tn-ckan-client** | ● |  |  | ● |  |  | ● |  |  |  |  |
| **tn-mcp-remote** |  | ● |  |  |  |  | ● |  |  |  |  |
| **tn-html-crawl** | ● | ● | ● | ● | ● |  | ● | ● |  |  |  |
| **tn-ins-client** | ● | ● | ● | ● |  |  | ● |  |  |  |  |
| **tn-geo-server** | ● | ● | ● | ● | ● | ● | ● | ● |  |  |  |
| **tn-ckan-server** | ● | ● | ● | ● | ● |  | ● | ● | ● | ● |  |
| **tn-publications** | ● | ● | ● | ● |  |  | ● | ● |  |  | ● |
| **tn-relay** |  | ● |  |  |  |  | ● |  |  | ● |  |

The same edges, with their reasons:

| Crate | Depends on (internal) | Notes |
|---|---|---|
| `tn-observability` | `tn-mcp-security` | Logging, metrics, drift signals. Everything may depend on it. Its one edge is for the single definition of hidden formatting characters, which the human log format escapes (#222). |
| `tn-mcp-security` | — | A leaf: it depends on nothing in this repository. Validators, redaction, output budgets. No async, no I/O. |
| `tn-mcp-common` | `tn-observability`, `tn-mcp-security` | Owns and re-exports `rmcp`. Deliberately knows nothing about CKAN, HTTP or spreadsheets. Neither dependency depends on this crate (`tn-observability` depends only on `tn-mcp-security`, which depends on nothing here), so this stays acyclic; the security edge is what lets `dispatch` enforce the response-byte budget once for the whole family. |
| `tn-cache` | `tn-mcp-security`, `tn-observability` | Keys become filenames, so they are validated rather than trusted. The observability edge is for `Cache::counted_in`: hits, misses, stale answers and discarded refreshes reach the process counters. |
| `tn-geo` | `tn-mcp-common` | Points, distance, lines and areas, the recorded divisions and the list of sources. No network, no clock, no protocol type. The one edge is for the number grammar, the folding of names and the codes of the governorates. |
| `tn-geo-grid` | — | One cell of a GeoTIFF file. It is given bytes and says which bytes it needs next; it opens no socket and no file. Outside this repository it uses `flate2` and `weezl`, which unpack the two compressions that the publishers use. |
| `tn-mcp-remote` | `tn-http`, `tn-observability` | Streamable HTTP, edge auth, health probes. Transport only, no tools. |
| `tn-tabular` | `tn-mcp-common`, `tn-mcp-security` *(the second, feature `mcp`)* | Parsing only. Takes bytes, returns a table; never fetches. The common edge is for the one number grammar (`tn_mcp_common::number`) that cell reading and column typing share with the other crates (#314). The security edge is for the error path: a parser message quotes the file it failed on. |
| `tn-http` | `tn-mcp-common` *(feature `mcp`)*, `tn-mcp-security`, `tn-observability` | The only crate that opens a socket to a portal. The observability edge is for the transport observer: `Metrics` counts the retries and failures a client reports. The security edge is for the 4xx excerpt a model reads, cleaned with the same list of hidden characters as result text. |
| `tn-ckan-client` | `tn-http`, `tn-mcp-common`, `tn-mcp-security` | CKAN Action API, capability-detected, and the open pages of a catalogue that closes it, with a recorded list. The security edge is for the error path: CKAN's own message reaches the model. |
| `tn-ins-client` | `tn-cache`, `tn-http`, `tn-mcp-common`, `tn-mcp-security`, `tn-observability` | Six tools over the INS SDMX portal. |
| `tn-geo-server` | `tn-cache`, `tn-geo`, `tn-geo-grid`, `tn-http`, `tn-mcp-common`, `tn-mcp-security`, `tn-observability`, `tn-tabular` | One server: the units of Tunisia by name or code, the units a point is in, the places of 20 layers, the value of a grid at a point, and the list of what it holds. What is measured is in `tn-geo` and how a grid is read in `tn-geo-grid`; this crate asks the publishers, and adds the schemas, the sources and the notes. |
| `tn-html-crawl` | `tn-cache`, `tn-geo`, `tn-http`, `tn-mcp-common`, `tn-mcp-security`, `tn-observability`, `tn-tabular` | Two servers: four tools for environment, five for interior. |
| `tn-publications` | `tn-cache`, `tn-html-crawl`, `tn-http`, `tn-mcp-common`, `tn-mcp-security`, `tn-observability`, `tn-tabular` | One server of eight tools for publishers of files. From `tn-html-crawl` it takes the reading of links and the wording of failures. |
| `tn-ckan-server` | `tn-cache`, `tn-ckan-client`, `tn-geo`, `tn-http`, `tn-mcp-common`, `tn-mcp-remote`, `tn-mcp-security`, `tn-observability`, `tn-tabular` | Twenty tools; five portals share it by profile. |
| `tn-relay` | `tn-http`, `tn-mcp-remote`, `tn-observability` | A program of its own, for the operator of a machine in Tunisia: it fetches a page of a recorded site for a server abroad. No MCP and no tools. It asks a site through `tn-http`, like every other crate, and takes the bearer tokens, the rate limits and the slow-reader rule from `tn-mcp-remote`. |
| `servers/tn-*-mcp` | one server-side crate, plus `tn-mcp-remote` / `tn-observability` where the binary drives them | Binaries only. |

Five crates carry tools: `tn-ckan-server`, `tn-ins-client`, `tn-html-crawl`, `tn-publications` and
`tn-geo-server`. They sit above the clients and below the binaries. `tn-ins-client` and `tn-html-crawl`
hold their own tools, and each server in them has exactly one consumer, so neither gains a one-portal
server crate that would exist only for symmetry. `tn-publications` was a module of `tn-html-crawl`
until it passed 4,000 lines ([ADR-0025](decisions/ADR-0025-one-program-for-publishers-of-files.md)).
`tn-geo-server` is apart from `tn-geo` because two other crates use the geography and need none of its
tools ([ADR-0033](decisions/ADR-0033-geography-crates-program-and-tools.md)).

## Rules

1. The SDK boundary is `tn-mcp-common`. It owns and re-exports `rmcp`. The crates that
   define tools or host the transport (`tn-ckan-server`, `tn-geo-server`, `tn-html-crawl`,
   `tn-ins-client`, `tn-publications`, `tn-mcp-remote`) also name `rmcp` in their own manifests, because the `#[tool]` macros
   and the Streamable HTTP service expand against it; the clients, `tn-http`, `tn-cache` and
   the parsers do not, which `the_domain_modules_never_name_rmcp` in
   `tests/conformance/tests/crate_boundaries.rs` checks. The crate is not a leaf, since it depends on `tn-observability` and
   `tn-mcp-security`, but it has no domain dependency, and that is the property being
   protected. A domain dependency would make "domain logic must not depend on `rmcp`"
   unenforceable, because the glue crate would itself be domain code. Both permitted edges
   go to leaves that know nothing about a portal: counters, and limits.
2. Only `tn-http` contacts a portal. Certificate trust, retry policy, rate
   limiting and the host allowlist are decided once, and a client crate that reaches for
   `reqwest` directly bypasses all four. `tn-mcp-remote` and `tn-relay` listen, which is the other
   direction; the relay asks a site through `tn-http`, like everything else. `tn-mcp-remote` makes one kind of request of its own: in OAuth mode,
   `crates/tn-mcp-remote/src/oauth/keys.rs` gets the public keys of the authorization server the
   operator named, a host the portal allowlist must not hold. `tests/conformance/tests/read_only.rs`
   checks that no other file does. Two crates list `reqwest` as a dev-dependency only, for live
   tests that need a client with none of that policy.
3. Two crates write to disk: `tn-cache` and `tn-observability`. `tn-cache` stores fetched
   answers; `tn-observability` writes the drift baseline
   (`crates/tn-observability/src/drift.rs`). Release tooling writes to `dist/`, which is not
   committed and is outside the crate graph.
4. Nothing depends on `servers/`. Anything two binaries need moves down into a crate, which
   is why the CKAN binaries are about 20 lines long. The rule is about the `servers/` directory,
   not about the word "server": the crate named `tn-ckan-server` lives in `crates/` so that
   it can be depended upon.
5. No cycles, including through features. `tn-http/mcp` enables `tn-mcp-common`, so
   `tn-mcp-common` must never depend on `tn-http`.

### `tn-publications-mcp`

The program for publishers of files depends on `tn-publications`
([ADR-0025](decisions/ADR-0025-one-program-for-publishers-of-files.md)). That crate is the only one that
depends on `tn-html-crawl`. A publisher's adapter goes in `tn-publications`, never in the crawler.

## The `mcp` feature, and why it exists

`impl From<HttpError> for ToolFailure` has to live in the crate that owns one of the two
types, because the orphan rule allows nowhere else. Both placements have a cost:

- in `tn-mcp-common`, the protocol-glue crate acquires HTTP and CKAN dependencies, and rule 1
  is gone;
- in `tn-http` unconditionally, every consumer of an HTTP client compiles the MCP SDK.

So the mapping lives in the client crates behind an optional `mcp` feature, off by default.
Servers turn it on. `tn-ckan-client/mcp` enables `tn-http/mcp` transitively, so the two
mappings cannot be pulled in separately and drift apart.

The alternative is for each of the ten binaries to map transport errors to tool errors
itself. That is the drift the shared crates exist to prevent, and it would be invisible: a
portal outage misclassified as a protocol error still compiles and returns, and stops the
model from ever learning the portal is down.

CI builds, lints and documents the workspace with `--all-features`, which turns the feature
on. To check `tn-http` and `tn-ckan-client` with the feature alone:

```sh
cargo check -p tn-http -p tn-ckan-client --features mcp
```

## Third-party dependencies

The set is kept small. Every addition is a supply-chain decision, gated by `cargo-deny` and
`cargo-audit` and recorded in the SBOM. Three absences look like omissions and are choices:

- There is no cache crate. `moka` offers TTL and async eviction, but not the
  complete/partial distinction or the single-owner disk lock, which are the parts that
  carry the design. The remainder is small enough that the dependency would buy nothing.
- There is no date library. `tn-mcp-common` formats one RFC 3339 field, using Hinnant's
  `civil_from_days`, pinned by tests against known dates including a leap day and a year
  boundary.
- There is no web framework. `tn-mcp-remote` uses hyper and hyper-util directly rather than
  axum. `StreamableHttpService` is already a tower `Service`, and a framework would add a
  router for three routes (`/mcp`, `/healthz`, `/readyz`).

`rustls-pemfile` is not a dependency: RUSTSEC-2025-0134 marked it unmaintained, and its
functionality is in `rustls-pki-types`, which was already in the tree. Removing a dependency
is the preferred way to fix an advisory.
