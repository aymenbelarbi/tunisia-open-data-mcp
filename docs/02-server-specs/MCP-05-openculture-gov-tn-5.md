# MCP-05 — openculture.gov.tn Culture Open Data

`www.openculture.gov.tn` is the portal of the culture ministry: institutions, events, heritage and statistics.
`tn-openculture-mcp` reads it, over plain HTTP, because the portal offers no TLS. This page is for a reviewer
or a contributor.

| | |
|---|---|
| Portal | http://www.openculture.gov.tn, HTTP only, no TLS available |
| Platform | CKAN 2.11.7 on 2026-12-11, with DataStore |
| Program | `tn-openculture-mcp`, also one of the five portals of the bundled `tn-opendata-mcp` |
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

The program is built. The generic tools are those of MCP-01 (§ 0.1). Two more belong to this portal:

| Spec name | Implemented as | Notes |
|---|---|---|
| `findculturalinstitutions` | `find_cultural_sites` | Renamed. "Institutions" excludes monuments and archaeological sites, which are most of what the tool returns. Seven of the eleven resources |
| `findculturalevents` | `find_cultural_events` | Four of the eleven resources: Nabeul, Sousse, Tozeur and a national list; each row names its dataset because the years and regions differ |

### Why the tools read a pinned resource map

87 resources can be queried, and they have 87 different schemas. Most are tables of subsidies or statistics that
name no place. Nine answer "where is it, and what is it called". Two more do, the national lists of cultural centres
and of public libraries, which the search terms of that survey do not find. Those eleven are pinned in
[`openculture.toml`](../../crates/tn-ckan-server/resources/openculture.toml), checked against the portal on
2027-01-02. Of the lists that `find_cultural_sites` reads:

![One bar for the 2,028 rows of the seven lists of cultural places, counted on 2 January 2027. 1,758 are returned with a place on the map. 270 have no usable name or coordinates: they are left out and counted in a caveat.](../assets/diagrams/culture-rows-placed.svg)

### Three upstream properties the map absorbs

| What the portal sends | What the map does |
|---|---|
| Names with its own spelling: `Non_ de _ festivals`, `musse_name_f`, `Categoris`, and four spellings of latitude | keeps them as sent |
| One resource all in Arabic (`المهرجان`), with axes called `X` and `Y` | names those columns |
| 929 monuments with degrees, minutes and seconds (`36°55'3.90"N`) | reads the degrees. 28 rows close the seconds with the sign of degrees (`36° 50' 52°`) and are left out, because two readings are possible |
| A list of 302 museums in which 239 rows have neither a name nor a position | leaves them out |
| Cultural centres and public libraries with a column for a French name that is empty in all 576 rows | reads the Arabic name, so a search for one of them has to be in Arabic |

`resource_map_live` compares the file with the portal and names a column that changed.

### What a place listing guarantees

| Point | Rule |
|---|---|
| A row without a usable name or point, or outside Tunisia (latitude 29 to 38.5, longitude 6 to 13.7) | left out, and counted for each dataset in a caveat (#158) |
| A point that one list gives to three places or more, as for 296 of the 901 monuments that have a position | returned, and a caveat says how many of the places returned it concerns (#741) |
| The list | kept for 5 minutes, so the next page costs no request. The answer carries the time it was read (#157) |
| A column name with a control character | shown, and accepted by `query_tabular_dataset`, as `\u{82}`: this portal has `Nombres d'activit\u{82}s 2023` (#285) |

## What the portal publishes

| A user asks | The tool |
|---|---|
| Which museums, theatres or libraries are in this governorate? Which heritage sites? | `find_cultural_sites` |
| Which festivals are in this town? | `find_cultural_events` |
| Which datasets does the ministry publish? | `search_tunisian_open_data` |

It sells no ticket, passes on no picture or film, and writes nothing.

### What the portal held on 2026-08-01

| | |
|---|---|
| Datasets | 328 |
| By word | `festival` 52, `patrimoine` 45, `bibliotheque` 30, `musee` 18, `theatre` 8 |
| For example | `liste-et-localisation-de-musees-nationaux`, `geolocalisation-des-festivals-d-ete-nabeul-2019`, `liste-de-l-inventaire-du-patrimoine-immateriel`, `subventions-arts-plastiques-2024` |
| Publishers | `ministere-des-affaires-culturelles`, `bibliotheque-nationale`, `centre-national-du-cinema-et-de-l-image-cnci`, `agence-de-mise-en-valeur-du-patrimoine-et-de-promotion-culturelle`, `centre-des-musiques-arabes-et-mediterraneennes-ennejma-ezzahra` |
| Themes | 12, among them `patrimoine`, `arts-sceniques`, `arts-plastiques`, `livre`, `manifestations-et-festivals-culturels`, `budget`, `culture-par-region` |
| Files | CSV 298, XLSX 183, XLS 100, PDF 36, GeoJSON 3, KML 1 |
| Column types | better than agridata's. `8694dfae-bde5-449f-83fc-9bb6d023932c` has real numbers: `Annee`, `Nombre_BP`, `Nombre_BP_IT`, `Nombre_de_lecteurs`, `Nombre_de_Abonnes`, `Nombre_de_livres_lus`, `Nombre_de_livres_pretes` |
| Column names | use them letter for letter: one is `Nombre_de _emprunteurs`, with a space |

## Endpoints and hosts

| Address | Result |
|---|---|
| `http://www.openculture.gov.tn/api/3/action/` | the one to use |
| `/api/action/` and `/fr/api/3/action/` on the same host, and the host without `www.` | 200 as well |
| `http://www.openculture.gov.tn/apiaction/status_show` | 404: this prefix does not exist |

`CkanClientConfig::action_path_prefix` is `/api/3/action/` for every portal, and an operator cannot change it.

### No HTTPS: plaintext only

`https://www.openculture.gov.tn/` ends in `Recv failure: Connection reset by peer`. So what you ask this portal
travels in the clear, and the program says so every time:

| Where | |
|---|---|
| At start | each such host is logged once |
| In every result | a `plaintext_transport` caveat |
| In `list_portals` | it is named |
| `TN_REFUSE_PLAINTEXT=1` | refuses the portal. Remote mode refuses it unless `TN_REFUSE_PLAINTEXT=0`. `list_portals` then gives `reachability` as `refused` |

See [`KNOWN-LIMITATIONS.md`](../04-ops-reference/KNOWN-LIMITATIONS.md).

### The portal's CKAN version

The portal ran CKAN 2.5.3, of 2016, in August 2026 and CKAN 2.11.7 on 2026-12-11
([`REVERIFY-2026-12-11.md`](../07-reference/REVERIFY-2026-12-11.md)). The upgrade broke nothing, because the
client asks each portal what it can do and does not assume a version.

### CKAN endpoints used

| Action | For |
|---|---|
| `package_search`, `package_show`, `resource_show` | datasets and resources |
| `organization_list`, `organization_show` | publishers |
| `group_list`, `group_show` | themes |
| `datastore_search` | rows |

### Denylisted endpoints

| Excluded | Where it is held |
|---|---|
| Every CKAN action that writes or deletes | `FORBIDDEN` in [`tests/conformance/tests/read_only.rs`](../../tests/conformance/tests/read_only.rs) |
| `datastore_search_sql` | [`ENDPOINT-REFERENCE.md`](../04-ops-reference/ENDPOINT-REFERENCE.md) |

## What the program returns

![A class diagram. Places has the portal, the collection, how many matched, the next offset, the day the map was checked and the resources that were read. It has many Place rows: name, latitude, longitude, venue, category, distance and the dataset the row came from. TaxiLines has many TaxiLine rows: the description as published, the governorate with its codes and the resource it came from.](../assets/diagrams/places-and-lines.svg)

Both tools return `Places`. The columns they read are pinned in `openculture.toml`. The records of the catalogue
itself are those of [MCP-01](./MCP-01-data-gov-tn.md#3-data-model).

## Limits, security and errors

| Subject | Rule |
|---|---|
| Access | public, read-only, no key |
| Rate | 5 req/s, burst 10. The portal took 24 requests at once on 2026-08-06 and had answered 503 before, so the rate stayed low (`crates/tn-http/src/rate.rs`) |
| Hosts | `www.openculture.gov.tn` and `openculture.gov.tn` (`crates/tn-http/src/allowlist.rs`) |
| Writing | refused |

| Situation | Outcome |
|---|---|
| A pinned column is gone | it is named, with what it probably became and which list loses what |
| A row cannot be placed | left out and counted, never guessed |
| A resource did not answer | named in a caveat, and the list is not kept |

## Code, configuration and tests

| Subject | |
|---|---|
| Code | `tn-ckan-server` serves all five CKAN portals. `resource_map.rs` and `places.rs` hold this portal's subjects. Inventory: [`repo-architecture.md`](../05-architecture/repo-architecture.md) § 4 |
| Variables | none for this portal. `TN_OPENCULTURE_BASE_HOST`, `TN_OPENCULTURE_ACTION_PATH_PREFIX`, `TN_OPENCULTURE_RPS` and `TN_OPENCULTURE_CACHE_TTL_SECS` were asked for and do not exist ([why](../01-program/COMPATIBILITY.md#fourteen-variables-the-specs-asked-for-and-this-family-does-not-offer)). Those that exist: [`DEPLOYMENT.md`](../04-ops-reference/DEPLOYMENT.md#environment) |
| Tests | the refused actions (`tests/conformance/tests/read_only.rs`); the resource map, and `resource_map_live` against the portal; degrees, counting, paging and the kept list; live tests behind `live-tests` (`culture_live.rs`) |
| Deployment | one static program, over stdio unless told otherwise. Each portal is checked at start, and one that is silent does not stop the server |

<!-- refuted-endpoint-documented: this file references endpoints that live probing
     proved wrong, and explains why. See docs/07-reference/RECON-2026-08.md. -->
