# MCP-18 — isie.tn election results, recorded and not read

The Instance Supérieure Indépendante pour les Elections publishes a report on each election since 2011. This page says
what they are and why no program of this project reads them. It is written for the person who would take the decision again.

| | |
|---|---|
| Status | **Not built, by decision** ([#607](https://github.com/aymenbelarbi/tunisia-open-data-mcp/issues/607), [#608](https://github.com/aymenbelarbi/tunisia-open-data-mcp/issues/608)): the site's `robots.txt` asks automated programs to leave its files alone |
| Publisher | Instance Supérieure Indépendante pour les Elections, a public body |
| Site | <https://www.isie.tn>, WordPress. Not a CKAN catalogue |
| Tier | 3 |
| Program | none |
| Evidence | [`RECON-2027-01-01.md` § 8](../07-reference/RECON-2027-01-01.md#8-election-results-wwwisietn) |

## Contents

- [1. Who would ask what](#1-who-would-ask-what)
- [2. Base URLs and files](#2-base-urls-and-files)
- [3. Why they are not read](#3-why-they-are-not-read)
- [4. What can be used instead](#4-what-can-be-used-instead)
- [5. What a build would take](#5-what-a-build-would-take)
- [6. What is still open](#6-what-is-still-open)

## 1. Who would ask what

| A user would ask | Today |
|---|---|
| How many votes did each list get in my district in 2014? | open the report in a browser (section 2) |
| What was the turnout of the presidential election of 2019, by governorate? | the same |

## 2. Base URLs and files

Verified on 2027-01-01.

```
https://www.isie.tn/robots.txt
https://www.isie.tn/wp-content/uploads/<year>/<month>/<file>.pdf      every report
```

| Election | Pages | Size | Text in the file |
|---|---|---|---|
| [2024: president, 6 October](https://www.isie.tn/wp-content/uploads/2025/03/%D8%AA%D9%82%D8%B1%D9%8A%D8%B1_%D8%A7%D9%84%D8%A7%D9%86%D8%AA%D8%AE%D8%A7%D8%A8%D8%A7%D8%AA%20%D8%A7%D9%84%D8%B1%D8%A6%D8%A7%D8%B3%D9%8A%D9%91%D8%A9_%D9%84%D8%B3%D9%86%D8%A9_2024.pdf) | 308 | 338 MB | almost none: 2,400 letters |
| [2024: National Council of Regions and Districts, members](https://www.isie.tn/wp-content/uploads/2026/11/%D8%A7%D9%86%D8%AA%D8%AE%D8%A7%D8%A8%D8%A7%D8%AA%20%D8%A3%D8%B9%D8%B6%D8%A7%D8%A1%20%D8%A7%D9%84%D9%85%D8%AC%D9%84%D8%B3%20%D8%A7%D9%84%D9%88%D8%B7%D9%86%D9%8A%20%D9%84%D9%84%D8%AC%D9%87%D8%A7%D8%AA%20%D9%88%D8%A7%D9%84%D8%A3%D9%82%D8%A7%D9%84%D9%8A%D9%85%20%D9%84%D8%B3%D9%86%D8%A9%202024.pdf) | 12 | 2 MB | none: pictures |
| [2023 to 2024: regional and district councils, part of the report](https://www.isie.tn/wp-content/uploads/2025/07/%D8%AA%D9%82%D8%B1%D9%8A%D8%B1-%D8%A7%D9%84%D9%87%D9%8A%D8%A6%D8%A9-%D8%A7%D9%84%D8%B9%D9%84%D9%8A%D8%A7-%D8%A7%D9%84%D9%85%D8%B3%D8%AA%D9%82%D9%84%D9%91%D8%A9-%D9%84%D9%84%D8%A7%D9%86%D8%AA%D8%AE%D8%A7%D8%A8%D8%A7%D8%AA-%D8%AD%D9%88%D9%84-%D9%85%D8%B3%D8%A7%D8%B1-%D8%AA%D8%B1%D9%83%D9%8A%D8%B2-%D8%A7%D9%84%D9%85%D8%AC%D9%84%D8%B3-%D8%A7%D9%84%D9%88%D8%B7%D9%86%D9%8A-%D9%84%D9%84%D8%AC%D9%87%D8%A7%D8%AA-%D9%88%D8%A7%D9%84%D8%A3%D9%82%D8%A7%D9%84%D9%8A%D9%85-2024-2023-p287_295.pdf) | 9 | 10 MB | yes, 9 pages |
| [2023: local councils](https://www.isie.tn/wp-content/uploads/2026/11/%D8%A7%D9%84%D8%A7%D9%86%D8%AA%D8%AE%D8%A7%D8%A8%D8%A7%D8%AA%20%D8%A7%D9%84%D9%85%D8%AD%D9%84%D9%8A%D8%A9%20%D9%84%D8%B3%D9%86%D8%A9%202023.pdf) | 254 | 32 MB | none: pictures |
| [2022: Assembly of the Representatives of the People, 17 December](https://www.isie.tn/wp-content/uploads/2023/12/%D8%AA%D9%82%D8%B1%D9%8A%D8%B1%20%D8%A7%D9%84%D9%87%D9%8A%D8%A6%D8%A9%20%D8%A7%D9%84%D8%B9%D9%84%D9%8A%D8%A7%20%D8%A7%D9%84%D9%85%D8%B3%D8%AA%D9%82%D9%84%D9%91%D8%A9%20%D9%84%D9%84%D8%A7%D9%86%D8%AA%D8%AE%D8%A7%D8%A8%D8%A7%D8%AA%20%D8%AD%D9%88%D9%84%20%D8%A7%D9%86%D8%AA%D8%AE%D8%A7%D8%A8%D8%A7%D8%AA%20%D8%A3%D8%B9%D8%B6%D8%A7%D8%A1%20%D9%85%D8%AC%D9%84%D8%B3%20%D9%86%D9%88%D8%A7%D8%A8%20%D8%A7%D9%84%D8%B4%D8%B9%D8%A8%2017%20%D8%AF%D9%8A%D8%B3%D9%85%D8%A8%D8%B1%202022.pdf) | 294 | 308 MB | little: 52,000 letters |
| [2022: referendum of 25 July](https://www.isie.tn/wp-content/uploads/2025/05/%D8%AA%D9%82%D8%B1%D9%8A%D8%B1%20%D8%A7%D8%B3%D9%80%D8%AA%D9%81%D8%AA%D8%A7%D8%A1%2025%20%D8%AC%D9%88%D9%8A%D9%84%D9%8A%D9%80%D8%A9%202022.pdf) | 204 | 207 MB | little: 43,000 letters |
| [2019: president and parliament](https://www.isie.tn/wp-content/uploads/2026/01/%D8%AA%D9%82%D8%B1%D9%8A%D8%B1-%D8%A7%D9%84%D8%A7%D9%86%D8%AA%D8%AE%D8%A7%D8%A8%D8%A7%D8%AA-%D8%A7%D9%84%D8%B1%D8%A6%D8%A7%D8%B3%D9%8A%D8%A9-%D9%88%D8%A7%D9%84%D8%AA%D8%B4%D8%B1%D9%8A%D8%B9%D9%8A%D8%A9-%D9%84%D8%B3%D9%86%D8%A9-2019.pdf) | 576 | 52 MB | yes |
| [2018: municipal councils](https://www.isie.tn/wp-content/uploads/2025/02/%D8%AA%D9%82%D8%B1%D9%8A%D8%B1-%D8%A7%D9%84%D8%A7%D9%86%D8%AA%D8%AE%D8%A7%D8%A8%D8%A7%D8%AA-%D8%A7%D9%84%D8%A8%D9%84%D8%AF%D9%8A%D9%91%D8%A9-2018.pdf) | 549 | 8 MB | yes |
| [2017: by-election in the constituency of Germany](https://www.isie.tn/wp-content/uploads/2026/01/%D8%AA%D9%82%D8%B1%D9%8A%D8%B1-%D8%A7%D9%84%D9%87%D9%8A%D8%A6%D8%A9-%D8%A7%D9%84%D8%B9%D9%84%D9%8A%D8%A7-%D8%A7%D9%84%D9%85%D8%B3%D8%AA%D9%82%D9%84%D9%91%D8%A9-%D9%84%D9%84%D8%A7%D9%86%D8%AA%D8%AE%D8%A7%D8%A8%D8%A7%D8%AA-%D8%AD%D9%88%D9%84-%D8%A7%D9%84%D8%A7%D9%86%D8%AA%D8%AE%D8%A7%D8%A8%D8%A7%D8%AA-%D8%A7%D9%84%D8%AA%D8%B4%D8%B1%D9%8A%D8%B9%D9%8A%D9%91%D8%A9-%D8%A7%D9%84%D8%AC%D8%B2%D8%A6%D9%8A%D8%A9-%D8%A8%D8%AF%D8%A7%D8%A6%D8%B1%D8%A9-%D8%A3%D9%84%D9%85%D8%A7%D9%86%D9%8A%D8%A7-%D9%84%D8%B3%D9%86%D8%A9-2017.pdf) | 39 | 23 MB | almost none |
| [2016: Supreme Judicial Council](https://www.isie.tn/wp-content/uploads/2026/01/%D8%AA%D9%82%D8%B1%D9%8A%D8%B1-%D8%A7%D9%84%D9%87%D9%8A%D8%A6%D8%A9-%D8%AD%D9%88%D9%84-%D8%A7%D9%86%D8%AA%D8%AE%D8%A7%D8%A8%D8%A7%D8%AA-%D8%A7%D9%84%D9%85%D8%AC%D9%84%D8%B3-%D8%A7%D9%84%D8%A3%D8%B9%D9%84%D9%89-%D9%84%D9%84%D9%82%D8%B6%D8%A7%D8%A1-%D9%84%D8%B3%D9%86%D8%A9-2016.pdf) | 43 | 9 MB | yes |
| [2014: president and parliament](https://www.isie.tn/wp-content/uploads/2025/03/%D8%AA%D9%82%D8%B1%D9%8A%D8%B1-%D8%A7%D9%84%D9%87%D9%8A%D8%A6%D8%A9-%D8%AD%D9%88%D9%84-%D8%A7%D9%84%D8%B9%D9%85%D9%84%D9%8A%D9%91%D8%A9-%D8%A7%D9%84%D8%A7%D9%86%D8%AA%D8%AE%D8%A7%D8%A8%D9%8A%D9%91%D8%A9-%D9%84%D8%B3%D9%86%D8%A9-2014.pdf) | 149 | 9 MB | yes |
| [2011: National Constituent Assembly](https://www.isie.tn/wp-content/uploads/2025/03/%D8%AA%D9%82%D8%B1%D9%8A%D8%B1-%D8%A7%D9%84%D9%87%D9%8A%D8%A6%D8%A9-%D8%AD%D9%88%D9%84-%D8%A7%D9%86%D8%AA%D8%AE%D8%A7%D8%A8%D8%A7%D8%AA-%D8%A7%D9%84%D9%85%D8%AC%D9%84%D8%B3-%D8%A7%D9%84%D9%88%D8%B7%D9%86%D9%8A-%D8%A7%D9%84%D8%AA%D8%A3%D8%B3%D9%8A%D8%B3%D9%8A.pdf) | 106 | 1 MB | yes |

## 3. Why they are not read

![The election authority publishes its reports as PDF files. Its robots file asks every automated program to leave the folder that holds them alone. The project's rule is that a publisher that asks not to be read is not read, so the program stops there. A person can still open the reports in a browser.](../assets/diagrams/isie-not-read.svg)

`robots.txt` has one group, for every program, with `Disallow: /wp-content/uploads/`. All the reports are under that
path, and [ADR-0024](../05-architecture/decisions/ADR-0024-which-public-sources-are-admitted.md) decided that a
publisher that asks not to be read is not read. The line looks like a default of the site's software, and the reports
are meant for the public. This project does not decide that for the publisher.

## 4. What can be used instead

A person can open the reports in a browser at the addresses above. `tn-opendata-mcp` finds what the national catalogue holds
on elections.

## 5. What a build would take

| Needed | |
|---|---|
| The right to read | the body's word, or a `robots.txt` without that line |
| One adapter | by the rule of [ADR-0026](../05-architecture/decisions/ADR-0026-tables-in-pdf-reports.md): a table where every printed total holds, text where not |
| Names of candidates | part of a result, and public |
| Never | a prediction, a swing, or a comparison of two elections |

## 6. What is still open

- Asking the body. That is the owner's to do.
- Six of the twelve reports have little text or none in the file (section 2): they are scans or drawn pages.
