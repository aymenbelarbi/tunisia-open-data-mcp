# Repository layout and crate boundaries

Where does a file go, and when does code earn a crate of its own? This document owns the rules. The inventories (the
tree, the crates, the directory layout) are generated into [`repo-architecture.md`](./repo-architecture.md), and the list
of documents is [`DOCS-INDEX.md`](../00-index/DOCS-INDEX.md).

![A decision tree for a new file. Code that one program needs goes in its server folder or its own crate. Code that two consumers need, or a boundary that must be enforced, goes in a shared crate under crates. A document goes under docs, in the folder of its purpose, and is named in the index. A recorded answer goes under fixtures. Build output goes to target or dist and is not committed.](../assets/diagrams/where-a-file-goes.svg)

## Which files stay in the root

The highest-visibility files stay in the repository root: `README.md`, `LICENSE`,
`CHANGELOG.md`, `CONTRIBUTING.md`, `SECURITY.md`, `CODE_OF_CONDUCT.md`, `CODEOWNERS`,
`CLAUDE.md`, `.gitignore`, `.editorconfig`. Everything else that is design, specification,
build, operations or reference material lives under `docs/`.

## The rule for each source folder

The inventory of what is in each folder is [`repo-architecture.md`](./repo-architecture.md).
This table states the rules and does not repeat the list.

| Directory | Rule |
|---|---|
| `crates/` | Every crate is prefixed `tn-`. A crate exists when two consumers need the same thing, or when a boundary must be enforceable (`tn-mcp-security`, `tn-http`). Not for symmetry. Which crate may depend on which is [`dependency-matrix.md`](./dependency-matrix.md). |
| `servers/` | One directory per binary, each a thin `main.rs` that initialises logging, builds one server and hands it to the shared runner, which picks the transport (stdio by default, Streamable HTTP when `TN_MCP_TRANSPORT=http`). Nothing depends on `servers/`. |
| `tests/` | Cross-cutting suites: `tests/conformance` holds the protocol, tool-surface and documentation guards and the release-script tests. Per-crate tests live in `crates/*/tests/`. |
| `fixtures/` | One directory per upstream format actually recorded. A fixture directory with no fixtures is a claim that something was tested. |
| `fuzz/` | `cargo-fuzz` targets for the parsers of portal files, with seed inputs. Its own workspace, outside the root `Cargo.toml`. |
| `scripts/` | Single-purpose shell scripts for maintenance, checks and release; CI and the local gate call some of them. Work that must assert behaviour belongs in a test. |
| `examples/` | Client configuration and prompts a reader can copy: one directory per way of connecting, plus `prompts/`. |

## What each docs folder is for

| Folder | For |
|---|---|
| `00-index/` | The documentation index, `DOCS-INDEX.md`: the one list of documents |
| `01-program/` | Cross-family policy: architecture, security model, compatibility, transports, testing strategy |
| `02-server-specs/` | One spec per source, `MCP-01` … `MCP-21`, with gaps |
| `04-ops-reference/` | Deployment, observability, release, known limitations |
| `05-architecture/` | Repo-wide technical decisions too large for `ARCHITECTURE.md`: the layout, crate boundaries, dependency rules, cache policy and the decision records |
| `06-runbooks/` | Procedures a human executes |
| `07-reference/` | Measured evidence and the compact lookups derived from it |

No document sits at the top of `docs/`, outside these folders. There is no `08-generated/`:
derived inventories are marked regions inside the documents that need them, rewritten by
`scripts/regenerate-inventories.sh`. Diagrams are images rendered from sources under
`docs/assets/diagrams/`, so a diagram cannot drift from its prose or outlive it
(`CONTRIBUTING.md`, section Diagrams).

## Rules for file placement

| Rule | Held by |
|---|---|
| A document for people goes under `docs/` and is named in `docs/00-index/DOCS-INDEX.md` | `scripts/check-docs.sh` fails an index entry with no file and a file with no entry. No directory is exempt |
| A superseded document is removed, not archived | git history keeps it, and the index's Removed documents table names the commit |
| Build output goes to `target/`, release archives to `dist/` | neither is committed |
| The root stays minimal and high-trust | the list above |
| A server's specification is never inside portal code | `docs/02-server-specs/` |

## Why each shared crate exists

![Five layers, and a crate uses only layers below its own. Programs: five read catalogues through tn-ckan-server, tn-publications-mcp uses tn-publications, the environment and Interior programs use tn-html-crawl, tn-ins-mcp uses tn-ins-client, and tn-geo-mcp uses tn-geo-server. Tools: those five crates; tn-publications also uses tn-html-crawl. Ways in and out: tn-ckan-client reads the catalogues' interface and tn-mcp-remote serves MCP over HTTP. Shared work: tn-http makes every request, tn-cache keeps answers, tn-tabular reads tables, tn-geo knows points and units, tn-geo-grid reads grids. Ground: tn-mcp-common, tn-observability and tn-mcp-security. Each box says what the crate does and which crates use it.](../assets/diagrams/crate-layers.svg)

The crate list, with each crate's responsibility and its dependency edges, is
[`repo-architecture.md`](./repo-architecture.md) § 4.1. Five crates exist for a measured reason.

| Crate | Reason |
|---|---|
| `tn-tabular` | Only 4.1% of the national catalog was DataStore-queryable on 2026-12-21, so reading files is the main way to rows |
| `tn-http` | The pinned intermediates, the retry policy for flaky hosts and the plaintext exception for two portals would drift if each client held them |
| `tn-geo` | Two crates had each written a reader of coordinates, one had its own distance, up to 0.3 % off, and the extent of Tunisia stood in four places with four sets of numbers (#712, #715) |
| `tn-ckan-server` | Five portals differ only by address, capabilities and notes, so the tools are written once and a profile sets the rest. It is in `crates/` so that the programs can depend on it |
| `tn-mcp-remote` | Streamable HTTP, edge authentication and health probes are the same in every program. Whether authentication can be turned off must never vary by server |

| There is no | Because |
|---|---|
| `tn-validation` crate | input sanitation and identifier shapes are in `tn-mcp-security`, next to the redaction and budget code that shares its threat model |
| `sqlguard` crate | `datastore_search_sql` is never called, so there is no SQL surface to guard |

Three design rules apply to a shared crate: it contains no portal-specific business rules; it exposes a small, stable
API; and a stable rule for more than one MCP belongs in it.
