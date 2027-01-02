# State and Cache Policy

Where state may live in the servers, who owns it, and what a caller is told about the age of what it
gets. For a contributor who changes `tn-cache` or a tool that reads through it.
[`docs/06-runbooks/cache-refresh.md`](../06-runbooks/cache-refresh.md) says how to refresh each cache.

![A state machine. A value is absent until a complete read stores it, and is then fresh. When its time to live ends it is stale: a caller gets it only if the refresh fails or takes over 20 seconds, and it is then marked with its age. A complete refresh makes it fresh again. Past the grace period it is absent.](../assets/diagrams/cache-entry-states.svg)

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

| Where state could hide | What holds |
|---|---|
| A connection at `2026-07-28` | nothing: a second call never depends on reaching the same process |
| A session of an earlier revision, over HTTP ([ADR-0022](decisions/ADR-0022-sessions-for-earlier-revisions.md)) | what the protocol needs: the calls in progress and the events a client may still fetch. Nothing a tool reads |
| A cache | values read from portals. Each cache has an owner |

Two rules follow:

| Rule | In practice |
|---|---|
| A tool call can be answered on its own | what a follow-up needs is in its arguments, never in a session |
| Where a workflow needs to continue, the server gives a named handle that expires, and asks for it back | nothing needs it yet. rmcp 3.x offers it (SEP-2322, `CallToolResponse::InputRequired`, `requestState`). The client sends `requestState` back as it was, so a server that puts meaning in it must check that it was not changed |

## 2. Every stateful cache has exactly one owner

Two processes on one cache directory is a configuration error, and the code stops it:

| Situation | What happens |
|---|---|
| A server opens the directory | `tn_cache::Cache::open` takes a lock of the operating system on `.owner.lock` (`File::try_lock`) |
| A second server tries | it tries for about a second, then gets `CacheError::AlreadyOwned`. On Linux and macOS the error names the process that holds the lock; on Windows it says "another process" |
| The process ends, in any way | the kernel gives the lock back, so a crash leaves nothing to clear |
| A lock file still names a process | that process crashed. The takeover is logged at `info`. The file is never deleted: two processes could then lock two files at one path |
| The directory belongs to another user, or others can write to it | it is refused (#320, ADR-0009 decision 6) |
| An entry is not a regular file, belongs to another user, can be written by others, or is over 64 MiB | it is skipped. An entry's age is counted from the older of its stored time and its file's time ([details](../04-ops-reference/DEPLOYMENT.md#the-cache-directory-is-checked)) |

A write goes to a file of its own, is synced, and is renamed over the entry. On Unix the directory is synced
after it. What an interrupted write left is deleted when the directory is opened.

| For a deployment | |
|---|---|
| Several instances | need several directories, never a shared one |
| Several tasks in one server | share one cache: `Cache` is `Clone`, and every clone is the same cache. A second `Cache` on the same directory is the error above |
| An upgrade from a program older than 2026-12-08 | stop every server that uses the directory first. The old one marks ownership by the file alone, so a new one would take it for a crash, and both would write |

## 3. Stale is a state. Partial is not a state.

A complete value may be served when it is old, with its age. A partial one is never shown as complete:

![A read looks at the age of the cached value. Inside its ttl the value is fresh and is served with no caveat, dated when it was fetched. Past the ttl but inside the grace period it is stale: it is served labelled stale with its age when a refresh has failed or is still running. Past the ttl plus the grace period, or when no value exists, the cache has nothing to return and a refresh runs. A complete refresh is published and served. A failed refresh reaches the caller as the upstream error. A refresh that stops short is not published and the previous complete value stays.](../assets/diagrams/cache-read.svg)

| Rule | How it is enforced |
|---|---|
| Only complete values are published | `insert_complete` is the only publishing method. No method stores a partial value |
| A refresh that stops short does not destroy a good value | `record_incomplete(key, reason)` takes a reason and no value. It logs and counts, and the complete value stays |
| Age cannot be skipped | `get` returns `Cached { value, freshness }`: whoever reads the data sees its age |
| Nothing too old is served | a value past `ttl + max_stale` is not returned. `Freshness` has no `Expired`, because there is no such value to describe |

`Freshness::Stale` becomes `tn_mcp_common::Caveat::Stale`, and that a sentence in the answer.

### How an answer is dated

An answer's `source.retrieved_at` is the time the value was fetched, not the time it was read from the
cache (#159). `tn_mcp_common::CacheAge` carries the age to `ResultEnvelope::from_cache`.

| Case | How it is dated |
|---|---|
| A fresh value | when it was fetched, without a caveat: the true time says it |
| A stale value | the same, with the caveat |
| A document from `fetch`, a hit of `search` | the same time, in `retrieved_at` (#380) |
| A clock that moved backwards | at the call, never in the future |
| An entry of the INS cache after a restart | when it was written, as stored on disk |
| INS observations | at the call: they are fetched every time. Only a stale catalogue or dimension changes that, with its caveat |
| The INS catalogue recorded in the program | the observations keep the time they were read, and a caveat names the recording |

`tests/conformance/tests/cache_freshness.rs` ages an entry with a controlled clock and checks the reported
time.

### Source-terms ids

A cache can hold, for the whole of it or for one entry, the ids of the reuse conditions behind a value
(`Cache::with_terms_refs`, `insert_complete_with_terms`). `Cached::terms_refs` returns them on every read, and
the disk keeps them. They point to register entries and do not say what is allowed (#179). Today a result takes
its ids from the register by portal, so no tool reads the stored ones.

## 4. TTLs

| Duration | Means | A caller gets |
|---|---|---|
| `ttl` | the value is fresh | the value, without a caveat |
| `max_stale`, from the end of the TTL | the value may stand in when a refresh has just failed | the value, labelled stale with its age |
| past both | the value is gone | the error of the portal |

**One fallback lies outside the cache.** `tn-ins-mcp` ships the INS catalogue recorded on 2026-08-02: 78 cubes
with their dimensions and periods, and no observation
([ADR-0017](decisions/ADR-0017-recorded-ins-catalogue.md)).

| Step | |
|---|---|
| No catalogue in the cache | the portal is asked, for 20 seconds |
| It ends as `upstream_rejected` or `portal_unavailable` | the recording answers, and says that it is stale, how old it is and where it comes from |
| The next 60 seconds | the recording answers at once |
| On disk | nothing: the recording is not a cache entry |

**Recorded geographic data lies outside the cache too.** The list of administrative units and the outlines of delegations
are compiled into the programs that answer from them, each with its edition and its checksum
([ADR-0032](decisions/ADR-0032-recorded-geographic-data.md)). They do not expire and are not refreshed at run time: a new
edition comes with a release ([`geo-data.md`](../06-runbooks/geo-data.md)). An answer names the edition and never calls
it live.

**Five layers of places have a dated copy** in the program: schools, hill lakes, rainfall stations, cultural centres and
libraries. Their portals answer inside Tunisia and hardly ever from abroad
([ADR-0037](decisions/ADR-0037-what-may-be-read-and-what-reachable-means.md)).

| Step | |
|---|---|
| The layer is not in the cache | the portal is asked, for 15 seconds |
| It does not answer | the copy answers. The answer says so and carries the date of the copy |
| The next 10 minutes | the copy answers at once |
| The portal answers | its file is used and kept like any other layer |

The values below live in `tn_cache::policy::presets`. Each has a caller (CODE-17):

| Surface | TTL | Grace | Why |
|---|---|---|---|
| Parsed tabular files | 24 h | 24 h | Parsing is the expensive step; the environment ministry publishes seven workbooks and the finance ministry six. A CKAN entry also holds the resource record's download URL and format, and ages with the file (ADR-0010). |
| Per-item reads of the climate, agridata and taxi fan-outs | 10 min | none | One cached, single-flighted DataStore read per station vocabulary, table schema and taxi line resource, so identical concurrent calls make one set of requests (#160). No grace: DataStore rows are live (ADR-0010), so a failed read is reported with its kind, never answered from an old value. |
| INS catalogue (78 cubes) | 24 h | 12 h | Metadata only. |
| HTML crawl indices | 12 h | 12 h | The interior catalogue (210 datasets, 21 pages in each language). The host is flaky. Also where each finance workbook is: its address is read from its page, because it changes with the budget law in its name. |
| Merged place listings (`find_*` tools, one per portal and collection) | 5 min | none | Following `next_offset` through a listing would otherwise repeat the whole read of every pinned resource on every page (#157). A chosen default, not measured (ADR-0010). Never served stale: a read that fails or stops short is not held, and the next call reads again. The answer carries the listing's age. |
| Layers of places (`find_geographic_features`, `get_geographic_evidence`) that change slowly: schools, streets, permits, sea zones | 24 h | 24 h | The whole layer is read, so its publisher never learns which place was asked about ([ADR-0030](decisions/ADR-0030-geographic-questions.md)). Ten questions cost one request. |
| Layers of events: earthquakes and burnt areas | 1 h | 24 h | Their publishers add to them through the day. |
| Parts of grid files (`read_grid_values`, `get_geographic_evidence`) | 24 h | 24 h | A header and a block answer every question about the cells near it. All parts of one file must carry the same mark of edition; when one differs, they are dropped and read again. The two services that answer for a point are asked each time. |
| Downloaded PDF files (`read_pdf_resource`, by resource id) | 24 h | 24 h | The parsed-file window. Paging a document downloads it once; the text of the requested pages is extracted from the held file on each call. |
| INS observations | never | none | MCP-03 requires downtime to fail clearly rather than serve old statistics. No cache exists for them, and no continuation token is issued (ADR-0006 adds none in v1), so each page of a long answer is a fresh fetch and parse. Recorded as the reason in #157; a window with the age reported would hold old statistics through an outage, which MCP-03 forbids. |
| CKAN catalogue metadata and DataStore rows | never | none | Every discovery call and row query goes to the portal. The one exception is the merged place listing above, built from DataStore rows and held for five minutes. |

`CachePolicy::never()` is a policy too: reads always miss and writes are dropped, so what must never be cached
goes through the same code as everything else.

### How much a cache may hold

Every cache has a limit on its entries. One that holds large values under a key a caller chooses also has a
limit in bytes: many different reads inside one TTL would all be fresh, and all in memory.

| Cache | Entries | Bytes | Why the bytes |
|---|---|---|---|
| CKAN servers' parsed files (resource id) | 64 | 256 MiB | Tens of thousands of resource ids, and a table can hold five million cells. |
| Environment ministry's parsed workbooks | 256 | 256 MiB | Seven workbooks, but each parses to a full table. |
| Interior ministry's dataset pages (slug) | 256 | 256 MiB | 210 pages of 40 to 250 KB of HTML each, 10 to 20 MB if every one is cached; the budget is a ceiling, not a constraint. A page the portal refuses (its home page answered for an unknown slug) is detected inside the refresh and never stored, so a repeat request goes upstream again; the request still passes the client's rate limit, and no negative result is cached. |
| CKAN servers' downloaded PDF files (resource id) | 16 | 256 MiB | A report can run to hundreds of pages and tens of megabytes. |
| CKAN servers' place listings (portal and collection) | 16 | 32 MiB | The largest, the transport stops, is 10,902 rows and about a megabyte; there are five collections. |
| Parts of grid files (layer, file, first byte) | 256 | 256 MiB | A caller can name any point of the country, and a block can be 4 MiB. |
| INS dimensions (cube and dimension) | 256 | 128 MiB | 78 cubes; the indicator tree is 2.3 MB on the wire. |
| Publications' parsed series and file addresses | 256 | none | Six of each, and the caller chooses from that closed list. The largest series is 27 rows of 63 columns. |
| Single-key caches: INS catalogue, crawl indices | 256 | none | One value each. |

| Question | Answer |
|---|---|
| How is a value weighed? | as it is stored, by `TabularTable::approximate_bytes`, `DimensionElements::approximate_bytes` or a page's length, away from the async workers. It is an estimate of what strings and vectors hold |
| What goes when the budget is passed? | the oldest entries by write time, never the one just written |
| What of a value heavier than the whole budget? | it is kept alone. Refusing it would download and parse the file again for each page of it, and the parser already limits one value |
| Is a value copied for each reader? | no. It is stored once in an `Arc`, and `Cache<T>` does not ask for `T: Clone`, so it cannot copy (CODE-15) |

### Why these constants live in a shared crate

[`crate-boundaries.md`](crate-boundaries.md) keeps portal rules out of shared crates, and these constants sit
near that line. They stay in `presets`, where a server can override them. Otherwise each server would invent
its own answer to "how long is a list of datasets good for".

## 5. Time is wall-clock, and injectable

| Case | What happens |
|---|---|
| Normal | age is counted from epoch seconds, not `Instant`, which means nothing after a restart |
| The clock steps back (NTP, a resumed machine) | entries look younger. At worst something stale is served a little longer |
| The clock reads 0 (before the epoch) | every age is unknown, so nothing is served and the caller asks the portal. Nothing is deleted: the clock is wrong, not the entries (#286) |
| A stored cache is opened | files of entries already too old are deleted (#286) |
| In a test | `ManualClock` is public, so a twelve-hour TTL is tested in no time and without shortening it |

## 6. Durability is best-effort by design

| Event | What happens | Why |
|---|---|---|
| A write to disk fails | it is logged, and the value in memory is still served | the value was fetched; a poorer cache should not become a failed request |
| A write is interrupted | a reader sees the old entry or the new one. It is staged as `<key>.<n>.json.tmp` and renamed | |
| An entry no longer decodes | it is skipped with a warning | a change of the stored type should cost one fetch, not a program that will not start |
| An entry has another `format_version` (#280) | it is discarded, counted as `other_version` and fetched again. One without the field is version 1. Version 2, of 2027-01-02, keeps beside the value by which way it came and which sites were read without encryption | a new field with a default would otherwise load old entries as the new shape. Raise `FORMAT_VERSION` in `crates/tn-cache/src/entry.rs` with such a change |
| Two inserts of one key at once | the newer stays on disk: files are written one at a time, and only if memory still holds that entry | |
| A key evicted and inserted again | its file survives | |
| Someone changes a file | nothing detects it. The directory is private, and whoever can write there as the server's user can change the server too, so a checksum would add nothing (ADR-0009) | |

## 7. Cache keys are validated, not trusted

An entry's file is named after its key, as it is. A hash would have to stay the same across compilers and
dependencies, which `DefaultHasher` does not promise, and a readable name helps during an incident. So keys are
checked first: `tn_mcp_security::validate::cache_key` makes a `SafeKey`, and `tn-cache` takes nothing else.

| Refused, or kept in memory only | Why |
|---|---|
| anything outside printable ASCII | see the next three |
| path separators, `..`, absolute paths, NUL | they could leave the directory |
| `U+202E` and its kind | a key would read one way and mean another. `char::is_control` does not catch them |
| composed or decomposed Unicode | macOS would put two keys in one file |
| Windows device names (`con`, `nul`, `com1`…) | refused everywhere, so that a cache does not work on Linux and fail on Windows |
| a key that starts with a dot | the lock is `.owner.lock` |
| an upper-case letter: kept in memory, never written (#280) | two keys that differ by case would share a file on some systems |

### Cache keys name data

A key names the data, never the caller (ADR-0008 decision 5): what is cached is public, one process serves one
operator, and a caller in the key would make one copy for each. No key takes anything from the transport, the
token or the client (#368):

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
| `geo-{layer}` | One layer of places, whole. Never the point or the words of a question |
| `geo-grid-{layer}-{folder}-{file}-{first byte}` | Some bytes of one grid file. The name of a file says which square of the publisher's map it is, 10 to 1,000 km wide. The point is not in the key |
| `fanout-{portal}-{kind}-{resource}` | One per-resource read of one portal |

`tests/conformance/tests/cache_keys.rs` holds the rule:

It fails when:

- a key in the code has no row in its list, or in this table
- a key is built from a field named for a token, a session, a user or a client address

A value that depends on the caller needs its own decision, and a test with two callers, before it is cached.

## 8. What is not cached

| Not cached | What happens instead |
|---|---|
| INS observations | every page is a new read (section 4) |
| CKAN metadata | `search_tunisian_open_data`, `get_dataset_metadata` and `query_tabular_dataset` ask the portal each time, but for the list of the culture catalogue, below |
| DataStore rows | asked each time, except the reads below |
| Anything partial | there is no way to store it |
| Resource maps (`crates/tn-ckan-server/resources/openculture.toml`, `transport.toml`) | they are in git and compiled in. A tool compares a mapped resource with the portal when it is called, and a live test checks them all ([`startup.md`](../06-runbooks/startup.md)) |
| Secrets | the programs hold none for the sources. Credentials at the edge stay out of the cache and the logs (`tn_mcp_security::Redacted`) |

What a CKAN server does keep:

| Kept | Rule |
|---|---|
| A parsed file, with the record that located it | under `tabular-<portal>-<resource>`. `read_tabular_resource` asks the cache first, so a page of a fresh file costs no request. If the portal points the resource at another file, the old one can be served for the 24 hours plus 24 stated above, with its age. A refresh asks `resource_show` again |
| A PDF | as a file |
| The list of the culture catalogue | in memory, from the copy the program is published with (`crates/tn-ckan-client/recorded/openculture.json`). After an hour the next question reads one page of the portal's list, and the others when that page does not show that the rest is unchanged. An answer carries the day the list was last right ([ADR-0040](decisions/ADR-0040-a-catalogue-read-by-its-open-pages.md)) |
| A listing of the `find_*` tools | for five minutes |
| The per-item reads of `list_climate_stations`, the agridata table finders and `find_taxi_lines` | for ten minutes. At most 4 run at once for one call (`FAN_OUT_CONCURRENCY`, provisional, #144), and they share 20 seconds (`FAN_OUT_BUDGET`). The answer holds what came and names every read that did not. The agridata search stops once it has `limit` tables |

## 9. Refresh triggers

One thing refreshes an entry: it expires, and the next call needs it. There is no operator refresh command
and no drift-triggered invalidation.

| You might expect | There is none, because |
|---|---|
| a command that refreshes | restart the server instead (memory starts empty). For INS, stop it and delete the `TN_INS_CACHE_DIR` directory |
| a refresh when a portal changes | the signs below are for an operator to read |
| `Cache::invalidate` for operators | it has two callers. `crates/tn-ckan-server/src/places.rs` drops a listing that came back incomplete, and `crates/tn-geo-server/src/grids/store.rs` drops the parts of a grid file that was replaced |

These signs say that a cache may describe a world that no longer exists. They are report
only: none touches an entry.

| Sign | |
|---|---|
| A mapped `resource_id` no longer resolves | |
| A resource is no longer `datastore_active` | |
| A reader of pages finds nothing where it looks | |
| The count of discarded refreshes rises | `Cache::incomplete_records()` for one cache, `cache_incomplete_refreshes` in `/readyz` |

A refresh that finds fewer items than expected is discarded, and the old value stays.

## 10. How long one refresh may take

One request to a portal, with its retries and waits, has 270 seconds (`tn_http::TOTAL_BUDGET`, ADR-0012), for
every host. Two of them fit in the 600 seconds of a tool call, with 60 left for parsing. A portal that never
answers therefore ends a refresh in at most 270 seconds, with an error that says to try again.

`Cache::get_or_refresh` adds three bounds (#151, ADR-0010):

| Situation | Behaviour | Value |
|---|---|---|
| The caller holds an expired value still inside its grace period | It waits for the one refresh at most `STALE_REFRESH_DEADLINE`, then is handed the value labelled stale with its age (`Freshness::Stale`, counted by `stale_served`). The refresh is not stopped: it continues under the 270-second budget and fills the cache for the next caller. A caller that finds a refresh already running waits for the key's lock under the same deadline, so one refresh serves them all and no second one starts. | 20 seconds |
| The caller has no usable value | It waits for the refresh itself, which the 270-second budget bounds. | none of its own |
| Every caller was cancelled (a client went away, a dispatch deadline passed) | The refresh is stopped after `ABANDONED_REFRESH_BOUND`, so it stops holding the key's lock; a caller that arrives within the bound keeps it alive and is answered by it. A caller answered at its deadline is not a cancellation: that refresh finishes. | 20 seconds |

A value past `ttl + max_stale` is never served. It is looked at again at the deadline: if its grace ended while
the caller waited, that caller goes on waiting.

A new value goes to memory first and to disk afterwards, by a task of its own, so a slow disk does not delay an
answer. A crash in between loses that one write.

## 11. Failures that will repeat are remembered briefly

Some failures describe the file and not the portal. They would repeat on every call, each with a full download
and a parse that holds one of two places. `Cache::get_or_refresh_remembering` keeps such a failure for 60
seconds (`presets::REMEMBERED_FAILURE_WINDOW`, #167). The time is provisional: nobody has measured how often
portals correct a file.

| Remembered (the same call returns the same classified failure, with no download or parse) | Not remembered (the next call asks the portal again) |
|---|---|
| `budget_exceeded` that is not marked retryable: a response over the size limit, a parse over its budget (`took longer than N s and was abandoned`) | `budget_exceeded` marked retryable: no parsing slot came free, or every slot is held by an abandoned parse |
| `unsupported_resource`: a format nothing reads, a parser that failed on the file | `portal_unavailable`, `upstream_rejected`, `not_found`, and every other kind |

| Point | Rule |
|---|---|
| Where | the two CKAN file caches: parsed tables and PDFs (`tn_ckan_server::rows`) |
| A value that is cached | is served as before. A remembered failure is read only when a refresh would start |
| How many | they share the limit on entries. Expired ones go first, then the oldest, and when values fill the limit nothing is remembered. In memory only; `invalidate` clears one |
| A parse past its deadline inside the server | cannot be stopped and keeps its place. Remembering it stops the next call from starting another |
| A legacy XLS or PDF past its limit | its worker process was stopped (`took longer than N s and its worker process was stopped`, or `used N MiB of memory ...`). Remembered the same way ([`parser-worker.md`](parser-worker.md)) |

## 12. Single-flight: one refresh per key

Rule: at most one refresh runs for a key. Callers that arrive meanwhile wait for it and share what it
brings, a failure included:

![A sequence. Two callers ask for the same value, which is not in the cache. The first starts the read and the second waits for it. The portal is asked once. The value is stored when it is complete, and both callers get it. A failure is shared the same way.](../assets/diagrams/single-flight.svg)

| Who | Rule |
|---|---|
| A new cache, and every fan-out tool (one that reads one item per station, table or line) | goes through `Cache::get_or_refresh` or `get_or_refresh_remembering`, one read per item |
| A read that goes round the cache | is allowed only where section 8 says the data is not cached |
| A tool that uses the lower-level call | fails `tests/conformance/tests/one_implementation.rs` |

After a shared failure the next call may refresh again, unless section 11 applies. Tests:
`concurrent_misses_collapse_into_one_upstream_refresh` and
`concurrent_failures_collapse_into_one_upstream_attempt` in `crates/tn-cache/tests/cache.rs`.
