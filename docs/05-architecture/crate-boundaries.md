# tn-gov-data-mcp Deep Folder Architecture

## 1. Repository goals
This repository should be a durable monorepo for the Tunisia open-data MCP family, with a clean separation between source code, documentation, fixtures, test assets, and release automation.

## 2. Top-level tree

**The top-level layout is [`repo-architecture.md`](./repo-architecture.md) § 2**,
regenerated from the tree; a hand-drawn copy here had already lost `fuzz/` and `.cargo/`.
Build output goes to `target/` and release archives to
`dist/`; neither is committed and neither is a project directory.

## 3. Root files
These are the highest-visibility files and stay in the repository root: `README.md`,
`LICENSE`, `CHANGELOG.md`, `CONTRIBUTING.md`, `SECURITY.md`, `CODE_OF_CONDUCT.md`,
`CODEOWNERS`, `Claude.md`, `.gitignore`, `.editorconfig`. Everything else that is design,
specification, build, operations or reference material lives under `docs/`.

## 4. Docs substructure

**The directory layout is [`repo-architecture.md`](./repo-architecture.md) § 2 and § 11**,
regenerated from the tree. **The file list is
[`DOCS-INDEX.md`](../00-index/DOCS-INDEX.md)**, enforced in both directions by
`scripts/check-docs.sh`. A hand-drawn copy of either goes stale: the one that used to be
here never gained several documents. What this document owns is the *rules*, below.

## 5. Which document goes where

[`docs/00-index/DOCS-INDEX.md`](../00-index/DOCS-INDEX.md) is the single list, and
`scripts/check-docs.sh` enforces it in both directions: an index entry with no file, and a
file with no index entry.

## 6. Source code folders

The inventory of what is in each folder is [`repo-architecture.md`](./repo-architecture.md),
regenerated from the tree. This section states the *rules* and does not repeat the list.

| Directory | Rule |
|---|---|
| `crates/` | Every crate is prefixed `tn-`. A crate exists when two consumers need the same thing, or when a boundary must be enforceable (`tn-mcp-security`, `tn-http`). Not for symmetry. Which crate may depend on which is [`dependency-matrix.md`](./dependency-matrix.md). |
| `servers/` | One directory per binary, each a thin `main.rs` that initialises logging, builds one server and hands it to the shared runner, which picks the transport (stdio by default, Streamable HTTP when `TN_MCP_TRANSPORT=http`). Nothing depends on `servers/`. |
| `tests/` | Cross-cutting suites: `tests/conformance` holds the protocol, tool-surface and documentation guards and the release-script tests. Per-crate tests live in `crates/*/tests/`. |
| `fixtures/` | One directory per upstream format actually recorded. A fixture directory with no fixtures is a claim that something was tested. |
| `fuzz/` | `cargo-fuzz` targets for the parsers of portal files, with seed inputs. Its own workspace, outside the root `Cargo.toml`. |
| `scripts/` | Single-purpose shell scripts for maintenance, checks and release; CI and the local gate call some of them. Work that must *assert* behaviour belongs in a test. |
| `examples/` | Client configuration and prompts a reader can copy: one directory per way of connecting, plus `prompts/`. |

## 7. Docs folders

| Folder | For |
|---|---|
| `00-index/` | The index and the family manifest |
| `01-program/` | Cross-family policy: architecture, security model, compatibility, transports, testing strategy |
| `02-server-specs/` | One spec per portal, `MCP-01` … `MCP-10` |
| `03-build-playbook/` | Implementation guidance that applies across more than one MCP. Not procedures — those are `06-runbooks/` — and not rules a contributor must follow, which are `CONTRIBUTING.md` |
| `04-ops-reference/` | Deployment, observability, release, known limitations |
| `05-architecture/` | Repo-wide technical decisions too large for `ARCHITECTURE.md`: the layout, crate boundaries, dependency rules, cache policy, decision records and the dated audit |
| `06-runbooks/` | Procedures a human executes |
| `07-reference/` | Measured evidence and the compact lookups derived from it |
| `09-archive/` | Superseded material, kept discoverable and clearly inactive |

`docs/MCP-Server-Engineering-Handbook.md` sits at the top of `docs/`, outside these folders.
There is no `08-generated/`: derived inventories are marked regions inside the documents
that need them, rewritten by `scripts/regenerate-inventories.sh`, and diagrams are mermaid
blocks inside the document that needs them, so a diagram cannot drift from its prose or
outlive it.

## 8. Rules for file placement
- Stable human-facing docs go under `docs/`, and every one of them must be named in
  `docs/00-index/DOCS-INDEX.md` — `scripts/check-docs.sh` fails both an index entry with
  no file and a file with no index entry.
- Deprecated or replaced files go under `docs/09-archive/`, which is the only directory
  exempt from the index check.
- Build output goes to `target/` and `dist/`, neither committed.
- Root should stay minimal and high-trust.
- Per-MCP specs should never be buried inside portal code folders.
