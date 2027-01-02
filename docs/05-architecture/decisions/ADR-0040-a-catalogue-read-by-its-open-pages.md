# ADR-0040: The culture catalogue is read by the pages its robots file leaves open

| Field | Value |
|---|---|
| Status | ACCEPTED |
| Date | 2027-01-02 |
| Decided | 2027-01-02. The owner decided on 2027-01-01 that the three catalogues whose robots files close `/api/` stay, and that another way to them be found. The AI agent working on this repository decided the rest under the owner's instruction to implement the plan; the owner can reverse it |
| Decision owner | Product Owner |
| Questions | Q057 and Q247 of the audit of 2026-12-12, for access |
| Decision issue | [#811](https://github.com/aymenbelarbi/tunisia-open-data-mcp/issues/811) |

![A flowchart of one question to the culture catalogue. A question about the list is answered from the list the program holds. If that list is less than an hour old it is used as it is; if it is older, one page of the portal's list is read first, and if the portal is silent the answer comes from the held list and says how old it is. A question about one dataset or file reads that dataset's own page. A question about rows reads the whole table and filters it in the program.](../../assets/diagrams/adr-0040-open-pages.svg)

## Context and problem

The robots file of `www.openculture.gov.tn` closes `/api/` to every program. That is the interface every catalogue program
of this project was built on. [ADR-0037](ADR-0037-what-may-be-read-and-what-reachable-means.md) says that a closed path is
not read, and made an exception for three catalogues until another way was found.

The same file leaves four kinds of page open, and they were read from a probe in Tunis and from this project's network on
2027-01-02 ([`WAYS-IN-2027-01-02.md`](../../07-reference/WAYS-IN-2027-01-02.md)):

| Page | What it holds |
|---|---|
| `/catalog.jsonld?page=N` | 100 datasets with their files, the last changed first, and the number of all datasets |
| `/dataset/<number>.jsonld` | one dataset with its files |
| `/datastore/dump/<file>?format=json&limit=&offset=` | rows of a file that is loaded as a table, with the columns and their types |
| `/feeds/group/<theme>.atom`, `/feeds/dataset.atom` | the names of the datasets of a theme, or of all |

They do not hold everything the interface gave. The list and the dataset page give a dataset's number and not its name, no
theme, and not which files are tables. The dump gives no count of the rows that match, and no notes on a column. The search
pages are closed.

## Decision drivers

- A publisher that closes a path is not read there ([ADR-0024](ADR-0024-which-public-sources-are-admitted.md)).
- The tools keep their names, arguments and answers. A person who asks for museums should notice nothing.
- An answer that comes from a list held by the program says how old the list is.
- The catalogue asks for ten seconds between requests. It has 330 datasets and 785 files, 422 of them
  loaded as tables, and has answered 503 on busy days.

## Options considered

| Option | Taken |
|---|---|
| A. Stay on the interface, under the exception | no: there is another way now |
| B. Ask the feeds for each search. They take words, and answer in the order of the search | no: the publisher closed its search pages, and a feed with a query is a search page by another address |
| C. Read the list at every start, before the first answer | no: four pages at ten seconds each, for each start |
| D. Publish the program with a recorded list, and keep it right with one page an hour | **yes** |

## Decision

**What is read**

1. **The culture catalogue is read by its open pages and never under `/api/`.** A test asks every question of the client
   against a portal on a local socket, and fails on a request to a closed path. It leaves the exceptions of ADR-0037, and
   [`tn-relay`](../../06-runbooks/relay.md) refuses its interface too.
2. **The program is published with a recorded list:** the names, themes and publishers of its datasets, and which files are
   tables. `scripts/record-open-catalogue.py` writes it. It holds no contact of a dataset, no row, and no mail address or
   telephone number from a description.

**How the list stays right**

3. **One page is read when the list is an hour old and somebody asks.** The page is sorted by the last change. When it shows
   a dataset that has not changed and the count agrees, everything after it is known already, and the list is right again.
4. **Otherwise the other pages follow, ten seconds apart or more,** one with each later question. A dataset is taken out
   only when every page was read without it.
5. **A silent portal is left alone for five minutes.** A search, the themes and the publishers are then answered from the
   list that is held, and the answer says its age. That is so from the first question on: a server that starts while the
   portal is silent has the recorded list. A question waits eight seconds at most for a page of the list. A server that
   refuses plain HTTP does not answer for this portal at all, because its operator chose not to read it.

**What is answered here instead of there**

6. **The program searches the list itself.** Words in the title, the description, the tags and the names of files count, and
   accents and a plural make no difference. The five counts recorded from the portal's own search in August 2026 came out
   the same, but for the two datasets published since: `festival` 53 for 52, `patrimoine` 45 for 45, `bibliotheque` 31 for
   30, `musee` 18 for 18, `theatre` 8 for 8.
7. **A filter, a sort, a word or a count over rows reads the whole table,** up to 32,000 rows. The longest of the eleven tables that
   the culture tools read had 929 on 2027-01-02. The other 411 tables were asked for their columns and not for their length.
8. **What is not known is said.** A dataset published after the recording has its number for a name, and a caveat says that
   its theme is not known. A search that the program cannot read, such as a range of dates, is refused by name.

**Requests and the crawl delay**

9. **A page that one person's question needs is read at once,** within the program's rate for this host. The ten seconds
   apply between the pages of the list, which no single question needs, and to everything a maintainer records.

## What this does not decide

**The agriculture catalogue stays on its interface for now.** It closes `/api/` too, and leaves the same pages open. Its
certificate ran out on 2026-12-26, so none of its pages can be read and no list can be recorded: no request of these
programs has succeeded there since. [#820](https://github.com/aymenbelarbi/tunisia-open-data-mcp/issues/820) holds the change, for the
day its operator renews the certificate. Its largest table has 40,764 rows, which is above the limit of decision 7.

**The national catalogue stays on its interface.** It opens only its newest 100 datasets
([ADR-0037](ADR-0037-what-may-be-read-and-what-reachable-means.md) decision 3).

## Consequences and trade-offs

- An answer about the list is up to an hour old, or as old as the last reading when the portal is silent. Before, it was
  always new or it failed.
- Searching works while the portal is down. Reading a file or its rows does not.
- The notes that a publisher wrote on a column are gone, because the dump leaves them out.
- Each program that serves the catalogues grows by the recorded list, 0.7 MB.
- Somebody has to record the list again when many new datasets have appeared: each has no theme until then. The weekly run
  says how many there are.

## Review this decision when

- the catalogue opens its interface, or closes one of these pages;
- more than ten datasets have no theme;
- the agriculture catalogue has a valid certificate.

## Related work

- It ends one exception of [ADR-0037](ADR-0037-what-may-be-read-and-what-reachable-means.md) (decision 3).
- Recorded data inside a program has precedents in [ADR-0017](ADR-0017-recorded-ins-catalogue.md),
  [ADR-0032](ADR-0032-recorded-geographic-data.md) and [ADR-0039](ADR-0039-route-to-tunisian-sites-from-abroad.md).
