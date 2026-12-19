# MCP-05 — openculture.gov.tn Culture Open Data

## 0. Document control
- **MCP name:** tn-openculture-mcp
- **Tier:** 2
- **Source portal:** http://www.openculture.gov.tn — **HTTP only, no TLS available**
- **Underlying platform:** CKAN 2.11.7 since an upgrade between 2026-08 and 2026-12-11; CKAN 2.5.3 (2016-era) with DataStore and datapusher before it
- **Endpoints verified:** 2026-08-01 — see `docs/07-reference/RECON-2026-08.md`
- **Scale:** 328 datasets
- **Target language:** Rust
- **Dependency model:** Reuses `tn-ckan-client`, whose `CkanClientConfig` carries the action-path prefix (`/api/3/action/` here, as everywhere).


## 0.1 Implementation status — 2026-08-03, corrected through 2026-12-18

Built and merged, as `tn-openculture-mcp` and as one of the four portals in the bundled
`tn-opendata-mcp`. The generic CKAN tools are shared with MCP-01 (see its § 0.1); the two
domain tools are specific to this portal and take no `portal` argument. `tn-openculture-mcp`
serves MCP-01's eleven tools plus these two, 13 in all
([`single-portal-surface.txt`](../../tests/conformance/golden/single-portal-surface.txt)).

| Spec name | Implemented as | Notes |
|---|---|---|
| `findculturalinstitutions` | **`find_cultural_sites`** | Renamed. "Institutions" excludes monuments and archaeological sites, which are most of what the tool returns. |
| `findculturalevents` | `find_cultural_events` | Four of the nine resources: Nabeul, Sousse, Tozeur and a national list; each row names its dataset because the years and regions differ |

Both read a **pinned resource map** rather than searching:
[`openculture.toml`](../../crates/tn-ckan-server/resources/openculture.toml), nine
resources of the portal's 87, verified against the live portal on 2026-08-03.

Why pinned, and why only nine: the 87 queryable resources return **87 different schemas**,
most of them subsidy and statistics tables that name no entity and carry no coordinates.
The nine are the ones that answer "where is it and what is it called" — 1,452 rows,
of which ~1,210 map.

Three upstream properties the map exists to absorb, each found by measurement rather than
by reading a dataset title:

- Column names carry the portal's own typos — `Non_ de _ festivals`, `musse_name_f`,
  `Categoris` — and latitude is spelled four different ways. The file records what the
  portal sends, not what it should have.
- One resource is keyed entirely in Arabic (`المهرجان`, with bare `X`/`Y` axes).
- The 929 classified monuments store coordinates as degrees-minutes-seconds
  (`36°55'3.90"N`), and the national museums populate the French name column for only 63
  of 302 rows. Both were silently dropping rows until the map declared a fallback and the
  parser learned DMS.

`resource_map_live` revalidates the file against the portal and names the column that
changed when one drifts.

Since the first build: a row with no usable name, no usable coordinates or coordinates outside
Tunisia (latitude 29 to 38.5, longitude 6 to 12.5) is left out and counted, per dataset, in a
partial-coverage caveat (#158); the merged listing is held for 5 minutes so that following
`next_offset` reads each resource once, and the answer carries the time of that read (#157). A DataStore
field name with a control character (this portal has `Nombres d'activit\u{82}s 2023`) is shown and
accepted by `query_tabular_dataset` written `\u{82}` (#285).

## 1. Domain and use cases
This portal publishes cultural institutions, events, heritage, and statistics.

### What this MCP should expose
- Search cultural institutions.
- Search cultural events.
- Generic CKAN discovery.
- Row queries on read-only DataStore resources.

### Primary user questions
- Which museums, theaters, or libraries exist in governorate X?
- What cultural events are happening in city Y?
- What heritage-site details are available?
- What datasets does the ministry publish?

### Explicit exclusions
- No ticketing or booking.
- No media proxying.
- No write operations.

## 2. Base URLs and endpoints
### Verified base URL
- `http://www.openculture.gov.tn/api/3/action/` — canonical.
- `/api/action/` and `/fr/api/3/action/` also return 200. Both the apex and `www.` respond.

### The `/apiaction/` prefix does not exist
`http://www.openculture.gov.tn/apiaction/status_show` returns **404** (154 bytes). The
earlier "verified base URL" in this spec was almost certainly a typo for `/api/3/action/`.
This portal uses the standard CKAN prefix like every other portal in the family.

The client keeps the prefix as `CkanClientConfig::action_path_prefix`, set to `/api/3/action/`
for every portal; it is not a setting an operator can change.

### No HTTPS — plaintext only
`https://www.openculture.gov.tn/` fails with `Recv failure: Connection reset by peer`.
Port 443 is not served. All traffic to this portal, including any query parameters,
travels in the clear. This is a real security constraint, and it is never silently downgraded: the
portal's profile declares it, each host is logged once at start-up, every result carries a
`plaintext_transport` caveat, `list_portals` reports it, and `TN_REFUSE_PLAINTEXT=1` refuses the
requests (remote mode does unless `TN_REFUSE_PLAINTEXT=0`; `list_portals` then reports `reachability` as `refused`). It is recorded in
[`KNOWN-LIMITATIONS.md`](../04-ops-reference/KNOWN-LIMITATIONS.md).

### CKAN 2.5.3 compatibility

> **Upgraded to 2.11.7 by 2026-12-11** ([`REVERIFY-2026-12-11.md`](../07-reference/REVERIFY-2026-12-11.md)).
> What follows describes the 2.5.3 the server was built against; runtime capability
> detection is why the upgrade broke nothing.

This was a 2016 release and predates much of the modern Action API surface — no `activity`
plugin, different `package_search` facet behaviour. The shared client must detect
capabilities at runtime rather than assuming parity with the 2.9/2.10 portals.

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
  which is executable; this section named two of the nine.
- `datastore_search_sql` — refused family-wide by design; see
  [`ENDPOINT-REFERENCE.md`](../04-ops-reference/ENDPOINT-REFERENCE.md).

## 3. Data model
### Shared types
Use CKAN generic structs.

### Normalized domain types
- `CulturalInstitution`
- `CulturalEvent`
- `CulturalInstitutionType`

### Mapping rule
The actual DataStore columns were confirmed from live schema discovery and are pinned in `openculture.toml` (§ 0.1). The place rows the tools return are `name`, coordinates, venue or category where the portal records them, and the dataset each row came from.

## 4. Query patterns
### Reconnaissance status (2026-08-01)

Steps 1 and 2 are **done**: the prefix is `/api/3/action/` and the portal holds 328
datasets. The column survey (steps 3 and 4) is done: see § 0.1.

Verified content — `q=festival` 52, `q=patrimoine` 45, `q=bibliotheque` 30, `q=musee` 18,
`q=theatre` 8. Real dataset names include `liste-et-localisation-de-musees-nationaux`,
`geolocalisation-des-festivals-d-ete-nabeul-2019`,
`liste-de-l-inventaire-du-patrimoine-immateriel`, `subventions-arts-plastiques-2024`.

Organizations: `ministere-des-affaires-culturelles`, `bibliotheque-nationale`,
`centre-national-du-cinema-et-de-l-image-cnci`,
`agence-de-mise-en-valeur-du-patrimoine-et-de-promotion-culturelle`,
`centre-des-musiques-arabes-et-mediterraneennes-ennejma-ezzahra`. 12 groups including
`patrimoine`, `arts-sceniques`, `arts-plastiques`, `livre`,
`manifestations-et-festivals-culturels`, `budget`, `culture-par-region`.

Formats: CSV 298, XLSX 183, XLS 100, PDF 36, GeoJSON 3, KML 1 — CSV-dominant, unlike agridata.

**DataStore is populated and better typed than agridata's.** Resource
`8694dfae-bde5-449f-83fc-9bb6d023932c` returns real typed fields: `Annee` (numeric),
`Nombre_BP`, `Nombre_BP_IT`, `Nombre_de_lecteurs`, `Nombre_de_Abonnes`,
`Nombre_de_livres_lus`, `Nombre_de_livres_pretes`. Note one field id contains a stray
space — `Nombre_de _emprunteurs` — so field ids must be used verbatim, never
reconstructed.

## 5. Tool definitions
- `findculturalinstitutions`
- `findculturalevents`
- plus the generic CKAN discovery tools

## 6. Security and rate limiting
- Public read-only source.
- No API key for reads.
- Rate limit: 5 req/s, burst 10. The portal tolerated concurrency 24 in the 2026-08-06 measurement, has returned 503 in earlier work, and was left at the conservative rate (`crates/tn-http/src/rate.rs`).
- Outbound hosts are the shared allowlist in `crates/tn-http/src/allowlist.rs`; this portal's API host is `www.openculture.gov.tn` (the apex `openculture.gov.tn` is listed too).
- Reject any request that attempts to hit write paths.

## 7. Error handling
- A pinned column that disappeared is reported by name, with what it probably became, and says which collection loses what.
- A row the tool cannot place is left out and counted in a caveat, never guessed.
- A resource that did not answer is named in the partial-coverage caveat, and the listing is not held.

## 8. Rust crate architecture
> **This section is the M0 plan, not the tree.** None of the four CKAN portals got a crate
> of its own. They differ only by profile, so **one `tn-ckan-server` serves all four**;
> `resourcemap.rs` shipped as `resource_map.rs` and `domain.rs` as the per-subject modules
> `places.rs`. `tools/*` was never a directory — the tools are `#[tool]` methods on one
> server type. The path prefix this spec wanted configurable stayed a field of
> `CkanClientConfig` rather than a setting. The inventory that *is* current is
> [`repo-architecture.md`](../05-architecture/repo-architecture.md) § 4, regenerated from
> `Cargo.toml`. Kept because the plan is part of the record.

- `tn-openculture-mcp`
- configurable `CkanClientConfig`
- `resources.toml`
- `resourcemap.rs`
- `domain.rs`
- `tools/*`

### Environment variables

**None of these exist.** `TN_OPENCULTURE_BASE_HOST`, `TN_OPENCULTURE_ACTION_PATH_PREFIX`,
`TN_OPENCULTURE_RPS` and `TN_OPENCULTURE_CACHE_TTL_SECS` were asked for here and are not offered; the decision, per
variable, is in
[`COMPATIBILITY.md`](../01-program/COMPATIBILITY.md#fourteen-variables-the-specs-asked-for-and-this-family-does-not-offer)
— a portal hostname is a security control rather than configuration, and a rate or TTL knob
added before anyone reports a problem is a knob tuned by guessing. The variables this family
*does* read are listed in [`DEPLOYMENT.md`](../04-ops-reference/DEPLOYMENT.md#environment), and a
conformance guard fails the build if the code reads one that is not documented.

## 9. Testing plan
- Denylist tests (`tests/conformance/tests/read_only.rs`).
- Resource-map parsing and validation tests, and `resource_map_live` against the portal.
- Place-listing tests: DMS coordinates, drop counting, paging and the listing hold.
- Live integration tests behind the `live-tests` feature (`culture_live.rs`).

## 10. Deployment notes
- Static binary.
- stdio default.
- Each portal is checked for availability and CKAN capabilities at start; a portal that does not answer does not stop the server.

<!-- refuted-endpoint-documented: this file references endpoints that live probing
     proved wrong, and explains why. See docs/07-reference/RECON-2026-08.md. -->
