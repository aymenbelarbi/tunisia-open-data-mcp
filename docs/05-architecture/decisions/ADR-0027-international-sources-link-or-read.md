# ADR-0027: International sources are linked when their publisher runs a server, and read when it does not

| Field | Value |
|---|---|
| Status | ACCEPTED |
| Date | 2027-01-01 |
| Decided | 2027-01-01. The owner told the AI agent working on this repository to ship the remaining issues of the plan together. The agent, as Technical Lead, decided from the measurements of the same day; the owner can reverse it |
| Decision owner | Technical Lead |
| Amended by | [ADR-0036](ADR-0036-what-a-geographic-answer-computes.md), 2027-01-01: for geographic answers only, a difference between two comparable values may be stated |
| Questions | None from the audit of 2026-12-12 |
| Decision issue | [#610](https://github.com/aymenbelarbi/tunisia-open-data-mcp/issues/610) |

![When the publisher runs a server of its own, as the World Bank and the UN Statistics Division do, the user guide links to it. When the publisher has none, as with the Humanitarian Data Exchange, UN Comtrade and Eurostat, this project reads it. A server kept by a third party is not linked. Figures of two sources stand side by side and are never merged.](../../assets/diagrams/adr-0027-link-or-read.svg)

## Context and problem

A Tunisian figure often has a counterpart abroad: the partner country's record of the same trade, or
the same indicator for a neighbour. Nine international sources were candidates. Some publishers now
run their own MCP server. Reading the same data a second time would cost upkeep and add a second
answer to the same question.

What was measured on 2027-01-01 is in
[`RECON-2027-01-01.md` § 1](../../07-reference/RECON-2027-01-01.md#1-international-publishers-that-run-their-own-server).
Two publishers run a server that needs no account and no key:

- The **World Bank**, for its Data360 platform.
- The **United Nations Statistics Division**, for the UN System Data Commons, opened in September
  2026. It holds Tunisian series of WHO, ILO, UNESCO and UNHCR. Where the same series was compared
  with the agency's own interface, every value was the same.

No server run by the publisher was found for the Humanitarian Data Exchange, Eurostat or UN Comtrade.
Servers by third parties exist for all three.

## Decision drivers

- A publisher's own server is the better source for its data: it changes with the data.
- A person can connect several servers to one assistant.
- The project is about Tunisia. Each source read here must answer a question the national ones cannot.
- Every source read here is upkeep ([ADR-0024](ADR-0024-which-public-sources-are-admitted.md)).

## Options considered

| Option | Taken |
|---|---|
| A. Read them all. One install answers everything. Six adapters would repeat what two official servers already do | no |
| B. Link to them all. No upkeep. Partner trade records and the humanitarian catalogue would have only servers by third parties, whose care this project cannot vouch for | no |
| C. Link where the publisher runs a server, read where it does not | **yes** |

## Decision

Option C.

| Source | Decision | Reason |
|---|---|---|
| World Bank | Link | It runs its own server |
| WHO, ILO, UNESCO, UNHCR | Link, to the server of the UN Statistics Division | That server holds their Tunisian series |
| Humanitarian Data Exchange | Read | No server by the publisher. It runs CKAN, which this family reads already |
| UN Comtrade | Read, for trade with Tunisia only | No server by the publisher. It is the partner's record of Tunisia's trade |
| Eurostat | Read, for trade with Tunisia only | The same, by month, for the largest partner |

1. **A link is a page in the user guide** with the address, what the server holds and one question to
   try. This project does not pass requests on to another server and does not repeat its answers.
2. **A server by a third party is not linked.** The project cannot say who keeps it or for how long.
3. **Figures of two sources are shown side by side and never merged.** No difference is computed.
4. **An answer from a source read here says `international_body`** in `publisher_kind`.

## Consequences and trade-offs

- Health, work, education and refugee figures need a second connection. The guide shows how to add it.
- The two servers can change or stop without notice. The guide gives the date they were tried.
- The number of people UNHCR counts in Tunisia is given there by country of origin, not as one total.

## Review this decision when

- a linked server stops, asks for an account, or drops its Tunisian series;
- Eurostat, UN Comtrade or the Humanitarian Data Exchange opens a server of its own.

## Related work

- [#613](https://github.com/aymenbelarbi/tunisia-open-data-mcp/issues/613) asked for an adapter per
  agency "where no server exists". One exists for all four, so nothing is built for it.
- [#611](https://github.com/aymenbelarbi/tunisia-open-data-mcp/issues/611) and
  [#612](https://github.com/aymenbelarbi/tunisia-open-data-mcp/issues/612) build the two that are read.
