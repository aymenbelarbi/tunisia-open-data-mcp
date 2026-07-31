# Resource Map Workflow

## Purpose
This document defines how resource maps and column mappings should be created and maintained.

## When resource maps are needed
- MCP-02
- MCP-04
- MCP-05
- MCP-08 if confirmed

## Workflow
1. Discover candidate datasets.
2. Confirm resource IDs.
3. Inspect schemas.
4. Map raw fields to normalized fields.
5. Commit `resources.toml` or equivalent.
6. Add tests for the mapping.
7. Revalidate when upstream schemas drift.

## Rules
- Never guess field names in production code.
- Keep raw names and normalized names visible in the mapping file.
- Fail clearly when a mapped resource disappears.
- Keep the mapping file small and reviewable.
