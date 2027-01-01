# Register of personal data in three publishers' files — 2026-12-28

This adds three sites to the [register of 2026-12-18](PERSONAL-DATA-REGISTER-2026-12-18.md), with
the same four classes: the finance ministry, the energy ministry and the agriculture observatory
(ONAGRI). It was made before any program read them. Since then `tn-publications-mcp` reads the six
workbooks and pages 5 to 12 of the monthly bulletins, and returns none of their hidden properties. The
contact on page 2 of a bulletin is not among those pages. Like the first
register, it names places in files and never a person, and it draws no legal conclusion.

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

The records of all 161 Tunisian datasets were read, not the files. No record carries a maintainer's or an
author's e-mail address (*no personal data* for those fields). Records carry identifiers of user accounts:
*possible natural person*, and the servers do not return them. One description carries an organisation's
address: *organisational contact*. The exchange marks files of records of persons `microdata`. None of the
1,082 is marked, and the servers refuse to open one that is. The content of the files: *unknown*.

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

## What follows for the design

These are engineering choices, not legal ones.

- A program never returns the hidden properties of a file. It has no use for them.
- The recordings in [`fixtures/publications/`](../../fixtures/publications/README.md) have the names
  overwritten. A test fails when a recording still carries an author.
- A tool that returns the text of a page would return the contact block of the bulletin as it is
  published, as `read_pdf_resource` does for a catalogue file. The posture for that is the one of
  [ADR-0013](../05-architecture/decisions/ADR-0013-personal-data-in-relayed-portal-rows.md).
