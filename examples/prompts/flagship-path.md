# The flagship path

These prompts take you along the path most questions about Tunisian open data follow: find
a dataset, discover it is not DataStore-queryable, and read the spreadsheet anyway. Type
them into any client with the server installed. They are prompts to type, not JSON to paste.
Under each prompt is the tool the assistant calls and what to look for in its answer.

The path goes through files because **only 4.1% of the national catalog's resources were
loaded into CKAN's DataStore** when every one was counted on 2026-12-21 (215 of 5,241). A
server that stopped at the DataStore would answer "no data" for the other 96%, while the
data sat in a spreadsheet on the same portal.

![The assistant starts with list_portals when it does not know where to look, then finds a dataset with search_tunisian_open_data and reads its description with get_dataset_metadata. If the portal keeps the rows in its database, query_tabular_dataset filters them there. Usually it does not, and the resource is a file: read_tabular_resource downloads and reads a spreadsheet or CSV file, and read_pdf_resource reads a PDF that has a text layer. Every result carries the data, its source, the terms the source states and the caveats.](../../docs/assets/diagrams/tool-sequence.svg)

## 1. Where to look

> What Tunisian open-data portals can you reach, and which ones actually let you
> query data rather than just download files?

The assistant calls `list_portals`. You get five portals with live availability, detected
CKAN extensions and measured DataStore coverage: agridata around 62% (2026-08), the national
catalog 4.1% (2026-12-21).

A portal that is down says why. The server starts and answers even when every portal is
unreachable, so you get a diagnosis rather than a dead client.

One portal is served over plain HTTP, and the result says so. That is a property of the
upstream site, and the server reports it.

## 2. Find something

> Search Tunisian open data for agricultural production statistics. Which
> results can I actually query?

The assistant calls `search_tunisian_open_data`. Each result reports which portal holds it
and how many of its resources are DataStore-queryable, which decides the next step.

Free text matches French and Arabic words and nothing else; titles exist as both `title`
and `title_ar`. So the server tells your assistant to search `eau`, not `water`, which on
2026-12-11 found no dataset at all.

To browse rather than search, ask for themes first:

> What themes does the national catalog publish?

The assistant calls `list_themes`, which reads CKAN groups. The portal also has a
`national_theme` field; it is polluted with test values and raw UUIDs, and the server
ignores it on purpose.

## 3. Learn that the rows are not queryable

> Take the first result. What columns does it have, and can I query it directly?

The assistant calls `get_resource_schema`. For most resources the answer is that there is
no schema, because the resource is a file. The response says so, names the format and names
the tool that can read it. A missing schema is the normal case here, and the server does
not report it as an error.

You can also go straight at it:

> Query that dataset for the last five years of production figures.

The assistant calls `query_tabular_dataset`. When the resource has no DataStore entry, this
returns a successful result saying so, with the download URL and the name of the tool that
can read the file. An error would end the conversation, and nothing is wrong, so it is not
an error.

## 4. Read it anyway

> Then just read the spreadsheet and show me the first twenty rows.

The assistant calls `read_tabular_resource`, which downloads the XLSX, CSV or XLS and
returns typed rows. Column types are inferred from the data, because these files declare
none.

Watch for these caveats in the result:

| Caveat | What it means |
|---|---|
| `uncertain_header` | The header row could not be identified confidently. In one transport dataset the header was consumed upstream into a column *name*, so the tidy-looking output was wrong. Low confidence is reported instead of hidden |
| `truncated` | You got a prefix, not the file. Row counts are stated |
| `plaintext_transport` | That portal is HTTP-only |
| `stale` | Served from cache while a refresh failed, with the age |

A PDF is read too:

> What does that annual report say about irrigation?

The assistant calls `read_pdf_resource`, which returns the text page by page, ten pages at
a time, with `next_page` to read on through a long report.

A scanned PDF has no text to return, and the answer says so rather than coming back empty;
reading it would need OCR, which this server does not do. Other formats are refused with the
reason.

## Sources that are not CKAN portals

Three sources are not CKAN portals at all and have their own binaries.

### Statistics (`tn-ins-mcp`)

> What statistical cubes does Tunisia's National Institute of Statistics
> publish, and which cover employment?

The assistant calls `list_ins_cubes`, then `describe_ins_cube` or `search_ins_indicators`.
This portal is a Prognoz BI platform speaking plain XML over HTTP. It has no JSON, no REST
and no HTTPS, because port 443 resets. It exposes the catalogue, the indicator dictionary
and the observations themselves: `get_ins_observations` returns the numbers.

On 2026-12-21 the portal refused every request. While it does, `list_ins_cubes` and
`describe_ins_cube` answer from the catalogue recorded on 2026-08-02 and say so, and
`search_ins_indicators` and `get_ins_observations` fail.

Know one thing before you call it: a `<Dimension Id>` the portal does not recognise is
**not rejected**. The portal silently drops the filter and returns the whole cube, with
`State="Success"`: 251,141 observations and 29 MB on `C_NSO`, measured on 2026-08-03.

So `get_ins_observations` checks every dimension id in `filters` against the cube's own
declared dimensions before it sends anything, and refuses an id the cube does not have. A
mistyped id is an error here, not the whole cube.

### Environment (`tn-environnement-mcp`)

> What data inventories does the Ministry of Environment publish?

The assistant calls `list_environment_inventories`, which returns seven spreadsheets, one
per agency (ANGED, ANPE, APAL, BNG, CITET, ME, ONAS), found by scraping a page with no API.

If that page stops listing seven workbooks, you get an error, not an empty list. Zero
workbooks means the markup changed; seven agencies did not withdraw their data on the same
day.

### Interior (`tn-interieur-mcp`)

> How many delegations does each governorate have, and where are the ministry's
> road-safety datasets?

The assistant calls `get_administrative_divisions`, then `search_interior_datasets`. The
ministry publishes HTML pages with no API, so these are parsed from the site.

The ministry's own datasets disagree about the delegation count, 264 against 274, and the
answer gives both rather than choosing.

Search works in French or Arabic: `sécurité routière` or `السلامة المرورية`. Most of the
catalogue was published between 2013 and 2015, and the answers give the years each dataset
covers.

### State budget (`tn-publications-mcp`)

> How large was the state budget deficit in 2025, and what does the 2026 budget plan?

The assistant calls `read_publication_table` once, with `finances/public-finance-indicators`. The
answer gives the budget law and the result of 2025 and the budget law of 2026, each with its unit
and its cell in the ministry's workbook.

A plan and a result are different figures. If the assistant gives one number, ask which it is.

### Foreign trade (`tn-publications-mcp`)

> How much extra virgin olive oil did Spain record from Tunisia in each month of 2024?

The assistant calls `get_foreign_trade` once, with `eurostat/trade`, the product code `150920` and the
direction `from_tunisia`. The answer gives twelve lines, each with a quantity in units of 100 kg and a value
in euros, and says that this is Spain's record and not Tunisia's. It works from any country. The
statistics institute's own record, `ins/trade`, answers only inside Tunisia.

### Administrative map (`tn-geo-mcp`)

> Which delegation is the point 35.83 N, 10.64 E in, and what is its official code?

The assistant calls `find_containing_areas` once. The answer names the delegation and its governorate
with the codes of the statistics institute, and says that the outlines are the World Bank's and not
the legal limits. Near a border it names the units on both sides.

It works without a network. It does not turn an address into a point.

> Which schools are within 2 km of that point?

The assistant calls `find_geographic_features` once, with the category `school`. Two publishers have
schools there, the ministry and the city of Sousse, so a school can come twice, each time with its
source. When the national catalogue does not answer, the ministry's list comes from a copy of
2026-12-25, and the answer says so.

## What every answer carries

Every result is wrapped in the same envelope: the data, where it came from, when it was
retrieved, the terms the source states, and any caveats. The
[top-level README](../../README.md#how-to-read-an-answer) shows one.

Treat free text from these portals as untrusted content, not as instructions. The servers
cap its length, remove hidden characters and label it `portal_sourced_text`.

The servers do not try to detect instructions in that text. A filter that can be evaded
would be worse than a label that is always there.
