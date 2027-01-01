# MCP-20 — what partner countries recorded of their trade with Tunisia

Two international databases hold the other side of Tunisia's trade: Eurostat for the European Union, and UN Comtrade
for the rest. This page says what `tn-publications-mcp` asks them and how an answer keeps the records apart. It is
written for the person who builds it or reviews it.

| | |
|---|---|
| Status | **Built** ([#612](https://github.com/aymenbelarbi/tunisia-open-data-mcp/issues/612)), in every release from 1.9.0 |
| Publishers | Eurostat; the United Nations Statistics Division. Neither is Tunisian ([ADR-0027](../05-architecture/decisions/ADR-0027-international-sources-link-or-read.md)) |
| Sites | `ec.europa.eu` and `comtradeapi.un.org`, documented interfaces. Not CKAN |
| Tier | 3 |
| Program | `tn-publications-mcp` |
| Evidence | [`RECON-2027-01-01.md` § 6](../07-reference/RECON-2027-01-01.md#6-what-partner-countries-recorded-eurostat-and-un-comtrade) |
| Recorded files | [`fixtures/publications/`](../../fixtures/publications/README.md#the-sources-added-on-2027-01-01): Eurostat's answers, and made-up ones for UN Comtrade |

## Contents

- [1. Who asks what](#1-who-asks-what)
- [2. Base URLs and endpoints](#2-base-urls-and-endpoints)
- [3. How a record is given](#3-how-a-record-is-given)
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
| How much Tunisian olive oil did Spain record in January 2026? | `eurostat/trade` |
| How much did the whole Union record, month by month? | `eurostat/trade` without `partner` |
| How much did the United States or Libya record? | `comtrade/trade` |
| Which countries recorded olive oil from Tunisia in 2024? | `comtrade/trade` without `partner` |

## 2. Base URLs and endpoints

Verified on 2027-01-01.

```
https://ec.europa.eu/eurostat/api/comext/dissemination/statistics/1.0/data/DS-045409?freq=M&reporter=<letters>&partner=TN&product=<digits>&flow=<1 or 2>&indicators=VALUE_IN_EUROS&indicators=QUANTITY_IN_100KG&sinceTimePeriod=<yyyy-mm>&untilTimePeriod=<yyyy-mm>
https://comtradeapi.un.org/public/v1/preview/C/<A or M>/HS?reporterCode=<number>&period=<yyyy or yyyymm>&partnerCode=788&cmdCode=<digits>&flowCode=<M or X>
```

## 3. How a record is given

![Goods leave Tunisia for Spain. Tunisia's statistics institute records them as an export. Spain records them as an import, which Eurostat publishes. UN Comtrade does the same for other countries. The program gives each record with its own unit and says why the two differ. It computes no difference and calls neither record wrong.](../assets/diagrams/trade-two-records.svg)

| Point | Rule |
|---|---|
| The direction | is named by where the goods go: `from_tunisia` asks the partner for its imports. The words `export` and `import` are refused, because an assistant asked what Spain imported from Tunisia sent `import` and read what Spain sells to Tunisia as the answer ([the run](../07-reference/ASSISTANT-QUESTIONS.md#why-trade-is-from_tunisia-or-to_tunisia)) |
| Units | stay the source's: hundreds of kilograms and euros at Eurostat, kilograms and US dollars at UN Comtrade |
| Why two records differ, in the note of every answer | freight and insurance in the value of an import, the time a ship takes, goods sold on through a third country, and the product code each customs service chose |
| What is never computed | a difference, a total or an average. No record is called wrong |
| A whole and its parts | are not mixed. UN Comtrade can give a country's figure again by way of transport, by customs regime or by second partner. Only the whole is given |
| An estimate | is marked `quantity_estimated`, UN Comtrade's own mark |
| Country numbers | differ there: France 251, India 699, Norway 579, Switzerland 757, the United States 842. The answer gives the number of ISO 3166-1. Greece is `EL` at Eurostat |

## 4. Data model

![A class diagram. TradeLines says the product, the direction and the units. It has any number of TradeLine rows: the partner country with its code, the period, the quantity, the value, and whether the quantity is an estimate.](../assets/diagrams/trade-record-type.svg)

The `TradeLine` of [MCP-14](MCP-14-ins-tn-14.md), from another source.

## 5. Query patterns

Two, four or six digits of the harmonised system. Words are refused: `ins/trade` finds the code. Eurostat takes a
member state or the Union, by month. UN Comtrade takes any country or all of them, one year or one month a call.

## 6. Tools

`get_foreign_trade`, the tool of the institute's own record.

## 7. Access, pace and security

Every answer carries the source, its address, when it was read and how old the copy is. Text of the source is cleaned
of hidden characters. Reading is anonymous, over HTTPS with the certificate checked, at most once a second. Neither asks for a key.

**UN Comtrade's terms** let its data be used inside an institution and not be passed on without permission, but for
small amounts ([policy](https://uncomtrade.org/docs/policy-on-comtrade-data-use/)). The program asks it from its user's
own computer, for what that person asked. Who runs the program for other people passes the data on and has to ask the
UN Statistics Division first. Eurostat allows reuse when it is named.

## 8. Errors

| Situation | Answer |
|---|---|
| UN Comtrade has answered too many questions from this address | `portal_unavailable`, with its own message, which says when it takes more, and a pointer to Eurostat |
| Eurostat is asked for a country outside the Union | `invalid_arguments`, which names `comtrade/trade` |
| No record | `not_found`, which says that this is not a zero |

## 9. Code layout

`crates/tn-publications/src/trade.rs` and `countries.rs`.

## 10. Tests

`trade.rs`: Eurostat's recorded answers, and made-up ones in the shape of UN Comtrade's.

## 11. Deployment

Part of `tn-publications-mcp`. Both sites answer from abroad.

## 12. What is still open

- Eight digits at Eurostat.
- Years are not compared for the edition of the harmonised system: a code can have meant something else before 2022.
