# Register of personal data in three publishers' files — 2026-12-28

This adds the finance ministry, the energy ministry and the agriculture observatory (ONAGRI) to the
[register of 2026-12-18](PERSONAL-DATA-REGISTER-2026-12-18.md), with the same four classes. It names
places in files and never a person, and draws no legal conclusion.

![A published file can hold a name in its hidden properties or in a contact block on a page. A program never returns hidden properties. A recording kept for tests has the name overwritten, and a test fails if it is not. A contact block on a page is part of the published text and is returned only when that page is asked for.](../assets/diagrams/hidden-author.svg)

It was made before any program read these sites. Since then `tn-publications-mcp` reads the six workbooks
and pages 5 to 12 of the monthly bulletins. The contact block of a bulletin is on page 2.

## What was examined

| Publisher | Examined | Not examined |
|---|---|---|
| `www.finances.gov.tn` | every cell and the hidden properties of the six workbooks; the text and properties of the bulletin of December 2025 | the 185 other bulletins, the debt brochures, the laws |
| `www.energiemines.gov.tn` | the text and properties of the report of October 2026 | the 85 other reports, the 41 other files |
| `www.onagri.nat.tn` | the text and properties of the rainfall report of 25 December 2026, and those of five lists of the last 24 hours; the price file of July 2026 | the other days and months, the dam files |

The text was searched for titles of address, e-mail signs and words such as "director", "contact"
and "prepared by", in French, and every match was read. Arabic text was not searched apart from
those passages.

## Findings

| Where | Class | What it is |
|---|---|---|
| Figures and labels of all the files above | no personal data | amounts, quantities, stations, products |
| Hidden property "author" of the six workbooks | possible natural person | the employee who made the file |
| Hidden property "author" of the energy report and of the rainfall report | possible natural person | the same |
| Page 2 of the budget bulletin, "contact" | possible natural person | the person users may write to, with the office's fax number |

## Addition of 2027-01-01: the Humanitarian Data Exchange

The records of all 161 Tunisian datasets were read, not the files.

| Where | Class | What it is |
|---|---|---|
| E-mail fields of maintainer and author | no personal data | no record fills them |
| Identifiers of user accounts | possible natural person | the servers do not return them |
| One description | organisational contact | an organisation's address |
| Files of records of persons (`microdata`) | none of the 1,082 files is marked so | the servers refuse to open one that is |
| The content of the files | *unknown* | not read |

## Addition of 2027-01-01: Central Bank, procurement, statistics institute, Eurostat, UN Comtrade, water observatory

| Where | Class | What it is |
|---|---|---|
| Nine tables of the Central Bank | no personal data | rates and amounts |
| The two lists of the procurement portal | organisational contact, *unknown* in the subjects | public bodies and what they buy; a subject is free text |
| The page of one procurement result | possible natural person | the winner can be a person trading under their own name. The program names companies only |
| Trade files of the institute, answers of Eurostat and UN Comtrade | no personal data | product, country, month, amounts |
| Workbooks of the census and the survey | *unknown* | none was opened. Their titles are tables of counts |
| Archives of the census and the survey | *unknown*, answers of households by their titles | not opened, and the program does not read them |
| Monthly posts of the water observatory | no personal data | counts by governorate. The line with the account that wrote a post is left out |
| The observatory's register of reports | natural persons | the words each person wrote and the place they marked. The program never asks for it, and nothing of it is kept here |

## Addition of 2027-01-02: layers of places

The column names of every file were read, and the names of the records for whether they can be those of persons. The
files, and why some are not read at all, are listed in
[the report on the layers](GEO-LAYER-QUALITY-2027-01-02.md#5-what-was-examined-and-is-not-read).

| Where | Class | What it is |
|---|---|---|
| Schools, hill lakes, rainfall stations, cultural centres, public libraries | no personal data | places, their codes and, for the lakes, what they cost |
| List of regional libraries (`7b3ae5c1`), columns `Directeur`, `Telephone`, `E-mail` | possible natural person | the director of each library. `find_cultural_sites` reads this file and returns none of the three |
| Business centres (`7a9acd95`), columns `RESPONSABLE`, `GSM`, `MAIL` | natural persons | a person for each centre and a mobile telephone. The file is not read |
| Incubators, technology parks, technical centres, cultural centres of Nabeul: telephone and e-mail columns | organisational contact | the file is not read |
| Milk collection centres (`97240321`), mining concessions (`4acd1407`), column `TITULAIRES` | possible natural person | a centre or a holder can bear the name of a person. The files are not read |
| Map services of the city of Sousse, columns `Creator`, `Editor` | possible natural person | the account that drew or changed a record. The program names the columns it wants and never these |
| Petroleum titles, maritime zones, earthquakes, faults, aquifers, burnt areas | no personal data | companies, states and events |

## What follows for the design

These are engineering choices, not legal ones.

| Rule | How it is kept |
|---|---|
| A program never returns the hidden properties of a file | it has no use for them |
| The recordings in [`fixtures/publications/`](../../fixtures/publications/README.md) have the names overwritten | a test fails when one still carries an author |
| The text of a page is returned as published, its contact block included | as `read_pdf_resource` does for a catalogue file ([ADR-0013](../05-architecture/decisions/ADR-0013-personal-data-in-relayed-portal-rows.md)) |
