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
  [`REVERIFY-2026-12-11.md`](../07-reference/REVERIFY-2026-12-11.md) § 2, and item OA-22 of
  [`OWNER-ACTIONS.md`](../01-program/OWNER-ACTIONS.md#oa-22-probe-the-transport-portal-from-tunisia-or-ask-its-contact),
  the step that would tell an outage from a filter on foreign addresses.
- **Scale:** 136 datasets (2026-08-01)
- **Target language:** Rust
- **Dependency model:** Reuses `tn-ckan-client`.


## 0.1 Implementation status — 2026-08-03, corrected through 2026-12-18

Built and merged, as `tn-transport-mcp` and as one of the four portals in the bundled
`tn-opendata-mcp`. Shares `tn-ckan-server`. `tn-transport-mcp` serves MCP-01's eleven tools (see
[`MCP-01-data-gov-tn.md`](./MCP-01-data-gov-tn.md) § 0.1) plus `find_transport_stops` and
`find_taxi_lines`, 13 in all
([`single-portal-surface.txt`](../../tests/conformance/golden/single-portal-surface.txt)).

**`findneareststops` and `liststopsbyarea` ship as one tool, `find_transport_stops`**,
whose radius argument is optional — two tools would have been one tool twice. It reads a
pinned map of five resources — 10,902 stops — covering the national reference (8,148),
TRANSTU's Tunis network (2,617), the metro, and two GTFS station files, and shares its geo
implementation with the culture tools. The merged listing is held for 5 minutes, so following
`next_offset` reads each resource once (#157). Rows with no usable name, no usable coordinates or
coordinates outside Tunisia (latitude 29 to 38.5, longitude 6 to 12.5) are left out and counted, per
dataset, in a partial-coverage caveat (#158).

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
too, flagged, since reading only the rows would drop one line per governorate. `resources_read`
counts only the resources that answered and contributed a line; resources with no column to read and
rows with no text are named in caveats (#158). The per-resource reads share the 10-minute fan-out cache,
are capped at 4 in flight and have a 20-second budget (#160).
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

`datastore_search_sql` is never called; see [MCP-01](./MCP-01-data-gov-tn.md) § 2.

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
so it is a single-column dump rather than tidy data. `find_taxi_lines` returns that header as a flagged line and the rows as free text
(§ 0.1); it does not detect headers heuristically. The columns of the five stop resources are pinned
in `crates/tn-ckan-server/resources/transport.toml` and checked against the portal by a live test.

## 3. Data model
### Shared types
Reuse the generic CKAN structures.

### Normalized domain types
- `TransportStop`
- `CollectiveTaxiLine`
- `StopType`

### Spatial handling
No portal-side geospatial query and no index: `find_transport_stops` bounds-checks the merged, validated listing against the radius, in `places.rs`.

## 4. Query patterns
### Nearest-stop lookup
1. Read the five pinned stop resources (the merged listing is held for 5 minutes).
2. Drop and count rows with no usable name or coordinates.
3. Answer from the listing by name substring or by distance from the point (`within_km`, 25 unasked).

### Taxi line lookup
Substring match on the line description, and a governorate taken from the resource title; there are no origin or destination fields (§ 0.1).

## 5. Tool definitions
- `findneareststops`
- `liststopsbyarea`
- `findtaxilines`
- plus the generic CKAN discovery tools

## 6. Security and rate limiting
- Public read-only source.
- Rate limit: 5 req/s, burst 10, the conservative default; the portal was measured on 2026-08-15 and
  left there (`crates/tn-http/src/rate.rs`).
- No metadata cache. The merged stop listing is held for 5 minutes and never served stale
  ([`state-and-cache-policy.md`](../05-architecture/state-and-cache-policy.md) § 4).
- Outbound hosts are the shared allowlist in `crates/tn-http/src/allowlist.rs`: `catalogue-data.transport.tn`
  for the API, and `data.transport.tn` and `s3-data.transport.tn` among the resource hosts.
- Only anonymous reads were tested. Whether any non-public action requires Keycloak
  authentication is UNKNOWN — assume it may, and fail closed.

## 7. Error handling
- Invalid latitude/longitude should fail validation.
- A listing built from resources that did not all answer is not held and says so in a caveat; the next call reads again.
- A place listing is never served stale.
- A portal that does not answer fails the call with `portal_unavailable`.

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
*does* read are listed in [`DEPLOYMENT.md`](../04-ops-reference/DEPLOYMENT.md#environment), and a
conformance guard fails the build if the code reads one that is not documented.

## 9. Testing plan
- Distance and bounding-box tests in `places.rs`.
- Coordinate validation tests (rows with no usable coordinates are counted, not returned).
- Live portal tests behind the `live-tests` feature (`transport_live.rs`, `transport_caveat_live.rs`).

## 10. Deployment notes
- Static binary.
- stdio default.
- Each portal is checked for availability and CKAN capabilities at start; a portal that does not answer does not stop the server, and `list_portals` reports it.

<!-- refuted-endpoint-documented: this file references endpoints that live probing
     proved wrong, and explains why. See docs/07-reference/RECON-2026-08.md. -->
