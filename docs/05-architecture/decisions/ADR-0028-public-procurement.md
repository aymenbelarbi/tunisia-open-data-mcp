# ADR-0028: Public procurement is read through the site's own list, and people who won are not named

| Field | Value |
|---|---|
| Status | ACCEPTED |
| Date | 2027-01-01 |
| Decided | 2027-01-01. The owner told the AI agent working on this repository to ship the remaining issues of the plan together. The agent, as Technical Lead, decided from the measurements of the same day; the owner can reverse it |
| Decision owner | Technical Lead |
| Questions | None from the audit of 2026-12-12 |
| Decision issue | [#601](https://github.com/aymenbelarbi/tunisia-open-data-mcp/issues/601) |

![The list page of the procurement portal holds no lines, because a browser fills it from a feed. The program asks the same feed for what one person asked, at most once a second. It does not copy the list, which would take some 1,550 requests and be old the next morning. Companies that won are named, and people are not.](../../assets/diagrams/adr-0028-ask-the-feed.svg)

## Context and problem

The national procurement portal holds calls for tenders and their results since 2010. It has no documented
interface. Its two list pages ask the site itself for their lines, as JSON, and the page of a result names who won:
a company or a person. What was measured is in
[`RECON-2027-01-01.md` § 4](../../07-reference/RECON-2027-01-01.md#4-public-procurement-wwwmarchespublicsgovtn).

Two questions follow. May a program use an interface that nobody documents? And what does it do with the name of a
person?

## Decision drivers

- The list is public, and `robots.txt` allows it.
- An interface without documentation can change on any day.
- Who supplies the State is a matter of public interest. A person's name in an answer can be copied anywhere.
- Ninety-seven thousand notices cannot be read page by page.

## Options considered

| Option | Taken |
|---|---|
| A. Read the HTML pages. They hold no lines: a browser fills them from the same feed | no |
| B. Ask the feed that the page asks, for what one person asked | **yes** |
| C. Copy the whole list and search it here. At a hundred lines a request, some 1,550 requests to a public site, and a copy that is old the next morning | no |

For the winners: give every name; give none; **give companies and leave people out** (chosen).

## Decision

1. **The program asks the feed of the list page**, with the page's own parameters, at most once a second, and keeps an
   answer for five minutes. It does not walk through the list.
2. **The site's own search finds the words.** No second search is built.
3. **Only fields that are known are given.** A label that the page of a result adds later is not passed on until someone
   has looked at it.
4. **A winner is named when the page says `Personne morale`.** For anyone else the answer gives the amount and says
   that a person's name was left out.
5. **No total is made.** The amounts stand on each result's page and not in the list, so a sum by buyer or firm would
   need thousands of pages, and would be wrong where a page has no amount.

## Consequences and trade-offs

- When the site changes its feed, the tool stops with a message that names the page. It does not guess.
- A small trader who won under their own name does not appear. The page itself is public and is linked.
- Questions such as "who won most" have no answer here, and the tool says so.

## Review this decision when

- the site documents an interface or opens its data as files;
- someone with a public-interest reason needs the names of people, and a lawyer has looked at it.

## Related work

- [#602](https://github.com/aymenbelarbi/tunisia-open-data-mcp/issues/602) builds it.
- [MCP-16](../../02-server-specs/MCP-16-marchespublics-gov-tn-16.md) has the rules in full.
