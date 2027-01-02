# ADR-0025: One program for publishers of files

| Field | Value |
|---|---|
| Status | ACCEPTED |
| Date | 2026-12-28 |
| Decided | 2026-12-28. The owner asked for the plan on 2026-12-27 and told the AI agent working on this repository to go ahead with it on 2026-12-28. The agent, as Technical Lead, decided the structure; the owner can reverse it |
| Decision owner | Technical Lead |
| Amended by | [ADR-0036](ADR-0036-what-a-geographic-answer-computes.md), 2027-01-01: for geographic answers only, two values may be compared |
| Questions | None from the audit of 2026-12-12 |
| Decision issue | [#555](https://github.com/aymenbelarbi/tunisia-open-data-mcp/issues/555) |

![The assistant uses one set of tools. The program looks the publication up in a registry, which names the adapter of its publisher. The adapter knows the pages, titles and table layouts. It never opens a connection or a file itself: the shared web client fetches and the separate reader process parses. A new publisher adds an adapter and no tool.](../../assets/diagrams/adr-0025-one-program.svg)

## Context and problem

[ADR-0024](ADR-0024-which-public-sources-are-admitted.md) admits publishers that put files on their
own sites: workbooks, PDF reports, HTML tables. Three come first, and more are planned. Until now a
source that is not a catalogue got a program of its own. Three more programs would mean three
installs, three lists of tools in the assistant's context and three copies of the same work: find
the issue, download it, read its table, say where the figure came from.

## Decision drivers

- Every question ends in one cell: a value, its unit, its period, its status and the file it came
  from. The program needs four steps and no more: list what is published, pick the issue, read the
  table, point to the cell.
- Each tool list is read into the assistant's context at every start. The bundle's list already has
  a budget of 96,750 bytes.
- `tn-http` is the only crate that contacts a publisher, and `tn-tabular` the only one that parses
  files. That stays so.
- One publisher's trouble must not stop the others.

## Options considered

### Where the tools live

| Option | Installs | Tool list | Upkeep | Room for more publishers |
|---|---|---|---|---|
| A. New tools in `tn-opendata-mcp` | none | added to a list that is already large | catalogues and files mixed in one server | no |
| B. One program per publisher | three, then more | the same tools three times | three copies | no |
| **C. One program, `tn-publications-mcp`, one adapter per publisher (chosen)** | one | the tools once | one file per publisher | yes |

### Where the code lives

| Option | For | Against |
|---|---|---|
| A. A new crate | its limits are visible in the build | one consumer; [`crate-boundaries.md`](../crate-boundaries.md) asks for two, or for a limit that must be enforced |
| **B. A module `publications` in `tn-html-crawl` (chosen)** | the crate already serves two sites that have no interface, and depends on the client, the cache and the table readers | it grows from 8,359 lines |
| C. Inside `tn-environnement-mcp` | no new program | its name and its four tools promise something else |

## Decision

1. **One program.** `tn-publications-mcp` serves every publisher of files, over stdio on the
   person's own computer first, or over Streamable HTTP for those who host it, like the others.
2. **One module, one adapter per publisher.** The module holds the registry of publications, the
   adapters and the tools. An adapter knows its pages, its titles and its table layouts. It never
   opens a socket and never parses a file itself. The module moves to a crate of its own when a
   second program needs it or when it passes 4,000 lines.

   It passed them on 2026-12-28 with the monthly bulletins, and moved to `crates/tn-publications` the
   same day, before the second publisher joined. The new crate depends on `tn-html-crawl` for reading
   the links of a page and for the wording of a failure.
3. **Six read-only tools, four of them in the first release.**

   | Tool | Returns |
   |---|---|
   | `list_publications` | what is published: id, publisher, what it measures, how often, first and last period, newest issue |
   | `list_publication_issues` | the issues of one publication, the latest upload first; it joins with the first publication that has more than one issue |
   | `read_publication_table` | one table of one issue, with units, periods, status and the place of each cell |
   | `search`, `fetch` | the pair a research client expects |
   | `read_publication_text` | the text of a few pages, when a table cannot be read safely; it joins with the first PDF publication |

   `publication` is a closed list in the schema and `issue` is a date the assistant can write
   itself, so a usual question takes one call.

   Until the server was built, this item said five tools in the first release. The six yearly
   workbooks have one issue each, so a tool that lists issues, and the arguments `issue` and `table`,
   would have had one valid value. They joined with the monthly bulletins (#577) on 2026-12-28, and
   adding them changed nothing for a client. The issues come in the publisher's order: sorting them
   by period would take the whole list, 19 requests at the finance ministry, for every question.
4. **No tool per subject.** There is no `get_budget` and no `get_rainfall`.
   [ADR-0011](ADR-0011-contract-versioning-capability-surface-and-mcp-features.md) admits one only
   when the general tools cannot give the same answer.
5. **Nothing is computed.** No totals, comparisons, forecasts or joins between publishers
   ([ADR-0005](ADR-0005-query-and-analytical-execution-model.md)), and no
   stored copy of the files ([ADR-0010](ADR-0010-caching-persistence-and-history.md)).
   `first_year` picks the columns to show, and the answer says how many it left out. It selects by
   a label of the table and compares no value, so it is not the row filter ADR-0005 rules out.
6. **A figure is refused rather than guessed.** A table whose own totals do not add up, or whose
   columns cannot be placed, is not returned as figures. The answer says so and offers the page
   text.
7. **Each publication can be withheld alone,** by one entry in the registry, without touching the
   others.

The six questions of [`CONTRIBUTING.md`](../../../CONTRIBUTING.md) for a new tool, for all six:

| Question | Answer |
|---|---|
| Which layer owns it? | A per-source tool for sources that are not CKAN; `search` and `fetch` are the adapter |
| Which existing tool could this be? | None: the catalogue tools take a catalogue's resource id, and these files are in no catalogue. `read_tabular_resource` returns a sheet as it stands, without years, units or status |
| Which verb? | `list`, `read`, `search` and `fetch`; no new verb |
| Which golden files? | A new file per folder under `tests/conformance/golden/`, and the tool surface |
| Which contract fields? | The result envelope, the caveats, the `terms` block and the field classes; `publisher_kind` is new |
| Is it documented where it is described? | The specification MCP-11, the tool reference, the query capabilities and the changelog, in the change that builds it |

## Consequences and trade-offs

- One install covers every later publisher, and a new one adds no tool to the assistant's context.
- A person who wants rainfall alone also gets the budget in the list of publications.
- The program's name says how the data is published, not what it is about. Its description and its
  instructions have to name the subjects, and [#616](https://github.com/aymenbelarbi/tunisia-open-data-mcp/issues/616)
  tests on 60 questions whether an assistant picks it.
- `tn-html-crawl` holds three servers. Its name fits less well with each.
- A publicly hosted address would be easier to try. It would send every user's requests to the
  ministries from one place and cost money each month. It is not decided here.

## Review this decision when

- the program passes ten publishers, or its tool list passes 25,000 bytes;
- a second program needs the crate;
- the trial of #616 shows that an assistant does not find the program.

## Reviewed on 2027-01-01

The list of tools passed 25,000 bytes with the finance laws, on 2026-12-28, and the program now has eight publishers and
eight tools. The program stays one:

- its list is under 40,000 bytes, and that of `tn-opendata-mcp` has been over 75,000 since the first release;
- a second program would repeat `list_publications`, `search` and `fetch` in the assistant's context;
- the new subjects, trade and tenders, needed a tool each, whichever program holds it.

The next review is at more than ten publishers or 50,000 bytes.

## Related work

- [`RECON-2026-12-27.md`](../../07-reference/RECON-2026-12-27.md): what the three sites answer.
- [Roadmap #551](https://github.com/aymenbelarbi/tunisia-open-data-mcp/issues/551) and
  [epic #563](https://github.com/aymenbelarbi/tunisia-open-data-mcp/issues/563).
