# MCP-14 — ins.tn foreign trade, census of 2024 and household survey

The statistics institute puts files on its own site that are not in its data portal: foreign trade by product and
country, the census of 2024 and the household survey of 2021. This page says which of them `tn-publications-mcp`
reads, what it answers and where it stops. It is written for the person who builds it or reviews it.

| | |
|---|---|
| Status | **Built**: trade ([#595](https://github.com/aymenbelarbi/tunisia-open-data-mcp/issues/595)), census ([#594](https://github.com/aymenbelarbi/tunisia-open-data-mcp/issues/594)) and survey ([#596](https://github.com/aymenbelarbi/tunisia-open-data-mcp/issues/596)), in every release from 1.9.0. **No workbook of the census or the survey has been opened by this project** ([section 4](#4-the-census-and-the-survey)) |
| Publisher | Institut National de la Statistique, a public body |
| Site | <https://www.ins.tn>, a Drupal site. Not a CKAN catalogue, and no interface to ask. The data portal `dataportal.ins.tn` is another source: [MCP-03](MCP-03-ins-dataportal-3.md) |
| Tier | 2 |
| Program | `tn-publications-mcp` ([ADR-0025](../05-architecture/decisions/ADR-0025-one-program-for-publishers-of-files.md)) |
| Decision | [ADR-0029](../05-architecture/decisions/ADR-0029-lines-of-trade-by-exact-key.md) |
| Evidence | [`RECON-2027-01-01.md` § 5](../07-reference/RECON-2027-01-01.md#5-the-statistics-institutes-site-wwwinstn) |
| Recorded files | [`fixtures/publications/ins/`](../../fixtures/publications/README.md#the-sources-added-on-2027-01-01) |

![The institute's own site holds three kinds of file. A yearly trade file gives lines by product, country, direction and month. Workbooks and leaflets of the census and the survey are given as text, without units or checks. Archives hold the answers of households and are listed but not read.](../assets/diagrams/ins-site-files.svg)

## Contents

- [1. Who asks what](#1-who-asks-what)
- [2. Base URLs and files](#2-base-urls-and-files)
- [3. Trade](#3-trade)
- [4. The census and the survey](#4-the-census-and-the-survey)
- [5. Data model](#5-data-model)
- [6. Query patterns](#6-query-patterns)
- [7. Tools](#7-tools)
- [8. Access, pace and security](#8-access-pace-and-security)
- [9. Errors](#9-errors)
- [10. Code layout](#10-code-layout)
- [11. Tests](#11-tests)
- [12. Deployment](#12-deployment)
- [13. What is still open](#13-what-is-still-open)

## 1. Who asks what

| Question | Publication |
|---|---|
| How much extra virgin olive oil did Tunisia export to Spain in January 2026, and for how much? | `ins/trade` |
| Which countries sold wheat to Tunisia in 2025? | `ins/trade` |
| How many households of Jendouba have running water, by the census of 2024? | `ins/census-2024-themes` |
| How many people live in a given sector? | `ins/census-2024` |
| What did a person spend on bread in a year, by the survey of 2021? | `ins/household-survey-2021` |

## 2. Base URLs and files

Verified on 2027-01-01 from Tunis. The site did not answer from abroad that day.

```
https://www.ins.tn/sites/default/files-ftp3/files/commerce_exterieur/Index_NSH10.html       the trade page
https://www.ins.tn/sites/default/files-ftp3/files/commerce_exterieur/data/commerce_<year>.csv
https://www.ins.tn/sites/default/files-ftp3/files/commerce_exterieur/data/nsh.csv           names of products
https://www.ins.tn/sites/default/files-ftp3/files/commerce_exterieur/data/pays.csv          names of countries
https://www.ins.tn/enquetes/recensement-general-de-la-population-et-de-lhabitat-2024
https://www.ins.tn/enquetes/recensement-general-de-la-population-et-de-lhabitat-2024-analyses-thematiques
https://www.ins.tn/enquetes/enquete-nationale-sur-le-budget-la-consommation-et-le-niveau-de-vie-des-menages-2021
```

Not read: `commerce_nsh10_<year>.csv` (ten digits, without country or month), every `.rar` archive, and the
employment survey, which is published as archives only.

## 3. Trade

**A line** is `NSH6;Pays;Flux;Mois;Quantite;Valeur`: six digits of the harmonised system, a country number, `Import` or
`Export`, a month from 1 to 12, a quantity and a value with a decimal comma. The trade page labels them kilograms and
dinars. Two lines can have the same four keys: both are given.

**The file is refused** when its first line is another one, or when any line does not fit.

**What a caller gives** is matched exactly:

| Argument | Accepted | Otherwise |
|---|---|---|
| `product` | six digits, with or without a dot; or French words that only one product has | refused with up to 15 codes near it |
| `partner` | a country's name in English, French or Arabic, its two letters or its number; a code of the institute's own, such as `899` | refused, with the countries it can mean |
| `flow` | `from_tunisia` or `to_tunisia` | `export` and `import` are refused, because each is the other in the partner's record |
| `year` | from 2020 to this year | refused; a year whose file is not out is `not_found` |
| `month` | 1 to 12, or none for all | refused |

**Nothing is added up**, and the note of every answer says so. No line is not a zero.

**Names.** The institute's names of countries and products are given as they stand, in French. The English and Arabic
names of countries that a caller may use are those of the Unicode locale data.

## 4. The census and the survey

Each of the three pages links files: 32, 69 and 7 on 2026-12-27. Every file is an issue named after its file, such as
`taux-d-analphabetisme-10-ans-et-plus`, and `list_publication_issues` gives them all.

| File | What happens |
|---|---|
| A workbook | read as text, sheet by sheet. A page of text has up to 50 rows or 6,000 letters, whichever comes first. Each row begins with its number in the sheet, and the rows above the first figure stand on every page |
| A hidden sheet | not given. The first page of text names it |
| A leaflet in PDF | read like every other PDF. One that is only pictures is refused |
| An archive (`.rar`) | not read: it holds answers of households. It is listed with that reason |
| No `issue` named | refused, because no file is the newest. A file is named by its id or by words that only one file has |

**No layout is pinned.** The workbooks could not be opened from where this project is developed: the site answers
only in Tunisia, and the probe there gives text only. Nothing here says what a column means, which unit a figure
has, or whether a total agrees.

## 5. Data model

![A class diagram. TradeLines says the product, the direction and the units. It has any number of TradeLine rows: the partner country with its code, the period, the quantity, the value, and whether the quantity is an estimate.](../assets/diagrams/trade-record-type.svg)

`TradeYear` keeps a year as numbers: product, country, direction, month, quantity, value, 40 bytes a line.
`TradeNames` keeps the two lists. `TradeLine` is what an answer gives. A workbook becomes the same pages of text as a PDF.

## 6. Query patterns

`get_foreign_trade(publication="ins/trade", product="150920", partner="Espagne", flow="from_tunisia", year=2026, month=1)`
gives one line. Without `partner`, every country, 24 lines a call. To find a place in a census file:
`read_publication_text(publication="ins/census-2024-themes", issue="…", find="جندوبة")`, or its French name.

## 7. Tools

`get_foreign_trade`, `list_publication_issues` and `read_publication_text`, in
[TOOL-REFERENCE](../04-ops-reference/TOOL-REFERENCE.md#tn-publications-mcp--public-figures-from-publishers-own-sites-8-tools).
Forbidden: a total, a share, a growth rate, the raw answers of a household.

## 8. Access, pace and security

Every answer carries the source, its address, when it was read and how old the copy is. Text of the source is cleaned
of hidden characters. Reading is anonymous, over HTTPS with the certificate checked, at most once a second. A year's file weighs 10 MB, so a request may take two minutes. Parsed files are kept for the
time in [state-and-cache-policy.md](../05-architecture/state-and-cache-policy.md), 256 MB at most together.

## 9. Errors

| Situation | Answer |
|---|---|
| The site does not answer | `portal_unavailable`, which says that it answers inside Tunisia |
| A file has other columns | `upstream_rejected`, with the line |
| No line has the keys | `not_found`, which says that this is not a zero |
| A product or country the file does not have | `invalid_arguments`, with what it has nearby |
| An archive is asked for | `unsupported_resource`, with the file's address |

## 10. Code layout

`crates/tn-publications/src/trade.rs` reads the trade files, `countries.rs` holds the countries, `workbook.rs` reads the
pages of files and turns a workbook into text.

## 11. Tests

`crates/tn-publications/tests/trade.rs` takes 100 lines out of the recorded 2,240 and asks for each by its keys.
`workbook_texts.rs` counts the files of the three recorded pages and reads a workbook that was made for the test.
`publications_live.rs` asks the site itself and passes over it when it does not answer.

## 12. Deployment

Part of `tn-publications-mcp`. To read this site, the program has to run in Tunisia
([why](../04-ops-reference/KNOWN-LIMITATIONS.md#eight-sites-answer-only-inside-tunisia-on-some-days)).

## 13. What is still open

- Opening the 65 workbooks in Tunisia and pinning their layouts, so that they become tables with units.
- The reuse terms of the site: the page exists and could not be read.
