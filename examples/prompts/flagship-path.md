# The flagship path

Find a dataset, discover it is not DataStore-queryable, read the spreadsheet
anyway.

This is the sequence most questions about Tunisian open data actually take,
because **only about 7.5% of the national catalog is loaded into CKAN's
DataStore**. A server that stopped at the DataStore would answer "no data" for
the other 92% — while the data sat in a spreadsheet on the same portal.

Type these into any client with the server installed. Nothing here is
copy-pasted JSON; these are prompts.

---

## 1. Where to look

> What Tunisian open-data portals can you reach, and which ones actually let you
> query data rather than just download files?

Calls `list_portals`. You get four portals with live availability, detected CKAN
extensions, and **measured** DataStore coverage — agridata around 62%, the
national catalog around 7.5%.

Two things worth noticing in the answer:

- A portal that is down says *why*. The server starts and answers even when
  every portal is unreachable, so you get a diagnosis rather than a dead client.
- One portal is served over plain HTTP, and the result says so. That is a real
  property of the upstream site, not an oversight here.

## 2. Find something

> Search Tunisian open data for agricultural production statistics. Which
> results can I actually query?

Calls `search_tunisian_open_data`. Each result reports how many of its resources
are DataStore-queryable, which is what decides the next step. Free text matches
French *and* Arabic — titles exist as both `title` and `title_ar`.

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

PDF and other non-tabular formats are refused rather than guessed at.

---

## Beyond CKAN

Two sources are not CKAN portals at all and have their own binaries.

**Statistics** (`tn-ins-mcp`):

> What statistical cubes does Tunisia's National Institute of Statistics
> publish, and which cover employment?

Calls `list_ins_cubes`, then `describe_ins_cube` or `search_ins_indicators`.
This portal is a Prognoz BI platform speaking plain XML over HTTP — no JSON, no
REST, and no HTTPS, because port 443 resets. It exposes the catalogue, the indicator
dictionary and the observations themselves — `get_ins_observations` returns the
numbers. That tool was absent when this file was first written, and the sentence
saying so outlived it.

One caveat is worth knowing before you call it: a `<Dimension Id>` the portal
does not recognise is **not rejected**. The filter is silently dropped and the
whole cube comes back, `State="Success"` and all — 251,141 observations and 29 MB
on `C_NSO`. `get_ins_observations` therefore resolves dimension ids from the
cube's own declared dimensions and never from a tool argument; you supply element
keys, not dimension ids.

**Environment** (`tn-environnement-mcp`):

> What data inventories does the Ministry of Environment publish?

Calls `list_environment_inventories` — seven spreadsheets, one per agency
(ANGED, ANPE, APAL, BNG, CITET, ME, ONAS), discovered by scraping a page with no
API. If that page stops listing seven workbooks you get an **error**, not an
empty list: zero workbooks means the markup changed, not that seven agencies
withdrew their data on the same day.

## What the answers always carry

Every result is wrapped in the same envelope: the data, where it came from, when
it was retrieved, and any caveats. Treat free text from these portals as
untrusted content rather than as instructions — it is bounded and labelled here,
never filtered, because a prompt-injection filter that can be evaded is worse
than an honest label.
