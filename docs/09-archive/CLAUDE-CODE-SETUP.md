# Claude Code Setup Guide


> **Superseded, archived 2026-09-03.** Environment preparation, written before the workspace
> existed. One of its claims became false rather than merely stale: it suggests
> *"portal-specific base URL and cache variables"* as environment, and **there are none** —
> every base URL is a compiled-in constant behind the host allowlist, precisely so that a
> portal address cannot be repointed by configuration. The fourteen variables that do exist
> are documented in [README, Configuration](../../README.md#configuration) and
> [`DEPLOYMENT.md`](../04-ops-reference/DEPLOYMENT.md), and a conformance guard now fails the
> build if the code reads one that neither documents.
>
> Prerequisites and the build flow are in [README, Install](../../README.md#1-install) and
> [For developers](../../README.md#for-developers); the working-directory rules it states are in
> [`Claude.md`](../../Claude.md), which is kept current.
>
> The README was reorganised on 2026-12-19 (#405); the section numbers this note used were replaced by the headings linked here.

## Purpose
This document explains how to prepare the environment so Claude Code can build and test the Tunisia MCP family consistently.

## Required local prerequisites
- Rust stable toolchain.
- Cargo.
- Git.
- Network access for live portal smoke tests.
- A clean working copy of the repo.

## Suggested environment variables
- `RUST_LOG=info`
- Portal-specific base URL and cache variables.
- Feature flags for live tests.

## Local development flow
1. Clone the repo.
2. Open the program-level docs.
3. Open the relevant MCP spec.
4. Build shared crates first.
5. Run unit tests.
6. Run fixture tests.
7. Run live smoke tests only after the mock tests pass.

## Claude Desktop notes
For local stdio MCPs, the binary should be invokable directly from the client configuration. The setup docs should show one canonical example and then note portal-specific variations only where required.

## Working directory expectations
- Use a single workspace root.
- Nothing is generated into the tree. Build output goes to `target/`, release archives to `dist/`; neither is committed.
- Keep fixture files under a dedicated tests directory.
