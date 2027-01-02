# ADR-0037: What a robots file closes, when a site counts as unreachable, and plain HTTP

| Field | Value |
|---|---|
| Status | ACCEPTED |
| Date | 2027-01-01 |
| Decided | 2027-01-01. The owner decided three points: a site that serves only plain HTTP can be admitted, the three catalogues whose robots files close their API stay until an alternative is found, and a restricted source does not enter the repository. The AI agent working on this repository decided the rest under the owner's instruction to implement the plan; the owner can reverse it |
| Amended | 2027-01-02: the terms of a site are read for a clause on automatic access (decision 5). 2027-01-02: the culture catalogue left the exceptions of decision 3, because [ADR-0040](ADR-0040-a-catalogue-read-by-its-open-pages.md) reads it by its open pages |
| Decision owner | Product Owner |
| Questions | Q057 and Q247 of the audit of 2026-12-12, for access |
| Decision issue | [#681](https://github.com/aymenbelarbi/tunisia-open-data-mcp/issues/681), [#686](https://github.com/aymenbelarbi/tunisia-open-data-mcp/issues/686) |

![Flowchart for a new site. Does its robots file close the path to every program? If yes it is not read. If no: does it answer from inside Tunisia? If it gave no answer on two days it is unreachable and not added. If it answers: does it serve HTTPS with a chain that verifies? If yes it is read over HTTPS. If its chain lacks a certificate, that certificate is added for this host alone. If the certificate is expired or names another site it is not read. If it serves plain HTTP only it is read if it is on the named list, and the answer says so.](../../assets/diagrams/adr-0037-may-it-be-read.svg)

## Context and problem

98 Tunisian public sites gave no answer to the network this project is developed on. Asked from Tunis on 2027-01-01, 90
of them answered. Of the 90, 23 serve HTTPS with a chain that verifies, 26 serve HTTPS with one that does not, and 41
serve plain HTTP only. Their robots files were read the same way:

| Robots file | Sites |
|---|---|
| none | 67 |
| closes administration pages and the like | 16 |
| closes the API path to every program | 3, all read by this project since before |
| closes the whole site | 1 |
| no answer | 3 |

Three questions had no written rule: what a robots file means for a program that answers one person's question, from where
a site has to be tested, and what to do without HTTPS.

## Decision drivers

- A publisher that asks not to be read is not read ([ADR-0024](ADR-0024-which-public-sources-are-admitted.md)).
- Calling a working public site dead is an error about the publisher, and an answer repeats it.
- Anyone between the site and the reader can change a page sent over plain HTTP.

## Options considered

| Option | Taken |
|---|---|
| A. Robots files are for crawlers, and this project ignores them | no |
| B. A path closed to every program is closed to this one, in every use | **yes**, with the exceptions in point 3 |
| C. Switch certificate checks off for the 26 sites | no, never |

## Decision

**What a robots file closes**

1. **A maintainer reads and records a host's robots file before the first probe or download,** and keeps to its
   `Crawl-delay`.
2. **A path that the group `User-agent: *` closes is not read,** by a probe, by the recording of reference data, or by a
   program at run time. A host that closes every path is not added. A missing file closes nothing.
3. **Exceptions, by name:** the national and agriculture catalogues (the owner's decision of 2027-01-01), and the
   Humanitarian Data Exchange, admitted on the same day by
   [#611](https://github.com/aymenbelarbi/tunisia-open-data-mcp/issues/611) for its documented interface.
   The culture catalogue was one of them until [ADR-0040](ADR-0040-a-catalogue-read-by-its-open-pages.md) found another
   way; [#820](https://github.com/aymenbelarbi/tunisia-open-data-mcp/issues/820) does the same for agriculture. No host is
   added to this list without the owner.
4. **A group that names other programs,** such as the crawlers of AI companies, does not speak to this one. The servers
   send their own name and ask for what a person asked.

5. **The terms of a site are read for a clause on automatic access,** in a browser where a script draws the page (added
   2027-01-02). A site whose terms forbid every program is treated as one whose robots file closes every path, whatever the
   licence of its data. An open licence still allows a copy that somebody fetched by hand. Two sources had entered the list
   by their licence and the silence of their robots file, and left it again when the clause was found.

**What unreachable means**

6. **A site is unreachable when a request from inside Tunisia got no answer on two different days.** A test from abroad
   alone never shows it.
7. **A site that answers in Tunisia and not abroad is reachable.** Its entry records both results.
8. **When such a site does not answer a caller,** the tool names the source and the day it last answered, and says:
   "This site answers from inside Tunisia and often refuses connections from abroad."

**Certificates and plain HTTP**

9. **Certificate checks are never switched off.** Where the site forgets to send an intermediate certificate, that
   certificate is added for this host alone, as for the national catalogue today. A certificate that has expired, names
   another site or is signed by nobody keeps the site out.
10. **A site that serves only plain HTTP is read on four conditions:** its name is on a list of its own; every answer says
   that the connection was not encrypted and the data can have been changed on the way; a figure is never called
   confirmed on that reading alone; and it is read over HTTPS from the day it serves it.

## Consequences and trade-offs

- Three of the 90 sites stay closed to this project, or need the owner.
- The 19 sites with a certificate that is expired, self-signed or for another name are not read until they repair it.
- Reading a site from abroad needs a route through Tunisia, which
  [ADR-0039](ADR-0039-route-to-tunisian-sites-from-abroad.md) decides.

What a robots file means in Tunisian law is a question for a lawyer, in the register of owner actions.

## Review this decision when

- a publisher writes to say what it allows;
- the lawyer's answer arrives;
- one of the three catalogues opens its API path, or an alternative is found.

## Related work

- It adds to the tests of [ADR-0024](ADR-0024-which-public-sources-are-admitted.md): test 1 is checked from inside
  Tunisia, and "without a robot check" includes the robots file.
- The results per site are in [`GEO-RECON-2027-01.md`](../../07-reference/GEO-RECON-2027-01.md).
