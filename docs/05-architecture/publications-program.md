# The publications program: from a question to a cell

This page is the design of `tn-publications-mcp`, the program for public bodies that publish files on
their own sites. It is for the person who builds or reviews it. **Nothing here is built yet**;
[roadmap #551](https://github.com/aymenbelarbi/tunisia-open-data-mcp/issues/551) gives the order of
work. Why it is one program is decided in
[ADR-0025](decisions/ADR-0025-one-program-for-publishers-of-files.md), and which sources it may read in
[ADR-0024](decisions/ADR-0024-which-public-sources-are-admitted.md).

![The assistant calls a tool of tn-publications-mcp with a publication and a date. The registry finds the publication and its adapter. If the list of issues is not in the cache, the adapter reads the publisher's page through the shared web client and picks the issue. If the parsed file is not in the cache, the file is downloaded and parsed in a separate process. The adapter then checks the layout. When it fits, the answer holds the figures, each with its unit, its year, its status and its cell. When it does not fit, the answer refuses and gives the file's address.](../assets/diagrams/publications-read.svg)

## Contents

- [What it has to do](#what-it-has-to-do)
- [Who does what](#who-does-what)
- [Finding an issue](#finding-an-issue)
- [What is kept, and for how long](#what-is-kept-and-for-how-long)
- [Requests for one call](#requests-for-one-call)
- [When something goes wrong](#when-something-goes-wrong)
- [When this design has to change](#when-this-design-has-to-change)

## What it has to do

Each requirement has a way to check it. "Issue" names the task that builds the check.

| Requirement | Checked by |
|---|---|
| **Correct.** Two independent readers agree on every number served. Refusing is allowed, misreading is not | A test that compares every cell with a second reader's values (issue #576 for the workbooks) |
| **Traceable.** Every value has an address, a place in the file and the time it was read | The output schema and its test (#567) |
| **Quick.** Under one second from the cache | The performance harness ([`PERFORMANCE.md`](../04-ops-reference/PERFORMANCE.md), #571) |
| **Gentle.** One request a second to one site, and no more requests than the table below | Tests that count requests against a local site (#565, #566) |
| **Short.** A default answer under 60,000 characters, any answer under 150,000 | A size test on every recorded file (#567) |
| **Current.** Every answer gives the newest period listed and the time that was checked | A test with a clock set later than the last issue (#566) |
| **Reversible.** One publication can be withheld without touching the others | A test that withholds one and reads another (#566) |
| **Safe.** The files are untrusted: limits on size, time and memory, a separate process, no other host | The limits of [`parser-worker.md`](parser-worker.md) and the tests of the allowlist (#564) |
| **Small.** The tool list stays under 25,000 bytes | The budget in `tests/conformance/tests/protocol.rs` (#571) |

The first answer about a file waits for the publisher. On 2026-12-28 a page and its workbook took
about four seconds, and the energy page and one report about the same. The energy site is not always
that quick: a day earlier, four of nine reports were not complete after 14 seconds. Claude's apps wait
three to four minutes for a tool, depending on the app (its documentation, read on 2026-12-28).

## Who does what

| Part | Does | Never does |
|---|---|---|
| The tools | Check the arguments, call the registry, shape the answer | Know a publisher |
| The registry | Holds the fixed list of publications, and the switch that withholds one | Read a page |
| An adapter, one per publisher | Knows its pages, its titles, its layouts and its notes | Open a socket or parse a file |
| `tn-http` | Makes every request, with the allowed hosts, the pace and the certificates | Follow a link to another host |
| `tn-tabular` | Turns bytes into cells, lines or text, in a worker process | Know what a cell means |

The tools, the registry and the adapters are one module, `publications`, in `crates/tn-html-crawl`.
A new publisher is one adapter, one specification and its recorded files.

## Finding an issue

**The link.** A link on a page is resolved as a browser does it: against the page's `<base href>` when
it has one, and against the page's own address otherwise. The result must be on the publisher's host.
The energy ministry's page has such a base, and without this rule every link on it answers 404.

**The period.** It is read from the title and from nothing else.

| Title | Period |
|---|---|
| `Pluviométrie du 25 décembre 2026` | 2026-12-25 |
| `Mercuriale Bir El Kassaa Juillet 2026` | 2026-07-01 to 2026-07-31 |
| `Conjoncture énergétique à fin août 2026` | 2026-01-01 to 2026-08-31 |
| `Résultats provisoires … à fin Novembre 2025` | 2025-01-01 to 2025-11-30 |

French and Tunisian Arabic month names are read, whatever the accents and capitals. A title with no
readable period keeps its words and has no period: it is never guessed from an upload time or a file
name. When two files cover one period, both are listed, the newer upload first.

**Fewer issues than there should be** is an error. A page that changed its shape must not look like a
publisher that stopped.

## What is kept, and for how long

Nothing is stored on disk and no history is kept
([ADR-0010](decisions/ADR-0010-caching-persistence-and-history.md)).

| Kept in memory | Fresh for | Then served as stale for | Key |
|---|---|---|---|
| The list of issues | 12 hours | 12 hours | the publication |
| A parsed file | 24 hours | 24 hours | its address, with its `ETag` or `Last-Modified` when the site sends one |

A stale answer says so and gives its age. A list that could not be read to the end is never kept. Two
calls for one file share one download. The rules are those of
[`state-and-cache-policy.md`](state-and-cache-policy.md).

## Requests for one call

On an empty cache, from the measurements of 2026-12-27 and 2026-12-28:

| Call | Requests | Why |
|---|---|---|
| A yearly budget series | 2 | the page and the workbook |
| The newest bulletin, energy report, rainfall report or price list | 2 | the list and the file |
| The budget bulletin of a named month | 2 to 20 | the ministry lists ten a page on 19 pages, and its search has no effect. Reading stops when the month is found |
| The rainfall of a named day | 2 | the site's search finds the day |
| The rainfall reports of one year | 2 to 4 | the title search takes a year, 100 a page |

## When something goes wrong

| What happens | What the person sees |
|---|---|
| The site does not answer | The last copy, if it is less than 48 hours old, marked stale; otherwise an error that names the site |
| The page changed its shape | An error that says so, with the page's address |
| The file's layout is unknown | No figure, the place that does not fit, and the file's address |
| A published total does not match its parts | No figure from that table, and the reason |
| A figure we served turns out wrong | The publication is withheld with its reason, the others go on, and a patch release follows. A copy already installed keeps the fault until it is updated, which is why an unknown layout is refused |

## When this design has to change

- More than ten publishers, or a tool list over 25,000 bytes: look for a second program.
- The module passes 4,000 lines or a second program needs it: it becomes a crate.
- A publisher opens an interface: its adapter reads that instead, and the tools stay the same.
- Many people share one hosted server: the pace per site becomes the limit, and a copy on disk has to
  be discussed, which ADR-0010 rules out today.
