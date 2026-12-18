# Portal Matrix

## Purpose
Quick comparison of every portal in the family, first recorded 2026-08-01
([`RECON-2026-08.md`](../07-reference/RECON-2026-08.md)). Reachability was re-probed for
every portal on 2026-12-11, and the dataset counts of data.gov.tn, agridata and
openculture re-measured
([`REVERIFY-2026-12-11.md`](../07-reference/REVERIFY-2026-12-11.md)). Every other figure
carries the date it was measured; REVERIFY § 4 lists what was not re-measured and why.

## Matrix

| MCP | Source type | Reachable | Datasets | DataStore | Stateful cache | Main risk | Default stance |
|---|---|---|---|---|---|---|---|
| MCP-01 data.gov.tn | CKAN 2.9.7 | Yes, TLS pin needed | 2,946 | 3.7% (2026-08-17) | Low | broken cert chain; file-heavy catalog | **Core server** |
| MCP-02 agridata | CKAN 2.10.4 | Yes | 1,164 | 62% (2026-08) | Medium | resource-map drift | Reuse CKAN core |
| MCP-03 INS | Prognoz POX/XML | Yes, **HTTP only**, from GitHub's runners through 2026-12-07. **On 2026-12-11 every operation answered `IncorrectRequest` and the home page 403** from the development network (REVERIFY § 2) | 78 cubes (2026-08-01) | n/a | Medium | XML parsing; an unrecognised dimension id returns the whole 29 MB cube as `Success` | Separate adapter |
| MCP-04 transport | CKAN (host corrected) | **No — TLS reset after ClientHello since 2026-10-12; last answered 2026-10-05** (#66, re-probed 2026-12-11) | 136 (2026-08-01) | partial | Medium | unreachable; malformed upstream tables | CKAN + local index; tools say there is no fallback |
| MCP-05 openculture | CKAN 2.11.7 (2.5.3 until 2026) | Yes, **HTTP only** | 328 | partial | Medium | 2016-era API surface; no TLS | CKAN core + capability gates |
| MCP-06 interieur | Custom CakePHP | **Yes** — the 2026-08-15 failure was our own TLS profile, not the portal | 210 (2026-08-17) | none | Medium | TCP resets; HTML drift; a GET path records state | **`tn-interieur-mcp`** — built in M5 (#33) |
| MCP-07 environnement | TYPO3 static files | Yes | 7 files (2026-08-01) | n/a | Low | parser/file safety | Shared `tabular` crate |
| MCP-08 industrie | down; cause not observable | **No — HTTP 503** on every path since 2026-08-17 | 0 | n/a | n/a | portal offline | **Parked** |
| MCP-09 registre | Django | **Intermittently** — 502 about four times in five; 502 on 2026-12-11. Was transport failure after 5 attempts on 2026-08-03 (RECON § 6.2) | **6 (3 test, 0 open)** (2026-08-17) | none | Low | 502s; near-zero content | **No server built** — issue #34 |
| MCP-10 openbaladiati | WordPress, now a sixteen-post affiliate blog | Yes, no dataset API (137 REST routes, none for datasets, 2026-12-11); `app.openbaladiati.tn` does not resolve | 1,194 harvested resources on the national catalogue, all dead (12 of 12 sampled answered 404, 2026-08-17) | n/a | n/a | no machine interface, no municipal content | **Parked** — no server; both hosts are off the allowlist (#209) |

**Reachability is as of the last recorded probe**, not a permanent property. MCP-06 and
MCP-09 answered during the first reconnaissance pass on 2026-08-01 and stopped answering
from the development network by 2026-08-03 — `RECON-2026-08.md` § 6.2 records transport
failure after five attempts for both. MCP-06's turned out to be this client's TLS profile,
and MCP-09's a portal that answers 502 most of the time; transport has not answered at
all since 2026-10-12. Marking a portal "Live" while nothing could reach it is what this
column is for, so it says what the last probe said.

## Reading the matrix

**Four portals run CKAN** and share one client; three answer, because transport has not
since 2026-10-12. Those three run **three different CKAN versions** (2.9.7 / 2.10.4 /
2.11.7; openculture upgraded from 2.5.3 between 2026-08 and 2026-12-11), and agridata and
transport do not report theirs. Capability detection at runtime is required; version
assumptions are not safe.

**The national catalog harvests the sector portals.** `catalog.data.gov.tn` already carries
280 industrie, 232 openculture, 148 transport and 43 agridata datasets. This is what makes
MCP-08 and MCP-10 parkable without losing their content.

**DataStore coverage varies by an order of magnitude** — 3.7% on the national catalog
versus 62% on agridata. Tools must check per resource, not per portal, and degrade to file
reading or a download link.

**Two portals serve no HTTPS at all** (openculture, INS). That is a documented constraint
to surface to operators, not something to hide.

**Three portals are measurably flaky**: registre returned 502 on ~10 consecutive attempts,
interieur resets TCP connections and rejects HEAD, and INS returned a transient DNS
failure. Retry with backoff is a baseline requirement, and live tests must stay out of
the local gate.

**The registre row above says "transport failure after 5 attempts", and that phrasing is
deliberate.** Five was the shared default, and a host failing in correlated bursts needs a
longer *window* rather than more attempts crammed into one. `RetryPolicy::for_host` gives
it eight attempts with a 20-second ceiling — roughly a 32-second window against the
default's eight — so the budget is no longer a compromise with the portals that answer.
Unvalidated against the live host: nothing in this workspace fetches registre. See
`crates/tn-http/src/retry.rs`.

## Interpretation

- Stateless CKAN servers are the easiest to support and carry the most data.
- File and inventory servers need stronger refresh discipline and must never present a
  partial crawl as complete.
- Dead or API-less portals fail closed and are served through the national catalog where
  possible.
