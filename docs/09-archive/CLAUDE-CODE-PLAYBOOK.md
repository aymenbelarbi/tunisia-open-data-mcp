# Claude Code Playbook for Tunisia MCPs


> **Superseded, archived 2026-09-03.** The build order for the family, written before any of
> it existed. Its four-phase sequence has completed, and each phase resolved differently from
> the way it is written here:
>
> - **Phase 1** — the shared foundation is eleven library crates, not the four items listed.
> - **Phase 2** — MCP-01, 02, 04 and 05 are not four servers. They differ only by profile, so
>   one crate serves all four and the "configurable path prefix" for MCP-05 became a portal
>   profile like every other.
> - **Phase 4** — MCP-07 shipped; **MCP-09 was decided not to be built** on content, and
>   **MCP-08 is parked** with the portal returning HTTP 503 on every path. Only MCP-06 was
>   resolved by the "after backend verification" route this document prescribes.
>
> Its golden rules and prohibitions are still in force and are kept current elsewhere:
> [`Claude.md`](../../Claude.md) and [`CONTRIBUTING.md`](../../CONTRIBUTING.md). What each
> prescribed tool became is in
> [`COMPATIBILITY.md`](../01-program/COMPATIBILITY.md).

## Purpose
This document tells Claude Code or any similar coding agent how to build the Tunisia MCP family safely, mechanically, and in the correct order.

## Golden rules
1. Read the program-level docs first.
2. Read the relevant per-MCP spec second.
3. Implement one MCP at a time.
4. Prefer shared crates over copied code.
5. Never invent endpoints, schemas, or resource IDs that are not confirmed in the spec.
6. Treat every portal response as untrusted input.
7. Write tests before finalizing each server.

## Build sequence
### Phase 1: shared foundation
- Create the Rust workspace.
- Add `tn-mcp-common`.
- Add `tn-ckan-client`.
- Add logging, validation, rate limiting, and error types.

### Phase 2: Tier 1 CKAN servers
- Implement MCP-01.
- Implement MCP-02.
- Implement MCP-04.
- Implement MCP-05 with configurable path prefix.

### Phase 3: Tier 1 non-CKAN server
- Implement MCP-03 separately with XML parsing and attribution rules.

### Phase 4: Tier 3 adapters
- Implement MCP-07 file ingestion.
- Implement MCP-09 inventory register.
- Implement MCP-06 only after backend verification.
- Implement MCP-08 only after backend verification.

## Agent behavior
- Before coding, inspect the target spec file.
- Before adding new tools, check whether a generic tool already exists.
- Before adding a new crate, ask whether a shared crate can own the logic instead.
- Before finalizing, run unit tests, contract tests, and at least one smoke test.

## Do not
- Do not add write operations.
- Do not rely on dynamic tool registration as the core product design.
- Do not hardcode portal quirks into generic crates unless the spec proves they are permanent.
