# MCP-13 — onagri.nat.tn wholesale prices and daily rainfall

The agriculture observatory publishes the prices of the largest wholesale market, month by month, and the
rainfall of each day. This page says which of its files `tn-publications-mcp` reads, or will read, what it
answers and where it stops. It is written for the person who builds it or reviews it.

| | |
|---|---|
| Status | **Built: wholesale prices** ([#569](https://github.com/aymenbelarbi/tunisia-open-data-mcp/issues/569), [#589](https://github.com/aymenbelarbi/tunisia-open-data-mcp/issues/589)), in every release from 1.8.0. Rainfall is specified here before [#586](https://github.com/aymenbelarbi/tunisia-open-data-mcp/issues/586) starts |
| Publisher | Observatoire National de l'Agriculture (ONAGRI), a public body |
| Site | <https://www.onagri.nat.tn>, its own PHP site. Not a CKAN catalogue, and no interface to ask |
| Tier | 1, by the owner's decision of 2026-12-27 |
| Program | `tn-publications-mcp`, shared with the finance and energy ministries ([ADR-0025](../05-architecture/decisions/ADR-0025-one-program-for-publishers-of-files.md)) |
| Evidence | [`RECON-2026-12-27.md` § 3](../07-reference/RECON-2026-12-27.md#3-the-agriculture-observatory-wwwonagrinattn) and [§ 7](../07-reference/RECON-2026-12-27.md#7-the-monthly-files-of-wholesale-prices) |
| Recorded files | [`fixtures/publications/onagri/`](../../fixtures/publications/README.md) |

## Contents

- [1. Who asks what](#1-who-asks-what)
- [2. The list and its files](#2-the-list-and-its-files)
- [3. What a price file holds](#3-what-a-price-file-holds)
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

| Question | Publication |
|---|---|
| What did peaches cost at the wholesale market in July 2026, and a year before? | `onagri/wholesale-prices` |
| Did more tomatoes reach the market this summer than last? | `onagri/wholesale-prices` |
| How much rain has fallen in Jendouba this season, compared with the usual value? | rainfall, not specified yet |

## 2. The list and its files

Verified on 2026-12-28. The market's documents stand on a list of two pages, 190 entries:

```
https://www.onagri.nat.tn/Marche-de-gros-bir-el-kasaa/fr/62?limit=100&page=1
https://www.onagri.nat.tn/Marche-de-gros-bir-el-kasaa/fr/62?limit=100&page=2
```

An entry links its file, or a page of the site that links it:

| Entry | Example | Where the prices are |
|---|---|---|
| January to July 2026, in French | `Mercuriale Bir El Kassaa Juillet 2026` | an HTML file, `/uploads/1785832234_….html` |
| July 2021 to February 2026, in Arabic | `تطور التزويد والاسعار لشهر سبتمبر 2025` | a page, `/post/fr/54805`, whose only link with words leads to an HTML file |
| February 2020 to June 2021, in Arabic | `تطور التزويد والأسعار لشهر مارس 2021` | 22 pages, 21 of them with PDF files |
| 2014 to 2019, in French | `Mercuriale Bir El Kassaa de Mars 2018` | 113 pages. The ten opened hold pictures |

**The months that can be read** are the 46 with an HTML file: July to December 2021, April to August 2022,
August 2023 to July 2024, September 2024 to July 2026. The page of August 2024 links an address inside the
observatory's own network, which nobody outside can open. Each file also gives the same month of the year
before, so a figure exists for each month from July 2020 to July 2026 but January to March of 2021 and of 2022.

**The period** comes from the title. The month and the year in the file must be the same, or the file is
refused. Titles are written in several ways: `لشهرأفريل 2022` in one word, `اوت` and `أوت`, `اكتوبر` and `أكتوبر`.

**Half months are left out.** Five titles of 2021 end in a number of days, such as `(15 يوما)`. Their files count
the first half of a month that has a file of its own.

**Two entries for one month.** January and February 2026 stand on the list as a file and as a page. The files are the
same. The first on the list is read.

**The links** name four hosts for one site: `www.onagri.nat.tn`, `www.onagri.tn`, both also with `http`, or none at
all. The path is the same, so every one of them is read from `https://www.onagri.nat.tn`. A link to any other host is
not followed.

**Fewer entries than expected.** Each page says which entries it shows (`Affichage de 1 à 100 sur 190`). When it has
fewer titles than that, or no such line, it has changed: the program says so and gives no list.

## 3. What a price file holds

All 51 files, 46 of a month and five of half a month, were read on 2026-12-28. Each is one HTML page made by a report program: three tables, one each for
fruit (`الغلال`), vegetables (`الخضر`) and fish (`الأسماك`). In February and March 2024 the vegetables take two.

| Column, from left to right as printed | Heading | Unit |
|---|---|---|
| Days observed | `عدد الملاحظات (الأيام)` | days |
| Change of the price | `معدل التطور الجملي للأسعار` | % |
| Average price, the year before | `معدل الأسعار (مليم/كلغ)` | millimes per kilogram |
| Average price, this year | the same | millimes per kilogram |
| Change of the supply | `معدل التطور الجملي للتزويد` | % |
| Quantity, the year before | `الكمية/شهر (طن)` | tonnes in the month |
| Quantity, this year | the same | tonnes in the month |
| Product | none | |

A millime is a thousandth of a dinar: 4,235 millimes are 4.235 dinars.

**Rows.** A month has 31 to 40 rows, 1,611 in the 46 months. Each group ends with a line for all others, such as `غلال أخرى`, which has
quantities and no price. A product that was not sold in one of the two years has empty cells for it.

**How a file is read.** A value's column is known by its place in the table and never by counting the cells of its
row: a row without last year's figures has fewer. A value is centred under its heading and can reach under the next,
so the program pins the places of the headings, the years and the values. The 51 files have two forms: one, and a
wider one on the first page of five files of 2021. The file is refused, with the reason, when

- the month or the year is not that of the title, or the title gives a number of days;
- a heading or a unit is not one of those above or stands in another place, or the years are not the year before and
  this one, twice;
- a group is missing, or a table belongs to no group;
- a row has a cell that is not a number, or stands under no heading;
- more than one row in ten fails the check below.

**How it is checked.** Each printed change must follow from the two values beside it, to the point for prices and
within what rounding to a tonne allows for quantities. A row that fails is left out and named. On 2026-12-28 every
change printed in the 46 files followed from its two values, and a second reader, written in Python, found the same
1,611 rows.

**What a reader gets wrong.** The answer says each of these:

- **These are wholesale prices of one market,** Bir El Kassaa near Tunis, "of national interest" in its own words. A shop asks more.
- **The newest month is not this month.** On 2026-12-28 the newest file is that of July 2026.
- **The year before is not the figure of the year before's file.** Where both exist, 1,520 of 1,639 figures differ,
  and the median difference is 4%. Peaches of July 2025 are 3,024 millimes in the file of July 2025 and 2,967 in that of
  July 2026. The observatory does not say why. A change is right within one file. Two files must not be mixed.
- **An average.** The file does not say how the days are weighed. `days` tells on how many the product was
  seen: a product seen on one day has the price of that day.
- **A name can stand twice** in a month: dry onions in October 2021, once for 22 days and once for one. Both rows are given.

## 4. Data model

A month is an issue of the publication, `2026-07`, with one table, `prices`. It has the fields of every table of this
program ([MCP-11](MCP-11-finances-gov-tn-11.md#4-data-model)):

| Field | For a price file |
|---|---|
| `columns` | seven, each with a `name`: `days`, `price 2025`, `price 2026`, `price change`, `quantity 2025`, `quantity 2026`, `quantity change` |
| `rows` | a heading for each group, then its products, in the file's order |
| `rows[].label` | the product in Arabic, spelled as the file spells it. It is not translated |
| `rows[].values` | under the column's name. An empty cell is not listed |
| `unit` | prices in millimes per kilogram, quantities in tonnes in the month, changes in percent |
| `note` | wholesale, one market, and that the two years are compared within one file |

## 5. Query patterns

| Question | Call | In the file |
|---|---|---|
| What did peaches cost in July 2026, and a year before? | `read_publication_table(publication="onagri/wholesale-prices", issue="2026-07")` | `خوخ`: 4,235 millimes per kilogram, against 2,967; 469 tonnes, against 845 |
| What do tomatoes cost today? | the same without `issue` | the newest month, July 2026: `طماطم`, 682 millimes, against 880. The answer names the month |
| What did sardines cost in July 2024? | the same with `issue="2024-07"` | `سردينة`: 3,317 millimes, against 3,412 |

Read from the files of July 2026 and July 2024 on 2026-12-28.

The newest month takes two requests, the first page of the list and the file. A month on the second page takes four:
both pages, the entry's page and the file. The list is kept for 12 hours and a file for 24.

A price over several years takes one call for each month. No tool adds months up.

## 6. Tools

The tools of the program, all read-only: `list_publications`, `list_publication_issues`, `read_publication_table`, `search`
and `fetch`. `read_publication_text` does not serve prices, because the files have no pages of text. There is no
tool for this publisher alone.

**Forbidden.** Sending anything to the site; its forms; translating a product or guessing which one is meant;
adding, averaging or converting prices; a price for a shop; giving a figure of the year before as that of its own file.

## 7. Access, pace and security

- HTTPS only, through the ordinary certificate store. The certificate is due for renewal on 2027-02-28.
- No account and no key. One request a second.
- The files are 88 to 184 kB of HTML and are untrusted input. Only their text is read: no script, no style and no address
  in them. The size of a table is limited.
- Only `www.onagri.nat.tn` may be reached.

## 8. Errors

| Situation | Error | What the answer adds |
|---|---|---|
| The site does not answer | `portal_unavailable` | the last copy, up to 24 hours after its list was read, marked stale |
| The list has fewer entries than it says | `upstream_rejected` | the page's address, and how many it found |
| A month without an entry | `not_found` | the newest month, or those of that year |
| A month before July 2021, or August 2024 | `unsupported_resource` | the address of the entry's page, for a person to open |
| A file whose layout changed | `unsupported_resource` | what does not fit, and the file's address |

## 9. Code layout

In `crates/tn-html-crawl`, `table.rs` turns an HTML table into rows whose cells know their column. In
`crates/tn-publications`, `onagri.rs` reads the list and an entry's page, and `market_prices.rs` pins the headings and
reads the rows. `issues.rs`, `registry.rs` and the tools are shared.

## 10. Tests

Against files recorded on 2026-12-28:

- The 46 months are those counted by hand on the list, and August 2024 is listed and cannot be read.
- Every row of the four recorded months, 144 in all, is that of a second reader. October 2024 has rows with empty
  cells, and February 2024 has a name twice.
- A file whose month is not that of its title is refused, and so is one with another heading, unit or year.
- A change that does not follow from its two values takes its row out, and the answer names it.
- A page that lost entries is refused.
- Two requests give the newest month, and at most four any other.
- An address inside the observatory's own network is not asked for.
- Questions in French, English and Arabic find the publication.

## 11. Deployment

On the person's own computer over stdio, or over Streamable HTTP for those who host it, like the other
programs. No setting is needed.

## 12. What is still open

- **Rainfall.** Its files are described in the [evidence](../07-reference/RECON-2026-12-27.md#3-the-agriculture-observatory-wwwonagrinattn).
  The columns, the search and the checks are written here before #586 and #587 start.
- **The PDF files of 2020 and 2021.** They were not examined.
- **A native reader of Arabic** has not checked the names of the columns.
- **Reuse.** The site states no terms.
