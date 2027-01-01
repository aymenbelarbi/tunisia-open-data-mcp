# Repository layout and crate boundaries

This document answers one question for a contributor: where does a file go, and when does
code earn a crate of its own? It owns the rules. The inventories (the tree, the crate list,
the directory layout) are generated into [`repo-architecture.md`](./repo-architecture.md)
from the tree itself, so a copy kept here would go stale.

The repository is a monorepo for the Tunisia open-data MCP family. It keeps source code,
documentation, fixtures, test assets and release automation apart.

## Where the top-level tree is listed

The top-level layout is [`repo-architecture.md`](./repo-architecture.md) § 2, regenerated
from the tree. Build output goes to `target/` and release archives to `dist/`; neither is
committed and neither is a project directory.

## Which files stay in the root

The highest-visibility files stay in the repository root: `README.md`, `LICENSE`,
`CHANGELOG.md`, `CONTRIBUTING.md`, `SECURITY.md`, `CODE_OF_CONDUCT.md`, `CODEOWNERS`,
`CLAUDE.md`, `.gitignore`, `.editorconfig`. Everything else that is design, specification,
build, operations or reference material lives under `docs/`.

## Where the docs layout is listed

The directory layout is [`repo-architecture.md`](./repo-architecture.md) § 2 and § 11,
regenerated from the tree. The file list is [`DOCS-INDEX.md`](../00-index/DOCS-INDEX.md),
enforced in both directions by `scripts/check-docs.sh`. This document owns the rules that
follow.

## Which document goes where

[`docs/00-index/DOCS-INDEX.md`](../00-index/DOCS-INDEX.md) is the single list, and
`scripts/check-docs.sh` enforces it in both directions: an index entry with no file, and a
file with no index entry.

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
| `02-server-specs/` | One spec per source, `MCP-01` … `MCP-20`, with gaps |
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

- Stable human-facing docs go under `docs/`, and every one of them must be named in
  `docs/00-index/DOCS-INDEX.md`. `scripts/check-docs.sh` fails both an index entry with no
  file and a file with no index entry.
- A superseded document is removed, not archived. Git history keeps it, and the index's
  Removed documents table names the commit to read it from. No directory is exempt from the
  index check.
- Build output goes to `target/` and `dist/`, neither committed.
- The root stays minimal and high-trust.
- Per-MCP specs are never buried inside portal code folders.

## Why each shared crate exists

![The server binaries depend on five crates: tn-ckan-server, tn-ins-client, tn-publications, tn-html-crawl and tn-mcp-remote. tn-publications also depends on tn-html-crawl. All of them depend on tn-ckan-client, tn-tabular, tn-http and tn-cache, which rest on tn-mcp-common, then tn-observability, then tn-mcp-security. Every arrow points from the crate that depends to the crate it depends on, and nothing points back up. An arrow that a longer path already implies is left out.](../assets/diagrams/crate-layers.svg)

The crate list, with each crate's responsibility and its dependency edges, is
[`repo-architecture.md`](./repo-architecture.md) § 4.1, regenerated from the tree. Four
crates exist for a measured reason.

`tn-tabular` reads XLSX and CSV resources. Only 4.1% of the national catalog was
DataStore-queryable on 2026-12-21, so reading those files is the primary row-access path, not a fallback,
and the crate is a core dependency rather than a Tier-3 concern.

`tn-http` owns the pinned intermediates, the retry policy for the measurably flaky hosts,
and the deliberate plaintext-HTTP exception for the two portals that serve no TLS. Spread
across portal clients, those decisions would drift.

`tn-ckan-server` serves five portals that differ only by base URL, capability set and notes,
so the tool surface is written once and parameterised by a profile. It lives in `crates/`
rather than `servers/` so the binaries can depend on it.

`tn-mcp-remote` holds Streamable HTTP, edge authentication and health probes, which are
identical across every binary. Whether authentication can be turned off must never vary by
server.

There is no `tn-validation` crate: input sanitation and identifier shapes are in
`tn-mcp-security`, next to the redaction and budget code that shares its threat model. There
is no `sqlguard` crate either, because `datastore_search_sql` is never called, so no SQL
surface exists to guard. Not opening a surface is a stronger position than guarding one.

Three design rules apply to a shared crate:

- It contains no portal-specific business rules; portal-specific data shapes belong in the
  server crates.
- It exposes a small, stable API.
- A rule that applies to more than one MCP and is stable belongs in a shared crate.
