# ADR-0024: Which public sources are admitted

| Field | Value |
|---|---|
| Status | ACCEPTED |
| Date | 2026-12-27 |
| Decided | 2026-12-27 by the repository owner: public data that is relevant to Tunisia is added, the absence of a licence does not stop it, the project stays open source, and the budget, energy, rainfall and food prices come first. The AI agent working on this repository wrote the five tests that make the decision checkable; the owner can change them |
| Amended | 2027-01-02, in point 2: two more kinds of publisher, `research` and `company`, and what each kind means (#754) |
| Decision owner | Product Owner |
| Questions | None from the audit of 2026-12-12 |
| Decision issue | [#554](https://github.com/aymenbelarbi/tunisia-open-data-mcp/issues/554) |

![A source is read when it answers without an account, payment or robot check, is about Tunisia, has a dated record of how it works, is not a register of private persons, and has a way to notice when it changes. One failed test keeps it out. Its terms of reuse are reported and do not decide. Every answer names the kind of publisher.](../../assets/diagrams/adr-0024-five-tests.svg)

## Context and problem

[ADR-0001](ADR-0001-product-boundary-and-operating-modes.md) fixed the first version at seven
sources and admitted public bodies only. [ADR-0018](ADR-0018-energy-figures-from-the-national-catalogue.md)
left the energy ministry's own site unread until its reuse terms were known, and none could be
found. A survey of 158 Tunisian addresses on 2026-12-27 found that much of what people ask about
is not in any catalogue: the budget, the monthly energy report, daily rainfall, wholesale prices.
It sits as files on the publishers' own sites, mostly with no statement about reuse.

Each new source would reopen the same two questions: is it in scope, and may it be read without a
stated licence. This record answers them once.

## Decision drivers

- A person who asks a question about Tunisia wants the figure, whoever publishes it.
- A reader must be able to tell an official figure from a citizen's report.
- The project copies nothing: it reads a public page when asked and says where the figure came
  from ([ADR-0010](ADR-0010-caching-persistence-and-history.md)).
- A source that breaks without anyone noticing gives wrong answers later.

## Options considered

| Option | Taken |
|---|---|
| A. Keep the seven sources. No new upkeep. The budget, energy and prices stay out of reach | no |
| B. Public bodies only. One simple rule. Reports of water cuts and international data stay out, whatever their worth | no |
| C. Any public source that passes five tests, with its kind shown. It matches the owner's decision. It costs one field on every answer | **yes** |

## Decision

Option C.

1. **A source is admitted when all five hold.**
   1. It is public: it answers without an account, a payment or a robot check.
   2. It is about Tunisia and answers questions people ask.
   3. A dated reconnaissance entry answers the eight questions of the
      [entry template](../../07-reference/RECON-2026-08.md#7-entry-template-for-a-new-source).
   4. It is not a register of private persons.
   5. The entry says how a change or a stop at the source would be noticed.
2. **The kind of publisher is shown.** An answer carries `publisher_kind`: `public_body`,
   `international_body`, `research`, `company`, `civil_society` or `citizen_reports`. The field
   arrived with the first source admitted under this record.

   | Kind | Who |
   |---|---|
   | `public_body` | a Tunisian public body |
   | `international_body` | an international organisation, or a public body of another country |
   | `research` | a university or a research institute |
   | `company` | a company |
   | `civil_society` | an association |
   | `citizen_reports` | anyone: the data are what citizens report |
3. **Terms of reuse are reported and do not gate.** The register
   `crates/tn-mcp-common/data/reuse-conditions.json` gets one entry per publisher: the terms as
   published, or that none were found, with the date. An answer relays that. The project gives no
   legal opinion, and a publisher that asks not to be read is not read.
4. **The order is the owner's.** Budget and debt first, then the energy report, then rainfall and
   wholesale prices.

## Consequences and trade-offs

- Point 5 of ADR-0001 is amended: public bodies are no longer the limit. Its demand for a recorded
  entry before any code stays.
- ADR-0018 is superseded: the energy ministry's site will be read. What it says about the national
  catalogue stays true, and the catalogue stays one way to the same series.
- A user who republishes figures has to check the terms alone where the publisher states none. The
  answer says that none were found.
- Every source adds upkeep. The fifth test makes that cost visible before the work starts.
- Citizen reports can be wrong. They are never mixed with official figures in one table, and
  `publisher_kind` says what they are.

## Review this decision when

- a publisher asks the project to stop reading its site;
- a Tunisian rule on the reuse of public information changes;
- a source is proposed that passes the tests and holds data about identifiable people.

## Related work

- [`RECON-2026-12-27.md`](../../07-reference/RECON-2026-12-27.md): the first three sites examined
  under this record.
- [ADR-0025](ADR-0025-one-program-for-publishers-of-files.md): where they are built.
- [ADR-0013](ADR-0013-personal-data-in-relayed-portal-rows.md): personal data in relayed rows.
