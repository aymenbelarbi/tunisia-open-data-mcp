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

The leaf `CN=*.data.gov.tn` is issued by `Sectigo Public Server Authentication CA DV R36`,
but the server presents the unrelated legacy `Sectigo RSA Domain Validation Secure Server
CA` as its intermediate. The chain cannot build. Browsers cope by chasing the AIA
extension; **rustls does not**. This affects MCP-01 and MCP-09.

The servers pin the correct intermediate as an extra trust anchor. **Never disable
certificate verification**: the `Safety guards` step of the local gate
(`./scripts/ci-local.sh`) enforces this. Report the defect upstream to
`opendata@tunisia.gov.tn`; if it is fixed, the pin can be dropped.

The chain was still broken on 2026-12-11 and again on 2026-12-21, for `catalog.data.gov.tn`, `registre.data.gov.tn`
and `opendata.interieur.gov.tn`: an ordinary client (`curl`) fails to build the chain on all
three (exit 60). Two checks watch it:

- The drift run prints `chain complete: yes|no` for each host in its log. A `yes` means the
  pin can be removed for that host. Nothing is filed: someone has to read the run (review
  DOC-13). `portal-drift.yml` schedules it every Monday. In a week when GitHub starts no job,
  it runs when someone runs the live suites by hand
  ([`smoke-tests.md`](../06-runbooks/smoke-tests.md)).
- A TLS handshake does not check an anchor for revocation, so
  `scripts/check-pinned-intermediate.sh` does. It covers both anchors `tn-http` vendors: the
  Sectigo intermediate, and TunTrust Services CA, the only anchor for agridata and
  transport. Each must be signed by its root (Sectigo Public Server Authentication Root R46,
  TunTrust Root CA), identified by its SHA-256 and not by the download's say-so. It must not
  be on that root's CRL. And it must not expire within 180 days. The local gate runs it
  (`./scripts/ci-local.sh`, which needs a network to fetch the two lists); the workflow that
  files an issue on failure does not run. On 2026-12-21 neither anchor was revoked:
  Sectigo's serial `397A66CC2756362E0DAA87CA6EABE3B1`, which expires 2036-03-21, against a CRL
  of one other serial; TunTrust's `601A7C2F6093B7A673DA5F8C9C885F37A75897C0`, which expires
  2039-04-26, against a CRL of four, where it held two on 2026-12-11 (SEC-29).

### `datastore_search_sql` is not used — and no longer returns HTTP 500

The portal's SQL endpoint answered with a 39 KB HTML error page instead of JSON when it was
first recorded on 2026-08-01. **Re-tested 2026-08-17: it works.** `?sql=SELECT 1` answers
HTTP 200 with `"success": true` and a real result set, three times running.

The servers still do not use it. Arbitrary SQL composed by a model is an injection surface,
`read_only.rs` bans the endpoint by name, and MCP-01's SQL guardrail section and the
`sqlguard` crate remain unbuilt. The reason is a design refusal, not an upstream defect.

### Two portals serve no HTTPS at all

`www.openculture.gov.tn` and `dataportal.ins.tn` reset connections on port 443, so all
traffic to them is plaintext. The compiled portal profiles declare this per host, the server
logs it once per host when the first client for it is built, and every result carries a
caveat. The downgrade is never silent.

Over stdio there is no runtime switch to enable plaintext; `TN_REFUSE_PLAINTEXT=1` refuses
it, and those two portals are then unreachable. A remote server refuses plaintext by default
and reaches them only when the operator sets `TN_REFUSE_PLAINTEXT=0` (#371). A redirect from
HTTPS into plaintext is refused whatever the host.

The exposure reaches further than those two portals. The national catalog is HTTPS but
harvests the sector portals, so a resource listed on `catalog.data.gov.tn` frequently
downloads from `http://www.openculture.gov.tn/…`. A caller reading a file from the "secure"
portal can therefore still be reading it in the clear. Since 2026-08-03
`read_tabular_resource` reports the host it fetched, not the portal that listed the
resource: see [`SECURITY-MODEL.md`](../01-program/SECURITY-MODEL.md) § Transport
confidentiality for the defect this corrects and how it is now prevented.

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

Transport's `taxis-collectifs` consumed its header row as a column name, so the field id is
a full line of text and the table is a single-column dump. Header detection must be
heuristic and must report low confidence rather than emit garbage. **It affects all twenty
resources, not one**; see
[the collective-taxi entry](#the-collective-taxi-dataset-is-malformed-on-every-resource-not-one).

On the interior portal's detail pages the `uncertain_header` caveat fires for a table with a
single row, where nothing is left once row zero is read as the header (#294). A table of two
or more rows whose first row is data and which has no header row is not flagged; no recorded
table has that shape.

Openculture has a field id containing a stray space (`Nombre_de _emprunteurs`). Use field
ids verbatim and never reconstruct them.

INS cube names contain literal `&#x9;` tab entities and descriptions contain mojibake (a
stray Arabic combining mark inside the French word `Cِette`).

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

- **The order can differ from the page.** The budget bulletin of December 2025 draws its columns
  from right to left, so its text gives the last year first. No heading is tied to a figure.
  Check a figure against the file before you rely on it.
- **A few numbers are still joined to a neighbour or cut in two.** On 2026-12-28 the text was
  compared with a second PDF reader, number by number, on 48 files that have a text layer:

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

- **Fonts that do not say which letters they draw.** Parts of the budget bulletins of January-February 2018, September 2018 and March 2019 stand as
  `[unreadable]`, and the answer counts them.
- **Fonts that do not name some of their letters.** About four in ten Arabic words of the half-yearly budget
  reports of June 2022, December 2022 and June 2023 lack a letter, and some words of the same three
  bulletins. `�` stands for each missing letter, as in `الب�انات`, and the answer counts these words. A sign
  too narrow for a letter is taken for a dot or a vowel mark and leaves no trace.
- **Fonts that name other letters than they draw.** The text of the finance law of 2019 has `ة` for `ا`, and
  `111 111 219 01` for the `10 702 000 000` on its page. Those of 2010, 2011, 2014 and 2016 have `١` for `ي`. A
  document is refused when a tenth of its Arabic words hold a sign where Arabic never puts it: `ة` or `ى`
  before another letter, or a digit of `٠` to `٩` inside a word. It is refused too when more than half of its
  words lack letters, as in the ministry's file for 2017. No other of 167 kept PDFs comes near either limit.
- **Fonts that name their digits wrongly.** Word 2007 and 2013 can take the names of a font's signs from the text of
  an Arabic line in reverse. Six half-yearly reports of June 2017 to June 2020 are such files: their text said
  `7102` for 2017, and other figures were wrong as well. The digits are now named by their codes, which keep the order
  of the font they come from. Letters of such a font can still be wrong.
- **Fonts that say it wrongly for single letters.** In the half-yearly reports of December 2023, June 2024
  and December 2024, `في` comes as `ي زف`.
  Nothing in the file tells, so nothing is marked.
- **The order of words set far apart.** Each run of words is read from the right. Runs with a wide space between
  them, such as the cells of a table or a heading spread over the page, follow each other as the file draws them.
- **A few brackets.** Of 6,284 brackets that touch a word on one side, in lines with Arabic, 84 face the wrong
  way, most of them because the ministry typed them so.

A caveat names the pages whose Arabic was turned. Compare a quotation with the page itself.

### Some PDFs are refused before they are read

Since 2026-12-07 `read_pdf_resource` measures a PDF before it hands it to the parser,
because the parser's failures on hostile files are aborts, not errors: a 1 MB PDF asked lopdf
for 1 GiB, a form that draws itself overflowed the stack, and four megabytes of empty arrays
became 1.2 GB once parsed. The check refuses these cases, each as `budget_exceeded`:

- Streams that expand past 256 MB (`IngestLimits::max_uncompressed_bytes`), counted on the
  raw bytes before lopdf inflates anything: every stage of a filter chain, what a PNG
  predictor hands the next stage, and each page's contents once per time the page lists them.
- Objects that would take more than 1 GiB once parsed (`IngestLimits::max_parsed_bytes`).
  lopdf holds about 120 bytes for a number, 210 for a dictionary entry and over 600 for an
  empty array, so the scan charges every object a cross-reference entry points to at those
  costs, every entry of an object stream's index, and every cross-reference entry. A table
  that lists one object two hundred times is charged two hundred times, because lopdf holds
  it that many times. Real documents take ten to sixty times their size: measured on
  2026-12-07, a 2.6 MB catalog report 152 MB and the 22 MB PDF specification 268 MB, which
  the charge over-states by a fifth to a quarter.
- Recursion without a bottom: a page tree or form that loops, forms nested more than 32
  deep, a chain of stream lengths that loops or runs more than 16 deep (`/Length 12 0 R`,
  where object 12 is a stream whose length is another object), and a font's character map
  or Type 1 program nested more than 64 deep. Each would recurse until the stack overflowed.
- A character map whose ranges span more than 262,144 codes: the font parser writes out
  every code of a range, so `<00000000> <FFFFFFFF>` is four billion map entries. Four full
  two-byte ranges fit.
- A character map that writes more than 512 bytes for one code: the parser writes a
  code's text out again for every glyph drawn with it; real maps write one to four UTF-16
  units (a ligature, an accented letter). Below that, a page's text still stops at the cell
  cap (32 KiB), marked `[… page truncated]`.
- A file whose structure costs more to check than the file is long, eight times over:
  the scan's own reading, the bytes each decoder consumes included, is capped.
- An encrypted PDF that has a cross-reference stream or an object stream: lopdf decrypts
  it while loading it and inflates its object streams in the same step, and the bytes are
  ciphertext until then, so there is no point at which a size can be checked. The check
  reads whether a file has one from its dictionaries, not from offsets, which a file can
  disguise. Encrypted PDFs with classic `xref` tables are read, with every stream measured
  after decryption. The 22 MB PDF specification is one of them and is read in full.

**A page that would take more than 256 MB to read is skipped, not refused.** It comes back
empty in its place, and the answer says which pages were left out. A page is charged for its
content, every form it draws and every character map and Type 1 program its fonts make the
parser read, at about 600 bytes per drawing operation: 4 MiB of text operators parses to
280 MB, and 4 MiB of `q Q` to 1.2 GB. Text pages are tens of kilobytes, so this catches maps
and engraved drawings, not text. A document whose every page is skipped is refused.

**Pictures cost nothing.** Their data is overwritten before the file is measured or read, because
no text comes from them. Until 2026-12-28 what they expand to was counted, and 14 of 29 monthly
energy reports were refused for it. All 29 are now read, in under half a second and at most
50 MB each.

**A page the parser fails on is left out and named.** It comes back empty in its place, and the
other pages are read. Page 26 of the energy report of March 2020 is one.

Measured on 2026-12-07 against 38 real PDFs (35 from the national catalog, an arXiv paper,
the PDF specification and a W3C sample): no page was skipped and no file was refused as too
costly. Every verdict matched the reader's before the check, but one: the specification,
which is now read. The charges are measured constants for lopdf 0.42; the guard's module
documentation (`crates/tn-tabular/src/pdf_guard.rs`) lists what it does not model, chiefly
CPU time and `cff-parser`.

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

### Most of the national catalog is not row-queryable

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

`read_tabular_resource` expands a sheet into a grid of rows by columns, and refuses one whose
grid would exceed 5,000,000 cells (`tn_tabular::IngestLimits::max_cells`, 120 MB of cell
records, not counting their text). The cap exists for hostile files: a 1,531-byte XLSX
holding `A1` and `XFD1048576` names a grid of 17 billion cells, which would abort the
process (SEC-01). A genuine table can reach the cap too. 100,000 rows and a header, 50
columns wide, is 5,000,050 cells and is refused as `budget_exceeded` with the sheet's span;
the error points you at the download URL. The largest real workbook in the fixtures is 63
rows by 12 columns.

XLSX is streamed, so the cap applies per sheet and after the row and column caps: a cell
past column 512, or more than 100,002 rows below the first occupied row seen, is dropped and
reported, not spanned. Two more XLSX limits close what the cell count does not:

- The text a sheet keeps is charged against the 256 MB byte budget. A cell that names a
  shared string costs about 22 bytes in the file whatever the string's length, so one long
  string named by every cell multiplies. Past the budget the sheet is refused as
  `budget_exceeded`.
- The style table is measured before the workbook opens. calamine copies each style's
  number format, font, fill and border into it when it opens the file. A table whose style
  count times its longest value would pass the budget is refused, unopened. Excel's own
  limits (a format code of 255 characters, 64,000 styles) are far inside it.

Legacy XLS has no streaming reader. calamine expands every sheet when the file is opened, so
for XLS the cap covers all sheets together and counts the blanks inside each sheet's span
(BIFF8 itself stops at 65,536 by 256). A workbook past it is refused before any row is read.

**Text is bounded for XLS before it is copied.** The workbook stream is read before
calamine opens it, and the characters of every string a cell names are summed at three
bytes each. A workbook past `max_uncompressed_bytes` (256 MiB, so about 89 million
characters) is refused as `budget_exceeded` (`TextTooLarge`), unopened; the test file, a
long string named by 60,000 cells in under a megabyte, was a 2.6 GB table and is refused
within 300 MiB. Legitimate workbooks are far under it.

**What this does not bound for XLS:** calamine decodes a shared formula into every cell
that uses it, while it opens the file and before the cap is checked. A small XLS built that
way can still use more memory than its size suggests. A file that does this is stopped by
the worker's memory ceiling and fails the call
([`parser-worker.md`](../05-architecture/parser-worker.md)).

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

- **A result can still change.** The workbooks do not say whether the accounts behind a result are
  closed. The server tells the assistant so when it connects.
- **Some numbers are named but not served.** 1,688 numbers stand in rows without a label. Most
  compare with the year before, and 344 of them with something else. The answer gives the rows
  under `left_out`.
- **The figures are the ministry's, with their contradictions.** The deficit of the 2014 budget law
  does not match its own ratio, and foreign borrowing in the budget laws of 2014 and 2015 leaves
  out a part. The answer says so for both. The tax burden of the results from 2010 to
  2018 uses a smaller GDP than the other ratios, and the answer does not say so
  ([the specification](../02-server-specs/MCP-11-finances-gov-tn-11.md#12-what-is-still-open) has
  them all).
- **A new layout stops the answer.** If the ministry moves a header or a unit, the tool refuses the
  file and gives its address. No figure is guessed.

### Monthly budget bulletins: which months, and what is left out

`read_publication_table` reads seven tables of each bulletin from 2018 on. In 35 bulletins tried on
2026-12-28 it read 222 of 245 tables.

- **A month is a running total.** The figures run from January to the end of the month. The ministry does
  not print the month alone, and the program does not work it out.
- **The ministry is late.** On 2026-12-28 the newest bulletin was the one for December 2025. No month of
  2026 was there.
- **Months that are missing on the ministry's list**, before 2022: January of 2018 to 2021, April and
  October 2018 (the bulletin of May 2018 covers April), February, October and November 2019, and February
  2020.
- **Bulletins before 2018** are read as text and not as tables.
- **July 2021** is made of pictures: no table of it is read.
- **Single tables that are not read:** non-tax revenue of February and September 2018, treasury
  operations of February 2025, public debt of March 2020. Bulletins that were not tried may have others.
- **Treasury operations** begin with the bulletin of December 2021. The earlier ones have no such table.
- **Figures that disagree with their totals** are left out and named, one by one. In the borrowing table the
  budget law of 2022 is an example: its parts do not make the printed total.
- **An older month takes longer the first time.** The program reads the ministry's list from the newest page
  on, one request a second, and up to 19 pages for the oldest.

### Wholesale food prices: one market, and months that are missing

`read_publication_table` reads the monthly file of the wholesale market of Bir El Kassaa. All 46 that open were
read on 2026-12-28, 1,611 rows.

- **They are not shop prices.** They are what traders pay, on average over the month, at one market near Tunis.
- **The newest file was five months old** on 2026-12-28: that of July 2026.
- **Months that are missing:** January to March 2022, and September 2022 to July 2023. The page of August 2024 links a
  file inside the observatory's own network. For most of them the file of a year later has the figures.
- **Before July 2021** the site has PDF files and pictures. The answer gives the page, for a person to open.
- **Two files are not comparable.** A file gives its month and the same month a year before, and for that month a
  year before it mostly has another figure than the file of that year: 1,520 of 1,639 figures differ, by 4% in the
  median. The observatory does not say why. Changes are right within one file.
- **Products are named in Arabic only,** as the file spells them. The program does not translate them; the assistant
  can, and can be wrong.
- **One month a call.** A price over five years takes a call for each month.

### Finance laws, half-yearly reports and debt brochures: text only

`read_publication_text` returns the pages of these PDF files. No table in them is rebuilt.

- **15 of the 32 finance laws cannot be read.** The fonts of those of 2001 to 2007, 2009 to 2011, 2014,
  2016, 2017 and 2019 name the wrong letters or none, and the law that amended the one of 2013 is a scan.
  They are listed with their address, so that a person can read them. All were tried on 2026-12-28.
- **Three publications are found by title.** The drafts, presentations and annexes of a law are on
  the ministry's page and are not offered. The results of bond auctions are not either.
- **Words are found in one document at a time.** `find` looks for the words as they are written, in the
  language of the document: no translation, no synonyms, no plural for a singular. `search` looks in what
  the publications are about, not in their texts.
- **The half-yearly report of June 2021 is a scan.** In those of June 2022 to June 2023 some letters have
  no name (`�`), and in those of December 2023 to December 2024 `في` stands as `ي زف`. The figures of
  the pages compared are right.
- **The debt brochures stop at December 2021.** The ministry has put none on its list since.
- **The words of a law are the ministry's file.** A vowel sign or a space can be missing from the text, so
  a lawyer should quote the page.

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

- **Issues that are pictures.** 27 of the 30 pages of the budget bulletin of July 2021.
- **Two bulletin pages** on which the PDF parser fails, in the issues of early 2018 and September 2018.
- **The short rainfall list of the last 24 hours.** It has the same title as the full report. Of the 151 entries of
  2026, all opened on 2026-12-28, 125 are such lists and 26 are full reports. The lists are given as text, all 125 since 2026-12-29. In 27 some words lack a
  letter. In ten the page prints `خ` for `ط`, such as `خبربة` for `طبربة`, and the text says what the page
  shows. A list whose font does not say which letters it draws, and is not one this project knows, is refused with its
  address, because an amount without its station is no answer.
- **The day of a rainfall report.** Its title names it, and the list has titles that are wrong: six days of
  November 2014 stand on it a second time with a report of December, 17 December 2014 has a report of July, and `10 Mai 202` lacks a digit, so
  10 May 2020 is not found. In 8 of the 26 full reports of 2026 the title has the last day the report covers and not its
  own. The report prints both days: the text begins with them, and each column of the tables says which days it counts. A
  table is refused when its last day is neither the day of the title nor the day before.
- **Some tables of the energy reports of 2017,** which have another form. The balance, trade,
  crude oil, the demand for gas and the production of electricity are read in all four reports of that year, gas in two of them. No table
  has the heading of the sales or of the petroleum products.
- **The demand for gas in eleven reports.** From January to August 2023 the head of that table still says 2021 and
  2022, and in January 2024 it says 2022 for 2023, so nothing tells which years the figures are. The report of
  December 2019 has a line twice, and that of March 2022 has no heading.
- **Trade in the report of April 2023,** whose table has no heading in letters.
- **The sales of electricity in three reports of 2020,** February, September and December, whose table has no
  heading in letters.
- **Figures the publisher prints wrong.** In 65 full rainfall reports of 2014 to 2026, 1,808 of 127,765 figures (1.4%) contradict the
  others on the page and are left out: 1,471 averages of groups of stations, 300 figures of regions and 37 of stations. Most are of last
  season, in reports of August to November 2026, where the observatory had not brought its averages up to date. No line was refused.
  In 36 of the 86 energy reports a figure of the electricity available to the local market is not the sum of
  its parts, and it is left out and named. The 21,809 GWh of 2023 stand again, as 21,809 or 21,810, for 2024
  in the reports of 2025 and for 2025 in those of 2026.
  From June to December 2025 the exports of kerosene are 11 in each of the three units, which the totals beside
  them do not count. What cannot be right together is left out and named.
- **Lines the ministry left out.** The report of March 2024 has no line for the national production of
  electricity, and eight of 2025 and 2026 have none for the independent producers' gas. The answer lacks them too.

The counts are in
[the evidence](../07-reference/RECON-2026-12-27.md#6-the-tables-in-the-pdf-reports-can-be-read-exactly).

### Central Bank tables: which ones, and what the bank leaves out

`read_publication_table` reads nine tables of the Central Bank.

- **Only from Tunisia.** Abroad the site answers with a page of maintenance.
- **The bank revises.** 31 of 354 figures of the external debt differed on 2027-01-01 between its page and its export.
  They are loans and trade credit of banks and companies. The sums of the export hold.
- **Two units are not printed,** those of the yearly exchange rates and of the external debt. The answer gives them and
  says so.
- **The other tables of the site are not read**, such as those on banks and on money supply.

### Public tenders: a list without amounts, and no names of persons

- **Only from Tunisia.** The site resets connections from abroad.
- **Amounts stand in one result at a time.** The tool does not add up what a town or a ministry spent, because the list
  has no amounts.
- **A person who won is not named.** Companies are.
- **The list is an undocumented part of the site** and can change without notice. The tool then refuses.

### Foreign trade: single lines, three records, no totals

- **The institute's own file is read only from Tunisia.** Eurostat and UN Comtrade answer everywhere.
- **The first year is 2020** for the institute. Ten digits of the product are not read, because that file has neither
  country nor month.
- **No total, share or growth is computed.** The assistant can add lines up, and can miss one: `total_lines` says how
  many there are.
- **The records of two countries differ,** and the answer says why they can. It does not say which is right.
- **UN Comtrade takes few questions in a row without a key**, and then refuses for a while. Its terms do not let its data be
  passed on without permission: who runs this program for others has to ask the UN Statistics Division first.

### Census of 2024 and household survey: text, never checked against a workbook

`list_publication_issues` lists every file, and `read_publication_text` gives a workbook sheet by sheet.

- **Nobody in this project has opened one of the 65 workbooks.** The site answers only in Tunisia, and the probe there
  cannot fetch a workbook. The reader was tried on workbooks of other publishers and on one made for the test. Check the
  first figures you use against the file itself.
- **Nothing is interpreted:** no unit, no total, no code of a governorate.
- **The raw answers of households** (`.rar`) are listed and not read.
- **The employment survey** is published as archives only and is not listed.

### Water cuts: what citizens reported, not what happened

`watchwater/monthly-alerts` is the word of an association, not of the water company or a ministry.

- **A cut that nobody reported is not in the figures.** They do not say how long a cut lasted or how many people it touched.
- **The smallest area is the governorate,** and a post names only those with the most alerts.
- **Four months have no post:** November 2021, December 2022, March 2023 and July 2023.
- **February to May 2022 have their figures in a picture,** which is not read.
- **The first line of some posts names the wrong month.** The title is right.

### Election results are not read

The elections authority asks automated programs to leave its files alone. A person can open the reports
([list](../02-server-specs/MCP-18-isie-tn-18.md#2-base-urls-and-files)).

### Three CKAN versions, two of which do not report their version

The portals run 2.11.7 (openculture), 2.9.7 (data.gov.tn) and 2.10.4 (agridata).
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
because from abroad the two look the same. An assistant that runs the servers in a foreign data centre
is abroad, wherever its user is.

**What to do.** Run the server on a computer in Tunisia, or send its requests through a proxy you
operate there (`HTTPS_PROXY`, [`DEPLOYMENT.md`](DEPLOYMENT.md#environment)). Otherwise try another day:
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
renewed on 2027-01-01. No server of this family accepts an expired certificate, so every
agriculture and climate tool answers `portal_unavailable` and says why: *presented a certificate
this client will not accept: invalid peer certificate: certificate expired*. The portal is asked
again every five minutes, and the tools work again as soon as its operator installs a new
certificate. Nothing needs to change here. The certificate names the Observatoire National de
l'Agriculture as its holder ([evidence](../07-reference/RECON-2026-12-27.md#5-the-agriculture-catalogue-could-not-be-compared)).

### MCP-04 transport — unreachable since 2026-10-12

`catalogue-data.transport.tn` last answered the weekly drift run on **2026-10-05**, and has
not answered one since: every Monday run from 2026-10-12 to 2026-12-07 recorded *transport
failure contacting catalogue-data.transport.tn after 5 attempt(s)* (#66). Probed again from
this project's development network on **2026-12-11**
([`RECON-2026-08.md`](../07-reference/RECON-2026-08.md), MCP-04, *2026-12-11*):

- 443 accepts the connection through the proxy and resets it after the TLS ClientHello,
  with the portal's own server name, with another (`www.transport.tn`), and with none. So it
  is not a filter on this one name.
- 80 does not accept a connection: the proxy answers 503 *upstream connect error …
  connection timeout*.
- `www.transport.tn`, on another address in the same network, answers 200 over HTTPS.

On **2026-12-18** `list_portals`, run from the same network, still reported the portal
unavailable: *transport failure contacting catalogue-data.transport.tn after 5 attempt(s):
… client error (Connect): operation timed out*.
On **2026-12-21** the portal still gave no answer: each of five curl requests to
`https://catalogue-data.transport.tn` ended in `Connection reset by peer` after about 18
seconds, the programs' own requests timed out connecting after five attempts, `http://data.transport.tn` on port 80 did not connect (the answer was the proxy's own
503, its connection attempt having timed out), and `https://www.transport.tn/` answered 200
([`REVERIFY-2026-12-21.md`](../07-reference/REVERIFY-2026-12-21.md) § 2).

On **2027-01-01** it gave no answer to a probe in Tunis either, in four rounds, while
`https://www.transport.tn/` answered 200 there ([`REVERIFY-2027-01-01.md`](../07-reference/REVERIFY-2027-01-01.md) § 1). So
this is an outage, as far as one network in Tunisia can tell, and not a filter on foreign addresses. The
portal's contact is `opendata-to@transport.tn`; writing to it is item OA-22 of
[`OWNER-ACTIONS.md`](../01-program/OWNER-ACTIONS.md#oa-22-ask-the-transport-portals-contact-about-the-outage).

**What you see.** `find_transport_stops` and `find_taxi_lines` fail with
`portal_unavailable`. They say there is no other portal to try, because their resources are
read by id on this portal alone. `list_portals` reports transport as unavailable, with the
reason and when it was checked. The generic tools refuse `portal: transport` the same way,
and for those `data-gov-tn` is a real suggestion: the national catalog harvests the
transport catalog's metadata.

**What is unverified.** The five pinned transport resources, the 10,902 stops and 1,251
taxi lines [`TOOL-REFERENCE.md`](TOOL-REFERENCE.md) cites, and the 136-dataset count were
all last confirmed on or before 2026-10-05.

**How the outage is tracked.** `portal-drift.yml` counts the failed weeks in the open issue
labelled `portal-unreachable` and from the third labels it P1. The count was seeded by hand on
2026-12-11 in #66, at 10 failed runs in a row, while GitHub started no job for this
repository. #66 was closed on 2026-12-20, when the step that would settle the cause moved to
the owner page. The workflow ran on 2026-12-21, found no open issue and started a new count at
1 in #488, which was closed the same day after triage. How to keep or continue a count by hand
is in [`incident-response.md`](../06-runbooks/incident-response.md).

### MCP-03 INS — refused every request from the development network on 2026-12-11

On **2026-12-11** every INS operation answered `IncorrectRequest` from this project's
development network, and the portal's home page answered 403, while the weekly run of
2026-12-07 had read data from GitHub's runners. Either INS changed its API or it treats some
networks differently; the record does not settle which, and the client was not changed.
The record of that day says `get_ins_observations` may answer `upstream_rejected`
([`REVERIFY-2026-12-11.md`](../07-reference/REVERIFY-2026-12-11.md) § 2).

On 2026-12-21 every request made still answered `IncorrectRequest` (two operations were
asked, `GetStructure` and `GetDimensionElements`), the home page answered 403
and the API page `/en/Api` answered 404. The weekly runs scheduled on 2026-12-15 and
2026-12-21 did not start
([`REVERIFY-2026-12-21.md`](../07-reference/REVERIFY-2026-12-21.md) § 2).

That evening the drift suites ran once on GitHub's runners, the network that had read INS
data on 2026-12-07, and `GetStructure` answered `IncorrectRequest` there too (§ 10 of the same
record).

Later that day, from 23:06 to 23:15 UTC, every POST the development network sent to
`/WebApi/` answered
`IncorrectRequest`: all four operations, this project's request shapes, variations of
them, a body that is not XML and an empty body. The web pages answered 403 or 404 where
they answered 200 in August. `GET /WebApi/GetStructure` still answered "Method not allowed".
So the cause is not in the request
([§ 11](../07-reference/REVERIFY-2026-12-21.md#11-ins-asked-again-with-varied-requests)
of the same record). The portal has refused since some day between 2026-12-07 and
2026-12-11.

On **2027-01-01** the home page, `/en/Api` and `/fr/DataAnalysis` answered 200 to a probe in Tunis, and
nothing answered a probe abroad ([`REVERIFY-2027-01-01.md`](../07-reference/REVERIFY-2027-01-01.md) § 1). That fits a portal that
treats foreign networks differently. The data requests are POST requests, which the probe cannot send,
so nobody has seen them answered or refused in Tunisia. One command settles it: item OA-45 of the
[owner page](../01-program/OWNER-ACTIONS.md#oa-45-run-one-request-to-the-statistics-portal-from-tunisia).

**What you see.** With no catalogue in its cache, `tn-ins-mcp` asks the portal for one and
waits up to 20 seconds. When that request ends as `upstream_rejected` or
`portal_unavailable`, it uses the catalogue it recorded from the portal on 2026-08-02: 78
cubes with their dimensions and declared periods, and no observation
([ADR-0017](../05-architecture/decisions/ADR-0017-recorded-ins-catalogue.md)). It remembers
the failure for 60 seconds, so the calls that follow answer at once.
`list_ins_cubes`, `describe_ins_cube` and `fetch` answer from it, with `retrieved_at` 2026-08-02T12:50:11Z, a `stale` caveat and a
`partial_coverage` caveat that names the recording and its date. `search` dates each hit the
same way and says so in its `source_status` and `caveats` keys. `describe_ins_cube` reports
the cube as not readable right now. A cube added or changed since the recording is missing or
out of date, and a refusal decided from the recording says so. `search_ins_indicators` and
`get_ins_observations` still need the portal and fail; the failure says INS is not serving
its catalogue either, so the arguments are not the cause.

### MCP-08 industrie — dead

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

| Portal | Observed behaviour |
|---|---|
| registre.data.gov.tn | 502 on ~10 consecutive attempts before recovering |
| opendata.interieur.gov.tn | DNS round-robins 3 IPs; intermittent TCP resets; **HEAD requests rejected** |
| dataportal.ins.tn | Transient `503 DNS resolution failure`, succeeded on retry |

The servers retry with backoff. One upstream request, retries, backoff sleeps and
rate-limit waits included, is bounded by an overall time budget of **270 seconds**
(`tn_http::TOTAL_BUDGET`, `RetryPolicy::total_budget`, ADR-0012): 600 seconds of tool
deadline minus the 60 seconds a parse may wait and run, divided by the two sequential
requests a call may make. A portal that accepts a connection and never answers therefore
fails the request with "the 270 s time budget ... was spent", a retryable
portal-unavailable answer, instead of running every attempt at its full timeout (60 s for
the CKAN hosts, 180 s for INS; five attempts of the latter once reached 15 minutes). A
`Retry-After` longer than the time left is answered at once, not waited for. A tool that
makes more than two sequential requests can still reach the 600-second deadline, which
stays the backstop. The value is provisional until the measurement in #241 shows how often
a second attempt on INS matters.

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

Each entry below is either still open or closed with the date it was settled.

- **INS `GetData` response schema: resolved 2026-08-03.** The portal itself publishes the
  request schema at `http://dataportal.ins.tn/en/Api` (that page answered 404 on
  2026-12-21), pointed to by page 79 of the user
  guide. Twelve guessed payloads had failed before that, and they failed *structurally*: the
  portal answers anything it does not understand with an identical 63-byte document, so
  there was no signal to iterate against. `GetStructure` (78 cubes) and `GetData` are both
  mapped; `get_ins_observations` ships.
- **Interior portal dataset detail-page URL pattern: settled** when `tn-interieur-mcp` was
  built (M5, #33). A dataset's page is `https://opendata.interieur.gov.tn/fr/catalog/<slug>`,
  or `/ar/catalog/<slug>` for the datasets whose French page is a placeholder.
  `get_interior_dataset` reads it and returns it as `source_page`, and `interieur_live.rs`
  (12 tests) reads real pages when it is run. The last recorded run, on 2026-12-21, passed
  all 12 (ISS-11).
- **Whether transport's Keycloak protects any non-public action: probed 2026-08-06.** The
  question as first asked cannot be settled without credentials, so it was replaced with the
  one that matters: *does it withhold anything from the tools this project ships?* No.

  | Portal | `user_list` | `package_search` count | `package_list` |
  |---|---|---|---|
  | transport (Keycloak installed) | **403** | 136 | 136 |
  | agridata (no Keycloak) | **403** | — | — |
  | openculture (no Keycloak) | **200** | — | — |

  Anonymous callers see all 136 transport datasets (`package_search` and `package_list`
  agree), and every Action API endpoint the tools use answers 200. Privileged endpoints are
  restricted, and agridata restricts them identically **without** Keycloak, so this is CKAN's own
  authorisation and not something the extension adds. Whether *private* datasets exist
  beyond the 136 remains unknowable without an account; that is a permanent statement, not
  an open question.
- **Whether CKAN `resource_id` values are stable across xloader re-runs: open.** If they are
  not, committed resource maps will drift silently. The `portal-drift` workflow (weekly when
  it runs) runs `resource_map_live` against the 14 pinned ids (9 on openculture, 5 on
  transport) and reports rather than gates.

  Checked 2026-08-06: the series held zero runs, because Actions had stopped assigning
  runners (#45). Checked 2026-12-07: it has run every Monday since 2026-10-05, nine runs
  to 2026-11-30, each on a real runner (37315530107 to 46479430064). What they show is not
  stability yet: the openculture map validated intact (9 of 9 on 2026-11-23), and the
  transport map has been unverifiable since 2026-10-12, because that host resets the
  connection from GitHub's runners (#66). The workflow's report also listed openculture as
  unreachable on most of those runs, which was a false positive of its own regex (CI-04 in
  #69).
- **Rate limits and CORS policy on all portals: measured 2026-08-06**, two runs,
  `fixtures/portals/characterisation-2026-08-06.json`. Four of six portals answered and all
  four served 24 concurrent requests without refusing; one rate rose (`catalog.data.gov.tn`,
  5 → 10 rps) and three were left where they were for reasons recorded in
  `tn_http::RateProfile::for_host`. **CORS:** `dataportal.ins.tn` declares
  `access-control-allow-origin: *`; the other three declare nothing. **No portal in this
  family declares a `RateLimit-*` header.**

  Completed 2026-08-15, `fixtures/portals/characterisation-2026-08-15.json`: the two
  portals left unmeasured were measured, and **all six now carry evidence**. Both climbed
  the whole ladder to 24 concurrent requests without refusing anything. Neither rate rose:
  see below for why, and `tn_http::RateProfile::for_host` for the reasoning beside each
  number.

### RESOLVED 2026-08-15 — two portals were never unreachable

Two portals, `catalog.agridata.tn` and `catalogue-data.transport.tn`, appeared not to answer
from GitHub's network. They had **refused the connection at concurrency 1** on both
characterisation runs and on the weekly drift run, five retry attempts each, while answering
`curl` from another network the same day. Neither portal refused anything. **This client
refused their certificates**, and nothing in the stack could tell the difference:
`HttpError` had a single variant for every pre-response failure, and the harness collapsed
it further to `Outcome::Transport`, rendered as "connection failed". The retries compounded
the mistake: a rejected certificate cannot succeed on a retry, so five attempts went to a
public service on every call for nothing.

The cause is a Name Constraints extension on `TunTrust Services CA`, marked critical,
carrying a `directoryName` permitted subtree. `rustls-webpki` rejects any chain that
constrains a directoryName. That is deliberate, since RFC 5280 §4.2.1.10 requires a verifier
to either process a critical constraint or reject the certificate, and it has not
implemented that name form. curl and OpenSSL evaluate it and accept.

**The fix.** `TlsProfile::TunTrust` anchors the affected hosts at the vendored CA
(`crates/tn-http/assets/tuntrust-services-ca.pem`) with the constraint set reduced to what
the verifier can evaluate: the `DNS:tn` permitted subtree and both IP exclusions are kept
and enforced; only the `directoryName` subtree is dropped. For those hosts that anchor
is the *only* one trusted, which is narrower than the default store, not wider.

**Three hosts are affected, not two.** On 2026-08-16 a new live test
(`crates/tn-http/tests/live_resource_host_tls.rs`) pointed a verifying client at the
resource-download hosts for the first time, and `www.marchespublics.gov.tn`, a host the
national catalog serves dataset files from, failed with `CertificateRejected`. Its issuer
was confirmed against the peer's own certificate before anything changed: leaf
`CN = www.marchespublics.gov.tn`, `O = PRESIDENCE DU GOUVERNEMENT`, issued by
`TunTrust Services CA`. Same chain, same constraint, same fix; it went unnoticed for nine
days longer than the portals did purely because nobody had ever fetched from it. With
`TlsProfile::TunTrust` it verifies and returns 91,155 bytes.

**A fourth followed on 2026-12-28.** `www.finances.gov.tn` is refused by the ordinary store and
accepted through this anchor. Its chain is recorded in
`fixtures/tls/finances-chain-2026-12-28.pem`, and `crates/tn-http/tests/tuntrust_chain.rs`
reproduces both answers without a network.

The set of affected hosts is not a fixed pair. TunTrust is Tunisia's national CA, so it is
whichever hosts get exercised. Treat any new `.gov.tn` download host as a candidate until a
verifying client has fetched from it.

Vendoring the certificate as an ordinary extra root, the fix that works for
`catalog.data.gov.tn`, does **not** work here: webpki applies a trust anchor's own
constraints exactly as it applies an intermediate's. This was measured four ways before the
workaround was written.

**What works from any network:** both portals verify and answer. The live suites for
agridata (`climate_live`, 5 tests) and transport (`transport_live`, 5 tests) pass, and the
weekly drift job can validate transport's five pinned resource ids.

Both portals were then characterised on 2026-08-15, the same day, once the trust decision
was fixed. Each climbed the full ladder to concurrency 24 without one refusal:

| Portal | Baseline p50/p95 | c=1 p50 | c=24 p50 | Halt |
|---|---|---|---|---|
| `catalog.agridata.tn` | 178 / 336ms | 174ms | 172ms | ladder ran out |
| `catalogue-data.transport.tn` | 173 / 180ms | 175ms | 204ms | ladder ran out |

**Their rates did not change, and that is the finding, not a gap.** 5 rps was a guess; it
is now a floor chosen well below a demonstrated 24. Raising it would need what
`catalog.data.gov.tn` needed to reach 10 (two independent runs from a GitHub runner),
and this is one run from a sandbox behind an HTTPS proxy.

Evidence: `crates/tn-http/tests/tuntrust_chain.rs` reproduces both the rejection and the
fix from a recorded copy of agridata's own chain, with no network at all.

### A measurement that measured this project's own limiter

A first pass at the concurrency ladder was written as a throwaway test using
`PortalClient::for_host`, with `requests_per_second: 50` passed in to keep the limiter out of
the way. `for_host` **overwrites** the rate from `RateProfile::for_host`, so the client ran
at the configured 5 rps with a burst of 10, and the resulting curve looked like a portal
with a serialising backend: p95 rising almost exactly linearly with concurrency
(171 → 343 → 502 → 811ms), p50 flat.

That is the limiter's own shape. Ten requests pass on the burst allowance and the rest wait
200ms each. A control against `catalog.data.gov.tn` looked flat only because its burst is
20 and a rung is 20 requests, so no request ever waited.

The real harness uses `PortalClient::with_profile` for exactly this reason, and says so at
`measuring_client`. A harness that measures a system **through** that system's own governor
measures the governor. Run properly, both portals were flat to 24.

### `catalog.data.gov.tn` stalled at concurrency 24 on 2026-08-15

This observation is open. Run as the control for the measurement above, the portal was flat
to concurrency 16 (p50 167 → 292ms) and then stalled at 24: **p50 15,189ms, with all
twenty requests still answered**. Two runner runs on 2026-08-06 saw no knee at 24 at all.

It is not the network: agridata and transport climbed to 24 flat through the same proxy
minutes later. Whether it is load on the day, a connection limit on the portal, or something
about the pinned-chain path is unknown; one observation is not a diagnosis. Its 10 rps is
unaffected either way, sitting below the 16 it held even then. Re-check it on the next run
rather than acting on it now.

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

- **A reader that goes away while a call runs.** The program learns it from the operating
  system and stops within about six seconds, or when its time is up if that is sooner. On
  Windows the output is not watched, and the program learns it when the call's answer fails
  to be written.
- **An input that ends before the handshake does.** The program exits with status 1.
- **A client that reads nothing while the program cannot read on.** The program then does not
  see its input end, and the ten seconds do not start. It reads no further while 1,024 answers
  to faulty lines, or 16 MiB of them, wait to be written; and, before the handshake, while any
  answer waits. It goes on when its reader reads, and stops on `SIGTERM`. After a handshake it
  also stops once three pings in a row have gone unanswered
  ([DEPLOYMENT.md](DEPLOYMENT.md#pings)).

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
([OFFICIAL-CONFORMANCE-RUN.md](../07-reference/OFFICIAL-CONFORMANCE-RUN.md#recorded-run-version-130)).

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

Treat a server whose portal is uncertain as conditional until it is verified. The servers
fail closed instead of guessing, and surface upstream drift as an explicit warning rather
than an empty result.
