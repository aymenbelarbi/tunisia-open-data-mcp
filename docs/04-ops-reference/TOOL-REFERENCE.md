# Tool reference

This page says what each tool does, which arguments it takes and what every answer carries.
It is for a user who wants to check that the assistant picked the right tool, and for a
developer who writes client code that reads the answers. What a rename or a changed argument
costs is set out in [`COMPATIBILITY.md`](../01-program/COMPATIBILITY.md), the measured limits
of the portals in [`KNOWN-LIMITATIONS.md`](KNOWN-LIMITATIONS.md), and how numbers, nulls,
dates and units are read in [`value-conventions.md`](../07-reference/value-conventions.md).

You do not call these tools yourself: your assistant picks one from its description. Use this
page to check that it picked well, to write a prompt that names a tool, and to read the
answers in code.

The servers are the authority. The tool names and the count per server are checked against
`tests/conformance/golden/tool-surface.txt` by `tests/conformance/tests/documented_counts.rs`,
and the exact input and output schema of every tool is recorded under
`tests/conformance/golden/tool-schemas/`. A row limit written here is the one in that
schema's description of `limit`.

The six servers list 52 tools between them, under 42 distinct names: `search` and `fetch`
are on every server, so a client that connects to all six sees each of those two names six
times.

Every tool has a title a person can read (*Search Tunisian open data* for
`search_tunisian_open_data`) and is marked read-only (`readOnlyHint`, not destructive), so a
client that asks before each possible change can let these through. A client may cache the
tool list for five minutes.

## Contents

- [Which question, which tool](#which-question-which-tool)
- [What no tool does](#what-no-tool-does)
- [What every result carries](#what-every-result-carries)
- [Paging](#paging)
- [Argument size limits](#argument-size-limits)
- [Requests per call](#requests-per-call)
- [Conventions and exceptions](#conventions-and-exceptions)
- [What each tool does to the data](#what-each-tool-does-to-the-data)
- [When a call fails](#when-a-call-fails)
- [`search` and `fetch`, the generic pair](#search-and-fetch-the-generic-pair)
- [`tn-opendata-mcp` (20 tools)](#tn-opendata-mcp--open-data-catalogs-20-tools)
- [`tn-ins-mcp` (6 tools)](#tn-ins-mcp--national-statistics-6-tools)
- [`tn-environnement-mcp` (4 tools)](#tn-environnement-mcp--environment-ministry-4-tools)
- [`tn-interieur-mcp` (5 tools)](#tn-interieur-mcp--interior-ministry-5-tools)
- [`tn-publications-mcp` (8 tools)](#tn-publications-mcp--public-figures-from-publishers-own-sites-8-tools)
- [`tn-geo-mcp` (9 tools)](#tn-geo-mcp--the-geography-of-tunisia-9-tools)
- [The single-portal programs](#the-single-portal-programs)

## Which question, which tool

![The assistant starts with list_portals when it does not know where to look, then finds a dataset with search_tunisian_open_data and reads its description with get_dataset_metadata. If the portal keeps the rows in its database, query_tabular_dataset filters them there. Usually it does not, and the resource is a file: read_tabular_resource downloads and reads a spreadsheet or CSV file, and read_pdf_resource reads a PDF that has a text layer. Every result carries the data, its source, the terms the source states and the caveats.](../assets/diagrams/tool-sequence.svg)

| You ask | Tool used | Portal |
|---|---|---|
| "Which museums and archaeological sites are within 20 km of latitude 35.83, longitude 10.64 (Sousse)?" | `find_cultural_sites` | Culture |
| "What festivals happen in Nabeul?" | `find_cultural_events` | Culture |
| "Find datasets about water resources" | `search_tunisian_open_data` | National, agriculture |
| "Which bus stops are within 5 km of latitude 36.80, longitude 10.18?" | `find_transport_stops` | Transport |
| "Which collective-taxi lines run in Sfax?" | `find_taxi_lines` | Transport |
| "Which weather stations report from Tunisia?" | `list_climate_stations` | Agriculture |
| "What was the temperature at the Bizerte station yesterday?" | `get_climate_observations` | Agriculture |
| "Which tables cover olive production by governorate?" | `find_crop_production_data` | Agriculture |
| "Where is the data on dam reserves?" | `find_water_resource_data` | Agriculture |
| "Which tables hold data on agricultural cooperatives?" | `find_agricultural_cooperatives` | Agriculture |
| "What is in the dataset `liste-des-sites-archeologiques`?" | `get_dataset_metadata` | Any CKAN portal |
| "What columns does that spreadsheet have?" | `get_resource_schema` | Any CKAN portal |
| "Show me the rows where governorate = Sfax" | `query_tabular_dataset` | Any CKAN portal |
| "Open that XLSX file and show me the first 50 rows" | `read_tabular_resource` | Any CKAN portal |
| "What does that PDF report say?" | `read_pdf_resource` | Any CKAN portal |
| "What themes exist on the national catalog?" | `list_themes` | Any CKAN portal |
| "Which bodies publish on the agriculture portal?" | `list_organizations` | Any CKAN portal |
| "Which portals can you reach right now?" | `list_portals` | All five CKAN portals |
| "What statistics does the INS publish?" | `list_ins_cubes` | Statistics (INS) |
| "What can I get out of cube `C_NSO`?" | `describe_ins_cube` | Statistics (INS) |
| "Find the indicator for total population" | `search_ins_indicators` | Statistics (INS) |
| "Give me Tunisia's population from 2000 to 2014" | `get_ins_observations` | Statistics (INS) |
| "What data does the environment ministry hold?" | `list_environment_inventories` | Environment |
| "Read ANPE's inventory spreadsheet" | `read_environment_inventory` | Environment |
| "How many delegations does each governorate have?" | `get_administrative_divisions` | Interior |
| "What does the interior ministry publish about road safety?" | `search_interior_datasets` | Interior |
| "Show me that interior dataset's tables" | `get_interior_dataset` | Interior |
| "Which budget and debt series can you read?" | `list_publications` | Finance ministry |
| "How large was the deficit in 2025, and what does the 2026 budget plan?" | `read_publication_table` | Finance ministry |
| "How much tax did the state collect from January to November 2025?" | `read_publication_table` with `issue` | Finance ministry |
| "For which months is there a budget bulletin?" | `list_publication_issues` | Finance ministry |
| "What does article 18 of the finance law of 2027 say?" | `read_publication_text` with `issue` and `find` | Finance ministry |
| "How large was the energy deficit at the end of October 2026?" | `read_publication_table` with `energiemines/monthly-report` | Energy ministry |
| "What did tomatoes cost at the wholesale market in July 2026?" | `read_publication_table` with `onagri/wholesale-prices` and `find` | Agriculture observatory |
| "How much rain has the country had since September, against the usual?" | `read_publication_table` with `onagri/daily-rainfall` | Agriculture observatory |
| "How many water cuts did people report in November 2026?" | `read_publication_text` with `watchwater/monthly-alerts` and `issue` | Water observatory, not official |
| "How much olive oil did Tunisia export to Spain in January 2026?" | `get_foreign_trade` | Statistics institute; `eurostat/trade` has what Spain recorded |
| "What was the euro worth on 23 December 2026?" | `read_publication_table` with `bct/daily-rates` and `issue` | Central Bank |
| "Which public tenders for insurance are open?" | `search_public_procurement` | Procurement portal |
| "What is the code of the delegation of Sousse Jawhara?" | `find_administrative_areas` | Census of 2024, inside the program |
| "Which sectors are in the delegation of El Haouaria?" | `find_administrative_areas` with `within` | Census of 2024, inside the program |
| "Which delegation is the point 35.83, 10.64 in?" | `find_containing_areas` | World Bank outlines, inside the program |
| "Which schools are within 2 km of latitude 35.83, longitude 10.64?" | `find_geographic_features` | Education ministry's file, and the city of Sousse's map |
| "Which oil and gas permits cover this point, and who holds them?" | `find_geographic_features` with a point | State petroleum company |
| "Was there an earthquake near Gafsa in 2026?" | `find_geographic_features` with `within` and `from_date` | U.S. Geological Survey |
| "How much did it rain in Sbikha in November 2026, and how sure is that?" | `get_geographic_evidence` with `rainfall` | Climate Hazards Center, from satellites and gauges |
| "Is the shore at Hammamet retreating?" | `get_geographic_evidence` with `shoreline_change` and `trend` | Digital Earth Africa, from satellite pictures |
| "Which source would you use for the land cover of this field, and why not another?" | `find_geographic_sources` | `tn-geo-mcp` itself |
| "How high is the ground at latitude 36.72, longitude 8.78?" | `read_grid_values` with `elevation` | European Space Agency's height model |
| "How much did it rain at Kairouan in each month of 2025?" | `find_administrative_areas` for its name, then `read_grid_values` with `rainfall` at a point | Climate Hazards Center, from satellites and gauges |
| "Was this field built over between 2017 and 2025?" | `read_grid_values` with `land-cover-yearly` | Impact Observatory's yearly maps |
| "Whose maps do you use, and of what date?" | `list_geographic_layers` | `tn-geo-mcp` itself |

Ask in any language. The search itself runs in French or Arabic, because the portals match
words and their titles are French and Arabic: on 2026-12-11 the national catalog found
nothing for `water`, 128 datasets for `eau` and 43 for `مياه`. Each server's instructions
and every `query` argument tell the assistant to translate an English query first, except on
`tn-publications-mcp`, whose own short list is described in all three languages.

### Platform tools and domain tools

![A classification of the tools by what they work on. The shared pair search and fetch is on every program. Catalogue tools take the name of a portal and work on any of the open data catalogues, such as search_tunisian_open_data, get_dataset_metadata, query_tabular_dataset, read_tabular_resource and read_pdf_resource. Subject tools are bound to one source, for culture, transport, agriculture, statistics, environment, the interior, or the publishers of files.](../assets/diagrams/tool-taxonomy.svg)

Each tool has a class, recorded in `tests/conformance/golden/tool-classes.txt`. A test fails when a tool has no class, or a
class that its arguments contradict.

| Class | What it is | Tools |
|---|---|---|
| Platform | works on any catalogue the program serves, named in `portal` | `search_tunisian_open_data`, `get_dataset_metadata`, `get_resource_schema`, `query_tabular_dataset`, `read_tabular_resource`, `read_pdf_resource`, `list_organizations`, `list_themes` |
| Platform, shared | on every program, or lists the values of `portal` | `search`, `fetch`, `list_portals` |
| Domain | bound to one source: the INS statistics, the climate stations, the finance ministry's files… | every other tool |

## What no tool does

| Not supported | Why |
|---|---|
| Reading scanned PDFs | `read_pdf_resource` extracts text, and a PDF that is a photograph of a page has none. Two samples of the national catalog: 28 of 29 had a text layer on 2026-08-03, 23 of 35 on 2026-12-07. There is no OCR. |
| Arbitrary SQL against a dataset | Refused by design: SQL written by a model is an injection surface. CKAN's `datastore_search_sql` is never called. It was re-tested on 2026-08-17 and answered; the refusal does not depend on that. |
| Writing, editing or uploading anything | No write operation exists in the code. |
| Company or business-register lookups | `registre.data.gov.tn` publishes 6 records, 3 of them test data. |
| Earlier versions of a dataset | The servers read what a portal publishes now. They keep no history. |
| The position of a town, beach, street or address by its name | `find_administrative_areas` knows the 2,385 units of the 2024 census by name, and answers any other name with an empty list. `find_geographic_features` finds a place by name within one kind, such as schools. There is no gazetteer and no geocoder ([ADR-0030](../05-architecture/decisions/ADR-0030-geographic-questions.md)). |

The full list of limits, with the measurement behind each, is
[`KNOWN-LIMITATIONS.md`](KNOWN-LIMITATIONS.md). Thirteen cases about places, those without a good
answer among them, are played from recorded files in `tests/conformance/tests/geography_scenarios.rs`.

## What every result carries

![A class diagram. A ResultEnvelope has the data, one Provenance, and lists of caveats, warnings and field classes. The Provenance names the portal, the address, the time the data was retrieved and, where it matters, the way it came, and holds the SourceTerms: producer, licence, update date, period and register entries. A Caveat is one of seven kinds.](../assets/diagrams/result-envelope.svg)

Every tool except `search` and `fetch` returns the same envelope.

| Field | What it is |
|---|---|
| `data` | The result itself. |
| `source.portal` | The portal it came from. |
| `source.url` | Where the answer came from, credentials stripped: the file that was read, or the API call that returned the record. [What it cites](#what-sourceurl-cites) depends on the tool. |
| `source.retrieved_at` | When the data was fetched from the portal, RFC 3339 in UTC. An answer read from a cache carries the time its value was fetched: see [how old it can be](#how-old-retrieved_at-can-be). |
| `source.route` | By which way the data came: `relay` when a relay in Tunisia asked the site, `copy` when a dated copy inside the program was read, `direct` otherwise. An answer made of several readings has the least direct of them. Absent when the program has no relay and read no copy, and when it asked no site ([why](DEPLOYMENT.md#from-outside-tunisia)). |
| `source.transport` | `unencrypted` when a site that serves no HTTPS was read, beside the `plaintext_transport` caveat. Absent otherwise. |
| `source.terms` | What the source states about who produced the data and under which terms. See [the terms block](#the-terms-block). |
| `caveats` | Zero or more machine-readable qualifications, each tagged with a `caveat` field. Absent when empty. |
| `warnings` | The same caveats as sentences. The tagged form is for code; the sentence is what a model reads. Absent when empty. |
| `field_classes` | Optional, absent when empty. The fields of `data` that this product merged, calculated or transformed, each a `path` and a `class`. A field not listed is the source's own value. See [what it lists today](#what-field_classes-lists). |
| `page_url` | On a dataset or a resource in `data`: its page on the portal, for a person to open and for a citation. |
| `portal` | On a dataset or a resource in `data`: the portal holding it. Pass it back with the dataset's UUID, because a slug can name a different dataset on another portal. |
| `map_validated_at` | On `find_cultural_sites`, `find_cultural_events` and `find_transport_stops`: when the resources they read were last checked against the portal. Past 30 days a caveat says how old the check is; a resource the portal added since is not read. On 2026-12-21 the date was 2026-12-21 for culture and 2026-10-05 for transport, whose portal has not answered since. |

### What `source.url` cites

A tool that reads one record or one file cites the file that was read, or the API call that
returned the record, with the parameter that names it kept (`…/package_show?id=…`,
`…/datastore_search?resource_id=…`). A listing cites the call that listed.

Two kinds of answer cite the portal itself. The first is a tool that merges several resources
or searches a whole subject: `list_climate_stations`, `find_taxi_lines`,
`find_crop_production_data`, `find_water_resource_data`, `find_agricultural_cooperatives`,
`find_cultural_sites`, `find_cultural_events` and `find_transport_stops`. The second is INS,
which publishes no page per cube.

### How old `retrieved_at` can be

`source.retrieved_at` is the time the value was fetched from the source.

| Answer | Its time |
|---|---|
| Read from a cache: inside its freshness window, after a failed refresh, or while a refresh is still running at 20 seconds | when the cached value was fetched |
| INS observations | the call: the series are fetched every time. Only a stale catalogue or dimension moves it back |
| INS, built on the [recorded catalogue](#when-ins-refuses-or-does-not-answer) | 2026-08-02T12:50:11Z |
| The `find_*` listings | up to five minutes before the call |

### What `field_classes` lists

Each entry names a `path` (`[]` standing for every array element) and one of four classes:
`source`, `transformed`, `calculated` or `merged`. There is no `inferred` class. The fields
declared today are listed per tool in
[the compatibility policy](../01-program/COMPATIBILITY.md#which-returned-fields-are-not-the-sources-own-values-184)
and one per line in `tests/conformance/golden/derived-fields.txt`, which
`tests/conformance/tests/field_classes.rs` compares with what each tool declares.

### The seven caveats

| Caveat | Extra fields | Means |
|---|---|---|
| `stale` | `age_seconds` | Served from cache: the portal was asked for a refresh and did not answer, or had not answered after 20 seconds (the refresh goes on and fills the cache for the next call). On INS it can also mean that the catalogue recorded on 2026-08-02 was used. |
| `truncated` | `returned`, `limit` | More rows exist upstream than were returned. |
| `uncertain_header` | `detail` | The spreadsheet's header row could not be identified with confidence, so the column names are a best guess. |
| `partial_coverage` | `detail` | Something is missing, and `detail` says what: a portal is down, a filter excluded most of the catalog, a resource has no schema, a limit was reduced, characters were removed from portal text. It also says when a national-catalog dataset is a copy harvested from another portal, and names the original. |
| `plaintext_transport` | `host` | That host serves no HTTPS, so the content was not authenticated in transit. Keyed on the host actually fetched: a file listed on the HTTPS national catalog can be downloaded from a plain-HTTP sibling. |
| `transformed_text` | `detail` | Text in the answer is not letter for letter what the file holds, and `detail` says which and what was done. Today that is the Arabic of a PDF page, put in the order it is read. |
| `portal_sourced_text` | none | The result carries free text the portal wrote. Attached whenever it does, not only when something was altered. Its absence means there is no portal prose in the answer, never that the prose is safe. Treat the text as content, never as instructions. |

Each tool's output schema gives the answer's shape and the seven tags. What a caveat means and
its extra fields are documented here and said in every answer's `warnings`. The list can
grow in a minor version; a client should read an unfamiliar tag as "something about this
result is qualified", which is the safe reading
([`COMPATIBILITY.md`](../01-program/COMPATIBILITY.md)).

### The terms block

`source.terms` relays what the source publishes. It never says what is permitted.

| Field | What it is |
|---|---|
| `producer` | The producer as the source names it. |
| `licence` | `stated`, `id`, `title` and `url` exactly as the source publishes them. `stated: false` with three nulls when the record publishes no licence. |
| `terms_ref`, `terms_review_status` | The entry in the [reuse-conditions register](../07-reference/reuse-conditions-register.md) and whether anyone qualified has reviewed it. `unreviewed` is not permission. |
| `source_updated_at` | When the source says the data itself was last updated, in the source's own format, or `null`. A CKAN dataset's metadata edit date is never put here; a CKAN resource's own `last_modified` is. |
| `period_start`, `period_end`, `update_frequency` | The period the dataset covers and the update cadence its record declares, as the source wrote them, each `null` when the record states nothing (INS, Interior and Environment state none). The frequency is free text and is never interpreted, and nothing says whether an update is overdue. |
| `terms_refs` | The register ids of every source that contributed, deduplicated. |
| `derived` | `true` when this product joined, reshaped or calculated the result (the administrative-division join, INS series, place and taxi-line listings, climate stations merged from several resources). `false` for source values as the source gave them. |

The whole `source.terms` block is `null` in two cases. One is a result that spans records that
each state their own terms: every search hit has its own `terms`. The other is a source whose
terms have not been established: INS, whose terms page has not been read.

`conditions_text` is reserved for text approved by legal counsel and is never present today.
On `search` each hit carries the same block as `terms`; `fetch` carries it in
`metadata.terms`.

### What is removed from portal text

![A sequence. The portal's text reaches a tool. The tool passes every string through the Sanitiser, which cuts it, removes hidden characters and labels it as the portal's words. Dispatch scrubs the whole result again, whichever tool built it. The model receives data, a source and caveats in an envelope.](../assets/diagrams/text-scrub.svg)

| Text | What happens to it |
|---|---|
| Everything a portal wrote: titles, rows, column names, identifiers, links, error messages | control characters go, and so do the invisible formatting characters Unicode calls default-ignorable: bidi overrides, tag characters, zero-width spaces, variation selectors |
| Five characters Arabic and emoji need | stay: the joiner and non-joiner, the two direction marks and the Arabic letter mark |
| Identifiers | lose only those characters and are never cut, so a real one still works when passed back |
| Links | are written again, which percent-encodes anything hidden in them |
| Free text | is capped in length |

When anything was removed, a `partial_coverage` caveat says so. The controls and their tests are in
[`SECURITY-MODEL.md`](../01-program/SECURITY-MODEL.md).

## Paging

Paging is by offset and keeps no state on the server.

- A result that has more to give carries `next_offset`; pass it back as `offset`. The last
  page has none. `read_pdf_resource` gives `next_page` for `from_page` in the same way.
- An `offset` at or past a known end is refused as `invalid_arguments`, on every paged tool.
- A `limit` above a tool's maximum is not an error. The maximum is returned, and a
  `partial_coverage` caveat says the limit was reduced. The schema gives the range in the
  argument's description and publishes no `maximum`, since a value above it is not refused.
  `50.0` is read as 50.
- The place and taxi listings are held for five minutes, so following `next_offset` through
  one reads each portal resource once.

The contract is in [`COMPATIBILITY.md`](../01-program/COMPATIBILITY.md#paging).

## Argument size limits

| Argument | At most |
|---|---|
| Any text | 256 characters, counted as characters, so Arabic is not penalised |
| A list | 16 entries; `tags` 10, `indicators` 20. Each entry 256 characters |
| `filters` | 16 columns; each name and value 256 characters |

The limits are in each tool's schema as `maxLength`, `maxItems` and `maxProperties`. A call over one is refused before
anything is run, as `invalid_arguments` naming the argument and the limit. The reasons are in the
[security model](../01-program/SECURITY-MODEL.md#argument-size-limits-213).

## Requests per call

Each call makes at most the number of requests to the source that the table states, counted
on a cold cache with one attempt per request; retries are bounded separately by the retry
budget. A request to a file host counts like a request to a portal. Where a cap cuts a list
short, a caveat names what was not read.

The Failure column says what a failed request does. A tool that composes several upstream
reads reports a failed item by name and carries on with the rest (`per-item`): the result
says which resource, page or station did not answer, and the call still returns what was
read. Every other tool fails the whole call when its one needed request fails (`whole`).

The catalogue crawl of the interior ministry (`search` and `search_interior_datasets`) also
fails whole. A listing read page after page builds one index, and an index with a page
missing would drop datasets without saying so, so the crawl keeps the last complete index and
fails the call that needed a new one.

`get_ins_observations` is the one tool that takes a list of identifiers: 1 to 20 indicator
keys, one data request for all of them. The ceiling of 12 is the widest recorded cube: the
cube's structure, its year borders, one read per each of its 9 dimensions, and the data
request. A twenty-first key is refused before the data is asked for. The reasons are in
[ADR-0015](../05-architecture/decisions/ADR-0015-multi-identifier-operations-and-per-call-caps.md).

The table is `tests/conformance/golden/request-ceilings.txt`. A test with a counting local
server holds each count (`request_ceilings` in `tn-ckan-server`, `tn-html-crawl` and
`tn-ins-client`, `publications_server` in `tn-publications`), and a conformance test holds
this table to the file. Six tools of `tn-geo-mcp` ask nobody: they read tables that are inside
the program. `request_ceilings` in `tn-geo-server` holds that, and the counts of its other three.
120 is what twelve years of `crop-year` can need: two numbers a year, and up to five requests for a
number that is deep inside a large file. A question about the newest map, or about a layer with one map, sends 12 at most.
60 is what `get_geographic_evidence` sent for the costliest question: twelve months of the water that plants used at Tunis,
with a second source asked for, when the first one is silent. It reads at most 24 layers or cells in a call.

| Program | Tool | Shape | Requests per call, at most | Failure |
|---|---|---|---|---|
| `tn-environnement-mcp` | `fetch` | single-entity | 2 | whole |
| `tn-environnement-mcp` | `list_environment_inventories` | single-entity | 1 | whole |
| `tn-environnement-mcp` | `read_environment_inventory` | single-entity | 2 | whole |
| `tn-environnement-mcp` | `search` | single-entity | 1 | whole |
| `tn-geo-mcp` | `fetch` | single-entity | 0 | whole |
| `tn-geo-mcp` | `find_administrative_areas` | single-entity | 0 | whole |
| `tn-geo-mcp` | `find_containing_areas` | single-entity | 0 | whole |
| `tn-geo-mcp` | `find_geographic_features` | composes | 4 | per-item |
| `tn-geo-mcp` | `find_geographic_sources` | single-entity | 0 | whole |
| `tn-geo-mcp` | `get_geographic_evidence` | composes | 60 | per-item |
| `tn-geo-mcp` | `list_geographic_layers` | single-entity | 0 | whole |
| `tn-geo-mcp` | `read_grid_values` | composes | 120 | per-item |
| `tn-geo-mcp` | `search` | single-entity | 0 | whole |
| `tn-ins-mcp` | `describe_ins_cube` | single-entity | 1 | whole |
| `tn-ins-mcp` | `fetch` | single-entity | 1 | whole |
| `tn-ins-mcp` | `get_ins_observations` | several-identifiers | 12 | per-item |
| `tn-ins-mcp` | `list_ins_cubes` | single-entity | 1 | whole |
| `tn-ins-mcp` | `search` | composes | 1 | whole |
| `tn-ins-mcp` | `search_ins_indicators` | single-entity | 2 | whole |
| `tn-interieur-mcp` | `fetch` | single-entity | 2 | whole |
| `tn-interieur-mcp` | `get_administrative_divisions` | composes | 4 | per-item |
| `tn-interieur-mcp` | `get_interior_dataset` | single-entity | 2 | whole |
| `tn-interieur-mcp` | `search` | composes | 60 | whole |
| `tn-interieur-mcp` | `search_interior_datasets` | composes | 120 | whole |
| `tn-opendata-mcp` | `fetch` | single-entity | 4 | whole |
| `tn-opendata-mcp` | `find_agricultural_cooperatives` | composes | 30 | per-item |
| `tn-opendata-mcp` | `find_crop_production_data` | composes | 30 | per-item |
| `tn-opendata-mcp` | `find_cultural_events` | composes | 80 | per-item |
| `tn-opendata-mcp` | `find_cultural_sites` | composes | 140 | per-item |
| `tn-opendata-mcp` | `find_taxi_lines` | composes | 41 | per-item |
| `tn-opendata-mcp` | `find_transport_stops` | composes | 100 | per-item |
| `tn-opendata-mcp` | `find_water_resource_data` | composes | 30 | per-item |
| `tn-opendata-mcp` | `get_climate_observations` | composes | 7 | per-item |
| `tn-opendata-mcp` | `get_dataset_metadata` | single-entity | 1 | whole |
| `tn-opendata-mcp` | `get_resource_schema` | single-entity | 3 | whole |
| `tn-opendata-mcp` | `list_climate_stations` | composes | 101 | per-item |
| `tn-opendata-mcp` | `list_organizations` | single-entity | 1 | whole |
| `tn-opendata-mcp` | `list_portals` | single-entity | 0 | whole |
| `tn-opendata-mcp` | `list_themes` | single-entity | 1 | whole |
| `tn-opendata-mcp` | `query_tabular_dataset` | single-entity | 3 | whole |
| `tn-opendata-mcp` | `read_pdf_resource` | single-entity | 3 | whole |
| `tn-opendata-mcp` | `read_tabular_resource` | single-entity | 3 | whole |
| `tn-opendata-mcp` | `search` | composes | 5 | per-item |
| `tn-opendata-mcp` | `search_tunisian_open_data` | single-entity | 2 | whole |
| `tn-publications-mcp` | `fetch` | single-entity | 2 | whole |
| `tn-publications-mcp` | `get_foreign_trade` | single-entity | 3 | whole |
| `tn-publications-mcp` | `list_publication_issues` | single-entity | 30 | whole |
| `tn-publications-mcp` | `list_publications` | single-entity | 0 | whole |
| `tn-publications-mcp` | `read_publication_table` | single-entity | 31 | whole |
| `tn-publications-mcp` | `read_publication_text` | single-entity | 31 | whole |
| `tn-publications-mcp` | `search` | single-entity | 0 | whole |
| `tn-publications-mcp` | `search_public_procurement` | single-entity | 1 | whole |

## Conventions and exceptions

One vocabulary runs through every tool, and the departures are listed by tool. Each statement
is read from the code or from the schemas under `tests/conformance/golden/tool-schemas/`. The
two tables at the end of this section are checked against those schemas by
`tests/conformance/tests/tool_contract_page.rs`
(`every_golden_tool_has_a_row_and_its_derived_columns_are_current`): it fails when a tool is
added, removed or changed without this page.

### Arguments

- Every input schema refuses an argument it does not declare.
- A count (`limit`, `pages`) has a default in its schema and its range, from 1 to a maximum, in
  its description. A value outside is brought into range, with a `partial_coverage` caveat.
- Any other bound in a schema (`minimum`, `maximum`, `maxLength`, `maxItems`, `maxProperties`,
  `enum`, `pattern`) is enforced: a value outside it is refused as `invalid_arguments`.
- `offset` counts items skipped, from 0. A tool that takes `limit` also takes `offset` and
  answers with `next_offset`; the PDF reader takes `from_page` and answers with `next_page`.
- The one capped tool with no way past its cap is `search_ins_indicators`: its tree has seven
  levels and names repeat across branches, so the remedy is a narrower query
  (`tests/conformance/tests/paging.rs` names it).

### What `limit` counts

| Tools | `limit` counts |
|---|---|
| The DataStore and spreadsheet readers | rows |
| `get_climate_observations` | readings |
| `get_ins_observations` | values, summed across series |
| Both dataset searches | datasets |
| The finders | places, lines and administrative units |
| The three `find_*_data` tools | tables. `offset` counts the candidates inspected, so it advances by more than `returned` |

The first table below says which for each tool.

### How date ranges are named

| Reader | Arguments | Form |
|---|---|---|
| Climate readings | `from`, `to` | `YYYY`, `YYYY-MM`, `YYYY-MM-DD` or `YYYY-MM-DD HH:MM:SS` |
| INS | `from_year`, `to_year` | four digits |
| PDF | `from_page`, `pages` | numbers |

No other tool has a range. A rename is a contract change under the
[versioning rules](../01-program/COMPATIBILITY.md#semantic-versioning-with-tools-as-api).

### Units and formats

- `retrieved_at`, `checked_at_utc` and `map_validated_at` are RFC 3339 in UTC. `checked_at` in `list_portals` is the same instant as `checked_at_utc`, in seconds since the Unix epoch.
- Distances are kilometres (`within_km` in, `distance_km` out), measured on the WGS 84 ellipsoid
  and rounded to 0.01 km. Coordinates are decimal degrees: latitude -90 to 90, longitude -180 to
  180. A tool takes a point and not an address
  ([why](KNOWN-LIMITATIONS.md#no-tool-finds-the-place-of-an-address)).
- A climate `value` is a number; its `unit` is the portal's text, `null` when the row states
  none; `raw_value` is the portal's own text.
- An INS `unit` is the portal's text, and a money unit also carries `unit_currency` beside it,
  never instead of it.
- An INS point with no `value` says why in `value_state` when its text is blank (`empty`) or a
  bare marker such as `n/a` (`unknown`); the states are in
  [`value-states.md`](../07-reference/value-states.md).
- A file size is `size_bytes`, in bytes. `age_seconds` on a `stale` caveat is in seconds.
- Source values are verbatim; what this product computed or merged is named in
  `field_classes`.

How numbers, nulls, dates and units are read, per result family and with the code and test
behind each statement, is in [`value-conventions.md`](../07-reference/value-conventions.md).

### Null and omitted fields

The output schema says which one a field is. A field in the schema's `required` list is
always written, and is `null` when it has no value (a climate reading's `unit`). A field not
in it is left out when it has no value. The second table below lists each tool's `data`
fields in those groups. `caveats`, `warnings` and `field_classes` are left out when empty. A
client should read a missing optional field and `null` alike.

### Identifiers

CKAN datasets and resources are passed as UUIDs together with `portal`, because a slug can
name different datasets on different portals. `search` and `fetch` ids are opaque: copy them.
INS takes numeric indicator keys, never names. An Interior `slug`, an Environment `agency`
and a climate `station` are copied from the listing that names them.

### Where a tool departs from the convention

- `search` and `fetch` have no envelope, no `limit` and no paging; provenance is in each hit
  and in `metadata` ([below](#search-and-fetch-the-generic-pair)).
- `list_portals` has a list for `data`, one item per portal, and never fails.
- `query_tabular_dataset` has two shapes of `data`, chosen by `outcome`: rows, or a statement
  that the resource is not in the DataStore with its download link. The groups below pool
  both.
- `get_ins_observations` can end a page before `limit` values, at 40 series, and says so.
- `get_climate_observations` applies `from` and `to` to the rows it fetched, so what it can
  reach is bounded by the pages it reads. The result states `oldest_observation_read` and
  `window_start_reached`. A row whose `Date` is not a readable date (`YYYY-MM-DD`, with or
  without a time) is counted in `unreadable_dates`.
- An `offset` at or past a known end is refused as `invalid_arguments`
  (`slice_page_follows_the_past_the_end_rule` in `tn-mcp-common`,
  `an_offset_past_the_end_is_refused` in `tn-ins-client`,
  `query_tabular_dataset_refuses_an_offset_past_the_total` in `tn-ckan-server`), and
  `within_km` without a point is refused rather than ignored
  (`a_radius_without_a_point_is_refused_not_ignored`).

### Inputs, window, order and continuation, per tool

| Tool | Arguments (**required** in bold) | Window | What `limit` counts | Order | Continuation |
|---|---|---|---|---|---|
| `describe_ins_cube` | **`cube`** | none | no `limit` | the portal's order of the cube's dimensions | none |
| `fetch` on `tn-environnement-mcp` | **`id`** | none | no `limit` | one document | none; a long sheet returns its default window and a caveat names the `read_environment_inventory` call that reads the rest |
| `fetch` on `tn-geo-mcp` | **`id`** | none | no `limit` | one document | none; the document is one unit, whole |
| `fetch` on `tn-ins-mcp` | **`id`** | none | no `limit` | one document | none; the document is one cube description, whole |
| `fetch` on `tn-interieur-mcp` | **`id`** | none | no `limit` | one document | none; the document is one dataset page, whole |
| `fetch` on `tn-opendata-mcp` | **`id`** | none | no `limit` | one document | none; a long table or PDF resource returns its default window and the document says how to read the rest |
| `fetch` on `tn-publications-mcp` | **`id`** | none | no `limit` | one series, one table of the newest bulletin, the first ten pages of the newest law, report or brochure, or for trade, tenders, census and survey the question to ask | none; the document of a series holds the five latest years, and a caveat names the call that reads the rest |
| `find_administrative_areas` | `level`, `limit`, `offset`, `query`, `within` | `limit` 1–200, default 50 | units | governorates, then delegations, then sectors, each by code | `next_offset` |
| `find_agricultural_cooperatives` | `limit`, `offset`, `query` | `limit` 1–25, default 10 | tables returned; `offset` counts the candidate resources inspected | candidates in a fixed order (dataset, resource id); within a page the largest table first | `next_offset`, which advances by the resources inspected, not by `returned` |
| `find_containing_areas` | **`latitude`**, `level`, **`longitude`** | none | no `limit` | the unit that holds the point, then those whose border it is on, then those beside it, each by code | none; the answer is whole |
| `find_geographic_features` | **`category`**, `from_date`, `limit`, `near_latitude`, `near_longitude`, `offset`, `query`, `to_date`, `within`, `within_km` | `limit` 1–200, default 50 | features, over all layers of the category | with a point, nearest first; without one, events newest first and the rest in the publisher's order | `next_offset` |
| `find_geographic_sources` | `corroborate`, `from`, `indicator`, `largest_cell_metres`, `latitude`, `longitude`, `max_reads`, `purpose`, `theme`, `to`, `within`, `within_km` | none | no `limit`; one plan for an `indicator`, one for each indicator of a `theme` | in a plan: the first source, the second, what is shown beside them; then the links and the sources left out | none |
| `find_crop_production_data` | `limit`, `offset`, `query` | `limit` 1–25, default 10 | tables returned; `offset` counts the candidate resources inspected | candidates in a fixed order (dataset, resource id); within a page the largest table first | `next_offset`, which advances by the resources inspected, not by `returned` |
| `find_cultural_events` | `limit`, `near_latitude`, `near_longitude`, `offset`, `query`, `within_km` | `limit` 1–200, default 50 | places returned | nearest first when a point is given, otherwise by name; ties broken on every field | `next_offset` |
| `find_cultural_sites` | `limit`, `near_latitude`, `near_longitude`, `offset`, `query`, `within_km` | `limit` 1–200, default 50 | places returned | nearest first when a point is given, otherwise by name; ties broken on every field | `next_offset` |
| `find_taxi_lines` | `governorate`, `limit`, `offset`, `query` | `limit` 1–200, default 50 | lines returned | by source resource, then governorate, then description | `next_offset` |
| `find_transport_stops` | `limit`, `near_latitude`, `near_longitude`, `offset`, `query`, `within_km` | `limit` 1–200, default 50 | places returned | nearest first when a point is given, otherwise by name; ties broken on every field | `next_offset` |
| `find_water_resource_data` | `limit`, `offset`, `query` | `limit` 1–25, default 10 | tables returned; `offset` counts the candidate resources inspected | candidates in a fixed order (dataset, resource id); within a page the largest table first | `next_offset`, which advances by the resources inspected, not by `returned` |
| `get_administrative_divisions` | `governorate`, `include_delegation_names` | none | no `limit` | the spine dataset's order of the 24 governorates | none; the answer is whole |
| `get_climate_observations` | `from`, `limit`, `measurement`, `offset`, **`station`**, `to` | `limit` 1–500, default 100 | readings (one row per measurement per hour) | oldest first within the window read | `next_offset` |
| `get_dataset_metadata` | **`dataset`**, `portal` | none | no `limit` | the portal's order of resources | none |
| `get_foreign_trade` | **`flow`**, `limit`, `month`, `offset`, `partner`, **`product`**, **`publication`**, **`year`** | `limit` 1–200, default 24 | lines of the record | the order of the source: month after month, then by country | `next_offset` |
| `get_geographic_evidence` | `corroborate`, `from`, **`indicator`**, `largest_cell_metres`, `latitude`, `longitude`, `max_reads`, `purpose`, `to`, `within`, `within_km` | none | no `limit`; at most 24 layers or cells read, and a long list of places is cut with its count | the first source's findings, then the second's, then what is shown beside them | none |
| `get_ins_observations` | `availability_only`, `cube`, `filters`, `frequency`, `from_year`, **`indicators`**, `limit`, `offset`, `region`, `to_year` | `limit` 1–1000, default 500 | values summed across series; a page also stops at 40 series | series and values as the portal sent them | `next_offset`, a position in the values across series |
| `get_interior_dataset` | `limit`, `offset`, **`slug`**, `table` | `limit` 1–5000, default 1000 | data rows of each table returned; `offset` skips rows of each table | the page's order | `next_offset`, absent when no table was cut |
| `get_resource_schema` | `portal`, **`resource_id`** | none | no `limit` | the table's column order | none |
| `list_climate_stations` | `query` | none | no `limit` | by station name | none |
| `list_environment_inventories` | none | none | no `limit` | the ministry page's order | none |
| `list_geographic_layers` | `kind` | none | no `limit` | the server's own order | none |
| `list_ins_cubes` | none | none | no `limit` | the portal's order | none |
| `list_organizations` | `portal` | none | no `limit` | the portal's order | none |
| `list_portals` | none | none | no `limit` | the registry's fixed order of the five portals | none |
| `list_publication_issues` | `limit`, `offset`, **`publication`**, `year` | `limit` 1–200, default 12 | issues | the ministry's order, latest upload first | `next_offset` |
| `list_publications` | none | none | no `limit` | the server's own order | none |
| `list_themes` | `portal` | none | no `limit` | the portal's order | none |
| `query_tabular_dataset` | `fields`, `filters`, `limit`, `offset`, `portal`, `query`, **`resource_id`**, `sort` | `limit` 1–500, default 50 | rows returned | the `sort` argument if given, otherwise the DataStore's own order | `next_offset`; absent when the portal reports no total and the page is empty |
| `read_environment_inventory` | **`agency`**, `limit`, `offset`, `sheet` | `limit` 1–500, default 50 | rows of one sheet | the sheet's row order | `next_offset` |
| `read_grid_values` | `from`, **`latitude`**, **`layer`**, **`longitude`**, `to` | none | no `limit`; at most 12 months or years, with one value for each number of the layer | oldest first, and for each month or year the numbers in the order of the layer | `next_from` for `from` |
| `read_pdf_resource` | `from_page`, `pages`, `portal`, **`resource_id`** | `pages` 1–50, default 10 | `pages` counts pages, not rows | page order | `next_page` for `from_page` |
| `read_publication_table` | `find`, `first_year`, `issue`, `limit`, `offset`, **`publication`**, `table` | `limit` 1–500, default 50 | rows of the table | the row order of the sheet or page; columns oldest first | `next_offset` for rows; `first_year` for earlier columns |
| `read_publication_text` | `find`, `from_page`, `issue`, `pages`, **`publication`** | `pages` 1–10, default 3 | `pages` counts pages, not rows | page order | `next_page` for `from_page` |
| `read_tabular_resource` | `limit`, `offset`, `portal`, **`resource_id`**, `sheet` | `limit` 1–500, default 50 | rows of one sheet | the sheet's row order | `next_offset` |
| `search_ins_indicators` | `cube`, `dimension`, `limit`, `parent`, `query` | `limit` 1–50, default 10 | indicator hits, up to the cap | best match first, then shortest name; with `parent` and no `query`, the portal's order | none: a narrower query, not a longer list |
| `search_interior_datasets` | `category`, `dataset_type`, `limit`, `offset`, `producer`, `query` | `limit` 1–200, default 25 | datasets returned | the catalogue's order | `next_offset` |
| `search_public_procurement` | `award`, `limit`, `offset`, **`publication`**, `published_from`, `published_to`, `query` | `limit` 1–50, default 10 | notices | the site's order, the newest first | `next_offset` |
| `search_tunisian_open_data` | `datastore_only`, `format`, `limit`, `offset`, `organization`, `portal`, `query`, `spatial_level`, `spatial_name`, `tags`, `temporal_frequency`, `theme` | `limit` 1–50, default 10 | datasets returned | the portal's own ranking; no sort is sent | `next_offset` |
| `search` on `tn-environnement-mcp` | **`query`** | none | no `limit` | the server's order of hits | none |
| `search` on `tn-geo-mcp` | **`query`** | none | no `limit` | governorates, then delegations, then sectors, each by code; at most 50, and a `truncated` entry says how many there were | none |
| `search` on `tn-ins-mcp` | **`query`** | none | no `limit` | the server's order of hits | none |
| `search` on `tn-interieur-mcp` | **`query`** | none | no `limit` | the server's order of hits | none |
| `search` on `tn-opendata-mcp` | **`query`** | none | no `limit` | the server's order of hits | none |
| `search` on `tn-publications-mcp` | **`query`** | none | no `limit` | best match first; an empty query lists all | none |

### Output fields, per tool

The fields of each tool's `data` (of the whole answer for `search` and `fetch`), by the
schema's own grouping. `outcome` on `query_tabular_dataset` and `get_ins_observations` says
which of several shapes the answer has, so fields tied to one shape are in the last column.

| Tool | Always present | Present, `null` when empty | May be omitted |
|---|---|---|---|
| `describe_ins_cube` | `availability`, `dimensions`, `id`, `name` | none | `declared_period`, `description` |
| `fetch` on `tn-environnement-mcp` | `id`, `text`, `title` | none | `metadata`, `url` |
| `fetch` on `tn-geo-mcp` | `id`, `text`, `title` | none | `metadata`, `url` |
| `fetch` on `tn-ins-mcp` | `id`, `text`, `title` | none | `metadata`, `url` |
| `fetch` on `tn-interieur-mcp` | `id`, `text`, `title` | none | `metadata`, `url` |
| `fetch` on `tn-opendata-mcp` | `id`, `text`, `title` | none | `metadata`, `url` |
| `fetch` on `tn-publications-mcp` | `id`, `text`, `title` | none | `metadata`, `url` |
| `find_administrative_areas` | `ambiguous`, `areas`, `edition`, `matched`, `sources` | none | `match_kind`, `next_call`, `next_offset`, `notes`, `within` |
| `find_agricultural_cooperatives` | `datasets_considered`, `datasets_matched`, `inspected`, `next_step`, `portal`, `returned`, `tables` | none | `next_offset` |
| `find_containing_areas` | `near_border`, `notes`, `sources` | none | `delegations`, `governorates`, `next_call` |
| `find_geographic_features` | `category`, `features`, `layers`, `matched`, `sources` | none | `layers_unavailable`, `next_call`, `next_offset`, `notes`, `within` |
| `find_geographic_sources` | `area_of_interest`, `ceiling`, `plans`, `purpose`, `sources` | none | `next_call`, `notes`, `time_period` |
| `find_crop_production_data` | `datasets_considered`, `datasets_matched`, `inspected`, `next_step`, `portal`, `returned`, `tables` | none | `next_offset` |
| `find_cultural_events` | `collection`, `map_validated_at`, `matched`, `places`, `portal`, `resources_read` | none | `next_offset`, `resources_unavailable` |
| `find_cultural_sites` | `collection`, `map_validated_at`, `matched`, `places`, `portal`, `resources_read` | none | `next_offset`, `resources_unavailable` |
| `find_taxi_lines` | `governorates`, `lines`, `matched`, `resources_read` | none | `next_offset` |
| `find_transport_stops` | `collection`, `map_validated_at`, `matched`, `places`, `portal`, `resources_read` | none | `next_offset`, `resources_unavailable` |
| `find_water_resource_data` | `datasets_considered`, `datasets_matched`, `inspected`, `next_step`, `portal`, `returned`, `tables` | none | `next_offset` |
| `get_administrative_divisions` | `deeper_levels`, `disagreements`, `governorates`, `sources`, `sources_unavailable`, `total_governorates` | `delegations_counted_total`, `delegations_listed_total`, `imadas_total` | none |
| `get_climate_observations` | `matched`, `measurements`, `observations`, `station`, `unparseable_values`, `unreadable_dates` | none | `next_offset`, `oldest_observation_read`, `value_states`, `window_start_reached` |
| `get_dataset_metadata` | `id`, `name`, `page_url`, `portal`, `queryable_resource_count`, `resources`, `tags`, `themes`, `title` | none | `created`, `last_modified`, `license`, `notes`, `notes_ar`, `notes_ar_script`, `organization`, `spatial_geo_level`, `spatial_geo_name`, `stated_caveats`, `stated_source`, `temporal_end_date`, `temporal_frequency`, `temporal_start_date`, `title_ar`, `title_ar_script` |
| `get_foreign_trade` | `flow`, `lines`, `product`, `publication`, `quantity_unit`, `returned`, `total_lines`, `value_unit` | none | `next_offset`, `note`, `product_name` |
| `get_geographic_evidence` | `area_of_interest`, `cost`, `findings`, `gaps`, `limitations`, `next_calls`, `overall_confidence`, `query`, `sources`, `summary`, `validation` | none | `links`, `rejected_sources`, `substitutions`, `time_period` |
| `get_ins_observations` | `count`, `cube`, `indicator_dimension`, `outcome`, `series` | none | `available_years`, `declared_period`, `frequencies`, `next_offset`, `source_status`, `stratified_by` |
| `get_interior_dataset` | `files`, `metadata`, `published_totals`, `slug`, `source_page`, `tables`, `title` | none | `next_offset` |
| `get_resource_schema` | `fields`, `has_schema`, `portal`, `resource` | none | none |
| `list_climate_stations` | `matched`, `stations` | none | none |
| `list_environment_inventories` | `count`, `source_page`, `workbooks` | none | none |
| `list_geographic_layers` | `count`, `layers`, `sources` | none | none |
| `list_ins_cubes` | `count`, `cubes` | none | none |
| `list_organizations` | `count`, `organizations`, `portal` | none | none |
| `list_portals` | `available`, `base_url`, `bulk_export`, `dataset_count`, `dataset_count_measured`, `datastore_coverage`, `datastore_coverage_note`, `datastore_installed`, `id`, `notes`, `plaintext_http`, `reachability`, `title` | none | `checked_at`, `checked_at_utc`, `ckan_version`, `unavailable_reason` |
| `list_publication_issues` | `issues`, `page`, `publication`, `returned` | none | `next_offset`, `note`, `total` |
| `list_publications` | `count`, `publications` | none | none |
| `list_themes` | `count`, `portal`, `themes` | none | none |
| `query_tabular_dataset` | `outcome` | none | `columns`, `download_url`, `format`, `next_offset`, `next_step`, `reason`, `returned`, `rows`, `total` |
| `read_environment_inventory` | `agency`, `column_types`, `columns`, `returned`, `rows`, `total_rows` | none | `next_offset`, `sheet`, `sheets` |
| `read_grid_values` | `cell_metres`, `coverage`, `data`, `holds`, `layer`, `limits`, `measures`, `source_id`, `sources`, `values` | none | `next_call`, `next_from` |
| `read_pdf_resource` | `from_page`, `pages`, `portal`, `resource_id`, `returned`, `source_url`, `total_pages` | none | `next_page` |
| `read_publication_table` | `columns`, `file_name`, `left_out`, `page`, `publication`, `returned`, `rows`, `sheet`, `title`, `total_rows` | none | `columns_left_out`, `gaps`, `issue`, `known_faults`, `next_offset`, `note`, `notes`, `table`, `unit` |
| `read_publication_text` | `issue`, `page`, `pages`, `publication`, `returned`, `title`, `total_pages` | none | `found_on`, `next_page`, `note` |
| `read_tabular_resource` | `columns`, `format`, `header_confidence`, `portal`, `resource_id`, `returned`, `rows`, `source_url`, `total_rows_parsed` | none | `next_offset`, `sheet`, `sheets` |
| `search_ins_indicators` | `cube`, `dimension`, `dimension_size`, `matches`, `total_matched` | none | none |
| `search_interior_datasets` | `available_categories`, `available_producers`, `available_types`, `datasets`, `matched`, `returned`, `source_page`, `total_in_catalogue` | none | `next_offset`, `stated_total` |
| `search_public_procurement` | `notices`, `publication`, `returned`, `total` | none | `award`, `next_offset`, `note` |
| `search_tunisian_open_data` | `datasets`, `portal`, `returned`, `total_matched` | none | `next_offset`, `spellings_searched` |
| `search` on `tn-environnement-mcp` | `results` | none | `caveats`, `source_status` |
| `search` on `tn-geo-mcp` | `results` | none | `caveats`, `source_status` |
| `search` on `tn-ins-mcp` | `results` | none | `caveats`, `source_status` |
| `search` on `tn-interieur-mcp` | `results` | none | `caveats`, `source_status` |
| `search` on `tn-opendata-mcp` | `results` | none | `caveats`, `source_status` |
| `search` on `tn-publications-mcp` | `results` | none | `caveats`, `source_status` |

### Which fields the interface owns

Two kinds of field sit in an answer. An **interface-owned** field is named and shaped by this
product: the envelope, the counts, `next_offset`, `outcome`, the caveats, the fields it
calculates or merges (`field_classes`) and the keys of every object it builds. A client can
build on those: the contract rules in [`COMPATIBILITY.md`](../01-program/COMPATIBILITY.md)
govern them. A **source-owned** field is a value the portal published and this product
passes through: its text, its numbers, and, for a table, the column names and the keys of
every row.

Result contents are not promised
([`COMPATIBILITY.md`](../01-program/COMPATIBILITY.md#portal-drift-is-not-a-version-event)).
A portal that renames a column or edits a title changes source-owned fields only; a change to
an interface-owned field is a contract change.

Most objects mix the two, so the table has three columns: the top-level fields of `data`
that are interface-owned, the ones that are source-owned, and, inside either, which nested
fields are the other kind. Only the first two are checked, against the golden schemas, by
`tests/conformance/tests/tool_contract_page.rs`
(`every_output_field_is_classified_as_interface_or_source_owned`): every top-level field of
every tool is in exactly one of them. The rule for a new tool is the same test: it fails
until the tool's row says which of its fields are which.

The three tools that read a pinned resource map (`find_cultural_sites`,
`find_cultural_events` and `find_transport_stops`) show the difference. The keys of a place
(`name`, `venue`, `category`, `latitude`, `longitude`, `source_dataset`) are fixed by this
product, the map says which portal column fills each, and a portal that renames one of those
columns does not rename a key. The resource is reported in `resources_unavailable` as
drifted, with the column that moved, and counts as a drift signal.
`a_renamed_upstream_column_changes_source_owned_values_only` in `tn-ckan-server` renames a
column in a recorded-shape portal answer and shows this.

The output schemas do not mark source-owned fields. Marking them would change the golden
schemas, which is a minor-version change under ADR-0011, so this page carries the
classification instead.

| Tool | Interface-owned | Source-owned | Inside those: the other kind |
|---|---|---|---|
| `describe_ins_cube` | `availability`, `dimensions` | `declared_period`, `description`, `id`, `name` | `dimensions[].id`, `name` and `last_updated` are the portal's; `dimensions[].kind` is ours |
| `fetch` on `tn-environnement-mcp` | `id`, `metadata` | `text`, `title`, `url` | `metadata.portal`, `metadata.retrieved_at`, `metadata.caveats` and `metadata.terms` are ours; `metadata.terms` relays what the source states, which stays the source's wording |
| `fetch` on `tn-geo-mcp` | `id`, `metadata`, `text`, `title`, `url` | none | the names, the codes and the electoral district inside `text` are the institute's; the ISO code, the decree and the delegations an area was taken from were added by this project |
| `fetch` on `tn-ins-mcp` | `id`, `metadata` | `text`, `title`, `url` | `metadata.portal`, `metadata.retrieved_at`, `metadata.caveats` and `metadata.terms` are ours; `metadata.terms` relays what the source states, which stays the source's wording |
| `fetch` on `tn-interieur-mcp` | `id`, `metadata` | `text`, `title`, `url` | `metadata.portal`, `metadata.retrieved_at`, `metadata.caveats` and `metadata.terms` are ours; `metadata.terms` relays what the source states, which stays the source's wording |
| `fetch` on `tn-opendata-mcp` | `id`, `metadata` | `text`, `title`, `url` | `metadata.portal`, `metadata.retrieved_at`, `metadata.caveats` and `metadata.terms` are ours; `metadata.terms` relays what the source states, which stays the source's wording |
| `fetch` on `tn-publications-mcp` | `id`, `metadata`, `title` | `text`, `url` | `metadata` is ours, and `metadata.terms` relays what the source states; `text` lays out the ministry's labels and numbers, or gives its pages |
| `find_administrative_areas` | `ambiguous`, `areas`, `edition`, `match_kind`, `matched`, `next_call`, `next_offset`, `notes`, `sources`, `within` | none | `areas[].code` and `areas[].population` are the institute's, and so are the names except the five that its workbook cuts short; `areas[].created` is read from the official gazette (`field_classes`); `areas[].created.taken_from` is an inference, and `taken_from_basis` says from what |
| `find_agricultural_cooperatives` | `datasets_considered`, `datasets_matched`, `inspected`, `next_offset`, `next_step`, `portal`, `returned`, `tables` | none | `tables[].columns`, `measure_columns`, `place_column` and `year_column` hold the portal's column names (this product picks which); `tables[].dataset`, `title`, `organization` and `resource_id` are the portal's; `tables[].rows` is a count |
| `find_containing_areas` | `delegations`, `governorates`, `near_border`, `next_call`, `notes`, `sources` | none | the outlines are the World Bank's and are not returned; `relation`, `border_distance_km` and `near_border` are calculated from them, and the codes and names are those of the census, tied to each outline by this project (`field_classes`) |
| `find_geographic_features` | `category`, `features`, `layers`, `layers_unavailable`, `matched`, `next_call`, `next_offset`, `notes`, `sources`, `within` | none | `features[].name`, `name_ar` and the values in `details` are the publisher's, under names this project gave them; `features[].latitude` and `longitude` are the publisher's for a point, and a place on it worked out here for a line or an area; `distance_km` and `holds_point` are calculated (`field_classes`) |
| `find_geographic_sources` | `area_of_interest`, `ceiling`, `next_call`, `notes`, `plans`, `purpose`, `sources`, `time_period` | none | the choice, its score and its reasons are calculated here from this project's tables (`field_classes`); `sources[].title` and `edition`, and the titles in `plans[].links`, are the publishers' |
| `find_crop_production_data` | `datasets_considered`, `datasets_matched`, `inspected`, `next_offset`, `next_step`, `portal`, `returned`, `tables` | none | `tables[].columns`, `measure_columns`, `place_column` and `year_column` hold the portal's column names (this product picks which); `tables[].dataset`, `title`, `organization` and `resource_id` are the portal's; `tables[].rows` is a count |
| `find_cultural_events` | `collection`, `map_validated_at`, `matched`, `next_offset`, `places`, `portal`, `resources_read`, `resources_unavailable` | none | `places[]` is merged by this product (`field_classes`) and `places[].distance_km` is calculated; `places[].name`, `venue`, `category`, `latitude`, `longitude` and `source_dataset` are the pinned resource's values, read through the resource map; `resources_read` and `resources_unavailable` name resources and, for the second, the column that drifted |
| `find_cultural_sites` | `collection`, `map_validated_at`, `matched`, `next_offset`, `places`, `portal`, `resources_read`, `resources_unavailable` | none | `places[]` is merged by this product (`field_classes`) and `places[].distance_km` is calculated; `places[].name`, `venue`, `category`, `latitude`, `longitude` and `source_dataset` are the pinned resource's values, read through the resource map; `resources_read` and `resources_unavailable` name resources and, for the second, the column that drifted |
| `find_taxi_lines` | `governorates`, `lines`, `matched`, `next_offset`, `resources_read` | none | `lines[].description` is the portal's text verbatim; the governorate, the match and the codes are ours: see [nested ownership](#find_taxi_lines-nested-ownership) |
| `find_transport_stops` | `collection`, `map_validated_at`, `matched`, `next_offset`, `places`, `portal`, `resources_read`, `resources_unavailable` | none | `places[]` is merged by this product (`field_classes`) and `places[].distance_km` is calculated; `places[].name`, `venue`, `category`, `latitude`, `longitude` and `source_dataset` are the pinned resource's values, read through the resource map; `resources_read` and `resources_unavailable` name resources and, for the second, the column that drifted |
| `find_water_resource_data` | `datasets_considered`, `datasets_matched`, `inspected`, `next_offset`, `next_step`, `portal`, `returned`, `tables` | none | `tables[].columns`, `measure_columns`, `place_column` and `year_column` hold the portal's column names (this product picks which); `tables[].dataset`, `title`, `organization` and `resource_id` are the portal's; `tables[].rows` is a count |
| `get_administrative_divisions` | `deeper_levels`, `delegations_counted_total`, `delegations_listed_total`, `disagreements`, `governorates`, `imadas_total`, `sources`, `sources_unavailable`, `total_governorates` | none | `governorates[]` is merged by this product; each figure in it is one source dataset's value: see [nested ownership](#get_administrative_divisions-nested-ownership) |
| `get_climate_observations` | `matched`, `next_offset`, `observations`, `oldest_observation_read`, `unparseable_values`, `unreadable_dates`, `value_states`, `window_start_reached` | `measurements`, `station` | `observations[].measurement`, `observed_at`, `raw_value` and `unit` are the portal's; `observations[].value` is the number read from `raw_value` (declared in `field_classes`); `oldest_observation_read` is a portal timestamp, as written, chosen by this product as the oldest date read; `measurements` and `window_start_reached` are computed here and `value_states` counts the returned readings whose unit cell was null, blank or a marker (all declared in `field_classes`) |
| `get_dataset_metadata` | `page_url`, `portal`, `queryable_resource_count`, `resources`, `notes_ar_script`, `title_ar_script` | `created`, `id`, `last_modified`, `license`, `name`, `notes`, `notes_ar`, `organization`, `spatial_geo_level`, `spatial_geo_name`, `stated_caveats`, `stated_source`, `tags`, `temporal_end_date`, `temporal_frequency`, `temporal_start_date`, `themes`, `title`, `title_ar` | `resources[].id`, `name`, `format`, `size_bytes`, `url` and `datastore_active` are the portal's; `resources[].access`, `page_url` and `portal` are ours |
| `get_foreign_trade` | `next_offset`, `note`, `publication`, `returned`, `total_lines` | `flow`, `lines`, `product`, `product_name`, `quantity_unit`, `value_unit` | quantities, values and names are the source's; `lines[].partner`, `partner_code` and `period` are written in one way whoever recorded the line (declared `transformed`); `flow` is Tunisia's direction, so a partner's import is `export` |
| `get_geographic_evidence` | `area_of_interest`, `cost`, `findings`, `gaps`, `limitations`, `links`, `next_calls`, `overall_confidence`, `query`, `rejected_sources`, `sources`, `substitutions`, `summary`, `time_period`, `validation` | none | `findings[].value` and `class` are the publisher's number or word, named in `dataset_id`; `findings[].count`, the differences in `validation`, every `confidence` and the sentences of `summary` and `interpretation` are worked out here (`field_classes`) |
| `get_ins_observations` | `count`, `cube`, `frequencies`, `indicator_dimension`, `next_offset`, `outcome`, `series`, `source_status`, `stratified_by` | `available_years`, `declared_period` | the points and the indicator are the portal's; the grouping, the period bounds, the currency and the codes are ours: see [nested ownership](#get_ins_observations-nested-ownership) |
| `get_interior_dataset` | `files`, `metadata`, `next_offset`, `published_totals`, `source_page`, `tables` | `slug`, `title` | `files[].url` and `format`, `metadata[].label` and `value`, `tables[].columns` and `rows` and `published_totals` are the page's, cell by cell; `tables[].index` and `rows_total` are ours |
| `get_resource_schema` | `fields`, `has_schema`, `portal`, `resource` | none | `fields[].name`, `datastore_type`, `label` and `notes` are the portal's; `resource` is as in `get_dataset_metadata` |
| `list_climate_stations` | `matched`, `stations` | none | `stations[].name`, `title`, `organization`, `measurements[].name` and `measurements[].units` are the portal's; `stations[].observations` and `measurements[].unit_not_stated` are ours; `stations[]` joins the catalogue record with the rows' vocabulary and `measurements[]` groups the distinct name and unit pairs, both declared in `field_classes` |
| `list_environment_inventories` | `count`, `source_page`, `workbooks` | none | `workbooks[].agency`, `file_name`, `label` and `url` are the ministry page's |
| `list_geographic_layers` | `count`, `layers`, `sources` | none | `sources[].title`, `edition` and `licence` are the publisher's words |
| `list_ins_cubes` | `count`, `cubes` | none | `cubes[].id`, `name`, `description` and the dimension names in `cubes[].dimensions` are the portal's |
| `list_organizations` | `count`, `organizations`, `portal` | none | `organizations[]` are the portal's slugs |
| `list_portals` | `available`, `base_url`, `bulk_export`, `checked_at`, `checked_at_utc`, `dataset_count`, `dataset_count_measured`, `datastore_coverage`, `datastore_coverage_note`, `datastore_installed`, `id`, `notes`, `plaintext_http`, `reachability`, `title` | `ckan_version`, `unavailable_reason` | the registry entries and the probe results are ours; `ckan_version` and `unavailable_reason` are what the portal answered |
| `list_publication_issues` | `next_offset`, `note`, `publication`, `returned`, `total` | `issues`, `page` | `issues[].title` is the ministry's and `issues[].file` its address; `issue`, `period_start` and `period_end` are read from the title (declared `transformed`), `read_as_tables` and `replaced` are this product's, and `also_at` has the addresses of earlier uploads with the same title |
| `list_publications` | `count`, `publications` | none | the list is this product's; `publications[].title_fr` is the ministry's title and `page` its address |
| `list_themes` | `count`, `portal`, `themes` | none | `themes[]` are the portal's group slugs |
| `query_tabular_dataset` | `next_offset`, `next_step`, `outcome`, `reason`, `returned` | `columns`, `download_url`, `format`, `rows`, `total` | `columns[].value_states` counts the returned cells of that column that are null, blank or a marker such as `n/a`, present only when there is one, computed by this product and declared in `field_classes`; `columns[].name`, `datastore_type`, the rows' keys and cells are the DataStore's; `total` is the portal's count; `download_url` and `format` are the resource's |
| `read_environment_inventory` | `agency`, `column_types`, `next_offset`, `returned`, `total_rows` | `columns`, `rows`, `sheet`, `sheets` | `column_types` is inferred by this product (declared `calculated` in `field_classes`); the column names, cells and sheet names are the workbook's |
| `read_grid_values` | `cell_metres`, `coverage`, `data`, `holds`, `layer`, `limits`, `measures`, `next_call`, `next_from`, `source_id`, `sources`, `values` | none | `values[].value` is the number of the publisher's cell after the scale that its file states, and `values[].class` the publisher's word for a code, put in English for the study of Ras Jebel (both declared `transformed` in `field_classes`); `sources[].title` and `edition` are the publisher's words |
| `read_pdf_resource` | `from_page`, `next_page`, `pages`, `portal`, `returned`, `total_pages` | `resource_id`, `source_url` | `pages[].text` is the PDF's text layer, with a space added where the page shows a gap, Arabic put in the order it is read, `[unreadable]` for words without readable letters, `�` for a letter the font does not name, and cleaned of invisible characters; the page numbers are ours |
| `read_publication_table` | `columns_left_out`, `gaps`, `known_faults`, `left_out`, `next_offset`, `note`, `publication`, `returned`, `table`, `title`, `total_rows`, `unit` | `columns`, `file_name`, `issue`, `notes`, `page`, `rows`, `sheet` | labels, numbers and notes are the workbook's, and `rows[].printed` is the bulletin's; a bulletin's `rows[].label` spells out its words (declared `transformed`), and `issue` is as in `list_publication_issues`; `columns[].year`, `columns[].months`, `columns[].status`, `unit` and `rows[].unit` are read from its headers (declared `transformed`), and `rows[].of` is worked out from the rows' order (declared `calculated`) |
| `read_publication_text` | `found_on`, `next_page`, `note`, `publication`, `returned`, `title`, `total_pages` | `issue`, `page`, `pages` | `pages[].text` is made as in `read_pdf_resource`, and the page numbers are ours; `issue` is as in `list_publication_issues` |
| `read_tabular_resource` | `format`, `header_confidence`, `next_offset`, `portal`, `returned`, `total_rows_parsed` | `columns`, `resource_id`, `rows`, `sheet`, `sheets`, `source_url` | `columns[].name`, the rows' keys and cells and the sheet names are the file's; `columns[].inferred_type` is inferred by this product (declared `calculated` in `field_classes`) and `columns[].value_states` counts the returned cells that are blank or a marker such as `n/a`, present only when there is one; `format` is detected from the file |
| `search` on `tn-environnement-mcp` | `caveats`, `results`, `source_status` | none | `results[].id`, `portal`, `retrieved_at` and `terms` and `source_status[].source` and `status` are ours; `results[].title`, `text` and `url` and `source_status[].reason` are portal text |
| `search` on `tn-geo-mcp` | `caveats`, `results`, `source_status` | none | `results[].title` and the codes in `results[].text` are the institute's |
| `search` on `tn-ins-mcp` | `caveats`, `results`, `source_status` | none | `results[].id`, `portal`, `retrieved_at` and `terms` and `source_status[].source` and `status` are ours; `results[].title`, `text` and `url` and `source_status[].reason` are portal text |
| `search` on `tn-interieur-mcp` | `caveats`, `results`, `source_status` | none | `results[].id`, `portal`, `retrieved_at` and `terms` and `source_status[].source` and `status` are ours; `results[].title`, `text` and `url` and `source_status[].reason` are portal text |
| `search` on `tn-opendata-mcp` | `caveats`, `results`, `source_status` | none | `results[].id`, `portal`, `retrieved_at` and `terms` and `source_status[].source` and `status` are ours; `results[].title`, `text` and `url` and `source_status[].reason` are portal text |
| `search` on `tn-publications-mcp` | `caveats`, `results`, `source_status` | none | the list searched is this product's; `results[].url` is the ministry's page |
| `search_ins_indicators` | `cube`, `dimension_size`, `matches`, `total_matched` | `dimension` | `matches[].key`, `name`, `path`, `unit` and `attribution` are the portal's; `children` and `aggregate` are ours, and the codes are the gazetteer's: see [nested ownership](#search_ins_indicators-nested-ownership) |
| `search_interior_datasets` | `available_categories`, `available_producers`, `available_types`, `datasets`, `matched`, `next_offset`, `returned`, `source_page`, `stated_total`, `total_in_catalogue` | none | `datasets[]` (`slug`, `title`, `title_ar`, `category`, `dataset_type`, `producer`, `published`, `temporal_coverage`) and the values listed in `available_*` are the catalogue's; `datasets[].title_ar_script` is ours |
| `search_public_procurement` | `next_offset`, `note`, `publication`, `returned` | `award`, `notices`, `total` | the site's words, dates and amounts as it writes them; `notices[].page` and `notices[].outcome` are made from its ids and codes, and `award.withheld` names what was left out (declared `transformed`) |
| `search_tunisian_open_data` | `datasets`, `next_offset`, `portal`, `returned`, `spellings_searched` | `total_matched` | `datasets[].id`, `name`, `title`, `title_ar`, `notes`, `organization`, `spatial_name`, `temporal_frequency`, `last_modified`, `formats` and `themes` are the portal's; `datasets[].datastore_resource_count`, `resource_count`, `page_url`, `portal`, `title_ar_script` and `terms` are ours |

### Nested ownership, row by row

Four rows of the table above would not fit a cell. Each is set out here, with every nested
field on the side it belongs to.

#### `find_taxi_lines`: nested ownership

- `lines[].description` is the portal's text verbatim.
- `lines[].governorate` and `governorates[]` are the governorate named in the resource's
  title. `lines[].source_resource` names the resource.
- `from_consumed_header` is ours.
- `lines[]` is merged from several resources. It is declared in `field_classes`, with
  `governorate` and `match_kind` as calculated.
- `lines[].match_kind` is present only when a `governorate` filter was given. Its values are
  `code`, `name`, `alias` or `words`, and it says how the filter matched.
- `lines[].ins_code` and `lines[].iso_code` are the gazetteer's codes for that governorate,
  merged by this product and declared in `field_classes`. They are omitted when the title
  names no governorate the gazetteer knows.

#### `get_administrative_divisions`: nested ownership

- `governorates[]` is merged by this product (`field_classes`).
- Its `ins_code` and `iso_code` are the gazetteer's codes for the governorate the name
  resolves to, `null` when it resolves to none (see [the gazetteer](../07-reference/gazetteer.md)).
- Its `name`, `also_spelled`, `capital`, `latitude`, `longitude`, `delegation_names`,
  `delegations_counted`, `delegations_listed` and `imadas` are each one source dataset's
  value. The totals are sums of those values.
- `disagreements[].figures[].value` is the portal's figure, beside the dataset that states it.

#### `get_ins_observations`: nested ownership

The portal's own fields:

- `series[].indicator`, `indicator_key`, `unit`, `coordinates` and `coordinate_labels`;
- `points[].period`, `value` and `raw_value`;
- `stratified_by[].id` and `name`.

Ours:

- `series[].frequency` is `annual`, `quarterly`, `monthly` or `other` with the portal's tag;
  `frequencies[]` lists those in the answer.
- A quarter's `points[].period` is written `yyyy-Qn` from the portal's `n.yyyy`, and is then
  declared in `field_classes`. The quarterly form was not observed by this project.
- `points[].period_start`, `period_end`, `series[].unit_currency` and `unit_is_subunit` are
  declared in `field_classes`.
- `series[].region_ins_code` and `region_iso_code` are the gazetteer's codes, merged by this
  product and declared in `field_classes`. They are present when the `RDS_DICT_REGIONS_NSO`
  coordinate is one of the 24 governorates.
- `series[]` is grouped by this product from the flat observations, and
  `series[].attribution` is composed from the indicator's source, unit and edit time (both
  declared in `field_classes`).
- `stratified_by[]` is found by this product.

#### `search_ins_indicators`: nested ownership

- `matches[].key`, `name`, `path`, `unit`, `attribution` and `measurable` are the portal's
  (the dictionary's own entries).
- `matches[].ins_code` and `iso_code` are present only on a governorate of the region
  dimension. They repeat that element's key and its `ISO` attribute once the gazetteer
  confirms them.
- `matches[].children` is this product's count of the element's direct children, and
  `matches[].aggregate` says whether the portal's `ISCALCULATED` attribute holds text.
- Outside the indicator dimension every key is a valid selection, so `measurable` is `true`,
  `attribution` says the portal states a source for indicators only, and there is no `unit`
  (#262).

## What each tool does to the data

A tool is a pass-through unless this section says otherwise. The table lists, for every
tool, what it does between the portal's answer and its own: parsing, grouping, joining,
filtering, windowing, type inference, number and date handling. Each step is named by a
function or type in the code (`file#symbol`), not by a line, and
`tests/conformance/tests/tool_contract_page.rs`
(`every_tool_has_a_transformations_row_with_symbols_that_exist`) fails when a tool has no row
or a cited symbol is not in its file. The middle column says what is returned unchanged
beside the result of a step, so a caller can check one against the other.

Every tool also does these, and they are not repeated per row:

- Text a portal wrote is cleaned of control and invisible characters, and a
  `partial_coverage` caveat says when something was removed ([above](#what-is-removed-from-portal-text);
  `crates/tn-mcp-security`, `Sanitiser`).
- A count outside its range is brought inside it, with a `partial_coverage` caveat.
- An answer read from a cache carries the time the cached value was fetched, and `stale` when
  it is past its window.

The answer does not carry a list of the steps applied. A step is named in the tool's
description and in this table, and a value this product calculated, merged or transformed
is named in `field_classes`; the decision and its reasons are in
[ADR-0004](../05-architecture/decisions/ADR-0004-provenance-quality-freshness-and-usage-rights-metadata.md#transformations-list-in-the-envelope-185).

| Tool | What it does between the source and the result | Returned as the source gave it | Where |
|---|---|---|---|
| `describe_ins_cube` | Classifies each dimension (indicator, region, calendar or other) and writes the `availability` sentence from what the catalogue shows; resolves a cube id and suggests near ones rather than guessing. | Dimension ids, names and update dates as published. | `crates/tn-ins-client/src/server.rs#describe_ins_cube`, `crates/tn-ins-client/src/catalogue.rs#resolve_cube` |
| `fetch` on `tn-environnement-mcp` | Decodes the id, runs the matching read tool and renders it as text under a fixed notice that the text is portal data, not instructions; an id that was guessed is refused. | The document text is the tool's result rendered, source values unchanged. | `crates/tn-html-crawl/src/environnement_server.rs#fetch`, `crates/tn-mcp-common/src/id.rs#DocumentId` |
| `fetch` on `tn-geo-mcp` | Decodes the id, finds the unit of that code and writes it as text: names, codes, the units above and inside it and, for a delegation created since 2015, the decree. An id that was guessed is refused. | The names and codes of the census list. | `crates/tn-geo-server/src/documents.rs#fetch`, `crates/tn-mcp-common/src/id.rs#DocumentId` |
| `fetch` on `tn-ins-mcp` | Decodes the id, runs the matching read tool and renders it as text under a fixed notice that the text is portal data, not instructions; an id that was guessed is refused. | The document text is the tool's result rendered, source values unchanged. | `crates/tn-ins-client/src/server.rs#fetch`, `crates/tn-mcp-common/src/id.rs#DocumentId` |
| `fetch` on `tn-interieur-mcp` | Decodes the id, runs the matching read tool and renders it as text under a fixed notice that the text is portal data, not instructions; an id that was guessed is refused. | The document text is the tool's result rendered, source values unchanged. | `crates/tn-html-crawl/src/interieur_server.rs#fetch`, `crates/tn-mcp-common/src/id.rs#DocumentId` |
| `fetch` on `tn-opendata-mcp` | Decodes the id, runs the matching read tool and renders it as text under a fixed notice that the text is portal data, not instructions; an id that was guessed is refused. | The document text is the tool's result rendered, source values unchanged. | `crates/tn-ckan-server/src/server.rs#fetch`, `crates/tn-mcp-common/src/id.rs#DocumentId` |
| `fetch` on `tn-publications-mcp` | Decodes the id and runs `read_publication_table` for its five latest years, or `read_publication_text` for the first ten pages, then renders the answer as text under the fixed notice that the text is the publisher's data, not instructions; an id that was guessed is refused. | Labels, numbers and pages as those tools give them. | `crates/tn-publications/src/server.rs#fetch`, `crates/tn-mcp-common/src/id.rs#DocumentId` |
| `find_administrative_areas` | Looks for the text first as a code, then as a whole name, then as a known spelling, then by its words, and keeps the first of these that finds something; `match_kind` says which. Case, accents and the spelling of hamza and ta marbuta do not count ([fold rules](../07-reference/fold-rules.md)). Adds the ISO 3166-2 code and, for a delegation created since 2015, the decree. | Codes and names as the census workbook gives them; where the workbook cuts a name short, the whole name and the cut one beside it. | `crates/tn-geo/src/divisions.rs#resolve`, `crates/tn-geo-server/src/areas.rs#find` |
| `find_agricultural_cooperatives` | Searches the portal's datasets for the subject's words, reads each candidate's DataStore schema and keeps the tables keyed by a period and an area; names which columns look like the period, the area and the measures (`year_column`, `place_column`, `measure_columns`); orders a page largest table first. Returns tables, not figures: nothing is summed or normalised. | Column names and row counts as the DataStore states them. | `crates/tn-ckan-server/src/agri.rs#find_tables`, `crates/tn-ckan-server/src/agri.rs#classify`, `crates/tn-ckan-server/src/agri.rs#is_queryable` |
| `find_containing_areas` | Tests the point against every outline with whole numbers, measures the distance to each border on the WGS 84 ellipsoid, and lists the units on both sides when a border is within 1 km. A point in no outline gets the nearest unit, marked `nearest`. The governorates are those of the delegations found. Where a public body draws the same delegation otherwise, a note names both. | Nothing: the answer is worked out from the outlines, which are not returned. | `crates/tn-geo/src/containing.rs#Areas`, `crates/tn-geo-server/src/containing.rs#find` |
| `find_geographic_features` | Reads every layer of the category whole, from its publisher or from the copy that is kept, and filters here: by distance to the nearest place on the feature, by the outlines of `within`, by the words of names and details, and by the day of an event. Leaves out a record without a readable position in Tunisia, one without a name where the layer needs it, and military and police sites; `layers[].left_out` counts them. Marks a position that three records or more share as `representative`. Merges nothing. | Names and details as written. Numbers and days are read from the publisher's text; one that is not a number or a day is left out. Outlines are not returned. | `crates/tn-geo-server/src/features/mod.rs#find`, `crates/tn-geo-server/src/features/read.rs#from_table`, `crates/tn-geo-server/src/features/read.rs#from_geojson`, `crates/tn-geo/src/shape.rs#metres_within` |
| `find_geographic_sources` | Takes every source of the indicator through five gates (place, time, cell size, purpose, cost), puts those that pass in order, and picks a second one that was made from something else when one is wanted. Each source that is left out is named with the gate and a sentence. Reads no publisher, and uses no clock but the month. | The publishers' titles and editions. | `crates/tn-geo/src/route.rs#plan`, `crates/tn-geo-server/src/evidence/plan.rs#sources` |
| `find_crop_production_data` | Searches the portal's datasets for the subject's words, reads each candidate's DataStore schema and keeps the tables keyed by a period and an area; names which columns look like the period, the area and the measures (`year_column`, `place_column`, `measure_columns`); orders a page largest table first. Returns tables, not figures: nothing is summed or normalised. | Column names and row counts as the DataStore states them. | `crates/tn-ckan-server/src/agri.rs#find_tables`, `crates/tn-ckan-server/src/agri.rs#classify`, `crates/tn-ckan-server/src/agri.rs#is_queryable` |
| `find_cultural_events` | As `find_cultural_sites`, over the festival resources. | As `find_cultural_sites`. | `crates/tn-ckan-server/src/places.rs#read_listing`, `crates/tn-ckan-server/src/places.rs#place_from_row`, `crates/tn-geo/src/nearby.rs#within`, `crates/tn-ckan-server/src/places.rs#find_in` |
| `find_cultural_sites` | Reads the pinned resources through the resource map, drops rows with no usable name or coordinates and counts them in a caveat, matches `query` ignoring case and accents, calculates `distance_km` and filters by `within_km` when a point is given, orders nearest first or by name, and holds the listing five minutes. [The steps](#the-place-finders-what-each-step-does). | `name`, `venue`, `category` and the coordinates as the resource states them (cleaned of invisible characters); `source_dataset` names the resource. | `crates/tn-ckan-server/src/places.rs#read_listing`, `crates/tn-ckan-server/src/places.rs#place_from_row`, `crates/tn-geo/src/nearby.rs#within`, `crates/tn-ckan-server/src/places.rs#find_in`, `crates/tn-ckan-server/src/resource_map.rs#MappedResource` |
| `find_taxi_lines` | Reads each louage resource's one text column; takes the governorate from the resource's title (resources whose title names none are read and named in a caveat); matches `query` and `governorate` ignoring case and accents; counts resources that did not answer and rows with no text. Nothing is split into origin and destination. | `lines[].description`, one free-text row each, verbatim. | `crates/tn-ckan-server/src/taxi.rs#find_lines`, `crates/tn-ckan-server/src/taxi.rs#governorate_of`, `crates/tn-ckan-server/src/taxi.rs#keeps` |
| `find_transport_stops` | As `find_cultural_sites`, over the stop resources. | As `find_cultural_sites`. | `crates/tn-ckan-server/src/places.rs#read_listing`, `crates/tn-ckan-server/src/places.rs#place_from_row`, `crates/tn-geo/src/nearby.rs#within`, `crates/tn-ckan-server/src/places.rs#find_in` |
| `find_water_resource_data` | Searches the portal's datasets for the subject's words, reads each candidate's DataStore schema and keeps the tables keyed by a period and an area; names which columns look like the period, the area and the measures (`year_column`, `place_column`, `measure_columns`); orders a page largest table first. Returns tables, not figures: nothing is summed or normalised. | Column names and row counts as the DataStore states them. | `crates/tn-ckan-server/src/agri.rs#find_tables`, `crates/tn-ckan-server/src/agri.rs#classify`, `crates/tn-ckan-server/src/agri.rs#is_queryable` |
| `get_administrative_divisions` | Joins four ministry datasets by governorate name, counts delegations two ways, sums totals, attaches each governorate's capital coordinates and lists every disagreement with the dataset that states each figure. A dataset that cannot be read is left out and named in `sources_unavailable`. [The join](#get_administrative_divisions-the-join). | Each figure as its dataset states it, beside the dataset's slug. | `crates/tn-html-crawl/src/divisions.rs#assemble`, `crates/tn-html-crawl/src/divisions.rs#key_of`, `crates/tn-html-crawl/src/interieur_server.rs#get_administrative_divisions` |
| `get_climate_observations` | Pages the station's DataStore rows, matches the measurement name, applies `from` and `to` to the rows read, reads the portal's text `valeur` into a number and orders oldest first. [Windowing and parsing](#get_climate_observations-windowing-and-parsing). | `raw_value` is the portal's text beside the number; `unit` and `observed_at` as published, `unit` is `null` when the row states none. | `crates/tn-ckan-server/src/climate.rs#observation_from_row`, `crates/tn-ckan-server/src/climate.rs#resolve_measurement`, `crates/tn-ckan-server/src/climate.rs#within`, `crates/tn-ckan-server/src/climate.rs#oldest_read` |
| `get_dataset_metadata` | Maps the package record to named fields (the portal's extras to `spatial_*` and `temporal_*`), lists each resource with an `access` sentence naming the next tool and counts the DataStore-queryable ones; links are re-serialised. | Every metadata value as published, including `license` and the dates. | `crates/tn-ckan-server/src/server.rs#get_dataset_metadata`, `crates/tn-ckan-server/src/catalog.rs#summarise_resource`, `crates/tn-ckan-server/src/catalog.rs#access_hint`, `crates/tn-mcp-common/src/routing.rs#next_step`, `crates/tn-ckan-server/src/catalog.rs#link` |
| `get_foreign_trade` | For the institute, downloads the file of the year and the two lists of names and keeps the lines whose product, direction, country and month are those asked for. For Eurostat and UN Comtrade, asks for those lines alone. A product or a country the source does not have is refused with what is near it. Nothing is added up. | Quantities, values and the product's name as the source gives them, with its units. | `crates/tn-publications/src/server.rs#get_foreign_trade`, `crates/tn-publications/src/trade.rs#TradeYear`, `crates/tn-publications/src/trade.rs#read_eurostat`, `crates/tn-publications/src/trade.rs#read_comtrade` |
| `get_geographic_evidence` | Makes the plan of `find_geographic_sources`, reads its steps through the other tools' own code, and plans again without a source that did not answer. Compares two values only when what they measure, their unit, place and month are the same and a tolerance is stated. Derives the confidence from a fixed rule, which `confidence_rule` prints. Never averages, fills or joins two values. | Every value with its unit, its date and the source it came from. | `crates/tn-geo-server/src/evidence/gather.rs#gather`, `crates/tn-geo/src/compare.rs#compare`, `crates/tn-geo/src/confidence.rs#rule`, `crates/tn-geo-server/src/evidence/summary.rs#of` |
| `get_ins_observations` | Builds the selection, expands a region that stratifies the cube and says so in `stratified_by`, groups observations into series, adds period bounds and currency fields, reads the value as a number and ends a page at 40 series. A series with no attribution is refused. [The steps](#get_ins_observations-building-the-series). | `period` as sent, `unit` as sent, `raw_value` when the value is not a number, `attribution`, coordinates and their labels. | `crates/tn-ins-client/src/observations.rs#build`, `crates/tn-ins-client/src/observations.rs#period_bounds`, `crates/tn-ins-client/src/observations.rs#chronological`, `crates/tn-ins-client/src/server.rs#get_ins_observations`, `crates/tn-ins-client/src/server.rs#window` |
| `get_interior_dataset` | Parses the dataset page into metadata pairs, files, data tables and the separate totals table the ministry prints beside the data; an unknown slug is refused. | Column names and cells exactly as printed; `published_totals` cell by cell. A cell that spans rows or columns is repeated into each position it covers, and a caveat says so: [spanning cells](#get_interior_dataset-spanning-cells). | `crates/tn-html-crawl/src/interieur.rs#parse_detail`, `crates/tn-html-crawl/src/interieur_server.rs#get_interior_dataset` |
| `get_resource_schema` | Reads the DataStore field list; a resource with no DataStore entry is reported as `has_schema: false` with the tool that can read it. | Field names, types, `label` and `notes` as the portal supplies them. | `crates/tn-ckan-server/src/server.rs#get_resource_schema` |
| `list_climate_stations` | Groups the climate resources by station and lists the measurement and unit pairs each one states; a measurement with rows that state no unit gets `unit_not_stated` and no placeholder; counts observations per station. | Station slugs, measurement names and every unit seen, as published (`°C` and `°c` are both listed). | `crates/tn-ckan-server/src/climate.rs#measurements_from_pairs` |
| `list_environment_inventories` | Parses the ministry page into the seven workbooks (`.xlsx` or legacy `.xls` links, each read in the format its link declares) with their agency; returns an error, not an empty list, when the page changes shape. | Agency, file name, label and link as the page gives them. | `crates/tn-html-crawl/src/environnement_server.rs#list_environment_inventories` |
| `list_geographic_layers` | Counts the records of each table inside the program and reads what is said of its source from the head of its file. | The publisher's title, edition and terms. | `crates/tn-geo-server/src/layers.rs#list` |
| `list_ins_cubes` | Parses the portal's structure document into cubes, with their dimensions and what each covers; held in the catalogue cache. | Cube ids, names and descriptions as the portal gives them. | `crates/tn-ins-client/src/catalogue.rs#parse_structure`, `crates/tn-ins-client/src/server.rs#list_ins_cubes` |
| `list_organizations` | Lists publishing-body slugs only, one request, no titles fetched. | Each slug as published. | `crates/tn-ckan-server/src/server.rs#list_organizations` |
| `list_portals` | Probes each portal and reports its availability and the CKAN capabilities it detected; joins that to the registry entry, whose dataset count and DataStore coverage are measurements with their own date, not live figures. | `ckan_version` and `unavailable_reason` as the portal answered. | `crates/tn-ckan-server/src/server.rs#list_portals` |
| `list_publication_issues` | Reads the publisher's list page by page, keeps the documents of the publication and reads the period of each from its title. Of two files for one period the first on the list, normally the later upload, is the one read. The other is marked `replaced`, or stands in `also_at` when the title is the same. | The publisher's title and the address of the file, or of the page that links it. | `crates/tn-publications/src/server.rs#list_publication_issues`, `crates/tn-publications/src/issues.rs#issues_of` |
| `list_publications` | Returns the server's fixed list. It asks the publishers nothing, so it says what can be read and not whether a site answers. | The publisher's title and page address. | `crates/tn-publications/src/server.rs#list_publications` |
| `list_themes` | Lists CKAN group slugs; the portal's `national_theme` field is not used. | Each slug as published. | `crates/tn-ckan-server/src/server.rs#list_themes` |
| `query_tabular_dataset` | Sends filters, the text query, field selection and sort to the DataStore, after checking `sort` and `fields` against the resource's real columns. A resource with no DataStore entry gets a successful answer with its download link. [The checks](#query_tabular_dataset-what-it-checks-first). | Every row and column as the DataStore returns it; no type conversion. | `crates/tn-ckan-server/src/rows.rs#query_rows`, `crates/tn-ckan-server/src/rows.rs#escape_column`, `crates/tn-ckan-server/src/rows.rs#not_queryable` |
| `read_environment_inventory` | Looks up the agency's workbook on the ministry page, then reads it as `read_tabular_resource` does (header guess, inferred column types, truncation, window, sheet choice). | As `read_tabular_resource`. | `crates/tn-html-crawl/src/environnement_server.rs#read_environment_inventory`, `crates/tn-tabular/src/parse.rs#parse_sheet` |
| `read_grid_values` | Works out from the point and the month which file of the publisher holds the cell, asks for the parts of it that are needed, and takes the one cell that the point is in. Applies the scale and the mark for "no value" that the file states, or the layer table where the file states none. Puts the publisher's word beside a code. Without `from`, looks for the newest file among the last four months or years. Averages nothing and fills nothing. | The number has the seven digits that the file can hold. Unit, limits and legend come from the layer table, which was written from the publisher's page. | `crates/tn-geo-server/src/grids/mod.rs#values_at`, `crates/tn-geo-server/src/grids/address.rs#address`, `crates/tn-geo-grid/src/header.rs#look_up`, `crates/tn-geo-grid/src/block.rs#interpret` |
| `read_pdf_resource` | Extracts the text layer page by page and returns the window of pages asked for; a page that reads as an image is refused instead of returned empty; page text is capped in length. | The text of each page as extracted, not re-flowed; Arabic is put in the order it is read. | `crates/tn-ckan-server/src/rows.rs#read_pdf`, `crates/tn-mcp-common/src/reading_order.rs#reading_order`, `crates/tn-mcp-common/src/unreadable.rs#readable`, `crates/tn-tabular/src/pdf.rs#extract_pages`, `crates/tn-tabular/src/pdf.rs#reads_as_text`, `crates/tn-tabular/src/pdf.rs#finish_page` |
| `read_publication_table` | Finds the file on the publisher's page or in its list, parses a workbook or a PDF in a separate process and reads its headers by rule: year, months, status and unit. In a workbook it keeps every labelled row and says where numbers without a label stand. In a report it names each row from a fixed list, compares the figures with the printed totals and growth rates, and leaves out what fails, with the reason. In a yearly energy balance it names the columns too, and each figure must fit the sum across its row and the one down its column. In a file of food prices, a web page, it knows a value by its place under the headings and holds each printed change against its two values. A sheet or page that does not fit the rules is refused. | Numbers and notes as stored or printed; nothing is rounded, converted or added up. The labels of a workbook are the ministry's. Those of a bulletin are its French words spelled out, with English beside them. | `crates/tn-publications/src/server.rs#read_publication_table`, `crates/tn-publications/src/finances.rs#read_series`, `crates/tn-publications/src/bulletin.rs#read_bulletin`, `crates/tn-publications/src/energy_balance.rs#read_energy_balance` |
| `read_publication_text` | Finds the document in the ministry's list, downloads it, extracts the text of its pages in a separate process and returns the pages asked for, or with `find` those that have the words. A document that is a scan, or whose fonts name the wrong letters, is refused with its address. | The text of each page as extracted, not re-flowed; Arabic is put in the order it is read. | `crates/tn-publications/src/server.rs#read_publication_text`, `crates/tn-publications/src/issues.rs#issues_of`, `crates/tn-publications/src/find.rs#pages_with`, `crates/tn-tabular/src/pdf.rs#extract_pages`, `crates/tn-mcp-common/src/reading_order.rs#reading_order` |
| `read_tabular_resource` | Downloads the file, detects the format, decodes the text, picks the header row, infers a type per column, reads numbers by one grammar, cuts cells and rows at the limits and returns the window asked for. [The steps](#how-read_tabular_resource-reads-a-file). | Text cells and every cell the grammar does not take as a number or date, unchanged; a count says how many were left as text. | `crates/tn-ckan-server/src/rows.rs#read_tabular`, `crates/tn-ckan-server/src/rows.rs#declared_format`, `crates/tn-tabular/src/parse.rs#sniff_delimiter`, `crates/tn-tabular/src/parse.rs#decode_text`, `crates/tn-tabular/src/parse.rs#detect_header`, `crates/tn-tabular/src/table.rs#infer_column_type`, `crates/tn-tabular/src/table.rs#as_f64`, `crates/tn-tabular/src/parse.rs#render_excel_datetime`, `crates/tn-tabular/src/parse.rs#truncate` |
| `search` on `tn-environnement-mcp` | Runs the server's own search tools and returns each hit as an opaque id, title, text snippet and url, with the hit's `terms`; one failing source is named in `source_status` rather than failing the call. | Hit titles and text as the underlying tool returned them. | `crates/tn-html-crawl/src/environnement_server.rs#search` |
| `search` on `tn-geo-mcp` | Runs the search of `find_administrative_areas` over every level and cuts the list at 50 units. | The names and codes of the census list. | `crates/tn-geo-server/src/documents.rs#search`, `crates/tn-geo/src/divisions.rs#resolve` |
| `search` on `tn-ins-mcp` | Runs the server's own search tools and returns each hit as an opaque id, title, text snippet and url, with the hit's `terms`; one failing source is named in `source_status` rather than failing the call. | Hit titles and text as the underlying tool returned them. | `crates/tn-ins-client/src/server.rs#search` |
| `search` on `tn-interieur-mcp` | Runs the server's own search tools and returns each hit as an opaque id, title, text snippet and url, with the hit's `terms`; one failing source is named in `source_status` rather than failing the call. | Hit titles and text as the underlying tool returned them. | `crates/tn-html-crawl/src/interieur_server.rs#search` |
| `search` on `tn-opendata-mcp` | Runs the server's own search tools and returns each hit as an opaque id, title, text snippet and url, with the hit's `terms`; one failing source is named in `source_status` rather than failing the call. | Hit titles and text as the underlying tool returned them. | `crates/tn-ckan-server/src/server.rs#search` |
| `search` on `tn-publications-mcp` | Compares the query's words with a fixed list of French, Arabic and English words for each series, rarest words first. | None: the hits are this product's own list. | `crates/tn-publications/src/server.rs#search`, `crates/tn-publications/src/registry.rs#search` |
| `search_ins_indicators` | Searches the indicator tree ignoring case and accents and ranks hits (exact name, name prefix, name contains, full name contains; measurable leaves before headings; shorter names first); returns the path through the tree and, for the indicator dimension, the attribution the portal states; caps the list. | `key`, `name`, `unit` and `attribution` as the portal states them. | `crates/tn-ins-client/src/elements.rs#search_under`, `crates/tn-ins-client/src/elements.rs#children_of`, `crates/tn-ins-client/src/server.rs#search_ins_indicators` |
| `search_interior_datasets` | Parses the catalogue pages into datasets, filters by title, type, category and producer, lists the values each filter accepts and pages. A difference between the index and the stated total is a `partial_coverage` caveat. [The index and its counts](#search_interior_datasets-the-index-and-its-counts). | Titles, dates and coverage text as the catalogue prints them. | `crates/tn-html-crawl/src/interieur.rs#parse_listing`, `crates/tn-html-crawl/src/interieur_server.rs#search_interior_datasets` |
| `search_public_procurement` | Asks the portal's own list for the words and days given, or reads the page of one award. The name of a person who won is left out, and so is every field of the page this program does not know; both are named. | Subjects, buyers, dates and amounts as the portal writes them. | `crates/tn-publications/src/server.rs#search_public_procurement`, `crates/tn-publications/src/procurement.rs#read_lines`, `crates/tn-publications/src/procurement.rs#read_award` |
| `search_tunisian_open_data` | Turns the arguments into the portal's search query and filters (a format name is resolved against the formats the portal holds, an accented query is searched in both spellings and `spellings_searched` says which); reduces each package to a summary with resource counts and a `terms` block. Ranking is the portal's. | Titles, descriptions, tags, organisation and dates as published; `title_ar` and `notes_ar` beside the French. | `crates/tn-ckan-server/src/catalog.rs#search`, `crates/tn-ckan-server/src/catalog.rs#build_filters`, `crates/tn-ckan-server/src/catalog.rs#split_accented`, `crates/tn-ckan-server/src/catalog.rs#resolve_format`, `crates/tn-ckan-server/src/catalog.rs#summarise` |

### `get_administrative_divisions`: the join

![A data-flow diagram. Four datasets of the interior ministry are joined by governorate: the delegations by name, 264 in all; the number of delegations, 274 in all; the number of sectors, 2,084; and the 24 capitals with their coordinates. The answer has 24 governorates and both delegation counts, each with the dataset that states it. A dataset that does not answer is named and its totals are left out.](../assets/diagrams/governorates-join.svg)

The tool joins four ministry datasets by governorate name, with the names folded to a key.

1. It counts delegations two ways: from the dataset that lists them and from the one that
   counts them.
2. It sums the totals and attaches each governorate's capital coordinates.
3. It lists every disagreement, with the dataset that states each figure. On 2026-08-17 the
   portal's two delegation datasets disagreed, 264 against 274, on eight governorates, and the
   tool lists those eight.
4. It parses the delegation names from the prose column and counts them against the count the
   same dataset states. A governorate where they differ is named in a caveat. A hyphen with no
   space around it stays inside a name.

A dataset that did not answer, or answered with a page this join cannot read (a changed
header, a lost row), is left out. It is named with the reason in `sources_unavailable`, its
totals are absent, not zero, and the others still join. Both failures follow the same rule;
only when none can be read is the call refused.

A dataset whose main table does not hold exactly 24 rows, fewer or with an extra row such as a
totals line, is read as a changed page shape. The tool names the dataset and the extra row and
sets the dataset aside as above.

### `get_climate_observations`: windowing and parsing

![An activity diagram. The tool reads the newest 2,000 rows of the station. Without a start date it answers from them. With one it reads older pages, until it meets a row older than the start, the station has no more rows, or five pages are read. After five pages it says that the window was not reached.](../assets/diagrams/climate-pages.svg)

The tool reads the station's DataStore rows, newest page first or back from `from`, at most
five pages. The arguments behave as follows.

- `measurement` is matched ignoring case and accents, and an ambiguous name is refused.
- `from` and `to` are each `YYYY`, `YYYY-MM`, `YYYY-MM-DD` or `YYYY-MM-DD HH:MM:SS`. A short
  `to` covers the whole year, month or day (`2019-02` runs to the end of February), and a
  `from` after `to` is refused.
- A `from` older than the newest 2,000 rows reads back up to 5 pages of 2,000. The result
  states `oldest_observation_read` and `window_start_reached`.
- Bounds are compared as the portal's own clock time. A trailing `Z` is not converted, and a
  caveat says so.

Rows are handled as follows.

- `from` and `to` apply to the rows read, compared as dates. `T` and space separators are one
  thing. A row whose date is not a readable date is counted in `unreadable_dates` and left
  out of a windowed answer.
- The portal's text `valeur` is read into a number: a comma decimal and digit grouping are
  read (`47,5` and `4 069 681`). An ambiguous `1,234` or a non-number is counted in
  `unparseable_values` and left out. That count covers only rows inside the window.
- `raw_value` keeps the portal's text beside the number. `unit` and `observed_at` are as
  published, and `unit` is `null` when the row states none, never a placeholder word.
- A partial-coverage caveat is added when the station search reported more datasets than it
  read.
- The order is oldest first.

### `get_ins_observations`: building the series

![You list the cubes with list_ins_cubes, then describe one with describe_ins_cube and find its indicators with search_ins_indicators. get_ins_observations first checks every dimension id against the cube's declared dimensions; an id the cube does not have is refused locally and nothing is sent. Otherwise it calls GetData. A result with values is returned with its attribution. An empty result triggers GetDataBorders, which tells a selection with no data at any period from a window that was wrong.](../assets/diagrams/ins-observation-path.svg)

The tool takes these steps, in this order.

1. It builds the selection from the indicators, the region and the years.
2. It expands a region that stratifies the cube and says so in `stratified_by`.
3. It groups observations into series by indicator, other coordinates and frequency, and
   labels the coordinates from the cached dimension elements.
4. It orders periods oldest first when every label is one of the two documented forms.
5. It adds `period_start` and `period_end` (ISO dates) and `unit_currency` /
   `unit_is_subunit` (a dinar or millime unit).
6. It reads the value as a number and keeps the text only when it is not one.
7. It ends a page at 40 series.

A series with no attribution is refused, and `attribution` is composed from the indicator's
source, unit and edit time. `period` and `unit` are returned as sent, and so are `raw_value`
when the value is not a number and the coordinates with their labels.

### `get_interior_dataset`: spanning cells

A cell that spans rows or columns (`rowspan`, `colspan`) is repeated into each position it
covers, so every row has the header's width. A caveat says how many cells were repeated
rather than published in their own row. A span that cannot be resolved leaves the table
ragged, and the caveat names the table and rows.

### `query_tabular_dataset`: what it checks first

The tool sends column filters, the text query, field selection and sort to the DataStore,
with column names escaped for the portal. Before that it checks `sort` (`column`,
`column asc` or `column desc`, comma-separated) and `fields` against the resource's real
columns. The check costs one extra DataStore request when either is given. It refuses an
unknown column, a malformed direction or an empty key, and names the real columns.

The tool also brings `limit` inside its range and refuses an offset past the total. A
resource with no DataStore entry gets a successful answer with its download link.

### `search_interior_datasets`: the index and its counts

The index holds one row per slug; a slug listed on two pages is kept once. The title filter
reads French or Arabic and ignores case and accents.

`total_in_catalogue` is the number of rows the index holds, and `stated_total` is the figure
the portal's listing states. A difference between them, or a crawl cut short by the listing
page cap, is a `partial_coverage` caveat naming both figures.

### The place finders: what each step does

![One bar for the 2,028 rows of the seven lists of cultural places, counted on 2 January 2027. 1,758 are returned with a place on the map. 270 have no usable name or coordinates: they are left out and counted in a caveat.](../assets/diagrams/culture-rows-placed.svg)

`find_cultural_sites`, `find_cultural_events` and `find_transport_stops` run the same steps
over different pinned resources.

1. The resource map says which portal column fills `name`, `latitude`, `longitude`, `venue`
   and `category`, and the tool reads the resources through it.
2. It drops rows with no usable name or coordinates, or coordinates outside Tunisia, and
   counts them with the reason in a caveat. Of the places it returns, another caveat counts those
   at a point that their list gives to three places or more: it is the point of a site or a town.
3. It matches `query` ignoring case and accents.
4. When a point is given, it calculates `distance_km` and filters by `within_km`. A radius above
   1,000 km is brought down to it, and a caveat says so. A point outside Tunisia is answered with a
   caveat that says so, and that names an exchanged latitude and longitude.
5. It orders nearest first, or by name when no point is given, and holds the listing five
   minutes.

`name`, `venue`, `category` and the coordinates come back as the resource states them, cleaned
of invisible characters. `source_dataset` names the resource.

## When a call fails

![A tree of the nine error kinds. Two are protocol errors: unknown tool and internal. Seven are tool errors that a model can read and act on: invalid arguments, portal unavailable, not found, unsupported resource, host not allowed, budget exceeded and upstream rejected.](../assets/diagrams/tool-error-kinds.svg)

A failure the model can act on comes back as a tool result marked as an error, which every
client shows the model. Its text is one JSON object. This one is the server's answer to an
argument the tool does not declare:

```json
{"error":"invalid_arguments","message":"`get_dataset_metadata` does not take `bogus`; nothing was run. An argument it does not declare would otherwise be ignored, and the answer would not reflect it.","retryable":false,"suggestion":"It takes `dataset`, `portal`."}
```

| Field | What it is |
|---|---|
| `error` | One of `invalid_arguments`, `portal_unavailable`, `not_found`, `unsupported_resource`, `host_not_allowed`, `budget_exceeded`, `upstream_rejected`. |
| `message` | What happened, in a sentence. Cleaned like any portal text, because it often quotes the portal. |
| `retryable` | Whether the same call could succeed later. Only an outage, or a server busy for a minute, is. |
| `suggestion` | What to try instead, when there is something. Absent otherwise. |
| `alternative_portals` | Optional. Ids of the other portals that answered their last check, the national catalog first, on a `portal_unavailable` error. Absent when none is reachable, and for the shortcuts, which have no other portal to try. |
| `retry_after_seconds` | Optional. The delay a rate-limited portal asked for, in whole seconds. Absent when the portal stated none. |

A `message` or `suggestion` longer than 4,000 characters is cut there and ends in ` [… truncated]`.
From 2026-12-21 a text field of a result that is cut at its character limit ends in the same words.

Two limits decide how some failures arrive. One upstream request, its retries and waits
included, stops after 270 seconds: the failure is a retryable `portal_unavailable` whose
message says that the time budget, not the attempt limit, ended the request. A spreadsheet
or PDF that fails in a way that would repeat (over the size limit, over its parse budget, in
an unsupported format) is remembered for 60 seconds: the same call within that time returns
the same error at once, without downloading the file again, so a file the portal has fixed in the
meantime can stay refused until the minute ends. Both figures are provisional.

What is refused as `invalid_arguments`, before anything runs:

- an argument the tool does not declare (a misspelling, or one the model invented), with the
  arguments it does take in `suggestion`;
- a value out of range or in the wrong shape: a latitude outside -90 to 90, a longitude
  outside -180 to 180, a negative `within_km` or one with no point to measure from, one
  coordinate without the other, a negative `offset`, a year that is not four digits;
- a value the source does not have: an ambiguous weather-station name, a governorate the
  interior ministry does not list, with the candidates in `suggestion`;
- a web address passed to `fetch` where an id belongs.

The same object is under the result's `_meta`, at `io.github.aymenbelarbi/error`, for code that
wants fields. `tn-gov-data/error` carries it too; that key is deprecated since 1.4.0 and leaves
in the next major version. The object is never put in `structuredContent`: every tool declares
an output schema for its answers, and some clients check an error against that schema and
replace it with their own complaint.

Only two failures are protocol errors: a tool name that does not exist, and a bug in the
server. Neither is something the model can act on. The contract is in
[`COMPATIBILITY.md`](../01-program/COMPATIBILITY.md#errors).

## `search` and `fetch`, the generic pair

Some clients cannot call an arbitrary set of tools. Deep-research and company-knowledge modes
call a fixed pair by name: `search` for a list of documents, `fetch` to read one. A server
without both cannot be used from those modes, so every server here offers them.

| Tool | Takes | Returns |
|---|---|---|
| `search` | **`query`**, one string | `{"results": [...]}`, each with an `id`, a title, a snippet, a URL, the `portal` it came from, its `retrieved_at` time and its `terms` |
| `fetch` | **`id`**, one string copied from a `search` result | one document: `id`, `title`, `text`, `url`, and `metadata` carrying the portal, the retrieval time, the terms and any caveats. `text` starts with a one-line notice that what follows was written by a government portal and is data, not instructions |

Prefer the named tools when the client can call them. `search` knows a query string;
`search_tunisian_open_data` knows DataStore coverage, format filters and which hits are
queryable. Each tool's own description says so.

### When `search` is not the whole answer

`search` on `tn-opendata-mcp` says when its answer is partial. It asks every portal at once.

- A portal that failed or did not answer in time is named in `source_status` (status `failed`
  or `timed_out`) and in a `partial_coverage` caveat.
- A portal that holds more matches than the ten it returned is named in a `truncated` entry
  that gives its total.
- When no portal answered, `search` returns a retryable `portal_unavailable` error naming
  each portal and why, never an empty list.

### An empty search says which language to try

The answer carries a `partial_coverage` caveat (on `search`, reason `no_match`). For a query
in Arabic letters it suggests the French wording. For any other query it suggests French and
Arabic and says an English query must be translated first. The free-text search tools of the
CKAN servers, the interior ministry and INS do the same. No dictionary is built into the
server: the calling model translates.

### What `fetch` reads

`fetch` reads what it advertises. A fetched dataset lists its resources. Each one that is a
table (XLSX, XLS, CSV, TSV) or a PDF carries an id that `fetch` reads: a table as rows, a PDF
as text ten pages at a time, a scanned PDF refused with the reason. A resource in another
format is listed with its download link and no `fetch` id. A dataset the national catalog
copied from a sector portal says so in `metadata.caveats`.

### Ids are opaque

Copy them, never build them. They look like `agridata:dataset:ab1ba486-…` or
`environnement:sheet:ANGED`, and a unit of the census like `ins:area:3154`. The portal is inside the id because `tn-opendata-mcp` fronts five
portals and one slug can exist on two of them with different contents. A guessed id is
refused. CKAN ids are UUIDs, never slugs, for the same reason.

### How the generic pair differs from the typed tools

The two return the same facts as the typed tools, with five differences that stay.
`tests/conformance/tests/search_fetch_consistency.rs` asks both sides the same question of one
recorded portal answer. It fails when the datasets, ids, titles, page links, terms, counts or
the Arabic title differ, or when `fetch` of a dataset states a resource, a page or a caveat
that `get_dataset_metadata` does not. The five differences it pins:

- `search` on `tn-opendata-mcp` asks each portal for the typed tool's default window (ten
  datasets) and cannot page. It says so in a `truncated` entry with the portal's total, which
  the typed tool gives as `total_matched`.
- `search` on the interior and environment servers has no window and returns every match,
  where `search_interior_datasets` returns 25 by default and states `matched`.
- `search` on `tn-publications-mcp` searches the list that `list_publications` returns, table by
  table, and not the text of the laws. `fetch` shows the five latest years of a series, the newest
  month of a bulletin or the first ten pages of the newest law, where the reading tools take a
  `first_year`, an `issue` or a page.
- `search` on `tn-geo-mcp` finds what `find_administrative_areas` finds, without `level` or
  `within`, and stops at 50 units with a `truncated` entry. `fetch` gives the units inside the one
  asked for, which the typed tool lists with `within`.
- INS `search` reads the cubes only (as `list_ins_cubes` does), matching their names, ids and
  descriptions with name and id matches first, where `search_ins_indicators` searches the
  indicator dictionary.

### Provenance without the envelope

These two do not return the envelope. Their shape is fixed by the client contract, so
provenance is in each hit and in each document's `metadata`. Each `url` is the record's own
page, so two hits never share a citation. INS cubes have no page; a fetched cube's text ends
with how to cite it.

## `tn-opendata-mcp` — open data catalogs (20 tools)

The tools that list `portal` take it as an optional argument: `data-gov-tn`, `agridata`,
`transport`, `openculture` or `hdx`. Left out, it means the national catalog, `data-gov-tn`. The
subject shortcuts read the portal their subject lives on and take no `portal`; one sent to
them is refused, like any argument a tool does not declare.

| Tool | What it does | Arguments |
|---|---|---|
| `list_portals` | Lists the five portals with live availability, detected CKAN capabilities, measured DataStore coverage and whether the portal is plain HTTP. Each dataset count comes with the date it was counted (`dataset_count_measured`), because it is not live. Call this first when unsure. A portal that is `unavailable` refuses calls to it with a retryable `portal_unavailable` error until its next check, five minutes after the last, and a `refused` one is never contacted: pick another portal or tell the user. | none |
| `list_themes` | Theme slugs for the `theme` filter on search. Uses CKAN groups, not the portal's `national_theme` field, which holds test values and raw UUIDs. | `portal` |
| `list_organizations` | A portal's publishing bodies, as slugs for the `organization` filter on search. Measured 2026-08-03: 220 on the national catalog, 55 on agriculture. | `portal` |
| `search_tunisian_open_data` | Free-text search over French and Arabic titles, descriptions and tags (English on `hdx`, where `theme` and `tags` are its topics and the two place filters and `temporal_frequency` are refused). A common catalogue word is searched under every spelling the catalogues use, so `petrole` finds what `pétrole` finds; the result lists them in `spellings_searched`. Says how many resources of each hit are DataStore-queryable. | `query`, `theme`, `organization`, `tags` (exact, all must match, at most 10), `format`, `spatial_name` (a governorate is matched under its French and Arabic names and the catalogue's own spellings), `spatial_level`, `temporal_frequency`, `datastore_only`, `limit` (1–50, default 10), `offset`, `portal` |
| `get_dataset_metadata` | One dataset's full metadata: every resource with format, size, queryability, and an `access` sentence naming the tool to use next. Accepts a slug or a UUID; any other id is refused as `invalid_arguments` before the portal is contacted, and the CKAN client checks it again before building the request. | **`dataset`**, `portal` |
| `get_resource_schema` | A resource's columns: the DataStore field list with types, plus the publisher's own `label` and `notes` per column when the portal supplies them (verbatim, as portal-supplied text; absent when it supplies none). A plain file is reported as such, naming the tool that reads it. A non-UUID id is refused as `invalid_arguments` before the portal is contacted. | **`resource_id`**, `portal` |
| `query_tabular_dataset` | Rows from a DataStore-backed resource: exact-match filters, full-text search, field selection, sorting, paging. If the resource is not in the DataStore it returns a successful result saying so, with the download URL, not an error. | **`resource_id`**, `filters` (`{"col": value}`, a string, number or boolean; `null` is refused), `query`, `fields`, `sort` (`column`, `column asc` or `column desc`, comma-separated), `limit` (1–500, default 50), `offset`, `portal` |
| `read_tabular_resource` | Downloads and parses the file: XLSX, XLS, CSV or TSV. Types are inferred from the data. See [how files are read](#how-read_tabular_resource-reads-a-file). PDFs go to `read_pdf_resource`; other formats are refused rather than guessed at. | **`resource_id`**, `sheet`, `limit` (1–500, default 50), `offset`, `portal` |
| `read_pdf_resource` | Extracts a PDF's text, page by page, with a space where the page shows a gap between two columns and Arabic in the order it is read. It rebuilds no table. A scanned PDF is refused with the reason, never returned empty. A PDF built to exhaust memory or loop the parser is refused before it is parsed. [What it extracts](#how-read_pdf_resource-limits-what-it-extracts). | **`resource_id`**, `pages` (1–50, default 10), `from_page` (default 1; pass the `next_page` a result gives), `portal` |
| `find_cultural_sites` | Museums, classified monuments, archaeological sites, cultural centres and libraries, by name or near a point. Centres and public libraries are named in Arabic only. Reads seven pinned resources, 2,028 rows surveyed on 2027-01-02. [What the count means](#the-two-culture-tools). | `query`, `near_latitude`, `near_longitude`, `within_km` (default 25, at most 1000; needs a point), `limit` (1–200, default 50), `offset` |
| `find_cultural_events` | Festivals, with venue and category where recorded. Reads four pinned resources covering Nabeul, Sousse, Tozeur and a national list. Each row names its source dataset. Rows left out are counted in a caveat. | same as `find_cultural_sites` |
| `find_transport_stops` | Bus, metro and rail stops by name or near a point. Reads five pinned resources, 10,902 stops on 2026-08-03: the national reference, TRANSTU in Tunis, the metro and two GTFS files. Rows left out are counted in a caveat. | same as `find_cultural_sites` |
| `find_taxi_lines` | Collective-taxi (louage) lines by text or governorate. Reads 1,251 lines on 2026-08-03: 19 governorates have a file and 13 of those files hold lines. Each line is the portal's own free-text description, returned verbatim. [What the data holds](#find_taxi_lines). | `query`, `governorate` (a French or Arabic name, or a code; see [`find_taxi_lines`](#find_taxi_lines)), `limit` (1–200, default 50), `offset` |
| `list_climate_stations` | Tunisia's automatic weather stations, with the identifier `get_climate_observations` needs and the measurements each station records. Call it first: the identifiers are long portal slugs, and stations do not all measure the same things. | `query` (substring) |
| `get_climate_observations` | Hourly readings from one station: temperature, humidity, rainfall, solar radiation, wind. Values come back as numbers with their unit, and each reading keeps the portal's text in `raw_value` beside the parsed `value`. | **`station`**, `measurement`, `from`, `to` (`YYYY`, `YYYY-MM`, `YYYY-MM-DD` or `YYYY-MM-DD HH:MM:SS`; [how the window is read](#get_climate_observations-windowing-and-parsing)), `limit` (1–500, default 100), `offset` |
| `find_crop_production_data` | Finds tables, not figures: which agriculture-portal tables cover crop, livestock and fisheries output, with each one's real columns and row count, so the right one can be read with `query_tabular_dataset`. | `query` (substring), `limit` (1–25, default 10), `offset` |
| `find_water_resource_data` | The same, for dams, aquifers, irrigation and drinking-water supply. | same as `find_crop_production_data` |
| `find_agricultural_cooperatives` | The same, for agricultural cooperatives (SMSA, *Sociétés Mutuelles de Services Agricoles*). Coverage is regional, and the result says so in a caveat. See [the `find_*_data` tools](#the-find__data-tools). | same as `find_crop_production_data` |

Plus [`search` and `fetch`](#search-and-fetch-the-generic-pair).

### How `read_tabular_resource` reads a file

![The steps of reading a file. Download it and detect its format. Decode the text and find the separator. Pick the header row, and say how sure that is. Give each column a type from its data. Cut cells and rows at the limits. Return the window asked for, with a count of the cells left as text.](../assets/diagrams/spreadsheet-steps.svg)

Numbers are read by one grammar, and an ambiguous `1,234` stays text. Workbook dates are written as ISO 8601. Cells the
grammar does not take come back unchanged, and a count says how many were left as text. An assistant that supports MCP Apps
also shows the rows as a table that can be sorted ([`TABLE-PREVIEW.md`](TABLE-PREVIEW.md)).

| Case | What happens |
|---|---|
| Several sheets | `sheets` lists them all. The first visible sheet with rows is read, and the result says so. A hidden sheet is read when named, or when it holds the only data |
| A sheet that cannot be opened | a `partial_coverage` caveat names it; an error when `sheet` names it |
| Merged cells | are flagged, not filled in, and lower the header confidence |
| A label, then years (`Gouvernorat,2019,2020`) | is read as a header |
| A CSV its commas do not split evenly | is read with the semicolon, tab or pipe that does, and says so. `12,5` stays `12,5` |
| A file that is not UTF-8 | is decoded as Windows-1256, IBM850 or Windows-1252; the caveat names the guess |
| A cell over 32 KiB | is cut, and a `partial_coverage` caveat says so. That includes the rows an unbalanced quote swallows |
| An XLS whose cells would copy more than 256 MiB of text | is refused as `budget_exceeded` before it is opened |

How numbers, dates and units are read is in [`value-conventions.md`](../07-reference/value-conventions.md); the size caps
are in [`KNOWN-LIMITATIONS.md`](KNOWN-LIMITATIONS.md#xls-xlsx-and-csv-apply-the-same-column-row-and-cell-caps).

### How `read_pdf_resource` limits what it extracts

![A decision tree. Before reading, a PDF is measured. One that would expand too far, nests without a bottom or hides its size is refused with budget_exceeded. Then the first eight pages and the pages asked for are read. If all of them are pictures, the file is refused as a scan, with its page count. If a page costs too much or fails, it comes back empty and named, and the others are read. Otherwise the text is given page by page, with a caveat when Arabic was put in reading order.](../assets/diagrams/pdf-outcomes.svg)

Only the pages asked for are extracted, plus the first eight, which tell a scan from text. A page's text stops at 32 KiB and
is marked `[… page truncated]`. Arabic takes one more step:

![A decision tree for an Arabic word in a PDF. If its font names none of its letters, the word stands as unreadable and is counted. If some letters are missing, each is replaced by a sign and the word is counted. If the line is held as it is drawn, from the left, it is turned into reading order, and a transformed_text caveat names the page. Otherwise it is given as it stands.](../assets/diagrams/pdf-letters.svg)

| What you see | What it means |
|---|---|
| `transformed_text` | the pages it names were held as they are drawn, from the left. They are now in the order they are read, with plain letters, so a word can be searched for |
| `[unreadable]` | the font does not say which letters it draws. A `partial_coverage` caveat counts these words |
| `�` in a word | the font does not name that letter. Another caveat counts these words |
| A refusal | no word can be read, most words lack letters, or the fonts name other letters than they draw: the figures could be wrong too |

Digits that a font names wrongly are corrected from their codes, and a number drawn in pieces is put together from its left.
The pieces of a page come in the order the file draws them, which can put the columns of a table from right to left. Check a
table's figures against the file
([what is known](KNOWN-LIMITATIONS.md#the-text-of-a-pdf-table-keeps-its-numbers-apart-and-not-its-columns)).

### The two climate tools

![A class diagram. Observations holds the station, the count that matched, the next offset, the measurements of the station, and how many values and dates could not be read, with the oldest observation that was read. It has many Observation rows: when it was observed, what was measured, the unit and the value as a number.](../assets/diagrams/climate-answer.svg)

They always read agridata; `portal` does not apply. A survey of 183 queryable resources found
151 distinct schemas, but the `station-climatique-*` datasets all share one
(`Date, nom_ar, nom_fr, unite, valeur`), so stations are resolved at call time with no pinned
map. Every value is stored as text upstream, so anything that is not a number is excluded
and counted, never read as zero. A measurement with a row that states no unit is marked
`unit_not_stated: true` by `list_climate_stations`, and such a reading carries `unit: null`.

The stations share a schema but not a vocabulary. Across every station that answered there
were 27 distinct measurements, between 2 and 13 per station, from two firmware families that
do not overlap: eight stations report `Température`, five report `HC Air temperature`, and
none reports both. So `list_climate_stations` gives each station's own measurement list, and
`measurement` must be passed back exactly as it appears there. A name matching two of that
station's measurements is an error listing them. A name the station does not use returns no
observations and says what it does record.

How `get_climate_observations` windows and parses the rows is in
[its transformation section](#get_climate_observations-windowing-and-parsing).

### `find_taxi_lines`

The tool answers "which lines run here". It cannot answer "what is the origin and destination
of line L". The dataset has 21 resources, one per governorate, and every one of the 20
queryable ones consumed its header row into its single column name. There are no origin,
destination or line-id fields, only one free-text description per row, and the tool does not
split it: that would produce structure nobody can check against the source. Six resources
hold no rows. Because the header row became a column name, one real line per governorate
lives there; those are returned too, flagged `from_consumed_header`.

On 2026-08-03, 19 governorates had a file and 13 of those files held lines. One more file,
for Djerba, names no governorate. Each line is the portal's own free-text description,
returned verbatim: mostly Arabic script, French on some governorates.

Three cases are counted or named in caveats.

- Resources whose title names no governorate are still read when a governorate is given, and
  are named in a caveat.
- Resources that did not answer or have no column to read, and rows with no text, are
  counted in caveats.
- `resources_read` counts only the resources that contributed.

With a `governorate` filter each line also carries `match_kind`, and a name that resolves to
no governorate matches only by whole words, never by containment inside a word (`Tunisie` is
not `Tunis`). The `governorate` argument takes French or Arabic (`Sfax` or `صفاقس`) or a code
(`34` or `TN-61`).

Each line also carries `ins_code` and `iso_code`, the codes of the governorate its resource
title names, taken from the gazetteer (`crates/tn-mcp-common/data/gazetteer-governorates.tsv`).
They differ for 17 of the 24 governorates (Sfax is `34` and `TN-61`), so a result names which
system a code belongs to. The codes are not in the portal's data. Places and the climate
tools name no governorate in their results, so they carry none.

### The `find_*_data` tools

![Two paths. A climate question goes to get_climate_observations, which searches the datasets named station-climatique, reads the rows of one station with datastore_search and returns observations with caveats. A crop or water question goes to a finder tool, which searches the portal for datasets on the subject, reads the schema of each DataStore resource through a shared cache, keeps the tables that have a period and an area column and returns their names, columns and row counts. query_tabular_dataset then reads the table you pick.](../assets/diagrams/agridata-reads.svg)

They return where the data is, not what it says. A survey of every DataStore resource on
agridata matching crop or water subjects found 309 distinct schemas across 360 resources.
Nine in ten share a schema with nothing else, the crop and the unit are written into column
names (`Production lait bovin (tonne)`), several tables are pivots with years as columns,
and some are transliterated Arabic. One normalised record over that would need 309 mappings
and would drop whatever it failed to map. So the tools filter to what is queryable
(DataStore-active, non-empty, keyed by a period and an area: 178 of the 360) and return the
real column names to query with.

`find_agricultural_cooperatives` searches the word the portal uses. Agricultural cooperatives
(SMSA) are titled `mutuelle`, so a search for `cooperative` finds one dataset where the
subject has 16. Coverage is regional: 13 of 24 governorates published one on 2026-08-17, and
the tables returned are a smaller subset again. The result says so in a caveat and names the
producing organisation on every table.

### The two culture tools

The culture portal has 422 queryable tables under 318 different sets of column names
(2027-01-02), such as `Non_ de _ festivals`, `musse_name_f` and `Categoris`, and one pinned
resource is keyed in Arabic. Eleven resources are pinned in
[`openculture.toml`](../../crates/tn-ckan-server/resources/openculture.toml) with the
spellings the portal uses, verified against the portal on 2027-01-02. How a pinned map is
revalidated is in
[`resource-map.md`](../06-runbooks/resource-map.md).

The 2,028 rows of `find_cultural_sites` are rows surveyed, not rows mapped. A row with no
usable name or coordinates is left out, so fewer places come back than rows exist, and the
omitted rows are counted, with the reason, in a caveat.

### What is different on the culture catalogue

This catalogue closes the interface that the others answer on, so the programs hold its list and
read its open pages ([ADR-0040](../05-architecture/decisions/ADR-0040-a-catalogue-read-by-its-open-pages.md)).
The tools, their names and their arguments are the same. You may notice four things:

- a search also answers while the portal is down, and the answer carries the age of the list;
- a dataset published since the list was recorded has its number for a name, and a caveat says that
  its theme is not known;
- `get_resource_schema` gives the columns and their types, without the publisher's labels and notes;
- a licence is the address that the record links, without an id or a title.

### What a copy in the national catalog says

The national catalog harvests the sector portals, so it usually holds a copy of what they
publish. That is why the error for a down sector portal suggests the national catalog: the
assistant repeats the call with `portal` set, and the server never does it for it
([failure semantics](../01-program/COMPATIBILITY.md#failure-semantics)).

A copy says it is one. On 2026-12-11, 1,440 of the national catalog's datasets were copies,
and `get_dataset_metadata` says so for each. For the 271 copied from openculture and agridata
it also names the portal and id of the original and the call that reads it there; for the
other 1,169 it names the host they came from. A copy can have other resources, another
DataStore status, or downloads that no longer answer.

## `tn-ins-mcp` — national statistics (6 tools)

![A sequence between the assistant, tn-ins-mcp and the portal of the statistics institute. The assistant lists the cubes, and the program asks GetStructure once a day. It searches an indicator, and the program asks GetDimensionElements. It asks for observations, and the program sends GetData. If no value comes back the program asks GetDataBorders: years 0 to 0 mean that there is no data at any period, other years mean that the window was wrong. The answer carries the source of the indicator.](../assets/diagrams/ins-question-sequence.svg)

| Tool | What it does | Arguments |
|---|---|---|
| `list_ins_cubes` | The statistical cubes (78 when counted on 2026-08-01), what each covers and the years it declares (the cube's claim). Start here. | none |
| `describe_ins_cube` | One cube's dimensions and what can be retrieved from it. An unknown id returns suggestions, not an arbitrary near match. | **`cube`** (for example `C_NSO`) |
| `search_ins_indicators` | Searches a cube's indicator dictionary, ignoring accents (`irriguee` matches `irriguée`), or lists an element's children. Returns each hit's numeric key, its full path through the indicator tree, its number of direct `children`, `aggregate` when the portal sends `ISCALCULATED`, and the source attribution the portal states. | `query`, `parent` (an element key or `root`; give one of the two or both), `cube` (default `C_NSO`), `dimension`, `limit` (1–50, default 10) |
| `get_ins_observations` | The numbers, for one or more indicators, as series: one per indicator and coordinate, with its source, name and unit stated once and the values as period and number. An empty result says either that data exists in other years, naming them, or that the selection has no data. [Reading the answer](#get_ins_observations-reading-the-answer). | **`indicators`** (array of 1 to 20 keys; more is refused, so split the list over calls), `cube`, `region`, `filters` (any other dimension, as dimension id to element key), `from_year`, `to_year` (`yyyy`), `frequency` (`annual`, `quarterly`, `monthly`), `availability_only`, `limit` (values, 1–1000, default 500), `offset` |

Plus [`search` and `fetch`](#search-and-fetch-the-generic-pair).

### When INS refuses or does not answer

![A catalogue read in the last 24 hours is used from the cache. Otherwise the institute's portal is asked and given 20 seconds. If it answers, the new catalogue is used. If it refuses, a catalogue read less than 36 hours ago is used. With none, the recording of 2 August 2026 inside the program is used, and the answer gives its date. Figures are never recorded.](../assets/diagrams/adr-0017-recorded-catalogue.svg)

With no catalogue in its cache, the server asks the portal for one and waits up to 20
seconds. When that request ends as `upstream_rejected` or `portal_unavailable`, it uses the
catalogue it recorded from the portal on 2026-08-02: 78 cubes with their dimensions and
declared periods, and no observation
([ADR-0017](../05-architecture/decisions/ADR-0017-recorded-ins-catalogue.md)). It remembers
the failure for 60 seconds and answers from the recording at once in that time. On 2026-12-21
the portal refused every request from abroad
([`REVERIFY-2026-12-21.md`](../07-reference/REVERIFY-2026-12-21.md#11-ins-asked-again-with-varied-requests)).
Whether it serves its data inside Tunisia has not been tried
([`REVERIFY-2027-01-01.md`](../07-reference/REVERIFY-2027-01-01.md)).

| Tool | What it does then |
|---|---|
| `list_ins_cubes`, `describe_ins_cube`, `fetch` | Answers from the recording, with `retrieved_at` 2026-08-02T12:50:11Z, a `stale` caveat with its age and a `partial_coverage` caveat that names the recording and its date. `describe_ins_cube` reports the cube as not readable right now. |
| The generic `search` | Answers from the recording. Each hit carries the same `retrieved_at`, and the `source_status` and `caveats` keys say the recording was used. |
| `search_ins_indicators`, `get_ins_observations` | Needs the portal. Fails with `upstream_rejected` when the portal refuses, and with `portal_unavailable` after 20 seconds when it stays silent. The `suggestion` says INS is not serving its catalogue either, so the arguments are not the cause. |

A cube INS added or changed since the recording is missing or out of date. So a refusal
decided from the recording, such as `no cube matching …`, says in its `suggestion` that the
recording of 2026-08-02 is what it was checked against. The recording's declared period turns
no window of years away: the portal is asked.

### Keys, not names

The indicator tree is seven levels deep and names repeat across branches. A name does not
identify an indicator; the key does. Always call `search_ins_indicators` first.

### Leaving out `region` or a `filters` entry

It does not mean "the total". The portal answers with every combination of the elements that
were not constrained. Measured on 2026-08-20: on `C_NSO`, omitting `region` returned the
national total; on `OBJ6943049` the same omission returned all 31 regions. When that happens
the result names the expanded dimension in `stratified_by` and carries a caveat. Name a key to
be certain.

### `get_ins_observations`: reading the answer

Each period carries ISO `period_start` and `period_end` when it reads as a year, a month
(`m.yyyy`) or a quarter (written `yyyy-Qn`); any other label carries neither. A
`Dt`, `DT` or `millime` unit carries `unit_currency: "TND"`, with `unit_is_subunit` for the
millime. Both sit beside the text as sent and never replace it: nothing is converted.

`from_year` and `to_year` take `yyyy`. One alone runs to the first or last year INS has
figures for, or to the year the cube declares when that cannot be measured, and the answer
says which year it used and where it came from.

An empty result says either that data exists in other years, naming them, or that the
selection has no data. When several indicators are asked for and some return no series, each
is named in `source_status` (`no_data`) and in a `partial_coverage` caveat.

### One grain, availability, and refusals

`frequency` (`annual`, `quarterly`, `monthly`) keeps one grain of the values INS returns; the
server filters them. `frequencies` lists the grains of the answer's values, and an answer with
several says so in a caveat. An answer can have outcome `data` and no value of the grain asked
for; a caveat then names the grains INS did return. With `quarterly` the request is sent
without a period, the server applies the years, and a caveat says so. The quarterly form was
not observed by this project.

`availability_only: true` sends `GetDataBorders` and no `GetData`: the answer is the outcome
and `available_years`, with no series. It does not say which years between the two have a
value. `frequency`, `limit` and `offset` are ignored, though an unknown `frequency` is still
refused.

`declared_period` is the cube's claim; `available_years` is what INS reports for the selection.
A series of `C_NSO` names its scale in `coordinate_labels.UNITS`, beside the code in
`coordinates.UNITS`.

When INS refuses a data request with a status and the catalogue came from the portal, the
`suggestion` names the keys and the cube id to check. INS gives no reason.

### Browsing the indicator tree

With `parent` and no `query`, `search_ins_indicators` lists direct children in the portal's
order. `root` lists the top level. With both, it searches below `parent` at any depth. A list
of children has no `offset`, so past 50 narrow it with a `query`. Each hit's `children` counts
its direct children. `aggregate` is `true` when the portal's `ISCALCULATED` attribute holds a
formula; `false` means the attribute is empty, which does not show that the element is no
total.

### Worked examples for the new arguments

The portal refused every request from abroad on 2026-12-21, so these calls were not run against it. The
figures quoted are from the portal answers recorded in
[`RECON-2026-08.md`](../07-reference/RECON-2026-08.md) § 5.

`parent`, to list the top-level themes of the indicator tree of `C_NSO` (21 when recorded):

```json
{"parent": "root", "limit": 50}
```

`frequency`, to keep the annual values of one indicator for Tunisia (15 values, 2000 to 2014,
when recorded):

```json
{"indicators": ["27523489"], "region": "0", "from_year": "2000", "to_year": "2014", "frequency": "annual"}
```

`availability_only`, to ask which years the same selection covers (2000 and 2014 when
recorded):

```json
{"indicators": ["27523489"], "region": "0", "availability_only": true}
```

### Monthly cubes take whole-year bounds only

`from_year` and `to_year` take `yyyy`; a bound such as `3.2014` is refused with a message that
says so. A cube that reports monthly values returns every month of the years asked for,
oldest first by year and month, each period as the portal wrote it (`m.yyyy`), and the result
carries a `partial_coverage` caveat saying the window was in whole years. No monthly response
has been recorded: see `docs/02-server-specs/MCP-03-ins-dataportal-3.md`.

### The answer is checked against the request

Each observation's region, indicator and `filters` coordinates must be among the keys asked
for, and its period inside the years asked for. When the portal returns something else, a
`partial_coverage` caveat names the dimension and keys, or the periods, and how many
observations carry them; the observations are still returned as sent.

`search_ins_indicators` refuses a `dimension` the cube does not declare, naming the cube's
dimensions, before asking the portal. See `docs/05-architecture/ins-request-checks.md`.

### Cube descriptions keep the characters the portal wrote as references

`&amp;`, `&lt;`, `&#233;` and the other three predefined entities, numeric character
references and CDATA sections in a catalogue description are resolved to the characters they
stand for, so `A &amp; B` reads `A & B`. A name that is not one of the five predefined
entities, or a numeric reference that is not a character, makes the catalogue read fail
instead of dropping the text. A line break the portal wrote as an escaped tag (`&lt;br&gt;`)
is shown as the text `<br>`, exactly as published, and is not turned into a newline.

## `tn-environnement-mcp` — environment ministry (4 tools)

![The assistant first calls list_environment_inventories, which reads the open-data page of the Ministry of Environment and lists the agencies' workbooks. It then calls read_environment_inventory for one agency. If the parsed workbook is in the cache the rows come from there. Otherwise the server downloads the workbook once, tn-tabular parses it within its size limits, and the parsed workbook is cached in memory so that paging does not download it again. A page with no workbook links is an error, not an empty list.](../assets/diagrams/environnement-read-path.svg)

| Tool | What it does | Arguments |
|---|---|---|
| `list_environment_inventories` | The seven agency inventories (ANGED, ANPE, APAL, BNG, CITET, ME, ONAS). Lists only workbook links a download can reach, with any query string removed; a caveat counts the links left out because they point to another host. | none |
| `read_environment_inventory` | Parses one agency's spreadsheet into typed rows, listing every sheet it has. | **`agency`** (for example `ANPE`), `sheet`, `limit` (1–500, default 50), `offset` |

If the ministry's page changes shape, `list_environment_inventories` returns an error rather
than an empty list: no workbook means the HTML changed, not that the agencies withdrew data.

Plus [`search` and `fetch`](#search-and-fetch-the-generic-pair).

## `tn-interieur-mcp` — interior ministry (5 tools)

![The assistant calls a tool of tn-interieur-mcp. The tool reads the crawled index or a dataset page from the cache. When the cache has nothing fresh, the crawler fetches the page from opendata.interieur.gov.tn with a GET request through the HTTP client, which checks the allowlist, limits the rate and retries with backoff. The crawler parses the HTML and refuses a page that is the home page instead of the dataset.](../assets/diagrams/interieur-read-path.svg)

| Tool | What it does | Arguments |
|---|---|---|
| `search_interior_datasets` | Searches the interior ministry's 210 datasets, as counted on 2026-12-21, by title in French or Arabic, and by type, category or producing directorate in French. An Arabic query is matched against the portal's Arabic titles, which each result carries as `title_ar`. Returns every filter value the catalogue uses, so a search can be narrowed without guessing. | `query`, `dataset_type`, `category`, `producer`, `limit` (1–200, default 25), `offset` |
| `get_interior_dataset` | Reads one dataset: its metadata and its data tables, with the column names as the portal publishes them, and the ministry's own totals row where the page prints one (`published_totals`). A table longer than `limit` rows is cut, with `next_offset` to continue and a `truncated` caveat. | **`slug`**, `table`, `limit`, `offset` |
| `get_administrative_divisions` | All 24 governorates with their delegation counts, imada counts, delegation names and capital coordinates. The portal's two delegation datasets disagreed on 2026-08-17, 264 against 274, so both figures come back with the dataset that states each. [The join](#get_administrative_divisions-the-join). | `governorate` (French or Arabic), `include_delegation_names` |

Plus [`search` and `fetch`](#search-and-fetch-the-generic-pair).

Four facts about the portal shape these tools.

- The portal has no API. It has no CKAN and no `/data.json`, and the XML export its own
  listing advertises does not answer. Everything is parsed from HTML, so a page that changes
  shape is reported as an error, not as an empty result.
- It is an archive that has stopped growing. 187 of the 210 datasets were published between
  2013 and 2015; nothing statistical has appeared since February 2016 and nothing at all
  since August 2022 (counted 2026-08-17). Every result carries its coverage dates. Quote them: a 2013
  road-safety figure presented as current would mislead.
- Every dataset has its own schema. 31 sampled datasets produced 30 distinct sets of column
  names, so nothing is renamed or normalised across datasets.
- A wrong address looks like a page. The portal answers HTTP 200 with its home page for any
  address it does not recognise. That is detected on every response and refused.

## `tn-publications-mcp` — public figures from publishers' own sites (8 tools)

![A choice of tool for the publishers of files. To see what can be read, list_publications. To see which months, years or days exist, list_publication_issues. For a figure in a table, read_publication_table. For the words of a law or a report, read_publication_text. For the trade of one product with a country, get_foreign_trade. For a public tender or who won it, search_public_procurement.](../assets/diagrams/which-publication-tool.svg)

| Tool | What it does | Arguments |
|---|---|---|
| `get_foreign_trade` | The lines of Tunisia's foreign trade for one product, by country and month: quantity and value. `ins/trade` is what Tunisia recorded, from 2020, in kilograms and dinars. `eurostat/trade` is what a country of the European Union recorded, and `comtrade/trade` what any other did. | **`publication`**, **`product`** (`150920`, or for `ins/trade` a French word), **`flow`** (`from_tunisia` or `to_tunisia`, where the goods went), **`year`**, `partner` (`Espagne`, `Spain`, `إسبانيا`, `ES` or `724`), `month`, `limit` (1–200, default 24), `offset` |
| `list_publications` | What this server reads. From the Ministry of Finance: six yearly series (deficit and debt ratios, tax revenue, non-tax revenue, borrowing, expenditure and debt service), the monthly budget bulletin with its seven tables, and as text the finance laws, the half-yearly budget reports and the debt brochures. From the energy ministry: the monthly energy report, ten tables of it and all of it as text, and the yearly energy balances. From the agriculture observatory: the wholesale prices of fruit, vegetables and fish, month by month, and the daily rainfall reports, two tables of the full ones and all of them as text. From the Central Bank: exchange rates by day, month and year, three interest rates, monetary operations, external payments and external debt. From the statistics institute: foreign trade, and the files of the census of 2024 and the household survey of 2021. What Eurostat and UN Comtrade recorded of the same trade. Public tenders and their results. The water cuts that citizens reported to an association, by month. Each with what it holds, the tool that reads it, its first year and the publisher's page. | none |
| `list_publication_issues` | The bulletins, laws, reports, balances, brochures, months of food prices or days of rainfall, latest first: the period each covers, its title, its file and whether its tables are read. For the census and the survey, every file by its name. With `year`, those of one year. Rainfall is always listed one year at a time, the newest without `year`. | **`publication`**, `year`, `limit` (1–200, default 12), `offset` |
| `read_publication_table` | Reads one table. A yearly series has for each year the budget as voted, the amended budget where there is one, and the result, with the unit and the cell of every value; the five latest years unless `first_year` asks for more, from 1986. A bulletin has the figures from January to the end of a month beside the same months of the year before, the budget law and earlier results. The energy report has its energy balance, trade, crude oil, gas, petroleum products and electricity in the same way. The yearly energy balance has a row for each use and a column for each form of energy. A month of food prices has a row for each product, with its price and quantity in that month and a year before. A full rainfall report has a row for each region, or for each station, with the rain of the day, the month and the season beside the usual. Each value stands under its year and status, such as `2025 result` or `January-November 2025 provisional`, in a yearly energy balance under its form of energy, in a month of food prices under a name such as `price 2026`, and in a rainfall report under one such as `season % of usual`. | **`publication`** (for example `finances/tax-revenue`), `issue` (a month such as `2025-11`, the year of an energy balance, or a day such as `2026-12-25`), `table`, `first_year`, `find` (a row's name: `TVA`, `جندوبة`), `limit` (1–500, default 50), `offset` |
| `read_publication_text` | A few pages of a finance law, a half-yearly report, a debt brochure, a monthly bulletin, a monthly energy report, a yearly energy balance or a daily rainfall report, as text. Without `issue` it reads the newest. A workbook of the census or the household survey, sheet by sheet; `issue` names it. A post of the water observatory, whole; a year such as `2025` is its summary. | **`publication`** (for example `finances/finance-laws`), `issue` (`2027`, `2021-amending`, a month such as `2024-12`, or a day such as `2026-12-25`), `find` (`الفصل 18`), `from_page`, `pages` (1–10, default 3) |
| `search_public_procurement` | Calls for public tenders, or the results of past ones, the newest first. With `award`, the amounts of one result and the company that won. | **`publication`** (`marchespublics/tenders` or `marchespublics/awards`), `query` in French or Arabic, `published_from`, `published_to` (each a day, a month or a year), `award` (`Award-209019`), `limit` (1–50, default 10), `offset` |

Plus [`search` and `fetch`](#search-and-fetch-the-generic-pair).

How to read an answer:

| | |
|---|---|
| Status | `budget_law` is the budget as voted, `amended_budget_law` the budget as changed during the year, and `result` what was collected or spent. `not_stated` is one column of 2012 that the ministry heads `Act` without saying what it means. The ministry does not say whether the accounts behind a result are closed, so a recent one can still change. |
| Units | `million TND`, `fraction of GDP` (`0.055` is 5.5%), or `fraction` for a share of the row that `of` names. |
| Cells | A column's `at` and a row's `at` make the cell in the workbook: `BL` and 8 is BL8. |
| `find` | Returns only the rows with these words in their name, and the rows they are a part of: `road` brings `Transport` too. Write the name in the language of the file; accents, vowel signs and the forms of alef do not count. Whole words come first: `سد` finds the dams and not `السدرية`. `total_rows` then counts the rows found. No row gives `not_found` with the names there are. |
| `left_out` | Numbers the sheet does not label are not served, and their places are listed. Most are rates of change that compare with different things from one column to the next. |
| `known_faults` | Where the ministry's own figures contradict each other in the years shown, the answer says so. |

In a bulletin (`finances/monthly-budget`):

| | |
|---|---|
| `table` | One of `balance` (the default), `tax-revenue`, `non-tax-revenue`, `expenditure`, `treasury-operations`, `borrowing` and `public-debt`. |
| Months | `January-November 2025 provisional` is the total since January, not the month alone. The ministry prints no other, and corrects it in later bulletins. |
| Place | `sheet` is the page, `at` the row and the column on it, `printed` the row as it stands there, and the source address opens the PDF on that page. |
| `left_out` | Names each figure that does not agree with the totals printed around it, and why. |

In an energy report (`energiemines/monthly-report`) all of that holds, with these differences:

- **`table`** is one of these. Everything else in the report is read as text.

  | `table` | What it has |
  |---|---|
  | `balance` (the default) | the primary energy balance: resources, demand and the deficit |
  | `trade-value` | energy exports and imports in million dinars, by product |
  | `trade-energy`, `trade-tonnes` | the same in oil equivalent and in tonnes, where the page gives them |
  | `crude-oil` | crude oil produced by each field, then the totals with condensate and LPG |
  | `gas` | natural gas produced by each field, the royalty on the Algerian pipeline and purchases |
  | `gas-demand` | natural gas used to make electricity and for everything else, by pressure |
  | `petroleum-products` | each product used, from LPG to petroleum coke |
  | `electricity` | what each producer made and from which source, and the trade with Algeria and Libya |
  | `electricity-sales` | what was sold, by voltage |

| | |
|---|---|
| Units | `ktep-pci` is a thousand tonnes of oil equivalent, with natural gas counted by its lower heating value. The page gives the two tables of gas a second time by the higher value, `ktep-pcs`; the text has it. Petroleum products are in `ktep`, a thousand tonnes of oil equivalent, and electricity in `GWh`. Crude oil is in `kt`, a thousand tonnes, and each of its totals comes again in `ktep`: the row says so. |
| Columns | The year before as a whole, then January to the month for a year long ago (2015, and 2010 in the reports before 2025), for last year and for this one. Crude oil has no year long ago, and trade has only last year and this one. |
| The deficit is printed twice | With and without the royalty in gas for the Algerian pipeline counted as a national resource. Say which one you quote. |
| The production of electricity | Counts what producers make for their own use from January 2024 on. The totals of earlier years leave it out, and a note in the answer says so. |
| Growth rates | Belong to no year, so they stand only in `printed`, after the figures: this year against last, then the yearly rate since the first of the three years. |

In a yearly energy balance (`energiemines/annual-balance`):

| | |
|---|---|
| A column is a form of energy | For example `natural gas` or `diesel`, and a value stands under that name. `label` gives the heading in French. A row is a use, in French and English, and `of` names the row it is part of. |
| An empty cell is not listed | The page leaves it empty. A figure that failed a check is `null` and named in `left_out`. |
| `note` | Says what the ministry estimates: biomass, and how petroleum products are shared among the sectors. |
| `notes` | Gives the edition, since the ministry corrects a balance for years. |
| It does not compare with the monthly report | That one counts the royalty in gas as a national resource and leaves out biomass. |

In a month of food prices (`onagri/wholesale-prices`):

| | |
|---|---|
| A value stands under a name | `days`, `price 2025`, `price 2026`, `price change`, `quantity 2025`, `quantity 2026` and `quantity change`, for the file of a month of 2026. `label` gives the heading in Arabic. |
| Units | Prices are in millimes per kilogram, and 1,000 millimes are a dinar. Quantities are in tonnes in the month, changes in percent. `days` is on how many days the product was seen. |
| A row is a product | Named in Arabic as the file spells it. A row without values is a heading: `الغلال / Fruit`, `الخضر / Vegetables` or `الأسماك / Fish`. A name can stand twice in a month, with other figures. |
| An empty cell is not listed | Lines for all other products, such as `غلال أخرى`, have no price, and a product that was not sold in one of the two years has none for it. |
| `note` | Says that the prices are wholesale and of one market, and that only the two years of one file can be compared. |

In a daily rainfall report (`onagri/daily-rainfall`):

| | |
|---|---|
| The day | `issue` is the day in the report's title. The report counts the rain to 7 in the morning of its own day, so the rain of 24 December 2026 is in that of the 25th. It prints the last day it covers (`الى غاية`) and its own (`نشرية يوم`). The titles of some reports of 2026 have the first and not the second. In a table, `months` of each column says the days it counts. |
| `table` | `regions` (the default), six regions and the whole country, or `stations`, 144 rows on 25 December 2026: pass `find` for one place, or `limit` 200 for all of them at once. |
| Columns | `day`, `month`, `month usual`, `month % of usual`, `season`, `season usual`, `season % of usual`, `month last season`, `season last season`, `month less last season`, `season % of last season`, `year usual` and `season % of year`. `at` is the number the report prints over the column. The season starts on 1 September. Amounts are in millimetres. |
| Rows | A station is named in Arabic, with ` *` when it belongs to the national weather institute. After each group stands its average, `المعدل: ` and the stations it is of. |
| Without `issue` | The newest report that has the table is read, among the six newest. The lists it passed over are named in a caveat. |
| `left_out` | Has figures the page itself contradicts, those of the rows shown. When the averages of last season were not brought up to date, `notes` says which columns are left out. `gaps` has the cells with `#DIV/0!`, by column and row: `11:35`. |
| A list of the last 24 hours | Has only the stations where it rained, each with its amount after it, under the name of their governorate. It is read with `read_publication_text`. |
| A day that has only a list | Gives `unsupported_resource` when a table is asked for: read it with `read_publication_text`. |
| A day without a report | Gives `not_found` with the nearest days that have one. A list whose stations cannot be read gives `unsupported_resource` with the file's address. |

In a table of the Central Bank (`bct/…`):

| | |
|---|---|
| `issue` | A day, a month or a year, and `first_year` asks for more years. Without either, the newest lines. |
| A row is an indicator | For example `Euro` for one euro or `Yen (1000)` for a thousand yen. `find` picks one. |
| A day without a rate, such as a Sunday | It gives the last day before it that has one, and a caveat names both. |
| External payments count from January | The reserves are those at the end of the month. |
| External debt | That of the whole country, companies included. The State's own is in `finances/debt-service` and the debt brochures. |

In a line of trade (`get_foreign_trade`):

| | |
|---|---|
| Nothing is added up | Two lines can have the same product, country and month. No line is not a zero. |
| Whose record it is | Stands in `publication`. The two sides of one sale differ, because of freight, of the time a ship takes and of goods sold on through a third country, and the program does not say which is right. |
| Units | `quantity_unit` and `value_unit`. They differ between the three records. |
| `quantity_estimated` | UN Comtrade's own mark for a weight it worked out. |

In a notice (`search_public_procurement`):

| | |
|---|---|
| The list has no amounts | Ask for one result with `award`. |
| A person who won is not named | `award.withheld` says so. |

In a text (`read_publication_text`):

| | |
|---|---|
| The year of a law | The year it sets the budget for. The finance law of 2027 was voted in December 2026, and `issue` is `2027`. |
| `find` | Takes words in the language of the document, and most laws are in Arabic. `الفصل 18` finds article 18. The answer has the pages with the words side by side or, when there is none, those with each word somewhere, and `found_on` lists them all. Accents, vowel signs and the forms of alef do not count, and a number is found whole. |
| A workbook | It is cut in pages of 50 rows or 6,000 letters. Each line starts with the number of its row, and the rows above the first figure stand on every page. |
| The page | The page of the file, not the number printed on it. The source address opens the PDF there. |
| Quote the page itself | When the exact words of a law matter. The text can lack a vowel sign or a space, and the ministry's file is what counts. |
| `note` | Says which documents of the publication cannot be read here, and how its figures are to be read. |
| An energy report | (`energiemines/monthly-report`) counts from January to its month, so `issue` set to `2026-10` gives ten months. It prints the deficit twice, with and without the royalty in gas. |

A workbook or a page that does not fit the rules is refused with its address. The rules are in
[MCP-11](../02-server-specs/MCP-11-finances-gov-tn-11.md#3-how-a-workbook-is-read) for the finance ministry,
[MCP-12](../02-server-specs/MCP-12-energiemines-gov-tn-12.md#2-the-page-and-its-files) for the energy ministry,
[MCP-13](../02-server-specs/MCP-13-onagri-nat-tn-13.md#3-what-a-price-file-holds) for the agriculture observatory,
[MCP-14](../02-server-specs/MCP-14-ins-tn-14.md#3-trade) for the statistics institute,
[MCP-15](../02-server-specs/MCP-15-bct-gov-tn-15.md#3-how-a-table-is-read) for the Central Bank,
[MCP-16](../02-server-specs/MCP-16-marchespublics-gov-tn-16.md#3-what-is-given-and-what-is-not) for procurement and
[MCP-20](../02-server-specs/MCP-20-partner-trade-records-20.md#3-how-a-record-is-given) for the partners' records.

## `tn-geo-mcp` — the geography of Tunisia (9 tools)

Most questions about a place go to one tool. `get_geographic_evidence` picks the source that fits the question, reads it,
checks it against a second one when that is worth it, and says how sure the answer is. `find_geographic_sources` shows its
choice before anything is read.

The other tools read what you name. Two know the administrative map: the 24 governorates, 279 delegations and 2,082
sectors of the 2024 census, and the outlines of the delegations that the World Bank publishes. Both tables are inside
the program, so those answers need no connection, and how they were made is in the [runbook](../06-runbooks/geo-data.md).
`find_geographic_features` lists places and zones, in 21 layers of eleven publishers. `read_grid_values` reads what one of 19
maps holds at a point: height, rain, water, plants, soil, people and what covers the ground.

![Which geography tool to use. For a question about a place, such as its rain, height, population or schools, from the best source and checked against a second: get_geographic_evidence. To see which source would answer and why not another, before anything is read: find_geographic_sources. With the name or the code of a unit: find_administrative_areas. With a latitude and a longitude and the question which unit it is in: find_containing_areas. For a whole list of schools, permits, earthquakes or other things: find_geographic_features. For one named map at a point, or twelve months of it: read_grid_values. To learn what the server holds, from whom and of what date: list_geographic_layers. An address has to be turned into a point somewhere else.](../assets/diagrams/geo-which-tool.svg)

| Tool | What it does | Arguments |
|---|---|---|
| `get_geographic_evidence` | The answer to one question about a place: each value with its unit, date and source, whether a second source agrees, how sure it is, what is missing, and every source that was left out with the reason. `summary` is the same as text. | **`indicator`** (one of 59, [below](#what-can-be-asked)), `latitude`, `longitude` (decimal degrees), or `within` (a governorate or a delegation, by name or code), `within_km` (how far places are looked for, default 25), `from`, `to` (`2025-03` or `2025`; omit both for the newest), `purpose` (`locate`, `measure`, `compare`, `trend` or `context`; default `measure`), `corroborate` (`never`, `when_useful` or `always`; default `when_useful`), `largest_cell_metres` (the widest cell that will do), `max_reads` (1–24, default 24) |
| `find_geographic_sources` | The same choice without the reading: the source that comes first, the second one, their scores, how many reads each takes, the calls that read them, links to sources that this server does not read, and why the others were left out. | `indicator`, or `theme` (one of 11, [below](#what-can-be-asked), for the first source of each of its indicators), and as above `latitude`, `longitude`, `within`, `within_km`, `from`, `to`, `purpose`, `corroborate`, `largest_cell_metres`, `max_reads` |
| `find_administrative_areas` | A governorate, a delegation or a sector by its name or its code, with the units above it, the ISO 3166-2 code of a governorate and, for a delegation created since 2015, the decree. Without `query` it lists the units one level below `within`, or the governorates. | `query` (a name in French or Arabic, or a code: two digits, four, six, or `TN-51`), `level` (`governorate`, `delegation`, `sector`), `within` (a governorate or a delegation, by name or code), `limit` (1–200, default 50), `offset` |
| `find_containing_areas` | The governorate and the delegation that hold a point, according to the World Bank's outlines. | **`latitude`**, **`longitude`** (decimal degrees), `level` (`governorate` or `delegation`; omit for both) |
| `find_geographic_features` | Places and zones of one category: near a point, inside a unit or by the words of a name. Each has a position, the distance, what the publisher says of it and its source. | **`category`** (one of 20, below), `near_latitude`, `near_longitude` (decimal degrees), `within_km` (default 25, at most 1,000), `within` (a governorate or a delegation, by name or code), `query` (French or Arabic words), `from_date`, `to_date` (`YYYY-MM-DD`, for `earthquake` and `burnt_area`), `limit` (1–200, default 50), `offset` |
| `read_grid_values` | What one map holds at one point, each number with its unit, its file and its date. For a map that is made each month or year, a row of them. | **`layer`** (one of 19, [below](#the-grids)), **`latitude`**, **`longitude`** (decimal degrees), `from`, `to` (`2025-03` or `2025`, for a layer with a map a month or a year; omit both for the newest) |
| `list_geographic_layers` | The two tables, the 21 layers of places and the 19 grids: what each holds, where, whose it is, its edition and terms, what it cannot tell and which tool reads it. | `kind` (`units`, `outlines`, `features` or `grids`) |

Plus [`search` and `fetch`](#search-and-fetch-the-generic-pair).

### What can be asked

`indicator` is what a question is about, and `theme` a group of them. A unit is given where the answer is a number.

| `theme` | `indicator` that a source answers | `indicator` with links only |
|---|---|---|
| `administration` | `administrative_unit`, `quarter`, `street`, `planning_zone` | `census_result`, `reference_system` |
| `people_and_services` | `population` (people), `school`, `cultural_centre`, `library`, `public_facility`, `green_space`, `shared_taxi_station` | `transport_stop` |
| `oil_and_gas` | `hydrocarbon_permit`, `hydrocarbon_concession`, `hydrocarbon_open_block` | none |
| `relief` | `elevation` (m), `geoid_height` (m) | none |
| `water` | `surface_water` (%), `hill_lake`, `shared_aquifer`, `water_table_depth`, `groundwater_recharge`, `aquifer_vulnerability`, `ground_slope` | `dam`, `water_body`, `water_mass_change` |
| `weather_and_air` | `rainfall` (mm), `rainfall_station`, `evapotranspiration` (mm) | `rain_forecast`, `air_quality` |
| `land_and_plants` | `land_cover`, `tree_cover` (%), `tree_loss`, `vegetation` (1), `vegetation_anomaly` (1), `crop_growth` (kg/ha) | `canopy_height`, `ground_cover`, `crop_stress`, `species_record` |
| `soil_and_rock` | `soil_clay` (%), `soil_sand` (%), `soil_acidity` (pH), `magnetic_anomaly` (nT) | `soil_map`, `aquifer_rock` |
| `hazards` | `earthquake`, `fault`, `burnt_area` | `active_fire`, `tsunami_hazard` |
| `sea_and_coast` | `sea_depth` (m), `maritime_zone`, `shoreline_change` (m/year) | none |
| `pictures_from_space` | none | `satellite_scene` |

For one of the last column the answer is a gap and links to the publishers' pages. Each source of [`sources.toml`](../../crates/tn-geo/data/sources.toml)
that is only linked says there why it is not read.

- **The source is chosen by rules, not by a model.** It has to cover the place, the time, the cell size and the purpose. For
  the name or the limits of something, a Tunisian public body comes first. For something measured, a measurement comes
  before an estimate. [The design](../05-architecture/geo-design.md) has the order and the points.
- **Two values are compared only when they can be.** They have to measure the same thing in the same unit, at one place
  and in one period, and someone has to have stated how far apart two good values may be. Only `elevation` has such a figure
  so far. For the others `validation` says `not_comparable` and why, and both values stand with their own source.
- **`confidence` is a word with its rule.** `confidence_rule` prints the sentence that decided it. It is no percentage.
- **A delegation is answered at one place inside it** when the source is a grid. `geometry.point_kind` is then
  `representative`, and the limits say so.
- **Nothing is filled in.** A month that is not out, a source that did not answer and a year before the series are in `gaps`.
  When a second choice replaced the first, `substitutions` names both.
- **Who learns the place.** A publisher of files in cells sees which part of its file is read, and two services are asked for the point, rounded.
  The plan of `find_geographic_sources` marks these steps with `sends_position`.

### Names, codes and `ambiguous`

- A code of the institute begins with the code of the unit above: `315451` is a sector of the
  delegation `3154`, in the governorate `31`. ISO 3166-2 numbers the governorates differently. The
  institute's `61` is Gafsa and `TN-61` is Sfax, so an ISO code is read only with its `TN-`.
- Many sectors share a name. When more than one unit answers, `ambiguous` is true, every one is
  listed and none is chosen. `level`, `within` or a code settles it.
- The census workbook cuts a few names at 20 characters. `name_fr` is then the whole name and
  `census_name_fr` the one the workbook prints.
- A delegation created since 2015 carries its decree in `created`. The decree does not say which
  delegations the area was taken from, so `taken_from` is an inference and `taken_from_basis` says
  from what. Figures that follow the list of 2012 count that area in the delegations of
  `taken_from`.

### Places and zones

| Category | Records | Whose | Where |
|---|---|---|---|
| `school` | 6,104; 62 | Centre National des Technologies en Education; Commune de Sousse | the whole country; the municipality of Sousse |
| `hill_lake` | 908 | Ministère de l'Agriculture, des Ressources Hydrauliques et de la Pêche | the whole country, by governorate of the time |
| `rainfall_station` | 125 | Ministère de l'Agriculture, des Ressources Hydrauliques et de la Pêche | the whole country |
| `cultural_centre` | 225 | Ministère des Affaires Culturelles | the whole country |
| `library` | 351 | Ministère des Affaires Culturelles | the whole country |
| `public_facility` | 241 | Commune de Sousse | the municipality of Sousse |
| `green_space` | 317 | Commune de Sousse | the municipality of Sousse |
| `quarter` | 57 | Commune de Sousse | the municipality of Sousse |
| `street` | 3,490 | Commune de Sousse | the municipality of Sousse |
| `shared_taxi_station` | 12 | Commune de Sousse | the municipality of Sousse |
| `planning_zone` | 447 | Commune de Sousse | the municipality of Sousse |
| `hydrocarbon_permit` | 12 | Entreprise Tunisienne d'Activités Pétrolières | the whole country and its waters |
| `hydrocarbon_concession` | 58 | Entreprise Tunisienne d'Activités Pétrolières | the whole country and its waters |
| `hydrocarbon_open_block` | 31 | Entreprise Tunisienne d'Activités Pétrolières | the south, the centre and the sea; the northern blocks are not in the service |
| `maritime_zone` | 4 | Flanders Marine Institute | the sea that the database gives to Tunisia |
| `shared_aquifer` | 3 | International Groundwater Resources Assessment Centre and UNESCO | the aquifers that touch the country |
| `earthquake` | 883 | U.S. Geological Survey | the box around Tunisia and its waters, since 1900 |
| `fault` | 6 | Basili and others, for the European seismic hazard model | the north and its sea |
| `burnt_area` | 1,074 | European Forest Fire Information System, European Union | the whole country, since 2016 |
| `shoreline_change` | 3,782 | Digital Earth Africa | the whole coast, islands included, from 2000 to 2025 |

The counts are those of 2027-01-02, and of 2026-12-25 for schools, hill lakes and rainfall stations. Which services were asked and
what each states is in [`GEO-RECON-2027-01.md`](../07-reference/GEO-RECON-2027-01.md).

- **The coast is a table inside the program.** Each record of `shoreline_change` stands for about 1 km of shore and
  gives the rate at which it moved from 2000 to 2025, in metres a year: below 0 it retreats. The publisher had too few
  points for 272 of the 3,782, and `certainty` says which.
- **Nothing is merged.** A school of Sousse is in the ministry's file and on the city's map, and comes twice. `source_id`
  says from where.
- **An empty answer is about the layers.** `layers[].coverage` says where each has records. The map of Sousse's streets
  says nothing of Sfax.
- **A line or an area has one position that stands for it,** with `point_kind` `representative`. `distance_km` is to the
  nearest place on it, and `holds_point` says whether the point asked about is inside. The outline is not returned.
- **A position can contradict its own file.** The five national files name the governorate of each place. A place more than
  5 km outside it has `off_governorate_km`, the distance, and a note says so: 105 places of 7,701. The nearest "school" to
  the centre of Sousse is one of them, a school of Zaghouan.
- **`within` uses the World Bank's outlines** for a governorate or a delegation, so near a border a place can be on the
  wrong side.
- **When a portal does not answer,** schools, hill lakes, rainfall stations, cultural centres and libraries come from a
  copy inside the program. `read_from` is then `copy`, and a caveat gives its date. Another layer that does not answer
  is named in `layers_unavailable`, and the rest is returned.
- **What is left out is counted** in `layers[].left_out`: records without a readable position, positions outside
  Tunisia, records without a name where a name is needed, and the military and police sites on the maps of Sousse.

### The grids

A grid is a map cut into cells, with one number or one class in each. `read_grid_values` gives what the cell at one point
holds, for every number of the layer. A unit `(1)` is a plain number, and `(class)` is a code that `class` puts in words.

| `layer` | Numbers and units | Cell, metres | What time it is about | Whose |
|---|---|---:|---|---|
| `elevation` | height (m) | 30 | radar passes of 2011 to 2015 | European Space Agency, Copernicus programme |
| `elevation-srtm` | height (m) | 30 | February 2000 | NASA and the United States Geological Survey; copy by Digital Earth Africa |
| `elevation-aw3d30` | height (m) | 30 | photographs of 2006 to 2011 | Japan Aerospace Exploration Agency; copy by OpenTopography |
| `geoid-height` | geoid_height (m) | 4600 | gravity model of 2008 | United States National Geospatial-Intelligence Agency; file by the PROJ project |
| `sea-depth` | height (m) | 115 | edition of 2024 | EMODnet, European Commission |
| `land-cover-2021` | land_cover (class) | 10 | 2021 | European Space Agency, WorldCover consortium |
| `land-cover-2020` | land_cover (class) | 10 | 2020 | European Space Agency, WorldCover consortium |
| `land-cover-yearly` | land_cover (class) | 10 | one map a year, from 2017 | Impact Observatory, with Esri and Microsoft |
| `tree-cover` | tree_cover_2000 (%), loss_year (class) | 30 | 2000, and losses of 2001 to 2025 | Hansen and others, University of Maryland, with Google, USGS and NASA |
| `vegetation` | ndvi (1), ndvi_anomaly (1), clear_views (1) | 30 | one map a month, from January 2017 | Digital Earth Africa |
| `surface-water` | occurrence (%) | 30 | March 1984 to 2024 | European Commission, Joint Research Centre |
| `surface-water-yearly` | frequency (1), clear_views (1) | 30 | one map a year, from 1984 | Digital Earth Africa |
| `rainfall` | rain (mm) | 5000 | one map a month, from January 1981 | Climate Hazards Center, University of California, Santa Barbara; served by the United States Geological Survey |
| `evapotranspiration` | evapotranspiration (mm) | 100 | one map a month, from January 2018 | Food and Agriculture Organization of the United Nations |
| `crop-year` | dry_matter (kg/ha), evapotranspiration (mm) | 100 | one map a year, from 2018 | Food and Agriculture Organization of the United Nations |
| `aquifer-ras-jebel` | slope (class), water_depth (class), recharge (class), vertical_vulnerability (1), horizontal_vulnerability (class), overall_vulnerability (class) | 240 | study published in January 2026 | UNESCO, Intergovernmental Hydrological Programme (IHP-WINS) |
| `population-2021` | people (people) | 100 | 2021 | WorldPop, University of Southampton |
| `soil` | clay_0_20_cm (%), clay_20_50_cm (%), sand_0_20_cm (%), sand_20_50_cm (%), ph_0_20_cm (pH), ph_20_50_cm (pH) | 30 | samples and pictures of 2001 to 2017 | iSDA, Innovative Solutions for Decision Agriculture |
| `magnetic-anomaly` | anomaly (nT) | 3700 | version 3; surveys of several decades | NOAA National Centers for Environmental Information |

Each number was compared with another reader at eight places on 2027-01-02
([report](../07-reference/GEO-GRID-CHECK-2027-01-02.md)).

- **One cell, one value.** Nothing is averaged, filled in or worked out between cells. A question about a whole
  governorate has no answer here: for people, use the census.
- **Two maps on one subject are two calls.** The three heights come from three missions and differ by some metres. An
  answer names its own source, and none says which is right.
- **No value is not zero.** `absent` says why: `no_data` for a cell the publisher left empty, `outside` for a point that
  the map does not reach, `no_file` for a month not published yet, `not_read` when the publisher did not answer.
- **Months and years.** Without `from` the newest map is read. `2025` for a monthly layer is its twelve months. At most 12
  are read in a call, and `next_from` is where the next one begins.
- **`limits` says what the number is not.** Rain is an estimate over 25 square kilometres and no gauge; soil is a model
  and no sample; people are shared out from totals and not counted.
- **Two layers send the point to their publisher,** rounded to about 100 metres for `sea-depth` and one kilometre for
  `magnetic-anomaly`. For the others the publisher sees which file and which part of it was asked for.

### A point near a border, or at sea

The outlines are simplified, and the World Bank gives them for illustration. They are not the legal
limits. So a point within 1 km of a border gets the units on both sides: `near_border` is true and
each unit says what it is to the point.

| `relation` | Means |
|---|---|
| `inside` | the point is in it |
| `on_border` | the point is exactly on its border |
| `beside` | the point is outside it, within 1 km of its border |
| `nearest` | the point is in no unit and beside none; this one is the closest and does not hold it |

A point outside latitude 29 to 38.5 and longitude 6 to 13.7 is refused, and the refusal says
what was probably meant when the two numbers were swapped. Why these limits were chosen is in
[ADR-0034](../05-architecture/decisions/ADR-0034-distance-extent-and-borders.md), and why these
outlines are used in [ADR-0038](../05-architecture/decisions/ADR-0038-boundaries-of-delegations.md).

## The single-portal programs

![Five server programs cover the seven portals and the own sites of nine publishers, and a sixth knows the map. tn-opendata-mcp, for datasets and files on any topic, reads the national catalog, the agriculture, transport and culture portals and the Humanitarian Data Exchange. tn-ins-mcp, for official statistics over time, reads the National Institute of Statistics. tn-environnement-mcp reads the Ministry of Environment's inventories. tn-interieur-mcp reads the Ministry of the Interior's road-safety, municipal and administrative-division data. tn-publications-mcp reads the state budget and public debt on the Ministry of Finance's own site, the monthly energy report on the energy ministry's, the wholesale food prices and daily rainfall on the agriculture observatory's, the Central Bank's rates and external debt, public tenders, the statistics institute's trade and census files, what Eurostat and UN Comtrade recorded of Tunisia's trade, and the water cuts that citizens reported to an association. tn-geo-mcp finds the governorate, delegation or sector of a name or of a point, from the units of the 2024 census and the World Bank's outlines, which are inside the program, finds schools, streets, permits, earthquakes and other places in the map services of seven bodies and in files of three of the portals, and reads the height, rain, soil or land cover at a point from the maps of fifteen bodies outside Tunisia. Four more programs, tn-datagovtn-mcp, tn-agridata-mcp, tn-transport-mcp and tn-openculture-mcp, each read one of the first four portals and are meant for debugging that portal.](../assets/diagrams/programs-and-portals.svg)

Four more programs each serve one CKAN portal. They are for debugging one portal. Each
lists only the tools its portal can serve, with the same definitions as in
`tn-opendata-mcp`, and every tool that takes `portal` defaults to the portal the program
serves.

| Program | Tools | What it lists |
|---|---|---|
| `tn-datagovtn-mcp` | 11 | `list_portals`, `list_themes`, `list_organizations`, `search_tunisian_open_data`, `get_dataset_metadata`, `get_resource_schema`, `query_tabular_dataset`, `read_tabular_resource`, `read_pdf_resource`, `search`, `fetch` |
| `tn-agridata-mcp` | 16 | those eleven, plus `list_climate_stations`, `get_climate_observations`, `find_crop_production_data`, `find_water_resource_data`, `find_agricultural_cooperatives` |
| `tn-transport-mcp` | 13 | those eleven, plus `find_transport_stops`, `find_taxi_lines` |
| `tn-openculture-mcp` | 13 | those eleven, plus `find_cultural_sites`, `find_cultural_events` |

When its own portal is down a single-portal program has no sibling to name;
`tn-opendata-mcp`'s error can name the national catalog or the other portals that are up.
Neither re-runs the call itself.
