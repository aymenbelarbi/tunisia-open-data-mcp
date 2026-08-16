# tn-gov-data-mcp Architecture Map

**This document is derived from the tree.** Every list below — crates, binaries, tools,
scripts, workflows — is a transcription of what exists, not a plan for what should. When
they disagree, the tree is right and this file is a bug. Regenerate from
`crates/*/Cargo.toml`, `servers/*/Cargo.toml`, `scripts/`, `.github/workflows/` and
`tests/conformance/golden/tool-surface.txt` rather than editing by hand.

<!-- derived-stamp:start -->
Derived from the tree: 11 crates, 8 binaries, 25 tools,
6 scripts, 7 workflows, 8 conformance suites.

Regenerate with `./scripts/regenerate-inventories.sh`.
`cargo test -p tn-conformance --test derived_docs` fails when this file is stale.
<!-- derived-stamp:end -->

## 1. Repository purpose

One repository holding the whole Tunisia open-data MCP family: shared Rust crates,
portal servers, tests, fixtures, docs, packaging and release automation.

## 2. Top-level layout

```text
tn-gov-data-mcp/
├── Cargo.toml            workspace: resolver 3, edition 2024, MSRV 1.88
├── Cargo.lock
├── rust-toolchain.toml   pins 1.94
├── deny.toml             cargo-deny policy
├── .cargo/               registry and build configuration
├── Dockerfile            static binaries in a distroless image
├── README.md  LICENSE  CHANGELOG.md  CONTRIBUTING.md  SECURITY.md
├── CODE_OF_CONDUCT.md  CODEOWNERS  Claude.md
├── crates/               11 library crates
├── servers/              8 binaries
├── tests/                cross-cutting suites; only `conformance/` is populated
├── fixtures/             recorded upstream responses
├── examples/             client configuration and prompt sets
├── scripts/
├── docs/
└── .github/
```

There is no `output/` directory. Release artifacts are produced into `dist/` by
`scripts/package-release.sh` and are not committed.

## 3. Functional layers

| Layer | Holds | Crates |
|---|---|---|
| A — Foundation | Protocol glue, HTTP, security, cache, observability | `tn-mcp-common`, `tn-http`, `tn-mcp-security`, `tn-cache`, `tn-observability`, `tn-mcp-remote` |
| B — Portal adapters | One client per upstream protocol | `tn-ckan-client`, `tn-ins-client`, `tn-tabular`, `tn-html-crawl` |
| C — Servers | The MCP tool surface | `tn-ckan-server`, plus the tool modules inside `tn-ins-client` and `tn-html-crawl` |
| D — Binaries | Process entry points; portal selection only | `servers/*` |
| E — Tests, docs, release | Conformance, fixtures, specs, packaging | `tests/`, `docs/`, `scripts/`, `.github/` |

Layer C is not uniform, and that is deliberate. The four CKAN portals differ only by
profile, so one server crate serves all four. INS and the environment ministry each have
a single consumer, so their tools live in their own client crate rather than in a
one-portal server crate that would exist only for symmetry.

## 4. Crates

### 4.1 The eleven library crates

| Crate | Owns | Depends on (internal) |
|---|---|---|
| `tn-mcp-common` | Error taxonomy (protocol vs tool), `ResultEnvelope`, `Caveat`, `ServerIdentity`, dispatch instrumentation | `tn-observability` |
| `tn-mcp-security` | Cache-key and identifier validation, `SafeKey`, redaction, `Budget`, untrusted-text capping | — |
| `tn-observability` | Structured logging to stderr, per-tool metrics, six portal-drift signals, `CallId` | — |
| `tn-http` | Shared HTTP client: pinned TLS intermediates, retry with backoff, per-portal rate limiting, host allowlist | `tn-mcp-common` |
| `tn-cache` | Memory and disk caches, single-owner lock, complete-vs-partial publication, staleness | `tn-mcp-security` |
| `tn-mcp-remote` | Streamable HTTP transport, bearer authentication, health probes, graceful drain | `tn-observability` |
| `tn-ckan-client` | CKAN Action API across 2.5.3–2.10.4 with runtime capability detection | `tn-mcp-common`, `tn-http` |
| `tn-ins-client` | Plain-XML-over-HTTP for the INS Prognoz portal, XXE-safe; **and the four INS tools** | `tn-cache`, `tn-mcp-common`, `tn-observability`, `tn-mcp-security`, `tn-http` |
| `tn-tabular` | XLSX/XLS/CSV ingestion with inferred types and header confidence | `tn-mcp-common` |
| `tn-html-crawl` | HTML discovery for portals with no API; **and the environment and interior tools** | `tn-cache`, `tn-mcp-common`, `tn-observability`, `tn-mcp-security`, `tn-tabular`, `tn-http` |
| `tn-ckan-server` | **Seventeen of the twenty-five tools.** Portal profiles, registry, discovery, rows, the culture and transport resource maps, climate stations | `tn-cache`, `tn-ckan-client`, `tn-http`, `tn-mcp-common`, `tn-mcp-remote`, `tn-observability`, `tn-mcp-security`, `tn-tabular` |

### 4.2 The eight binaries

| Binary | Portals served | Tools | Depends on |
|---|---|---|---|
| `tn-opendata-mcp` | all four CKAN portals — **the default artifact** | 17 | `tn-ckan-server` |
| `tn-datagovtn-mcp` | `catalog.data.gov.tn` | 17 | `tn-ckan-server` |
| `tn-agridata-mcp` | `catalog.agridata.tn` | 17 | `tn-ckan-server` |
| `tn-transport-mcp` | `catalogue-data.transport.tn` | 17 | `tn-ckan-server` |
| `tn-openculture-mcp` | `www.openculture.gov.tn` | 17 | `tn-ckan-server` |
| `tn-ins-mcp` | `dataportal.ins.tn` | 4 | `tn-ins-client`, `tn-mcp-remote`, `tn-observability` |
| `tn-environnement-mcp` | `www.environnement.gov.tn` | 2 | `tn-html-crawl`, `tn-mcp-remote`, `tn-observability` |
| `tn-interieur-mcp` | `opendata.interieur.gov.tn` | 2 | `tn-html-crawl`, `tn-mcp-remote`, `tn-observability` |

Each binary is 26–59 lines: initialise logging, choose a transport, choose portals. All
substance is in the library crates, which is what makes the conformance suite able to
build every server in-process with no network.

MCP-06 (interior) is built: `tn-interieur-mcp` landed in M5. No binary exists for MCP-08
(industrie), MCP-09 (registre) or MCP-10 (openbaladiati) — see
`docs/04-ops-reference/PORTAL-MATRIX.md` for why, and note that MCP-08's
`catalog.industrie.gov.tn` was measured on 2026-08-16 answering 301 to its own URL.

## 5. Binary strategy

Both shapes ship, from one workspace: `tn-opendata-mcp` bundles the four CKAN portals,
and four single-portal CKAN binaries exist for debugging and specialist installs. The
three non-CKAN portals — INS, environment and interior — each have their own binary
because they share no client with the CKAN four. The bundle
is not merely convenient — because the national catalog harvests the sector portals, it
can answer from a sibling when one portal is down, which a single-portal binary cannot.

## 6. Tool surface

Twenty-five tools. The list is pinned by
[`tests/conformance/golden/tool-surface.txt`](../../tests/conformance/golden/tool-surface.txt),
which fails CI on any rename, and the counts are asserted against the README.

| Server | Tools |
|---|---|
| `tn-opendata-mcp` | `find_crop_production_data`, `find_cultural_events`, `find_cultural_sites`, `find_taxi_lines`, `find_transport_stops`, `find_water_resource_data`, `get_climate_observations`, `get_dataset_metadata`, `get_resource_schema`, `list_climate_stations`, `list_organizations`, `list_portals`, `list_themes`, `query_tabular_dataset`, `read_pdf_resource`, `read_tabular_resource`, `search_tunisian_open_data` |
| `tn-ins-mcp` | `describe_ins_cube`, `get_ins_observations`, `list_ins_cubes`, `search_ins_indicators` |
| `tn-environnement-mcp` | `list_environment_inventories`, `read_environment_inventory` |
| `tn-interieur-mcp` | `get_interior_dataset`, `search_interior_datasets` |

Portal-specific tools stay in their owning crate. The culture, transport and climate
tools live in `tn-ckan-server` rather than in per-portal crates because they are CKAN
calls against the same client — a different resource map is not a different protocol.

Two shapes of portal-specific tool, chosen by measurement rather than preference:

| Shape | Used by | Because |
|---|---|---|
| **Pinned resource map** (a committed TOML) | culture, transport | Their portals return a different schema from almost every resource — 87 and 110 distinct ones. Nothing can be resolved at call time. |
| **Resolved at call time** | climate | Agridata has 151 distinct schemas overall, but its 28 `station-climatique-*` datasets all share one. A map would be a file to maintain for no benefit. |

## 7. State and cache boundaries

Stateless by default: CKAN discovery and row queries hold nothing between calls.

Stateful where the cost is real:

| Cache | Where | Policy |
|---|---|---|
| INS catalogue and indicator dictionary | `tn-ins-client` | Disk when `TN_INS_CACHE_DIR` is set, memory otherwise. 67 KB + 2.3 MB from a slow portal. |
| Parsed spreadsheets | `tn-ckan-server`, `tn-html-crawl` | Memory, TTL from `tn_cache::policy::presets` |
| Culture and transport resource maps | `crates/tn-ckan-server/resources/{openculture,transport}.toml` | Committed, not cached — revalidated by a live test |

Rules, enforced structurally rather than by convention: a stateful cache has a single
owner (`DiskStore::open` takes a lockfile), and a partial result cannot be published —
`insert_complete` is the only way in. See
[`state-and-cache-policy.md`](./state-and-cache-policy.md).

## 8. Tests

<!-- derived-tests:start -->
```text
tests/
└── conformance/          the only top-level suite
    ├── golden/tool-surface.txt
    └── tests/
        ├── archive_readme.rs
        ├── derived_docs.rs
        ├── instrumentation.rs
        ├── protocol.rs
        ├── provenance.rs
        ├── read_only.rs
        ├── release_tag.rs
        └── sanitisation.rs
```
<!-- derived-tests:end -->

`contract/`, `integration/`, `load/`, `security/`, `smoke/` and `unit/` were M1 scaffolding
holding nothing but `.gitkeep`, and empty directories named after test categories imply
coverage that does not exist — the opposite of what a test tree is for. They are removed;
recreate one when there is a test to put in it.

Per-crate tests live beside their crate in `crates/*/tests/`, which is where most of the
suite is. Only the cross-cutting checks that compare servers *against each other* earn a
top-level home.

Live portal tests are feature-gated behind `live-tests` and `#[ignore]`, never in
required CI — several portals are measurably flaky and would produce false failures.

## 9. Fixtures

<!-- derived-fixtures:start -->
```text
fixtures/
├── ckan/     15 files
├── csv/      2 files
├── html/     2 files
├── ins/      15 files
├── json/     1 file
├── portals/  3 files
├── tls/      1 file
├── xlsx/     2 files
└── xml/      1 file
```
<!-- derived-fixtures:end -->

What each holds, which the tree does not state: `ckan/` is recorded Action API and DataStore
responses plus the 87-resource survey; `ins/` is GetData / GetDataBorders request+response
pairs; `html/` is ministry pages for the crawl tests; `xlsx/` is real upstream spreadsheets
including the malformed ones; `portals/` is the concurrency-ladder measurements
`rate_evidence.rs` checks the configured rates against; `tls/` is the recorded certificate
chain `tuntrust_chain.rs` replays with no network.

There is no `fixtures/sql/` — `datastore_search_sql` returns HTTP 500 upstream and is
never called, so there is nothing to record.

## 10. Scripts

<!-- derived-scripts:start -->
| Script | Does |
|---|---|
| `check-docs.sh` | Validate the documentation tree. |
| `check-release-tag.sh` | Decide whether a version may be tagged, and print the tag message. |
| `package-release.sh` | Build and archive the release binaries for one target. |
| `readme-for-archive.sh` | Rewrite README.md for the copy that ships *inside* a release archive. |
| `regenerate-inventories.sh` | Rewrite the derived inventory regions of the architecture docs from the tree. |
| `survey-portal.sh` | Survey a CKAN portal's DataStore schemas over curl. |
<!-- derived-scripts:end -->

Resource-map *validation* is a live test
(`cargo test -p tn-ckan-server --features live-tests --test resource_map_live`) rather
than a script, because it needs to assert, not just report. `survey-portal.sh` is the
opposite: pure recording, and a script because it must work where the Rust client cannot —
behind a TLS-intercepting proxy that rustls refuses and OpenSSL accepts. The fixtures it
writes carry that provenance in their own header. Release build and OCI
packaging are workflow steps in `release.yml`.

## 11. Docs

The authoritative map is [`docs/00-index/DOCS-INDEX.md`](../00-index/DOCS-INDEX.md), and
it is enforced in both directions by `scripts/check-docs.sh`. It is not duplicated here —
a second copy of a file listing is exactly the thing that went stale in this document
before.

## 12. GitHub Actions

<!-- derived-workflows:start -->
| Workflow | Name | Runs on |
|---|---|---|
| `ci.yml` | CI | push to `main`, pull request, manual |
| `docs-check.yml` | Docs check | push to `main`, pull request, manual |
| `portal-characterisation.yml` | Portal characterisation | manual |
| `portal-drift.yml` | Portal drift | schedule `0 6 * * 1`, manual |
| `release.yml` | Release | tag `v*`, manual |
| `security-scan.yml` | Security scan | push to `main`, pull request, schedule `17 6 * * 1`, manual |
| `tag.yml` | Tag a release | manual |
<!-- derived-workflows:end -->

There is no `live-smoke.yml`. Live portal *tests* are the `live-tests` feature, run
deliberately before a release rather than in required CI, because several portals return 503
for minutes at a time and would produce false failures. `portal-drift.yml` is a different
thing and is scheduled: it reports on pinned resource ids rather than gating a build. The
triggers column above is read from each workflow's `on:` block, so that distinction cannot
drift again — an earlier version of this paragraph claimed nothing here ran on a schedule
while `portal-drift.yml` already carried a weekly cron.

## 13. Ownership

See [`CODEOWNERS`](../../CODEOWNERS). Shared crates and release signing sit with the core
maintainers; specs sit with whoever last probed the portal.

## 14. Work order

1. Read [`docs/00-index/00-MCP-FAMILY-MANIFEST.md`](../00-index/00-MCP-FAMILY-MANIFEST.md).
2. Read [`RECON-2026-08.md`](../07-reference/RECON-2026-08.md) before trusting any
   endpoint claim.
3. Read the target spec in `docs/02-server-specs/`.
4. Change shared crates first, then the portal crate, then the binary.
5. Add tests and fixtures in the same commit as the behaviour.
6. Update the docs the change makes wrong — including this file, if it touches the
   inventory.
7. `cargo test --workspace && cargo test --workspace --doc && ./scripts/check-docs.sh`.

## 15. Repo stance

A monorepo with enforced internal boundaries, not a folder of related projects. The
boundaries are checked: `dependency-matrix.md` states who may depend on whom,
`unsafe_code = "forbid"` and the denied clippy lints apply workspace-wide, and CI greps
for the shortcuts that would quietly undo the security model.
