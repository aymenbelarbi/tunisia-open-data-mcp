# MCP-16 — marchespublics.gov.tn public tenders and their results

The national procurement portal lists what public bodies want to buy and how each tender ended. This page says what
`tn-publications-mcp` reads of it, what it answers and where it stops. It is written for the person who builds it or
reviews it.

| | |
|---|---|
| Status | **Built** ([#602](https://github.com/aymenbelarbi/tunisia-open-data-mcp/issues/602)), in every release from 1.9.0 |
| Publisher | Haute Instance de la Commande Publique, a public body |
| Site | <https://www.marchespublics.gov.tn>. Not a CKAN catalogue. Its list pages read an undocumented feed of their own |
| Tier | 2 |
| Program | `tn-publications-mcp` ([ADR-0025](../05-architecture/decisions/ADR-0025-one-program-for-publishers-of-files.md)) |
| Decision | [ADR-0028](../05-architecture/decisions/ADR-0028-public-procurement.md) |
| Evidence | [`RECON-2027-01-01.md` § 4](../07-reference/RECON-2027-01-01.md#4-public-procurement-wwwmarchespublicsgovtn) |
| Recorded files | [`fixtures/publications/marchespublics/`](../../fixtures/publications/README.md#the-sources-added-on-2027-01-01) |

## Contents

- [1. Who asks what](#1-who-asks-what)
- [2. Base URLs and endpoint](#2-base-urls-and-endpoint)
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
| Which tenders for insurance are open? | `marchespublics/tenders`, `query` `assurance` |
| What did my town put out to tender in December 2026? | the same, with its name and two dates |
| How did that tender end, and for how much? | `marchespublics/awards`, then `award` |

## 2. Base URLs and endpoint

Verified on 2027-01-01 from Tunis. From abroad the connection was reset.

```
https://www.marchespublics.gov.tn/fr/appels-doffres?draw=1&start=<n>&length=<m>      calls for tenders
https://www.marchespublics.gov.tn/fr/resultats?draw=1&start=<n>&length=<m>           results
https://www.marchespublics.gov.tn/fr/resultats/Award-<number>                        one result
```

The two lists answer JSON only with the header `X-Requested-With: XMLHttpRequest`. Used: `keywords`,
`publication_date_from`, `publication_date_to`. Not used: `award_category`, `reservedSME`.

## 3. What is given, and what is not

![A search with words and dates returns calls for tenders, each with its buyer and last day for offers. The same search on results returns how each tender ended. Asking for one result returns the amounts and the winning company. When the winner is a person, the name is left out and the answer says so.](../assets/diagrams/tender-to-award.svg)

| | A tender | A result | With `award` |
|---|---|---|---|
| Id, subject, buyer, day of publication, page | yes | yes | yes |
| Last day for offers | yes | no | no |
| The tender it belongs to, the lot, how it ended | no | yes | yes |
| Amount without and with taxes | no | no | yes |
| The company that won: register number, nationality, region, small firm or not | no | no | yes |
| **A person who won** | | | **not named**, and the answer says so |

A field nobody has looked at is not passed on, and the answer names it. No total is given: amounts are not in the list.

## 4. Data model

![A class diagram. Notices has how many came back and how many match. It has any number of Notice lines: number, subject, buyer, closing date and outcome. When one result is asked for it has one Award, with the amount before and with tax, and the Award has any number of Winner: company, register number, whether it is a small firm, nationality and region.](../assets/diagrams/tender-record-type.svg)

`Notice` is a line of a list, `Award` a page, `Winner` a company.

## 5. Query patterns

The site's own search finds the words. It matches French and Arabic as written: `assurance` and `تأمين` find different
notices. Dates are days, months or years. Ten notices a call, 50 at most, the newest first.

## 6. Tools

`search_public_procurement`. Forbidden: a ranking of firms or buyers, a sum of amounts, the name of a person.

## 7. Access, pace and security

Every answer carries the source, its address, when it was read and how old the copy is. Text of the source is cleaned
of hidden characters. Reading is anonymous, over HTTPS with the certificate checked, at most once a second. An answer of a list is kept for five minutes.

## 8. Errors

| Situation | Answer |
|---|---|
| The site does not answer | `portal_unavailable`, which says that it answers inside Tunisia |
| The feed answers a page, or other fields | `upstream_rejected`, with what was expected |
| `award` is not an id of the list | `invalid_arguments` |

## 9. Code layout

`crates/tn-publications/src/procurement.rs`.

## 10. Tests

`procurement.rs` holds eight tests: recorded lists, a recorded result won by a company, and a made-up one won by a person.
`publications_live.rs` asks the site itself.

## 11. Deployment

Part of `tn-publications-mcp`. To read this site, the program has to run in Tunisia.

## 12. What is still open

- The feed can change without notice. The weekly check says so when it runs in Tunisia.
- The reuse terms of the site are not known.
