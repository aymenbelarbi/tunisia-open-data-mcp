# tunisia-gov-data-mcp Deep Folder Architecture

## 1. Repository goals
This repository should be a durable monorepo for the Tunisia open-data MCP family, with a clean separation between source code, generated artifacts, documentation, fixtures, test assets, and release automation.

## 2. Top-level tree
```text
tunisia-gov-data-mcp/
├── Cargo.toml
├── Cargo.lock
├── README.md
├── LICENSE
├── CHANGELOG.md
├── CONTRIBUTING.md
├── SECURITY.md
├── CODEOWNERS
├── .gitignore
├── .editorconfig
├── docs/
├── crates/
├── servers/
├── tests/
├── fixtures/
├── scripts/
├── examples/
├── .github/
└── output/
```

## 3. Where every previously created doc goes
### Root-level docs
These are the highest-visibility files and should stay in the repository root.
- `README.md`
- `LICENSE`
- `CHANGELOG.md`
- `CONTRIBUTING.md`
- `SECURITY.md`
- `CODEOWNERS`

### Docs directory
All design, spec, build, ops, and reference docs should live under `docs/`.

## 4. Docs substructure
```text
docs/
├── 00-index/
│   ├── 00-MCP-FAMILY-MANIFEST.md
│   ├── DOCS-INDEX.md
│   └── Documentation-Tree-Summary.md
├── 01-program/
│   ├── README.md
│   ├── ARCHITECTURE.md
│   ├── TRANSPORTS.md
│   ├── SECURITY-MODEL.md
│   ├── COMPATIBILITY.md
│   └── TESTING-STRATEGY.md
├── 02-server-specs/
│   ├── MCP-01-data-gov-tn.md
│   ├── MCP-02-agridata-tn-2.md
│   ├── MCP-03-ins-dataportal-3.md
│   ├── MCP-04-data-transport-tn-4.md
│   ├── MCP-05-openculture-gov-tn-5.md
│   ├── MCP-06-opendata-interieur-gov-tn-6.md
│   ├── MCP-07-environnement-gov-tn-7.md
│   ├── MCP-08-data-industrie-gov-tn-8.md
│   └── MCP-09-registre-data-gov-tn-9.md
├── 03-build-playbook/
│   ├── CLAUDE-CODE-PLAYBOOK.md
│   ├── CLAUDE-CODE-SETUP.md
│   ├── CLAUDE-CODE-TASK-SPEC.md
│   ├── CLAUDE-CODE-CHECKLIST.md
│   ├── CLAUDE-CODE-REVIEW-RUBRIC.md
│   ├── IMPLEMENTATION-WALKTHROUGH.md
│   ├── PORTAL-BY-PORTAL-IMPLEMENTATION.md
│   ├── RUST-SHARED-CRATES.md
│   └── RESOURCE-MAP-WORKFLOW.md
├── 04-ops-reference/
│   ├── DEPLOYMENT.md
│   ├── OPERATIONS.md
│   ├── OBSERVABILITY.md
│   ├── PORTAL-MATRIX.md
│   ├── ENDPOINT-REFERENCE.md
│   ├── DATA-MODEL-REFERENCE.md
│   ├── KNOWN-LIMITATIONS.md
│   └── RELEASE.md
├── 05-architecture/
│   ├── repo-architecture.md
│   ├── dependency-matrix.md
│   ├── crate-boundaries.md
│   └── state-and-cache-policy.md
├── 06-runbooks/
│   ├── startup.md
│   ├── smoke-tests.md
│   ├── troubleshooting.md
│   ├── cache-refresh.md
│   └── incident-response.md
├── 07-reference/
│   ├── endpoint-catalog.md
│   ├── data-model-catalog.md
│   ├── portal-matrix.md
│   └── limitation-log.md
├── 08-generated/
│   ├── diagrams/
│   ├── tables/
│   └── exports/
└── 09-archive/
    ├── drafts/
    └── superseded/
```

## 5. Recommended placement for each previously created file
### 00-index
- `00-MCP-FAMILY-MANIFEST.md`
- `DOCS-INDEX.md`
- `Documentation-Tree-Summary.md`

### 01-program
- `README.md`
- `ARCHITECTURE.md`
- `TRANSPORTS.md`
- `SECURITY-MODEL.md`
- `COMPATIBILITY.md`
- `TESTING-STRATEGY.md`

### 02-server-specs
- `MCP-01-data-gov-tn.md`
- `MCP-02-agridata-tn-2.md`
- `MCP-03-ins-dataportal-3.md`
- `MCP-04-data-transport-tn-4.md`
- `MCP-05-openculture-gov-tn-5.md`
- `MCP-06-opendata-interieur-gov-tn-6.md`
- `MCP-07-environnement-gov-tn-7.md`
- `MCP-08-data-industrie-gov-tn-8.md`
- `MCP-09-registre-data-gov-tn-9.md`

### 03-build-playbook
- `CLAUDE-CODE-PLAYBOOK.md`
- `CLAUDE-CODE-SETUP.md`
- `CLAUDE-CODE-TASK-SPEC.md`
- `CLAUDE-CODE-CHECKLIST.md`
- `CLAUDE-CODE-REVIEW-RUBRIC.md`
- `IMPLEMENTATION-WALKTHROUGH.md`
- `PORTAL-BY-PORTAL-IMPLEMENTATION.md`
- `RUST-SHARED-CRATES.md`
- `RESOURCE-MAP-WORKFLOW.md`

### 04-ops-reference
- `DEPLOYMENT.md`
- `OPERATIONS.md`
- `OBSERVABILITY.md`
- `PORTAL-MATRIX.md`
- `ENDPOINT-REFERENCE.md`
- `DATA-MODEL-REFERENCE.md`
- `KNOWN-LIMITATIONS.md`
- `RELEASE.md`

## 6. What to keep at repo root
These should remain root-visible because they are high-trust, high-traffic files.
- `README.md`
- `LICENSE`
- `CHANGELOG.md`
- `CONTRIBUTING.md`
- `SECURITY.md`
- `CODEOWNERS`
- `.gitignore`
- `.editorconfig`

## 7. Source code folders
### `crates/`
Shared, reusable Rust libraries only.

### `servers/`
One binary crate per MCP server, plus optional bundled entrypoints.

### `tests/`
Repository-wide test harnesses, protocol tests, and end-to-end suites.

### `fixtures/`
Recorded responses, schemas, sample rows, HTML snapshots, and file fixtures.

### `scripts/`
Maintenance and release helpers.

### `examples/`
Sample client configs, prompts, and local usage examples.

## 8. Suggested deeper subfolders
### Under `crates/`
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

### Under `servers/`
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

### Under `tests/`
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

### Under `fixtures/`
```text
fixtures/
├── ckan/
├── ins/
├── html/
├── xlsx/
├── csv/
├── json/
├── xml/
└── sql/
```

### Under `scripts/`
```text
scripts/
├── refresh-resource-maps.sh
├── run-live-smoke-tests.sh
├── build-release.sh
├── package-oci.sh
└── validate-doc-tree.sh
```

### Under `examples/`
```text
examples/
├── claude-desktop/
├── cursor/
├── cli/
└── prompts/
```

## 9. Docs folder additions you should consider
The current docs set is sufficient, but the following folders add breadth and maintainability.

### `05-architecture/`
For repo-wide technical decisions that are too large for `ARCHITECTURE.md`.

### `06-runbooks/`
For operational procedures that should be executable by humans.

### `07-reference/`
For compact lookup docs derived from the main specs.

### `08-generated/`
For diagrams, tables, and exported artifacts produced during research or release.

### `09-archive/`
For deprecated drafts and superseded plans that should remain discoverable but clearly inactive.

## 10. Rules for file placement
- Stable human-facing docs go under `docs/`.
- Generated artifacts go under `docs/08-generated/` or `output/` during work, but only finalized materials should be committed.
- Deprecated or replaced files go under `docs/09-archive/`.
- Root should stay minimal and high-trust.
- Per-MCP specs should never be buried inside portal code folders.

## 11. Practical recommendation
If you want maximum clarity for Claude and humans, use these committed docs folders first:
- `docs/00-index/`
- `docs/01-program/`
- `docs/02-server-specs/`
- `docs/03-build-playbook/`
- `docs/04-ops-reference/`
- `docs/05-architecture/`
- `docs/06-runbooks/`
- `docs/07-reference/`

The `08-generated/` and `09-archive/` folders can be added later if the repo grows.
