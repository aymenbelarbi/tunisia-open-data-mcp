# Shared Rust Crates

## Purpose
This document explains the crates that should be shared across the Tunisia MCP family.

## The eleven crates in `crates/`

All implemented. Regenerate this table from `crates/*/Cargo.toml` rather than editing it;
the inventory with dependency edges is in
[`repo-architecture.md`](../05-architecture/repo-architecture.md).

| Crate | Responsibility |
|---|---|
| `tn-mcp-common` | Protocol glue over `rmcp` 3.1, error taxonomy, `ResultEnvelope`, `Caveat`, deterministic catalogs |
| `tn-mcp-security` | Cache-key and identifier validation, `SafeKey`, payload caps, log redaction |
| `tn-observability` | Structured logs to stderr, per-tool metrics, six portal-drift signals |
| `tn-http` | Pinned TLS intermediates, retry with backoff, per-portal rate limiting, host allowlist |
| `tn-cache` | Memory and disk caches, single-owner lock, complete-vs-partial publication |
| `tn-mcp-remote` | Streamable HTTP transport, bearer authentication, health probes, graceful drain |
| `tn-ckan-client` | CKAN Action API across versions 2.5.3–2.10.4 with runtime capability detection |
| `tn-ins-client` | Prognoz plain-XML-over-HTTP client, XXE-safe — **and the four INS tools** |
| `tn-tabular` | XLSX/XLS/CSV ingestion under size and format limits |
| `tn-html-crawl` | HTML discovery for the TYPO3 portal — **and the two environment tools** |
| `tn-ckan-server` | **Seventeen of the twenty-three tools.** Four portals share it, differing only by profile |

Four changes from the original list, each driven by something measured:

- **`tn-file-ingest` is now `tn-tabular`.** The name reflects what it does and its promotion
  from a Tier-3 concern to a core dependency: only 7.5% of the national catalog is
  DataStore-queryable, so reading XLSX and CSV resources is the primary row-access path,
  not a fallback.
- **`tn-http` is new.** The family needs one place that owns the pinned Sectigo
  intermediate for `*.data.gov.tn`, retry policy for three measurably flaky hosts, and the
  deliberate plaintext-HTTP exception for the two portals that serve no TLS. Spreading
  those decisions across portal clients would guarantee they drift.
- **`tn-ckan-server` is new.** Four portals differ only by base URL, capability set and
  notes, so the tool surface is written once and parameterised by a profile. It lives in
  `crates/` rather than `servers/` precisely so five binaries can depend on it; each of
  them is now 26–29 lines.
- **`tn-mcp-remote` is new.** Streamable HTTP, edge authentication and health probes are
  identical across every binary, and the one thing that must never vary by server is
  whether authentication can be turned off.

`tn-validation` was never built: its job — input sanitation and identifier shapes — is in
`tn-mcp-security`, where it is next to the redaction and budget code that shares its
threat model. A separate crate would have split one concern across two.

There is deliberately **no `sqlguard` crate**: `datastore_search_sql` returns HTTP 500 on
data.gov.tn, so there is no SQL surface to guard.

## Design rules
- Shared crates must not contain portal-specific business rules.
- Portal-specific data shapes belong in server crates or domain crates.
- Shared crates should expose small, stable APIs.
- Keep transport and serialization concerns reusable.

## Ownership rules
If a rule applies to more than one MCP and is stable, it belongs in a shared crate.
