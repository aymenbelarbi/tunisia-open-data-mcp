# Known Limitations

## Purpose
This document records the current known uncertainties and constraints in the Tunisia MCP family.

## Current limitations
- MCP-06 backend is not fully confirmed.
- MCP-08 API prefix is not yet confirmed.
- MCP-07 depends on file discovery and parser safety.
- MCP-09 depends on HTML inventory stability.
- MCP-05 requires a special configurable action prefix.
- Dynamic tool registration should not be treated as universally reliable across clients.

## Operational consequence
Treat uncertain servers as conditional until verified. Prefer fail-closed behavior over guessing.
