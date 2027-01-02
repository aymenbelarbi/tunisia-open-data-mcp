# ADR-0031: Administrative units come from the census of 2024, and every answer names the edition

| Field | Value |
|---|---|
| Status | ACCEPTED |
| Date | 2027-01-01 |
| Decided | 2027-01-01. The owner approved the plan for geographic sources and told the AI agent working on this repository to implement all of it without waiting for them. The agent decided; the owner can reverse it |
| Decision owner | Data Steward |
| Questions | Q040 and Q043 of the audit of 2026-12-12 |
| Decision issue | [#668](https://github.com/aymenbelarbi/tunisia-open-data-mcp/issues/668) |

![A timeline of the number of delegations. End of 2012: 264. Decrees of 2015 and 2016 add nine, and one of 2017 adds one more. 2017: 274. The decree of June 2020 adds five. 2020: 279. The census of 2024 counts the 279, and is the edition used here.](../../assets/diagrams/adr-0031-editions.svg)

## Context and problem

Three official files give three numbers of delegations. The statistics institute's data portal has 264 codes, the
Interior ministry's two lists have 264 and 274, and the census of 2024 has 279.
[ADR-0003](ADR-0003-multilingual-text-and-tunisian-reference-data.md) therefore modelled governorates alone and called no
figure current.

The official gazette explains the three. Delegations are created by decrees that amend decree 96-543 of 1 April 1996.
264 is the state at the end of 2012, 274 the state after decree 2017-822, and 279 the state after decree 2020-367 of 16
June 2020.

## Decision drivers

- A code is needed to tie a figure to a place. Names repeat: 102 French names and 138 Arabic ones belong to several
  sectors.
- The census workbook has one code, one French and one Arabic name for every unit, and each unit's code begins with its
  parent's.
- Nobody here can certify which list is legally in force.

## Options considered

| Option | Taken |
|---|---|
| A. Governorates only. Safe, and no figure below them can be tied to a place | no |
| B. The 264 codes of the data portal. Lacks every delegation created since 2013 | no |
| C. The census of 2024 as the reference edition, and the 264 as a dated earlier one | **yes** |

## Decision

| Level | Treatment | Units |
|---|---|---|
| District | an attribute of each governorate, from decree 2023-589 and the census workbook | 5 |
| Governorate | modelled, with code | 24 |
| Delegation | modelled, with code | 279 |
| Sector (imada) | modelled, with code | 2,082 |
| Municipality | not modelled: the ministry's list of 350 has no delegation and no stated terms ([#728](https://github.com/aymenbelarbi/tunisia-open-data-mcp/issues/728)) | |

1. **The reference edition is the statistics institute's census of 2024** ("2024 census" in answers). Its file, date and
   checksum are in the header of the recorded table.
2. **The earlier edition is the 264 codes of the institute's data portal,** stamped 2024-02-26. All 264 are census codes.
   Each of the 15 others has the decree that created it in the table.
3. **An answer names its edition.** No count is called current, official or in force.
4. **A unit one edition has and the other lacks is said to be so.** An answer from a file of the older edition names the
   delegations it does not draw, in the governorate concerned.
5. **Where a new delegation was cut from is an inference, and called one.** No decree names it. The table says what each
   link rests on: an order of the Interior minister that lists the sectors of both, the title of such an order, or the
   institute's list of 2012.
6. **The name as the institute writes it is kept.** Other spellings find a unit and are never shown as its name.

The institute's census presentation counts 2,085 sectors and its workbook has 2,082 codes. On 2027-01-02 the Interior
ministry's list named the three that the workbook leaves out: Galite island in Bizerte Nord, Borj El Khadra in Remada
and Ain Ouled El Ghrissi in Hazoua. An answer does not add them, because the census gives them no code.

One gap stays open: the 24 orders of July 2023 that fix the limits of sectors were not read.

## Consequences and trade-offs

- A figure published by the older codes joins without change, because all of them are census codes.
- A delegation created after 16 June 2020 would be missing. A search of the gazette by title on 2026-12-25 found none.
- The table carries the population of each unit, which lets a test add up every level to 11,972,169.

## Review this decision when

- a decree creates, joins or renames a unit;
- the Interior ministry or the institute publishes a newer coded list;
- a municipal list comes with terms and with the delegations each one covers.

## Related work

- It amends decisions 2 and 8 of [ADR-0003](ADR-0003-multilingual-text-and-tunisian-reference-data.md). It is what the
  parked item TOOL-24 of [#463](https://github.com/aymenbelarbi/tunisia-open-data-mcp/issues/463) waited for.
- The evidence is in [`GEO-RECON-2027-01.md`](../../07-reference/GEO-RECON-2027-01.md), the table in
  `crates/tn-geo/data/divisions.tsv`, and the way to record it again in
  [`geo-data.md`](../../06-runbooks/geo-data.md).
