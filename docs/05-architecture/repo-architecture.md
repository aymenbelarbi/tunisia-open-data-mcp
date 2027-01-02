# Tunisia Open Data MCP Architecture Map

This page maps the repository: its layout, crates, binaries, tools, tests, fixtures, scripts, workflows and branches. A
contributor reads it to find where a change belongs.

The lists are derived from the tree by `./scripts/regenerate-inventories.sh`, which reads `crates/*/Cargo.toml`,
`servers/*/Cargo.toml`, `scripts/`, `.github/workflows/` and `tests/conformance/golden/tool-surface.txt`. Do not edit them
by hand. When the document and the tree disagree, the tree is right and this file is a bug.

<!-- derived-stamp:start -->
Derived from the tree: 16 crates, 10 binaries, 52 tools,
27 scripts, 8 workflows, 110 conformance suites.

Regenerate with `./scripts/regenerate-inventories.sh`.
`cargo test -p tn-conformance --test derived_docs` fails when this file is stale.
<!-- derived-stamp:end -->

## 1. Repository purpose

One repository holding the whole Tunisia open-data MCP family: shared Rust crates,
portal servers, tests, fixtures, docs, packaging and release automation.

## 2. Top-level layout

```text
tunisia-open-data-mcp/
├── Cargo.toml            workspace: resolver 3, edition 2024, MSRV 1.89
├── Cargo.lock
├── rust-toolchain.toml   pins 1.94
├── deny.toml             cargo-deny policy
├── .cargo/               registry and build configuration
├── Dockerfile            static binaries in a scratch image, with a CA bundle
├── docker-bake.hcl       builds that image for x86_64 and ARM
├── README.md  LICENSE  DATA-NOTICES.txt  CHANGELOG.md  CONTRIBUTING.md  SECURITY.md
├── CODE_OF_CONDUCT.md  CODEOWNERS  CLAUDE.md
├── crates/               library crates; § 4.1 lists them
├── servers/              one binary per directory; § 4.2 lists them
├── tests/                conformance/ is the build's suite; the others are run by hand:
│                         the protocol's official suite, two SDK clients, questions to an assistant
├── fuzz/                 cargo-fuzz targets for every parser of portal files; its own workspace
├── fixtures/             recorded upstream responses
├── examples/             client configuration and prompt sets
├── scripts/
├── docs/
└── .github/
```

There is no `output/` directory. Release artifacts are produced into `dist/` by
`scripts/package-release.sh` and are not committed.

## 3. Functional layers

![Five layers, and a crate uses only layers below its own. Programs: five read catalogues through tn-ckan-server, tn-publications-mcp uses tn-publications, the environment and Interior programs use tn-html-crawl, and tn-ins-mcp uses tn-ins-client. Tools: those four crates; tn-publications also uses tn-html-crawl. Ways in and out: tn-ckan-client reads the catalogues' interface and tn-mcp-remote serves MCP over HTTP. Shared work: tn-http makes every request, tn-cache keeps answers, tn-tabular reads files, tn-geo knows points and units. Ground: tn-mcp-common, tn-observability and tn-mcp-security. Each box says what the crate does and which crates use it.](../assets/diagrams/crate-layers.svg)

| Layer | Holds | Where |
|---|---|---|
| 5 Programs | Process entry points; the choice of a portal | `servers/*` |
| 4 Tools | What an assistant can call | `tn-ckan-server`, `tn-geo-server`, and the tool modules inside `tn-html-crawl`, `tn-ins-client` and `tn-publications` |
| 3 Ways in and out | The catalogues' interface, and MCP over HTTP | `tn-ckan-client`, `tn-mcp-remote` |
| 2 Shared work | Requests, kept answers, files, places | `tn-http`, `tn-cache`, `tn-tabular`, `tn-geo` |
| 1 Ground | Answers and errors, log and counters, limits | `tn-mcp-common`, `tn-observability`, `tn-mcp-security` |
| Beside the layers | Tests, documents, release | `tests/`, `docs/`, `scripts/`, `.github/` |

Layer 4 is not uniform, and that is deliberate. The five CKAN portals differ only by
profile, so one server crate serves all of them. INS and the environment ministry each have
a single consumer, so their tools live in their own client crate rather than in a
one-portal server crate that would exist only for symmetry. The geography is split because its
core has two users: `tn-geo` measures and looks up for the place tools of `tn-ckan-server` as
well, and `tn-geo-server` holds the tools of `tn-geo-mcp`.

## 4. Crates

### 4.1 Library crates

<!-- derived-crates:start -->
| Crate | Owns | Depends on (internal) |
|---|---|---|
| `tn-geo-grid` | The value of one cell of a grid file (GeoTIFF), read from a few of its bytes: the caller fetches the parts this crate asks for. | — |
| `tn-mcp-security` | Payload caps, portal-text sanitisation, cache-key validation and log redaction. Security decisions live here, never in the model. | — |
| `tn-observability` | Structured logging to stderr, per-tool metrics, call identifiers, and the portal-drift signals a server emits when a portal changes under it. | `tn-mcp-security` |
| `tn-cache` | Memory and disk caches with a single-owner refresh lock, complete-versus-partial publication, and explicit staleness rules. Values are shared, never copied, and a cache can be bounded in bytes as well as in entries. | `tn-mcp-security`, `tn-observability` |
| `tn-mcp-common` | Shared MCP glue for the Tunisia open-data servers: the protocol-versus-tool error taxonomy, result envelopes and caveats, server identity, accent folding for portal text, and the instrumented dispatch every tool call passes through. | `tn-mcp-security`, `tn-observability` |
| `tn-geo` | Geography of Tunisia without a network: coordinates, distance, the areas that contain a point, and the recorded reference data behind them. | `tn-mcp-common` |
| `tn-http` | Shared HTTP client: host and port allowlist, public-address check on resolution, pinned TLS intermediates, retry with backoff, per-portal rate limiting. | `tn-mcp-common`, `tn-mcp-security`, `tn-observability` |
| `tn-tabular` | Safe reading of XLSX, XLS, CSV and TSV tables with inferred column types and header confidence, and text extraction from PDFs that have a text layer. Reaches the ~96% of catalog resources DataStore does not index. | `tn-mcp-common`, `tn-mcp-security` |
| `tn-ckan-client` | CKAN Action API client spanning versions 2.5.3 through 2.11.7 with runtime capability detection. | `tn-http`, `tn-mcp-common`, `tn-mcp-security` |
| `tn-geo-server` | The geography tools: units of Tunisia by name or code, the units a point is in, and what each recorded layer holds, each answer with its sources. | `tn-cache`, `tn-geo`, `tn-geo-grid`, `tn-http`, `tn-mcp-common`, `tn-mcp-security`, `tn-observability`, `tn-tabular` |
| `tn-html-crawl` | HTML discovery and crawling for the Tunisian portals that expose no API (CakePHP, Django, TYPO3), and the environment and interior MCP servers built on them. | `tn-cache`, `tn-geo`, `tn-http`, `tn-mcp-common`, `tn-mcp-security`, `tn-observability`, `tn-tabular` |
| `tn-ins-client` | Plain-XML-over-HTTP client for the INS Prognoz statistics portal, XXE-safe by construction, and the MCP server built on it. | `tn-cache`, `tn-http`, `tn-mcp-common`, `tn-mcp-security`, `tn-observability` |
| `tn-mcp-remote` | Streamable HTTP transport for the Tunisia open-data MCP servers: bearer authentication at the edge, health probes and graceful drain. | `tn-http`, `tn-observability` |
| `tn-ckan-server` | The CKAN MCP server as a library: portal profiles and registry, dataset discovery, row queries, the culture and transport resource maps, and climate stations. Five portals share one implementation. | `tn-cache`, `tn-ckan-client`, `tn-geo`, `tn-http`, `tn-mcp-common`, `tn-mcp-remote`, `tn-mcp-security`, `tn-observability`, `tn-tabular` |
| `tn-publications` | Tunisian public bodies that publish files on their own sites: which publications there are, how their tables and texts are read, and the MCP server that answers from them. | `tn-cache`, `tn-html-crawl`, `tn-http`, `tn-mcp-common`, `tn-mcp-security`, `tn-observability`, `tn-tabular` |
| `tn-relay` | The second way to a Tunisian site: a small service for a machine in Tunisia that reads the recorded public sites for a program abroad, and nothing else. | `tn-http`, `tn-mcp-remote`, `tn-observability` |
<!-- derived-crates:end -->

The `Owns` column is each crate's manifest `description`, so the fact is stated once, in
the more public place: these crates are published, and a wrong `description` is wrong on
crates.io. Rows are in dependency order. A crate appears only after everything it depends on,
and crates that become eligible together are in alphabetical order. Rendering the table also checks that the
graph is acyclic, which `tn-mcp-common`'s manifest asserts and nothing verified before the
table was generated.

Tool implementations live in `tn-ckan-server`, `tn-ins-client`, `tn-html-crawl`,
`tn-publications` and `tn-geo-server`. The rest are libraries with no MCP surface of their own; which tools each
server publishes is § 6.

### 4.2 Binaries

<!-- derived-binaries:start -->
| Binary | Tools | Depends on |
|---|---|---|
| `tn-agridata-mcp` | 16 | `tn-ckan-server` |
| `tn-datagovtn-mcp` | 11 | `tn-ckan-server` |
| `tn-environnement-mcp` | 4 | `tn-html-crawl`, `tn-mcp-remote`, `tn-observability` |
| `tn-geo-mcp` | 9 | `tn-geo-server`, `tn-mcp-remote`, `tn-observability`, `tn-tabular` |
| `tn-ins-mcp` | 6 | `tn-ins-client`, `tn-mcp-remote`, `tn-observability` |
| `tn-interieur-mcp` | 5 | `tn-html-crawl`, `tn-mcp-remote`, `tn-observability` |
| `tn-openculture-mcp` | 13 | `tn-ckan-server` |
| `tn-opendata-mcp` | 20 | `tn-ckan-server` |
| `tn-publications-mcp` | 8 | `tn-mcp-remote`, `tn-observability`, `tn-publications`, `tn-tabular` |
| `tn-transport-mcp` | 13 | `tn-ckan-server` |
<!-- derived-binaries:end -->

§ 5 says which portal each binary serves and why the split exists. That is the one fact
about a binary with no source in the tree: the five non-CKAN binaries name no host anywhere,
and the CKAN five name a `PortalId` variant whose host mapping lives in another crate. It is
therefore written once, in prose, and not derived by a table inside the generator.

Five binaries are 20–24 lines and five are 39–52 (counted 2027-01-02). Each one sets up
logging, names its portals or builds its client, and hands over to the shared runtime. All
substance is in the library crates, which is what lets the conformance suite build every
server in-process with no network. Three of the longer ones once re-implemented
`tn-ckan-server`'s runtime inline, which is how `tn-interieur-mcp` shipped v0.4.0 with no
instrumented dispatch at all. All ten reach `tn_mcp_remote::run`: the CKAN five through
`run_binary` in `crates/tn-ckan-server/src/runtime.rs`, the other five directly.

MCP-06 (interior) is built: `tn-interieur-mcp` landed in M5. No binary exists for MCP-08
(industrie), MCP-09 (registre) or MCP-10 (openbaladiati), and
[`PORTAL-MATRIX.md`](../04-ops-reference/PORTAL-MATRIX.md) says why. MCP-08's
`catalog.industrie.gov.tn` was measured on 2026-08-16 answering 301 to its own URL.

## 5. Binary strategy

One workspace ships two shapes: one program for several portals, and one program for one source.

| Program | Reads | For |
|---|---|---|
| `tn-opendata-mcp` | the five CKAN portals | the default. It can name the national catalogue as a place to try when a sector portal is down, because that catalogue harvests the others; the caller makes the call ([failure semantics](../01-program/COMPATIBILITY.md#failure-semantics)) |
| `tn-datagovtn-mcp` | `catalog.data.gov.tn` | the same code pinned to one portal, for debugging and specialist installs |
| `tn-agridata-mcp` | `catalog.agridata.tn` | the same |
| `tn-transport-mcp` | `catalogue-data.transport.tn` | the same |
| `tn-openculture-mcp` | `www.openculture.gov.tn` | the same |
| `tn-ins-mcp` | `dataportal.ins.tn` | its own client: the portal is not CKAN |
| `tn-environnement-mcp` | `www.environnement.gov.tn` | the same |
| `tn-interieur-mcp` | `opendata.interieur.gov.tn` | the same |
| `tn-publications-mcp` | public bodies that put files on their own sites: the finance and energy ministries, the agriculture observatory, the Central Bank, the procurement portal, the statistics institute's own site, Eurostat and UN Comtrade, and an association's water observatory | one program for all of them ([ADR-0025](decisions/ADR-0025-one-program-for-publishers-of-files.md)) |
| `tn-geo-mcp` | nothing: it carries the units of the 2024 census and the World Bank's outlines of the delegations | a place name to its code, and a point to the unit that holds it |

## 6. Tool surface

The list is pinned by
[`tests/conformance/golden/tool-surface.txt`](../../tests/conformance/golden/tool-surface.txt),
which fails CI on any rename, and the counts are asserted against the README.

<!-- derived-tools:start -->
| Server | Tools |
|---|---|
| `tn-environnement-mcp` | `fetch`, `list_environment_inventories`, `read_environment_inventory`, `search` |
| `tn-geo-mcp` | `fetch`, `find_administrative_areas`, `find_containing_areas`, `find_geographic_features`, `find_geographic_sources`, `get_geographic_evidence`, `list_geographic_layers`, `read_grid_values`, `search` |
| `tn-ins-mcp` | `describe_ins_cube`, `fetch`, `get_ins_observations`, `list_ins_cubes`, `search`, `search_ins_indicators` |
| `tn-interieur-mcp` | `fetch`, `get_administrative_divisions`, `get_interior_dataset`, `search`, `search_interior_datasets` |
| `tn-opendata-mcp` | `fetch`, `find_agricultural_cooperatives`, `find_crop_production_data`, `find_cultural_events`, `find_cultural_sites`, `find_taxi_lines`, `find_transport_stops`, `find_water_resource_data`, `get_climate_observations`, `get_dataset_metadata`, `get_resource_schema`, `list_climate_stations`, `list_organizations`, `list_portals`, `list_themes`, `query_tabular_dataset`, `read_pdf_resource`, `read_tabular_resource`, `search`, `search_tunisian_open_data` |
| `tn-publications-mcp` | `fetch`, `get_foreign_trade`, `list_publication_issues`, `list_publications`, `read_publication_table`, `read_publication_text`, `search`, `search_public_procurement` |
<!-- derived-tools:end -->

Portal-specific tools stay in their owning crate. The culture, transport and climate
tools live in `tn-ckan-server` and not in per-portal crates, because they are CKAN calls
against the same client: a different resource map is not a different protocol.

A portal-specific tool takes one of two shapes, and measurement decided which:

| Shape | Used by | Because |
|---|---|---|
| Pinned resource map (a committed TOML) | culture, transport | Their portals return a different schema from almost every resource: 87 and 110 distinct ones. Nothing can be resolved at call time. |
| Resolved at call time | climate | Agridata has 151 distinct schemas overall, but its 28 `station-climatique-*` datasets all share one. A map would be a file to maintain for no benefit. |

## 7. State and cache boundaries

The programs are stateless by default: CKAN discovery and row queries hold nothing between
calls. Over HTTP a client of a revision before `2026-07-28` also has a session, which no tool
reads ([ADR-0022](decisions/ADR-0022-sessions-for-earlier-revisions.md)). State is kept where the cost of fetching again is real:

| Cache | Where | Policy |
|---|---|---|
| INS catalogue and indicator dictionary | `tn-ins-client` | Catalogue: disk when `TN_INS_CACHE_DIR` is set, memory otherwise. Indicator dictionary: memory only. 67 KB + 2.3 MB from a slow portal. A catalogue recorded on 2026-08-02 is also compiled in (`crates/tn-ins-client/recorded/`), used when the portal refuses or does not answer and no cached copy is left ([ADR-0017](decisions/ADR-0017-recorded-ins-catalogue.md)). |
| Parsed spreadsheets | `tn-ckan-server`, `tn-html-crawl`, `tn-publications` | Memory, TTL from `tn_cache::policy::presets` |
| Culture and transport resource maps | `crates/tn-ckan-server/resources/{openculture,transport}.toml` | Committed, not cached; a live test revalidates them |

Two rules are enforced by the structure of the code and not by convention. A stateful cache
has a single owner: `DiskStore::open` takes a lockfile. A partial result cannot be published:
`insert_complete` is the only way in. See
[`state-and-cache-policy.md`](./state-and-cache-policy.md).

## 8. Tests

<!-- derived-tests:start -->
```text
tests/
└── conformance/          the only top-level suite
    ├── golden/tool-surface.txt
    └── tests/
        ├── admission.rs
        ├── archive_readme.rs
        ├── argument_limits.rs
        ├── assistant_questions.rs
        ├── cache_freshness.rs
        ├── cache_keys.rs
        ├── cache_policy_docs.rs
        ├── ci_parity.rs
        ├── client_capabilities.rs
        ├── client_examples.rs
        ├── client_portability.rs
        ├── client_simulation.rs
        ├── client_verification.rs
        ├── contract_change.rs
        ├── contributor_guide.rs
        ├── crate_boundaries.rs
        ├── data_notices.rs
        ├── data_semantics.rs
        ├── dated_figures.rs
        ├── decision_records.rs
        ├── decisions_live.rs
        ├── deep_research_live.rs
        ├── deployment_examples.rs
        ├── derived_docs.rs
        ├── derived_docs_refusal.rs
        ├── diagrams.rs
        ├── documentation_map.rs
        ├── documented_counts.rs
        ├── documented_rates.rs
        ├── documented_tree.rs
        ├── drift_report.rs
        ├── drift_signals_emitted.rs
        ├── english_queries.rs
        ├── failure_policy.rs
        ├── field_classes.rs
        ├── gazetteer_drift.rs
        ├── geo_answer_shape.rs
        ├── geo_data_quality.rs
        ├── geo_plans.rs
        ├── geo_security.rs
        ├── geo_sources.rs
        ├── geography_answers.rs
        ├── geography_scenarios.rs
        ├── glossary.rs
        ├── handshake_examples.rs
        ├── ins_request_checks.rs
        ├── instrumentation.rs
        ├── interieur_soft_404.rs
        ├── list_cursors.rs
        ├── live_gating.rs
        ├── log_content.rs
        ├── mcpb_bundles.rs
        ├── official_conformance.rs
        ├── one_implementation.rs
        ├── paging.rs
        ├── parked_live.rs
        ├── parser_worker_docs.rs
        ├── pinned_intermediate.rs
        ├── place_resolution.rs
        ├── plain_http_evidence.rs
        ├── portal_places.rs
        ├── protocol.rs
        ├── provenance.rs
        ├── publisher_certificates.rs
        ├── query_capabilities.rs
        ├── quoted_figures.rs
        ├── reach_ladder.rs
        ├── read_only.rs
        ├── readme_licence.rs
        ├── recon_entry_template.rs
        ├── record_tunisian_sites.rs
        ├── recorded_answers.rs
        ├── recorded_publications.rs
        ├── release_arm.rs
        ├── release_history.rs
        ├── release_local.rs
        ├── release_programs.rs
        ├── release_tag.rs
        ├── remote_lifecycle.rs
        ├── request_ceilings.rs
        ├── retry_budget.rs
        ├── revisit_triggers.rs
        ├── routing.rs
        ├── sanitisation.rs
        ├── sanitisation_behaviour.rs
        ├── sanitisation_behaviour_others.rs
        ├── sbom.rs
        ├── script_labels.rs
        ├── script_pipes.rs
        ├── search_fetch_consistency.rs
        ├── security_floors.rs
        ├── security_positions.rs
        ├── security_runbook.rs
        ├── server_json.rs
        ├── server_name.rs
        ├── single_portal.rs
        ├── source_terms.rs
        ├── stamp_resource_map.rs
        ├── standards_page.rs
        ├── stdio_hygiene.rs
        ├── subscriptions.rs
        ├── table_preview.rs
        ├── terms_register.rs
        ├── threat_model.rs
        ├── tool_classes.rs
        ├── tool_contract_page.rs
        ├── tool_list_reuse.rs
        ├── value_states.rs
        ├── website.rs
        └── workflow_hygiene.rs
```
<!-- derived-tests:end -->

`contract/`, `integration/`, `load/`, `security/`, `smoke/` and `unit/` were M1 scaffolding
that held nothing but `.gitkeep`. Empty directories named after test categories imply
coverage that does not exist, the opposite of what a test tree is for. They are removed.
Recreate one when there is a test to put in it.

Per-crate tests live beside their crate in `crates/*/tests/`, which is where most of the
suite is. Only the cross-cutting checks that compare servers *against each other* earn a
top-level home.

Live portal tests are gated behind the `live-tests` feature and `#[ignore]`, and are never
in required CI: several portals are measurably flaky and would produce false failures.

## 9. Fixtures

<!-- derived-fixtures:start -->
```text
fixtures/
├── ckan/     25 files
├── csv/      2 files
├── geo/      83 files
├── html/     2 files
├── http/     1 file
├── ins/      26 files
├── offline/  4 files
├── pdf/      1 file
├── portals/  3 files
├── publications/ 110 files
├── tls/      12 files
├── tsv/      1 file
└── xlsx/     2 files
```
<!-- derived-fixtures:end -->

What each holds, which the tree does not state: `ckan/` is recorded Action API and DataStore
responses plus the 87-resource survey; `ins/` is GetData / GetDataBorders request+response
pairs; `html/` is ministry pages for the crawl tests; `xlsx/` is real upstream spreadsheets
including the malformed ones; `portals/` is the concurrency-ladder measurements
`rate_evidence.rs` checks the configured rates against; `tls/` is the recorded certificate
chain `tuntrust_chain.rs` replays with no network.

There is no `fixtures/sql/`. `datastore_search_sql` is never called, by design, so there is
nothing to record. The endpoint works upstream as of 2026-08-17; the refusal is ours.

## 10. Scripts

<!-- derived-scripts:start -->
| Script | Does |
|---|---|
| `assistant-session.sh` | Record one run of a real assistant against built servers, with the servers kept off the |
| `build-image.sh` | Build the container image from the static Linux programs, for one architecture or both. |
| `check-commit-refs.sh` | Every commit in a range references the issue it serves, or says why it does not (ISS-20). |
| `check-contract-change.sh` | Fail when the tool contract changed since the last release in a way CHANGELOG.md does not |
| `check-decision-records.sh` | Fail when a decision record does not state its status, its date and its owner. |
| `check-docs.sh` | Validate the documentation tree. |
| `check-no-insecure-curl.sh` | Fail when a shell script or a workflow calls curl with certificate |
| `check-pinned-intermediate.sh` | Is each pinned intermediate still one a browser would accept? (SEC-29) |
| `check-publisher-certificates.sh` | Does the certificate of a publisher of files or maps run out within two weeks? (#573) |
| `check-release-tag.sh` | Answer what release.yml asks about a version: taggable, its notes, its kind. |
| `check-runbook-trust-anchors.sh` | Fail when a runbook fetches a certificate over plain HTTP or keeps a CA |
| `ci-local.sh` | Run, on this machine, the steps CI runs: every `run:` step of |
| `drift-complete.sh` | Whether a portal-drift run finished every suite it set out to run. Prints `true` or |
| `drift-unreachable.sh` | Lists the hosts a portal-drift log shows as out of service, one per line. |
| `merge-sbom.sh` | Merge the per-crate CycloneDX documents into one that covers the whole archive. |
| `package-mcpb.sh` | Pack one server as an MCP Bundle (.mcpb): one file an assistant can install. |
| `package-release.sh` | Build and archive the release binaries for one target. |
| `probe-publications.sh` | Do the three publishers of files answer, how fast, and with how many files? (#553) |
| `readme-for-archive.sh` | Rewrite README.md for the copy that ships *inside* a release archive. |
| `regenerate-inventories.sh` | Rewrite the derived inventory regions of the architecture docs from the tree. |
| `release-local.sh` | Build, check and package a release on this machine. Publishes nothing. |
| `render-diagrams.sh` | Render the documentation's diagrams: every docs/assets/diagrams/<name>.dot becomes <name>.svg. |
| `smoke-image-trust.sh` | Prove that a built release image carries the trust anchors the platform verifier |
| `stamp-resource-map.sh` | Re-check a pinned resource map against its live portal, and date it if it holds. (TOOL-26) |
| `survey-portal.sh` | Survey a CKAN portal's DataStore schemas over curl. |
| `write-release-notes.sh` | Write the release notes for a version into a folder, in a size a release page accepts. |
| `zig-tools.sh` | Find the two tools that build the Linux ARM programs on a machine of another |
<!-- derived-scripts:end -->

Resource-map validation is a live test
(`cargo test -p tn-ckan-server --features live-tests --test resource_map_live`) and not a
script, because it has to assert and not only report. `survey-portal.sh` is the opposite. It
only records, and it is a script because it must work where the Rust client cannot: behind a
TLS-intercepting proxy that rustls refuses and OpenSSL accepts. The fixtures it writes carry
that provenance in their own header.

Release build and OCI packaging are workflow steps in `release.yml`, and `build-image.sh` builds
the same image on one machine. The route that builds a
release on one machine is `scripts/release-local.sh`, described in
[`release-local.md`](../06-runbooks/release-local.md).

## 11. Docs

The authoritative map is [`docs/00-index/DOCS-INDEX.md`](../00-index/DOCS-INDEX.md), and
`scripts/check-docs.sh` enforces it in both directions. It is not duplicated here: a second
copy of a file listing is what went stale in this document before.

## 12. GitHub Actions

<!-- derived-workflows:start -->
| Workflow | Name | Runs on |
|---|---|---|
| `ci.yml` | CI | push to `main`, pull request, schedule `17 2 * * *`, manual |
| `docs-check.yml` | Docs check | push to `main`, pull request, manual |
| `fuzz.yml` | Fuzz | schedule `43 3 * * 0`, manual |
| `portal-characterisation.yml` | Portal characterisation | manual |
| `portal-drift.yml` | Portal drift | schedule `0 6 * * 1`, manual |
| `release.yml` | Release | tag `v*`, manual |
| `security-scan.yml` | Security scan | push to `main`, pull request, schedule `17 6 * * 1`, manual |
| `tag.yml` | Tag a release | manual |
<!-- derived-workflows:end -->

GitHub Actions is not counted on. The merge gate is `./scripts/ci-local.sh`, which reads
`ci.yml`, `docs-check.yml` and `security-scan.yml` and runs each `run:` step on one machine
([`local-gate.md`](../06-runbooks/local-gate.md)).

There is no `live-smoke.yml`. Live portal tests are the `live-tests` feature. They are run on
purpose before a release and not in required CI, because several portals return 503 for
minutes at a time and would produce false failures. `portal-drift.yml` is a different thing
and is scheduled: it reports on pinned resource ids and does not gate a build. The triggers
column above is read from each workflow's `on:` block, so that distinction cannot drift
again. An earlier version of this paragraph claimed nothing here ran on a schedule while
`portal-drift.yml` already carried a weekly cron.

## 13. Ownership

See [`CODEOWNERS`](../../CODEOWNERS). Shared crates and release signing sit with the core
maintainers; specs sit with whoever last probed the portal.

## 14. Work order

1. Read [`CLAUDE.md`](../../CLAUDE.md) for the layout and the rules of the documents.
2. Read [`RECON-2026-08.md`](../07-reference/RECON-2026-08.md) before trusting any
   endpoint claim.
3. Read the target spec in `docs/02-server-specs/`.
4. Change shared crates first, then the portal crate, then the binary.
5. Add tests and fixtures in the same commit as the behaviour.
6. Update the docs the change makes wrong. If the change touches the inventory, that
   includes this file: run `./scripts/regenerate-inventories.sh`.
7. Run `./scripts/ci-local.sh`, the merge gate
   ([`local-gate.md`](../06-runbooks/local-gate.md)).

## 15. Repo stance

This is a monorepo with enforced internal boundaries, not a folder of related projects. The
boundaries are checked: [`dependency-matrix.md`](./dependency-matrix.md) states who may
depend on whom,
`unsafe_code = "forbid"` and the denied clippy lints apply workspace-wide, and CI greps
for the shortcuts that would quietly undo the security model.

## 16. Branches, and one that is not what its name suggests

| Branch | What it is |
|---|---|
| `main` | The trunk. Its history begins 2026-08-17 |
| `claude/new-project-planning-pj5hei` | The development branch until 2026-12-11, when it stopped at `ce34489`. Until then every commit landed on both and they were kept identical. Work since then reaches `main` through pull requests |
| `history/pre-2026-08-17` | The project's first seventeen days: 98 commits, 2026-07-31 to 2026-08-16, beginning at the root commit |
| `tmp-ref-probe` | The same commit as the row above, under its old name. It could not be deleted, and the text below says why |

`main` does not reach the project root. Its earliest commit is dated 2026-08-17. Everything
before that (the initial spec upload, the M0–M5 build, the TunTrust TLS work and the interior
server) is reachable only from `history/pre-2026-08-17`. The two histories do not share a
single commit.

Nothing is lost by ignoring that branch. `main` supersedes it entirely in content, and the
only files unique to it are four `.gitkeep` placeholders and two documents that later lived
in `09-archive/` (removed; see Removed documents in `docs/00-index/DOCS-INDEX.md`). What it
holds is the record: 98 granular commits in a conventional-commit style this repository no
longer uses, which is part of why it reads as foreign.

It was named `tmp-ref-probe`, which sounds like debris from the tag-403 investigation and is
not. That name nearly got it deleted, so it was copied to a self-describing one on
2026-09-03. This section exists to stop the next reader making the same inference.

The old name is still there because deleting it is refused. `git push origin --delete
tmp-ref-probe` returns HTTP 403 on the `POST /git-receive-pack`, exactly as a tag push does
(see [`RELEASE.md`](../04-ops-reference/RELEASE.md) and issue #56). Two things follow, and
the second is new information about that issue:

- The 403 is not specific to tags. It refuses a branch deletion as well as a tag creation,
  while permitting a branch creation: `history/pre-2026-08-17` was pushed without complaint
  minutes earlier. A rule that allows creating refs and refuses removing them is a
  permissions shape, which points at the GitHub App's `contents` permission and away from a
  tag-protection rule.
- `git push --delete` ends its output with `Everything up-to-date` after printing the 403
  above it. It exits 1, so a caller that checks the exit code is fine, and a caller that
  reads the last line of output is told the opposite of what happened. That is the same trap
  `--dry-run` set for the tag push, recorded in #56, in a different command.
