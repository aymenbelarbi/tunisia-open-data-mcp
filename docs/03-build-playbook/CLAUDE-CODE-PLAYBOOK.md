# Claude Code Playbook for Tunisia MCPs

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
