# ADR-0035: An answer with several geographic sources names each, and merges none

| Field | Value |
|---|---|
| Status | ACCEPTED |
| Date | 2027-01-01 |
| Decided | 2027-01-01. The owner approved the plan for geographic sources and told the AI agent working on this repository to implement all of it without waiting for them. The agent decided; the owner can reverse it |
| Decision owner | Product Owner |
| Questions | Q049, Q050 and Q057 of the audit of 2026-12-12, for geography |
| Decision issue | [#673](https://github.com/aymenbelarbi/tunisia-open-data-mcp/issues/673) |

![Class diagram. An answer has one list of sources and many records. Each record points to exactly one source by its id. A source has its publisher, its authority class, its edition or date, its terms and its attribution. Two records of the same place from two publishers stay two records.](../../assets/diagrams/adr-0035-sources.svg)

## Context and problem

The envelope of an answer names one source. A list of schools and museums near a point comes from two publishers with two
sets of terms, and one line of attribution would be wrong for one of them.

## Decision drivers

- Terms differ: one publisher asks for its name, another for the date of its last update, a third states none.
- Two records that look like the same place can be two places, and the reader can judge that better than a program.
- A reader wants to know who says it: a ministry, an international body, volunteers.

## Options considered

| Option | Taken |
|---|---|
| A. One source line for the whole answer | no |
| B. Full source details on every record. Exact, and repeats some 400 bytes a record | no |
| C. An id on each record and one list of sources | **yes** |

## Decision

| Field | Level | Type | Absent when |
|---|---|---|---|
| `source_id` | record | text, an id of the list of sources | never |
| `sources[].id`, `title`, `publisher` | answer | text | never |
| `sources[].authority` | answer | `official`, `community` or `derived` | never |
| `sources[].url` | answer | the address read, or the file a recorded table came from | never |
| `sources[].edition` | answer | text: an edition or the date of the data | the publisher states neither; then `edition_note` says so |
| `sources[].retrieved_at` | answer | UTC time of the read, or the day the table was recorded | never |
| `sources[].terms`, `attribution` | answer | the publisher's words in their language, or "none stated" | never |
| `point_kind` | record | `published`, `representative` or `centroid` | the record has no point |

1. **`official`** means that a Tunisian public body publishes the record as its own. **`community`** means that anyone can
   write to the source. **`derived`** means everything else: made from other data by an international body, a
   university or a company. The class is a fact about the publisher and says nothing of quality.
2. **Records are never merged, and never declared the same place.** The answer may count records per source.
3. **Terms stay apart.** Each source has its own, and no rule picks the strictest.
4. **No coordinate is made up.** A record without one has none.
5. **No percentage of confidence.** An answer that compares sources gives a word and the rule behind it
   ([ADR-0036](ADR-0036-what-a-geographic-answer-computes.md)).
6. **The programs of today do not change.** The list of sources is in the answers of `tn-geo-mcp` only.

Point 7 of [ADR-0004](ADR-0004-provenance-quality-freshness-and-usage-rights-metadata.md) asked to look again at a list of
transformations when a tool links records across sources. This one puts records side by side and links none, so the list
stays out. What was done to a recorded table is in its header.

## Consequences and trade-offs

- A museum that two publishers list appears twice.
- An answer with ten sources carries ten sets of terms, some 3,000 bytes.

## Review this decision when

- a tool is proposed that says two records are the same place;
- a publisher's terms ask for more than a name, a date and a link.

## Related work

- [`reuse-conditions-register.md`](../../07-reference/reuse-conditions-register.md) holds the terms.
- [#749](https://github.com/aymenbelarbi/tunisia-open-data-mcp/issues/749) and
  [#772](https://github.com/aymenbelarbi/tunisia-open-data-mcp/issues/772) build the answers.
