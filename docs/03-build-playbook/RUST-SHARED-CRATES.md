# Shared Rust Crates

## Purpose
This document explains the crates that should be shared across the Tunisia MCP family.

## Shared crates (scaffolded, `crates/`)

| Crate | Responsibility |
|---|---|
| `tn-mcp-common` | Protocol glue over `rmcp` 3.1, tool registry, error taxonomy, deterministic catalogs |
| `tn-mcp-security` | Host allowlists, payload caps, log redaction |
| `tn-http` | Pinned TLS intermediates, retry with backoff, per-portal rate limiting |
| `tn-ckan-client` | CKAN Action API across versions 2.5.3–2.10.4 with runtime capability detection |
| `tn-ins-client` | Prognoz plain-XML-over-HTTP client, XXE-safe |
| `tn-tabular` | XLSX/XLS/CSV ingestion under size and format limits |
| `tn-html-crawl` | HTML discovery for the CakePHP, Django and TYPO3 portals |
| `tn-cache` | Memory and disk caches with single-owner refresh |
| `tn-observability` | Structured logs, per-tool metrics, portal-drift signals |

Two changes from the original list, both driven by reconnaissance:

- **`tn-file-ingest` is now `tn-tabular`.** The name reflects what it does and its promotion
  from a Tier-3 concern to a core dependency: only 7.5% of the national catalog is
  DataStore-queryable, so reading XLSX and CSV resources is the primary row-access path,
  not a fallback.
- **`tn-http` is new.** The family needs one place that owns the pinned Sectigo
  intermediate for `*.data.gov.tn`, retry policy for three measurably flaky hosts, and the
  deliberate plaintext-HTTP exception for the two portals that serve no TLS. Spreading
  those decisions across portal clients would guarantee they drift.

There is deliberately **no `sqlguard` crate**: `datastore_search_sql` returns HTTP 500 on
data.gov.tn, so there is no SQL surface to guard.

## Design rules
- Shared crates must not contain portal-specific business rules.
- Portal-specific data shapes belong in server crates or domain crates.
- Shared crates should expose small, stable APIs.
- Keep transport and serialization concerns reusable.

## Ownership rules
If a rule applies to more than one MCP and is stable, it belongs in a shared crate.
