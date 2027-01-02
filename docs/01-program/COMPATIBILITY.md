# Compatibility policy

<!-- historical-count: this document counts the tools the nine original specs prescribed,
33 of them, and what became of each. That is a count of what was asked for, not of what
ships, and it must not move when the shipped surface does. Its "three tools" is likewise a
statement about one spec's § 5, not about this repository. -->

This page tells an integrator or an operator what a new version of the ten programs can
change, which behaviours it promises to keep, which it does not, and how a breaking change is
announced. Tool names, input schemas, output fields, `error` and caveat tags and environment
variables are the public contract: removing, renaming, narrowing or retyping one is a major
release with a migration note in `CHANGELOG.md`, adding one is a minor release (an environment
variable needs a safe default), and a reworded description or a bug fix that keeps the shape is
a patch.

The page also records the protocol revisions the servers answer, how they treat clients that
differ, what a server does when a portal does not answer, and what became of every tool the
original specs named. The arguments and limits of each tool are in the
[tool reference](../04-ops-reference/TOOL-REFERENCE.md), the full list of environment
variables is in [`DEPLOYMENT.md`](../04-ops-reference/DEPLOYMENT.md), and the signals that
report portal drift are in [`OBSERVABILITY.md`](../04-ops-reference/OBSERVABILITY.md).

## Contents

- [Semantic versioning, with tools as API](#semantic-versioning-with-tools-as-api): which
  change is major, minor or patch, and what pins the surface
- [What is not promised](#what-is-not-promised): result contents, data correctness, log wording
  and crate APIs
- [Breaking-change procedure](#breaking-change-procedure): the four steps of a removal
- [Deprecation convention](#deprecation-convention): the marker, the migration note and the
  script that checks them
- [Contract changes already classified](#contract-changes-already-classified): what each past
  change to the surface was counted as
- [Protocol version](#protocol-version): the revisions served and the oldest one
- [Protocol feature support](#protocol-feature-support): what a client observes, feature by
  feature
- [Client capability behaviour](#client-capability-behaviour): how clients that differ are served
- [What a client is told besides the tools](#what-a-client-is-told-besides-the-tools): cache
  hints, annotations, output schemas and the tool-list budget
- [Paging](#paging): offsets and the refusal of a stale one
- [Errors](#errors): the shape of a failure and the rules for arguments
- [Failure semantics](#failure-semantics): retry, stale cache, partial results and the absence
  of a fallback
- [Clients](#clients): which client families are targeted, long calls, and the wire behaviour
- [Environment variables](#environment-variables): the rule for new variables
- [Upstream compatibility](#upstream-compatibility): behaviour pinned against the portals
- [Portal drift is not a version event](#portal-drift-is-not-a-version-event)
- [Every tool the original specs named, and what became of it](#every-tool-the-original-specs-named-and-what-became-of-it)
- [Platforms](#platforms): what is compiled, run, tested and shipped on each system
- [Minimum supported Rust version](#minimum-supported-rust-version)
- [Parser dependencies](#parser-dependencies)
- [Verifying a build](#verifying-a-build)
- [Related documents](#related-documents)

## Semantic versioning, with tools as API

The tool surface is the public API, and it is versioned as one. A model chooses a tool by
name and fills its arguments from a schema. Both are as load-bearing as a function signature,
and neither produces a compile error when it changes: a renamed tool fails at call time, in
the field, in someone else's conversation. That makes this policy stricter than the one for a
library.

| Change | Bump | Migration note |
|---|---|---|
| Tool renamed or removed | **major** | required |
| New required input field | **major** | required |
| Input field's type narrowed | **major** | required |
| Output field removed or retyped | **major** | required |
| Enum variant removed from a caveat or status | **major** | required |
| New tool | minor | no |
| New optional input field | minor | no |
| Input field's type widened: it also accepts `null`, as when a required argument becomes optional | minor | no |
| New output field | minor | no |
| New enum variant added | minor | see below |
| Description reworded | patch | no |
| Bug fix with unchanged shape | patch | no |

![A change that removes, renames, narrows, retypes or newly requires anything is a major release, with a migration note in the changelog. Otherwise, a change that adds a tool, an optional input field, an output field or an enum variant is a minor release. Anything else, such as a reworded description or a bug fixed with the shape unchanged, is a patch release.](../assets/diagrams/version-bump.svg)

### Adding an enum variant is a minor change

A client that matches exhaustively on `Caveat` does not handle a new variant. A major bump
for every new caveat worth reporting would either freeze the vocabulary or churn the major
version for what is strictly more information. So a new variant is a minor change, it is
listed in the changelog under Added, and a client treats an unknown caveat as "something is
qualified about this result that I do not understand", which is the safe reading.

### What pins the tool surface

[`tests/conformance/golden/tool-surface.txt`](../../tests/conformance/golden/tool-surface.txt)
pins the tool names. The count of tools in that file is asserted against the numeral written
in the README, and every name against the README and the
[tool reference](../04-ops-reference/TOOL-REFERENCE.md), so a rename or an addition cannot
land while the user-facing documentation still claims the old number or lacks the tool.

Each server's whole advertised surface is kept in
[`tests/conformance/golden/tool-schemas/`](../../tests/conformance/golden/tool-schemas/), one
file per server: every tool's title, description, input and output schema and annotations, as
a client is served them. `protocol.rs` compares it as JSON. A reworded argument, a narrowed
type or a dropped output field fails the build with the JSON path that changed, per tool
(`query_tabular_dataset/inputSchema/properties/query/description changed`) and the `cp` that
accepts it. The table above decides whether accepting the change is a major, minor or patch
change; the test only reports it.

All ten binaries are held this way, the four single-portal ones included
(`tn-agridata-mcp.json`, `tn-datagovtn-mcp.json`, `tn-transport-mcp.json` and
`tn-openculture-mcp.json`, whose descriptions and `instructions` differ from the bundle's).
Each binary's `instructions` string is kept whole in
[`tests/conformance/golden/instructions/`](../../tests/conformance/golden/instructions/), and
one recorded answer per tool family, caveat and warning wording included, in
[`tests/conformance/golden/recorded-answers/`](../../tests/conformance/golden/recorded-answers/)
(#201). Rewording any of them is a change to what models read, and the table above judges it.

Two smaller guards sit beside them (#375):

- Every tool name starts with one of the verbs `search`, `find`, `get`, `list`, `read`,
  `describe`, `query` or `fetch`
  ([ADR-0011](../05-architecture/decisions/ADR-0011-contract-versioning-capability-surface-and-mcp-features.md)
  decision 3). A new verb needs a recorded reason and an edit to the list in `protocol.rs`.
- The document-identifier grammar of `id.rs`, with what it accepts and the wording of each
  refusal, is kept whole in
  [`tests/conformance/golden/identifier-grammar.txt`](../../tests/conformance/golden/identifier-grammar.txt).
  A change to it changes that file and is judged by the table above.

## What is not promised

Four things are outside the contract.

| Outside | What to rely on instead |
|---|---|
| The contents of a result | portals change what they publish. That shows as a drift signal ([`OBSERVABILITY.md`](../04-ops-reference/OBSERVABILITY.md)), not as a version bump |
| That the data is correct | the envelope commits to four quality signals and no more ([below](#the-four-quality-signals-and-what-is-not-measured)) |
| The wording of a log line | the structured fields are stable: `drift_kind`, `call_id`, `tool`, `outcome` |
| The crates | everything under `crates/` is internal. Only the MCP surface and the environment variables are public |

### The four quality signals, and what is not measured

The envelope commits to four quality signals, each an observable fact:

| Signal | What carries it |
|---|---|
| Timeliness | `retrieved_at` and the `stale` caveat |
| Completeness of the returned window | `truncated` and `partial_coverage` |
| Validity of the parse | `uncertain_header` and per-tool counts of values that could not be parsed |
| Consistency, where a tool joins sources | Disagreements are listed, never resolved |

Not measured: accuracy, referential integrity, uniqueness, validity of single records, any
confidence figure, completeness of a whole dataset, and whether models act on caveats. An
empty caveat list means none of the listed conditions was detected; it does not mean the data
is correct
([ADR-0004](../05-architecture/decisions/ADR-0004-provenance-quality-freshness-and-usage-rights-metadata.md),
guarded by `tool_contract_page.rs`, #361).

## Breaking-change procedure

![A state machine of a tool that is replaced. It is served. When its replacement lands beside it, a minor release marks it deprecated, and the changelog has a Deprecated entry. Both are served for at least one minor release. Then a major release removes it, with a Breaking entry that maps the old name and arguments to the new ones. Removing a tool that was never marked is refused by the check.](../assets/diagrams/deprecation-states.svg)

| Step | What lands |
|---|---|
| 1 | the new tool or field, alongside the old one |
| 2 | the mark on the old one, in its description, because the model reads that |
| 3 | at least one minor release with both |
| 4 | the removal, in the next major release, with a migration note in `CHANGELOG.md`: old name, new name, argument mapping |

Step 3 is the one worth its cost. Without it, no version exists where both work, and an unattended upgrade breaks.
[Deprecation convention](#deprecation-convention) says what each step looks like in the tree and which script checks it.

### Before the first release

Steps 1 to 3 were adopted with version 0.7.0, cut on 2026-12-18. Until then a breaking
change landed in one step, because no version of this project had been published and no
user had a version to upgrade from. Step 4 still applied: the migration note is written in `CHANGELOG.md`,
naming each old field and its new form, so a reader of the history can follow it.
TOOL-15's change to `get_ins_observations` is the first case (review API-02).

### One change held for the next major version

Each single-portal program advertises the whole `portal` enumeration in its input schemas,
although it serves one portal. Narrowing the enumeration to that portal narrows an input
field's type, which the table in
[Semantic versioning](#semantic-versioning-with-tools-as-api) makes a major change, so it
waits for the next major version (#451, item 93-6).

## Deprecation convention

The [procedure](#breaking-change-procedure) is mechanised (#202). Each step has a form in
the tree, and a script checks it.

### The marker, the period and the note

| Part | Rule |
|---|---|
| The marker | the description starts with `DEPRECATED since <major.minor.patch>: use <name>.` or `DEPRECATED since <major.minor.patch>: no replacement.`, then the old text. Any other form fails `every_deprecation_marker_in_the_golden_record_is_well_formed` |
| The period | one minor release serves both, and the old one carries the marker. A tool removed without it is refused by the check, whatever the changelog says |
| The note | a `###` section of `CHANGELOG.md` whose heading starts `Deprecated` or `Breaking`. It names the binary and the item in backticks (`` `old_tool` `` or `` `old_tool.argument` ``) and says what replaces it, or `No replacement` |

A `Breaking` note is needed when a tool is removed, an argument or output field is removed or retyped, or an optional
argument becomes required:

```text
### Breaking — `old_tool` removed from `tn-opendata-mcp` (#123)

Removed `old_tool` from `tn-opendata-mcp`. Use `new_tool`; argument `q` is now `query`.
```

### What `scripts/check-contract-change.sh` compares

It compares the golden contract record of the last release (`tests/conformance/golden/`: the tool objects of every
binary, and each `instructions` string) with the record now.

| Question | Answer |
|---|---|
| Which release is the last one? | the newest `## vX.Y.Z` heading of `CHANGELOG.md`, or the one before it when `release-history.txt` marks it `pending` |
| Which commit is it? | the first that answers: the tag `vX.Y.Z`; the commit `tests/conformance/golden/release-history.txt` lists; the newest commit whose subject starts `Cut version X.Y.Z` or `Version X.Y.Z` |
| What needs a note? | a removed tool, a removed or retyped argument or output field, a newly required argument, a newly deprecated tool |
| What is only listed? | added tools, reworded descriptions or instructions, and an argument whose type only gains `null` |
| And with no earlier release? | it prints `SKIPPED` and exits 3 (0 under `--skip-ok`). It never reports a pass |
| Where does it run? | in the CI `contract` job, so `./scripts/ci-local.sh` runs it on every change; in `scripts/release-local.sh` with `--release <version>`; in `release.yml` before the build |

The check proves that a note exists and names the item, not that the note is right. The release list serves the versions
renumbered on 2026-12-21, whose commits carry the numbers they were cut with
([ADR-0016](../05-architecture/decisions/ADR-0016-project-name-and-release-numbering.md)).

### Rehearsal

`a_tool_is_deprecated_then_removed_and_each_step_needs_its_note` (`tests/conformance/tests/contract_change.rs`) runs the
sequence on a throwaway repository.

| Step | Without the note | With it |
|---|---|---|
| Release 1.0.0 serves `old_tool` and `new_tool` | | |
| `old_tool` is marked deprecated | fails: `marked deprecated: old_tool in tn-a-mcp ... no ### Deprecated entry` | passes |
| Release 1.1.0 is cut with both | | |
| `old_tool` is removed | fails: `tool removed: old_tool in tn-a-mcp ... no ### Breaking entry` | passes as release 2.0.0 |

The sibling tests cover an entry that names the wrong binary or item, a removal that was never deprecated, an argument
removed, retyped or made required, and no earlier release. The release workflow itself has not run on a hosted runner (#55).

## Contract changes already classified

Each entry below records a change to the tool surface, how this policy counted it, and what a
client sees. The first entry holds the two changes that were taken in a minor version against
the rule in the table above; the rest are output additions and one wording change.

### Two tightened behaviours taken in a minor version (#363, #371)

Version 0.11.0 holds two changes that the versioning table calls major, and takes them in a
minor version. The reason is recorded here so the exception is not read as the rule.

- `get_ins_observations` gained `maxItems: 20` on `indicators` (#363, decision ADR-0005). A
  list of 21 or more keys used to be sent to the portal and is now refused. Migration: split
  the keys over several calls.
- In remote mode the two portals that serve no HTTPS are refused unless
  `TN_REFUSE_PLAINTEXT=0` is set (#371, decision ADR-0009). A remote server that reached INS
  or openculture with the variable unset no longer does. Migration: set
  `TN_REFUSE_PLAINTEXT=0`. The stdio default is unchanged.

Both merged on 2026-12-19, when versions 0.7.0 to 0.10.0 had been cut and built but none had
been published: the repository had no tag and no release page, so no published binary carried
the old behaviour. That is the same ground on which the tightening of the schemas was
accepted (see [Errors](#errors)). Once a version is published, a change like either of these
takes a major version and a migration note, as the table says.

### Distances, radius and extent of the place tools (#712, #713, #715, #716)

The place tools are `find_cultural_sites`, `find_cultural_events` and `find_transport_stops`. No call that worked is
refused, and no argument or field is removed or retyped. It is a minor version.

- `distance_km` is measured on the WGS 84 ellipsoid, where it was measured on a sphere. Values change by up to 0.3 %: some
  50 m at 25 km. A place very near the edge of the radius can enter or leave the answer.
- A radius above 1,000 km is brought down to it, with a note. A `maximum` in the schema would be a major change, because
  the dispatcher refuses a value outside a published range. It waits for the next major version (#767).
- A search around a point outside Tunisia gets a caveat, where it got an empty list without a word. Refusing it would be a
  major change and is not planned for these tools.
- Places between longitude 12.5 and 13.7 are accepted, where they were dropped.

### Arabic from a PDF in the order it is read (#570)

No call that gave a right answer is refused, and no field is removed or retyped. It is a minor
version.

- `pages[].text` of `read_pdf_resource`, and the text `fetch` gives for a PDF, hold Arabic in the order
  it is read, with plain letters. Before, most of it had its letters in reverse, as the file holds it. A
  client that turned the text itself must stop. The caveat `transformed_text` names the pages.
- A word whose font names no letters is `[unreadable]`. Before, it came as unrelated Latin letters and
  signs.
- A PDF whose fonts name other letters than they draw, or lack the letters of most words, is refused
  too. Before, a page of the finance law of 2019 gave `111 111 219 01` for `10 702 000 000`.
- Figures that a font names wrongly, or that are drawn in pieces from the right, are now those on the
  page. A client that kept figures from such a PDF should read it again.
- A letter that a font draws and does not name is `�` in its word. Before, it was left out without a
  word about it.
- A PDF in which no word can be read is refused. Before, its unrelated letters were an answer.

### Counts without bounds and named results in version 1.4.0 (#538 to #541)

No call that worked is refused, and no tool, argument or result field is removed or retyped. It
is a minor version.

- A count (`limit`, `pages`) no longer publishes `minimum` and `maximum` in its schema, and its
  description says that a value outside the range is brought into it (#538). What the server
  does with such a value is the same: it answers, with a note.
- The two keys the servers write in a result's `_meta` are `io.github.aymenbelarbi/notes` and
  `io.github.aymenbelarbi/error` (#539). `tn-gov-data/notes` and `tn-gov-data/error` carry the
  same values beside them. They are deprecated since 1.4.0 and leave in the next major version.
  Migration: read the new key.
- Every result at `2026-07-28` names the server in
  `_meta["io.modelcontextprotocol/serverInfo"]` (#540). Results at earlier revisions do not.
- A subscription at `2026-07-28` ends with `notifications/cancelled`, which gives the reason,
  before its final result (#541).

### New refusals outside the tool surface in version 1.3.0 (#527 to #530, #532)

Version 1.3.0 changes no tool, argument or result. It changes how five kinds of request
outside the tool surface are answered. It is a minor version: each change adds a refusal or an
answer that the specification asks for, and none removes or retypes what the table above
protects.

- A paging cursor on a list is refused with `-32602` where it was ignored. No cursor was ever
  issued, so a client that follows the specification never sent one.
- Over HTTP, an `Origin` that is not allowed gets 403 with or without a token, where it got 401
  without one.
- Over HTTP, the refusals that were plain text are JSON-RPC errors. The status codes are the
  same.
- `subscriptions/listen` is answered where it was "method not found" ([ADR-0020](../05-architecture/decisions/ADR-0020-subscriptions-pings-and-the-stdio-call-limit.md)).
- Over stdio, a tool call past 100 at once and then 50 a second is refused with the retryable
  `budget_exceeded` error that the cap on calls in flight already used. Two settings move the
  limit ([DEPLOYMENT.md](../04-ops-reference/DEPLOYMENT.md)).

Versions 1.0.0 to 1.2.1 had been built and none had been published when these merged on
2026-12-22: the repository had no tag and no release page, so no published program carried the
earlier answers.

### Changed answers to a credential after version 1.3.0 (#544, #547)

No tool, argument or result changes, and no setting an operator already has changes meaning.
Over HTTP:

- A `Bearer` header without exactly one well-formed token, or an `Authorization` header sent
  twice, gets `400` with `error="invalid_request"`, where it got `401`. A client that sends a
  well-formed token never sees it. A header of another scheme, such as `Basic`, gets the `401` and
  the challenge of a missing token.
- The `WWW-Authenticate` header of a `401` for a wrong token carries `error="invalid_token"`. A
  missing token gets the challenge it always got.

[OAuth mode](../04-ops-reference/DEPLOYMENT.md#oauth-mode) is off until an operator sets it. As
with the changes of version 1.3.0, no published program carried the earlier answers.

### The untrusted-source notice on `fetch` text (#211)

The `text` of every `fetch` document starts with one bracketed line saying that what follows
was written by a government portal and is data, not instructions, then a blank line. The shape
of `fetch` is unchanged (the same keys, `text` still a string); only the string gained a
prefix, which is an additive output change. A client that parsed `text` from its first
character should skip the first two lines.

### Provenance on search hits and fetched datasets (#166)

Each `search` hit carries two further string fields that a client may ignore: `portal` (the
first segment of the hit's `id`, so a client need not parse it) and `retrieved_at` (RFC 3339
in UTC; the fetch time of the cached catalogue the hit came from). `fetch` of a dataset the
national catalogue harvested from a sector portal carries the harvested-copy sentence in
`metadata.caveats`, as `get_dataset_metadata` does, and the coverage figures quoted for a
sparse filter follow the portal searched, not the `portal` argument. All of this is additive,
so a minor change: the contract's own keys (`results`, `id`, `title`, `text`, `url`) are
unchanged.

This repository also returns further keys on hits (`terms`) and on the result
(`source_status`, `caveats`). Whether a particular client rejects unknown keys on a hit has
not been tested against any client, because that needs the client. If one does, the fallback
is to carry the portal and time in `text`. `protocol.rs` checks that the hit schema of every
server carries the two fields, and the hit-building tests of each server crate check their
values.

### Zero-result language caveat (#360)

A free-text search with no rows carries one more `partial_coverage` caveat, naming the other language to try (ADR-0003). On
`search` its reason is `no_match`. The change is additive.

### Script labels on fields named for Arabic (#257)

`title_ar` and `notes_ar` keep their name and type, and their text is returned as published.
Each has an optional sibling, `title_ar_script` and `notes_ar_script` (`title_ar_script` on
`search_interior_datasets`), that states the script of the letters: `arabic`, `latin`, `mixed`
or `other`. A result whose field has no Arabic letter also carries a caveat naming the field.
The `fetch` text of a dataset does not print the second title or description when it repeats
the first word for word. The rule is in `tn_mcp_common::script_label`. All of it is additive;
a client that ignores the new fields sees the same values as before.

### `fetch` of a resource id (#181)

A resource id advertised by a fetched dataset is read when it is a PDF, as page text. A resource in a format neither reader
handles is not advertised: its download link is printed, and `fetch` of its id is refused with that link.

### Source terms in results (#178, #179)

`source.terms` (and `terms` on each `search` hit, `metadata.terms` on `fetch`) is an optional
output field, so adding it is a minor change. It holds:

- the producer;
- the licence exactly as the source publishes it (`stated`, `id`, `title`, `url`, or
  `stated: false` when it publishes none; `null` where the terms were not established, as for
  INS);
- the id and review status of the entry in
  [the reuse-conditions register](../07-reference/reuse-conditions-register.md);
- `source_updated_at`, which is `null` when the source states no date for the data itself.

The descriptions of the tools that carry it say so, and `source_terms.rs` fails when a tool's
output schema lacks it. These fields state what a source says. They are not a statement of
permitted use, and `terms_review_status: "unreviewed"` is not permission.

`terms_refs` (every contributing source's register id, deduplicated), `derived` (the product
joined, reshaped or calculated the result, following the ADR-0001 boundary rule) and the
reserved `conditions_text` (absent until legal counsel approves text for it) are further
additive fields of the same block (#179). The ids are references to register entries: no
combination rule is applied, no most-restrictive status is computed and nothing is enforced.
A cache entry stores the ids of the sources behind its value (`Cache::with_terms_refs`,
`insert_complete_with_terms`) and returns them with every read.

The INS attribution sentence reads `indicator metadata last edited <ISO 8601, no time zone
stated>`, where it once printed the portal's `dd/mm/yyyy hh:mm:ss` unlabelled. The sentence is
free text, so the change is a patch to its wording.

### PDF text keeps the gap between two columns (#615)

`pages[].text` of `read_pdf_resource`, and the text `fetch` gives for a PDF, have a space where
the page shows a gap between two pieces of a line. Numbers that ran together, such as
`20,864%` for `20,8` and `64%`, are now apart. Letters and digits are unchanged: on 48 files
compared on 2026-12-28, only spaces and line breaks differ. The shape is the same, so the change
is a patch. A client that split a joined string by its own rule reads two numbers instead.

### Kind of publisher in results (#554, #611)

`source.terms` has one more field, `publisher_kind`: `public_body`, `international_body`,
`civil_society` or `citizen_reports`
([ADR-0024](../05-architecture/decisions/ADR-0024-which-public-sources-are-admitted.md)). It is an
added output field, so a minor change. Every program returns it.

On 2027-01-02 two values joined the four: `research` for a university or a research institute, and
`company` (#754). `tn-geo-mcp` returns them. In the same change Marine Regions and the European Fault-Source
Model became `research`; they were `international_body`, in no release. A client that reads the field takes an unknown value
as text.

Every output field of `get_geographic_evidence` that the owner's own schema asked for is there under the same name, and a
test holds that (`tests/conformance/tests/geo_answer_shape.rs`, #772). Where this answer needed more, a field was added beside them
and none was renamed.

The list of `list_geographic_layers` changed the same day, before any release had it: `counted_on` became
`checked_on`, because a grid has a day of checking and no count, `records` is left out for a grid, and `grid` is new (#755).
`no_answer_on` says when a later check got no answer (#761).

### Covered period and declared update frequency (#165)

`source.terms` has three optional fields, so adding them is a minor change: `period_start`
and `period_end`, the period a dataset covers, and `update_frequency`, the update cadence its
record declares. Each is the portal's own text, trimmed and cleaned like any portal text, and
is `null` when the record states nothing (a blank counts as nothing).

They come from the dataset record (`temporal_startDate`, `temporal_endDate`,
`temporal_frequency`) for the CKAN-backed tools and the row tools that read a resource through
its parent dataset; the INS, interior and environment sources state none and carry `null`.
Nothing is inferred from the rows, the file or the metadata edit date, the frequency string
is not interpreted, and no caveat is raised when a source looks overdue: frequency is free
text, and CKAN has no date for when the data last changed (ADR-0004). `source_updated_at`
stays the source's own update indicator, and `retrieved_at` stays when this product fetched
the answer.

### Catalogue index coverage on `search_interior_datasets` (#340)

`total_in_catalogue` is the number of rows the crawl read. Its documentation said "as the
portal states it" and now says what the code does, so no value changes. The portal's own
figure is a new optional field, `stated_total`, absent when the listing's paginator cannot be
read. The index keeps one row per slug, so a dataset listed on two pages is counted once in
`matched`. A `partial_coverage` caveat names both figures when they differ and says when the
listing page cap ended the crawl; the recorded count of 210 is compared only when the portal
states no total. This is an additive change.

### Which returned fields are not the source's own values (#184)

The result envelope has an optional `field_classes` list beside `data`, `source`, `caveats`
and `warnings`: an additive field, so a minor change. It is absent when every field is the
source's own value, and otherwise holds `{ "path", "class" }` entries, `path` being a path
inside `data` with `[]` for each array element (`places[].distance_km`). The classes are the
four of the ADR-0001 boundary rule and no others:

- `source`: the source's value as given, apart from documented sanitisation. Never listed: a
  field not in the list is a source value.
- `transformed`: the same value in a changed form, such as a unit or a format.
- `calculated`: computed here by a named method.
- `merged`: rows or values joined from more than one dataset.

There is no `inferred` class: a tool does not return a value that the source did not state
and that this product did not compute by a named method. No program here calls a model, so no
result carries AI-generated text. A column type that this product computes by sampling the
column's cells is declared `calculated`, the class the boundary rule gives a value computed
by a named method. Adding `field_classes`, a path to it or a counted field is an additive
change and a minor version.

The committed inventory is `tests/conformance/golden/derived-fields.txt`, one line per
declared field, and `field_classes.rs` fails when a tool's declaration and the inventory
differ. It lists derived fields only, and a tool's comment in the declaring crate says which
of its other fields are the portal's own values. Declared as of 2026-12-21:

| Tools | Declared |
|---|---|
| `find_cultural_sites`, `find_cultural_events`, `find_transport_stops` | `places[]` merged; `places[].distance_km` calculated when a point was given |
| `get_administrative_divisions` | `governorates[]` merged |
| `find_taxi_lines` | `lines[]` merged from several resources; `governorate`, `match_kind` and `from_consumed_header` calculated; `ins_code` and `iso_code` merged from the gazetteer |
| `get_ins_observations` | `series[]` and `stratified_by[]` calculated; `series[].attribution` transformed; the ISO period bounds and currency fields transformed; the region codes merged; since 2026-12-22 (#504), `series[].points[].period` transformed in an answer that holds a quarter |
| `get_climate_observations` | `observations[].value` transformed; `measurements`, `oldest_observation_read`, `window_start_reached` and `value_states` calculated |
| `list_climate_stations` | `stations[]` merged; `measurements[]` and `unit_not_stated` calculated |
| `read_tabular_resource` | `columns[].inferred_type` and `columns[].value_states` calculated |
| `query_tabular_dataset` | `columns[].value_states` calculated |
| `read_environment_inventory` | `column_types` calculated |
| `read_publication_table` (since 2026-12-28, #571) | `columns[].year`, `columns[].status`, `unit` and `rows[].unit` transformed; `rows[].of` calculated |
| `find_administrative_areas` (since 2027-01-02, #746) | `areas[].name_fr`, `areas[].name_ar` and `areas[].created` merged: a name the workbook cuts short is completed, and a decree is set beside a new delegation; `areas[].population` calculated: the sum of the workbook's rows for age and sex |
| `find_containing_areas` (since 2027-01-02, #747) | `governorates[]`, `near_border`, `delegations[].relation` and `delegations[].border_distance_km` calculated; the names, the code and the governorate of a delegation merged from the census list |
| `find_geographic_features` (since 2027-01-02, #749) | `features[].latitude`, `features[].longitude`, `features[].distance_km` and `features[].holds_point` calculated; `features[].date` and `features[].details` transformed |
| `find_geographic_sources` (since 2027-01-02, #773) | `area_of_interest`, `time_period`, `plans` and `next_call` calculated |
| `get_geographic_evidence` (since 2027-01-02, #774) | `findings[].value`, `class`, `details` and `observation_date` transformed; the other fields of a finding that are not names, `validation`, `overall_confidence`, `area_of_interest` and `summary` calculated |
| `read_grid_values` (since 2027-01-02, #755) | `values[].value`, `values[].class` and `values[].file_date` transformed |

The boolean `source.terms.derived` is unchanged. The per-column counts are described in
[value-states](../07-reference/value-states.md).

### Normalised companions beside verbatim values (#233)

These output changes are additive except the first, which changes a value:

- `get_climate_observations`: `unit` is `null` when the row states none, where it was the
  literal `unknown`. `raw_value`, the reading as the portal wrote it, is new beside `value`,
  and `value` is read with the shared number grammar, so an ambiguous `1,234` is no reading
  (counted as unparseable) where it was 1.234. In `list_climate_stations` the placeholder is
  no longer listed in `units`, and `unit_not_stated` (omitted when false) says a row had none.
- `get_ins_observations`: each point may carry `period_start` and `period_end` (ISO dates)
  beside `period`, and a series may carry `unit_currency` and `unit_is_subunit` beside `unit`.
- All are listed in `field_classes` as `transformed`; the verbatim text is always present.

No conversion is made: a millime is tagged as a sub-unit of the dinar and not divided. The
representations are in [value-conventions](../07-reference/value-conventions.md). Spreadsheet
years already read as integers and the number grammar was already shared (#196, #382).

### Optional arguments and fields on the INS tools (#504)

No tool name changed and nothing was removed, renamed or newly required, so this is a minor
change. Each part counts as follows.

| Change | Counted as |
|---|---|
| `get_ins_observations` takes `frequency` and `availability_only`; `search_ins_indicators` takes `parent` | minor: new optional input fields |
| `query` of `search_ins_indicators` is no longer required; a call with neither `query` nor `parent` is `invalid_arguments` | minor: the input is widened, and a call that was valid stays valid |
| `get_ins_observations` returns `frequencies` and `available_years`; `list_ins_cubes` and `describe_ins_cube` return `declared_period`; each `search_ins_indicators` hit returns `children`, and `aggregate` when the portal sends `ISCALCULATED` | minor: new output fields |
| `series[].frequency` can be `quarterly` | minor: new enum variant |
| `search` on `tn-ins-mcp` also matches cube descriptions, after names and ids, so a call can return more hits than before | minor: additional results, same shape |
| A quarter's `points[].period` is written `yyyy-Qn` and listed in `field_classes`; before, it was the portal's `n.yyyy` under the tag `QUARTERS` | minor, with the new variant. The quarterly form was not observed by this project |
| A period label that is not a year, a month or a quarter carries no `period_start` or `period_end`; before, some were dated as months | patch: a bug fix with an unchanged shape |
| A refused data request carries a `suggestion`; argument and tool descriptions are reworded | patch |

`count` and `outcome` keep their meaning for a call that passes none of the new arguments. With
`frequency`, `count` is the number of values of that grain.

### The way an answer came (#691, #698)

| Change | Counted as |
|---|---|
| `source.route`: `direct`, `relay` or `copy`. An answer that is not an envelope, from `search` or `fetch`, has it in `_meta` as `io.github.aymenbelarbi/route` | minor: a new output field. Without a relay, and unless a dated copy was read, no answer has it |
| `source.transport`: `unencrypted`, on answers that already carried the `plaintext_transport` caveat; for `search` and `fetch` in `_meta` as `io.github.aymenbelarbi/transport` | minor: a new output field |
| The `default` keyword is gone from every output schema. Input schemas keep theirs | patch: the keyword constrains nothing, so what was valid stays valid |
| `TN_RELAY_URL`, `TN_RELAY_TOKEN`, `TN_RELAY_TOKEN_FILE` | minor: new variables. Unset, nothing changes, which is the safe outcome |
| A certificate that has run out has its own message, *the certificate of HOST has run out*, and the advice to wait for the operator. The `code` is the one it was | patch: the text of an error |
| A certificate this client refuses is reported as such at once. On a direct connection it was reported as a transport failure after five attempts | patch: a bug fix with an unchanged shape |
| Entries of the on-disk cache of `tn-ins-mcp` have a new format; older ones are discarded and fetched again | patch |

### The culture catalogue read by its open pages (#811)

Every tool keeps its name, arguments and output schema. What an answer about `openculture` holds has changed
([ADR-0040](../05-architecture/decisions/ADR-0040-a-catalogue-read-by-its-open-pages.md)):

| Change | Counted as |
|---|---|
| A search, the themes and the publishers are answered from a list the program holds, also while the portal is down. `retrieved_at` is the day the list was last right | minor: an answer where there was an error |
| `get_resource_schema` gives no `label` and no `notes` for its columns, and `list_portals` no `ckan_version` | minor: optional fields, which other portals leave out too |
| A dataset's licence is the address it links. Its id and title are on no open page | minor: a string whose wording was never promised |
| `query` over the rows of a table finds whole words, without regard to accents or a plural. The portal's own search over rows, which did this before, also matched other endings of a word | minor: which rows match was never promised word by word |
| A dataset published after the list was recorded has its number for a name, no themes, and a caveat that says so | minor: a caveat of a kind that existed |
| `source.url` names the page that was read, such as `/catalog.jsonld`, and no longer an API action | patch |

### Everything the geography work changes for a caller (#767)

Since version 1.9.0. Nothing is removed, renamed, retyped or newly required, so the whole of it fits a minor version.
`scripts/check-contract-change.sh` reports eleven differences against 1.9.0: nine tools added and one tool reworded in two
programs. It does not report new output fields, because none is owed an entry.

| What changes for a caller | Issue | Counted as | The stricter form that was not built |
|---|---|---|---|
| A tenth program, `tn-geo-mcp`, with nine tools | #744, #746 to #749, #755, #773, #774 | minor: new tools | none |
| A document id may have the kind `area`, from `search` of `tn-geo-mcp` only. The refusal of an unknown kind lists it | #744 | minor | none |
| `find_cultural_sites` also finds cultural centres and public libraries, from seven more resources, and may send 140 requests where it sent 100 at most | #738 | minor: more rows, and a reworded description | none |
| Distances, the radius, points outside Tunisia and the eastern limit of the place tools | #712, #713, #715, #716 | minor ([above](#distances-radius-and-extent-of-the-place-tools-712-713-715-716)) | a `maximum` of 1,000 in the schema of `within_km`: major, held for the next major version. Refusing a point outside Tunisia: major, not planned |
| A note when several places of an answer share one point | #741 | minor: a caveat of a kind that existed | none |
| `source.route` and `source.transport`, the relay's variables, and no `default` in output schemas | #691, #698, #701 | minor and patch ([above](#the-way-an-answer-came-691-698)) | none |
| `list_publication_issues` gives a `note` with the daily rainfall: most of its reports have no table | #765 | minor: an optional field | none |
| The text of four messages: an expired and a refused certificate, a refused coordinate, which the log no longer repeats, and the page with 274 delegations | #691, #718, #721, #761 | patch | none |

Two changes wait for the next major version: this `maximum`, and
[the `portal` enumeration](#one-change-held-for-the-next-major-version) of the single-portal programs. Which release
carries the additions is the owner's decision
([OA-61](OWNER-ACTIONS.md#oa-61-say-which-release-carries-the-geography-program)).

## Protocol version

![A timeline of the five protocol revisions every program answers. Clients of 2024-11-05, 2025-03-26, 2025-06-18 and 2025-11-25 open with initialize and, over HTTP, have a session. Clients of 2026-07-28 ask server/discover, and every request stands alone.](../assets/diagrams/protocol-revisions.svg)

Every server prefers MCP `2026-07-28`: it is the version the server names in its own
`initialize` response, and a conformance test asserts it across all server types so one binary
cannot drift into a different compatibility story from its siblings. The preference is not a
floor. rmcp's `supported_protocol_versions` covers every revision it knows, so a client that
arrives on an older revision negotiates successfully and gets the same tools.

`tests/conformance/tests/client_simulation.rs` drives a real client through a real handshake
at every revision the SDK knows (`2024-11-05`, `2025-03-26`, `2025-06-18`, `2025-11-25` and
`2026-07-28`) against each server type and asserts the negotiated version matches what was
asked for. The list is compared with the SDK's own, so a revision a future rmcp learns is
simulated or fails the suite.

`ServerIdentity` sets `2026-07-28` explicitly, so the revision this family claims moves when
this repository does, not when the SDK does. Up to rmcp 3.1, `rmcp::ProtocolVersion::LATEST`
was `2025-11-25`, and a server that did not set the version advertised that older revision.
From rmcp 3.12 (adopted 2026-12-07) `LATEST` is `2026-07-28`.

**Oldest revision served: `2024-11-05`.** There is no floor: the servers keep answering every
revision the pinned SDK lists, and a revision is retired only when the SDK stops listing it or
a defect in handling it cannot be fixed, which is a major release
([ADR-0011](../05-architecture/decisions/ADR-0011-contract-versioning-capability-surface-and-mcp-features.md),
decision 8). `the_stated_oldest_revision_is_the_first_one_the_suite_simulates` in
`tests/conformance/tests/client_capabilities.rs` ties the revision written here to the first
entry of `REVISIONS` in `client_simulation.rs`.

### `initialize` and `server/discover`

`2026-07-28` is stateless and has no `initialize` handshake. A client on `2025-11-25` or
earlier, which is most deployed clients, initializes and is answered at its own revision. A
`2026-07-28` client probes with `server/discover`.

An `initialize` that asks for `2026-07-28` is answered at `2025-11-25`, the newest revision
that has one (rmcp 3.2, "keep initialize on legacy protocol versions"). That is correct and is
not a downgrade of a modern client, because a modern client does not send it.

`tests/conformance/tests/client_simulation.rs` connects a client at each of `2024-11-05`,
`2025-03-26`, `2025-06-18` and `2025-11-25` through `initialize`, and at `2026-07-28` through
`server/discover`. It checks negotiation, readable answers without structured content,
refused ids, refused arguments and unadvertised methods at all five. It checks the cache hints
at `2026-07-28`, where they exist, and their absence at the four before it. It also sends an
`initialize` naming `2026-07-28` to every server and asserts it is met at `2025-11-25`.

### What the `2026-07-28` revision shapes in the code

- The core is stateless: no hidden per-connection business state. In remote mode a
  `2026-07-28` request is served without a session, as SEP-2567 requires for this version.
  Clients of earlier revisions have [a session](#sessions-over-http).
- Catalogs are deterministic. `tools/list` returns the same order every time, so client-side
  and prompt caches stay stable.

## Protocol feature support

The table says what a client observes today. A feature marked "declined for v1" is a decision
about version 1
([ADR-0011](../05-architecture/decisions/ADR-0011-contract-versioning-capability-surface-and-mcp-features.md),
decision 5), to be reconsidered only if a measured benefit for real clients is recorded. The
rows for the capabilities are the register in
[`SECURITY-MODEL.md`](SECURITY-MODEL.md#capability-register-374); adding a capability means
changing both. A method of a feature the server does not offer is answered JSON-RPC `-32601`
("method not found"), at every revision and on every server.

| Feature | Side | Status | What a client observes | Tests |
|---|---|---|---|---|
| `initialize` | server | supported | Answered at the client's own revision from `2024-11-05` to `2025-11-25`; an `initialize` naming `2026-07-28` is answered at `2025-11-25` | `every_server_negotiates_down_to_the_first_revision`, `every_revision_the_sdk_knows_is_simulated` |
| `server/discover` | server | supported | The `2026-07-28` handshake, stateless: the revisions served, `tools`, and `ttlMs` and `cacheScope` hints | `a_modern_client_is_told_the_surface_is_cacheable`, `discover_names_the_server_in_result_meta_and_lists_the_revisions` |
| `sessions` | server | supported | Over HTTP, for revisions before `2026-07-28`: `initialize` opens a session, a request without one is refused with `400`, and one that names an unknown session with `404`. Details [below](#sessions-over-http) | `initialize_opens_a_session_whose_id_is_long_and_random`, `a_request_without_the_session_header_is_400`, `a_request_that_names_an_unknown_session_is_404`, `with_sessions_on_a_modern_request_gets_no_session_and_ignores_one_it_names` |
| `resumable streams` | server | supported | In a session, every event stream starts with an event that has empty data and an id no other event of the session has, and a `GET` with `Last-Event-ID` brings the rest of a stream that was cut and nothing of another one | `an_event_stream_starts_with_an_event_id_and_empty_data`, `the_streams_of_a_session_start_with_different_event_ids`, `resuming_the_stream_of_initialize_brings_nothing_of_another_stream`, `resuming_with_the_first_id_of_a_standalone_stream_is_resuming_from_its_start`, `resuming_with_a_standalone_id_that_was_never_given_brings_an_empty_stream`, `a_dropped_connection_does_not_cancel_the_call_and_the_answer_can_be_fetched` |
| `ping` | both | supported | Answered with an empty result. A client of a revision before `2026-07-28` is also sent one every 60 seconds: over stdio after the `initialize` handshake ([DEPLOYMENT.md](../04-ops-reference/DEPLOYMENT.md#pings)), over HTTP on the stream it holds open in its session ([DEPLOYMENT.md](../04-ops-reference/DEPLOYMENT.md#pings-in-a-session)). One that is not answered in time is cancelled with `notifications/cancelled`, and a later answer to it is ignored. Three in a row without an answer in time end the session on either transport, and `TN_MCP_PING_MISSES` changes the number or turns that off. None is sent at `2026-07-28` | `every_method_of_a_declined_feature_is_method_not_found`, `a_client_is_pinged_after_initialized_and_again_once_it_answered`, `three_pings_in_a_row_without_an_answer_end_the_session`, `unanswered_pings_do_not_end_the_session`, `a_session_without_a_handshake_is_sent_no_ping`, `an_open_stream_is_pinged_an_interval_after_it_opened_and_after_each_answer`, `three_unanswered_pings_in_a_row_end_the_session_by_default`, `an_answered_ping_starts_the_count_of_unanswered_ones_again`, `a_late_answer_does_not_save_the_session`, `a_ping_that_is_given_up_is_cancelled_on_its_stream_and_an_answered_one_is_not`, `unanswered_pings_are_counted_and_leave_the_session_as_it_is`, `a_request_of_2026_07_28_is_sent_no_ping` |
| `tools` | server | supported | `tools/list` and `tools/call`; declared by every server, without `listChanged` | `only_the_tools_capability_is_declared`, `the_capability_register_matches_what_is_declared_and_called` |
| `tools/list_changed` | server | not supported | No notification, and a subscription is acknowledged with nothing: the list can change across a deploy, and a client may act on a cached list for the five minutes `ttlMs` says | `only_the_tools_capability_is_declared`, `a_tool_list_is_complete_and_public_for_five_minutes` |
| `pagination` | server | supported | A list is always complete in one page: no `nextCursor`, `resultType: complete`. A `tools/list`, `resources/list` or `resources/templates/list` that carries a cursor is answered `-32602`, since none was issued | `a_tool_list_is_complete_and_public_for_five_minutes`, `tools_list_refuses_a_cursor_on_every_program`, `resources_list_refuses_a_cursor_where_resources_are_declared`, `resources_templates_list_refuses_a_cursor_where_resources_are_declared` |
| `subscriptions` | server | supported | At `2026-07-28`, `subscriptions/listen` is acknowledged with an empty filter, whatever was asked for. The server then sends `notifications/cancelled` with the request's id and the reason "The server has no notifications to send on this subscription.", and answers with a final result: it has nothing to announce ([ADR-0020](../05-architecture/decisions/ADR-0020-subscriptions-pings-and-the-stdio-call-limit.md)). An earlier revision has no such method and gets `-32601` | `a_subscription_is_acknowledged_with_nothing_and_ends_at_once`, `the_server_acknowledges_then_cancels_then_answers`, `nothing_more_is_sent_on_a_subscription_the_client_cancelled`, `an_earlier_revision_has_no_such_method`, `over_http_a_subscription_is_acknowledged_with_nothing_and_the_stream_closes` |
| `resources` | server | supported | One static page, on the programs that list `read_tabular_resource` (five of the ten); the other five programs refuse every resource method. Details [below](#the-resources-page) | `resources_are_declared_bare_and_only_beside_the_previewed_tool`, `a_client_is_served_the_one_page_and_nothing_else`, `the_other_servers_refuse_resource_methods` |
| `authorization`, static bearer tokens | server | supported | Over HTTP, `/mcp` needs a token the operator issued: `401` without one, with a wrong one or with a header of another scheme, `400` for a `Bearer` header without exactly one well-formed token. Over stdio there is no credential | `a_wrong_token_is_refused_exactly_like_a_missing_one`, `a_header_of_another_scheme_is_answered_like_no_header`, `a_malformed_authorization_header_is_a_bad_request` |
| `authorization`, OAuth 2.1 resource server | server | supported | Over HTTP, when the operator [turns it on](../04-ops-reference/DEPLOYMENT.md#oauth-mode): signed JWT access tokens issued for this server by the authorization server the operator named, the protected resource metadata document (RFC 9728), and a challenge that points to it ([ADR-0021](../05-architecture/decisions/ADR-0021-oauth-resource-server-mode.md)) | `a_token_of_the_issuer_for_this_server_reaches_the_protocol`, `each_wrong_token_is_refused_with_the_class_of_what_is_wrong`, `the_metadata_document_is_at_both_paths_without_a_token`, `the_resource_has_one_form_whatever_its_case_or_trailing_slash`, `a_token_without_a_required_scope_is_forbidden`, `a_broader_scope_stands_for_the_narrower_ones_it_implies` |
| `authorization`, opaque or sender-constrained tokens | server | not supported | A token that is not a signed JWT is refused as malformed. The proof a client sends with a token bound to its key is not checked | `each_wrong_token_is_refused_with_the_class_of_what_is_wrong` |
| `prompts` | server | declined for v1 | `prompts/list` and `prompts/get` answer `-32601` | `an_unadvertised_method_is_not_found`, `every_method_of_a_declined_feature_is_method_not_found` |
| `completions` | server | declined for v1 | `completion/complete` answers `-32601` | `every_method_of_a_declined_feature_is_method_not_found` |
| `tasks` | server | declined for v1 | `tasks/get`, `tasks/list`, `tasks/result` and `tasks/cancel` answer `-32601`; a call is answered when it finishes or is cut at the ten-minute deadline | `every_method_of_a_declined_feature_is_method_not_found` |
| `logging` | server | deprecated, not supported | `logging/setLevel` answers `-32601`; logs go to the operator, never to the client | `every_method_of_a_declined_feature_is_method_not_found` |
| `progress` | server | supported | `notifications/progress` every five seconds, only for a request that carries a progress token | `a_long_call_reports_progress_before_its_result` |
| `cancellation` | server | supported | `notifications/cancelled` stops the call, over stdio and in an HTTP session. A closed connection stops it over stdio and at `2026-07-28` over HTTP; in an HTTP session it does not | `a_call_the_client_cancels_is_dropped`, `a_cancelled_notification_stops_the_call_and_sends_no_answer`, `cancelling_a_call_in_a_session_frees_its_in_flight_slot`, `closing_the_connection_cancels_a_call_that_has_not_answered`, `a_dropped_connection_does_not_cancel_the_call_and_the_answer_can_be_fetched` |
| `experimental` | both | not supported | The server declares none; a client's experimental capabilities are ignored | `the_capability_register_matches_what_is_declared_and_called`, `a_client_declaring_every_capability_gets_the_same_results_and_no_request` |
| `extensions` | both | not supported | The server declares none, the tasks extension included; a client's are ignored | `the_capability_register_matches_what_is_declared_and_called`, `a_client_declaring_every_capability_gets_the_same_results_and_no_request` |
| `sampling` | client | deprecated, not supported | The server never sends `sampling/createMessage`, whatever the client declares | `a_client_declaring_every_capability_gets_the_same_results_and_no_request` |
| `elicitation` | client | not supported | The server never asks the user anything; arguments come with the call | `a_client_declaring_every_capability_gets_the_same_results_and_no_request` |
| `roots` | client | deprecated, not supported | The server never sends `roots/list` and reads no client file location | `a_client_declaring_every_capability_gets_the_same_results_and_no_request` |

`sampling`, `roots` and `logging` are deprecated in the `2026-07-28` revision.

Three tests in `tests/conformance/tests/client_capabilities.rs` check the table:
`the_feature_table_has_a_row_for_every_feature_that_matters`,
`every_capability_a_server_declares_has_a_supported_row` and
`every_test_the_table_names_exists`. A row is needed for each capability a server declares,
each row of the register, each client capability the suite's capable client declares and each
feature in the test's list of the specification's, and every test a row names must exist. The
list is written by hand and is read again when the specification changes.

### The resources page

On the programs that list `read_tabular_resource` (five of the ten), the server serves one
static page ([ADR-0014](../05-architecture/decisions/ADR-0014-table-preview-page-for-mcp-apps.md)):

- `resources/list` returns it and `resources/read` serves it.
- `resources/templates/list` is empty, and any other address is refused.
- `resources/subscribe` and `resources/unsubscribe` answer `-32601`.
- The capability is declared without `subscribe` or `listChanged`.

The other four programs answer every resource method `-32601`. No portal data is a resource.

## Client capability behaviour

The servers treat every client the same, whatever it declares. The rules follow in the order
a client author meets them:

- Every client is served the same. Nothing a server offers depends on what the client
  declares: the tool list, every tool result and the one preview page are the same for a
  client declaring no capability and one declaring all of them, at every revision. No server
  reads the client's identity or its capabilities, the MCP Apps declaration included.
- The text is always complete. A successful result is fully readable from `content` alone;
  `structuredContent` repeats it for clients that read it. A client that reads only text, as a
  `2024-11-05` one does, loses nothing.
- `structuredContent` is sent on success only. A failure is a tool result with `isError`,
  text and `_meta`, with no `structuredContent`
  (`a_tool_error_carries_no_structured_content`; see [Errors](#errors)).
- Progress is sent only on request. `notifications/progress` is sent only for a request that
  carries a progress token and only after five seconds; a client that sends none is never sent
  one.
- The only request that starts at the server is a `ping`, sent to a client of an earlier
  revision: over stdio in a session opened with `initialize`, over HTTP on the stream the client
  holds open in its session. A server never sends sampling, elicitation or roots requests,
  whatever the client declares
  (`a_client_declaring_every_capability_gets_the_same_results_and_no_request`).
- Nothing is announced. There is no `listChanged`, and a subscription is acknowledged with an
  empty filter, cancelled with the reason and closed at once; a client that wants a fresh tool
  list asks again after `ttlMs`.

## What a client is told besides the tools

Every server says the following on every revision that has it, and a conformance test checks
each one and fails when the line that sets it is removed. A failure is a result the model
reads; its shape is under [Errors](#errors).

### The surface may be cached

`tools/list` and `server/discover` carry `ttlMs: 300000` and `cacheScope: public`, set once in
`tn-mcp-common`'s `surface.rs`. The tool list is compiled in and the same for every caller,
the hosted server's authenticated ones included, so sharing is correct.

The list can change across a deploy, and nothing can tell a client so: no server declares
`listChanged`, and a restarted stateless server has no subscription to send it on. Five
minutes is therefore the bound on how long a client may act on a list that a deploy replaced.
The SDK's default is `0` and `private`, which makes every modern client fetch the whole
surface again on every connection.

Clients on revisions before `2026-07-28` are sent neither field: rmcp removes them, and
`client_simulation.rs` checks it did (`a_modern_client_is_told_the_surface_is_cacheable`,
`an_older_client_is_not_sent_cache_hints`).

### Every tool only reads

Each `#[tool]` carries a human `title` and the annotations `readOnlyHint: true`,
`destructiveHint: false`, `idempotentHint: true` and `openWorldHint: true`. Without them a
client must apply the specification's defaults (not read-only, destructive), and many ask the
user before every call. The annotations are written on each tool rather than defaulted, so a
tool that wrote anything would have to declare it, and `protocol.rs`'s
`every_tool_is_annotated_read_only_and_titled` fails until it does.

### Output schemas hold shapes, not prose

Each tool declares an output schema for its answers. It carries structure and no prose: every
`description` and `title` keyword is dropped, and the caveat union is the list of its seven
tags. Since 2027-01-02 the `default` keyword is dropped too: a field that an answer leaves out is absent, and the
schema no longer names a value for it (#698). The prose had been written for maintainers, Rust paths among it, and had made the
bundled server's tool list 136 KB. `protocol.rs` holds each server to a budget (`LIST_BUDGET`:
94,500 bytes for the bundled server on 2026-12-19) and fails on any Rust path in what a client
is sent. What fields mean is in the tool descriptions, the server's instructions, the README,
the [tool reference](../04-ops-reference/TOOL-REFERENCE.md#what-every-result-carries), and
each answer's `warnings`. Removing prose changes no shape.

Collapsing the caveat union does loosen one thing. A caveat item is advertised as
`{caveat: <one of seven tags>}`, and the fields only some caveats carry (`returned`, `limit`,
`attempts`, …) are no longer in the schema. The new schema admits everything the old one did,
so a client validating `structuredContent` against it accepts every answer it accepted before;
a client that generated types from the old union loses the per-variant fields. No release
carried the old schema, so this is recorded here rather than as a [classified
change](#contract-changes-already-classified).

### The tool-list budget

A client reads the whole tool list before it asks anything, so its size is held to a budget. The budget rises only with a
dated entry that names the measured need
([ADR-0011](../05-architecture/decisions/ADR-0011-contract-versioning-capability-surface-and-mcp-features.md), decision 4).
Earlier raises are in the comment above `LIST_BUDGET`.

![The size of the tool list of tn-publications-mcp in bytes after each increment. 14,005 with the yearly budget series. 20,016 with the monthly bulletin. 24,980 with laws and reports as text. 26,275 with energy. 27,425 with food prices and rainfall. 39,633 with trade, tenders, the Central Bank, the census and water cuts. Then 38,431, when unused defaults left the schemas.](../assets/diagrams/list-growth.svg)

The eight programs that read CKAN portals, the statistics portal and the two ministries' pages:

| Date, issue | What was added | Bytes after it |
|---|---|---|
| 2026-12-19, #445 | the [table preview](../04-ops-reference/TABLE-PREVIEW.md) page named on `read_tabular_resource`: two `_meta` keys and a sentence | 210 more on each of five programs |
| 2026-12-19, #213 | `maxLength`, `maxItems` or `maxProperties` on every free-text, list and map argument ([limits](../04-ops-reference/TOOL-REFERENCE.md#argument-size-limits)) | 44 to 480 more; 94,204 for `tn-opendata-mcp` |
| 2026-12-19, #214 | the grammar and the refusal in `fields` and `sort` of `query_tabular_dataset` | 94,422 for `tn-opendata-mcp` |
| 2026-12-19, #279 | the row window of `get_interior_dataset` | 20,300 for `tn-interieur-mcp`, from 19,553 |
| 2026-12-19, #257 | the script labels `title_ar_script` and `notes_ar_script` | 94,557 for `tn-opendata-mcp` |
| 2026-12-20, #343 | on each place tool, the tools that return the full row | 95,052 `tn-opendata-mcp`, 60,709 `tn-transport-mcp`, 60,748 `tn-openculture-mcp` |
| 2026-12-21, #358 | the `value_states` counts on columns and on climate readings | 96,173 `tn-opendata-mcp`, 75,674 `tn-agridata-mcp`, 51,199 `tn-datagovtn-mcp`, 61,429 `tn-transport-mcp`, 61,468 `tn-openculture-mcp` |
| 2026-12-22, #538 | a count loses its two bounds and says what happens outside the range | 96,644 `tn-opendata-mcp`, 24,155 `tn-ins-mcp`, 75,957 `tn-agridata-mcp`, 51,395 `tn-datagovtn-mcp`, 61,743 `tn-transport-mcp`, 61,734 `tn-openculture-mcp` |
| 2026-12-28, #570 | the seventh caveat tag, `transformed_text` (19 bytes a tool), and the order of Arabic in `read_pdf_resource` | 97,100 `tn-opendata-mcp`, 12,356 `tn-environnement-mcp`, 76,337 `tn-agridata-mcp`, 51,680 `tn-datagovtn-mcp`, 62,066 `tn-transport-mcp`, 62,057 `tn-openculture-mcp` |
| 2027-01-01, #611 | `publisher_kind`, the fifth portal `hdx`, and `stated_source` and `stated_caveats` | 99,211 `tn-opendata-mcp`, 24,495 `tn-ins-mcp`, 12,532 `tn-environnement-mcp`, 20,495 `tn-interieur-mcp`, 78,272 `tn-agridata-mcp`, 53,395 `tn-datagovtn-mcp`, 63,869 `tn-transport-mcp`, 63,860 `tn-openculture-mcp` |
| 2027-01-02, #698 | `route` and `transport` in the source of an answer, 70 bytes a tool; and the `default` keyword left the output schemas. The budgets went down | 96,544 `tn-opendata-mcp`, 23,517 `tn-ins-mcp`, 11,778 `tn-environnement-mcp`, 19,629 `tn-interieur-mcp`, 76,068 `tn-agridata-mcp`, 51,751 `tn-datagovtn-mcp`, 62,015 `tn-transport-mcp`, 61,963 `tn-openculture-mcp` |

And `tn-publications-mcp`, whose budget is 38,530 bytes:

| Date, issue | What was added | Bytes after it |
|---|---|---|
| 2026-12-28, #571 | the program, with four tools | 14,005 |
| 2026-12-28, #577 | the monthly budget bulletin and `list_publication_issues` | 20,016 |
| 2026-12-28, #578 | finance laws, half-yearly reports and debt brochures as text: `read_publication_text` | 24,980 |
| 2026-12-28, #579 | `find` in `read_publication_text` | 25,293 |
| 2026-12-28, #581 | the energy ministry's reports and balances, listed and as text | 25,811 |
| 2026-12-28, #582 | ten tables of the monthly energy report | 26,011 |
| 2026-12-28, #583 | the yearly energy balance as a table, with column names and a `note` | 26,275 |
| 2026-12-28, #589 | wholesale food prices | 26,646 |
| 2026-12-28, #586 | daily rainfall reports as text, with a day as `issue` | 26,953 |
| 2026-12-28, #587 | the two tables of the full rainfall reports | 27,252 |
| 2026-12-29, #659 | `find` in `read_publication_table` | 27,425 |
| 2027-01-01, #611 | `publisher_kind` | 27,689 |
| 2027-01-01, #595, #600, #602, #612 | `get_foreign_trade`, `search_public_procurement`, nine Central Bank tables, the census and the household survey: 31 publications of 8 publishers | 39,311 |
| 2027-01-01, #606 | the water cuts reported by citizens | 39,536 |
| 2027-01-01 | `flow` takes `from_tunisia` and `to_tunisia` ([why](../07-reference/ASSISTANT-QUESTIONS.md#why-trade-is-from_tunisia-or-to_tunisia)) | 39,633 |
| 2027-01-02, #698 | `route` and `transport`; the `default` keywords left the output schemas | 38,431 |

And `tn-geo-mcp`, whose budget is 59,500 bytes:

| Date, issue | What was added | Bytes after it |
|---|---|---|
| 2027-01-02, #744 to #748 | the program, with three tools and the pair `search` and `fetch` | 21,333 |
| 2027-01-02, #749 | `find_geographic_features`, with 19 categories; `evidence` in every source; the budget was 21,400 ([review](../05-architecture/decisions/ADR-0033-geography-crates-program-and-tools.md#review-of-2027-01-02)) | 30,455 |
| 2027-01-02, #755 | `read_grid_values`, with 19 grids; the kind `grids` in `list_geographic_layers`; the budget was 30,500 | 36,553 |
| 2027-01-02, #698 | `route` and `transport`; the `default` keywords left the output schemas | 35,463 |
| 2027-01-02, #773, #774, #775 | `find_geographic_sources` (10,153 bytes) and `get_geographic_evidence` (12,740), with 59 indicators; `next_call` on the four tools that read one thing; `population` of a unit; the category `shoreline_change`; `to_date`; the budget was 35,560 | 59,394 |
| 2027-01-02, #761 | `no_answer_on` of a layer, the day a check got no answer | 59,436 |
| 2027-01-02, #765 | what `checked_on` of a layer means, in the description of `list_geographic_layers` | 59,486 |

## Paging

The per-tool meaning of `limit`, the order of each answer and the departures from the shared
conventions are in the
[tool reference](../04-ops-reference/TOOL-REFERENCE.md#conventions-and-exceptions).

Paging is offset-based and stateless: the answer is rebuilt on every call and `next_offset`
says where the next window starts
([ADR-0006](../05-architecture/decisions/ADR-0006-result-paging-completeness-and-failure-semantics.md)).
Every paged tool follows one rule for an `offset` that starts no page, written once in
[`check_offset`](../../crates/tn-mcp-common/src/window.rs) and reached by the tools that hold
their answer in memory through `slice_page`:

- When the total is known, an `offset` at or past it is refused with `invalid_arguments` that
  names the offset and the total. Offset 0 always starts a page, even of an empty answer. This
  covers `search_interior_datasets`, `read_environment_inventory`, `read_tabular_resource`,
  the agriculture and INS observation windows, and `query_tabular_dataset` when the portal's
  DataStore reports a total.
- When the total is not known (a DataStore that reports none), the answer is an empty page
  with no `next_offset`.
- A client that remembered a `next_offset` and gets this refusal starts again from offset 0:
  the data may have shrunk between the calls.

A client that treated an empty page as the end of the data sees an error for a stale offset,
where these tools once answered an offset past the end with `rows: []` and success.

The Environment `fetch` returns the tool's default window of the sheet. When the sheet is
longer, the document metadata carries a caveat starting `truncated:` that names the rows the
text holds, the rows in the sheet, and the `read_environment_inventory` call (agency and
`offset`) that reads the rest.

## Errors

![A tree of the nine error kinds. Two are protocol errors: unknown tool and internal. Seven are tool errors that a model can read and act on: invalid arguments, portal unavailable, not found, unsupported resource, host not allowed, budget exceeded and upstream rejected.](../assets/diagrams/tool-error-kinds.svg)

A failure the model can act on (a portal down, a dataset not found, a file that cannot be
read, an answer too large, an argument refused) is a tool result with `isError: true` and one
text block holding `{"error", "message", "retryable", "suggestion"?, "alternative_portals"?,
"retry_after_seconds"?}` as JSON. The same object is in the result's `_meta` under
`io.github.aymenbelarbi/error`, and under `tn-gov-data/error`, which is deprecated since 1.4.0
and leaves in the next major version. The `error` tags are part of the contract, like caveat tags: a new one is
a minor bump.

The last two fields are optional and additive:

- `alternative_portals` lists the ids of the other portals that answered their last check,
  the national catalog first, on a `portal_unavailable` error from a tool that takes a
  `portal` or an id. It is absent when none is reachable and for the shortcuts, which have no
  other portal to try.
- `retry_after_seconds` is the delay a rate-limited portal stated in its `Retry-After` header,
  rounded up to whole seconds. It is absent when the portal stated none.

A `message` or `suggestion` longer than 4,000 characters is cut there and ends in
` [… truncated]` within that limit; a text that fits is unchanged (#155). From 2026-12-21 a
text field of a result that is cut at its character limit ends in the same marker, inside the
limit (#319).

Protocol errors are left for a tool name that does not exist (`-32602`, as rmcp and the
specification's own example answer it) and a bug in the server (`-32603`).

### An argument the tool refuses is a tool error

The refusal is `invalid_arguments`, not a JSON-RPC `-32602`. The `2026-07-28` revision lists
input validation among *tool execution errors*, which clients should show the model so it can
correct the call. A protocol error carries a message and no more, and many clients show the
model nothing. Eight refusals write a remedy (the candidates for an ambiguous station name,
the missing half of a coordinate pair) that a protocol error would drop.

Arguments so malformed that the SDK cannot deserialise them are still answered by rmcp before
any tool runs. rmcp's own refusal of arguments it cannot read (a wrong type, a value outside
an enumeration, an unknown or missing argument) is reshaped into the same `invalid_arguments`
failure. Since 2026-12-21 the message is in plain words: it keeps the value that was sent and
what is accepted, and `unknown variant` reads "is not a value it accepts" (#478).

### An error carries no `structuredContent`

Every tool declares an output schema for its answers, the specification says structured
content must conform to it, and an error object conforms to none of them. A Cursor bug
report, confirmed by its staff in May 2026, shows Cursor checking, and replacing such a
failure with its own validation message; it was not reproduced here. A client that read error
fields from `structuredContent` reads them from `_meta` or from the text instead.

### Arguments a tool does not declare are refused

Every input schema says `additionalProperties: false`, and dispatch refuses an undeclared
argument by name before the tool runs, listing those it takes. That narrows what a call may
send (a call with a stray key now fails, where it once succeeded and ignored the key), which
this policy counts as breaking. It is accepted without a major bump because no release
carried the old behaviour, and because what it broke was an answer that silently ignored part
of the question.

### Schemas state what the code applies

Dispatch holds calls to the schemas:

- A bound a schema publishes is a bound the server enforces: a value outside it is refused as
  `invalid_arguments` (`every_published_bound_is_enforced`).
- Each count (`limit`, `pages`) advertises its `default` and no bound, because a count outside
  its range is not refused. It is brought into the range and the answer carries a
  `partial_coverage` caveat. The description ends with the range, written from the `Window`
  constant the tool uses: "A value outside 1 to 100 is brought into range, and the result says
  so." (`every_count_outside_its_range_is_answered_with_a_note`).
- A result that is not an envelope has no caveats to add to. Its notes are put in the
  result's `_meta` under `io.github.aymenbelarbi/notes`, an array of sentences, and the answer
  is not changed (#308). `tn-gov-data/notes` carries the same array; it is deprecated since
  1.4.0 and leaves in the next major version. No tool returns such a result today.
- A result over the response limit is refused as `budget_exceeded`, and the message says it
  is "more than" the limit in bytes: counting stops at the first byte past the limit, so no
  larger figure is stated.
- Measurements are refused when out of range: latitude and longitude, a distance below zero.
  Years are four digits and climate bounds `YYYY-MM-DD` with an optional time, refused
  otherwise: a climate bound in another shape filtered silently and wrongly.
- Filter values may be numbers or booleans as well as strings, which widens the input.

Tightening was accepted without a major bump for the reason above.

## Failure semantics

What a server does when a portal does not answer
([ADR-0006](../05-architecture/decisions/ADR-0006-result-paging-completeness-and-failure-semantics.md),
option F1). Each rule names the tests that hold it, and `tests/conformance/tests/failure_policy.rs` fails when a document or
source file claims another behaviour.

![A decision tree for a source that does not answer. The request is tried again, five times by default and within 270 seconds. If a complete value is still in the cache within its grace period, it is given with a stale caveat. If not, and other sources answered, the answer holds what they gave and names what is missing. For the statistics institute's list of cubes, the catalogue recorded on 2 August 2026 is used and marked as recorded. Otherwise the call is an error that can be retried. No program asks another portal by itself.](../assets/diagrams/no-answer-tree.svg)

| Rule | What happens | Held by |
|---|---|---|
| **Retry.** | A transient failure of one request (a reset connection, a 5xx, a rate limit whose `Retry-After` can be waited for) is tried again with exponential backoff and full jitter: five attempts by default, eight for `registre.data.gov.tn`, 270 seconds in all. A refusal, a not-found and a file over its size limit are returned as they are | `default_allows_four_retries_after_the_first_attempt`, `a_host_with_its_own_retry_budget_is_one_this_family_contacts`, and `crates/tn-http/tests/retry_budget.rs` |
| **Stale cache.** | A complete value past its freshness window and inside its grace period is served with a `stale` caveat and its age, when the refresh fails or has not answered after 20 seconds. A partial value is never stored. Catalogue metadata and DataStore rows are not cached, and the place listings are held five minutes and never served stale ([`cache-refresh.md`](../06-runbooks/cache-refresh.md)) | `a_stale_but_complete_value_is_served_when_a_refresh_fails`, `there_is_no_way_to_publish_a_partial_value`, `a_stale_value_is_served_at_the_deadline_while_one_refresh_continues_and_fills_the_cache` |
| **Partial result.** | A tool that combines sources returns what it has and says what is missing: a `partial_coverage` caveat and, where the tool has it, a `source_status` per source (`failed`, `timed_out`, `no_data`, `refused`). It is a success, never an error. ADR-0006 also decides a `completeness` field and a machine-readable `reason`; neither exists in the code yet | the table below |
| **Failure.** | When no source answered, the call is a tool error: `portal_unavailable`, `retryable: true`, naming each source and why. Where every source refused the same argument, that argument error is returned. Two cases answer from data shipped with the program: `tn-ins-mcp`, from the catalogue recorded on 2026-08-02, marked as recorded ([ADR-0017](../05-architecture/decisions/ADR-0017-recorded-ins-catalogue.md)), and a question about which datasets the culture catalogue has, from the recorded list, marked `stale` ([ADR-0040](../05-architecture/decisions/ADR-0040-a-catalogue-read-by-its-open-pages.md)) | `search_is_a_retryable_error_naming_every_portal_when_none_answered`, `the_same_refusal_from_every_portal_is_returned_as_it_is`, `a_portal_that_is_down_is_answered_for_from_the_list_and_says_so` |
| **No automatic fallback between portals.** | No code path re-runs a call on another portal. The error may suggest one, and the calling model repeats the call with `portal` set: the national catalog, which usually holds a copy, or the portals that are up. An answer read from a copy names the original | `a_down_portal_points_at_the_harvester_that_has_a_copy`, `when_the_harvester_itself_is_down_the_remaining_portals_are_named`, `with_everything_down_no_false_alternative_is_offered`, `a_shortcut_over_a_down_portal_offers_no_portal_to_try`, `a_shortcut_over_a_down_portal_says_there_is_no_fallback` |

### Partial or fail, tool by tool

| Tool | One source down | Several sources, some down | Test |
|---|---|---|---|
| `search` (`tn-opendata-mcp`) | not applicable | the hits of the portals that answered, the others named in `source_status` (`failed`, `timed_out`) and a `partial_coverage` caveat; none answered is a retryable `portal_unavailable` | `search_names_the_portal_that_failed_beside_the_one_that_answered`, `search_names_the_portal_that_timed_out_beside_the_one_that_answered` |
| `list_portals` | the portal is listed as unavailable with its reason | never fails | `list_portals_names_a_portal_that_did_not_answer_as_partial_coverage` |
| `list_ins_cubes`, `describe_ins_cube`, `search` and `fetch` (`tn-ins-mcp`) | with no cached catalogue, an answer from the recorded one, marked as recorded | not applicable | `a_refusing_portal_still_lists_the_cubes_and_says_where_they_came_from`, `a_refusing_portal_still_describes_a_cube_and_says_it_cannot_be_read`, `a_silent_portal_gets_the_same_catalogue_with_its_own_words`, `the_search_tool_finds_cubes_in_the_recorded_catalogue`, `the_fetch_tool_reads_a_cube_from_the_recorded_catalogue`, `a_portal_that_accepts_and_never_replies_costs_the_wait_and_no_more` |
| `get_ins_observations` | `portal_unavailable` or `upstream_rejected`, with a suggestion when INS is not serving its catalogue either (`what_needs_the_portal_still_fails_and_says_the_portal_is_the_cause`); figures are still read from a portal that refuses only its catalogue (`figures_come_from_the_portal_even_when_it_refuses_its_catalogue`) | an indicator with no series among several is named in `source_status` (`no_data`) and a caveat; all empty is an outcome of its own | `an_indicator_with_no_series_among_several_is_named` |
| `get_administrative_divisions` | the join needs the governorate list: a source missing governorates is refused | answers from the datasets that respond; a dataset that did not answer, or whose page changed shape, is named with the reason and its total is absent, never zero (#279) | `a_dataset_that_did_not_answer_is_named_and_the_other_three_still_join`, `a_source_whose_shape_changed_is_left_out_like_one_that_did_not_answer`, `a_source_that_joins_to_nothing_is_absent_rather_than_zero` |
| `list_climate_stations` | `portal_unavailable` | a station whose vocabulary query failed is still listed and counted with the kind of failure | `a_station_that_failed_is_named_with_the_kind_of_failure` |
| `get_climate_observations` | `portal_unavailable` | a later page that fails ends the paging; the rows already read are kept and the failure named | `a_failed_older_page_keeps_the_rows_read_and_names_the_failure` |
| `find_taxi_lines` | `portal_unavailable` | resources that did not answer are counted in a caveat with the kind of failure | `a_taxi_line_that_failed_is_counted_with_the_kind_of_failure` |
| `find_cultural_sites`, `find_cultural_events`, `find_transport_stops` | `portal_unavailable` | rows without a name or coordinates are left out and counted with the reason | `dropped_rows_are_counted_with_their_reasons` |
| `find_crop_production_data`, `find_water_resource_data`, `find_agricultural_cooperatives` | `portal_unavailable` | resources that did not answer a schema query are counted in a caveat | `an_agridata_table_that_failed_is_counted_with_the_kind_of_failure` |
| every other tool | `portal_unavailable` (retryable), `not_found` or the specific refusal | not applicable | `flaky_portals_become_readable_retryable_tool_errors` in `crates/tn-http/src/mcp.rs` |

## Clients

Two conformance suites check the parts of client compatibility that can be checked without
the client in the room:

- `client_portability.rs` reads what each server advertises: every input schema is in the
  JSON Schema subset that clients translating MCP into their own function-calling format can
  read, with no `$ref`, no `$defs` and no union of any kind, and no input or output schema carries
  a `format` that JSON Schema does not define (dropping a Rust number format is not a
  removed or retyped field).
- `client_simulation.rs` drives a real client through a real handshake and a real `tools/call`
  at every protocol revision the SDK knows, reading only `content` and never
  `structuredContent`, because that is what an old client can see.

The schemas are JSON Schema 2020-12 and no other dialect. Every output schema and every input
schema with properties declares it in `$schema`. The input schema of a tool that takes no
argument declares none, and the specification reads a schema with no `$schema` as 2020-12.
The golden files under `tests/conformance/golden/tool-schemas/` pin every schema.

Other implementations are run by script, with no network. `tests/sdk-interop/run.sh` drives
the official Python SDK client and the official TypeScript client against every program
over stdio and over HTTP, and `tests/second-client/run.mjs` drives the earlier TypeScript SDK
against one of them ([record](../07-reference/SECOND-CLIENT-RUN.md)).
`tests/official-conformance/run.sh` runs the protocol's official conformance suite and the MCP
Inspector command line against every one
([record](../07-reference/OFFICIAL-CONFORMANCE-RUN.md)). They back no label below.

Neither can check a specific product's behaviour, so the Status column records what
evidence exists. "Tested." appears only beside a link to a dated row in the
[client verification log](../07-reference/CLIENT-VERIFICATION.md), and
`tests/conformance/tests/client_verification.rs` fails on one without it. One row exists:
the agent that maintains the repository ran Claude Code on 2026-12-21. No other client
product has been run, and the log says so. The v1 targets are those the table does not mark "not targeted"
([ADR-0001](../05-architecture/decisions/ADR-0001-product-boundary-and-operating-modes.md),
decision 8):

| Client family | Transport | Auth | Status |
|---|---|---|---|
| Claude Desktop | stdio | none needed | **Expected to work, no dated test recorded.** [`examples/claude-desktop/`](../../examples/claude-desktop/); [log](../07-reference/CLIENT-VERIFICATION.md#claude-desktop) |
| Claude Code | stdio | none needed | **Tested.** Version 2.1.353 on Linux, 2026-12-21, with two servers installed together: [log](../07-reference/CLIENT-VERIFICATION.md#claude-code); [`examples/claude-code/`](../../examples/claude-code/) |
| Cursor | stdio | none needed | **Expected to work, no dated test recorded.** [`examples/cursor/`](../../examples/cursor/); [log](../07-reference/CLIENT-VERIFICATION.md#cursor) |
| Any stdio client | stdio | none needed | **Expected to work.** [`examples/generic-stdio/`](../../examples/generic-stdio/); no credential, no port; the flagship path |
| A hosted connector, token | Streamable HTTP | bearer | **Expected to work.** [`examples/hosted/`](../../examples/hosted/); exercised over real HTTP by `tn-mcp-remote`'s `edge.rs`; what the vendors' pages say is [below](#hosted-connectors-what-the-vendors-pages-say) |
| A hosted connector, no auth | Streamable HTTP | none | **Cannot connect, not targeted.** Public mode was removed before the first release; the server answers `401` without a bearer token |
| A client requiring OAuth 2.1 | Streamable HTTP | OAuth | **Expected to work, no dated test recorded**, with a server in [OAuth mode](../04-ops-reference/DEPLOYMENT.md#oauth-mode) and an authorization server that issues JWT access tokens for it. Exercised over real HTTP, with a stand-in issuer, by `tn-mcp-remote`'s `oauth.rs`; not targeted for version 1 |
| A deep-research client | either | either | **Expected to work.** [`examples/generic-stdio/`](../../examples/generic-stdio/), [`examples/hosted/`](../../examples/hosted/); every server offers `search` and `fetch` with the single string argument that contract fixes |
| An HTTP+SSE-only client | HTTP+SSE | — | **Not supported, not targeted**, and will not be. See below |

### Hosted connectors: what the vendors' pages say

Vendor pages were read on 2026-12-19 and 2026-12-20. Claude's custom connector and Mistral's
Le Chat accept a bearer credential. ChatGPT, Copilot Studio and Perplexity's custom connectors
are unclear, Gemini Enterprise is not established, and the others were not read. The
[findings](../07-reference/HOSTED-CLIENT-CREDENTIALS.md) carry the dates of these reads.

### Long calls: progress, cancellation and the ten-minute deadline

![A sequence diagram of a long call. The client sends the call with a progress token. The program downloads the file from the portal and parses it. Every five seconds it sends a progress notification. If the client cancels, the call stops and no answer is sent. If ten minutes pass, the call is answered as unavailable. Otherwise the answer arrives.](../assets/diagrams/long-call.svg)

Reading a file off a portal can take minutes: a download of up to 32 MiB (the HTTP client's
cap on any response) from a host that may need five attempts, then a parse. Three things keep
a client informed and in control while it does. They are the same for every tool because all
three live in `tn_mcp_common::dispatch`.

#### Progress

A request that carries `_meta.progressToken` is sent `notifications/progress` every five
seconds until it is answered. `progress` counts the notifications, and `message` says what the
call is doing ("downloading and parsing the file (35 s so far)"), in this server's own words,
never in text a portal sent. A call that answers within five seconds sends none.

A client that resets its request timeout on progress (the TypeScript SDK's
`resetTimeoutOnProgress`, rmcp's `reset_timeout_on_progress`) waits as long as the call is
working, and one that does not still has to allow for the slowest call. Nothing was sent
before 2026-12-08, and a client with the TypeScript SDK's sixty-second default gave up on
calls that were working.

A client that sent a token and then stopped reading is not waited on: each notification is
written within two seconds or the call carries on without further notifications, and its
deadline and cancellation are still honoured (#180).

#### Cancellation

Over stdio, `notifications/cancelled` stops the call. Its future is dropped, and with it
whatever it was waiting on, except a refresh of a shared cache. A spreadsheet, workbook or
catalogue being fetched into a cache is fetched by a task of its own, which other callers may
be waiting on too. It runs to its end, bounded by the HTTP client's timeouts and retries, and
fills the cache, so the next caller asking for the same file is answered from it. A closed
connection does the same as the notification.

In remote mode it depends on the revision.

At `2026-07-28` a call is stopped by closing the HTTP connection that carries it, whether it has
answered nothing yet or is streaming progress. rmcp cancels it on disconnect either way:
the request's cancellation token fires, which every tool's dispatch watches. This is checked
over a raw socket by `closing_the_connection_cancels_a_call_that_has_not_answered` in
`crates/tn-mcp-remote/tests/wire.rs`, which sees the call end within ten seconds of the close.
A `notifications/cancelled` sent there arrives as a request of its own, which nothing ties to a
call: it is answered `202` and otherwise ignored.

At an earlier revision the call runs in a session. A `notifications/cancelled` in the same
session stops it, frees its place among the calls in flight, sends no answer and logs the
reason. Closing the connection does not stop it: it runs to its end or to the deadline below,
and the client can fetch the answer. A server started with `TN_MCP_LEGACY_SESSIONS=0` has no
sessions and treats every revision as `2026-07-28` is treated.

#### Deadline

A call still running after ten minutes is answered as unavailable and stopped, whatever the
client asked, with the same exception for a cache refresh in flight.

`tests/conformance/tests/instrumentation.rs` checks all three over a real client and server:
a slow call reports progress with the phase it set, a quick one reports nothing, a cancelled
one is dropped, and one past its deadline is answered.

### Sessions over HTTP

![A state machine. An initialize request opens a session when fewer than 256 are open, and is refused with 503 otherwise. An open session is idle or serving a call. It ends when the client deletes it, after 300 seconds without use, after three unanswered pings, or when the server stops. A request that names an ended session gets 404.](../assets/diagrams/adr-0022-session-life.svg)

A client of a revision before `2026-07-28` sends `initialize`, reads the `Mcp-Session-Id` header
of the answer and sends it on every later request. Without the header a request is refused with
`400`; with a session that is unknown, has ended or belongs to another token, with `404`, and
the client starts again. Answers in a session are event streams; without one they are plain
JSON. `DELETE` ends a session, and so do its idle time and three unanswered pings in a row.
The stream a `GET` opens carries pings and notifications that belong to no call, and never an
answer (`a_late_progress_notification_is_not_sent_on_the_standalone_stream`). If the session ends
while that stream is being opened, the answer is `404`
(`a_standalone_stream_opened_as_its_session_ends_is_refused_and_brings_nothing`).
[`DEPLOYMENT.md`](../04-ops-reference/DEPLOYMENT.md#sessions-for-clients-of-earlier-revisions)
has the settings, and
[ADR-0022](../05-architecture/decisions/ADR-0022-sessions-for-earlier-revisions.md) the reasons.

### Wire behaviour pinned over raw HTTP

The edge's HTTP answers are mostly the SDK's. A refusal the SDK writes as plain text leaves the
edge as a JSON-RPC error, with the same status and headers and the `id` of the request; answers
that are JSON or an event stream already are not touched, but for the `-32020` of an `initialize` below, which the
SDK sends as `-32600`. `crates/tn-mcp-remote/tests/wire.rs` pins them:
it talks to the real edge with a plain HTTP client and a raw socket, was written against
`rmcp` 3.12.1 and was run again against 3.16.0 with no answer changed (both on 2026-12-19). An
SDK upgrade that changes one of them fails a test; read that as a change to judge, then
update the value.

| Request | Status and answer | Test |
|---|---|---|
| `2026-07-28` request without an `Mcp-Method` header, or with one that names another method | `400`, JSON-RPC `-32020` | `a_modern_request_without_the_method_header_is_32020_with_status_400`, `a_method_header_that_contradicts_the_body_is_32020_with_status_400` |
| `MCP-Protocol-Version` header that disagrees with the version in the request's `_meta`, or in the parameters of an `initialize`, whichever of the two is served | `400`, `-32020` with the request's `id` | `a_version_header_that_contradicts_the_body_is_32020_with_status_400`, `a_header_and_a_body_that_name_different_versions_are_32020_whichever_is_served` |
| `_meta` without its required fields | `400`, `-32602` | `a_request_missing_its_required_meta_fields_is_32602_with_status_400` |
| a revision the SDK does not know, in header and body | `400`, `-32022` with `data.requested` and `data.supported` | `an_unsupported_version_is_32022_with_the_supported_list_and_status_400` |
| a revision the server does not serve in the header, on any request, `initialize` included, when the body names the same one or none | `400`, `-32022` with the same data and the request's `id` (the edge answers) | `an_unsupported_version_in_the_header_alone_is_32022_as_when_the_body_names_it`, `an_initialize_with_an_unserved_version_header_is_400_whatever_its_body_says`, `an_initialize_with_a_header_only_the_sdk_knows_is_400_on_a_narrower_server` |
| `initialize` without the header | `200`, negotiated as described [above](#initialize-and-serverdiscover) | `an_initialize_without_the_header_is_negotiated_and_a_served_header_passes` |
| an `MCP-Protocol-Version` header that is not text | `400`, `-32020` with the request's `id` | `a_version_header_that_is_not_text_is_32020_with_status_400`, `a_version_header_that_is_not_text_is_32020_on_every_kind_of_request` |
| `Accept` without both media types, or a `Content-Type` other than JSON | `406` or `415`, `-32600` with the request's `id` | `an_accept_header_without_the_event_stream_is_a_406_json_rpc_error`, `a_body_that_is_not_declared_json_is_a_415_json_rpc_error` |
| a `Host` that is not allowed | `403`, `-32600` without an `id`: the body is not read | `a_disallowed_host_is_a_403_json_rpc_error` |
| a request that is refused for its session: none named, one that is unknown, ended or another token's, or no place for a new one | `400`, `404` or `503`, with the request's `id` | `a_refusal_for_a_session_names_the_request_and_no_other_message` |
| any refusal of a body that is not a request with a usable `id` | no `id` member, and never a null one | `a_refusal_names_the_request_when_the_body_is_one_with_a_usable_id`, `a_refusal_reads_a_body_within_the_limits_of_any_other`, `no_refusal_holds_a_null_id` |
| an unknown method | `200` for a request of an earlier revision, `404` for a `2026-07-28` one, `-32601` naming the method | `an_unknown_method_is_32601_naming_the_method_and_status_200_or_404` |
| `GET` or `DELETE` on `/mcp`, with sessions off | `405` with `Allow: POST` and `-32600` | `get_and_delete_on_the_endpoint_are_405`, `a_method_the_sdk_refuses_is_a_405_json_rpc_error_that_keeps_allow` |
| any `2026-07-28` request, and with sessions off any request | no `Mcp-Session-Id` header; one the client sends is ignored; the first request needs no earlier one | `with_sessions_on_a_modern_request_gets_no_session_and_ignores_one_it_names`, `no_answer_carries_a_session_id`, `a_session_id_the_client_supplies_is_ignored`, `a_call_is_served_without_any_earlier_request` |
| `tools/call`, `tools/list`, `server/discover` at `2026-07-28` | `resultType: complete` | `a_modern_call_result_carries_result_type_complete`, `a_modern_list_result_carries_result_type_complete`, `discover_names_the_server_in_result_meta_and_lists_the_revisions` |
| any result at `2026-07-28`, a tool error included | `_meta["io.modelcontextprotocol/serverInfo"]` holds the object `server/discover` gives. A JSON-RPC error and a result at an earlier revision do not carry it | `a_tool_answer_and_a_tool_error_name_the_server`, `a_tool_list_names_the_server`, `a_resource_read_names_the_server`, `the_end_of_a_subscription_names_the_server`, `a_result_at_an_earlier_revision_does_not_name_the_server` |
| a client that closes the connection during a `2026-07-28` call | the call's cancellation token fires and the call ends | `closing_the_connection_cancels_a_call_that_has_not_answered` |

The rows "with sessions off" are for a server started with `TN_MCP_LEGACY_SESSIONS=0`.
`crates/tn-mcp-remote/tests/sessions.rs` pins what a client of an earlier revision gets
otherwise.

### What is not supported: issuing tokens, and HTTP+SSE

**No token is issued here.** In OAuth mode a server checks access tokens that an authorization
server of the operator's choice issued. It has no token endpoint, registers no client and signs
nobody in: that would add an attack surface to a service that holds no data about its users
([ADR-0021](../05-architecture/decisions/ADR-0021-oauth-resource-server-mode.md)). An operator
without an authorization server uses static bearer tokens, the default.

**No HTTP+SSE.** [`TRANSPORTS.md`](TRANSPORTS.md) settled this (*"Do not build new HTTP+SSE
servers"*), and this page does not reopen it. The transport is deprecated in the current
specification, and Streamable HTTP covers what it did. It is listed so a reader who needs it
learns it here rather than by trying.

## Environment variables

Environment variables are API on the same table as the tool surface: renaming or removing one
is a major bump, and adding one with a safe default is minor. The full list is in
[`DEPLOYMENT.md`](../04-ops-reference/DEPLOYMENT.md).

One rule constrains any future addition: **a variable's absence must be the safe outcome.**
`TN_MCP_TOKEN` missing refuses to start rather than serving unauthenticated; an unrecognised
`TN_MCP_TRANSPORT` falls back to stdio rather than opening a port. A new variable whose
default is the dangerous case would be a breaking change even if nothing else about it
changed.

### `TN_REFUSE_PLAINTEXT`, the deliberate exception

`TN_REFUSE_PLAINTEXT`, added 2026-12-08, refuses plaintext when set to `1`; its absence keeps
the two portals that serve no HTTPS reachable in plaintext. That is not the strictest outcome,
and it was chosen anyway. It is the behaviour every deployment already had, disclosed on every
affected result by the `plaintext_transport` caveat and logged once per host, while the strict
default would take `tn-ins-mcp` and the openculture portal offline for every deployment on
upgrade: a breaking change by the rule above. `TN_LOG_UNTRUSTED`, added the same day, follows
the rule: unset is the safe outcome.

The exception is narrowed for remote mode (#371, ADR-0009, 2026-12-13): there the absence of
`TN_REFUSE_PLAINTEXT` is the safe outcome too, because a remote server refuses plaintext
unless the operator writes `0`. Over stdio the default is unchanged. A remote deployment that
needs openculture or INS sets `TN_REFUSE_PLAINTEXT=0`.

### Fourteen variables the specs asked for and this family does not offer

Four specs' § 8 named per-portal overrides for endpoint, request rate, cache lifetime and log
level. None of them exists, and they are the same three or four ideas under four prefixes:

| Spec | Asked for |
|---|---|
| MCP-01 | `TNDATAGOVTN_BASE_URL`, `TNDATAGOVTN_RPS`, `TNDATAGOVTN_CACHE_TTL_SECS`, `TNDATAGOVTN_LOG_LEVEL` |
| MCP-02 | `TNAGRIDATA_RPS`, `TNAGRIDATA_CACHE_TTL_SECS`, `TNAGRIDATA_RESOURCE_MAP_PATH` |
| MCP-04 | `TN_TRANSPORT_RPS`, `TN_TRANSPORT_CACHE_TTL_SECS`, `TN_TRANSPORT_STOP_INDEX_TTL_SECS` |
| MCP-05 | `TN_OPENCULTURE_BASE_HOST`, `TN_OPENCULTURE_ACTION_PATH_PREFIX`, `TN_OPENCULTURE_RPS`, `TN_OPENCULTURE_CACHE_TTL_SECS` |

MCP-03 is not in the table because it records its own three, and what became of them, in its
§ 8. `TN_MCP_RPS` is not one of these: it limits inbound requests to the remote edge, not
outbound traffic to a portal.

| Asked for | Decision |
|---|---|
| `_BASE_URL` | Will not be offered. Portal hostnames are a security control, not configuration: `tn_http::HostAllowlist` is built from them, and an env var that repoints a portal repoints where credentials-free government data is fetched from. Changing one is a code change and a review. |
| `_RPS` | Not offered for now. The default is 5 rps with burst 10 (10 rps for `catalog.data.gov.tn`, which was measured), chosen conservatively so the ceiling is never discovered by hitting it. Nobody has reported it as too slow or too aggressive; a knob added before a complaint is a knob tuned by guessing. |
| `_CACHE_TTL_SECS` | Not offered for now. Each cache has a fixed lifetime in code, listed in [`state-and-cache-policy.md`](../05-architecture/state-and-cache-policy.md); the only cache setting is `TN_INS_CACHE_DIR`, which makes the INS catalogue persist. A TTL override would be a setting nobody has asked to tune. |
| `_LOG_LEVEL` | Not offered. `RUST_LOG` already does this, per module, and a second name for one knob is a second thing to keep in step. `TN_LOG_FORMAT` selects the shape of the log, which `RUST_LOG` does not. |
| `_RESOURCE_MAP_PATH`, `_STOP_INDEX_TTL_SECS`, `_ACTION_PATH_PREFIX` | Not offered. Each names an internal that is not a setting: the resource maps are committed TOML revalidated by a live test, there is no stop index, and the path prefix is a `PortalProfile` field. A variable pointing at a pinned map would let a caller repoint what the family reads, the `_BASE_URL` objection under another name. |

`_RPS` and `_CACHE_TTL_SECS` are reversible and cheap if a real deployment wants them; the
rest are refusals. They are recorded here so that a reader comparing a spec to
`DEPLOYMENT.md` does not find fourteen names that go nowhere.

## Upstream compatibility

The portals change without notice, so four of their behaviours are pinned in code:

| Pinned | How | When the portal changes |
|---|---|---|
| The Sectigo intermediate of `catalog.data.gov.tn` | a pinned certificate, never disabled verification; CI fails any change that brings the shortcut back | nothing reports a repaired chain: a person who notices drops the pin |
| CKAN capabilities, not versions | behaviour is chosen from the extension list at runtime, because two of the four portals omit `ckan_version` | an upgrade in place needs no release here |
| `datastore_search_sql` is never called | `read_only.rs` keeps it out of the code: SQL from a model is an injection surface ([`QUERY-CAPABILITIES.md`](QUERY-CAPABILITIES.md)) | nothing: the refusal does not depend on whether the action answers |
| Resource ids and column names | the culture tools read eleven resources named in [`openculture.toml`](../../crates/tn-ckan-server/resources/openculture.toml), with the portal's own spellings | `resource_map_live` names what changed. A drifted map is a bug fix, not a version bump |

## Portal drift is not a version event

Upstream portals may change ids, fields or availability at any time. Drift is handled by
declaring reconfirmation points (the `surveyed` date in a resource map, the measured dates in
[`RECON-2026-08.md`](../07-reference/RECON-2026-08.md)) and by the drift signals in
[`OBSERVABILITY.md`](../04-ops-reference/OBSERVABILITY.md). It is never handled by silently
returning less, and never by a compatibility bump.

Which fields a drift can change and which it cannot is written per tool in the tool
reference, ["Which fields the interface owns"](../04-ops-reference/TOOL-REFERENCE.md#which-fields-the-interface-owns).
The fields this product names and shapes are the contract; the values and column names a
portal publishes are passed through and are not.

## Every tool the original specs named, and what became of it

The nine server specs uploaded on 2026-07-31 name 33 tools. The tables below are the
single place that says what happened to each. A cell that needs more than a sentence links to
a note under the tables.

None of the shipped names matches a prescribed name verbatim. The specs used `searchdatasets`,
`getdatasetdetails` and `findneareststops`; this family ships `search_tunisian_open_data`,
`get_dataset_metadata` and `find_transport_stops`. Tool names are a breaking-change surface
(see [Semantic versioning](#semantic-versioning-with-tools-as-api)), so they were settled
before v1. The rename was total, and these tables record it.

Two tests in `tests/conformance/tests/documented_counts.rs` read the tables.
`every_prescribed_tool_has_a_recorded_outcome` asserts that every name below appears here, so
a name cannot quietly stop being accounted for. `every_status_block_agrees_with_the_ledger`
asserts that each spec's § 0.1 block says what these tables say, in both directions.

### MCP-01: national catalog

| Prescribed | Outcome |
|---|---|
| `searchdatasets` | ships as **`search_tunisian_open_data`** |
| `getdatasetdetails` | ships as **`get_dataset_metadata`** |
| `getresourceschema` | ships as **`get_resource_schema`** |
| `queryresourcerows` | ships as **`query_tabular_dataset`** |
| `listthemes` | ships as **`list_themes`**, backed by `group_list`: `national_theme` is polluted with test values |
| `listorganizations` | ships as **`list_organizations`**; search does not cover it ([note](#listorganizations)) |
| `getdownloadlink` | **not built.** The URL is already on every resource in `get_dataset_metadata`; a tool returning one field of another tool's output is a round trip for nothing |

### MCP-02: agriculture

| Prescribed | Outcome |
|---|---|
| `getclimateobservations` | ships as **`list_climate_stations`** + **`get_climate_observations`**, split because station ids are 60-character slugs no caller can guess |
| `getcropproduction` | ships as **`find_crop_production_data`**, returning *tables rather than records*: 309 distinct schemas across 360 resources, so a normalised record would need 309 mappings |
| `getwaterresources` | ships as **`find_water_resource_data`**, same reasoning |
| `listagriculturalcooperatives` | ships as **`find_agricultural_cooperatives`**, built 2026-08-17, covering 13 of 24 governorates ([note](#listagriculturalcooperatives)) |

### MCP-03: statistics (INS)

| Prescribed | Outcome |
|---|---|
| `searchstatisticalcubes` | ships as **`list_ins_cubes`** (78 cubes) |
| `listcubedimensions` | ships as **`describe_ins_cube`** |
| `resolvedimensionelement` | ships as **`search_ins_indicators`**, over a 7,361-node tree |
| `getobservations` | ships as **`get_ins_observations`** |
| `refreshcatalogue` | **not a tool.** Caching is internal; a refresh tool hands a model an operational lever |

### MCP-04: transport

| Prescribed | Outcome |
|---|---|
| `findneareststops` | ships as **`find_transport_stops`** (10,902 stops over five pinned resources) |
| `liststopsbyarea` | **merged into `find_transport_stops`**, whose radius argument is optional. Two tools would have been one tool twice |
| `findtaxilines` | ships as **`find_taxi_lines`**, *text search only*. All 20 queryable resources consumed their header row into their single column name, so there are no origin, destination or line-id fields to filter on |

### MCP-05: culture

| Prescribed | Outcome |
|---|---|
| `findculturalinstitutions` | ships as **`find_cultural_sites`**. Renamed on meaning: "institutions" excludes monuments and archaeological sites, which are most of what it returns |
| `findculturalevents` | ships as **`find_cultural_events`** |

### MCP-07: environment

| Prescribed | Outcome |
|---|---|
| `listenvironmentfiles` | ships as **`list_environment_inventories`** (seven agencies) |
| `queryenvironmentrecords` | ships as **`read_environment_inventory`** |
| `getfilemetadata` | **not built.** The ministry publishes no per-file revision date ([note](#getfilemetadata)) |
| `refreshenvironmentcatalogue` | **not a tool**, for the same reason as MCP-03's |

### MCP-08: industry, portal dead, subjects served generically

| Prescribed | Outcome |
|---|---|
| `searchpetroleumcontracts` | **not built.** The contracts have no queryable resource; read the PDFs with `read_pdf_resource` ([note](#searchpetroleumcontracts)) |
| `getenergybalance` | **not built.** The figure behind the decision measures a group name, not a subject ([note](#getenergybalance-and-getminingproduction)) |
| `getminingproduction` | **not built.** Same decision, same artifact ([note](#getenergybalance-and-getminingproduction)) |
| `getusefuladdresses` | **not built.** Served by `search_tunisian_open_data` + `read_tabular_resource` without a dedicated tool ([note](#getusefuladdresses)) |

### MCP-09: register, not built because of its content rather than its reachability

| Prescribed | Outcome |
|---|---|
| `listpublicdatasets` | **not built.** The register holds 6 entries, 3 of them test records. Three real datasets is not a catalogue ([note](#the-register-rows-mcp-09)) |
| `getdatasetinventorydetails` | **not built.** Same three records |
| `searchinventorybytheme` | **not built.** Search over three records is a list |
| `listopeninventories` | **not built, and it could only ever return nothing.** The register lists data that has not been opened ([note](#the-register-rows-mcp-09)) |

### MCP-06: interior, built 2026-08-15

§ 5 describes three tools rather than naming them: minimal discovery, administrative division
lookup, road-safety lookup.

| Prescribed | Outcome |
|---|---|
| minimal discovery | ships as **`search_interior_datasets`** + **`get_interior_dataset`** |
| administrative division lookup | **Built 2026-08-17 as `get_administrative_divisions`.** The two primary datasets disagree on the delegation count, and the tool returns both figures ([note](#administrative-division-lookup-mcp-06)) |
| road-safety lookup | **not built.** The portal's road-safety datasets are an archive, not a feed ([note](#road-safety-lookup-mcp-06)) |

### Tools that exist and no spec asked for

| Shipped | Why |
|---|---|
| `read_tabular_resource` | Only **215 of 5,241** national-catalog resources are row-queryable (**4.1%**, every resource enumerated 2026-12-21). Without this the other 95.9% are unreachable. Guarded by `decisions_live.rs` |
| `read_pdf_resource` | 419 PDF resources were recorded as a permanent gap. Measuring found **96% carry a text layer** |
| `list_portals` | Three of the seven served portals are measurably flaky. A caller needs to know which are answering before believing an empty result |

### Notes on the rows

#### listorganizations

An earlier refusal said search covered this tool. It does not: search matches dataset text,
not publisher, so there was no way to learn a slug. Measured: 220 bodies nationally, 55 on
agriculture.

#### listagriculturalcooperatives

`find_agricultural_cooperatives` was built 2026-08-17 after a refusal that rested on a wrong
count (#61). The recorded figure was "one dataset, 1 governorate of 24". Under
`q=text:mutuelle` it is 14 datasets across 13 of 24 governorates, and 16 under the
tool's four-term union. "One" reproduces only under unaccented `q=cooperative`;
`coopérative` returns 3 and `SMSA` returns 5.

The fourteen `text:mutuelle` finds are each titled some variant of *Sociétés Mutuelles de
Services Agricoles*, the term Tunisian law uses; the other two of the sixteen are reached by
the `coopérative` terms. The tool returns tables rather than records, like the crop and water
tools, and carries a caveat saying the coverage is 13 of 24 governorates so a total is not
read as national. It is guarded by `decisions_live.rs` and `cooperatives_live.rs`.

#### getfilemetadata

The decision holds; the reason it gave was an assertion. It read "the file list already
carries the metadata", and the list does not carry two things the HTTP responses do:
`Content-Length` and `Last-Modified`. Measured 2026-08-17 by requesting all seven workbooks:
sizes run 17,377 to 38,390 bytes, and every one reports the same `Last-Modified`,
`Wed, 14 Jan 2026 14:43:54 GMT`, to the second.

That is a deploy stamp, not a revision date. A `getfilemetadata` returning it would hand a
model a date it would read as when this inventory was last updated, which the portal does not
know. Size is genuinely per-file, and `read_environment_inventory` already returns the row
count, which is the figure a caller acts on.

**Revisit when** the seven `Last-Modified` values stop being identical;
`the_ministry_publishes_no_per_file_revision_date` in `environnement_live.rs` fails on
exactly that.

#### searchpetroleumcontracts

The decision holds; its stated evidence did not reproduce. It was recorded as "64 datasets, 0
DataStore-active, 174 PDFs" from a query written `text:petrole OR text:hydrocarbure OR …`,
and the `…` is unrecoverable, so nobody can check the figure.

Re-anchored 2026-08-17 on queries stated in full:

- The contracts themselves, `q=text:concession AND text:hydrocarbures`, are 12 datasets, 15
  resources, 14 of them PDF, 0 queryable, so a tool returning rows would still have none.
- The wider subject, `q=text:petrole OR text:pétrole OR text:hydrocarbure`, is 32 datasets
  with 2 queryable resources, not zero: a barrel-price series and a filling-station list,
  neither of them a contract.

The contracts are read with `read_pdf_resource`. The decision is guarded by
`decisions_live.rs`.

#### getenergybalance and getminingproduction

The decision stands; the number behind it did not. `text:energie` matches the CKAN group
title "Industrie, Mines et Energie" through Solr's catch-all field, so the figure measures a
group name rather than a subject.

- `getenergybalance`: recorded 2026-08-03 as 278; re-measured 2026-08-17 as 275 under
  `q=text:energie`. The files are almost all files with almost no rows, and that part
  re-measured true: 5 of 860 resources queryable.
- `getminingproduction`: the same artifact, because `text:mine` lands on the same group.
  Recorded 2026-08-03 as 276; re-measured 2026-08-17 as 274 under `q=text:mine`, against
  `text:energie`'s 275. They converge because they are one group counted twice, which is what
  `decisions_live.rs` guards: the convergence, not either absolute figure.

#### getusefuladdresses

Under `q=text:adresse OR text:adresses`, 49 datasets and 26 of 62 resources queryable
(re-run 2026-08-17; recorded 53 and 26 on 2026-08-03). That is the best of the four MCP-08
subjects, and it is still served by `search_tunisian_open_data` + `read_tabular_resource`
without a dedicated tool. The decision is guarded by `decisions_live.rs`.

#### The register rows (MCP-09)

Under `GET https://registre.data.gov.tn/fr/inventaire/jeux-de-donnees` (re-run 2026-08-17;
the host answers about one time in five, so retry), the register holds 6 entries, 3 of them
test records (`jeu de données de test`, `jeu de données numéro 4`, `jeu de données n°2`).
Three real datasets is not a catalogue, a search over three records is a list, and the detail
of an inventory entry is the same three records.

`listopeninventories` could only ever return nothing. Under
`GET .../fr/inventaire/jeux-de-donnees?status=open` (re-run 2026-08-17), the page returns
`0 Jeux de données trouvé(s)` and every detail page reads `Donnée non ouverte`. This is an
inventory of data that has not been opened, with a request workflow, not a data catalogue.

The reason changed on 2026-08-15. These tools were recorded as blocked (unreachable,
`http=000` on six probes), which implies they would exist if the host answered. They would
not: the content was measured on 2026-08-01 and it is three health datasets, none of them
open. Reachability is the second reason and it is real (HTTP 502 after five retries, twice,
on 2026-08-15, matching the ~10 consecutive 502s recorded in #34), but recording it first said
something untrue about the decision.

**Revisit when** `?status=open` returns a non-zero count, or the inventory passes roughly
fifty non-test entries. Both are one request to check, attempted weekly by
`registre_still_lists_nothing_open_and_almost_nothing_at_all` in `parked_live.rs`. Registre
answers about one week in five: a week it is down or failing is skipped, and any other answer
(a moved inventory, a failed pin) fails the check rather than passing in silence.

#### Administrative division lookup (MCP-06)

`get_administrative_divisions` was built 2026-08-17, after a refusal whose two stated reasons
were both false (#60). The subset is six datasets on a strict reading and eight
including the municipality directory and governorate-capital coordinates, not two; and it has
been read. It is the most complete reference data on the portal: 24 governorates, delegations,
imadas and municipalities, with coordinates for every governorate capital.

The hazard the sampling exposed shaped the tool rather than blocking it: the two primary
datasets disagree, 264 delegations against 274, differing in eight governorates and always in
the same direction. The tool returns both figures with the dataset that states each and never
picks one.

#### Road-safety lookup (MCP-06)

Re-measured 2026-08-17 across all 210 catalogue titles, matching
`{accident, securite routiere, police/garde de la circulation, infractions routieres, accidents routiers}`
accent-folded: 41 datasets, 29 of them naming 2013 or earlier, and 2015 is the newest year
any title names. A tool called `get_road_safety_statistics` would promise a national,
current lookup and deliver a decade-old fragment: the `listagriculturalcooperatives` mistake
with a different subject.

**Re-check trigger:** the newest year moving past 2016 means the ministry resumed publishing
and the tool should be built. Guarded weekly by
`the_road_safety_subset_is_still_an_archive_rather_than_a_feed` in `decisions_live.rs`.

### What the interior portal returns

| Tool | What it returns |
|---|---|
| `search_interior_datasets` | a searchable index of the portal's 210 datasets |
| `get_interior_dataset` | one dataset with its tables, under the portal's own column names. Nothing is normalised across datasets: 31 sampled datasets had 30 distinct sets of column names |
| `get_administrative_divisions` | the administrative hierarchy, joined from the four datasets that publish it |

Two habits of the portal need care:

| The portal | What the program does |
|---|---|
| Puts column names in `<th>` on some pages | it reads `<th>` and `<td>` in the header row. Two of the 210 pages need it, both of administrative divisions. No page puts a `<th>` inside `<tbody>` |
| Says "La version française n'est pas encore disponible. Veuillez consulter la version arabe." on 25 of the 210 French pages | 20 of them still offer a file. For the other five, whose Arabic page has a table of 6, 1, 1, 1 and 274 data rows, `get_interior_dataset` reads the Arabic page, says so in a caveat and names `/ar/catalog/…` in `source.url`. The column names come back in Arabic. The other 205 take no second request (#63). `the_documented_interior_census_and_its_arabic_row_counts_still_hold` re-derives the counts from the portal |

The portal is verified with the same pinned Sectigo intermediate as the `data.gov.tn` hosts, because it leaves out the same one.

## Platforms

Linux on x86_64 and on ARM is built, run and tested, and is what a release ships. Windows and
macOS are compiled only: no program has been run on either, and no test has run there.

| Platform | Compiled | Linked | Run | Tests | Shipped |
|---|---|---|---|---|---|
| Linux x86_64, `x86_64-unknown-linux-musl` | yes | yes | yes | the whole gate | archive and bundles |
| Linux ARM, `aarch64-unknown-linux-musl` | yes | yes | under `qemu-aarch64` only, never on ARM hardware | start-up, `initialize` and `tools/list` | archive |
| Windows x86_64, `x86_64-pc-windows-gnu` | yes, 2026-12-21 | yes, 2026-12-21 | no | none | nothing |
| macOS on Apple silicon, `aarch64-apple-darwin` | type-checked, 2026-12-21 | no: the linker needs Apple's SDK | no | none | nothing |

The Windows and macOS rows come from one run on 2026-12-21, on the Linux build machine, at
commit `a2a7bc5`:

- The Windows compile is the Windows leg of `scripts/ci-local.sh`:
  `RUSTFLAGS="-D warnings" cargo check --locked --target x86_64-pc-windows-gnu --workspace --all-targets`.
  It passed in 49 seconds with MinGW GCC 13. Until then the gate skipped that leg on this
  machine for want of the compiler.
- `cargo build --locked --release --target x86_64-pc-windows-gnu` built and linked the programs
  of that day. Each is a 64-bit console executable of 11,259,392 to 15,469,568 bytes.
- No Windows program was started. Wine 9.0 was installed to start them, and on this machine
  it aborts before it starts any program, its own command shell included.
- The macOS type-check is
  `cargo-zigbuild check --locked --target aarch64-apple-darwin --workspace --all-targets`
  with warnings denied and zig as the C compiler. It passed in 75 seconds.
- The macOS link fails: the linker cannot find the `Security` and `CoreFoundation`
  frameworks. They come with Apple's SDK, which is on a Mac.

Both compile checks were repeated on 2026-12-22 on the 1.2.0 tree. Version 1.2.0 changes how
a program reads its standard streams on Linux and leaves the other systems on the earlier
path, so the code now differs by system at that point. The Windows compile passed and so did
the macOS type-check, both run again after the last change to that code. Nothing was linked
or started for either system that day.

Whether Windows becomes a supported platform is the owner's decision
([OA-15](OWNER-ACTIONS.md#oa-15-decide-whether-windows-is-a-supported-platform)). The parser
worker's memory readers for Windows and macOS have never run
([OA-36](OWNER-ACTIONS.md#oa-36-run-the-parser-worker-tests-on-macos-and-windows)).

## Minimum supported Rust version

The minimum supported Rust version is 1.89, declared as `rust-version` in `Cargo.toml` and
checked in CI with `cargo +1.89 check`. The toolchain is named on the command because
`rust-toolchain.toml` cannot override it, and `ci_parity.rs` holds the two equal.

### Why it is 1.89

It was 1.88, set by `rmcp` 3.x, until 2026-12-07. RUSTSEC-2026-0628 was published that day: a
high-severity (7.5) denial of service in calamine's XLS, XLSB and ODS record parsers, where
crafted files cause panics and unbounded allocations. Those parsers read spreadsheets that
government portals serve, which is the untrusted input this project exists to read. The fix is
calamine 0.39, and calamine 0.39 requires Rust 1.89.

The alternative was an advisory ignore, which this repository does not use for
vulnerabilities. No release had been published at the time, so no user was building with 1.88.

### How the MSRV moves

It is raised when a security fix needs it, as here, and otherwise held: the resolver is
MSRV-aware, so `cargo update` picks versions that build on it. A raise is recorded in this
section and in `CHANGELOG.md`. Reverting this one would mean accepting the advisory instead;
it is among the decisions the owner can reverse
([`OWNER-ACTIONS.md`](OWNER-ACTIONS.md#decisions-already-taken-for-you)).

### What the MSRV holds back is watched

Holding the MSRV has a cost the resolver does not announce: a crate kept below a version that
needs a newer Rust may be kept below a security fix, and cargo-audit only sees a vulnerability
once it is in the advisory database. So the weekly Security scan has a job, *Held back by the
MSRV*, that runs `cargo update --dry-run --verbose`, lists every version it reports as needing
a newer Rust, and keeps one issue labelled `msrv-held-back` open while the list is not empty,
closing it when the list empties.

The job does not fail the scan: whether to raise the MSRV is a decision, made as above. On
2026-12-08 nothing was held back. `ci_parity.rs` fails if the job stops doing this (SEC-28).

## Parser dependencies

This section lists the crates that parse portal bytes and what is decided about each (#304).
The AI agent working on this repository decided it on 2026-12-19, under the owner's
delegation of 2026-12-13; the owner can reverse it. Floors are in
`tests/conformance/tests/security_floors.rs`.

| Crate | Locked | Line and reason |
|---|---|---|
| `quick-xml` | 0.42.0 | The INS client uses 0.42, the line `calamine` 0.41 uses, so the tree holds one XML parser ([note](#the-xml-parser-one-copy)) |
| `scraper` | 0.29.0 | Taken from 0.27; no source change was needed in the HTML crawlers, and their fixtures pass. |
| `lopdf` | 0.42.0 | Held. `pdf-extract` 0.12.1, the latest release, takes `lopdf ^0.42`, and a loaded document is handed to it, so 0.48 cannot be used here. |
| `pdf-extract` | 0.12.1 | The latest release. It ignores glyph widths written as ranges, so `crates/tn-tabular/src/pdf_widths.rs` rewrites them before a page is read. The test `pdf_extract_still_ignores_width_ranges` fails when a release reads them, and the module can go then (#615). |
| `weezl` | 0.1.12 | Held for the same reason: `pdf_guard` models the LZW decoder `lopdf` 0.42 runs, which is `weezl` 0.1. Taking 0.2 would add a second copy and model a decoder that is not the one running. Moves with `lopdf`. |
| `sha2` | 0.10.9 | Not a parser. A test of `tn-ckan-server` uses it to check the hash of the MCP Apps SDK file kept in `widget/`. Held on the 0.10 line, which `lopdf` 0.42 already brings, so the tree holds one copy of the digest crates; 0.11 would add six crates. Moves with `lopdf`. |

### The XML parser: one copy

The INS client moved from `quick-xml` 0.41 to 0.42, the line `calamine` 0.40 and 0.41 use, so the tree
holds one XML parser instead of two: `cargo tree -d` lists none, and a test fails if a second
copy returns. 0.42 hands names and attribute values as `str`, and character data without a
decoding error. The INS parsers were changed to match, and the INS fixtures, the offline calls
and a replay of the XML fuzz corpus pass.

### The PDF parser: pin

| Option | What it means |
|---|---|
| **Pin** (chosen) | stay on `lopdf` 0.42 and `pdf-extract` 0.12.1. PDF support and every parse guard are unchanged, because the guard constants are measured for `lopdf` 0.42 |
| Patch | fork `pdf-extract` onto a newer `lopdf`. The guard's constants (`crates/tn-tabular/src/pdf_guard.rs`) have to be measured again, and the fork maintained |
| Replace | another extractor. None of equal coverage is known, and the 419 PDF resources of the national catalogue would be at risk |

The pin is lower risk because a PDF is read in a worker process that is killed at its limits
([`parser-worker.md`](../05-architecture/parser-worker.md)). Reconsider if `pdf-extract` publishes a release on a newer
`lopdf`, or if an advisory without a fix lands on `lopdf` 0.42, `pdf-extract` 0.12.1 or `ttf-parser`.

`.github/dependabot.yml` ignores minor and major updates of `lopdf`, `weezl` and `sha2`, in the workspace entry and in the
`fuzz/` entry; patch releases still arrive (#438, #496). A test fails if the rule is removed. Remove it when the pin is
reconsidered.

### Coverage: floors beside the scan

| Option | For | Against |
|---|---|---|
| The weekly cargo-audit and cargo-deny scan | covers every crate, with no list to keep | needs the advisory database and a network, and a person when GitHub starts no job |
| Floors in a test | fail offline on every `cargo test` | cover only known advisories |

Both are kept: the scan, which `./scripts/ci-local.sh` runs where `cargo-deny` is installed, and one floor per parser crate at
the line above. No advisory is open against any of them. When the release scan gates publishing (#55), reconsider the floors.

## Verifying a build

Every release carries SHA-256 checksums:

```sh
sha256sum -c <archive>.sha256      # Linux
shasum -a 256 -c <archive>.sha256  # macOS
```

A release built by the GitHub Actions workflow also carries SLSA provenance and an SBOM
attestation, checked with `gh attestation verify <archive> --repo aymenbelarbi/tunisia-open-data-mcp`.
Every release so far was built on a maintainer's machine and has neither
([`RELEASE.md`](../04-ops-reference/RELEASE.md) says what each route produces).

The checksum proves the archive arrived intact. Provenance proves which workflow, from which
commit, produced it.

## Related documents

- [Tool reference](../04-ops-reference/TOOL-REFERENCE.md): what each tool takes and returns, and which fields the interface owns.
- [ADR-0011](../05-architecture/decisions/ADR-0011-contract-versioning-capability-surface-and-mcp-features.md): why the contract is versioned this way and what it leaves open.
- [Client verification log](../07-reference/CLIENT-VERIFICATION.md): the dated runs behind a client's status.
- [`OBSERVABILITY.md`](../04-ops-reference/OBSERVABILITY.md): the drift signals an alert rule should key on.
- [`OWNER-ACTIONS.md`](OWNER-ACTIONS.md): the decisions the owner can reverse.
