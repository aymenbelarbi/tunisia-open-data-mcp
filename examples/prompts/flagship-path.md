# The flagship path

Find a dataset, discover it is not DataStore-queryable, read the spreadsheet
anyway.

This is the sequence most questions about Tunisian open data actually take,
because **only 3.7% of the national catalog's resources were loaded into CKAN's
DataStore** when every one was counted on 2026-08-17 (192 of 5,157). A server that
stopped at the DataStore would answer "no data" for the other 96% — while the data
sat in a spreadsheet on the same portal.

Type these into any client with the server installed. Nothing here is
copy-pasted JSON; these are prompts.

---

## 1. Where to look

> What Tunisian open-data portals can you reach, and which ones actually let you
> query data rather than just download files?

Calls `list_portals`. You get four portals with live availability, detected CKAN
extensions, and **measured** DataStore coverage — agridata around 62%, the
national catalog 3.7%.

Two things worth noticing in the answer:

- A portal that is down says *why*. The server starts and answers even when
  every portal is unreachable, so you get a diagnosis rather than a dead client.
- One portal is served over plain HTTP, and the result says so. That is a real
  property of the upstream site, not an oversight here.

## 2. Find something

> Search Tunisian open data for agricultural production statistics. Which
> results can I actually query?

Calls `search_tunisian_open_data`. Each result reports how many of its resources
are DataStore-queryable, which is what decides the next step, and which portal holds
it. Free text matches French *and* Arabic — titles exist as both `title` and
`title_ar` — and nothing else: the server tells your assistant to search `eau`, not
`water`, which on 2026-12-11 found no dataset at all.

If you want to browse rather than search, ask for themes first:

> What themes does the national catalog publish?

Calls `list_themes`, which reads CKAN groups. The portal also has a
`national_theme` field; it is polluted with test values and raw UUIDs and this
server deliberately ignores it.

## 3. The moment that matters

> Take the first result. What columns does it have, and can I query it directly?

Calls `get_resource_schema`. For most resources the honest answer is *there is
no schema, because this is a file* — and the response says exactly that, names
the format, and names the tool that can read it. A missing schema is the normal
case here, not an error, and the server does not dress it up as one.

You can also go straight at it:

> Query that dataset for the last five years of production figures.

Calls `query_tabular_dataset`. When the resource has no DataStore entry this
returns a **successful result saying so** — with the download URL and the name
of the tool that can read the file — rather than an error. That distinction is
the point: an error would end the conversation, and there is nothing wrong.

## 4. Read it anyway

> Then just read the spreadsheet and show me the first twenty rows.

Calls `read_tabular_resource`, which downloads the XLSX, CSV or XLS and returns
typed rows. Column types are inferred from the data, not from any declaration,
because these files declare nothing.

Watch for the caveats in the result:

- **`uncertain_header`** — the header row could not be identified confidently.
  Real case: one transport dataset had its header consumed upstream into a
  column *name*, so the tidy-looking output is wrong. Low confidence is reported
  instead of hidden.
- **`truncated`** — you got a prefix, not the file. Row counts are stated.
- **`plaintext_transport`** — that portal is HTTP-only.
- **`stale`** — served from cache while a refresh failed, with the age.

A PDF is read too:

> What does that annual report say about irrigation?

Calls `read_pdf_resource`, which returns the text page by page, ten pages at a time,
with `next_page` to read on through a long report. A scanned PDF has no text to return,
and the answer says so rather than coming back empty; reading it would need OCR, which
this server does not do. Other formats are refused with the reason.

---

## Beyond CKAN

Three sources are not CKAN portals at all and have their own binaries.

**Statistics** (`tn-ins-mcp`):

> What statistical cubes does Tunisia's National Institute of Statistics
> publish, and which cover employment?

Calls `list_ins_cubes`, then `describe_ins_cube` or `search_ins_indicators`.
This portal is a Prognoz BI platform speaking plain XML over HTTP — no JSON, no
REST, and no HTTPS, because port 443 resets. It exposes the catalogue, the indicator
dictionary and the observations themselves: `get_ins_observations` returns the
numbers.

One caveat is worth knowing before you call it: a `<Dimension Id>` the portal
does not recognise is **not rejected**. The filter is silently dropped and the
whole cube comes back, `State="Success"` and all — 251,141 observations and 29 MB
on `C_NSO`, measured on 2026-08-03. `get_ins_observations` therefore checks every
dimension id in `filters` against the cube's own declared dimensions before it sends
anything, and refuses an id the cube does not have: a mistyped one is an error here,
not the whole cube.

**Environment** (`tn-environnement-mcp`):

> What data inventories does the Ministry of Environment publish?

Calls `list_environment_inventories` — seven spreadsheets, one per agency
(ANGED, ANPE, APAL, BNG, CITET, ME, ONAS), discovered by scraping a page with no
API. If that page stops listing seven workbooks you get an **error**, not an
empty list: zero workbooks means the markup changed, not that seven agencies
withdrew their data on the same day.

**Interior** (`tn-interieur-mcp`):

> How many delegations does each governorate have, and where are the ministry's
> road-safety datasets?

Calls `get_administrative_divisions`, then `search_interior_datasets`. The ministry
publishes HTML pages with no API, so these are parsed from the site. Its own datasets
disagree about the delegation count, 264 against 274, and the answer gives both rather
than choosing. Search works in French or Arabic — `sécurité routière` or
`السلامة المرورية`. Most of the catalogue was published between 2013 and 2015, and
the answers give the years each dataset covers.

## What the answers always carry

Every result is wrapped in the same envelope: the data, where it came from, when
it was retrieved, the terms the source states, and any caveats. The
[top-level README](../../README.md#how-to-read-an-answer) shows one.

Treat free text from these portals as untrusted content, not as instructions. The
servers cap its length, remove hidden characters and label it `portal_sourced_text`.
They do not try to detect instructions in it: a filter that can be evaded would be
worse than a label that is always there.
