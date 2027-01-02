# Legal questions about geographic data

Questions for a qualified lawyer that came up while geographic sources were examined in December 2026 and January
2027. Nobody has answered them, and this page draws no conclusion. It is the annex to
[OA-58](../01-program/OWNER-ACTIONS.md#oa-58-qualified-review-of-the-questions-on-geographic-data).

Each question names the text it turns on, so that the lawyer can start there.

## Sources the product reads

| # | Question | Text |
|---|---|---|
| 1 | The World Bank publishes outlines of Tunisian delegations under CC BY 4.0. Their codes equal those of an international set whose terms are stricter. Does the World Bank's grant stand alone? | CC BY 4.0, section 2(a); [ADR-0038](../05-architecture/decisions/ADR-0038-boundaries-of-delegations.md) |
| 2 | Do the statistics institute's conditions of use apply to outlines made by others from its units? | The institute's conditions; CC BY 4.0, section 2(b) |
| 3 | The maps of the Ras Jebel aquifer are under a share-alike licence. Does an answer that lists one of their values beside values of others have to carry that licence? | CC BY-SA 4.0, sections 3(b) and 4(b) |
| 4 | If a record states no date of its last update, is reuse with "not stated" valid? Is the date of a change in the catalogue enough? | National licence for open public data, article 4 |
| 5 | Must a simplified outline or a computed centre be declared as modified? | National licence, article 4 |
| 6 | Does the national licence cover a dataset whose record says `other-open`, `notspecified` or nothing, because it is on the national portal? | Decree 2021-3, article 11; national licence, article 2 |
| 7 | The industry portal names a licence of its own. Does it allow commercial reuse, and how does it stand with the decree and the national licence? | That licence; decree 2021-3, article 11; national licence, article 6 |
| 8 | The environment ministry's pages read "Tous droits réservés". May its files be returned at all? Does a request under the law on access to information help? | Decree 2021-3, article 11; law 2016-22 |
| 9 | Which protection of databases applies where the project, an operator and a user are, given that the Tunisian law protects databases that are intellectual creations? | Law 94-36, article 6, as amended; CC BY 4.0, section 4 |

## Maps and land in Tunisian law

| # | Question | Text |
|---|---|---|
| 10 | Does a private or foreign project that publishes maps or geographic data of Tunisia need the agreement of the defence ministry, or a filing? Is it different for boundaries, layers made from satellites and sensitive sites? | Law 88-83, as amended by laws 2009-24 and 2024-14; law 74-100; the order of 1995 on aerial photography |
| 11 | Does the decree on place names affect a private list that gives variants of names, or identifiers of its own? | Decree 1299 of 2013 |
| 12 | What are the rules for reading and reusing data on parcels? | Law 74-100; law 2009-26; rules of the land registry |
| 13 | What is the effect, in law, of a robots file that closes a path to every program, for a program that a person starts for one question? | [ADR-0037](../05-architecture/decisions/ADR-0037-what-may-be-read-and-what-reachable-means.md) |

## Position of a person

| # | Question | Text |
|---|---|---|
| 14 | Is a coordinate in a request personal data, alone or together with an address or the label of a token? Does passing it on to a publisher need a declaration, a consent or an authorisation? | Law 2004-63, articles 4 to 7, 47 and 50 to 52 |
| 15 | Does that law apply to an operator outside Tunisia who serves users in Tunisia? Has a law that replaces it been adopted? | Law 2004-63 and the pending bill |
| 16 | Does a future paid hosted service change any answer on this page? | All terms that exclude commercial use; [OA-07](../01-program/OWNER-ACTIONS.md#oa-07-qualified-review-of-each-sources-reuse-terms-then-the-instruments-table) |

## If a source under the Open Database License is ever proposed

No such source is in the product. These questions have to be answered before one is added.

| # | Question | Text |
|---|---|---|
| 17 | Is an extract of Tunisia, filtered by kind of place and with nothing added, a derivative database? | ODbL 1.0, definitions and 4.4(b) |
| 18 | If it is, is it enough to publish the filter and a reference to the source file, or must the file itself stay available? | ODbL, 4.6 |
| 19 | If it is compiled into an Apache-2.0 program, do a separate free copy and a notice meet the licence, and does the program's own licence stay as it is? | ODbL, 2.3(a), 4.2 and 4.7 |
| 20 | Does the project have a duty of its own when the software downloads the extract at an operator's command? | ODbL, "Convey", "Publicly" and 4.8 |
| 21 | Is a structured answer a produced work, an insubstantial extract or a part of the database? Does the number of records change that? | ODbL, definitions, 4.3 and 6.2 |
| 22 | Is a credit in the text of the answer enough when an assistant made by another company may not show it? | ODbL, 4.3 |
| 23 | If one answer lists such records and a ministry's records side by side, or places one inside an official outline, is it still a collective database? | ODbL, 4.4 and 4.5(a) |
| 24 | What limit on volume or repetition keeps the reading of users of a hosted service from being a substantial re-use by the operator? | ODbL, "Substantial" and 6.2 |
