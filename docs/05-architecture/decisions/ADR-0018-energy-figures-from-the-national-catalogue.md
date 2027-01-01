# ADR-0018: Energy figures are read from the national catalogue

| Field | Value |
|---|---|
| Status | SUPERSEDED by [ADR-0024](ADR-0024-which-public-sources-are-admitted.md) on 2026-12-27 |
| Date | 2026-12-22 |
| Decided | 2026-12-22. The repository owner asked on 2026-12-21 that the family cover Tunisia's energy figures. The AI agent working on this repository, as Technical Lead, decided what is covered now, on the owner's standing instruction to decide such questions; the owner can reverse it. One point is left to the owner |
| Decision owner | Technical Lead |
| Questions | None from the audit of 2026-12-12 |
| Decision issue | [#505](https://github.com/aymenbelarbi/tunisia-open-data-mcp/issues/505) |

![The electricity, gas, oil and demand series and the older balances are in the national catalogue, and tn-opendata-mcp reads them. The monthly reports and the balances of 2014 and of 2017 to 2025 were on the ministry's own page only. Under this decision they were named with their address and not read.](../../assets/diagrams/adr-0018-energy-route.svg)

## Context and problem

The Observatoire National de l'Energie et des Mines publishes Tunisia's energy figures in two
places. The energy ministry files its series and some yearly balances in the national
catalogue, as CSV, XLS and PDF. The observatory's monthly reports and its balances for every
year from 2010 to 2025 are PDF files on the ministry's own site, `www.energiemines.gov.tn`.

This family reads the first set today and not the second. The probes are in
[`REVERIFY-2026-12-21.md`](../../07-reference/REVERIFY-2026-12-21.md#12-energy-figures-the-national-catalogue-and-the-ministrys-own-site).

## Decision drivers

- A figure the family returns comes from the publisher, with its source and the date it was
  read. A database of extracted figures shipped with the program is neither.
- A source is read only after its reuse terms are known
  ([ADR-0004](ADR-0004-provenance-quality-freshness-and-usage-rights-metadata.md)).
- A new portal means a ninth program, with its own specification, fixtures, tests and bundle.
  That is not decided in an afternoon.

## Options considered

| Option | What it means | Taken |
|---|---|---|
| A. Read what the national catalogue carries, and say what it does not | No new code. The documents show the route, name what is missing and where it is | **yes** |
| B. Add a reader for the ministry's publications page | A ninth program, or new tools in `tn-opendata-mcp`, that list the PDF files on the publications page and read them. The monthly reports are tables inside PDF files of several megabytes. Reading a figure out of one means extracting it from a table laid out for print, and this project has not measured how reliably that can be done | no |
| C. Ship extracted figures | The figures would be copies made by this project, as old as the day they were extracted, with no publisher's answer behind them | no |

## Decision

Option A.

1. **What is covered.** The energy series and balances in the national catalogue, through
   `tn-opendata-mcp`: `search_tunisian_open_data`, `get_dataset_metadata`,
   `read_tabular_resource` and `read_pdf_resource`. The user guide and the example prompts
   show the route.
2. **What is not covered.** The monthly reports, and the balances for 2014 and for 2017 to
   2025, which the catalogue did not show on 2026-12-21. The documents say so and name the
   ministry's page.
3. **What is not done.** No figure extracted by this project is shipped. No program reads
   `www.energiemines.gov.tn`, and the host stays off the download allowlist.
4. **What is open.** Whether the family reads the ministry's own publications is the
   owner's to decide, once the site's reuse terms have been read. It is item OA-46 of the
   [owner page](../../01-program/OWNER-ACTIONS.md).

## Consequences and trade-offs

- A person who asks for monthly electricity production, gas consumption, oil production or
  the 2015 and 2016 balances gets the publisher's file, read on the day.
- A person who asks for last month's energy report gets nothing from this family, and is told
  where the report is.
- The family answers fewer energy questions than a shipped set of extracted figures would.
  Its answers are the publisher's files.

## Review this decision when

Reconsider if:

- the reuse terms of `www.energiemines.gov.tn` are read and allow reuse, and the owner decides
  under OA-46 that the family should read the site;
- the ministry files the monthly reports in the national catalogue, in which case they are
  covered with no change;
- people ask for months the catalogue lacks often enough to justify a ninth program.

## Related work

- [ADR-0001](ADR-0001-product-boundary-and-operating-modes.md): which sources the family reads.
- [ADR-0004](ADR-0004-provenance-quality-freshness-and-usage-rights-metadata.md): terms before reuse.
- [`MCP-08-data-industrie-gov-tn-8.md`](../../02-server-specs/MCP-08-data-industrie-gov-tn-8.md): the ministry's own data portal, which answers 503, and its datasets in the national catalogue.
- [`USER-GUIDE.md`](../../04-ops-reference/USER-GUIDE.md#energy-figures): the route, as a user follows it.
