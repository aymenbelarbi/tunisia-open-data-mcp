# The publications program: from a question to a cell

The design of `tn-publications-mcp`, the program for public bodies that publish files on their own sites, for the person
who changes or reviews it. Why it is one program is decided in
[ADR-0025](decisions/ADR-0025-one-program-for-publishers-of-files.md), and which sources it may read in
[ADR-0024](decisions/ADR-0024-which-public-sources-are-admitted.md).

| Publisher | What is read |
|---|---|
| Finance ministry | six yearly workbooks, the monthly bulletins, the text of laws, reports and debt brochures |
| Energy ministry | the monthly reports as text and ten tables, the yearly balances |
| Agriculture observatory | the monthly wholesale prices, the daily rainfall reports as tables and text |
| Central Bank | nine tables |
| Procurement portal | open tenders and results |
| Statistics institute, its own site | trade lines, the census, the household survey |
| Eurostat, UN Comtrade | what partners recorded of the trade with Tunisia |
| Water observatory | its posts on what citizens reported |

![The assistant calls a tool of tn-publications-mcp with a publication and a date. The registry finds the publication and its adapter. If the list of issues is not in the cache, the adapter reads the publisher's page through the shared web client and picks the issue. If the parsed file is not in the cache, the file is downloaded and parsed in a separate process. The adapter then checks the layout. When it fits, the answer holds the figures, each with its unit, its year, its status and its cell. When it does not fit, the answer refuses and gives the file's address.](../assets/diagrams/publications-read.svg)

## Contents

- [What it has to do](#what-it-has-to-do)
- [Who does what](#who-does-what)
- [Finding an issue](#finding-an-issue)
- [What is kept, and for how long](#what-is-kept-and-for-how-long)
- [Requests for one call](#requests-for-one-call)
- [When something goes wrong](#when-something-goes-wrong)
- [Adding a publisher](#adding-a-publisher)
- [When this design has to change](#when-this-design-has-to-change)

## What it has to do

Each requirement has a way to check it. The tests named without a folder are in
`crates/tn-publications/tests/`.

| Requirement | Checked by |
|---|---|
| **Correct.** Two independent readers agree on every number served. Refusing is allowed, misreading is not | `every_number_is_served_or_named_as_not_served` in `finances_workbooks.rs` and `every_row_is_a_line_the_second_reader_found` in `finances_bulletins.rs`, against a second reader's values |
| **Traceable.** Every value has an address, a place in the file and the time it was read | `one_call_gives_the_plan_and_the_result_of_2025_and_the_plan_of_2026` in `publications_server.rs` |
| **Quick.** Under one second from the cache | The performance harness ([`PERFORMANCE.md`](../04-ops-reference/PERFORMANCE.md)) |
| **Gentle.** One request a second to one site, and no more requests than the table below | `no_tool_causes_more_requests_than_its_ceiling` and `two_calls_at_once_cause_one_download` in `publications_server.rs`, `the_longest_list_stays_under_the_ceilings` in `publications_monthly.rs` |
| **Short.** A default answer under 60,000 characters, any answer under 150,000 | `five_years_are_the_default_and_the_rest_is_announced` in `publications_server.rs`: under 9,000 characters by default and under 36,000 for every year. `every_table_fits_in_an_answer` in `publications_monthly.rs`: under 20,000 for a table of a bulletin. Texts, measured on 2026-12-28 over 109 documents: the longest ten pages in a row had 54,519 characters, the longest three 17,214 |
| **Current.** Every answer gives its newest column and the time the file was read | `the_last_copy_is_served_with_its_age_and_then_no_more` in `publications_server.rs`. `one_call_gives_the_newest_month_beside_the_year_before` in `publications_monthly.rs` |
| **Reversible.** One publication can be withheld without touching the others | `a_withheld_publication_says_why_and_the_others_go_on` in `publications_server.rs` |
| **Safe.** The files are untrusted: limits on size, time and memory, a separate process, no other host | The limits of [`parser-worker.md`](parser-worker.md), the tests of the allowlist, and a hostile site in `tests/conformance/tests/sanitisation_behaviour_others.rs` |
| **Small.** The tool list stays under 50,000 bytes | The budget in `tests/conformance/tests/protocol.rs`. 38,431 bytes on 2027-01-02, with nine publishers |

The first answer about a file waits for the publisher. On 2026-12-28 a page and its workbook took
about four seconds, and the energy page and one report about the same. The energy site is not always
that quick: a day earlier, four of nine reports were not complete after 14 seconds. Claude's apps wait
three to four minutes for a tool, depending on the app (its documentation, read on 2026-12-28). A month on
the second page of the bulletins once took 130 seconds that day, because the ministry's server left two
requests without an answer for a minute each. The next months took ten seconds.

## Who does what

![A component diagram. The tools take the question, check its arguments and shape the answer. They call the registry, which holds the fixed list of publications and can withhold one. The registry calls the adapter of the publisher, which knows its pages, titles, layouts and notes. The adapter asks tn-http for every page and file, and tn-tabular to turn bytes into cells, lines or text, which for XLS and PDF happens in a worker process. Only tn-http reaches the publishers' sites.](../assets/diagrams/publications-components.svg)

| Part | Does | Never does |
|---|---|---|
| The tools | Check the arguments, call the registry, shape the answer | Know a publisher |
| The registry | Holds the fixed list of publications, and the switch that withholds one | Read a page |
| An adapter, one per publisher | Knows its pages, its titles, its layouts and its notes | Open a socket or parse a file |
| `tn-http` | Makes every request, with the allowed hosts, the pace and the certificates | Follow a link to another host |
| `tn-tabular` | Turns bytes into cells, lines or text, in a worker process | Know what a cell means |

The tools, the registry and the adapters are the crate `tn-publications`. It takes from `tn-html-crawl` how
links are read from a page and how a page that changed is reported.
A new publisher is one adapter, one specification and its recorded files.

## Finding an issue

![A decision tree. If the publisher replaces one file each year, the one link whose name holds the publication's word is taken, and none or two is an error. If the publisher's search finds titles, the month is searched, and the months beside it when the day is not there. Otherwise the pages of the list are read from the newest on until the month or year is found, thirty pages at most. An entry that leads to a page instead of a file costs one more request. The period is read from the title and never guessed.](../assets/diagrams/issue-finding.svg)

**A file that is replaced.** The six workbooks have no issues: each is one file, named after its budget law. No link that
fits, or two of them, is an error.

**A list of issues.** The bulletins, the laws and the brochures each stand on a list of several pages, the
latest upload first. The pages are read from the first on, until the month or year asked for is found. One
later than the newest on the first page needs no other page. The list of wholesale prices is in no order of
time, so a list of its months is made from both its pages. One call reads at most 30 pages; the longest
list had 19 on 2026-12-28.

**A search.** The rainfall reports are some 4,050, one for most days, on 41 pages in no order of time. They are the only
ones the publisher's own search can find: it looks in the titles, whatever the accents. A day is looked for among
the reports of its month, one request. When the month has no such day, the months beside it are searched, so that the
refusal names the nearest day before and after. The newest report stands on the first page of the list. A year is
one search of two to four pages, and without a year the list is that of the newest report's year.

**The link.** A link on a page is resolved as a browser does it: against the page's `<base href>` when
it has one, and against the page's own address otherwise. The result must be on the publisher's host.
The energy ministry's page has such a base, and without this rule every link on it answers 404. The
rule holds for every page this project reads links from. A link that leads to another host is left out.
The agriculture observatory writes its own site under four names, and each of them is read under one.

**A page instead of a file.** An older month of wholesale prices is listed with a page that links its file. That page
is read when the month is asked for, and the one HTML file it links with words is taken.

**The period.** It is read from the title and from nothing else.

| Title | Period |
|---|---|
| `Pluviométrie du 25 décembre 2026` | 2026-12-25 |
| `Mercuriale Bir El Kassaa Juillet 2026` | 2026-07-01 to 2026-07-31 |
| `Conjoncture énergétique à fin août 2026` | 2026-01-01 to 2026-08-31 |
| `Résultats provisoires … à fin Novembre 2025` | 2025-01-01 to 2025-11-30 |

French and Tunisian Arabic month names are read, whatever the accents and capitals. A title with no
readable period keeps its words and has no period: it is never guessed from an upload time or a file
name. An answer that could miss it, such as the newest month, says so in a caveat. When two files cover
one period, both are listed, the newer upload first, and the older is marked
`replaced`.

**Fewer issues than there should be** is an error. A page that changed its shape must not look like a
publisher that stopped.

## What is kept, and for how long

Nothing is stored on disk and no history is kept
([ADR-0010](decisions/ADR-0010-caching-persistence-and-history.md)).

| Kept in memory | Fresh for | Then served as stale for | Key |
|---|---|---|---|
| Where a yearly publication's file is | 12 hours | 12 hours | `publication-file-{publication}` |
| A page of a list of issues | 12 hours | 12 hours | `publication-list-{list}-{number}`, the first part a hash of the list's address, and for every page after the first a hash of the first one's files |
| The file that the page of an older month links | 12 hours | 12 hours | `publication-page-{address}`, a hash of the page's address |
| A parsed file | 24 hours | 24 hours | `publication-{publication}-{address}`, the last part a hash of the file's address, and for a daily report of its day too: one file can stand on the list under two days, and is held against the one asked for |
| The text of a document | 24 hours | 24 hours | `publication-text-{publication}-{address}` |
| A table of the Central Bank | 12 hours | 12 hours | `publication-bank-{table}-{from}-{to}` |
| A list of notices | 5 minutes | never | `publication-notices-{publication}-{question}` |
| One result of a tender | 24 hours | 24 hours | `publication-award-{award}` |
| A year of trade, the lists of names, an answer of a partner's record | 24 hours | 24 hours | `publication-trade-{year}`, `publication-trade-names`, `publication-partner-trade-{publication}-{question}` |

Each page has its own entry, so one that fails stops only what is listed on it. The file's address
is read from the page first, so a copy is never served longer than the page's answer allows: 24
hours. When a document is added, the ones below it move down a page; the hash makes the later pages new
with the first. A file changed under the same address is read again after 24 hours. The `ETag` and
`Last-Modified` of the sites are not used.

A stale answer says so and gives its age. A list that could not be read to the end is never kept. Two
calls for one file share one download. The rules are those of
[`state-and-cache-policy.md`](state-and-cache-policy.md).

## Requests for one call

On an empty cache, from the measurements of 2026-12-27 and 2026-12-28:

| Call | Requests | Why |
|---|---|---|
| A yearly budget series | 2 | the page and the workbook |
| The newest bulletin | 2 | the list and the file |
| The budget bulletin of a named month | 2 to 20 | the ministry lists ten a page on 19 pages, and its search has no effect. Reading stops when the month is found, and at 30 pages |
| The bulletins of one year | 19 | the whole list. It is not in the order of the months everywhere |
| The newest finance law | 2 | the list and the file |
| The finance law of a named year | 2 to 12 | its list has 11 pages of ten |
| Any energy report or yearly balance | 2 | one page lists them all |
| The newest month of wholesale prices | 2 | the list and the file |
| An older month of wholesale prices | 2 to 4 | the list has two pages, and most entries lead to a page that links the file |
| The newest rainfall report, as text | 2 | the list and the file |
| The newest rainfall table | 2 to 7 | the list, and the newest files until one has the table. Most of 2026 are lists of the last 24 hours, and their titles do not say so. Six files are the most |
| The rainfall report of a named day | 2, in September up to 3 | a search for its month, and the file. Three titles of September 2025 have the English name of the month |
| A day without a report | 1 to 3 | the month, and the months beside it when the nearest day is not in it |
| A table of the Central Bank | 1 | the export of the period. A day without a line is found in the same answer |
| A search for tenders, or one result | 1 | the site's own list, or the page of the result |
| Lines of trade from the institute | 1 to 3 | the file of the year, and the two lists of names, which are kept |
| Lines of trade from Eurostat or UN Comtrade | 1 | the source picks them |
| A file of the census or the survey | 2 | the page and the file |
| The water alerts of a month | 2 to 30 | the observatory's list has 29 pages of six posts and no search; the newest month is on the first |
| The rainfall reports of one year | 2 to 4 | the search takes a year, a hundred reports a page |

## When something goes wrong

| What happens | What the person sees |
|---|---|
| The site does not answer | The last copy, up to 24 hours after its page was read, marked stale; otherwise an error that names the site |
| The page changed its shape | An error that says so, with the page's address |
| The file's layout is unknown | No figure, the place that does not fit, and the file's address |
| A total in a bulletin does not match its parts | The total is left out and named, and the rest of the table is given. When most totals of a column fail, no figure from that table |
| A figure we served turns out wrong | The publication is withheld with its reason, the others go on, and a patch release follows. A copy already installed keeps the fault until it is updated, which is why an unknown layout is refused |

## Adding a publisher

Written on 2027-01-01, after nine publishers.

**Before any code**

1. Hold the site against the five tests of [ADR-0024](decisions/ADR-0024-which-public-sources-are-admitted.md). Read its
   `robots.txt` first: the elections authority's closes its files, and that ended the work
   ([MCP-18](../02-server-specs/MCP-18-isie-tn-18.md)).
2. Ask the site from Tunisia as well as from abroad
   ([how](../07-reference/REVERIFY-2027-01-01.md#5-how-to-repeat-it)). Eight sites were open in Tunisia only.
3. Record pages and files from several years, and answer the eight points of the evidence document.

**What to reuse**

| The publisher has | Start from |
|---|---|
| A workbook with years as columns | `finances.rs` |
| Tables in a PDF | `layouts.rs` and `report_table.rs`. A layout names its rows, its columns and the sums that must hold |
| A table in a page | `market_prices.rs`, or `bank.rs` for series asked by date |
| A list of dated files over many pages | `issues.rs` |
| Files of millions of lines | `trade.rs` and [ADR-0029](decisions/ADR-0029-lines-of-trade-by-exact-key.md): the caller names the line |
| A search of its own | `procurement.rs`. Persons are not named ([ADR-0028](decisions/ADR-0028-public-procurement.md)) |
| Texts only | an entry in `registry.rs` with a text kind, and `read_publication_text` |

**What we would do the same way again**

- A second reader that shares no code checks every number of every recorded file. It found what reading by eye did not.
- A row that does not add up is left out and named. No number is guessed.
- The questions are put to an assistant before the release. They found a wrong year, and a word that meant two things
  ([both](../07-reference/ASSISTANT-QUESTIONS.md)).

## When this design has to change

- More than ten publishers, or a tool list over 50,000 bytes: look for a second program. The first limit on the list, 25,000
  bytes, was passed on 2026-12-28 and reviewed on 2027-01-01
  ([ADR-0025](decisions/ADR-0025-one-program-for-publishers-of-files.md#reviewed-on-2027-01-01)).
- A publisher opens an interface: its adapter reads that instead, and the tools stay the same.
- Many people share one hosted server: the pace per site becomes the limit, and a copy on disk has to
  be discussed, which ADR-0010 rules out today.
