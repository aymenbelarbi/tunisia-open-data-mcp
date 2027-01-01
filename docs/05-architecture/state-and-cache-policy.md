# State and Cache Policy

This document says where state may live in the servers, who owns it, and what a caller is
told about the age of what it gets. It is for a contributor who changes `tn-cache` or a tool
that reads through it. [`docs/06-runbooks/cache-refresh.md`](../06-runbooks/cache-refresh.md)
says how to refresh each surface; this document says what the code guarantees.

![A read looks at the age of the cached value: fresh is served with no caveat, stale is served labelled with its age while a refresh runs, and a value that is too old or missing is refreshed. A complete refresh is published, a failed one reaches the caller as an error, and one that stops short is not published.](../assets/diagrams/cache-read.svg)

## Contents

1. [The servers are stateless; the caches are not](#1-the-mcp-servers-are-stateless-the-caches-are-not)
2. [Every stateful cache has exactly one owner](#2-every-stateful-cache-has-exactly-one-owner)
3. [A stale complete value may be served; a partial one never](#3-stale-is-a-state-partial-is-not-a-state)
4. [How long a value is fresh, and how much a cache holds](#4-ttls)
5. [Time is wall-clock, and injectable](#5-time-is-wall-clock-and-injectable)
6. [Durability is best-effort by design](#6-durability-is-best-effort-by-design)
7. [Cache keys are validated before use](#7-cache-keys-are-validated-not-trusted)
8. [What is not cached](#8-what-is-not-cached)
9. [Refresh triggers](#9-refresh-triggers)
10. [How long one refresh may take](#10-how-long-one-refresh-may-take)
11. [Failures that will repeat are remembered briefly](#11-failures-that-will-repeat-are-remembered-briefly)
12. [Single-flight: one refresh per key](#12-single-flight-one-refresh-per-key)

## 1. The MCP servers are stateless; the caches are not

The 2026-07-28 revision has a stateless core, and this family keeps to it. A server holds no
per-connection business state and no hidden continuation, and at that revision the second call
never depends on having reached the same process as the first.

A client of an earlier revision has a session over HTTP, which lives in one process
([ADR-0022](decisions/ADR-0022-sessions-for-earlier-revisions.md)). It holds what the protocol
needs, which are the calls in progress and the events a client may still fetch, and nothing a
tool reads.

Two rules follow.

- A tool call must be answerable on its own. Anything a follow-up call needs must be in the
  arguments, not in a session.
- Where a workflow needs continuity, the server mints an explicit handle with a documented
  expiry and requires it back. rmcp 3.x provides the mechanism: SEP-2322 multi-round-trip,
  `CallToolResponse::InputRequired`, and `requestState`. Nothing in this family needs it yet, so
  it is unused. The client echoes `requestState` back verbatim, so a stateless server that
  puts meaning in it must verify its integrity before trusting it, or keep the state on the
  server and use the field as an opaque handle.

Caches are the exception, and each has an owner.

## 2. Every stateful cache has exactly one owner

Two processes sharing a cache directory is a configuration error, and the code enforces it.
`tn_cache::Cache::open` takes an operating-system lock on `.owner.lock` (`File::try_lock`). A
second opener retries for about a second and then gets `CacheError::AlreadyOwned`. On Linux
and macOS the error names the process that holds the lock, read from the file. On Windows it
says only "another process": the holder's lock covers the file's bytes, and Windows refuses
other handles' reads of a locked range.

The directory must also be writable by the server user alone (#320, ADR-0009 decision 6).
Open refuses a directory that belongs to another user or that group or others can write to.
It skips an entry file that is not a regular file, belongs to another user, is writable by
others or is over 64 MiB, and an entry ages from the older of its stored time and its file's
modification time. `docs/04-ops-reference/DEPLOYMENT.md` describes each.

The kernel releases the lock when the process ends, however it ends, so a crash leaves
nothing to clear. The lock file is never deleted: deleting it would let two processes lock
two different files at the same path. A clean close empties it, so a file that still names a
process when the lock is taken was left by one that crashed. That takeover is logged at
`info`.

**Upgrading over a shared directory.** A binary from before 2026-12-08 marks ownership by
the file's existence and holds no operating-system lock. A new binary started beside a
running old one takes the directory over, logging it as a crash, and both write to it. Stop
every running server that uses a cache directory before you start the upgraded one. This
matters only during the upgrade: two binaries of the new kind refuse each other.

Each write stages to a file of its own, is synced, and is renamed over the entry; on Unix the
directory is synced after it. A staging file that an interrupted write left behind is deleted
when the directory is opened.

For deployment this means:

- One process per cache directory. Scaling horizontally means separate directories, not a
  shared one.
- `Cache` is `Clone`, and every clone is the same cache. Cloning is how a server shares one
  cache across tasks. Constructing a second `Cache` over the same directory is the error
  above.

## 3. Stale is a state. Partial is not a state.

A stale but complete cache may be served during a refresh. A partial one is never presented
as complete. Both halves are properties of the API:

| Rule | How it is enforced |
|---|---|
| Only complete values are published | `insert_complete` is the only publishing method. No method stores a partial value. |
| A short refresh does not destroy a good value | `record_incomplete(key, reason)` takes a reason and no value. It logs and counts, and the previous complete value stays. |
| Age cannot be skipped | `get` returns `Cached { value, freshness }`, so reading the data means seeing the freshness. |
| Nothing too old is served | A value past `ttl + max_stale` is not returned. `Freshness` has no `Expired` variant because there is no such value to describe. |

`Freshness::Stale` becomes `tn_mcp_common::Caveat::Stale`, which becomes a sentence in the
tool result. A stale answer is never presented as a current one.

### How an answer is dated

`Freshness::Fresh` holds how long ago the value was written, as `Stale` does.
`tn_mcp_common::CacheAge` carries that age and the stale flag to
`ResultEnvelope::from_cache`. The answer's `source.retrieved_at` is the time of the call minus
that age, so a value served from inside its window is dated when it was fetched, not when it
was read (#159). Only a stale value also carries the caveat; a fresh hit adds none, because
the true time says it.

`fetch` documents inherit the same time from the tool they call. The generic `search` tools
have no envelope: each hit's `retrieved_at` is that same time, so a search answered from a
cached Interior index reports when the index was fetched, in the field the other tools use
(#380). Two edge cases have a stated rule:

- A clock that moved backwards makes an entry look newer than it is. The subtraction
  saturates, the age is zero, and the answer is dated at the call, never in the future.
- An entry reloaded from the persistent INS cache after a restart keeps the time it was
  written, because the disk stores that time. It is dated from it, not from the restart.

The INS observation tools fetch their series on every call, so a fresh catalogue or
dimension read does not date them; a stale one still does, with its caveat. The recorded INS
catalogue (section 4) does not date them either: the answer keeps the time its values were
read and names the recording in a caveat.
`tests/conformance/tests/cache_freshness.rs` ages an entry with a controlled clock on the
interior, environment, INS and CKAN file read paths and checks the reported time.

### Source-terms ids

A cache can store the reuse-conditions register ids of the sources behind a value, for the
whole cache (`Cache::with_terms_refs`) or for one entry (`insert_complete_with_terms`).
`Cached::terms_refs` returns them on every read, a refreshed value included, and the disk
layer persists them. They are references to register entries, not a statement of permitted
use (#179). The result envelopes take the ids from the register by portal today, so a tool
does not yet read the stored ids.

## 4. TTLs

Two durations have different meanings:

- `ttl` is how long a value is fresh. Callers get it with no caveat.
- `max_stale` is a grace period measured from the end of the TTL. A value in this window is
  served only when a refresh has just failed, and only labelled stale.

Past `ttl + max_stale` the cache misses and the upstream error reaches the caller. The type
cannot express "serve stale forever".

The INS catalogue has one fallback outside the cache. `tn-ins-mcp` ships the catalogue it
recorded from the portal on 2026-08-02: 78 cubes with their dimensions and declared periods,
and no observation
([ADR-0017](decisions/ADR-0017-recorded-ins-catalogue.md)). With no catalogue in the
cache, the portal is asked first and given 20 seconds. The recording is used when that
request ends as `upstream_rejected` or `portal_unavailable`. The failure is remembered for 60
seconds, so the calls that follow answer at once. The answer says it is stale, how old it is
and that it comes from the recording. The recording is not a cache entry and is never
written to disk.

The table lives in `tn_cache::policy::presets` and mirrors the runbook. Every row has a
caller; a preset with none is deleted rather than kept for later (CODE-17):

| Surface | TTL | Grace | Why |
|---|---|---|---|
| Parsed tabular files | 24 h | 24 h | Parsing is the expensive step; the environment ministry publishes seven workbooks and the finance ministry six. A CKAN entry also holds the resource record's download URL and format, and ages with the file (ADR-0010). |
| Per-item reads of the climate, agridata and taxi fan-outs | 10 min | none | One cached, single-flighted DataStore read per station vocabulary, table schema and taxi line resource, so identical concurrent calls make one set of requests (#160). No grace: DataStore rows are live (ADR-0010), so a failed read is reported with its kind, never answered from an old value. |
| INS catalogue (78 cubes) | 24 h | 12 h | Metadata only. |
| HTML crawl indices | 12 h | 12 h | The interior catalogue (210 datasets, 21 pages in each language). The host is flaky. Also where each finance workbook is: its address is read from its page, because it changes with the budget law in its name. |
| Merged place listings (`find_*` tools, one per portal and collection) | 5 min | none | Following `next_offset` through a listing would otherwise repeat the whole read of every pinned resource on every page (#157). A chosen default, not measured (ADR-0010). Never served stale: a read that fails or stops short is not held, and the next call reads again. The answer carries the listing's age. |
| Downloaded PDF files (`read_pdf_resource`, by resource id) | 24 h | 24 h | The parsed-file window. Paging a document downloads it once; the text of the requested pages is extracted from the held file on each call. |
| INS observations | never | none | MCP-03 requires downtime to fail clearly rather than serve old statistics. No cache exists for them, and no continuation token is issued (ADR-0006 adds none in v1), so each page of a long answer is a fresh fetch and parse. Recorded as the reason in #157; a window with the age reported would hold old statistics through an outage, which MCP-03 forbids. |
| CKAN catalogue metadata and DataStore rows | never | none | Every discovery call and row query goes to the portal. The one exception is the merged place listing above, built from DataStore rows and held for five minutes. |

`CachePolicy::never()` is a policy, not an absence of one. Reads always miss and writes are
dropped, so a surface that must never be cached goes through the same code path as every
other and still behaves live.

### How much a cache may hold

Expiry alone does not bound memory: a burst of distinct reads inside one TTL is all fresh and
all resident. So every cache has an entry count, and every cache that is keyed on something a
caller chooses and holds large values has a byte budget as well.

| Cache | Entries | Bytes | Why the bytes |
|---|---|---|---|
| CKAN servers' parsed files (resource id) | 64 | 256 MiB | Tens of thousands of resource ids, and a table can hold five million cells. |
| Environment ministry's parsed workbooks | 256 | 256 MiB | Seven workbooks, but each parses to a full table. |
| Interior ministry's dataset pages (slug) | 256 | 256 MiB | 210 pages of 40 to 250 KB of HTML each, 10 to 20 MB if every one is cached; the budget is a ceiling, not a constraint. A page the portal refuses (its home page answered for an unknown slug) is detected inside the refresh and never stored, so a repeat request goes upstream again; the request still passes the client's rate limit, and no negative result is cached. |
| CKAN servers' downloaded PDF files (resource id) | 16 | 256 MiB | A report can run to hundreds of pages and tens of megabytes. |
| CKAN servers' place listings (portal and collection) | 16 | 32 MiB | The largest, the transport stops, is 10,902 rows and about a megabyte; there are five collections. |
| INS dimensions (cube and dimension) | 256 | 128 MiB | 78 cubes; the indicator tree is 2.3 MB on the wire. |
| Publications' parsed series and file addresses | 256 | none | Six of each, and the caller chooses from that closed list. The largest series is 27 rows of 63 columns. |
| Single-key caches: INS catalogue, crawl indices | 256 | none | One value each. |

A budgeted cache weighs each value as it is stored, with `TabularTable::approximate_bytes`,
`DimensionElements::approximate_bytes` or a page's length. The weighing runs on the blocking
pool, because weighing a table walks every cell. When the total passes the budget the oldest
entries go first, ordered by write time and then by insertion order, so the entry just
written is never the one dropped.

A value heavier than the whole budget is kept alone. Refusing it would make paging through a
large table download and parse the file again for every page, and the parser's ingest limits
already bound how large one value can be. The ceiling is therefore the larger of the budget
and the largest single value. Weights are estimates: they count what a value's strings and
vectors hold, not the allocator's overhead.

A cache stores each value once in an `Arc` and every hit hands out that `Arc`. `Cache<T>`
does not require `T: Clone`, so it cannot copy a value, and paging through a large
spreadsheet returns fifty rows without copying the table (CODE-15).

### Why these constants live in a shared crate

[`crate-boundaries.md`](crate-boundaries.md) says shared crates must not contain
portal-specific business rules, and these constants sit close to that line. They stay in
`presets`, labelled as the runbook's defaults and overridable per server. The alternative is
every server inventing its own answer to "how long is a catalog listing good for".

## 5. Time is wall-clock, and injectable

Freshness is computed from epoch seconds, not `Instant`, because an `Instant` is meaningless
across the restart the disk layer exists to survive.

A clock that moves backwards (an NTP step, a VM snapshot resume) makes entries look younger.
The failure direction is serving something stale slightly longer, never serving something
that was never written.

`SystemClock` returns 0 for a pre-epoch clock. A reading of 0 means the age of every entry is
unknown, so the freshness check serves nothing and the caller refetches: a broken clock
costs a request and never hands back data of unknown age (#286). Nothing is deleted while
the clock reads 0, because the entries are not old, the clock is wrong. A backwards step of
any other size still makes entries look younger, as above.

When a persisted cache is opened, the files of entries already too old to serve are deleted,
so they are not read and decoded again at every start (#286).

`ManualClock` is public API, not a test fixture. Testing a twelve-hour crawl TTL does not
take twelve hours, and a test should not shorten the TTL until it no longer covers the real
policy.

## 6. Durability is best-effort by design

A disk write that fails is logged and swallowed, and the in-memory value is still published.
The value was fetched successfully, and turning a degraded cache into a failed request is the
wrong trade.

Writes are atomic. A write is staged to a numbered file, `<key>.<n>.json.tmp`, and renamed, so
a reader sees the old complete entry or the new one, never a half-written index.

An entry that no longer decodes is skipped with a warning at load and does not fail the open.
A cache is a performance artifact: a schema change should cost one refetch, not a process
that will not start.

**A persisted entry carries a format version (#280).** Every file holds `format_version`
beside the stored time and the value. A file with another number is discarded at open,
counted (`other_version` in the "opened persisted cache" log line) and fetched again. So a
release that changes the stored type in a way that still decodes, such as a new field with a
default, cannot load old entries as the new shape. Raise `FORMAT_VERSION` in
`crates/tn-cache/src/entry.rs` with such a change. A file written before the field existed
has none and is read as version 1. A file over 64 MiB is skipped from its metadata, without
being read (see section 2).

The directory guards the files, not a checksum. ADR-0009 decided it: the cache directory is
private to the user running the server and refused otherwise, so an entry has no hash or MAC.
Anyone who can write that directory as that user can already change the server, so a checksum
would add nothing against them.

Writes and deletions of entry files go one at a time, and memory decides. A file is written
only if the entry it holds is still the one in memory, and an eviction deletes a file only if
the key has not been inserted again since. So two concurrent inserts of one key leave the
newer value on disk, and a re-inserted key's file survives the eviction that came before it.

## 7. Cache keys are validated, not trusted

Entry files are named after their key, verbatim and not hashed. Keys that differ only by
letter case would share one file on a case-insensitive filesystem, so an entry whose key has
an upper-case letter is kept in memory only and never written (#280). The persisted INS
catalogue key is lower-case, and a file with an upper-case name is ignored at open.

A hash would have to stay byte-stable across compiler and dependency upgrades for a persisted
cache to remain readable, and `DefaultHasher` explicitly does not promise that. Legible
filenames also make a cache directory inspectable during an incident.

The cost is that every safety property must be established up front. Keys go through
`tn_mcp_security::validate::cache_key` and arrive as a `SafeKey`, which `tn-cache` requires.
It rejects anything outside printable ASCII, which covers more than it looks:

- path separators, `..`, absolute paths and NUL;
- `U+202E RIGHT-TO-LEFT OVERRIDE`: `char::is_control` covers category Cc but not Cf, so a
  naive control-character check lets it through and a key reads one way while rendering
  another;
- composed versus decomposed Unicode, which macOS normalises, silently merging two distinct
  keys onto one file;
- Windows reserved device names (`con`, `nul`, `com1`…), refused on every platform so a cache
  cannot work on Linux and fail on Windows.

The ownership lock is `.owner.lock`, and keys may not begin with a dot, so no entry can
collide with it and no runtime check is needed.

### Cache keys name data

A key names the data a value holds, never the caller who asked for it (ADR-0008 decision 5).
Everything cached is public portal data and one process serves one operator, and a key with a
caller in it would split one value into one copy per caller. Every place a key is built was
reviewed on 2026-12-19 (#368). Each is data identity, and none takes anything from the
request's transport, token or client:

| Key | Names |
|---|---|
| `interieur-index`, `interieur-index-ar` | The Interior ministry's dataset index, by locale |
| `interieur-{locale}-{slug}` | One dataset page: the locale and the portal's own slug (without the locale the Arabic page overwrote the French one) |
| `env-{agency}`, `env-{agency}-sheet-{sheet}` | One agency's workbook, or one sheet of it |
| `env-workbooks` | The list of published workbooks |
| `publication-file-{publication}` | Where one publication's file is |
| `publication-list-{list}-{number}-{edition}` | One page of a publisher's list of documents: a hash of the list's address, its number, and after the first page a hash of the files the first page held |
| `publication-page-{address}` | The address of the file that the page of an older month links: a hash of the page's address |
| `publication-bank-{table}-{from}-{to}` | One table of the central bank for a period: the publication and two days |
| `publication-notices-{publication}-{question}` | One window of a list of notices: the publication, and a hash of the words, days and window |
| `publication-award-{award}` | The page of one award |
| `publication-trade-names` | The institute's names of products and countries |
| `publication-trade-{year}` | One year of the institute's trade file |
| `publication-partner-trade-{publication}-{question}` | One answer of Eurostat or UN Comtrade: the publication, and a hash of the address asked |
| `publication-{publication}-{address}` | One parsed file: the publication, and a hash of the file's address, and for a daily report of its day too |
| `publication-text-{publication}-{address}` | The text of one document: the publication, and a hash of the file's address |
| `ins-catalogue` | The INS catalogue |
| `ins-dim-{cube}-{dimension}` | One dimension of one cube |
| `tabular-{portal}-{resource}`, `tabular-{portal}-{resource}-sheet-{sheet}` | One parsed file, or one sheet of it, of one portal |
| `pdf-{portal}-{resource}` | One downloaded PDF of one portal |
| `places-{portal}-{collection}` | One place collection of one portal |
| `fanout-{portal}-{kind}-{resource}` | One per-resource read of one portal |

The values in a key come from the portal's own identifiers or from arguments that choose which
data is read (a slug, a resource id, a sheet name). Two callers asking for the same data
share one entry, which is the point of the cache.

`tests/conformance/tests/cache_keys.rs` holds the rule with three checks: a ledger of every
key in the code (a new key without a row fails), a word list that fails a key built from a
field named for a token, session, user or client address, and a check that this table lists
every key. A value that depends on the caller needs its own decision and a cross-caller test
before it is cached. Reconsider the rule if the server ever serves more than one operator
from one process, which ADR-0008 prohibits.

## 8. What is not cached

- INS observations (section 4).
- CKAN catalogue metadata. Every `search_tunisian_open_data`, `get_dataset_metadata` and
  `query_tabular_dataset` call reaches the portal. A file a CKAN resource points at is cached
  once parsed (the parsed-files row in section 4), together with the resource record that
  located it. `read_tabular_resource` asks the cache first, so a fresh entry needs no
  `resource_show` and paging a file costs no metadata call. The entry is keyed on the portal
  id, the resource id and the sheet (`tabular-<portal>-<resource>`), and ages with the file:
  a re-pointed file can be served for up to the 24 h plus 24 h stated maximum age, and the
  answer says how old it is. A refresh calls `resource_show` again and downloads from the
  record's current URL; if that fails inside the grace, the cached file is served labelled
  stale. Discovery tools keep reading the portal live. A PDF is held as a file (the PDF row),
  and the `find_*` listings are the one built answer held, for five minutes.
- DataStore rows, except the per-item reads of three fan-outs. `list_climate_stations`, the
  agridata table finders and `find_taxi_lines` read one resource per item. Those reads
  (station vocabularies, table schemas, taxi line pages) are cached for 10 minutes with
  single-flight. They run at most 4 at a time per call (`FAN_OUT_CONCURRENCY`, provisional
  until the budget decision #144 sets a measured number) and share a 20-second budget per
  call (`FAN_OUT_BUDGET`). A call returns what answered and names every read that did not,
  with its failure kind, in the result's caveat. The agridata inspection stops reading
  schemas once `limit` tables are collected. Row queries and observation reads are live.
- Anything partial. There is no API for it.
- Resource maps (`crates/tn-ckan-server/resources/openculture.toml` and `transport.toml`).
  They are committed to git and compiled in, not fetched. Nothing checks them at startup: a
  tool compares a mapped resource with the portal when it is called, and the check that every
  mapped resource still resolves is a live test ([`startup.md`](../06-runbooks/startup.md)).
- Secrets. This family reads public data and holds no credentials. If a deployment adds
  authentication at the MCP edge, those credentials stay out of the cache and out of logs
  (`tn_mcp_security::Redacted`).

## 9. Refresh triggers

A cache entry is refreshed in exactly one way: it expires, and the next call that needs it
refreshes it. If that refresh fails, a stale complete value still inside its grace period is
served, labelled stale with its age (section 3). A value past `ttl + max_stale` is not served
(ADR-0010, #187).

There is no operator refresh command and no drift-triggered invalidation.
`Cache::invalidate` exists, but its one caller outside `tn-cache`
(`crates/tn-ckan-server/src/places.rs`) only drops a places listing that came back
incomplete, so the next call reads again. Neither an operator nor a drift signal reaches it.
To force a refresh, an operator restarts the server (memory caches start empty) or, for INS,
stops it and deletes the `TN_INS_CACHE_DIR` directory.

A drift signal tells an operator that a cache may describe a world that no longer exists. It
is report
only: it does not touch any entry. The signals are:

- a mapped `resource_id` that no longer resolves;
- a resource that stops being `datastore_active`;
- a scraper whose selectors match zero elements;
- a rising count of discarded partial refreshes: `Cache::incomplete_records()` for one cache
  and `cache_incomplete_refreshes` in the process counters, which `/readyz` reports.

A refresh that finds fewer items than expected is discarded and the previous value is kept.

## 10. How long one refresh may take

A refresh makes upstream requests through `tn-http`. One request, retries and waits included,
has an overall time budget of 270 seconds (`tn_http::TOTAL_BUDGET`, ADR-0012). Twice that,
540 seconds, fits inside the 600-second tool deadline with 60 seconds left for parsing. A
portal that never answers therefore ends a refresh with a retryable portal-unavailable error
in at most 270 seconds, not after every attempt at its full timeout. The budget is the same
for every host, the one with its own attempt count included.

On top of that budget `Cache::get_or_refresh` has three bounds (#151, ADR-0010, ADR-0012):

| Situation | Behaviour | Value |
|---|---|---|
| The caller holds an expired value still inside its grace period | It waits for the one refresh at most `STALE_REFRESH_DEADLINE`, then is handed the value labelled stale with its age (`Freshness::Stale`, counted by `stale_served`). The refresh is not stopped: it continues under the 270-second budget and fills the cache for the next caller. A caller that finds a refresh already running waits for the key's lock under the same deadline, so one refresh serves them all and no second one starts. | 20 seconds |
| The caller has no usable value | It waits for the refresh itself, which the 270-second budget bounds. | none of its own |
| Every caller was cancelled (a client went away, a dispatch deadline passed) | The refresh is stopped after `ABANDONED_REFRESH_BOUND`, so it stops holding the key's lock; a caller that arrives within the bound keeps it alive and is answered by it. A caller answered at its deadline is not a cancellation: that refresh finishes. | 20 seconds |

The maximum ages in the section 4 table hold: a value past `ttl + max_stale` is never served.
The value is read again at the deadline, and one that has aged out of its grace while the
caller waited is not handed over: that caller goes on waiting for the refresh. Grace is served
while a refresh is still running, and also after one has failed.

A refreshed value is published to memory first and written to disk afterwards, off the
callers' path. The entry is serialised on the blocking pool and the write runs as a task of
its own, so a slow disk does not delay the answer. A crash before the write finishes loses
that last write, which the cache already tolerates because it reloads what it finds.

## 11. Failures that will repeat are remembered briefly

A file read can fail in a way that describes the file, not the portal's health. It then fails
the same way on every call, and each call would pay for a full download (up to the response
size cap) and could launch another parse that holds one of the two process-wide parse slots.
`Cache::get_or_refresh_remembering` keeps such a failure beside the cache's entries for a
short window (#167). `CachePolicy::with_failures_remembered_for` sets the window, and the
parsed-file preset sets `presets::REMEMBERED_FAILURE_WINDOW`, 60 seconds. The window is
provisional: nobody has measured how often portals fix a file, and a longer window would hide
a file the portal has just fixed until it ends.

| Remembered (the same call returns the same classified failure, with no download or parse) | Not remembered (the next call asks the portal again) |
|---|---|
| `budget_exceeded` that is not marked retryable: a response over the size limit, a parse over its budget (`took longer than N s and was abandoned`) | `budget_exceeded` marked retryable: no parsing slot came free, or every slot is held by an abandoned parse |
| `unsupported_resource`: a format nothing reads, a parser that failed on the file | `portal_unavailable`, `upstream_rejected`, `not_found`, and every other kind |

The window applies to the two CKAN file caches, parsed tabular files and downloaded PDFs
(`tn_ckan_server::rows`). A value that is cached, fresh or stale, is served as before. The
remembered failure is read only when a refresh would otherwise start, before the key's lock
is taken, and after the window the next call refreshes.

Remembered failures count against the same entry bound as values: expired ones go first,
then the oldest, and when the values alone fill the bound nothing is remembered, so the map
cannot grow with the keys callers choose. They are held in memory only, and `invalidate`
clears one.

A parse that passes its deadline cannot be stopped and keeps its slot until it ends, and
remembering the failure keeps the next call from starting another. That holds for the parsers
that run in-process. Legacy XLS and PDF run in a worker process that is killed at its limit
(`took longer than N s and its worker process was stopped`, or `used N MiB of memory ...`).
That is the same non-retryable `budget_exceeded`, remembered the same way
([`parser-worker.md`](parser-worker.md)).

## 12. Single-flight: one refresh per key

Rule: every upstream read that concurrent identical calls can reach goes through
`Cache::get_or_refresh` (or `get_or_refresh_remembering`), so that at most one refresh runs
per key at a time. This covers a new cache site and every fan-out tool: a tool that reads one
item per station, table or line makes one cached, single-flighted read per item (the fan-out
row in section 4), never an unshared request per call. A read that bypasses the cache is
allowed only where section 8 says the data is not cached, and the conformance guard
`tests/conformance/tests/one_implementation.rs` fails a tool that uses the lower-level
primitive instead.

Callers that arrive while a refresh for the key is running wait for its lock and then read
the value it published. They do not start a refresh of their own. A failure is shared the
same way: the waiters receive the one refresh's failure and no second upstream attempt is made
on their behalf. The next call after the failure may refresh again, or, for a remembered
failure, section 11 applies. The tests that show it are
`concurrent_misses_collapse_into_one_upstream_refresh` and
`concurrent_failures_collapse_into_one_upstream_attempt` in `crates/tn-cache/tests/cache.rs`.
