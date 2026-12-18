# MCP-04 — data.transport.tn Transport and Logistics Open Data

## 0. Document control
- **MCP name:** tn-transport-mcp
- **Tier:** 2
- **Source portal:** https://catalogue-data.transport.tn
- **Underlying platform:** CKAN with DataStore, xloader, tabledesigner and Keycloak
- **Endpoints verified:** 2026-08-01 — see `docs/07-reference/RECON-2026-08.md`
- **Status, 2026-12-11:** **unreachable since 2026-10-12.** The TLS connection is reset
  after the ClientHello, whatever the server name, and port 80 does not connect. It last
  answered on 2026-10-05. `find_transport_stops` and `find_taxi_lines` fail with
  `portal_unavailable` and say there is no other portal to try. See
  [`KNOWN-LIMITATIONS.md`](../04-ops-reference/KNOWN-LIMITATIONS.md#mcp-04-transport--unreachable-since-2026-10-12),
  [`REVERIFY-2026-12-11.md`](../07-reference/REVERIFY-2026-12-11.md) § 2, and #66, where
  the weekly drift run counts the weeks.
- **Scale:** 136 datasets (2026-08-01)
- **Target language:** Rust
- **Dependency model:** Reuses `tn-ckan-client`.


## 0.1 Implementation status — 2026-08-03

Built and merged, as `tn-transport-mcp` and as one of the four portals in the bundled
`tn-opendata-mcp`. Shares `tn-ckan-server`; tool surface identical to MCP-01's, see
[`MCP-01-data-gov-tn.md`](./MCP-01-data-gov-tn.md) § 0.1.

**`findneareststops` and `liststopsbyarea` ship as one tool, `find_transport_stops`**,
whose radius argument is optional — two tools would have been one tool twice. It reads a
pinned map of five resources — 10,902 stops — covering the national reference (8,148),
TRANSTU's Tunis network (2,617), the metro, and two GTFS station files, and shares its geo
implementation with the culture tools.

Three things the survey changed, all of which a guess would have got wrong:

- **`cartographie-des-stations-sntri` is excluded.** 319 rows, columns named `stop-id`,
  `stop-name`, `stop-lat`, `stop-lon` — it passes every structural check — and **every
  coordinate is null**. Including it would have added 319 rows that vanish silently at the
  bounds check.
- **The metro dataset has two near-identical resources**, both 91 rows; only one carries
  `Latitude`/`Longitude`. Picking the other yields 91 rows that all fail the coordinate
  check — a silent zero.
- **`Non de station`** is the metro resource's real column name, the same `Nom`/`Non` typo
  the culture portal has. Recorded as sent.

**`findtaxilines` ships as `find_taxi_lines`, as text search only.** Every queryable
resource of `taxis-collectifs` consumed its header row into its single column name
upstream, so there is no origin, destination or line-id field to filter on. The tool
searches the line descriptions as text, scoped by the governorate the resource title
names, and returns the portal's text verbatim; the consumed header is returned as a line
too, flagged, since reading only the rows would drop one line per governorate.
A resource whose title names no governorate (the Djerba and Ben Guerdane lines, both
Medenine) is still read when a governorate is given, its lines carry no governorate, and a
partial-coverage caveat names it; no title-to-governorate override is kept, because a
hand-kept map goes stale (#284). A governorate no title names carries a caveat listing the
ones that are named.
Manufacturing an origin and a destination by splitting a description on `-` is refused for
the reason PDF tables are not split into fields: it would produce values nobody can check
against the source. The survey and the decision are in `crates/tn-ckan-server/src/taxi.rs`.

Evidence: `fixtures/ckan/transport_datastore_schemas.json` — 177 queryable resources, 110
distinct schemas — regenerable with `./scripts/survey-portal.sh transport`.

## 1. Domain and use cases
This portal publishes transport reference data such as stops, collective taxi lines, and transport infrastructure.

### What this MCP should expose
- Nearest stop lookup.
- Area-based stop listing.
- Taxi line search.
- Generic CKAN discovery and metadata.

### Primary user questions
- What is the nearest stop to coordinates X,Y?
- What type of stop is this?
- Which taxi lines depart from governorate A?
- What is the origin/destination for line L?
- What datasets does the ministry publish?

### Explicit exclusions
- No live vehicle tracking.
- No route planning engine.
- No write operations.

## 2. Base URLs and endpoints
### Verified base URL
- `https://catalogue-data.transport.tn/api/3/action/` — canonical (`/fr/api/3/action/` also 200).

### `data.transport.tn` is not the API host
`http://data.transport.tn/api/3/action/status_show` returns **404 HTML**, as do
`/api/action/`, `/fr/api/3/action/` and `/data.json`. That host is a portal front-end.
The earlier "confirmed base URL" in this spec was wrong.

The wider estate, revealed by the front-end's CSP `frame-ancestors`:
`catalogue-data.transport.tn` (the API), `sso-data.transport.tn` (Keycloak),
`s3-data.transport.tn` (object storage). Human-facing API documentation lives at
`https://data.transport.tn/fr/api-documentation/`.

### CKAN endpoints used
- `package_search`
- `package_show`
- `resource_show`
- `organization_list`
- `organization_show`
- `group_list`
- `group_show`
- `datastore_search`
- `datastore_search_sql`

### Verified datasets (2026-08-01)
Stops and taxi lines exist and are DataStore-active:

- `referentiel-national-d-arret` — "Référentiel National d'arrêt", XLSX + CSV, both
  `datastore_active: true`
- `referentiel-d-arret-de-la-transtu`
- `arrets-par-lignes-de-transport-du-reseau-metro-de-la-transtu`
- `taxis-collectifs` — "Lignes des taxis collectifs", 4 CSVs, all DataStore-active

GTFS is present: `q=gtfs` → 9 datasets including `horaires-des-voyages-de-la-transtu-gtfs`
and `horaires-des-bus-de-la-sntri-gtfs1`; one resource has format `pb` (protobuf, likely
GTFS-Realtime). `q=arret` → 6, `q=bus` → 24. Groups: `transport-terrestre`,
`transport-maritime`, `transport-aerien`, `logistique`, `meteorologie`.
Formats: CSV 116, XLSX 98, ZIP 8, GeoJSON 1.

### Known-bad upstream data
The `taxis-collectifs` table consumed its header row as a column name — the field id is
the literal string `"LIGNE:ARIANA- X20 -CITE ELBASATIN BELM'NIHLA-CENTRE COMMERCIAL"`,
so it is a single-column dump rather than tidy data. Header detection must be heuristic
and must report low confidence rather than emitting garbage silently.

Column names for the remaining datasets still need confirmation before the normalization
layer is finalized.

## 3. Data model
### Shared types
Reuse the generic CKAN structures.

### Normalized domain types
- `TransportStop`
- `CollectiveTaxiLine`
- `StopType`

### Spatial handling
Build a local nearest-neighbor index over the stop dataset rather than relying on portal-side geospatial queries.

## 4. Query patterns
### Nearest-stop lookup
1. Fetch and cache the stop dataset.
2. Build or refresh the local spatial index.
3. Answer nearest-stop queries from the index.

### Taxi line lookup
Use filters and fuzzy matching for origin/destination text.

## 5. Tool definitions
- `findneareststops`
- `liststopsbyarea`
- `findtaxilines`
- plus the generic CKAN discovery tools

## 6. Security and rate limiting
- Public read-only source.
- Default rate limit: 5 req/s, burst 10.
- Cache metadata 1 hour.
- Cache the stop index for longer, because stops change slowly.
- Restrict outbound host to catalogue-data.transport.tn (plus s3-data.transport.tn if
  resource downloads resolve there).
- Only anonymous reads were tested. Whether any non-public action requires Keycloak
  authentication is UNKNOWN — assume it may, and fail closed.

## 7. Error handling
- Invalid latitude/longitude should fail validation.
- Partial stop index should not be served as complete.
- Use stale complete cache if refresh is in progress.

## 8. Rust crate architecture
> **This section is the M0 plan, not the tree.** None of the four CKAN portals got a crate
> of its own. They differ only by profile, so **one `tn-ckan-server` serves all four**;
> `resourcemap.rs` shipped as `resource_map.rs` and `domain.rs` as the per-subject modules
> `taxi.rs` and `places.rs`. `tools/*` was never a directory — the tools are `#[tool]`
> methods on one server type. There is no `spatialindex.rs`: the radius search is a bounds
> check in `places.rs` over five pinned resources, not an index. The inventory that *is*
> current is [`repo-architecture.md`](../05-architecture/repo-architecture.md) § 4,
> regenerated from `Cargo.toml`. Kept because the plan is part of the record.

- `tn-transport-mcp`
- `spatialindex.rs`
- `resourcemap.rs`
- `domain.rs`
- `tools/*`
- shared `tn-ckan-client`

### Environment variables

**None of these exist.** `TN_TRANSPORT_RPS`, `TN_TRANSPORT_CACHE_TTL_SECS` and
`TN_TRANSPORT_STOP_INDEX_TTL_SECS` were asked for here and are not offered; the decision, per
variable, is in
[`COMPATIBILITY.md`](../01-program/COMPATIBILITY.md#fourteen-variables-the-specs-asked-for-and-this-family-does-not-offer)
— a portal hostname is a security control rather than configuration, and a rate or TTL knob
added before anyone reports a problem is a knob tuned by guessing. The variables this family
*does* read are the fourteen in [README § 10](../../README.md#10-configuration), and a
conformance guard fails the build if the code reads one that is not documented there.

## 9. Testing plan
- Spatial correctness tests.
- Bounding box validation tests.
- Fuzzy matching tests.
- Live portal smoke tests.

## 10. Deployment notes
- Static binary.
- stdio default.
- Pre-flight CKAN validation on startup.

<!-- refuted-endpoint-documented: this file references endpoints that live probing
     proved wrong, and explains why. See docs/07-reference/RECON-2026-08.md. -->
