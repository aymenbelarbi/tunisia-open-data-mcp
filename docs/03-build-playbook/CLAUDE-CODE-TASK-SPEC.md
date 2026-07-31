# Claude Code Task Specification

## Purpose
This document tells Claude Code exactly how to turn a server spec into implementation work.

## Task format
Every implementation task should include:
- target MCP file,
- target crate or module,
- endpoint and schema references,
- tool names to implement,
- tests required,
- done criteria.

## Suggested task lifecycle
1. Read the per-MCP spec.
2. Identify shared dependencies.
3. Implement client or parser code.
4. Implement tool registration.
5. Add validation.
6. Add tests.
7. Run formatting and linting.
8. Run smoke tests.
9. Update docs.

## Required task types
- Foundation tasks.
- Adapter tasks.
- Tool tasks.
- Test tasks.
- Release tasks.
- Maintenance tasks.

## Output expectations
Claude Code should produce small, reviewable diffs rather than large undifferentiated rewrites.
