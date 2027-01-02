# Known Limitations

This page lists what does not work, or works only in part, in the Tunisian open-data servers,
and why. Read it before you rely on a server: each entry names the portal or tool affected,
what you will see, and what to do about it. Every figure carries the date it was measured;
the first entries were recorded on 2026-08-01, and the evidence is in
`docs/07-reference/RECON-2026-08.md` and the `REVERIFY-*` documents beside it.

![A limitation has one of four causes. The portal publishes it that way, and the answer carries a caveat. The portal does not answer, and the tool says so and when it was checked. The servers leave something out on purpose, and the answer names it. Something is not known yet, and it is listed as open.](../assets/diagrams/limits-by-cause.svg)

## Contents

- [Defects in the portals and how the servers work around them](#defects-in-the-portals-and-how-the-servers-work-around-them)
- [Coverage limitations](#coverage-limitations)
- [Portals that are unavailable](#portals-that-are-unavailable)
- [Portal-side security observations](#portal-side-security-observations)
- [Reliability limitations](#reliability-limitations)
- [Open unknowns](#open-unknowns)
- [Protocol limitations](#protocol-limitations)
- [What to do with an uncertain server](#operational-consequence)

## Defects in the portals and how the servers work around them

### `*.data.gov.tn` serves a broken TLS certificate chain

![A certificate diagram. The certificate of data.gov.tn is issued by the intermediate Sectigo Public Server Authentication CA DV R36, which is signed by the public root R46. The server sends another, older intermediate instead, which did not issue it, so the chain cannot be built. The programs carry the right intermediate themselves, check it against its root and its revocation list, and the chain holds.](../assets/diagrams/certificate-chain.svg)

The leaf `CN=*.data.gov.tn` is issued by `Sectigo Public Server Authentication CA DV R36`, but the server presents the
unrelated legacy `Sectigo RSA Domain Validation Secure Server CA`. Browsers cope by chasing the AIA extension; **rustls
does not**. It was still so on 2026-12-21 for `catalog.data.gov.tn`, `registre.data.gov.tn` and
`opendata.interieur.gov.tn` (`curl` exits with 60). It affects MCP-01 and MCP-09.

| | |
|---|---|
| What the servers do | pin the correct intermediate as an extra trust anchor. **Never disable certificate verification**: the `Safety guards` step of the local gate (`./scripts/ci-local.sh`) enforces this |
| Who can end it | the portal: `opendata@tunisia.gov.tn`. Then the pin can be dropped |
| How it is watched | the drift run prints `chain complete: yes\|no` for each host; a `yes` means the pin can go. It runs on Mondays, in the weeks GitHub starts it, or by hand ([`smoke-tests.md`](../06-runbooks/smoke-tests.md)) |
| How the anchors are watched | `scripts/check-pinned-intermediate.sh`, in the local gate: each anchor must be signed by its root, identified by its SHA-256, must not be on that root's revocation list, and must not expire within 180 days |

| Anchor in `tn-http` | For | Root | Expires | On 2026-12-21 |
|---|---|---|---|---|
| Sectigo intermediate, serial `397A66CC2756362E0DAA87CA6EABE3B1` | `*.data.gov.tn` | Sectigo Public Server Authentication Root R46 | 2036-03-21 | not revoked; the list held one other serial |
| TunTrust Services CA, serial `601A7C2F6093B7A673DA5F8C9C885F37A75897C0` | agridata, transport | TunTrust Root CA | 2039-04-26 | not revoked; the list held four (SEC-29) |

### `datastore_search_sql` is not used — and no longer returns HTTP 500

The portal's SQL endpoint answers (HTTP 200 with `"success": true` on 2026-08-17). The servers do not use it: SQL composed
by a model is an injection surface, and `read_only.rs` bans the endpoint by name. This is a design refusal, not a defect
of the portal.

### Two portals serve no HTTPS at all

`www.openculture.gov.tn` and `dataportal.ins.tn` reset connections on port 443, so all traffic to them is plaintext.

| Where | What happens |
|---|---|
| Every result from them | carries a `plaintext_transport` caveat; the server logs it once per host |
| Over stdio | they are read. `TN_REFUSE_PLAINTEXT=1` refuses them, and they are then unreachable |
| Remote server | they are refused, unless the operator sets `TN_REFUSE_PLAINTEXT=0` (#371) |
| A redirect from HTTPS into plaintext | is refused whatever the host |
| A file listed by the national catalog | is often downloaded from `http://www.openculture.gov.tn/…`, because that catalog harvests the others. `read_tabular_resource` names the host it fetched, not the portal that listed it ([`SECURITY-MODEL.md`](../01-program/SECURITY-MODEL.md) § Transport confidentiality) |

### 221 resources point at hosts this client will not contact

Measured 2026-08-16 over all four CKAN portals (4,495 datasets,
`crates/tn-ckan-server/tests/resource_host_survey_live.rs`): **35 hosts outside the
allowlist carry 221 resources.** Downloads from them are refused before a request is made.
That is the allowlist working; the survey measured how large the refused set is.

None of the hosts was worth adding. The two that looked most like real data were probed
rather than assumed:

| Host | Resources | What it does |
|---|---|---|
| `41.231.38.254` | 122 | CKAN download URLs behind a bare IP. Recorded as answering **HTTP 503**; on 2026-08-17 it **does not answer at all**: `http` times out, `https` refuses at TLS. **On 2026-12-11** the national catalogue no longer listed it, and neither did agridata or openculture. Transport's catalogue, which probably held the other half, could not be checked, so it is still recorded and `access_hint` still warns. |
| `catalog.industrie.gov.tn` | 20 | CKAN download URLs. nginx/1.4.6 answers **301 to the identical URL**, an infinite redirect loop. See #39. |

An IP host cannot be verified by hostname, and the TunTrust anchor excludes every IP address
deliberately. Allowlisting the bare IP would mean plaintext downloads from an unauthenticated
address, so its 503 is not the only reason to leave it out.

The remaining 33 hosts split in two. Eleven are **upstream URL corruption**: a bare filename
with a scheme glued on, so `guide.pdf` is published as `http://guide.pdf` and the filename
parses as a hostname. The other 22 were never data: web pages, two 3D-tour embeds, a Facebook
page, a Google My Maps link, a `bit.ly` shortener, a OneDrive share, and one dataset pointing
at a free `000webhostapp.com` domain.

The survey fails on any **new** host, so a change in this set is a decision and not a drift.

### `www.agridata.tn` returns HTTP 200 HTML for every path

It answers 200 with HTML even for paths that do not exist, so a naive client sees success
and non-JSON. This host is not an API and must not be allowlisted.

### `national_theme` on data.gov.tn is polluted

Values are raw UUIDs plus literal test data: `ntheme_test` on 151 datasets,
`AAAAX-BBBBX-00015`, comma-joined multi-values. The field is unusable as a facet; use
`group_list`.

### Malformed upstream tables

| Portal | What is wrong | What to do |
|---|---|---|
| Transport, `taxis-collectifs` | the header row became the name of the only column, on [all twenty resources](#the-collective-taxi-dataset-is-malformed-on-every-resource-not-one) | treat the header as a guess: the answer says so |
| Interior, detail pages | `uncertain_header` fires for a table with a single row (#294). A table of two or more rows with no header row is not flagged; no recorded table has that shape | read the page |
| Openculture | a field id holds a stray space (`Nombre_de _emprunteurs`) | use field ids verbatim |
| INS | cube names hold literal `&#x9;` tab entities, and descriptions a stray Arabic mark inside a French word (`Cِette`) | quote the identifier, not the name |

### Agridata climate stations disagree with themselves about units

Measured 2026-08-03 across every station that answers. Three `nom_fr` values are reported
in more than one `unite`:

| Measurement | Units seen | |
|---|---|---|
| `Température` | `°C`, `°c` | case only |
| `Point de Rosée` | `°C`, `°c` | case only |
| `Pression atmosphérique` | `hPa`, **`mm/j`** | millimetres per day is a rainfall unit and cannot be a pressure |

`get_climate_observations` returns the unit verbatim per reading, and
`list_climate_stations` returns **every** unit a station reports for a name, so the
disagreement reaches you. The servers do not normalise it: picking one unit would hide an
upstream data error behind a tidy answer.

The station corpus also has no single vocabulary. It holds 27 distinct measurements, 2 to 13
per station, across two firmware families that share no name: eight stations report
`Température`, five report `HC Air temperature`, none report both. Code that treats the
station vocabulary as uniform refuses real measurements (#40).

### The time zone of the climate station `Date` values is not stated

No recorded fixture and no portal document says whether the station `Date` values
(`2026-08-03 18:00:00`, sometimes with a `T`) are UTC or Africa/Tunis; the values carry no
offset. `get_climate_observations` therefore compares `from` and `to` with them as the clock
time written, never converts, and returns `observed_at` as published. A bound written with a
trailing `Z` is accepted (the input pattern allows it) and compared the same way; the result
carries a caveat that it was not converted. If the portal records in Africa/Tunis, a UTC
window is shifted by the offset. This was not measured, because a live check is opt-in only
(#283).

The station search behind both climate tools is one request of 100 datasets (17 stations
were counted on 2026-08). When the portal reports more datasets than it returned, the
results carry a caveat saying so, and a station that is not found says the index was cut.

### Agridata's crop and water tables share almost nothing

**309 distinct schemas across 360 DataStore resources**, measured 2026-08-03 over everything
matching `production`, `eau`, `barrage` or `peche`. Nine in ten share a schema with nothing
else; the largest cluster is 12 resources and 187 rows. The crop and the unit live in
*column names* (`Production lait bovin (tonne)`), several tables are pivots with years as
columns, and some are transliterated Arabic without diacritics.

MCP-02's normalised `CropProductionRecord` and `WaterResourceRecord` are therefore not
buildable. `find_crop_production_data` and `find_water_resource_data` return which tables
are queryable instead: **178 of the 360** carry a resolvable period and area column and a
row.

### The collective-taxi dataset is malformed on every resource, not one

`taxis-collectifs` has **21 resources, 20 DataStore-active, and every one has a single
column whose *name* is the first taxi line's description**: the header row was consumed
upstream, per governorate file. Six of the twenty hold zero rows. Many are transliterated
Arabic (`lkhT`, `by'r mshrq@`); some contain embedded newlines and numbered lists.

MCP-04's `findtaxilines` cannot answer "origin/destination for line L": there are no origin,
destination or line-id columns to map.

### INS silently drops an unrecognised dimension filter

![You list the cubes with list_ins_cubes, then describe one with describe_ins_cube and find its indicators with search_ins_indicators. get_ins_observations first checks every dimension id against the cube's declared dimensions; an id the cube does not have is refused locally and nothing is sent. Otherwise it calls GetData. A result with values is returned with its attribution. An empty result triggers GetDataBorders, which tells a selection with no data at any period from a window that was wrong.](../assets/diagrams/ins-observation-path.svg)

A `<Dimension Id>` the portal does not recognise is **not rejected**. The portal drops the
filter and returns the whole cube, with `State="Success"` and no sign that a narrowing was
ignored: 251,141 observations and 29 MB on `C_NSO`. A typo therefore costs a 29 MB download
and yields a result that looks correct.

The servers check before they send. The indicator and region dimensions are resolved from the
cube's own declared dimensions, and every other dimension id a caller names (`filters` on
`get_ins_observations`, `dimension` on `search_ins_indicators`) is checked against that list
and refused, with the cube's real ids, before any request is sent. The built selection goes
through `Selection::validate_against` (`crates/tn-ins-client/src/observations.rs`), and the
test `an_unknown_dimension_id_in_filters_is_refused_before_getdata`
(`tests/conformance/tests/sanitisation_behaviour_others.rs`) shows a refused call sends no
`GetData` request. An empty dimension answer is never cached. The answer is also compared
with the request: coordinates or periods the request did not ask for add a
`partial_coverage` caveat. Whether the portal ever widens a constraint on a known dimension
has not been measured; see `docs/05-architecture/ins-request-checks.md`.

The same API also disagrees with itself about where `SourceId` goes: an *attribute* of
`<QueryMessage>` for `GetData`, a *child element* for `GetDimensionElements`.

### Free text in a catalogue search reaches Solr as query syntax

`search_tunisian_open_data` (and the `find_*` tools, which search the same way) send the
model's `query` to the portal's Solr index as written, so `AND`, `OR`, a leading `-` and
quotation marks act as operators. Whether plain words should be escaped by default, with the
operators behind an explicit mode, is not decided. `SearchQuery::solr_text` in
`tn-ckan-client` is the one named way to send raw text, and a unit test pins that it is sent
unchanged.

Filter clauses are not free text. Each goes through `FilterClause::new`, which refuses
unbalanced quotes and brackets, and `facet.field` is written as JSON. `query_tabular_dataset`
checks `sort` and `fields` against the resource's own columns before it sends the query, at
the cost of one extra DataStore request when either is given; a column the portal added a
moment ago may be refused until the next call.

## Coverage limitations

### The servers show the current view only

Every answer is what the portal publishes at the moment of the call (`retrieved_at` says
when). The servers keep no revisions, snapshots, validity periods or as-known-at queries
([ADR-0010](../05-architecture/decisions/ADR-0010-caching-persistence-and-history.md),
option H1). A figure a portal has since replaced cannot be asked for again, and a portal
that withdraws a dataset leaves no copy here. If you need to reproduce a result, keep the
answer envelope, which carries the source and the retrieval time. Each server's instructions
state this as "Current view only" (#373).

### The Humanitarian Data Exchange is read for Tunisia, without its maps

Of its 1,082 files on Tunisia (2027-01-01), the 417 GeoTIFF images and the other map formats are not read,
and neither are files on hosts outside the list in
[MCP-19](../02-server-specs/MCP-19-humanitarian-data-exchange-19.md#12-what-is-not-read). Its table queries
need an account, so its files are downloaded whole. 63 of its 161 datasets cover other countries too: the
answer says so, and the rows of Tunisia have to be taken out.

### Scanned PDFs cannot be read, and a third of a recent sample were scans

![A decision tree. Before reading, a PDF is measured. One that would expand too far, nests without a bottom or hides its size is refused with budget_exceeded. Then the first eight pages and the pages asked for are read. If all of them are pictures, the file is refused as a scan, with its page count. If a page costs too much or fails, it comes back empty and named, and the others are read. Otherwise the text is given page by page, with a caveat when Arabic was put in reading order.](../assets/diagrams/pdf-outcomes.svg)

`read_pdf_resource` extracts text from PDFs that have a text layer. Two samples of the
national catalog disagree on how many do. **On 2026-08-03, 28 of 29 did (96%). On
2026-12-07, 23 of 35 did (66%):** the other 12 were photographs of pages, made by "HP Scan"
and "My Image Garden", with no text-showing operator in them. The samples were drawn
differently (the first by `pdf_survey`, the second from the first 60 datasets returned for
`res_format:PDF`), so neither figure is the catalog's; both are recorded until a larger
sample settles it. Scans need OCR, which is not implemented and is a separate decision with a
much larger dependency.

A scanned PDF is **refused with its page count and the reason**, never returned as an empty
success: those are different answers and only one has a next step. The verdict is taken from
the pages read: the window asked for and the first eight pages (`PdfText::pages_parsed`), not
every page. A document whose first eight pages and the window asked for are all images is
refused as a scan even if later pages hold text; asked from a page that holds text, it
reads. Re-measure with
`cargo test -p tn-ckan-server --features live-tests --test pdf_survey -- --ignored`.

No layout or table reconstruction is attempted. A PDF table is a visual arrangement with no
structure behind it; inferring one would produce rows nobody can check against the source.

### The text of a PDF table keeps its numbers apart, and not its columns

The pieces of a page's text come in the order the file draws them, with a space where the page shows a
gap. Two consequences for a table:

| | |
|---|---|
| The order can differ from the page | The budget bulletin of December 2025 draws its columns from right to left, so its text gives the last year first. No heading is tied to a figure. Check a figure against the file before you rely on it. |
| A few numbers are still joined to a neighbour or cut in two | On 2026-12-28 the text was compared with a second PDF reader, number by number, on 48 files that have a text layer: |

| Files | Numbers in the second reader | Found in the text | Before #615 |
|---|---|---|---|
| 19 rainfall and dam reports (onagri.nat.tn) | 30,295 | 30,293 | 29,288 |
| 1 budget bulletin, December 2025 (finances.gov.tn) | 2,626 | 2,597 | 599 |
| 4 monthly energy reports (energiemines.gov.tn) | 7,079 | 6,796 | 6,736 |
| 24 files of the national catalogue | 12,216 | 12,083 | 12,077 |

The first three groups are not served by any tool yet; they were read to prepare for it. The
catalogue group is a random draw of 44 different files, and the 20 others are scans. In one of
its reports 195 pieces of text that ran into their neighbour are now apart. The group gains 12
numbers and loses six lone digits, which now belong to their word: the exponents of `km2` and
`Nm3`, and the `3` of `3ème`, which a line break used to cut off. The second reader is Poppler's
`pdftotext`.

### Arabic in a PDF is read, with a few exceptions

Until 2026-12-28 most Arabic from a PDF came with its letters in reverse, because that is how the
file holds a line drawn from the left. It is now given in the order it is read (#570). On
85 reports in Arabic (41 monthly and half-yearly budget reports, 40 rainfall and dam reports, 4 other
finance ministry files) the words were compared, page by page, with those of Poppler's `pdftotext`:

| | Words |
|---|---|
| Arabic words of two letters or more in the second reader | 159,420 |
| The same word in our text, before | 799 |
| The same word in our text, now | 149,880 |
| The same letters in another order, now | 4,459, most of them words with `لا`, whose two letters Poppler writes the wrong way round |

Most of the others are words that one reader splits or joins and the other does not. What stays wrong:

| | |
|---|---|
| Fonts that do not say which letters they draw | Parts of the budget bulletins of January-February 2018, September 2018 and March 2019 stand as `[unreadable]`, and the answer counts them. |
| Fonts that do not name some of their letters | About four in ten Arabic words of the half-yearly budget reports of June 2022, December 2022 and June 2023 lack a letter, and some words of the same three bulletins. `�` stands for each missing letter, as in `الب�انات`, and the answer counts these words. A sign too narrow for a letter is taken for a dot or a vowel mark and leaves no trace. |
| Fonts that name other letters than they draw | The text of the finance law of 2019 has `ة` for `ا`, and `111 111 219 01` for the `10 702 000 000` on its page. Those of 2010, 2011, 2014 and 2016 have `١` for `ي`. A document is refused when a tenth of its Arabic words hold a sign where Arabic never puts it: `ة` or `ى` before another letter, or a digit of `٠` to `٩` inside a word. It is refused too when more than half of its words lack letters, as in the ministry's file for 2017. No other of 167 kept PDFs comes near either limit. |
| Fonts that name their digits wrongly | Word 2007 and 2013 can take the names of a font's signs from the text of an Arabic line in reverse. Six half-yearly reports of June 2017 to June 2020 are such files: their text said `7102` for 2017, and other figures were wrong as well. The digits are now named by their codes, which keep the order of the font they come from. Letters of such a font can still be wrong. |
| Fonts that say it wrongly for single letters | In the half-yearly reports of December 2023, June 2024 and December 2024, `في` comes as `ي زف`. Nothing in the file tells, so nothing is marked. |
| The order of words set far apart | Each run of words is read from the right. Runs with a wide space between them, such as the cells of a table or a heading spread over the page, follow each other as the file draws them. |
| A few brackets | Of 6,284 brackets that touch a word on one side, in lines with Arabic, 84 face the wrong way, most of them because the ministry typed them so. |

A caveat names the pages whose Arabic was turned. Compare a quotation with the page itself.

### Some PDFs are refused before they are read

`read_pdf_resource` measures a PDF before it hands it to the parser, because the parser's failures on hostile files are aborts,
not errors: a 1 MB PDF asked lopdf for 1 GiB, a form that draws itself overflowed the stack, and four megabytes of empty arrays
became 1.2 GB once parsed.

![A decision tree for a PDF. If the file itself is too costly, refers to itself without end, or is encrypted in a way that hides its size, it is refused with budget_exceeded. If one page would take more than 256 megabytes, or the parser fails on it, that page is left out and named and the others are read. Otherwise the whole text is returned. Pictures cost nothing, because their data is overwritten first.](../assets/diagrams/pdf-refusals.svg)

Each of these is refused as `budget_exceeded`:

| What the file does | Limit | Why it is counted that way |
|---|---|---|
| Its streams expand too far | 256 MB (`IngestLimits::max_uncompressed_bytes`) | counted on the raw bytes before lopdf inflates anything: every stage of a filter chain, what a PNG predictor hands on, and a page's contents once per time it lists them |
| Its objects are too large once parsed | 1 GiB (`IngestLimits::max_parsed_bytes`) | lopdf holds about 120 bytes for a number, 210 for a dictionary entry and over 600 for an empty array. Real documents take ten to sixty times their size: a 2.6 MB report 152 MB, the 22 MB PDF specification 268 MB (2026-12-07). The charge over-states that by a fifth to a quarter |
| It refers to itself without end | forms 32 deep, stream lengths 16 deep, character maps and Type 1 programs 64 deep | each would recurse until the stack overflowed |
| One character map spans too many codes | 262,144 | the font parser writes out every code, so `<00000000> <FFFFFFFF>` is four billion entries. Four full two-byte ranges fit |
| One code writes too much text | 512 bytes | the text is written again for every glyph drawn. Real maps write one to four UTF-16 units. A page's text still stops at 32 KiB, marked `[… page truncated]` |
| Checking costs more than the file is long | eight times its length | the scan's own reading is capped |
| It is encrypted and hides its sizes | any cross-reference stream or object stream | lopdf decrypts and inflates in one step, so nothing can be measured first. Encrypted PDFs with a classic `xref` table are read |

What is left out is one page, not the file:

| Case | What comes back |
|---|---|
| A page would take more than 256 MB to read, at about 600 bytes per drawing operation | it comes back empty in its place and is named. Maps and engraved drawings reach this, text pages do not. A document whose every page is skipped is refused |
| The parser fails on a page | the same. Page 26 of the energy report of March 2020 is one |
| A page is full of pictures | nothing is lost: picture data is overwritten first, because no text comes from it. 29 monthly energy reports are read in under half a second and at most 50 MB each |

Measured on 2026-12-07 against 38 real PDFs: no page was skipped and no file was refused as too costly. The charges are measured
constants for lopdf 0.42; the guard's module documentation (`crates/tn-tabular/src/pdf_guard.rs`) lists what it does not model,
chiefly CPU time and `cff-parser`.

#### What bounds CPU time

CPU time is bounded for the caller, and for the two formats with confirmed blow-ups, for the
process. pdf-extract decodes a form again each time it is drawn, so a file can spend minutes
inside the memory budget. Legacy XLS and PDF files are therefore parsed in a worker process,
the server's own executable run again in a hidden mode, which the parent kills at 28 s or
when it passes 512 MiB resident. The call then fails with `budget_exceeded`, the slot is free
again and the server keeps serving
([`parser-worker.md`](../05-architecture/parser-worker.md), #369, with the measurements
behind the ceiling, #370). The ceiling is polled, not enforced by the kernel, and the macOS
and Windows memory readers are not exercised by the repository's checks; each read costs a
process start of about 15 ms.

Every other parse (XLSX, CSV, the statistics XML, the HTML pages) still runs on the blocking
pool, two at a time, and the caller is answered after 30 s
(`tn_mcp_common::off_the_workers`). A thread cannot be killed, though: such a parse runs on,
holding one of the two slots, until it ends.

Interim containment (#321): the slots held and the parses abandoned among them are counted
(`parse_slots_held` and `parses_abandoned` in the metrics snapshot,
[`OBSERVABILITY.md`](OBSERVABILITY.md)). Once two abandoned parses hold both slots, a new
read is refused at once, with a retryable `budget_exceeded` error that says every slot is
held by an abandoned parse, instead of after waiting 30 s. A slot held by a caller who is
still waiting is waited for as before. The bound is two, the slot count
(`MAX_ABANDONED_PARSES`); keeping a slot free for live callers would mean a lower number,
which the owner sets after measuring how long pathological files run.

### The culture catalogue is searched in a list that can be an hour old

Its robots file closes the interface the other catalogues are read by, so these programs hold a list of its datasets and
search it themselves ([ADR-0040](../05-architecture/decisions/ADR-0040-a-catalogue-read-by-its-open-pages.md)):

| What you may notice | Why |
|---|---|
| `retrieved_at` of a search is up to an hour old, or older with a `stale` caveat | the portal's list is read again after an hour, when somebody asks. While the portal is silent the answer comes from the last list, and when nothing was read since the program started it says `"route": "copy"` |
| A new dataset has its number for a name, and no theme | the open pages do not say them. The answer says that the theme is not known |
| A search for a range of dates, or with a boost or `~`, is refused | the program reads words, quotes, `AND`, `OR`, `NOT`, brackets, `*` and the fields that the tools use |
| A column has no label or note | the page that serves the rows leaves them out |
| `filters`, `sort` and `query` read the whole table first | the portal does not count matches there. A table above 32,000 rows is refused for these. The longest that the culture tools read had 929 on 2027-01-02 |

### Most of the national catalog is not row-queryable

![One bar for the 5,241 resources of the national catalogue on 21 December 2026. 215 of them, 4.1 percent, can be queried as rows. The other 5,026 are files that have to be downloaded and read.](../assets/diagrams/national-rows-share.svg)

Only **215 of 5,241 resources (4.1%)** on data.gov.tn are `datastore_active` (every
resource, enumerated 2026-12-21; the enumeration of 2026-08-17 had found a similar share,
and a 971-resource sample before it had read 7.5%). The
catalog is dominated by files: XLSX 1,212 · CSV 1,203 · XLS 492 · PDF 419. Agridata is far
better at 62%. The tools check each resource and degrade to file reading or a download link.
`read_pdf_resource` reads PDFs; the scans it cannot read are described above.

### Place results keep five columns of the source row

`find_cultural_sites`, `find_cultural_events` and `find_transport_stops` return the columns
that the pinned resource map names (name, latitude, longitude, venue, category) and the
dataset the row came from. Other columns of the row, such as opening hours, are not
returned. To read the full row, call `get_dataset_metadata` on the place's `source_dataset`
to list its resources, then `read_tabular_resource` on the resource (decision 10 of
[ADR-0002](../05-architecture/decisions/ADR-0002-canonical-data-model-and-semantic-layer.md)).

### No tool finds the place of an address

`find_cultural_sites`, `find_cultural_events` and `find_transport_stops` measure from a latitude and a longitude.
No tool turns an address, a street or the name of a shop into a point, and none names the address of a point. The assistant
has to get the coordinates first: from you, from a map application, or from a row another tool returned.

A point outside Tunisia gets an empty list with a caveat. When the latitude and the longitude look exchanged, the
caveat says so, and the tool does not exchange them itself (#713).

How whole and how old each map, grid and table is, and what the tools do with a wrong record, is in
[the data-quality page](../07-reference/GEO-DATA-QUALITY.md). Below is what that means for an answer.

### The outlines of delegations are simplified, and sectors have none

`find_containing_areas` answers from outlines that the World Bank publishes for illustration
([ADR-0038](../05-architecture/decisions/ADR-0038-boundaries-of-delegations.md)). What follows from it:

- Within 1 km of a border the unit can be the one on the other side. The answer sets `near_border` and
  lists both.
- On 2027-01-02 the outlines put 94 % of 6,096 schools in the delegation the ministry of education names, and they
  disagree with the city of Sousse over some 5 km² south of it. An answer there names both delegations
  ([the check](../07-reference/GEO-BOUNDARY-CHECK-2027-01-02.md)).
- A point at sea, or on an islet the outlines leave out, is in no unit. The answer gives the closest one and
  marks it `nearest`.
- No tool says which sector a point is in. Nobody publishes outlines of sectors under open terms.
- The units are those of the 2024 census. A delegation created later is not in the list until a new
  edition is recorded ([`geo-data.md`](../06-runbooks/geo-data.md)).
- Municipalities are not in the list. The ministry publishes their names without the delegations they cover.

### Places and zones: what the layers do not say

`find_geographic_features` answers from 21 layers, and each answer repeats the coverage and the limits of those it used. How
many records of each have a usable position is in [the quality report](../07-reference/GEO-LAYER-QUALITY-2027-01-02.md).

| Limit | What to do |
|---|---|
| Seven layers hold one city, Sousse. An empty answer about streets in Sfax says nothing of Sfax | read `layers[].coverage` before saying that a place does not exist |
| There is no national list of hospitals, clinics or pharmacies with positions under open terms | none of the tools can find the nearest one |
| Military and police sites on the maps of Sousse are left out on purpose, and counted in `left_out` | look at the city's own map |
| Some positions are wrong: 93 schools of 6,096 lie more than 5 km outside the governorate that the ministry names for them | a place with `off_governorate_km` is not where the answer puts it, or not in that governorate. A wrong place inside the right governorate is not noticed |
| No national file says when or how a position was measured, or how exact it is | do not use one where metres matter |
| When a portal is silent, five national layers come from a copy of 2026-12-25 inside the program | the answer names the copy and its day |
| The zones of Sousse are those of the plan of 2008. Whether it is in force is not known | ask the municipality before building |
| The rates of the coast are the middle of many lines within 1 km, and say nothing of a cause | do not use one for a single beach or a building |
| A planning zone, a permit or a block is no proof of a right, and no layer shows a parcel or an owner | ask the authority |

### Values of a grid: what they do not say

`read_grid_values` gives what 19 maps hold at one point. Each number agrees with what another reader finds in the same file
([report](../07-reference/GEO-GRID-CHECK-2027-01-02.md)). Whether the map is right is another matter, and `limits` in each
answer says what its publisher admits.

| Limit | What to do |
|---|---|
| None of the 19 maps was made by a Tunisian body. No open grid of one was found | for rain and crops, compare with the observatory's reports and the ministry's tables in the other programs |
| A value stands for a cell, from 10 metres to 5 kilometres wide | read `cell_metres`. Do not use a 5 km value for one field |
| There is no average for a delegation or a governorate | the tool reads points. For people, use the census |
| The sum of `population-2021` over a place is no census count: totals were shared out over houses seen from space | use the institute's figures |
| `land-cover-2020` and `land-cover-2021` were made by two methods, so a difference between them is no change on the ground | use `land-cover-yearly`, made by one method for every year |
| Two maps of the same thing differ: three heights by some metres, two measures of water by their years and methods | give each with its source. The tool never picks one |
| Rain for each day, wind and sunshine are not among the grids. The publishers of those that were examined close the files to programs, or forbid automatic access | for a day's rain, `read_publication_table` with `onagri/daily-rainfall` |
| The newest month appears weeks later | `no_file` for a recent month is not "no rain" |
| Ground water is covered in one place, Ras Jebel, by one study | `find_geographic_features` with `shared_aquifer` has the large aquifers |
| A file is read from its publisher each time the program starts. When the publisher is silent there is no copy, except for Ras Jebel | ask again later |

### Maps that are not used, and what would change that

`tn-geo-mcp` leaves these out on purpose ([ADR-0038](../05-architecture/decisions/ADR-0038-boundaries-of-delegations.md)).

| Left out | Why | Comes back when |
|---|---|---|
| OpenStreetMap: outlines, places, roads | Anyone can edit it, it has 264 of the 279 delegations, and a lawyer has to say what its share-alike clause asks of this project | a question needs it and the clause has been reviewed |
| geoBoundaries | Its delegations are a copy of the World Bank's, which are used, and its governorates come from OpenStreetMap | it publishes an outline of its own |
| Overture Maps | Its units come from OpenStreetMap. Of its 76,563 places in Tunisia, 98 % come from one company, and it gives a good confidence to about a third (2026-12-25) | a question needs its places and they can be checked against a Tunisian list |
| Natural Earth | One governorate is missing, and towns are up to 12 km from where they are (2026-12-25) | never for this use |
| FAO's administrative units of 2025 | The same 279 delegations from the same list of the United Nations, with a reservation for the data of third parties. Answers give its address | FAO lifts the reservation for Tunisia |
| Maps that need an account or a key | The programs ask for none. The owner's list names those worth an account ([from OA-49](../01-program/OWNER-ACTIONS.md#get-an-account-or-a-key-for-a-geographic-source)) | the owner opens the account |
| Maps whose terms or robots file close them to programs | They are counted in [the evidence](../07-reference/GEO-RECON-2027-01.md) and not named | the publisher changes the terms |

### Evidence: what an answer from several sources does not do

`get_geographic_evidence` chooses by rules that are [written down](../05-architecture/geo-design.md), and each answer shows
them. Five real questions, and what was missing for each, are in [the gap file](../07-reference/GEO-USE-CASE-GAPS-2027-01-02.md).

| Limit | What to do |
|---|---|
| Two values are compared only for `elevation`, the one indicator with a stated tolerance (10 metres). For the rest `validation` says `not_comparable` | read both values with their sources. The tool does not say that they agree |
| A whole delegation or governorate has no value from a grid. The cell of one place inside it is read, and the answer says so | ask with the point you mean. For people, the census is the first source of a unit |
| `high` confidence is about the source and the question, not about truth: a register can hold an error | keep the source and the date beside the value |
| 17 of the 59 indicators and 32 of the 63 sources are links only | open the link. What each needs before it can be read is in the gap file and in `sources.toml` |
| A question in words has to be turned into an `indicator` by the assistant | name what you want to know and the place. The list is in the [tool reference](TOOL-REFERENCE.md#what-can-be-asked) |

### A single-portal binary still lists every portal in the `portal` argument

`tn-agridata-mcp`, `tn-datagovtn-mcp`, `tn-transport-mcp` and `tn-openculture-mcp` serve one
portal each, but the `portal` argument of their tools still names all five. The argument's
text tells the model to omit it for the server's default, and a portal the binary does not
serve is refused with "portal `x` is not served here: this server fronts `y`". The enum is
not restricted per binary, on purpose: the argument types are shared with the bundle, the
input schemas are frozen by the golden files under
`tests/conformance/golden/tool-schemas/`, and a per-binary enum would change every tool's
schema on four binaries to save a model one refused call that names the portal to use.
Decided 2026-12-19 (#255). Reconsider if a client is found to pick a portal the binary does
not serve often enough to matter.

### The spatial and temporal search filters match a small part of the catalog

`search_tunisian_open_data` can filter by `spatial_name`, `spatial_level` and
`temporal_frequency`, but few national-catalog datasets fill those fields in: about 1.8%
carried `spatial_name`, 7.2% `spatial_level` and 21.7% `temporal_frequency` (measured
2026-08). A result that used one of them carries a caveat saying how much of the catalog the
filter excluded. A governorate passed as `spatial_name` is matched under every name it is
filed as, French, Arabic and the catalogue's own spellings: Béja's datasets are filed as
`Beja` and Kébili's as `Kbelli`.

### XLS, XLSX and CSV apply the same column, row and cell caps

One definition serves the three readers (`tn_tabular::IngestLimits`, default 100,000 rows,
512 columns, 32768 bytes a cell):

- Columns are counted from column A (the first field of a CSV). A cell in column 513 or
  later is dropped and `dropped_columns` is set, whatever the file's first used column is.
  Fields that are blank past the cap are not data and set nothing.
- Rows are counted as positions from the first row that holds anything, so a blank row
  between two rows of data costs one of the 100,000. Leading blank rows cost nothing. A CSV
  has no blank rows to count: its blank lines are not records.
- Text is cut at 32768 bytes a cell and the cut cells are counted, in a workbook as in a CSV,
  and named in a `partial_coverage` caveat; a workbook sheet is also charged against the
  256 MB text budget.
- A sheet whose data lies **only** past the column cap is a cut sheet, not an empty one: it
  is returned with no columns, `dropped_columns` set and a `partial_coverage` caveat. The
  next sheet is not offered in its place.
- A workbook's table starts at its first used column, so empty columns in front of the data
  are not returned; a CSV returns them as empty cells. This is layout, not a cap.

A test checks the defaults above against `IngestLimits::default()`.

### Column names with control characters are shown escaped

Some DataStore field names carry control characters (openculture's
`Nombres d'activit\u{82}s 2023` is a CP850 byte decoded as U+0082). `query_tabular_dataset`
shows such a name with each control character written `\u{82}`, in `columns` and in the row
keys, and accepts that form in `filters`, `fields` and `sort`, turning it back into the
portal's own spelling before the request (#285). A name with no control character is shown
and sent unchanged.

### A text cut at its limit can split a character in scripts the cut rule does not list

A portal-written text field longer than its character limit (4,000 by default) is cut and
ends in ` [… truncated]`, inside the limit. The cut never falls between a letter and a
combining mark of Latin, Greek, Cyrillic, Hebrew, Arabic, Syriac, Thaana, N'Ko or Tifinagh
text, inside an emoji joined by a zero-width joiner, before a skin-tone modifier or through
a flag.

The rule is short and written by hand, and it is narrower than Unicode's grapheme clusters.
The marks of the Indic scripts, Thai, Lao and Tibetan, conjoining Hangul jamo, conjuncts
formed with a virama and prepended signs such as the Arabic number sign are not in it, so a
cut can still split a character there. No crate in the workspace segments graphemes, and one
was not added to the crate every program links for a cosmetic defect (#319). The rule and its
tests are in `crates/tn-mcp-security/src/cluster.rs`.

### A spreadsheet spanning more than five million cells is refused

`read_tabular_resource` expands a sheet into a grid of rows by columns, and refuses one whose grid would exceed 5,000,000 cells
(`tn_tabular::IngestLimits::max_cells`, 120 MB of cell records, not counting their text). The cap exists for hostile files: a
1,531-byte XLSX holding `A1` and `XFD1048576` names a grid of 17 billion cells (SEC-01).

| Sheet | Cells | Outcome |
|---|---|---|
| The largest real workbook in the fixtures, 63 rows by 12 columns | 756 | read |
| 100,000 rows and a header, 50 columns wide | 5,000,050 | `budget_exceeded`, with the sheet's span and the download URL |

| Limit | XLSX | XLS |
|---|---|---|
| Cells | per sheet, after the row and column caps: a cell past column 512, or more than 100,002 rows below the first occupied row, is dropped and reported | all sheets together, blanks included, because calamine expands every sheet when it opens the file. Refused before any row is read |
| Text | charged against 256 MB: a cell that names a shared string costs about 22 bytes in the file whatever the string's length | summed before calamine opens the file, at three bytes a character: past `max_uncompressed_bytes` (about 89 million characters) it is refused as `TextTooLarge` |
| Styles | the style table is measured before the workbook opens, because calamine copies each style's format, font, fill and border. Excel's own limits are far inside it | |
| Not bounded | | a shared formula is decoded into every cell that uses it before the cap is checked. The worker's memory ceiling stops such a file ([`parser-worker.md`](../05-architecture/parser-worker.md)) |

### INS quarters and tree browsing: what is not verified and what is not built

`get_ins_observations` reads a period written `QUARTERS:n.yyyy` as a quarter, and
`frequency: quarterly` sends its request with no period. This project has not seen INS answer
either form with data: the portal has refused every request since 2026-12-11. A quarterly
answer can therefore be empty for a selection that has quarters. The answer says so in a
caveat, and the specification lists the forms as
[not verified](../02-server-specs/MCP-03-ins-dataportal-3.md#reconnaissance-forms-this-project-has-not-verified).

`availability_only` returns the first and last year INS reports for the requested keys
together. It does not check the keys against the dictionary, and it does not say which years
between the two have a value.

`search_ins_indicators` with `parent` returns at most 50 children and has no offset. To reach
a child past the limit, add a `query` below the same parent.

### State budget: six yearly workbooks, and what they leave out

`tn-publications-mcp` reads six workbooks of the finance ministry and its monthly bulletins, which the
next section is about. The finance laws, the half-yearly reports and the debt brochures are read
[as text](#finance-laws-half-yearly-reports-and-debt-brochures-text-only).

| | |
|---|---|
| A result can still change | The workbooks do not say whether the accounts behind a result are closed. The server tells the assistant so when it connects. |
| Some numbers are named but not served | 1,688 numbers stand in rows without a label. Most compare with the year before, and 344 of them with something else. The answer gives the rows under `left_out`. |
| The figures are the ministry's, with their contradictions | The deficit of the 2014 budget law does not match its own ratio, and foreign borrowing in the budget laws of 2014 and 2015 leaves out a part. The answer says so for both. The tax burden of the results from 2010 to 2018 uses a smaller GDP than the other ratios, and the answer does not say so ([the specification](../02-server-specs/MCP-11-finances-gov-tn-11.md#12-what-is-still-open) has them all). |
| A new layout stops the answer | If the ministry moves a header or a unit, the tool refuses the file and gives its address. No figure is guessed. |

### Monthly budget bulletins: which months, and what is left out

`read_publication_table` reads seven tables of each bulletin from 2018 on. In 35 bulletins tried on
2026-12-28 it read 222 of 245 tables.

| | |
|---|---|
| A month is a running total | The figures run from January to the end of the month. The ministry does not print the month alone, and the program does not work it out. |
| The ministry is late | On 2026-12-28 the newest bulletin was the one for December 2025. No month of 2026 was there. |
| Months that are missing on the ministry's list | Before 2022: January of 2018 to 2021, April and October 2018 (the bulletin of May 2018 covers April), February, October and November 2019, and February 2020. |
| Bulletins before 2018 | They are read as text and not as tables. |
| July 2021 | It is made of pictures: no table of it is read. |
| Single tables that are not read | Non-tax revenue of February and September 2018, treasury operations of February 2025, public debt of March 2020. Bulletins that were not tried may have others. |
| Treasury operations | Begin with the bulletin of December 2021. The earlier ones have no such table. |
| Figures that disagree with their totals | They are left out and named, one by one. In the borrowing table the budget law of 2022 is an example: its parts do not make the printed total. |
| An older month takes longer the first time | The program reads the ministry's list from the newest page on, one request a second, and up to 19 pages for the oldest. |

### Wholesale food prices: one market, and months that are missing

`read_publication_table` reads the monthly file of the wholesale market of Bir El Kassaa. All 46 that open were
read on 2026-12-28, 1,611 rows.

| | |
|---|---|
| They are not shop prices | They are what traders pay, on average over the month, at one market near Tunis. |
| The newest file can be months old | On 2026-12-28 it was that of July 2026. |
| Months that are missing | January to March 2022, and September 2022 to July 2023. The page of August 2024 links a file inside the observatory's own network. For most of them the file of a year later has the figures. |
| Before July 2021 | The site has PDF files and pictures. The answer gives the page, for a person to open. |
| Two files are not comparable | A file gives its month and the same month a year before, and for that month a year before it mostly has another figure than the file of that year: 1,520 of 1,639 figures differ, by 4% in the median. The observatory does not say why. Changes are right within one file. |
| Products are named in Arabic only | As the file spells them. The program does not translate them; the assistant can, and can be wrong. |
| One month a call | A price over five years takes a call for each month. |

### Finance laws, half-yearly reports and debt brochures: text only

`read_publication_text` returns the pages of these PDF files. No table in them is rebuilt.

| | |
|---|---|
| 15 of the 32 finance laws cannot be read | The fonts of those of 2001 to 2007, 2009 to 2011, 2014, 2016, 2017 and 2019 name the wrong letters or none, and the law that amended the one of 2013 is a scan. They are listed with their address, so that a person can read them. All were tried on 2026-12-28. |
| Three publications are found by title | The drafts, presentations and annexes of a law are on the ministry's page and are not offered. The results of bond auctions are not either. |
| Words are found in one document at a time | `find` looks for the words as they are written, in the language of the document: no translation, no synonyms, no plural for a singular. `search` looks in what the publications are about, not in their texts. |
| The half-yearly report of June 2021 is a scan | In those of June 2022 to June 2023 some letters have no name (`�`), and in those of December 2023 to December 2024 `في` stands as `ي زف`. The figures of the pages compared are right. |
| The debt brochures stop at December 2021 | The ministry has put none on its list since. |
| The words of a law are the ministry's file | A vowel sign or a space can be missing from the text, so a lawyer should quote the page. |

### Monthly PDF reports: what can be read exactly

Of the energy report ten tables are given: the primary energy balance, trade in three units, crude oil, gas, the
demand for gas, petroleum products, the electricity produced and the electricity sold. The rest of it is text. The
[yearly energy balances](../02-server-specs/MCP-12-energiemines-gov-tn-12.md#the-yearly-balance) from 2010 to 2025 are read
whole; the ministry's reports on them are text. The full
rainfall reports have two tables, of the regions and of the stations. These tables, and those of the bulletins, were measured on 2026-12-28 on 102 files, and
[ADR-0026](../05-architecture/decisions/ADR-0026-tables-in-pdf-reports.md) decides what is served.
The layouts are added one by one ([MCP-12](../02-server-specs/MCP-12-energiemines-gov-tn-12.md#3-what-a-report-holds)
lists those of the energy report).
These parts cannot be read as figures:

| | |
|---|---|
| Issues that are pictures | 27 of the 30 pages of the budget bulletin of July 2021. |
| Two bulletin pages | The PDF parser fails on them, in the issues of early 2018 and September 2018. |
| The short rainfall list of the last 24 hours | It has the same title as the full report. Of the 151 entries of 2026, all opened on 2026-12-28, 125 are such lists and 26 are full reports. The lists are given as text, all 125 since 2026-12-29. In 27 some words lack a letter. In ten the page prints `خ` for `ط`, such as `خبربة` for `طبربة`, and the text says what the page shows. A list whose font does not say which letters it draws, and is not one this project knows, is refused with its address, because an amount without its station is no answer. |
| The day of a rainfall report | Its title names it, and the list has titles that are wrong: six days of November 2014 stand on it a second time with a report of December, 17 December 2014 has a report of July, and `10 Mai 202` lacks a digit, so 10 May 2020 is not found. In 8 of the 26 full reports of 2026 the title has the last day the report covers and not its own. The report prints both days: the text begins with them, and each column of the tables says which days it counts. A table is refused when its last day is neither the day of the title nor the day before. |
| Some tables of the energy reports of 2017 | They have another form. The balance, trade, crude oil, the demand for gas and the production of electricity are read in all four reports of that year, gas in two of them. No table has the heading of the sales or of the petroleum products. |
| The demand for gas in eleven reports | From January to August 2023 the head of that table still says 2021 and 2022, and in January 2024 it says 2022 for 2023, so nothing tells which years the figures are. The report of December 2019 has a line twice, and that of March 2022 has no heading. |
| Trade in the report of April 2023 | Whose table has no heading in letters. |
| The sales of electricity in three reports of 2020 | February, September and December, whose table has no heading in letters. |
| Figures the publisher prints wrong | In 65 full rainfall reports of 2014 to 2026, 1,808 of 127,765 figures (1.4%) contradict the others on the page and are left out: 1,471 averages of groups of stations, 300 figures of regions and 37 of stations. Most are of last season, in reports of August to November 2026, where the observatory had not brought its averages up to date. No line was refused. In 36 of the 86 energy reports a figure of the electricity available to the local market is not the sum of its parts, and it is left out and named. The 21,809 GWh of 2023 stand again, as 21,809 or 21,810, for 2024 in the reports of 2025 and for 2025 in those of 2026. From June to December 2025 the exports of kerosene are 11 in each of the three units, which the totals beside them do not count. What cannot be right together is left out and named. |
| Lines the ministry left out | The report of March 2024 has no line for the national production of electricity, and eight of 2025 and 2026 have none for the independent producers' gas. The answer lacks them too. |

The counts are in
[the evidence](../07-reference/RECON-2026-12-27.md#6-the-tables-in-the-pdf-reports-can-be-read-exactly).

### Central Bank tables: which ones, and what the bank leaves out

`read_publication_table` reads nine tables of the Central Bank.

| | |
|---|---|
| Only from Tunisia | Abroad the site answers with a page of maintenance. |
| The bank revises | 31 of 354 figures of the external debt differed on 2027-01-01 between its page and its export. They are loans and trade credit of banks and companies. The sums of the export hold. |
| Two units are not printed | Those of the yearly exchange rates and of the external debt. The answer gives them and says so. |
| The other tables of the site are not read | For example those on banks and on money supply. |

### Public tenders: a list without amounts, and no names of persons

![A search with words and dates returns calls for tenders, each with its buyer and last day for offers. The same search on results returns how each tender ended. Asking for one result returns the amounts and the winning company. When the winner is a person, the name is left out and the answer says so.](../assets/diagrams/tender-to-award.svg)

| | |
|---|---|
| Only from Tunisia | The site resets connections from abroad. |
| Amounts stand in one result at a time | The tool does not add up what a town or a ministry spent, because the list has no amounts. |
| A person who won is not named | Companies are. |
| The list is an undocumented part of the site | It can change without notice. The tool then refuses. |

### Foreign trade: single lines, three records, no totals

![Goods leave Tunisia for Spain. Tunisia's statistics institute records them as an export. Spain records them as an import, which Eurostat publishes. UN Comtrade does the same for other countries. The program gives each record with its own unit and says why the two differ. It computes no difference and calls neither record wrong.](../assets/diagrams/trade-two-records.svg)

| | |
|---|---|
| The institute's own file is read only from Tunisia | Eurostat and UN Comtrade answer everywhere. |
| The first year is 2020 | For the institute. Ten digits of the product are not read, because that file has neither country nor month. |
| No total, share or growth is computed | The assistant can add lines up, and can miss one: `total_lines` says how many there are. |
| The records of two countries differ | The answer says why they can. It does not say which is right. |
| UN Comtrade takes few questions in a row without a key | It then refuses for a while. Its terms do not let its data be passed on without permission: who runs this program for others has to ask the UN Statistics Division first. |

### Census of 2024 and household survey: text, never checked against a workbook

`list_publication_issues` lists every file, and `read_publication_text` gives a workbook sheet by sheet.

| | |
|---|---|
| Nobody in this project has opened one of the 65 workbooks | The site answers only in Tunisia, and the probe there cannot fetch a workbook. The reader was tried on workbooks of other publishers and on one made for the test. Check the first figures you use against the file itself. |
| Nothing is interpreted | No unit, no total, no code of a governorate. |
| The raw answers of households | (`.rar`) are listed and not read. |
| The employment survey | It is published as archives only and is not listed. |

### Water cuts: what citizens reported, not what happened

![Citizens report water cuts on the observatory's site. Their reports go into a register with the text each person wrote and a place on a map. The association publishes a post each month with counts by governorate. The program reads only the posts and labels the figures as citizens' reports. It never asks for the register.](../assets/diagrams/water-posts.svg)

`watchwater/monthly-alerts` is the word of an association, not of the water company or a ministry.

| | |
|---|---|
| A cut that nobody reported is not in the figures | They do not say how long a cut lasted or how many people it touched. |
| The smallest area is the governorate | A post names only those with the most alerts. |
| Four months have no post | November 2021, December 2022, March 2023 and July 2023. |
| February to May 2022 | Their figures are in a picture, which is not read. |
| The first line of some posts names the wrong month | The title is right. |

### Election results are not read

The elections authority asks automated programs to leave its files alone. A person can open the reports
([list](../02-server-specs/MCP-18-isie-tn-18.md#2-base-urls-and-files)).

### Three CKAN versions, two of which do not report their version

The portals ran 2.11.7 (openculture, on 2026-12-21), 2.9.7 (data.gov.tn) and 2.10.4 (agridata).
`status_show` omits `ckan_version` on agridata and transport, so the servers detect
capabilities at runtime instead of reading a version number.

Openculture changed version without notice. It ran CKAN 2.5.3, from 2016, which lacks much
of the modern Action API surface. On 2026-12-11 it reported **2.11.7**, behind Caddy, still
serving no HTTPS. Its 9 pinned resources validated, and `culture_live` passed 5 of 5. That
is because capabilities are detected at runtime rather than assumed from the version. On
2026-12-21 its 9 pinned resources were intact again, and `culture_live` passed 5 of 5. A
running server re-probes a portal when its list may be out of date (an hour after the last
probe, or five minutes after a refusal for a missing capability;
[`OBSERVABILITY.md`](OBSERVABILITY.md)), so a portal upgrade is learned without a restart.
The workarounds written for 2.5.3 elsewhere in these docs may no longer be needed; they have
not been re-measured ([`REVERIFY-2026-12-11.md`](../07-reference/REVERIFY-2026-12-11.md)).

## Portals that are unavailable

### Eight sites answer only inside Tunisia, on some days

![Ten Tunisian sites that the programs read were asked. Four answered in Tunis and abroad. Five answered in Tunis and gave no answer to any place abroad that asked, among them the national catalogue and the statistics portal. One, the transport catalogue, answered nowhere.](../assets/diagrams/reach-inside-abroad.svg)

On **2027-01-01** these sites answered a probe in Tunis and no probe abroad
([`REVERIFY-2027-01-01.md`](../07-reference/REVERIFY-2027-01-01.md)):

| Site | Servers that need it |
|---|---|
| `catalog.data.gov.tn` | `tn-opendata-mcp`, `tn-datagovtn-mcp` |
| `dataportal.ins.tn` | `tn-ins-mcp` |
| `www.environnement.gov.tn` | `tn-environnement-mcp` |
| `www.finances.gov.tn`, `www.energiemines.gov.tn`, `www.ins.tn`, `www.marchespublics.gov.tn`, `www.bct.gov.tn` | `tn-publications-mcp` |

The Central Bank's site answers abroad too, with a page of maintenance and HTTP 500.

**What you see.** In Tunisia, nothing. Abroad, a call to one of them ends as `portal_unavailable` on
such a day, or is answered from a cached copy marked `stale`. The message reads like an outage,
because from abroad the two look the same, and it adds *some Tunisian sites answer only inside Tunisia, so
from abroad it may look down and be working*. An assistant that runs the servers in a foreign data centre
is abroad, wherever its user is.

**What to do.** There are two ways in, and [`DEPLOYMENT.md`](DEPLOYMENT.md#from-outside-tunisia) has both: a relay in
Tunisia, which a program on your computer uses only for a silent site (`TN_RELAY_URL`; remove it to switch the relay off),
or the programs themselves served from Tunisia. Both need somebody's machine there, and none is offered to the public
yet. The list of statistics cubes and five lists of places have a dated copy inside the programs, used when nothing else
answers. Otherwise try another day:
the finance and energy ministries answered from abroad on 2026-12-28. Nobody has measured how often the
sites are closed to foreign networks, and the reason is not known.

### Certificates of the publishers of files, and when they expire

Read on 2026-12-28, and the last six on 2027-01-01. No program accepts an expired certificate, so from its date a site that was not
renewed answers `portal_unavailable` with that reason.

| Site | Issued by | Valid until |
|---|---|---|
| `www.finances.gov.tn` | TunTrust Services CA | 2027-01-12 |
| `www.onagri.nat.tn` | Let's Encrypt | 2027-02-28 |
| `www.energiemines.gov.tn` | Sectigo | 2027-06-23 |
| `www.bct.gov.tn` | DigiCert, GeoTrust | 2027-04-07 |
| `www.marchespublics.gov.tn` | TunTrust Services CA | 2027-06-11 |
| `www.ins.tn` | Sectigo | 2027-04-30 |
| `ec.europa.eu` | GlobalSign | 2027-02-15 |
| `comtradeapi.un.org` | DigiCert, GeoTrust | 2027-05-30 |
| `www.watchwater.tn` | Let's Encrypt | 2027-02-01 |

### MCP-02 agridata — expired certificate since 2026-12-26

The certificate of `catalog.agridata.tn` was valid until 2026-12-26 at 07:18 UTC and had not been
renewed on 2027-01-02. No server of this family accepts an expired certificate, so every
agriculture and climate tool answers `portal_unavailable` and says why: *the certificate of
catalog.agridata.tn has run out: invalid peer certificate: certificate expired*. The portal is asked
again every five minutes, and the tools work again as soon as its operator installs a new
certificate. Nothing needs to change here. The certificate names the Observatoire National de
l'Agriculture as its holder ([evidence](../07-reference/RECON-2026-12-27.md#5-the-agriculture-catalogue-could-not-be-compared)).

### MCP-04 transport — unreachable since 2026-10-12

![A timeline of the transport catalogue. 1 August 2026: it answers and holds 136 datasets. 5 October: its last answer. 12 October: it can no longer be reached. 11 and 21 December: still no answer. 1 January 2027: no answer in Tunis either, in four rounds.](../assets/diagrams/transport-outage.svg)

`catalogue-data.transport.tn` last answered the weekly drift run on **2026-10-05**. Every Monday run from 2026-10-12 to 2026-12-07
recorded *transport failure contacting catalogue-data.transport.tn after 5 attempt(s)* (#66).

| Asked | From | Port 443 | Port 80 | `www.transport.tn` |
|---|---|---|---|---|
| 2026-12-11 ([record](../07-reference/RECON-2026-08.md)) | development network | reset after the TLS ClientHello, whatever server name is sent | no connection | 200 |
| 2026-12-21 ([record](../07-reference/REVERIFY-2026-12-21.md)) | development network | reset after about 18 seconds, five times | no connection | 200 |
| 2027-01-01 ([record](../07-reference/REVERIFY-2027-01-01.md)) | a probe in Tunis, four rounds | no answer | | 200 |
| 2027-01-02, 03:10 UTC | development network | no answer in 13 seconds | 503 after 16 seconds | not asked |
| 2027-01-02, 03:11 UTC | a probe in Tunis | no connection | no connection | 403 |

So this is an outage, as far as one network in Tunisia can tell, and not a filter on foreign addresses. The portal's contact is
`opendata-to@transport.tn`; writing to it is item OA-22 of
[`OWNER-ACTIONS.md`](../01-program/OWNER-ACTIONS.md#oa-22-ask-the-transport-portals-contact-about-the-outage).

| What you see | |
|---|---|
| `find_transport_stops`, `find_taxi_lines` | fail with `portal_unavailable`, and say there is no other portal to try: their resources are read by id on this portal alone |
| `list_portals` | transport is unavailable, with the reason and when it was checked |
| The generic tools with `portal: transport` | refused the same way. Here `data-gov-tn` is a real suggestion: the national catalog harvests the transport catalog's metadata |

**What is unverified.** The five pinned transport resources, the 10,902 stops and 1,251 taxi lines
[`TOOL-REFERENCE.md`](TOOL-REFERENCE.md) cites, and the 136-dataset count were all last confirmed on or before 2026-10-05.

**No second source of stops.** The railway company serves a schedule archive with the coordinates of 223 stations. It states no
terms and its calendar ended on 2021-06-30, so it is not read; a request for written terms is part of
[the letters](../01-program/OWNER-ACTIONS.md#oa-57-ask-five-bodies-for-boundaries-lists-and-written-terms) to publishers. `find_transport_stops` stays as it is (#740): its table is pinned, its
refusal says that no other portal serves these files, and it works again on the day the portal does.

**How the outage is tracked.** `portal-drift.yml` counts the failed weeks in the newest issue labelled `portal-unreachable`. On
the third it fails once, opens the issue and labels it P1. [`incident-response.md`](../06-runbooks/incident-response.md) says how to keep or continue a count by hand.

### MCP-03 INS — refused every request from the development network on 2026-12-11

Since some day between 2026-12-07 and 2026-12-11 the portal answers every data request with `IncorrectRequest`.

![A timeline of the statistics portal. 7 December 2026: it still gave data to GitHub's runners. 11 December: every request from the development network is refused with IncorrectRequest. 21 December: refused from both networks, whatever is sent. 1 January 2027: its web pages answer a probe in Tunis and none abroad; a data request from Tunisia has not been tried.](../assets/diagrams/ins-refusal.svg)

| Date | What was asked | Answer |
|---|---|---|
| 2026-12-07 | the weekly run, from GitHub's runners | data |
| 2026-12-11 | every operation, from the development network | `IncorrectRequest`; the home page 403 ([§ 2](../07-reference/REVERIFY-2026-12-11.md)) |
| 2026-12-21 | all four operations, this project's requests, variations, a body that is not XML, an empty body | `IncorrectRequest`, from GitHub's runners too. The web pages 403 or 404. `GET /WebApi/GetStructure` still says "Method not allowed". The cause is not in the request ([§ 11](../07-reference/REVERIFY-2026-12-21.md#11-ins-asked-again-with-varied-requests)) |
| 2027-01-01 | the home page, `/en/Api` and `/fr/DataAnalysis` | 200 to a probe in Tunis, nothing to one abroad ([`REVERIFY-2027-01-01.md`](../07-reference/REVERIFY-2027-01-01.md) § 1) |

That fits a portal that treats foreign networks differently. The data requests are POST requests, which the probe cannot send, so
nobody has seen them answered or refused in Tunisia. One command settles it: item OA-45 of the
[owner page](../01-program/OWNER-ACTIONS.md#oa-45-run-one-request-to-the-statistics-portal-from-tunisia).

**What you see.** With no catalogue in its cache, `tn-ins-mcp` asks the portal for up to 20 seconds. If that ends as
`upstream_rejected` or `portal_unavailable`, it uses the catalogue it recorded on 2026-08-02: 78 cubes with their dimensions and
declared periods, and no observation ([ADR-0017](../05-architecture/decisions/ADR-0017-recorded-ins-catalogue.md)). It remembers
the failure for 60 seconds, so the calls that follow answer at once.

| Tool | Answer |
|---|---|
| `list_ins_cubes`, `describe_ins_cube`, `fetch` | from the recording, with `retrieved_at` 2026-08-02T12:50:11Z, a `stale` caveat and a `partial_coverage` caveat that names the recording. `describe_ins_cube` reports the cube as not readable right now |
| `search` | the same, dated hit by hit, and said in `source_status` and `caveats` |
| `search_ins_indicators`, `get_ins_observations` | they fail, and say that INS is not serving its catalogue either, so the arguments are not the cause |

A cube added or changed since the recording is missing or out of date, and a refusal decided from the recording says so.

### MCP-08 industrie — dead

![A timeline of data.industrie.gov.tn. 1 August 2026: HTTP 500, its database does not answer. 17 August: HTTP 503 on every path. 11 and 21 December: still 503. 1 January 2027: 503 in Tunis as well.](../assets/diagrams/industrie-outage.svg)

The portal answers **HTTP 503 on every path**, with a 798-byte generic maintenance page: no
`<title>`, no *Erreur de la base de données*, no Drupal fingerprint. Eleven consecutive
503s; no scheme, port, method, user-agent or `Host` header reaches anything else. The
program is **parked**. The datasets are served through the national catalog:
`text:industrie` matches 280, and the organisation `ministere-industrie` holds **221**.

The ministry's energy series are among them: electricity, gas, oil and primary energy. So are the
national energy balances of 2010 to 2013, as pictures without text, and of 2015 and 2016, in earlier
editions. The balances of every year from 2010 to 2025 and the energy observatory's monthly reports are on
`www.energiemines.gov.tn`, and `tn-publications-mcp` reads them there
([MCP-12](../02-server-specs/MCP-12-energiemines-gov-tn-12.md)).

Corrected 2026-08-17: `/robots.txt` and `/sitemap.xml` return the same 503 as every other
path, so nothing supports a claim that the web server is up and only the database is down.
The cause is no longer observable from outside. See
[`REVERIFY-2026-08-17.md`](../07-reference/REVERIFY-2026-08-17.md) § 1.4.

### MCP-10 openbaladiati — the domain no longer publishes municipal data

![The assistant finds a municipal dataset through tn-datagovtn-mcp in the national catalog, whose harvested metadata is normal CKAN metadata. The resource download URL points back at openbaladiati.tn or app.openbaladiati.tn. Neither host is on the allowlist, so no request is made and the resource is answered as unsupported, naming the dead host. The related municipal hosts www.commune-metouia.gov.tn and www.commune-jendouba.gov.tn stay on the allowlist.](../assets/diagrams/openbaladiati-access-path.svg)

The domain serves the stock `wp/v2` REST API with 129 routes (137 on 2026-12-11 and again on 2026-12-21), and it is
now a sixteen-post affiliate blog on cosmetics, footwear and real estate. It has zero pages,
zero municipal content, a media library of sixteen images and no CSV, XLSX or PDF.
`app.openbaladiati.tn` is **NXDOMAIN from its own authoritative nameservers**.

Its harvested resources are dead too, so the national catalog offers no fallback: a full
census found **1,194** resources in the national catalog pointing at these hosts (689 CSV,
37 XLSX), and twelve of twelve sampled returned **404**. Both names were taken off the
download allowlist in #209, because an allowlisted name that a third party holds is a host
this server would download from. A resource on either is answered with the dead-host
explanation, without a request, rather than as a policy refusal. See
[`../07-reference/REVERIFY-2026-08-17.md`](../07-reference/REVERIFY-2026-08-17.md) § 1.1–1.2
and issue #59.

### MCP-09 registre — almost no content

The portal lists 6 entries, 3 of them test records, and `?status=open` returns zero. It is
an inventory of *not-yet-open* data, not a data catalog, and does not justify a dedicated
binary at current volume. Re-confirmed 2026-08-17, along with a second inventory nobody had
counted: `/fr/inventaire/etablissements`, holding 2 public organisations.

The host is **flaky, not unreachable**: measured ~17% success, in bursts. Where this project
records it as "unreachable after five attempts", that describes the default retry budget
being exhausted, not the host being absent. Since 2026-08-20 the host has its own budget
(`RetryPolicy::for_host` gives it eight attempts under a 20 s backoff ceiling, chosen to
span a burst rather than to add tries inside one), so that recorded phrasing describes what
the five-attempt default produced, not what a fresh run would. Nothing in this workspace
fetches the host, so the budget follows from the recorded failure shape rather than from a
run that got through. Was issue #62.

## Portal-side security observations

These findings are about the portals themselves, not about this client. Read them before you
point new code at these hosts.

- `www.openculture.gov.tn` answers `user_list` anonymously. Measured 2026-08-06:
  `GET /api/3/action/user_list` returns HTTP **200** there, where the same call returns
  **403** on transport and agridata. No tool in this family calls that endpoint and none
  should; the contents were deliberately not retrieved, so nothing is recorded here about
  what it contains. The status code is the whole finding.

  Report it upstream to the portal operator alongside the TLS-chain issue. Until then, treat
  openculture as a portal that may expose more than it means to: it also serves no HTTPS at
  all, so anything it returns crosses the network in the clear.

- `catalog.data.gov.tn` sits behind a web firewall that blocks some searches. On
  2026-12-11 it answered `fq=spatial_geoName:("Sfax" OR "Safaqis")` with HTTP 500 and a
  "Web Page Blocked … Attack ID: 20000008" page, while the same two names in the other
  order passed: a signature on the request's text, most likely for SQL injection. Tools
  report it as `upstream_rejected`, naming the attack id and saying the request's content
  is the cause, and do not retry it. The place filter sends only names a dataset is filed
  under, which all 24 governorates' groups pass. Details:
  [`REVERIFY-2026-12-11.md`](../07-reference/REVERIFY-2026-12-11.md) § 5.

## Reliability limitations

![The longest time one tool call may take, 600 seconds, cut into its parts. Up to 60 seconds are for waiting for a parser and parsing. Each of the two requests in a row that a call may make has 270 seconds, with its retries, waits and pauses.](../assets/diagrams/call-time-budget.svg)

| Portal | Observed behaviour |
|---|---|
| registre.data.gov.tn | 502 on ~10 consecutive attempts before recovering |
| opendata.interieur.gov.tn | DNS round-robins 3 IPs; intermittent TCP resets; **HEAD requests rejected** |
| dataportal.ins.tn | Transient `503 DNS resolution failure`, succeeded on retry |

The servers retry with backoff. One call has ten minutes, and each of its requests 270 seconds, retries, pauses and
rate-limit waits included (`tn_http::TOTAL_BUDGET`, ADR-0012).

| Case | What you get |
|---|---|
| A portal accepts the connection and never answers | "the 270 s time budget ... was spent", a retryable portal-unavailable answer |
| A `Retry-After` longer than the time left | the answer at once, and no wait |
| A tool that makes more than two requests in a row | it can still reach the 600-second deadline |

The value is provisional until #241 shows how often a second attempt on INS matters.

**Live portal tests must not run in the local gate**: they would produce false failures.

### A name server that never answers makes a call wait ten seconds

A call waits up to ten seconds for a portal's first check and then answers
`portal_unavailable`, which is retryable. The check ends when its requests have failed. How
long that takes depends on how the machine fails to resolve a name.

Measured on 2026-12-22 with `tn-opendata-mcp` in a network namespace, with no proxy
variable, one run each. "Static" is a static Linux build of the 1.2.1 code, and "glibc" is
the same code linked against glibc. With no route, the program of the release archive
answered the first `search` in 2.99 s and the second in 0.00 s.

| The machine | Resolver file | Program | First `search` | Second `search` |
|---|---|---|---|---|
| No route to any name server | The machine's own: two name servers, `timeout:2 attempts:3` | Static | 3.18 s | 0.00 s |
| No route to any name server | One name server, default options | Static | 2.87 s | 0.00 s |
| No route to any name server | One name server, `timeout:1 attempts:1` | Static | 3.03 s | 0.00 s |
| No route to any name server | The machine's own | glibc | 2.99 s | 0.00 s |
| A name server with a route that never answers | One name server, default options | Static | 10.00 s | 10.00 s |
| A name server with a route that never answers | One name server, default options | glibc | 10.00 s | 10.00 s |
| A name server with a route that never answers | One name server, `timeout:1 attempts:1` | Static | 7.90 s | 0.00 s |
| A name server with a route that never answers | One name server, `timeout:1 attempts:1` | glibc | 7.54 s | 0.00 s |

Every call was answered `portal_unavailable`; none hung. With a network, names resolve and
none of this applies.

The silent name server is the case that remains. The resolver waits for it as the resolver
file says, five seconds twice by default, and no deadline is put on that wait: a deadline
would also cut off a slow network that does answer. The check outlasts the ten seconds, and
each call made during it waits them out.

With no route at all, the static programs of 1.0.0 to 1.2.0 waited too: 10.00 s for the
first call and 2.93 to 10.00 s for the second, measured on the 1.2.0 archive the same day. From 1.2.1 a static program asks the operating system whether any name server has
a route before it looks a name up, and refuses the lookup when none has (#518).

## Open unknowns

| Question | State | What is known |
|---|---|---|
| Are CKAN `resource_id` values stable when a file is loaded again? | open | If not, the committed resource maps drift. `resource_map_live` checks the 14 pinned ids (9 on openculture, 5 on transport) in the weekly `portal-drift` run. Openculture was intact on 2026-11-23; transport cannot be checked since 2026-10-12, because the host resets the connection (#66) |
| Does transport's Keycloak hide anything from the tools? | no, probed 2026-08-06 | Anonymous callers see all 136 datasets, and every endpoint the tools use answers 200. `user_list` is refused with 403, as on agridata, which has no Keycloak. Whether private datasets exist cannot be known without an account |
| What rate do the portals allow? | measured 2026-08-06 and 2026-08-15 | All six served 24 requests at once without refusing (`fixtures/portals/characterisation-2026-08-06.json` and `-2026-08-15.json`). The reasons for each number are in `tn_http::RateProfile::for_host`. No portal declares a `RateLimit-*` header |
| Which portals allow calls from a browser? | measured 2026-08-06 | `dataportal.ins.tn` declares `access-control-allow-origin: *`; the other three that answered declare nothing |
| What does the INS `GetData` call answer with? | settled 2026-08-03 | The portal published the request schema at `http://dataportal.ins.tn/en/Api` (404 on 2026-12-21). It answers anything it does not understand with the same 63-byte document |
| What is the address of an interior dataset's page? | settled (M5, #33) | `https://opendata.interieur.gov.tn/fr/catalog/<slug>`, or `/ar/catalog/<slug>` when the French page is a placeholder. `get_interior_dataset` returns it as `source_page`; `interieur_live.rs` passed all 12 tests on 2026-12-21 (ISS-11) |

### Hosts behind the national certificate authority need an anchor of their own

`TunTrust Services CA`, Tunisia's national authority, carries a critical Name Constraints extension with a
`directoryName` subtree. `rustls-webpki` has not implemented that form and must then reject the chain
(RFC 5280 §4.2.1.10); `curl` and OpenSSL accept it. Without the anchor below, a host behind that authority looks as if it
refused the connection.

| | |
|---|---|
| What the client does | `TlsProfile::TunTrust` anchors these hosts at the vendored CA (`crates/tn-http/assets/tuntrust-services-ca.pem`). The `DNS:tn` subtree and both IP exclusions are kept and enforced; only the `directoryName` subtree is dropped. For these hosts it is the *only* anchor trusted, which is narrower than the default store |
| Hosts so far | `catalog.agridata.tn`, `catalogue-data.transport.tn`, `www.marchespublics.gov.tn`, `www.finances.gov.tn` |
| A new `.gov.tn` host | is a candidate until a verifying client has fetched from it |
| Evidence, without a network | `crates/tn-http/tests/tuntrust_chain.rs`, from recorded chains |

Both catalogues were then measured on 2026-08-15. Each served 24 requests at once without a refusal. Their rate stays at
5 requests a second: raising it would take two independent runs, and this is one run through a proxy.

| Portal | Alone, p50 / p95 | 24 at once, p50 |
|---|---|---|
| `catalog.agridata.tn` | 178 / 336 ms | 172 ms |
| `catalogue-data.transport.tn` | 173 / 180 ms | 204 ms |

### `catalog.data.gov.tn` stalled at concurrency 24 on 2026-08-15

Open. The portal was flat to 16 requests at once (p50 167 to 292 ms) and stalled at 24: p50 15,189 ms, with all twenty
requests answered. Two runs on 2026-08-06 saw no such knee. Two other portals climbed to 24 through the same proxy minutes
later, so it is not the network. Its rate of 10 requests a second is below the 16 it held even then.

### No program has been started on Windows or macOS

The programs of version 1.4.0 compile and link for Windows, and type-check for macOS, on the
Linux build machine (2026-12-21). None has been started on either system, and no test has run there. What
was run, and what failed, is in
[COMPATIBILITY.md](../01-program/COMPATIBILITY.md#platforms).

### On macOS and Windows the standard streams are read as before

From 1.2.0 a program on Linux reads and writes anonymous pipes and connected Unix stream
sockets on its event loop, which more than halves a `ping` round trip
([PERFORMANCE.md](PERFORMANCE.md#the-standard-stream-change-in-120)). On macOS and Windows it
uses the blocking handles, as every earlier version did, and a round trip costs what it did in
1.1.0. The faster paths are not enabled there because no program has been started on either
system. The round trip on those systems was not measured.

### A program killed while it serves leaves a socket marked non-blocking

When its standard streams are sockets, a program on Linux marks them non-blocking while it
serves and takes the mark off when it stops because its input ended. A program stopped by a
signal does not take it off. A client that hands a program its own socket, as a client built
on Node does, never sees the mark: it holds the other end. A wrapper script that shares the
socket and goes on using it afterwards would find it non-blocking. `TN_MCP_STDIO=blocking`
never sets the mark ([DEPLOYMENT.md](DEPLOYMENT.md#standard-streams)).

### An answer that is not finished ten seconds after the input ends is dropped

When a client ends a program's input, the program finishes the requests it has read, writes
their answers and stops. It has ten seconds for that, or what `TN_MCP_STDIO_EOF_GRACE_SECS`
says ([DEPLOYMENT.md](DEPLOYMENT.md#when-the-input-ends)). Then it stops with status 0. A call
still running gets no answer, and an answer its reader has not finished taking is cut in the
middle of its line. One line on standard error says how many answers were dropped.

An MCP client reads its answers before it ends the input. A shell pipeline does not: one that
asks for a large file, or pages the output through a program that reads as its user scrolls,
needs the setting raised, to at most 660 seconds.

Three cases differ:

| | |
|---|---|
| A reader that goes away while a call runs | The program learns it from the operating system and stops within about six seconds, or when its time is up if that is sooner. On Windows the output is not watched, and the program learns it when the call's answer fails to be written. |
| An input that ends before the handshake does | The program exits with status 1. |
| A client that reads nothing while the program cannot read on | The program then does not see its input end, and the ten seconds do not start. It reads no further while 1,024 answers to faulty lines, or 16 MiB of them, wait to be written; and, before the handshake, while any answer waits. It goes on when its reader reads, and stops on `SIGTERM`. After a handshake it also stops once three pings in a row have gone unanswered ([DEPLOYMENT.md](DEPLOYMENT.md#pings)). |

### A proxy that rewrites `Host` hides the address a browser used

In remote mode a program serves one origin without it being listed: its own loopback address
([ADR-0019](../05-architecture/decisions/ADR-0019-a-server-is-its-own-origin-on-loopback.md)).
It judges the `Host` header it receives. A reverse proxy that rewrites `Host` to its upstream
address hands the program a loopback `Host` for every request, and the Host allowlist then
checks the proxy's address and nothing else. The own-address rule turns itself off for a
request that carries a forwarding header or a `Sec-Fetch-Site` that is not `same-origin`. A
proxy that adds no forwarding header, in front of a browser that sends no `Sec-Fetch-Site`, is
not seen. The token is still required there, and the edge answers no preflight.

Have the proxy pass `Host` through and list only the public name in `TN_MCP_ALLOWED_HOSTS`
([DEPLOYMENT.md](DEPLOYMENT.md#behind-a-proxy)). The rule is off then.

### The Inspector warns about nullable fields written as a type list

The MCP Inspector's schema check reports no error in the tool schemas and one warning for each
field that may be absent. Such a field is declared with a type list, for example
`["string", "null"]`. That is valid JSON Schema, and the Inspector warns that some model
providers accept a narrower dialect. The schemas keep the spelling: `anyOf` says the same in
more bytes, and dropping `null` would declare a field as always present when it is not. No
client run so far has refused a schema
([OFFICIAL-CONFORMANCE-RUN.md](../07-reference/OFFICIAL-CONFORMANCE-RUN.md#recorded-run-2027-01-02)).

### The official conformance run is a pre-release step

The protocol's conformance suite and the MCP Inspector need Node and two packages from the npm
registry, so `tests/official-conformance/run.sh` is not part of `cargo test` or of the merge
gate. It is run before a release and its result is recorded with its date. Between runs, a
change that breaks a check the suite makes is caught only if a test of this repository makes
the same check.

## Protocol limitations

Dynamic tool registration is not reliable across clients, so the bundled tool surface stays
curated and static.

What is not proven against the MCP specification (revision `2026-07-28`) is listed in
[STANDARDS.md](STANDARDS.md#not-proven-or-not-done). In short: the tasks extension
is not offered, by decision; OAuth is offered as a mode the operator turns on, tested with a
stand-in authorization server and no commercial one, and it takes signed JWT access tokens only
([DEPLOYMENT.md](DEPLOYMENT.md#oauth-mode)); and the official SDK clients and Claude Code were run on
2026-12-21 and the protocol's own conformance suite on 2026-12-22, but no desktop assistant.

The [comparison with the specification's text](../07-reference/SPECIFICATION-COMPARISON.md)
of 2026-12-23 lists the 6 statements that version 1.4.0 meets in part, each with what would
close it. Five follow from a decision and one from the behaviour of the SDK. None is not met.

A subscription carries nothing. `subscriptions/listen` is acknowledged with an empty filter,
cancelled with the reason and closed at once, because no tool list or resource changes while a
server runs
([ADR-0020](../05-architecture/decisions/ADR-0020-subscriptions-pings-and-the-stdio-call-limit.md),
[ADR-0023](../05-architecture/decisions/ADR-0023-stdio-edges-result-metadata-and-the-end-of-a-subscription.md)).

A client of an earlier revision that answers no ping in time loses its session after three in a row.
Over stdio the program then stops, about three and a half minutes after the last ping it
answered with the default settings ([DEPLOYMENT.md](DEPLOYMENT.md#pings)). Over HTTP the session
is ended, four and a half minutes with the default settings, and with it a call that is running
([DEPLOYMENT.md](DEPLOYMENT.md#pings-in-a-session)). `TN_MCP_PING_MISSES=0` turns that off.

Tool calls over stdio are limited to 100 at once and then 50 a second, unless
`TN_MCP_STDIO_CALL_BURST` and `TN_MCP_STDIO_CALL_RPS` say otherwise
([DEPLOYMENT.md](DEPLOYMENT.md)). A call past the limit is refused with a retryable error that
names both settings.

Requests to the portals do not ask for compressed answers. A cold `search_ins_indicators`
downloads 236 KB of uncompressed XML for the indicator dimension. Asking for gzip needs a new
crate and a review of the decompression ratio on the download path; the measured figures are
in [PERFORMANCE.md](PERFORMANCE.md#what-was-examined-and-left-as-it-is).

## Operational consequence

Treat a server whose portal is uncertain as conditional until it is verified. The servers fail closed instead of guessing,
and show upstream drift as a warning rather than an empty result.
