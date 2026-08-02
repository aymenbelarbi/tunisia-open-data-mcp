# Dependency Matrix

Who may depend on whom, and why the graph has the shape it does. Promised by
`crate-boundaries.md` since the repository was documentation-only; written now that the
graph is non-trivial enough to be worth constraining.

Verify the real graph against this document with:

```sh
cargo tree --workspace --edges normal --prefix depth | grep '^1tn-'
cargo metadata --no-deps --format-version 1 | jq -r '.packages[] | "\(.name): \([.dependencies[].name] | map(select(startswith("tn-"))) | sort | join(", "))"'
```

## Layers

```
  servers/tn-*-mcp
        │
        ├──────────────┬───────────────┬──────────────┐
        ▼              ▼               ▼              ▼
  tn-ckan-client   tn-ins-client   tn-html-crawl   tn-tabular
        │              │               │
        └──────────────┴───────────────┘
                       ▼
                    tn-http
                       │
   (feature `mcp`) ────┘
                       ▼
                tn-mcp-common ──────► rmcp
                                        ▲
  tn-cache ──► tn-mcp-security          │
                                   (re-exported)
```

Edges point from dependant to dependency. Nothing points back up.

## Matrix

| Crate | Depends on (internal) | Leaf? | Notes |
|---|---|---|---|
| `tn-mcp-common` | — | yes | Owns and re-exports `rmcp`. Deliberately knows nothing about CKAN, HTTP or spreadsheets. |
| `tn-mcp-security` | — | yes | Validators, redaction, output budgets. No async, no I/O. |
| `tn-tabular` | — | yes | Parsing only. Takes bytes, returns a table; never fetches. |
| `tn-observability` | — | yes | Logging and metrics wiring. |
| `tn-cache` | `tn-mcp-security` | | Keys become filenames, so they are validated rather than trusted. |
| `tn-http` | `tn-mcp-common` *(feature `mcp`, off by default)* | | The only crate that opens a socket. |
| `tn-ckan-client` | `tn-http`, `tn-mcp-common` *(feature `mcp`)* | | |
| `tn-ins-client` | `tn-http` | | |
| `tn-html-crawl` | `tn-http` | | |
| `servers/tn-*-mcp` | `tn-mcp-common` + whichever clients the portal needs | | Binaries only; no crate depends on a server. |

## Rules

1. **`tn-mcp-common` is a leaf and stays one.** It is the SDK boundary; giving it a domain
   dependency would make "domain logic must not depend on `rmcp`" unenforceable, because
   the glue crate would itself be domain code.
2. **Only `tn-http` performs network I/O.** Certificate trust, retry policy, rate limiting
   and the host allowlist are decided once. A client crate that reaches for `reqwest`
   directly has bypassed all four.
3. **Only `tn-cache` writes to disk** (outside `output/` in release tooling).
4. **Server crates are never depended upon.** Anything two servers need moves down into a
   shared crate; that is the ownership rule from `RUST-SHARED-CRATES.md`.
5. **No cycles**, including through features. `tn-http/mcp` enables `tn-mcp-common`, and
   `tn-mcp-common` must therefore never depend on `tn-http`.

## The `mcp` feature, and why it exists

`impl From<HttpError> for ToolFailure` has to live in the crate that owns one of the two
types — the orphan rule allows nowhere else. Both placements have a cost:

- in `tn-mcp-common`: the protocol-glue leaf acquires HTTP and CKAN dependencies, and rule
  1 is gone;
- in `tn-http` unconditionally: every consumer of an HTTP client compiles the MCP SDK.

So the mapping lives in the client crates behind an **optional `mcp` feature, off by
default**. Servers turn it on. `tn-ckan-client/mcp` enables `tn-http/mcp` transitively, so
the two mappings cannot be pulled in separately and drift apart.

The alternative — each of nine servers mapping transport errors to tool errors itself — is
exactly the drift the shared crates exist to prevent, and it would be invisible: a portal
outage misclassified as a protocol error still compiles, still returns, and merely stops
the model from ever learning the portal is down.

CI checks the feature is not dead code:

```sh
cargo check -p tn-http -p tn-ckan-client --features mcp
```

## Third-party dependencies

Kept deliberately small; every addition is a supply-chain decision, gated by `cargo-deny`
and `cargo-audit` and recorded in the SBOM.

Two choices worth recording because they look like omissions:

- **No cache crate.** `moka` offers TTL and async eviction, but not the complete/partial
  distinction or the single-owner disk lock — the parts that carry the design. The
  remainder is small enough that the dependency would buy nothing.
- **No date library.** `tn-mcp-common` formats one RFC 3339 field, using Hinnant's
  `civil_from_days`, pinned by tests against known dates including a leap day and a
  year boundary.

`rustls-pemfile` was removed in `39f6f10` after RUSTSEC-2025-0134 marked it unmaintained;
its functionality is in `rustls-pki-types`, which was already in the tree. Removing a
dependency is the preferred way to fix an advisory.
