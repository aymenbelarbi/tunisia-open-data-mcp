# Architecture Overview

## Purpose
This document defines the shared architecture for the Tunisia MCP family. It describes what is common across every server and what must vary by portal.

Ten portals are specified in `docs/02-server-specs/`; seven binaries are built, from three server-side crates. See [`repo-architecture.md`](../05-architecture/repo-architecture.md) for the current inventory and [`PORTAL-MATRIX.md`](../04-ops-reference/PORTAL-MATRIX.md) for why the rest are not built.

## Design goals
- Keep the codebase modular and testable.
- Minimize duplicated protocol and HTTP code.
- Make local desktop use simple.
- Allow remote deployment when needed.
- Contain stateful crawling and cache refresh logic.

## Recommended project model
Use one Rust workspace with shared crates for protocol glue, CKAN access, INS access, parsing, caching, logging, and security controls.

## Shared architectural layers
1. Transport adapter.
2. MCP tool/resource registry.
3. Domain services.
4. External integration adapters.
5. Cache/state layer where needed.

## Server shapes
### Stateless servers
These are CKAN-backed servers that mostly proxy read operations and normalize catalog or tabular data.

### Stateful servers
These are servers that cache catalogs, crawl files, or maintain refreshed indexes.

### Mixed servers
These combine stateless query paths with a small stateful cache or index.

## Packaging model
The default distribution should be one bundled Tunisia server plus optional portal-specific binaries for debugging and specialist use.

## Runtime model
- Local desktop: stdio.
- Team/shared deployment: Streamable HTTP.
- Optional local daemon only for cache-heavy components.

## Non-goals
- Do not require microservices.
- Do not make dynamic tool registration a core dependency.
- Do not couple domain logic directly to the MCP SDK.
