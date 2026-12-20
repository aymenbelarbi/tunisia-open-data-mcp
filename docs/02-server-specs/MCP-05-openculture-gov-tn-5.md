# MCP-05 — openculture.gov.tn Culture Open Data

`www.openculture.gov.tn` is the Tunisian culture portal. It publishes cultural institutions,
events, heritage and statistics, and `tn-openculture-mcp` reads it. It runs CKAN 2.11.7, an
upgrade recorded on 2026-12-11, and it is served over HTTP only, with no TLS. This page tells a
reviewer or contributor what the portal holds, how the two domain tools place its rows, and
what the plaintext transport means for what you send.

| | |
|---|---|
| Portal | http://www.openculture.gov.tn, HTTP only, no TLS available |
| Platform | CKAN 2.11.7 since an upgrade between 2026-08 and 2026-12-11; CKAN 2.5.3 (2016-era) with DataStore and datapusher before it |
| Program | `tn-openculture-mcp`, also one of the four portals of the bundled `tn-opendata-mcp` |
| Server code | `tn-ckan-server`, shared with MCP-01, MCP-02 and MCP-04; client `tn-ckan-client`, whose `CkanClientConfig` carries the action-path prefix (`/api/3/action/` here, as everywhere) |
| Tools | 13: MCP-01's eleven generic tools (see its § 0.1) plus the two domain tools, which take no `portal` argument ([`single-portal-surface.txt`](../../tests/conformance/golden/single-portal-surface.txt)) |
| Endpoints verified | 2026-08-01, see [`RECON-2026-08.md`](../07-reference/RECON-2026-08.md) |
| Scale | 328 datasets (2026-08-01) |

![find_cultural_sites and find_cultural_events read the resources pinned in openculture.toml. Each row is placed using the map: a fallback name column and degrees-minutes-seconds coordinates are read. Rows with no usable name, no usable coordinates or coordinates outside Tunisia are dropped and counted in a caveat. The merged listing is held for a short time, unless a resource did not answer, and the answer carries the dataset each row came from.](../assets/diagrams/culture-place-listing.svg)

## Contents

- [0.1 Tools: what the spec asked for and what ships](#01-tools-what-the-spec-asked-for-and-what-ships)
- [What the portal publishes](#what-the-portal-publishes)
- [Endpoints and hosts](#endpoints-and-hosts)
- [What the program returns](#what-the-program-returns)
- [Limits, security and errors](#limits-security-and-errors)
- [Code, configuration and tests](#code-configuration-and-tests)

## 0.1 Tools: what the spec asked for and what ships

Status of 2026-08-03, corrected through 2026-12-18. The program is built and merged. The
generic CKAN tools are shared with MCP-01 (see its § 0.1). The two domain tools are specific
to this portal.

| Spec name | Implemented as | Notes |
|---|---|---|
| `findculturalinstitutions` | `find_cultural_sites` | Renamed. "Institutions" excludes monuments and archaeological sites, which are most of what the tool returns. |
| `findculturalevents` | `find_cultural_events` | Four of the nine resources: Nabeul, Sousse, Tozeur and a national list; each row names its dataset because the years and regions differ |

### Why the tools read a pinned resource map

Both tools read a pinned resource map rather than searching:
[`openculture.toml`](../../crates/tn-ckan-server/resources/openculture.toml), nine resources of
the portal's 87, verified against the live portal on 2026-08-03.

Only nine are pinned because the 87 queryable resources return 87 different schemas, most of
them subsidy and statistics tables that name no entity and carry no coordinates. The nine
answer "where is it and what is it called": 1,452 rows, of which about 1,210 map.

### Three upstream properties the map absorbs

Each was found by measurement, not by reading a dataset title.

- Column names carry the portal's own typos (`Non_ de _ festivals`, `musse_name_f`,
  `Categoris`), and latitude is spelled four different ways. The file records what the portal
  sends, not what it should have sent.
- One resource is keyed entirely in Arabic (`المهرجان`, with bare `X` and `Y` axes).
- The 929 classified monuments store coordinates as degrees-minutes-seconds (`36°55'3.90"N`),
  and the national museums populate the French name column for only 63 of 302 rows. The map declares a
  fallback column and the parser reads DMS, so these rows are kept rather than dropped.

`resource_map_live` revalidates the file against the portal and names the column that changed
when one drifts.

### What a place listing guarantees

- A row with no usable name, no usable coordinates or coordinates outside Tunisia (latitude 29
  to 38.5, longitude 6 to 12.5) is left out and counted, per dataset, in a partial-coverage
  caveat (#158).
- The merged listing is held for 5 minutes, so following `next_offset` reads each resource
  once, and the answer carries the time of that read (#157).
- A DataStore field name with a control character is shown, and accepted by
  `query_tabular_dataset`, written `\u{82}`. This portal has `Nombres d'activit\u{82}s 2023`
  (#285).

## What the portal publishes

The portal publishes cultural institutions, events, heritage and statistics. The program
searches cultural institutions and cultural events, offers generic CKAN discovery, and
queries rows of read-only DataStore resources.

Questions it is built to answer:

- Which museums, theaters or libraries exist in governorate X?
- What cultural events are happening in city Y?
- What heritage-site details are available?
- What datasets does the ministry publish?

What it does not do:

- It offers no ticketing or booking.
- It proxies no media.
- It performs no write operation.

### What the portal held on 2026-08-01

The prefix is `/api/3/action/` and the portal held 328 datasets. The column survey is in the
section above.

Search volumes: `q=festival` 52, `q=patrimoine` 45, `q=bibliotheque` 30, `q=musee` 18,
`q=theatre` 8. Real dataset names include `liste-et-localisation-de-musees-nationaux`,
`geolocalisation-des-festivals-d-ete-nabeul-2019`,
`liste-de-l-inventaire-du-patrimoine-immateriel` and `subventions-arts-plastiques-2024`.

Organizations: `ministere-des-affaires-culturelles`, `bibliotheque-nationale`,
`centre-national-du-cinema-et-de-l-image-cnci`,
`agence-de-mise-en-valeur-du-patrimoine-et-de-promotion-culturelle` and
`centre-des-musiques-arabes-et-mediterraneennes-ennejma-ezzahra`. There are 12 groups,
including `patrimoine`, `arts-sceniques`, `arts-plastiques`, `livre`,
`manifestations-et-festivals-culturels`, `budget` and `culture-par-region`.

Formats: CSV 298, XLSX 183, XLS 100, PDF 36, GeoJSON 3, KML 1. The portal is CSV-dominant,
unlike agridata.

DataStore is populated and better typed than agridata's. Resource
`8694dfae-bde5-449f-83fc-9bb6d023932c` returns real typed fields: `Annee` (numeric),
`Nombre_BP`, `Nombre_BP_IT`, `Nombre_de_lecteurs`, `Nombre_de_Abonnes`,
`Nombre_de_livres_lus` and `Nombre_de_livres_pretes`. One field id contains a stray space,
`Nombre_de _emprunteurs`, so field ids must be used verbatim and never reconstructed.

## Endpoints and hosts

The canonical base is `http://www.openculture.gov.tn/api/3/action/`. `/api/action/` and
`/fr/api/3/action/` also return 200, and both the apex and `www.` respond.

The `/apiaction/` prefix does not exist.
`http://www.openculture.gov.tn/apiaction/status_show` returns 404 (154 bytes). The prefix in
the original spec was almost certainly a typo for `/api/3/action/`. This portal uses the
standard CKAN prefix like every other portal in the family. The client keeps the prefix as
`CkanClientConfig::action_path_prefix`, set to `/api/3/action/` for every portal; an operator
cannot change it.

### No HTTPS: plaintext only

`https://www.openculture.gov.tn/` fails with `Recv failure: Connection reset by peer`. Port
443 is not served. All traffic to this portal, including any query parameters, travels in the
clear. This is a real security constraint, and the program never downgrades silently:

- the portal's profile declares it;
- each host is logged once at start-up;
- every result carries a `plaintext_transport` caveat;
- `list_portals` reports it;
- `TN_REFUSE_PLAINTEXT=1` refuses the requests. Remote mode refuses them unless
  `TN_REFUSE_PLAINTEXT=0`, and `list_portals` then reports `reachability` as `refused`.

The limit is recorded in [`KNOWN-LIMITATIONS.md`](../04-ops-reference/KNOWN-LIMITATIONS.md).

### The portal's CKAN version

The portal was upgraded to CKAN 2.11.7 by 2026-12-11
([`REVERIFY-2026-12-11.md`](../07-reference/REVERIFY-2026-12-11.md)). The server was built
against CKAN 2.5.3, a 2016 release that predates much of the modern Action API: it has no
`activity` plugin and a different `package_search` facet behaviour. The shared client detects
capabilities at runtime rather than assuming parity with the 2.9 and 2.10 portals, which is
why the upgrade broke nothing.

### CKAN endpoints used

- `package_search`
- `package_show`
- `resource_show`
- `organization_list`
- `organization_show`
- `group_list`
- `group_show`
- `datastore_search`

### Denylisted endpoints

- Every CKAN write action, and any write or delete operation. The enumerated list is
  `FORBIDDEN` in [`tests/conformance/tests/read_only.rs`](../../tests/conformance/tests/read_only.rs),
  which is executable.
- `datastore_search_sql`, refused family-wide by design; see
  [`ENDPOINT-REFERENCE.md`](../04-ops-reference/ENDPOINT-REFERENCE.md).

## What the program returns

The program uses the generic CKAN structs. Its domain types are `CulturalInstitution`,
`CulturalEvent` and `CulturalInstitutionType`.

The actual DataStore columns were confirmed from live schema discovery and are pinned in
`openculture.toml` (see "Why the tools read a pinned resource map"). The place rows the tools
return are `name`, coordinates, venue or category where the portal records them, and the
dataset each row came from.

## Limits, security and errors

The source is public and read-only, and reads need no API key.

- Rate limit: 5 req/s, burst 10. The portal tolerated concurrency 24 in the 2026-08-06
  measurement and has returned 503 in earlier work, so it was left at the conservative rate
  (`crates/tn-http/src/rate.rs`).
- Outbound hosts are the shared allowlist in `crates/tn-http/src/allowlist.rs`. This portal's
  API host is `www.openculture.gov.tn`, and the apex `openculture.gov.tn` is listed too.
- Any request that attempts to hit a write path is rejected.

Errors:

- A pinned column that disappeared is reported by name, with what it probably became, and
  says which collection loses what.
- A row the tool cannot place is left out and counted in a caveat, never guessed.
- A resource that did not answer is named in the partial-coverage caveat, and the listing is
  not held.

## Code, configuration and tests

One `tn-ckan-server` serves all four CKAN portals; none of them has a crate of its own. The
resource-map code is `resource_map.rs`, and the per-subject module is `places.rs`. The tools
are `#[tool]` methods on one server type. The current crate inventory is
[`repo-architecture.md`](../05-architecture/repo-architecture.md) § 4, regenerated from
`Cargo.toml`.

No environment variable is offered for this portal. `TN_OPENCULTURE_BASE_HOST`,
`TN_OPENCULTURE_ACTION_PATH_PREFIX`, `TN_OPENCULTURE_RPS` and `TN_OPENCULTURE_CACHE_TTL_SECS`
were asked for in the original spec and do not exist. The decision, per variable, is in
[`COMPATIBILITY.md`](../01-program/COMPATIBILITY.md#fourteen-variables-the-specs-asked-for-and-this-family-does-not-offer):
a portal hostname is a security control rather than configuration, and a rate or TTL knob
added before anyone reports a problem is a knob tuned by guessing. The variables this family
does read are listed in
[`DEPLOYMENT.md`](../04-ops-reference/DEPLOYMENT.md#environment), and a conformance guard
fails the build if the code reads one that is not documented.

Tests:

- Denylist tests (`tests/conformance/tests/read_only.rs`).
- Resource-map parsing and validation tests, and `resource_map_live` against the portal.
- Place-listing tests: DMS coordinates, drop counting, paging and the listing hold.
- Live integration tests behind the `live-tests` feature (`culture_live.rs`).

The program is a static binary and speaks stdio by default. Each portal is checked for
availability and CKAN capabilities at start, and a portal that does not answer does not stop
the server.

<!-- refuted-endpoint-documented: this file references endpoints that live probing
     proved wrong, and explains why. See docs/07-reference/RECON-2026-08.md. -->
