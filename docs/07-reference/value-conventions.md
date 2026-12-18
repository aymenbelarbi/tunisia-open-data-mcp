# Value conventions: numbers, dates, time zone, units

What the servers do with the numbers and dates they read, and what they leave exactly as the
portal published it. Values are carried verbatim; where a normalised value exists it sits
beside the raw one. Nothing here is a legal or statistical conclusion.

## Numbers in spreadsheet and CSV cells (`tn-tabular`)

One grammar decides whether text is a number (`Cell::as_f64` and column type inference use
it): an optional sign, digits, at most one decimal separator (`.` or `,`), and optional
grouping of thousands with a space, a no-break space (U+00A0) or a narrow no-break space
(U+202F), in groups of exactly three digits.

| Text | Outcome |
|---|---|
| `30.5`, `12,5` | a number (30.5, 12.5) |
| `4 069 681` | the integer 4069681 |
| `1 234,5` | 1234.5 (the space group fixes the comma as the decimal separator) |
| `1,234` | text, with a caveat: it can be 1234 or 1.234, and the text does not say which |
| `1,234,567`, `1.234,5`, `1,234.5` | text, with the same caveat |
| `NaN`, `inf`, `1E3`, `12%` | text: not numbers |
| `01`, `007` | text: a code with a leading zero |

A column holding any text that is not a number is typed `text`. Cells that are ambiguous are
counted and the result carries a `partial_coverage` caveat naming how many.

A workbook stores every number as a double. A whole number that an `i64` holds exactly comes
back as an integer, as CSV gives it (`2011`, not `2011.0`). The workbook's display format is
not consulted: a cell shown as `5.00` that holds 5 is returned as 5.

## Dates

- A workbook date cell is rendered as ISO 8601: `2023-03-15`, or `2023-03-15T23:59:59` when it
  has a time (`.mmm` is added when it has milliseconds). A duration is `h:mm:ss`.
- A date-formatted cell whose number is outside what a date can be (negative, or past
  9999-12-31) is returned as `#INVALID_DATE:<the number>` and counted in a caveat. It is never
  clamped to a plausible date.
- Dates in text cells and in portal fields are returned as the portal wrote them. Patterns
  seen in the recorded fixtures: ISO 8601 (`2023-03-15`), and `DD/MM/YYYY hh:mm:ss` for the
  INS `TIMESTAMP`. No pattern is converted into another.

## Time zone

No server converts time zones. Times a portal publishes without a zone are returned without
one. Assumption to read them by: Tunisia is Africa/Tunis, UTC+1 all year with no daylight
saving since 2008 (IANA time zone database, <https://data.iana.org/time-zones/tzdb/>).

## Units and currency

Units and currency are returned as published. INS writes the Tunisian dinar as both `DT` and
`Dt`; both occur and neither is rewritten. No value is converted, scaled or rounded, and no
currency or unit code is added where the portal gave none.
