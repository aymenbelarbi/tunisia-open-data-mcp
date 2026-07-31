# Shared Rust Crates

## Purpose
This document explains the crates that should be shared across the Tunisia MCP family.

## Recommended shared crates
- `tn-mcp-common`
- `tn-ckan-client`
- `tn-ins-client`
- `tn-file-ingest`
- `tn-html-crawl`
- `tn-mcp-security`
- `tn-cache`
- `tn-observability`

## Design rules
- Shared crates must not contain portal-specific business rules.
- Portal-specific data shapes belong in server crates or domain crates.
- Shared crates should expose small, stable APIs.
- Keep transport and serialization concerns reusable.

## Ownership rules
If a rule applies to more than one MCP and is stable, it belongs in a shared crate.
