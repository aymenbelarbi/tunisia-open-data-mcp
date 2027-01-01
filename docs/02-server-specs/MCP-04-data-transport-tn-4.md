# MCP-04 — data.transport.tn Transport and Logistics Open Data

`catalogue-data.transport.tn` is the CKAN catalogue of Tunisian transport: stops, shared-taxi lines and
infrastructure. `tn-transport-mcp` reads it. This page is for a reviewer or a contributor.

**It has been unreachable since 2026-10-12, in Tunisia as well.** `find_transport_stops` and `find_taxi_lines`
fail with `portal_unavailable`, and say that no other portal has the data.

![A timeline of the transport catalogue. 1 August 2026: it answers and holds 136 datasets. 5 October: its last answer. 12 October: it can no longer be reached. 11 and 21 December: still no answer. 1 January 2027: no answer in Tunis either, in four rounds.](../assets/diagrams/transport-outage.svg)

| Date | What was seen |
|---|---|
| 2026-12-11 | the TLS connection is reset after the ClientHello, and port 80 does not connect |
| 2026-12-21 | five requests out of five end in `Connection reset by peer`; `http://data.transport.tn` does not connect; `www.transport.tn` answers 200 |
| 2027-01-01 | no answer to a probe in Tunis, in four rounds |

Evidence and next step:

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

The program is built. Beside the generic tools it has two of its own:

| Spec name | Shipped as | Notes |
|---|---|---|
| `findneareststops` | `find_transport_stops` | The radius argument is optional |
| `liststopsbyarea` | `find_transport_stops` | The same question, so the same tool |
| `findtaxilines` | `find_taxi_lines` | Text search only |

### Stops: `find_transport_stops`

It reads five pinned resources, 10,902 stops: the national reference (8,148), TRANSTU's network in Tunis
(2,617), the metro, and two GTFS station files. The list is kept for 5 minutes, so the next page costs no
request (#157). A row without a usable name, without coordinates, or outside Tunisia (latitude 29 to 38.5,
longitude 6 to 13.7) is left out, and a caveat counts them for each dataset (#158).

| What the survey found | What was decided |
|---|---|
| `cartographie-des-stations-sntri`: 319 rows with the right columns (`stop-id`, `stop-name`, `stop-lat`, `stop-lon`) and every coordinate null | left out |
| The metro has two files of 91 rows, and only one has `Latitude` and `Longitude` | that one is pinned. The other would give 91 rows and no stop |
| The name column of the metro is `Non de station` | kept as the portal writes it |

### Taxi lines: `find_taxi_lines`

The tables of `taxis-collectifs` have one column each, and the first line of each file became the name of that
column. So there is no origin, no destination and no line number to filter on, and the tool searches text.

| Question | Answer |
|---|---|
| What is returned? | the portal's text, as it is, and the column name as one more line, flagged. Without it one line of each governorate would be lost |
| Which governorate? | the one in the title of the file. Two files name none (Djerba and Ben Guerdane, both in Medenine): they are read all the same, and a caveat names them. A list kept by hand would go out of date (#284) |
| A governorate that no title names | a caveat lists those that are named |
| What does `resources_read` count? | the files that answered and gave a line. The others are named in caveats (#158) |
| How much at once? | 4 reads, 20 seconds in all, each kept for 10 minutes (#160) |
| Why not split "A - B" into origin and destination? | nobody could check the result against the source |

The survey is in `crates/tn-ckan-server/src/taxi.rs`.

### Evidence

`fixtures/ckan/transport_datastore_schemas.json` holds 177 queryable resources with 110 different schemas.
`./scripts/survey-portal.sh transport` makes it again.

## What the portal publishes

| A user asks | The tool |
|---|---|
| The nearest stop to this point? Stops in this area? | `find_transport_stops` |
| Which taxi lines leave this governorate? | `find_taxi_lines` |
| Which datasets does the ministry publish? | `search_tunisian_open_data` |

It follows no vehicle, plans no route and writes nothing.

## Endpoints and hosts

| Address | Result |
|---|---|
| `https://catalogue-data.transport.tn/api/3/action/` | the API. `/fr/api/3/action/` answers as well |
| `http://data.transport.tn/api/3/action/status_show` | 404: this host is the front page, not the API. `/api/action/`, `/fr/api/3/action/` and `/data.json` answer 404 too |
| `sso-data.transport.tn` | Keycloak, for signing in |
| `s3-data.transport.tn` | the files |
| `https://data.transport.tn/fr/api-documentation/` | documentation for people |

| CKAN action | For |
|---|---|
| `package_search`, `package_show`, `resource_show` | datasets and resources |
| `organization_list`, `organization_show` | publishers |
| `group_list`, `group_show` | themes |
| `datastore_search` | stops and taxi lines |
| `datastore_search_sql` | never called: [MCP-01](./MCP-01-data-gov-tn.md) § 2 |

### Verified datasets (2026-08-01)

| Dataset | |
|---|---|
| `referentiel-national-d-arret` | "Référentiel National d'arrêt", XLSX and CSV, both queryable |
| `referentiel-d-arret-de-la-transtu` | stops of TRANSTU |
| `arrets-par-lignes-de-transport-du-reseau-metro-de-la-transtu` | stops of the metro |
| `taxis-collectifs` | "Lignes des taxis collectifs", 4 CSV files, all queryable |
| `horaires-des-voyages-de-la-transtu-gtfs`, `horaires-des-bus-de-la-sntri-gtfs1` and 7 more | GTFS. One resource has the format `pb`, likely GTFS-Realtime |

| | |
|---|---|
| Datasets by word | `gtfs` 9, `arret` 6, `bus` 24 |
| Files by format | CSV 116, XLSX 98, ZIP 8, GeoJSON 1 |
| Themes | `transport-terrestre`, `transport-maritime`, `transport-aerien`, `logistique`, `meteorologie` |

### Known-bad upstream data

In `taxis-collectifs` the name of a column is
`"LIGNE:ARIANA- X20 -CITE ELBASATIN BELM'NIHLA-CENTRE COMMERCIAL"`: a line of data. The tool returns it as a
flagged line, and guesses at no other header. The columns of the five stop files are pinned in
`crates/tn-ckan-server/resources/transport.toml`, and a live test compares them with the portal.

## How a stop or a taxi line is found

![A class diagram. Places has the portal, the collection, how many matched, the next offset, the day the map was checked and the resources that were read. It has many Place rows: name, latitude, longitude, venue, category, distance and the dataset the row came from. TaxiLines has many TaxiLine rows: the description as published, the governorate with its codes and the resource it came from.](../assets/diagrams/places-and-lines.svg)

| | Stops | Taxi lines |
|---|---|---|
| Read | the five pinned files | each file of `taxis-collectifs` |
| Left out | rows without a name or a usable point, counted | files without a column, named |
| Found by | part of the name, or distance from a point (`within_km`, 25 unasked) | part of the description, and the governorate of the file's title |
| Where | in `places.rs`, over the whole list: no index, and nothing computed by the portal | in `taxi.rs` |

## Limits, security and errors

| Subject | Rule |
|---|---|
| Access | public, read-only |
| Rate | 5 req/s, burst 10. Measured on 2026-08-15 and left there (`crates/tn-http/src/rate.rs`) |
| Cache | the list of stops, 5 minutes, never served old ([`state-and-cache-policy.md`](../05-architecture/state-and-cache-policy.md) § 4) |
| Hosts | `catalogue-data.transport.tn`, and for files `data.transport.tn` and `s3-data.transport.tn` (`crates/tn-http/src/allowlist.rs`) |
| Signing in | only anonymous reads were tried. Whether some action needs Keycloak is UNKNOWN, so a refusal is a failure |

| Situation | Outcome |
|---|---|
| A latitude or longitude that cannot be | refused |
| One of the files did not answer | the list is not kept, a caveat says so, and the next call reads again |
| The portal does not answer | `portal_unavailable` |

## Code, configuration and tests

| Subject | |
|---|---|
| Code | `tn-ckan-server` serves all five CKAN portals. `resource_map.rs`, `taxi.rs` and `places.rs` hold this portal's subjects. Inventory: [`repo-architecture.md`](../05-architecture/repo-architecture.md) § 4 |
| Variables | none for this portal. `TN_TRANSPORT_RPS`, `TN_TRANSPORT_CACHE_TTL_SECS` and `TN_TRANSPORT_STOP_INDEX_TTL_SECS` were asked for and do not exist ([why](../01-program/COMPATIBILITY.md#fourteen-variables-the-specs-asked-for-and-this-family-does-not-offer)). Those that exist: [`DEPLOYMENT.md`](../04-ops-reference/DEPLOYMENT.md#environment) |
| Tests | distances, the bounds of the country, rows without coordinates; and live tests behind `live-tests` (`transport_live.rs`, `transport_caveat_live.rs`) |
| Deployment | one static program, over stdio unless told otherwise. Each portal is checked at start; one that is silent does not stop the server, and `list_portals` names it |

<!-- refuted-endpoint-documented: this file references endpoints that live probing
     proved wrong, and explains why. See docs/07-reference/RECON-2026-08.md. -->
