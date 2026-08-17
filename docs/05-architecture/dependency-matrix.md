# Dependency Matrix

Who may depend on whom, and why the graph has the shape it does.

**Derived from the tree.** Regenerate rather than edit:

```sh
cargo metadata --no-deps --format-version 1 \
  | jq -r '.packages[] | "\(.name): \([.dependencies[].name] | map(select(startswith("tn-"))) | sort | join(", "))"'
```

Last regenerated: 2026-08-17.

The per-crate tool counts below had drifted — `tn-ins-client` was written as 4 when it
serves 6, and `tn-html-crawl` as 4 when it hosts two servers serving 4 and 5. Both were
stale before `find_agricultural_cooperatives` moved the third figure, and neither had
anything checking it until the count guard was widened past the README.

## Layers

```mermaid
flowchart TD
    BIN["servers/tn-*-mcp<br/><i>8 binaries, 26–59 lines each</i>"]

    BIN --> CKS["tn-ckan-server<br/><i>20 tools</i>"]
    BIN --> INS["tn-ins-client<br/><i>6 tools</i>"]
    BIN --> HTML["tn-html-crawl<br/><i>two servers: 4 and 5</i>"]
    BIN --> REM["tn-mcp-remote"]

    CKS --> CKC["tn-ckan-client"]
    CKS --> TAB["tn-tabular"]
    CKS --> REM
    INS --> TAB
    HTML --> TAB

    CKC --> HTTP["tn-http"]
    INS --> HTTP
    HTML --> HTTP

    CKS --> CACHE["tn-cache"]
    INS --> CACHE
    HTML --> CACHE
    CACHE --> SEC["tn-mcp-security"]

    HTTP --> COMMON["tn-mcp-common<br/><i>owns and re-exports rmcp</i>"]
    TAB --> COMMON
    COMMON --> OBS["tn-observability"]
    COMMON --> SEC
    REM --> OBS
```

Edges point from dependant to dependency. Nothing points back up.

## Matrix

| Crate | Depends on (internal) | Notes |
|---|---|---|
| `tn-observability` | — | **The only true leaf.** Logging, metrics, drift signals. Everything may depend on it; it depends on nothing. |
| `tn-mcp-security` | — | Validators, redaction, output budgets. No async, no I/O. |
| `tn-mcp-common` | `tn-observability`, `tn-mcp-security` | Owns and re-exports `rmcp`. Deliberately knows nothing about CKAN, HTTP or spreadsheets. Both dependencies are leaves, so this stays acyclic; the security edge is what lets `dispatch` enforce the response-byte budget once for the whole family. |
| `tn-cache` | `tn-mcp-security` | Keys become filenames, so they are validated rather than trusted. |
| `tn-mcp-remote` | `tn-observability` | Streamable HTTP, edge auth, health probes. Transport only — no tools. |
| `tn-tabular` | `tn-mcp-common` | Parsing only. Takes bytes, returns a table; never fetches. |
| `tn-http` | `tn-mcp-common` *(feature `mcp`)* | The only crate that opens a socket to a portal. |
| `tn-ckan-client` | `tn-http`, `tn-mcp-common` *(feature `mcp`)* | CKAN Action API, capability-detected. |
| `tn-ins-client` | `tn-cache`, `tn-http`, `tn-mcp-common`, `tn-mcp-security`, `tn-observability` | Client **and** the four INS tools. |
| `tn-html-crawl` | `tn-cache`, `tn-http`, `tn-mcp-common`, `tn-mcp-security`, `tn-observability`, `tn-tabular` | Crawler **and** both crawl servers' surfaces: four apiece, environment and interior. |
| `tn-ckan-server` | `tn-cache`, `tn-ckan-client`, `tn-http`, `tn-mcp-common`, `tn-mcp-remote`, `tn-mcp-security`, `tn-observability`, `tn-tabular` | Twenty tools; four portals share it by profile. |
| `servers/tn-*-mcp` | one server-side crate, plus `tn-mcp-remote` / `tn-observability` where the binary drives them | Binaries only. |

Three crates carry tools — `tn-ckan-server`, `tn-ins-client`, `tn-html-crawl` — and they
sit at the same level, above the clients and below the binaries. `tn-ins-client` and
`tn-html-crawl` hold their own tools rather than each gaining a one-portal server crate
that would exist only for symmetry; each has exactly one consumer.

## Rules

1. **The SDK boundary is `tn-mcp-common`.** It is the only crate that names `rmcp`, and it
   re-exports what others need. It is *not* a leaf — it depends on `tn-observability` and
   `tn-mcp-security` — but it has no **domain** dependency, and that is the property being
   protected. Giving it one would make "domain logic must not depend on `rmcp`"
   unenforceable, because the glue crate would itself be domain code. Both permitted edges
   go to leaves that know nothing about a portal: counters, and limits.
2. **Only `tn-http` performs outbound network I/O.** Certificate trust, retry policy, rate
   limiting and the host allowlist are decided once. A client crate reaching for `reqwest`
   directly has bypassed all four. (`tn-mcp-remote` *listens*, which is the other
   direction, and does not fetch.)
3. **Only `tn-cache` writes to disk.** Release tooling writes to `dist/`, which is not
   committed and is outside the crate graph.
4. **Nothing depends on `servers/`.** Anything two binaries need moves down into a crate;
   that is how `tn-ckan-server` came to exist, and it is why five binaries are 26 lines
   long. Note the distinction from the crate *named* `tn-ckan-server`, which lives in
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

CI checks the feature is not dead code:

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
  router for one route.

`rustls-pemfile` was removed in `39f6f10` after RUSTSEC-2025-0134 marked it unmaintained;
its functionality is in `rustls-pki-types`, which was already in the tree. Removing a
dependency is the preferred way to fix an advisory.
