# tunisia-gov-data-mcp Architecture Map

## 1. Repository purpose
This single repository contains the full Tunisia open-data MCP family: shared Rust crates, portal-specific servers, tests, fixtures, docs, packaging, and release automation.

## 2. Top-level layout
```text
tunisia-gov-data-mcp/
├── Cargo.toml
├── Cargo.lock
├── README.md
├── LICENSE
├── SECURITY.md
├── CONTRIBUTING.md
├── CHANGELOG.md
├── docs/
├── crates/
├── servers/
├── tests/
├── fixtures/
├── scripts/
├── .github/
└── output/
```

## 3. Functional layers
### Layer A — Shared foundation
Contains protocol glue, shared HTTP clients, validation, caching, logging, and common errors.

### Layer B — Portal adapters
Contains one adapter crate per MCP source portal.

### Layer C — Server binaries
Contains the runnable binaries that expose MCP tools to clients.

### Layer D — Tests and fixtures
Contains unit, integration, contract, conformance, and live smoke tests.

### Layer E — Docs and release ops
Contains program docs, per-MCP specs, maintenance docs, and release automation.

## 4. Recommended crate architecture
### 4.1 Shared crates
```text
crates/
├── mcp-common/
├── mcp-security/
├── ckan-client/
├── ins-client/
├── file-ingest/
├── html-crawl/
├── observability/
├── cache/
└── validation/
```

#### `mcp-common`
Shared protocol primitives, error types, and helper utilities.

#### `mcp-security`
Allowlists, path validation, rate limiting helpers, and safe defaults.

#### `ckan-client`
Reusable CKAN Action API and DataStore client with configurable base host and path prefix.

#### `ins-client`
XML request/response client for the INS statistics portal.

#### `file-ingest`
Spreadsheet/file parsing helpers for file-based portals.

#### `html-crawl`
HTML discovery and inventory crawling utilities.

#### `observability`
Structured logs, metrics helpers, tracing helpers.

#### `cache`
In-memory and disk cache abstractions.

#### `validation`
JSON Schema, SQL guard, input sanitation, and source-specific validation.

### 4.2 Server crates
```text
servers/
├── tn-datagovtn-mcp/
├── tn-agridata-mcp/
├── tn-ins-mcp/
├── tn-transport-mcp/
├── tn-openculture-mcp/
├── tn-interieur-mcp/
├── tn-environnement-mcp/
├── tn-industrie-mcp/
└── tn-registre-mcp/
```

Each server crate should be a thin orchestration layer that wires shared crates to portal-specific tools.

## 5. Binary strategy
### Option 1 — one bundled binary
A single `tunisia-gov-data-mcp` binary exposes a curated cross-portal tool surface.

### Option 2 — one binary per portal
Useful for testing, debugging, and specialist installation.

### Recommended strategy
Use both: one default bundled binary and optional portal-specific binaries built from the same workspace.

## 6. Tool-surface design
### Default bundled tool set
- search_tunisian_open_data
- get_dataset_metadata
- query_tabular_dataset
- get_official_statistics
- find_transport_stops
- list_public_data_inventory

### Portal-specific tools
Keep specialized tools inside their owning server crate.

## 7. State and cache boundaries
### Stateless by default
CKAN discovery and many read-only queries should remain stateless.

### Stateful where required
- INS catalogue cache.
- Environment file cache.
- Transport spatial index.
- Register inventory cache.
- Resource maps for MCP-02, MCP-04, MCP-05, and MCP-08.

### Rule
A stateful cache must have a single owner and clear refresh rules.

## 8. Tests directory map
```text
tests/
├── unit/
├── integration/
├── contract/
├── conformance/
├── smoke/
├── load/
└── security/
```

## 9. Fixtures directory map
```text
fixtures/
├── ckan/
├── ins/
├── html/
├── xlsx/
├── csv/
├── json/
└── sql/
```

## 10. Scripts directory map
```text
scripts/
├── refresh-resource-maps.sh
├── run-live-smoke-tests.sh
├── build-release.sh
└── package-oci.sh
```

## 11. Docs directory map
```text
docs/
├── README.md
├── ARCHITECTURE.md
├── TRANSPORTS.md
├── SECURITY-MODEL.md
├── COMPATIBILITY.md
├── TESTING-STRATEGY.md
├── DEPLOYMENT.md
├── OPERATIONS.md
├── OBSERVABILITY.md
├── PORTAL-MATRIX.md
├── ENDPOINT-REFERENCE.md
├── DATA-MODEL-REFERENCE.md
├── KNOWN-LIMITATIONS.md
├── RELEASE.md
├── CLAUDE-CODE-PLAYBOOK.md
├── CLAUDE-CODE-SETUP.md
├── CLAUDE-CODE-TASK-SPEC.md
├── CLAUDE-CODE-CHECKLIST.md
├── CLAUDE-CODE-REVIEW-RUBRIC.md
├── IMPLEMENTATION-WALKTHROUGH.md
├── PORTAL-BY-PORTAL-IMPLEMENTATION.md
├── RUST-SHARED-CRATES.md
├── RESOURCE-MAP-WORKFLOW.md
├── MCP-01-data-gov-tn.md
├── MCP-02-agridata-tn-2.md
├── MCP-03-ins-dataportal-3.md
├── MCP-04-data-transport-tn-4.md
├── MCP-05-openculture-gov-tn-5.md
├── MCP-06-opendata-interieur-gov-tn-6.md
├── MCP-07-environnement-gov-tn-7.md
├── MCP-08-data-industrie-gov-tn-8.md
├── MCP-09-registre-data-gov-tn-9.md
├── 00-MCP-FAMILY-MANIFEST.md
└── Documentation-Tree-Summary.md
```

## 12. GitHub Actions map
```text
.github/workflows/
├── ci.yml
├── live-smoke.yml
├── release.yml
├── security-scan.yml
└── docs-check.yml
```

### Workflow responsibilities
- `ci.yml`: format, lint, test, fixtures.
- `live-smoke.yml`: optional portal smoke tests.
- `release.yml`: build, sign, package, publish.
- `security-scan.yml`: dependency and vulnerability checks.
- `docs-check.yml`: validate documentation links and tree consistency.

## 13. Ownership model
### Shared crates owners
Platform/core maintainers.

### Server crates owners
Portal-specific maintainers or the same team if the repo is small.

### Docs owners
The architecture lead and documentation lead.

### Release owners
The maintainer responsible for signing and publishing artifacts.

## 14. Claude work order
1. Read `docs/00-MCP-FAMILY-MANIFEST.md`.
2. Read the program-level docs.
3. Read the target MCP spec.
4. Implement or revise shared crates first.
5. Implement the target server crate.
6. Add tests and fixtures.
7. Update docs.
8. Run release validation.

## 15. Recommended repo stance
This repo should behave like a **monorepo with clear internal boundaries**, not as a loose folder of unrelated projects.
