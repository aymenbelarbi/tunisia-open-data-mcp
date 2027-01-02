# Geographic questions: from a question to evidence

The design of `tn-geo-mcp`, for the person who changes or reviews it: what the program knows about each source, how it
picks one, when it reads a second, what it compares, and how it says how sure it is. What each tool takes and returns is
in [MCP-21](../02-server-specs/MCP-21-geography-21.md). The decisions are in ADR-0030 to ADR-0038, and each rule below
links to its own.

The rule behind all of them came from the project's owner: never use a source only because it is there. Use the one that
fits the question best, add another only when it adds something, and let every statement be traced to its data.

## Contents

- [What it has to do](#what-it-has-to-do)
- [Who does what](#who-does-what)
- [What is known about a source](#what-is-known-about-a-source)
- [Why Tunisian data stands beside data from elsewhere](#why-tunisian-data-stands-beside-data-from-elsewhere)
- [Which source answers](#which-source-answers)
- [Reading, and what happens when a publisher is silent](#reading-and-what-happens-when-a-publisher-is-silent)
- [Comparing two values](#comparing-two-values)
- [How sure an answer is](#how-sure-an-answer-is)
- [What an answer holds](#what-an-answer-holds)
- [Files the program carries](#files-the-program-carries)
- [Five questions, followed through](#five-questions-followed-through)
- [Tests](#tests)
- [Where the rest is written](#where-the-rest-is-written)
- [When this design has to change](#when-this-design-has-to-change)

## What it has to do

| Requirement | Checked by |
|---|---|
| **Same question, same plan.** The choice uses no clock but the month, no network and no chance | 98 recorded plans in `tests/conformance/golden/geo-plans/`, and `four_things_hold_for_every_plan` in `crates/tn-geo/tests/route.rs` on 6,000 made-up questions |
| **Only admitted sources.** A source that the evidence does not admit cannot be in the program | `tests/conformance/tests/geo_sources.rs`, `tests/conformance/tests/terms_register.rs` |
| **No number of its own.** A value is a publisher's, or the difference of two | `no_rule_of_the_evidence_engine_blends_or_estimates` in `tests/conformance/tests/geo_sources.rs` |
| **Bounded.** The cost is known before the first request | `no_evidence_costs_more_requests_than_the_ceiling` in `crates/tn-geo-server/tests/request_ceilings.rs` |
| **Explained.** Each source says why it was used, each one left out says why not | `crates/tn-geo-server/tests/evidence.rs` |
| **Short.** An answer stays under 40,000 bytes | the same |

## Who does what

![A component diagram in three groups. In tn-geo-server are the tools, which check the arguments, the reading, which carries out a plan, and the answer, which writes the text and the fields from the same facts. In tn-geo are the tables of sources and indicators, the plan, the comparison and the confidence rules: all without a network or a clock. Below are the three ways to read: recorded tables in tn-geo, grids through tn-geo-grid, and places. Only tn-http reaches a publisher, directly or through the relay in Tunisia.](../assets/diagrams/geo-evidence-parts.svg)

| Part | Does | Never does |
|---|---|---|
| `tn_geo::catalog`, `crates/tn-geo/data/sources.toml` | one entry a source: who answers for it, how it was obtained, what it was made from, its terms | hold a source that is restricted or was not reached |
| `tn_geo::indicator`, `crates/tn-geo/data/indicators.toml` | the closed list of what can be asked: kind of fact, unit, tolerance, what is worth showing beside it | accept a word that is not listed |
| `tn_geo::route` | turns a question into a plan: what to read first, second and beside, and what was left out | make a request, read free text, look at the day |
| `tn_geo_server::offers` | joins every layer, grid and recorded table to its source and its indicators | |
| `tn_geo_server::evidence` | reads what the plan says, plans again when a publisher fails, writes the answer | follow an address that a caller gave |
| `tn_geo::normalise` | units and times, and a reason where there is no value | fill a gap |
| `tn_geo::compare` | says whether two values can be compared, and whether they agree | change a value, or choose between two |
| `tn_geo::confidence` | one of three words and the rule that gave it | use a fact that the answer does not show |

The server never reads the user's sentence. The assistant turns it into an `indicator`, a place, a time and a `purpose`.
A program that guesses what a sentence means would be a second, weaker model whose guesses nobody can test
([ADR-0036](decisions/ADR-0036-what-a-geographic-answer-computes.md), point 5).

## What is known about a source

National or international is one question. How a value came to exist is another, and it can go the other way: the
ministry's own rain gauge and a foreign satellite are both good evidence, of different kinds. So each source has five
properties, each with exactly one value.

| Property | Values | Decides |
|---|---|---|
| `authority`: who answers for the content, wherever it is hosted | `national` (a Tunisian public body), `external` | who comes first for names, codes, limits, permits and plans |
| `evidence`: how the value was obtained | `administrative_record`, `direct_measurement`, `satellite_observation`, `interpolated`, `model`, `derived_product` | who comes first for what is measured |
| `read_as`: how the program reads it | `fixed_reference`, `live_features`, `grid_values`, `link_only` | the cost, and what can fail |
| `lineage`: what it was made from | names of instruments, surveys and registers; empty when its publisher does not say | whether it can check another source |
| the indicators it serves | 59 in 11 themes | which questions reach it |

The first two are [ADR-0035](decisions/ADR-0035-several-sources-in-one-answer.md), point 1. The maps of the city of
Sousse are on a foreign host and are `national`. The outlines of delegations are `external`, because the World Bank
draws them, although each has a Tunisian code ([ADR-0038](decisions/ADR-0038-boundaries-of-delegations.md)).

Whether a source may be in the table at all is settled before, by
[ADR-0037](decisions/ADR-0037-what-may-be-read-and-what-reachable-means.md). The program knows 63 sources, which cover the 87
that the [evidence](../07-reference/GEO-RECON-2027-01.md#2-result-in-numbers) admits: one entry can stand for several files
of one publisher.

## Why Tunisian data stands beside data from elsewhere

| Reason | Example |
|---|---|
| Each has what the other lacks. Tunisian bodies say what a place is called, where it ends, what is permitted there and who was counted. None of those admitted so far publishes a grid, so what varies over the ground comes from elsewhere | "How much did it rain in Sbikha in November?" takes the delegation from the census and the rain from a grid |
| A value that an independent method confirms is worth more | two satellites that share nothing put the ground at one point of Tunis within the tolerance of each other |
| A difference is information, so it is shown | the census counts the people of a unit, a model spreads them over cells: the answer gives both and says why they cannot be compared |
| The Tunisian definition is the legal one | the decree creates a delegation, and the outline of an international body is a drawing of it |
| One may be silent while the other answers | most Tunisian public sites do not answer from abroad on some days ([measurements](../07-reference/GEO-RECON-2027-01.md#14-from-where-the-sites-the-programs-read-answer)) |
| The method has to be named | a census counts, a satellite sees a surface, a model estimates. The answer never turns one into another |

When a Tunisian body answers for a subject by law or by its task, and its data cannot be read, the answer says so in
`gaps` and gives the address if there is one.

## Which source answers

![A flowchart. Every source of the indicator goes through five gates in order: does it cover the place, does it have the time, are its cells small enough, does it suit the purpose, and is there enough left to read. A source that fails one is listed with the gate and the reason. Those that pass are put in order. For a fact that a body decided, a Tunisian source comes first. For a quantity, the kind of evidence comes first. Then the score, then the newer data, then the name. The first is read. If a second opinion is wanted, the next source made from something else is read too. The rest add nothing and are listed as such.](../assets/diagrams/geo-choose-a-source.svg)

### Gates

A source that does not pass is not ranked. It is listed in `rejected_sources` with the gate and a sentence.

| Gate | Refuses | Example |
|---|---|---|
| `area` | a source that does not cover the place, or says something of a point only when none is given | the study of Ras Jebel, for Gafsa |
| `time` | one with nothing for the months or years asked | a map of 2021, for 2015 |
| `resolution` | one whose cell is wider than the place, or than `largest_cell_metres` | the cell of about 110 km that holds the change of water mass, for one delegation |
| `purpose` | a grid when places are wanted; fewer than three dates when a change is | the map of land cover of 2020 and the one of 2021, each made once by its own version of the method |
| `cost` | one that needs more reads than are left | a change over the months, which takes three reads, with `max_reads` at 2 |
| `adds_nothing` | one that fits while another already answers | a third map of heights |

### Order

1. For what a body has decided or registered: Tunisian before others, then the kind of evidence. For what is measured:
   the kind of evidence, in the order of the table above, then Tunisian before others.
2. The score, from 0 to 100.
3. The newer data, then the name, so that a tie always ends the same way.

| Part of the score | Most | Counted so |
|---|---|---|
| `spatial` | 30 | 30 when a cell is at most a tenth as wide as the place, 5 less for each step after it (a fifth, two, three, four fifths, the whole); 30 for places and tables. A point counts as 1 km wide |
| `time` | 25 | 5 less for each month or year between the data and the time asked |
| `coverage` | 20 | the share of the place that is covered, in twentieths |
| `terms` | 15 | 15 when the publisher states terms, 8 when it states none |
| `cost` | 10 | 10 for one read or none, 7 for up to four, 4 for up to twelve |

The weights are this project's choice and no measurement. They are in the answer, part by part, so anyone can add them
up again, and a change of one shows in the recorded plans.

### A second source

It is read when `corroborate` is `always`, or when it is left at `when_useful` and one of these holds: the purpose is
`compare` or `trend`; the first source is a model; it covers only a part of the place; its newest value is older than
three of its own steps.

It counts as a check only when it was made from something else. Two products of one satellite can be wrong together. When
only such a source exists it is shown, `independent` is false, and the answer says that it is no check.

With the purpose `context`, up to five other indicators are shown beside the answer, one source each. They are never a
check.

### In short

```text
plan(question):
    for each source of the indicator:
        the first gate it fails  -> refused, with the gate and the reason
        none                     -> passed
    put passed in order: kind of fact, score, newer, name
    first  = passed[0], or none: say why, and give the links
    if a second is wanted:
        second = the next one made from something else, at the time of the first
        if there is none: show the best of the others, and say that it is no check
    if the purpose is context: the best source of each indicator worth showing beside it
    everything else -> refused, because it adds nothing
```

## Reading, and what happens when a publisher is silent

![A flowchart. The program plans with every source, then reads the steps of the plan at the same time, each for at most 60 seconds. If all answered, it compares, judges and writes the answer. If one did not, that source is taken out, what was read is kept, and the question is planned again by the same rules. This happens up to three times. After that, or when no reads are left, the answer comes without the missing value and names the source that was silent.](../assets/diagrams/geo-evidence-fallback.svg)

| How | One read is | Requests for it |
|---|---|---|
| recorded tables | nothing: they are in the program | 0 |
| places and zones | one layer, whole, kept for a day | usually 1 or 2, at most 4 |
| a grid | one cell of one file | one to six |
| a link | nothing: its address is given | 0 |

- At most 24 reads a call, of them at most 16 cells, and at most 12 months or years of one layer. `max_reads` lowers it
  ([ADR-0036](decisions/ADR-0036-what-a-geographic-answer-computes.md), point 6).
- A source that replaces another is named in `substitutions`, with what failed. It is never swapped in silence.
- The caller's position goes to a publisher only where a service answers for nothing else, rounded, and the source
  carries `position_was_sent` ([ADR-0030](decisions/ADR-0030-geographic-questions.md)).
- Choosing a source and reaching its site are two matters. Whether a request goes straight to a Tunisian site or through
  the relay is decided below, in `tn-http` ([ADR-0039](decisions/ADR-0039-route-to-tunisian-sites-from-abroad.md)).

## Comparing two values

Five tests, in this order. The first that fails is named, and the two are `not_comparable`. The rule is
[ADR-0036](decisions/ADR-0036-what-a-geographic-answer-computes.md), point 3.

| Test | Passes when |
|---|---|
| quantity | both are of one indicator |
| unit | both are numbers in the unit of the indicator, after a conversion that is written down. Classes never pass: each publisher has its own |
| period | they are about one time by the rule of the indicator: the same month, the same year, or any for what does not change |
| size | both are cells, one at most ten times as wide as the other |
| tolerance | somebody states how far apart two such values may be: a publisher, or this project with its reason |

When all five pass, the answer has the difference, the tolerance and one word: `agree` or `differ`. A difference comes
with what can explain it: other dates, other cell sizes, a model against an observation, another zero for heights, or
that the two may mean different things. The comparison never changes which source comes first.

Only the height of the ground has a tolerance today: 10 m. For the others nobody has stated one, so their values stand
side by side and the answer says that they were not judged.

## How sure an answer is

One word for each value, by the first rule that applies. The rule is in the answer as a sentence, in `confidence_rule`.
`overall_confidence` is the lowest word among the values that the summary uses. There is no percentage
([ADR-0035](decisions/ADR-0035-several-sources-in-one-answer.md), point 5).

| Word | When |
|---|---|
| `low` | there is no value; the source planned first could not be read; an independent source says something else; less than four fifths of the place is covered; the newest value is old; a model that nothing independent supports |
| `medium` | an estimate between measurements; a model that an independent source agrees with; a second source was wanted and there is none, or it cannot be compared; a product made from other data; one cell, for a question about a whole unit; outlines that are not the legal limits tie it to the place |
| `high` | what a Tunisian body decided or registered, from its own table; a measurement or an observation that an independent source agrees with, or for a purpose that needs no second one |

## What an answer holds

![A class diagram. GeographicEvidence has a summary, an overall confidence, gaps, limitations and a cost. It holds one Query, one AreaOfInterest and a TimePeriod where there is one. It holds any number of Findings, each with its value, unit, time, method, confidence and rule, and each belonging to one EvidenceSource with its publisher, role, reason, score and terms. It holds one Validation with any number of Comparisons. It lists LinkedSource, RejectedSource and Substitution where there are any, and up to three NextCalls that are ready to run.](../assets/diagrams/geo-evidence-answer.svg)

The text of an answer is its `summary`, and every number in it is also in a field. `find_geographic_sources` returns the
plan alone: the same choice, with no request.

Choices that are not obvious:

- `value` is a number in the unit of the indicator. A class is in `class` and a number of places in `count`, so that
  nobody adds them up by mistake.
- `dataset_id` names the layer that was read, `source_id` the source it belongs to.
- A list "of today" has no `observation_date`. The day it was read is `retrieved_at`.
- A source that is linked has an address and a reason, and no values.

## Files the program carries

Which data may be recorded, and how large, is
[ADR-0032](decisions/ADR-0032-recorded-geographic-data.md). How each is rebuilt is in the
[runbook](../06-runbooks/geo-data.md).

| File | Form |
|---|---|
| `crates/tn-geo/data/divisions.tsv` | one line a unit, with a head of `#` lines that names the publisher, the address, the edition, the terms and the checksum of the original |
| `crates/tn-geo/data/delegations.tsv` | the same head. One line a delegation: its code, a tab, and its rings with `;` between them. A ring is the latitude and longitude of its first corner in millionths of a degree, then for each corner the difference from the one before. The corner that closes a ring is not written. `crates/tn-geo/src/pack.rs` reads it |
| `crates/tn-geo-server/recorded/` | five dated copies of national lists, the study of Ras Jebel as its publisher posted it, and the change of the coast |

Text was chosen over a binary form because a reviewer can see what changed. The reader names the line of a file that is
not in this form, of a ring that is no area, and of a file with too many corners. Corners are whole numbers, so a point is
inside or outside without rounding ([ADR-0034](decisions/ADR-0034-distance-extent-and-borders.md)).

## Five questions, followed through

Each was asked of the built program on 2027-01-02, and the publishers' answers are recorded in `fixtures/geo/`. The
tests repeat them without a network.

| Question | First source | Beside it | Confidence | What it shows |
|---|---|---|---|---|
| What is on record for oil and gas around 34.4 N, 8.8 E? | permits of the state oil company: 2 within 50 km | its concessions (none) and open blocks (4, one holds the point), the magnetic anomaly, a fault, 12 earthquakes | `high` | a national register, with the ground seen from elsewhere |
| How much did it rain in Sbikha in November 2026? | rain grid: 2.5 mm | plants, water used, land cover | `medium`: an estimate between measurements | the observatory's own daily reports are linked as the national source |
| How easily does pollution reach the aquifer at Ras Jebel? | the study on UNESCO's water portal: high | depth of the water, recharge, slope | `medium`: made from other data | asked whether the region loses water, the program refuses the only source: its cell is wider than the place |
| Which zone of the plan holds this point in Sousse, and how many people live there? | the city's plan of 2008; the census | for the people: a cell of a population model | `high` for the census | a count of a unit and a model of a cell stand side by side, and are not compared |
| Is the shore at Hammamet retreating? | change of the coast, measured on satellite pictures of many years | open water, depth of the sea, land cover | `medium`: a second source was wanted and none is independent | open water comes from the same satellites, so it is shown and is no check |

What a Tunisian source would add to each of the five is in
[`GEO-USE-CASE-GAPS-2027-01-02.md`](../07-reference/GEO-USE-CASE-GAPS-2027-01-02.md).

## Tests

| Kind | Holds | Where |
|---|---|---|
| Recorded plans | 98 questions, each with its whole plan. A change of a gate or a weight shows line by line | `tests/conformance/tests/geo_plans.rs` |
| Invariants | no plan goes over its limits, reads a refused source, or changes between two calls | `crates/tn-geo/tests/route.rs` |
| Tables | each test of a comparison, each rule of confidence | the unit tests of `tn_geo::compare` and `tn_geo::confidence` |
| Recorded answers | the five questions, and one answer whole | `crates/tn-geo-server/tests/evidence.rs`, `tests/conformance/golden/recorded-answers/` |
| Fields | every field that the owner asked for, under its name | `tests/conformance/tests/geo_answer_shape.rs` |
| Cells | each grid against a second reader, at eight places. A file that marks corners and one that marks centres are both among them | `crates/tn-geo-server/tests/grid_values.rs`, `crates/tn-geo-grid/tests/against_gdal.rs` |
| Hostile input | the readers of outlines and grids take any bytes | the fuzz targets `geo_areas`, `geo_coordinate`, `geo_grid_file`, `geo_grid_block` |

No indicator has readable sources of two kinds of evidence yet, so that part of the order is tested on made-up sources
only.

## Where the rest is written

The project's brief asked for five documents. They became these, so that nothing is stated twice.

| Asked for | Where it is |
|---|---|
| Research, and the list of sources | [`GEO-RECON-2027-01.md`](../07-reference/GEO-RECON-2027-01.md) |
| Design | this page, and the decisions it links to |
| Test plan | [Tests](#tests) here, and [`TESTING-STRATEGY.md`](../01-program/TESTING-STRATEGY.md) for what all programs share |
| Operations | [`geo-data.md`](../06-runbooks/geo-data.md) for the recorded files, [`relay.md`](../06-runbooks/relay.md) for the machine in Tunisia |
| What the program serves | [MCP-21](../02-server-specs/MCP-21-geography-21.md) |

The brief spells the name of the project in another way. [ADR-0016](decisions/ADR-0016-project-name-and-release-numbering.md)
holds.

## When this design has to change

- A Tunisian body publishes a grid, or one of the sites that answer only inside Tunisia is admitted: its entry goes into
  the table of sources, and the recorded plans show what it changes.
- Somebody states how far apart two values of rain, population or land cover may be: then they can be judged.
- A value for a whole area is wanted, such as the mean rain of a delegation. ADR-0036 refuses it today.
- The tool list of the program passes the size at which
  [ADR-0033](decisions/ADR-0033-geography-crates-program-and-tools.md) is reviewed.
