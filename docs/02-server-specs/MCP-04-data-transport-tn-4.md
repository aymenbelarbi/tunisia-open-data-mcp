# MCP-04 — data.transport.tn Transport and Logistics Open Data

`catalogue-data.transport.tn` is the CKAN portal for Tunisian transport data. It publishes
reference data such as stops, collective taxi lines and transport infrastructure, and
`tn-transport-mcp` reads it. The portal has been unreachable since 2026-10-12, so both domain
tools fail as of 2027-01-01. This page tells a reviewer or contributor what the portal held
when it last answered and what the two domain tools do.

**Status, 2027-01-01: unreachable since 2026-10-12, in Tunisia as well.** On 2026-12-11 the TLS connection
was reset after the ClientHello, whatever the server name, and port 80 did not connect. On
2026-12-21 each of five curl requests to `catalogue-data.transport.tn` ended in
`Connection reset by peer`, the programs' own requests timed out connecting,
`http://data.transport.tn` did not connect, and `www.transport.tn` answered 200. On 2027-01-01
it gave no answer to a probe in Tunis, in four rounds. The portal last answered on 2026-10-05. `find_transport_stops` and `find_taxi_lines` fail with `portal_unavailable` and
say there is no other portal to try. The evidence and the next step are in:

- [`KNOWN-LIMITATIONS.md`](../04-ops-reference/KNOWN-LIMITATIONS.md#mcp-04-transport--unreachable-since-2026-10-12);
- [`REVERIFY-2027-01-01.md`](../07-reference/REVERIFY-2027-01-01.md) § 1, [`REVERIFY-2026-12-21.md`](../07-reference/REVERIFY-2026-12-21.md) § 2 and [`REVERIFY-2026-12-11.md`](../07-reference/REVERIFY-2026-12-11.md) § 2;
- item OA-22 of [`OWNER-ACTIONS.md`](../01-program/OWNER-ACTIONS.md#oa-22-ask-the-transport-portals-contact-about-the-outage),
  writing to the portal's contact.

| | |
|---|---|
| Portal | https://catalogue-data.transport.tn |
| Platform | CKAN with DataStore, xloader, tabledesigner and Keycloak |
| Program | `tn-transport-mcp`, also one of the five portals of the bundled `tn-opendata-mcp` |
| Server code | `tn-ckan-server`, shared with MCP-01, MCP-02 and MCP-05; client `tn-ckan-client` |
| Tools | 13: MCP-01's eleven generic tools (see [`MCP-01-data-gov-tn.md`](./MCP-01-data-gov-tn.md) § 0.1) plus `find_transport_stops` and `find_taxi_lines` ([`single-portal-surface.txt`](../../tests/conformance/golden/single-portal-surface.txt)) |
| Endpoints verified | 2026-08-01, see [`RECON-2026-08.md`](../07-reference/RECON-2026-08.md) |
| Scale | 136 datasets (2026-08-01) |

![find_transport_stops reads the five pinned stop resources. If the portal does not answer, the call fails with portal_unavailable. Otherwise the rows with no usable name or coordinates are dropped and counted, and the merged listing is held for a short time, unless a resource did not answer. The tool then answers either by name substring or by distance from a point, and the result carries a caveat for the dropped rows.](../assets/diagrams/transport-stop-lookup.svg)

## Contents

- [0.1 Tools: what the spec asked for and what ships](#01-tools-what-the-spec-asked-for-and-what-ships)
- [What the portal publishes](#what-the-portal-publishes)
- [Endpoints and hosts](#endpoints-and-hosts)
- [How a stop or a taxi line is found](#how-a-stop-or-a-taxi-line-is-found)
- [Limits, security and errors](#limits-security-and-errors)
- [Code, configuration and tests](#code-configuration-and-tests)

## 0.1 Tools: what the spec asked for and what ships

Status of 2026-08-03, corrected through 2026-12-18. The program is built and merged.

| Spec name | Shipped as | Notes |
|---|---|---|
| `findneareststops` | `find_transport_stops` | The radius argument is optional |
| `liststopsbyarea` | `find_transport_stops` | Merged into the same tool: two tools would have been one tool twice |
| `findtaxilines` | `find_taxi_lines` | Text search only |

### Stops: `find_transport_stops`

`find_transport_stops` reads a pinned map of five resources, 10,902 stops in all: the national
reference (8,148), TRANSTU's Tunis network (2,617), the metro, and two GTFS station files. It
shares its geo implementation with the culture tools. The merged listing is held for 5
minutes, so following `next_offset` reads each resource once (#157).

Rows with no usable name, no usable coordinates or coordinates outside Tunisia (latitude 29
to 38.5, longitude 6 to 12.5) are left out and counted, per dataset, in a partial-coverage
caveat (#158).

The survey of the five resources changed three decisions, each of which a guess would have
got wrong:

- `cartographie-des-stations-sntri` is excluded. It has 319 rows with columns named
  `stop-id`, `stop-name`, `stop-lat` and `stop-lon`, so it passes every structural check, but
  every coordinate is null. Including it would have added 319 rows that vanish silently at the
  bounds check.
- The metro dataset has two near-identical resources, both 91 rows, and only one carries
  `Latitude` and `Longitude`. The other yields 91 rows that all fail the coordinate check,
  which is a silent zero.
- `Non de station` is the metro resource's real column name, the same `Nom`/`Non` typo the
  culture portal has. It is recorded as sent.

### Taxi lines: `find_taxi_lines`

`findtaxilines` ships as `find_taxi_lines`, as text search only. Every queryable resource of
`taxis-collectifs` consumed its header row into its single column name upstream, so there is
no origin, destination or line-id field to filter on. The tool searches the line descriptions
as text, scoped by the governorate the resource title names, and returns the portal's text
verbatim. It also returns the consumed header as a line, flagged, because reading only the
rows would drop one line per governorate.

`resources_read` counts only the resources that answered and contributed a line. Resources
with no column to read and rows with no text are named in caveats (#158). The per-resource
reads share the 10-minute fan-out cache, are capped at 4 in flight and have a 20-second
budget (#160).

A resource whose title names no governorate (the Djerba and Ben Guerdane lines, both
Medenine) is still read when a governorate is given. Its lines carry no governorate, and a
partial-coverage caveat names it. No title-to-governorate override is kept, because a
hand-kept map goes stale (#284). A governorate that no title names carries a caveat listing
the ones that are named.

The tool does not manufacture an origin and a destination by splitting a description on `-`.
That is refused for the reason PDF tables are not split into fields: it would produce values
nobody can check against the source. The survey and the decision are in
`crates/tn-ckan-server/src/taxi.rs`.

### Evidence

`fixtures/ckan/transport_datastore_schemas.json` records 177 queryable resources with 110
distinct schemas. Regenerate it with `./scripts/survey-portal.sh transport`.

## What the portal publishes

The portal publishes transport reference data such as stops, collective taxi lines and
transport infrastructure. The program exposes nearest-stop lookup, area-based stop listing,
taxi-line search, and generic CKAN discovery and metadata.

Questions it is built to answer:

- What is the nearest stop to coordinates X,Y?
- What type of stop is this?
- Which taxi lines depart from governorate A?
- What is the origin and destination for line L?
- What datasets does the ministry publish?

What it does not do:

- It tracks no live vehicle.
- It has no route-planning engine.
- It performs no write operation.

The datasets, stop resources and taxi lines the portal held on 2026-08-01 are listed under
"Endpoints and hosts".

## Endpoints and hosts

The canonical base is `https://catalogue-data.transport.tn/api/3/action/`.
`/fr/api/3/action/` also answers 200.

`data.transport.tn` is not the API host. `http://data.transport.tn/api/3/action/status_show`
returns 404 HTML, as do `/api/action/`, `/fr/api/3/action/` and `/data.json`. That host is a
portal front end. The spec's earlier "confirmed base URL" was wrong.

The front end's CSP `frame-ancestors` reveals the wider estate: `catalogue-data.transport.tn`
(the API), `sso-data.transport.tn` (Keycloak) and `s3-data.transport.tn` (object storage). The
human-facing API documentation is at `https://data.transport.tn/fr/api-documentation/`.

The program calls these CKAN endpoints:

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

- `referentiel-national-d-arret`, "Référentiel National d'arrêt", XLSX and CSV, both
  `datastore_active: true`
- `referentiel-d-arret-de-la-transtu`
- `arrets-par-lignes-de-transport-du-reseau-metro-de-la-transtu`
- `taxis-collectifs`, "Lignes des taxis collectifs", 4 CSVs, all DataStore-active

GTFS is present: `q=gtfs` finds 9 datasets, including `horaires-des-voyages-de-la-transtu-gtfs`
and `horaires-des-bus-de-la-sntri-gtfs1`, and one resource has format `pb` (protobuf, likely
GTFS-Realtime). `q=arret` finds 6 and `q=bus` finds 24. Groups are `transport-terrestre`,
`transport-maritime`, `transport-aerien`, `logistique` and `meteorologie`. Formats: CSV 116,
XLSX 98, ZIP 8, GeoJSON 1.

### Known-bad upstream data

The `taxis-collectifs` table consumed its header row as a column name. The field id is the
literal string `"LIGNE:ARIANA- X20 -CITE ELBASATIN BELM'NIHLA-CENTRE COMMERCIAL"`, so the
table is a single-column dump rather than tidy data. `find_taxi_lines` returns that header as
a flagged line and the rows as free text; it does not detect headers heuristically. The
columns of the five stop resources are pinned in
`crates/tn-ckan-server/resources/transport.toml` and checked against the portal by a live
test.

## How a stop or a taxi line is found

The program uses the generic CKAN structures. Its domain types are `TransportStop`,
`CollectiveTaxiLine` and `StopType`. No geospatial query runs on the portal and there is no
index: `find_transport_stops` bounds-checks the merged, validated listing against the radius,
in `places.rs`.

A nearest-stop lookup takes three steps:

1. Read the five pinned stop resources (the merged listing is held for 5 minutes).
2. Drop and count rows with no usable name or coordinates.
3. Answer from the listing by name substring or by distance from the point (`within_km`, 25
   unasked).

A taxi-line lookup is a substring match on the line description, with a governorate taken
from the resource title. There are no origin or destination fields.

## Limits, security and errors

The source is public and read-only.

- Rate limit: 5 req/s, burst 10, the conservative default. The portal was measured on
  2026-08-15 and left there (`crates/tn-http/src/rate.rs`).
- No metadata cache. The merged stop listing is held for 5 minutes and never served stale
  ([`state-and-cache-policy.md`](../05-architecture/state-and-cache-policy.md) § 4).
- Outbound hosts are the shared allowlist in `crates/tn-http/src/allowlist.rs`:
  `catalogue-data.transport.tn` for the API, and `data.transport.tn` and
  `s3-data.transport.tn` among the resource hosts.
- Only anonymous reads were tested. Whether any non-public action requires Keycloak
  authentication is UNKNOWN. Assume it may, and fail closed.

Errors:

- An invalid latitude or longitude fails validation.
- A listing built from resources that did not all answer is not held and says so in a caveat;
  the next call reads again.
- A place listing is never served stale.
- A portal that does not answer fails the call with `portal_unavailable`.

## Code, configuration and tests

One `tn-ckan-server` serves all five CKAN portals; none of them has a crate of its own. The
resource-map code is `resource_map.rs`, and the per-subject modules are `taxi.rs` and
`places.rs`. The tools are `#[tool]` methods on one server type. There is no `spatialindex.rs`:
the radius search is a bounds check in `places.rs` over five pinned resources. The current
crate inventory is [`repo-architecture.md`](../05-architecture/repo-architecture.md) § 4,
regenerated from `Cargo.toml`.

No environment variable is offered for this portal. `TN_TRANSPORT_RPS`,
`TN_TRANSPORT_CACHE_TTL_SECS` and `TN_TRANSPORT_STOP_INDEX_TTL_SECS` were asked for in the
original spec and do not exist. The decision, per variable, is in
[`COMPATIBILITY.md`](../01-program/COMPATIBILITY.md#fourteen-variables-the-specs-asked-for-and-this-family-does-not-offer):
a portal hostname is a security control rather than configuration, and a rate or TTL knob
added before anyone reports a problem is a knob tuned by guessing. The variables this family
does read are listed in
[`DEPLOYMENT.md`](../04-ops-reference/DEPLOYMENT.md#environment), and a conformance guard
fails the build if the code reads one that is not documented.

Tests:

- Distance and bounding-box tests in `places.rs`.
- Coordinate validation tests: rows with no usable coordinates are counted, not returned.
- Live portal tests behind the `live-tests` feature (`transport_live.rs`,
  `transport_caveat_live.rs`).

The program is a static binary and speaks stdio by default. Each portal is checked for
availability and CKAN capabilities at start. A portal that does not answer does not stop the
server, and `list_portals` reports it.

<!-- refuted-endpoint-documented: this file references endpoints that live probing
     proved wrong, and explains why. See docs/07-reference/RECON-2026-08.md. -->
