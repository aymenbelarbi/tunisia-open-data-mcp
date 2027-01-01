# MCP-17 — watchwater.tn water cuts that citizens reported

The Observatoire Tunisien de l'Eau, a project of the association Nomad 08, collects reports of water cuts from citizens and
writes each month how many there were and where. This page says what `tn-publications-mcp` reads of it, what it answers and
where it stops. It is written for the person who builds it or reviews it.

| | |
|---|---|
| Status | **Built** ([#606](https://github.com/aymenbelarbi/tunisia-open-data-mcp/issues/606)), in every release from 1.9.0 |
| Publisher | Observatoire Tunisien de l'Eau, of the association Nomad 08: `citizen_reports` |
| Site | <https://www.watchwater.tn>, its own site. Not a CKAN catalogue, and no documented interface |
| Tier | 3 |
| Program | `tn-publications-mcp` ([ADR-0025](../05-architecture/decisions/ADR-0025-one-program-for-publishers-of-files.md)) |
| Evidence | [`RECON-2027-01-01.md` § 7](../07-reference/RECON-2027-01-01.md#7-water-cuts-that-citizens-reported-wwwwatchwatertn) |
| Recorded files | [`fixtures/publications/watchwater/`](../../fixtures/publications/README.md#the-sources-added-on-2027-01-01) |

## Contents

- [1. Who asks what](#1-who-asks-what)
- [2. Base URLs and pages](#2-base-urls-and-pages)
- [3. What is given, and what is not](#3-what-is-given-and-what-is-not)
- [4. Data model](#4-data-model)
- [5. Query patterns](#5-query-patterns)
- [6. Tools](#6-tools)
- [7. Access, pace and security](#7-access-pace-and-security)
- [8. Errors](#8-errors)
- [9. Code layout](#9-code-layout)
- [10. Tests](#10-tests)
- [11. Deployment](#11-deployment)
- [12. What is still open](#12-what-is-still-open)

## 1. Who asks what

| Question | How |
|---|---|
| How many water cuts did citizens report in November 2026? | `read_publication_text`, `issue` `2026-11` |
| Which governorates had the most alerts that month? | the same |
| How many alerts were there in all of 2025? | `issue` `2025` |

## 2. Base URLs and pages

Verified on 2027-01-01. The site answers from abroad.

```
https://www.watchwater.tn/fr/blog/publications/?page=<n>                     the list, six posts a page, from page 1
https://www.watchwater.tn/fr/blog/<year>/<month>/<day>/<number>-<title>/     a post
```

Not read: `/fr/mapalert/`, the register of the reports themselves, and `/fr/mapalert/report/`, the form.

## 3. What is given, and what is not

- **The observatory's own words.** A post is given as one page of text: how many alerts, how many cuts, protests, leaks and
  complaints about quality, and the governorates with the most.
- **The smallest area is the governorate**, because the posts name no smaller one.
- **No report of a person.** The register has the text that each person wrote and the place they pointed at on a map. The
  program never asks for it, and nothing is counted from it here.
- **Each answer says what the figures are.** They count what people reported on this site. They are not a measurement of
  the network, and a governorate with many alerts can be one where more people know the site.
- **A picture is not read.** In the posts of February to May 2022 the figures stand in the picture alone.
- **The title names the month.** The first line of some posts names another, left from an older one.
- **A feast is not a month.** The posts on Ramadan 2021 and on the feast of 2025 are not listed.

## 4. Data model

A post is an `Issue` of a month, `2026-11`, or of a year, `2025`, and its text is the same `PdfText` as that of a PDF.

## 5. Query patterns

`read_publication_text(publication="watchwater/monthly-alerts", issue="2026-11")`. Without `issue`, the newest.
`list_publication_issues` with `year` lists the posts of a year.

## 6. Tools

`list_publication_issues` and `read_publication_text`. Forbidden: estimating cuts that nobody reported, ranking regions,
and anything about the person who reported.

## 7. Access, pace and security

Every answer carries the source, its address, when it was read and how old the copy is, and `publisher_kind`
`citizen_reports`. Text is cleaned of hidden characters. Reading is anonymous, over HTTPS with the certificate checked, at
most once a second.

## 8. Errors

| Situation | Answer |
|---|---|
| A month without a post | `not_found`, with the nearest |
| A list without posts, or a post without text | `upstream_rejected`, with what was expected |

## 9. Code layout

`crates/tn-publications/src/water.rs`.

## 10. Tests

`water_reports.rs` holds seven tests on recorded pages. On 2027-01-01 the program's text of all 73 posts, 67 of a month
and 6 of a year, was held against the pages, read by another parser: every word and every one of the 428 numbers was the same.

## 11. Deployment

Part of `tn-publications-mcp`. The site answers from abroad.

## 12. What is still open

- Four months have no post: December 2022 and March and July 2023, and November 2021.
- The reuse terms of the site are not known: none was found.
