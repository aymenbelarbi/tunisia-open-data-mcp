# tn-gov-data-mcp Deep Folder Architecture

## 1. Repository goals
This repository should be a durable monorepo for the Tunisia open-data MCP family, with a clean separation between source code, documentation, fixtures, test assets, and release automation.

## 2. Top-level tree
```text
tn-gov-data-mcp/
├── Cargo.toml
├── Cargo.lock
├── rust-toolchain.toml
├── deny.toml
├── Dockerfile
├── README.md
├── LICENSE
├── CHANGELOG.md
├── CONTRIBUTING.md
├── CODE_OF_CONDUCT.md
├── SECURITY.md
├── CODEOWNERS
├── Claude.md
├── .gitignore
├── .editorconfig
├── docs/
├── crates/
├── servers/
├── tests/
├── fixtures/
├── scripts/
├── examples/
└── .github/
```

Build output goes to `target/` and release archives to `dist/`; neither is committed and
neither is a project directory.

## 3. Where every previously created doc goes
### Root-level docs
These are the highest-visibility files and should stay in the repository root.
- `README.md`
- `LICENSE`
- `CHANGELOG.md`
- `CONTRIBUTING.md`
- `SECURITY.md`
- `CODEOWNERS`

### Docs directory
All design, spec, build, ops, and reference docs should live under `docs/`.

## 4. Docs substructure

This section used to hand-draw the whole `docs/` tree. It is gone, for the reason § 5
gives about the list below it and § 8 gives about the crate inventory: a second copy of
something the tree already states is how it goes stale. It had, three ways — it never
gained `07-reference/REVERIFY-2026-08-17.md`, it never gained the engineering handbook,
and it still described `09-archive/` as created when first needed while that directory
held two documents and now holds six.

**The directory layout is [`repo-architecture.md`](./repo-architecture.md) § 2**,
regenerated from the tree. **The file list is
[`DOCS-INDEX.md`](../00-index/DOCS-INDEX.md)**, enforced in both directions by
`scripts/check-docs.sh`. What this document owns is the *rules* — which are below.

## 5. Which document goes where

Not repeated here. [`docs/00-index/DOCS-INDEX.md`](../00-index/DOCS-INDEX.md) is the
single list, and `scripts/check-docs.sh` enforces it in both directions — an index entry
with no file, and a file with no index entry. A second copy of that list in this file is
how the tree above went stale the first time.

## 6. What to keep at repo root
These should remain root-visible because they are high-trust, high-traffic files.
- `README.md`
- `LICENSE`
- `CHANGELOG.md`
- `CONTRIBUTING.md`
- `SECURITY.md`
- `CODEOWNERS`
- `.gitignore`
- `.editorconfig`

## 7. Source code folders
### `crates/`
Shared, reusable Rust libraries only.

### `servers/`
One binary crate per MCP server, plus optional bundled entrypoints.

### `tests/`
Repository-wide test harnesses, protocol tests, and end-to-end suites.

### `fixtures/`
Recorded responses, schemas, sample rows, HTML snapshots, and file fixtures.

### `scripts/`
Maintenance and release helpers.

### `examples/`
Sample client configs, prompts, and local usage examples.

## 8. The actual subfolders

This section used to propose a layout. The layout now exists, and where the two disagreed
the proposal was wrong — nine crate names that were renamed, three binaries never built,
a `fixtures/sql/` for an endpoint this family refuses to open, and a `validate-doc-tree.sh`
whose real name is `check-docs.sh`.

**The inventory lives in one place: [`repo-architecture.md`](./repo-architecture.md),
regenerated from the tree.** Duplicating it here is what produced the drift, so this
section states the *rules* and points at the list rather than repeating it.

| Directory | Rule |
|---|---|
| `crates/` | Every crate is prefixed `tn-`. A crate exists when two consumers need the same thing, or when a boundary must be enforceable (`tn-mcp-security`, `tn-http`). Not for symmetry. |
| `servers/` | One directory per binary, each a thin `main.rs` that initialises logging, picks a transport and picks portals. Nothing depends on `servers/`. |
| `tests/` | Only cross-cutting suites that compare servers *against each other*. Per-crate tests live in `crates/*/tests/`. |
| `fixtures/` | One directory per upstream format actually recorded. A fixture directory with no fixtures is a claim that something was tested. |
| `scripts/` | Only what a human runs by hand. Work that must *assert* belongs in a test; work that runs in CI belongs in a workflow step. |
| `examples/` | One directory per client, plus `prompts/`. Configuration a reader can copy, not prose about configuration. |

## 9. Docs folders

| Folder | For |
|---|---|
| `00-index/` | The index and the family manifest |
| `01-program/` | Cross-family policy: architecture, security model, compatibility, testing strategy |
| `02-server-specs/` | One spec per portal, `MCP-01` … `MCP-10` |
| `03-build-playbook/` | Implementation guidance that applies across more than one MCP. Not procedures — those are `06-runbooks/` — and not rules a contributor must follow, which are `CONTRIBUTING.md` |
| `04-ops-reference/` | Deployment, observability, release, known limitations |
| `05-architecture/` | Repo-wide technical decisions too large for `ARCHITECTURE.md` |
| `06-runbooks/` | Procedures a human executes |
| `07-reference/` | Measured evidence and the compact lookups derived from it |
| `09-archive/` | Superseded material, kept discoverable and clearly inactive |

There is no `08-generated/`. Nothing is generated into the doc tree: diagrams are mermaid
blocks inside the document that needs them, so a diagram cannot drift from its prose or
outlive it.

## 10. Rules for file placement
- Stable human-facing docs go under `docs/`, and every one of them must be named in
  `docs/00-index/DOCS-INDEX.md` — `scripts/check-docs.sh` fails both an index entry with
  no file and a file with no index entry.
- Deprecated or replaced files go under `docs/09-archive/`, which is the only directory
  exempt from the index check.
- Build output goes to `target/` and `dist/`, neither committed.
- Root should stay minimal and high-trust.
- Per-MCP specs should never be buried inside portal code folders.

## 11. Practical recommendation
If you want maximum clarity for Claude and humans, use these committed docs folders first:
- `docs/00-index/`
- `docs/01-program/`
- `docs/02-server-specs/`
- `docs/03-build-playbook/`
- `docs/04-ops-reference/`
- `docs/05-architecture/`
- `docs/06-runbooks/`
- `docs/07-reference/`

`09-archive/` is created when something is first superseded, rather than kept empty.
