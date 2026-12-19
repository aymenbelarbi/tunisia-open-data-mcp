# Roadmap to version 1.0

This is the plan to the first release, version 1.0.0, the increments that follow it, and
the record of every checkpoint on the way. It is updated in the same change as each checkpoint. The issue tracker holds the
detail; this page is the summary.

## Rules of work

The repository owner set these on 2026-12-13. They are recorded in issue #345.

1. **The local gate decides a merge.** `./scripts/ci-local.sh` runs every step of the CI
   workflows on the exact commit. A change merges only when every step passes. GitHub
   Actions is not counted on: it started no job for months (#93), and waiting for it was
   closed as not planned (#301).
2. **Every piece of work is a GitHub issue** before it is done, and the issue is closed
   with a note that says what changed and how it was checked.
3. **Decisions are taken by the AI agent working on this repository**, under the owner's
   delegation, and written into `docs/05-architecture/decisions/`. The owner can reverse
   any of them.
4. **Each change is tested, merged and recorded on its own**: a changelog entry, the
   documents and README sections that describe the changed behaviour, and a row in the
   checkpoint table below.
5. **Limits no decision lifts.** The servers stay read-only. TLS verification is never
   weakened. No test is skipped or weakened to pass the gate. Tests do not contact a live
   portal unless a person opts in. No legal conclusion is written.

## What version 1.0.0 contains, and what follows it

**Changed on 2026-12-18.** The first plan was to close every issue in the seven backlog
milestones before the release. Work then stopped for five days when the account's weekly
usage limit was reached, with finished but unreviewed work waiting. The owner asked for
the work to be finished up and shipped in increments, most valuable first, so that a limit
never strands unshipped work again. The plan is now:

1. **1.0.0 is cut early.** It contains everything merged by the day of the cut. The cut
   waits only for the priority 1 fixes that were already written: hostile files held to the
   documented bounds (#208), the local gate and the local release route (#346, #378), and
   failures named in multi-portal answers (#150, #152).
2. **Every other open issue ships in later increments**, 1.0.x for fixes and 1.1 for new
   behaviour, in priority order. Nothing is dropped: an issue stays open until it is done
   or closed as not planned with the reason written on it.
3. **Each increment is one small pull request** that passed `./scripts/ci-local.sh` on its
   exact commit. Work does not wait in a work tree for a large batch.

The seven milestones stay as the map of the backlog:

| Milestone | Outcome |
|---|---|
| 1 | Architecture baseline and owner decisions |
| 2 | Verified build, supply chain and first release |
| 3 | Truthful, complete and faithful results |
| 4 | Security, privacy and abuse resistance |
| 5 | Shared semantics and Tunisian reference data |
| 6 | Measured performance and efficient upstream use |
| 7 | Stable contracts, client compatibility and developer readiness |

Some work cannot be done without a person. It blocks no release, it stays open, and the
release notes list it:

- A qualified lawyer's review of reuse terms (#118) and of personal data in relayed rows
  (#146).
- Written reuse terms requested from publishers whose terms are missing or unclear (#169).
- Anything that needs the owner's GitHub account: billing for Actions, repository
  visibility, signed attestations, and **publishing the release page**. The agent's session
  is refused when it tries to create a release, so the release is prepared in full here and
  the owner publishes it with the commands in
  [`release-local.md`](../06-runbooks/release-local.md).
- Measurements that need a live portal, from a network that can reach it.

## Order of work

1. **Decisions.** Done on 2026-12-13: they close or unblock the most work.
2. **The priority 1 fixes already written**, reviewed and merged one by one. Done.
3. **The 1.0.0 cut**: version, changelog, README, archives built by the local route. Done
   on 2026-12-18; the owner publishes the release page.
4. **The remaining priority 1 work** (#256, #242 to #244, #168, #178, #230). Done and
   merged after the cut; the checkpoint table lists each.
5. **Priority 2, then priority 3**, each bundle of related issues as its own increment.

## Checkpoints

| Date | What landed | Issues closed | Local gate |
|---|---|---|---|
| 2026-12-13 | The architecture audit, its code review, its debt register and thirteen proposed decision records | #94 | 10 of 11 steps passed; the rustdoc step failed and was fixed in the next change |
| 2026-12-13 | Two doc comments stopped linking to private items, so the rustdoc build passes | #344 | 11 of 11 steps; 1,313 tests passed |
| 2026-12-13 | The dependency scan passes again, covers the fuzz lockfile and gates a release; an INS dimension nested too deep is refused instead of ending the process | #236, #258 | 11 of 11 steps; 1,321 tests passed |
| 2026-12-13 | The thirteen decision records are decided; this roadmap is added | #109 to #112, #114 to #117, #119, #120, #122 to #145, #267 | 11 of 11 steps; 1,321 tests passed |
| 2026-12-13 | The workbook reader flags merged labels, hidden sheets and sheets that will not open, and reads a label followed by year columns as a header | #194 | 11 of 11 steps; the test count is in the pull request |
| 2026-12-13 | A cached answer reports when its value was fetched, not when it was read | #159 | 11 of 11 steps; the test count is in the pull request |
| 2026-12-13 | CSV reading says when it guessed the separator or the character set, or cut a cell | #195 | 11 of 11 steps; the test count is in the pull request |
| 2026-12-13 | Two dead openbaladiati hosts are no longer download hosts | #209 | 11 of 11 steps; the test count is in the pull request |
| 2026-12-13 | Public mode is gone from the remote edge | #366 | 11 of 11 steps; the test count is in the pull request |
| 2026-12-18 | The Interior `search` tool finds Arabic titles, and a failed Arabic read is no longer "both read" | #291 | 11 of 11 steps; 1,362 tests passed |
| 2026-12-18 | Hostile spreadsheet and PDF files stay within their memory and time bounds | #208 | 11 of 11 steps; 1,386 tests passed |
| 2026-12-18 | The generic `search` names portals that failed or timed out, and errors when none answered | #150 | 21 of 21 steps; 1,402 tests passed |
| 2026-12-18 | A multi-indicator INS answer names each requested indicator that returned no series | #152 | 21 of 21 steps; 1,402 tests passed |
| 2026-12-18 | The local run is the gate of record, and it runs the security scan too | #346 | 21 of 21 steps; 1,402 tests passed |
| 2026-12-18 | A local release route that builds, checks and packages a release without GitHub Actions | #378 | 21 of 21 steps; 1,402 tests passed |
| 2026-12-18 | **Version 1.0.0 is cut**: the workspace version, the changelog section and the README say 1.0.0 | #55 (stays open until the release page is published) | every step passed; the counts are in the pull request |
| 2026-12-18 | A deep CKAN search counted a job that only waited in this server's own per-host request limit as the portal staying silent, so a burst of searches could mark a  | #256 | every step passed; the counts are in the pull request |
| 2026-12-18 | The sbom job in the release workflow checked out the default branch instead of the ref the verify job resolves, so a publishing dispatch run after the branch ha | #242 | every step passed; the counts are in the pull request |
| 2026-12-18 | Tag.yml pushes the release tag with the job token, and GitHub does not start release.yml for events made with that token. Yet the workflow header and the runboo | #243 | every step passed; the counts are in the pull request |
| 2026-12-18 | The release image was built FROM scratch with only binaries, so the platform certificate verifier had no trust anchors and no portal chain could be verified, wh | #244 | every step passed; the counts are in the pull request |
| 2026-12-18 | There was no record of which portal datasets and columns might hold names or contact details of people. A dated register now exists at docs/07-reference/PERSONA | #230 | every step passed; the counts are in the pull request |
| 2026-12-18 | The source reconnaissance document had no entry template, so the personal-data step asked for by ADR-0013 had nowhere to live. Section 7 of docs/07-reference/RE | #377 | every step passed; the counts are in the pull request |
| 2026-12-18 | The release route wrote the whole version section of the changelog as release-notes.md. For 1.0.0 that was 210,266 bytes, and a release page takes at most 125,0 | #394 | every step passed; the counts are in the pull request |
| 2026-12-18 | The local release route builds no Linux ARM archive on an x86_64 machine, because the TLS library needs an aarch64 musl C compiler there. The distribution's gli | #395 (stays open) | every step passed; the counts are in the pull request |
| 2026-12-18 | The repository had no record of what each publisher states about reuse of its data, and the README implied most data was under an open licence. A reuse-conditio | #168 | every step passed; the counts are in the pull request |
| 2026-12-18 | Only get_dataset_metadata returned a licence, as one merged string, and INS printed its edit time as an unlabelled dd/mm/yyyy value. Every result now carries an | #178 | every step passed; the counts are in the pull request |
| 2026-12-18 | Joined, reshaped and cached results did not say which sources contributed or that this product had computed them. The terms block now also holds terms_refs, the | #179 | every step passed; the counts are in the pull request |
| 2026-12-18 | Reading a cached file through read_tabular_resource used to call resource_show on the portal before it looked at the cache, so every page of a cached file cost  | #153 | every step passed; the counts are in the pull request |
| 2026-12-18 | The climate station listing, the agridata table finders and the taxi lines tool each issued one DataStore read per item with nothing cached, bounded only by the | #160 (stays open) | every step passed; the counts are in the pull request |
| 2026-12-18 | Get_climate_observations applied from and to to one page of the newest 2,000 rows, so a window older than that returned nothing and the reach was stated only in | #188 (stays open) | every step passed; the counts are in the pull request |
| 2026-12-18 | Paged tools disagreed about an offset past the end: some refused it, while search_interior_datasets, read_environment_inventory, read_tabular_resource and query | #154 | every step passed; the counts are in the pull request |
| 2026-12-18 | Every page of a find_* listing re-read every pinned resource and every page of a PDF downloaded the file again. The merged, validated place listing of each port | #157 | every step passed; the counts are in the pull request |
| 2026-12-18 | The place and taxi tools dropped rows silently: rows with no name, no usable coordinate or a point outside Tunisia in find_cultural_sites, find_cultural_events  | #158 | every step passed; the counts are in the pull request |
| 2026-12-18 | Spreadsheet and CSV numbers were misread without any signal: 1,234 became 1.234, space-grouped numbers did not parse, NaN, inf and 1E3 typed a column as numbers | #196 | every step passed; the counts are in the pull request |
| 2026-12-18 | The three spreadsheet readers disagreed about caps. XLS counted columns from the sheet's first used column, XLSX from column A, CSV counted blank trailing field | #270 | every step passed; the counts are in the pull request |
| 2026-12-18 | Query_tabular_dataset showed column names with control characters dropped, so openculture fields such as Nombres d'activit\u{82}s 2023 could not be filtered on, | #285 | every step passed; the counts are in the pull request |
| 2026-12-18 | Three follow-ups to the CSV reading work. A workbook cell cut at the 32768-byte text cap was dropped silently while a CSV cell was reported; XLSX and XLS cut ce | #382 | every step passed; the counts are in the pull request |
| 2026-12-18 | Search hits name their portal and retrieval time, and fetch marks harvested copies | #166 | every step passed; the counts are in the pull request |
| 2026-12-18 | `fetch` reads or refuses every resource id a fetched dataset lists, PDFs included | #181 | every step passed; the counts are in the pull request |
| 2026-12-18 | Free-text searches that return nothing name the other language to try | #360 | every step passed; the counts are in the pull request |
| 2026-12-18 | A redirect loop or an unfollowed 3xx is an error, not data | #210 | every step passed; the counts are in the pull request |
| 2026-12-18 | Untrusted-content gaps closed | #211 (stays open) | every step passed; the counts are in the pull request |
| 2026-12-18 | Read-only behaviour is enforced at the HTTP client and verified at run time | #212 (stays open) | every step passed; the counts are in the pull request |
| 2026-12-18 | `www.cmam.tn` is no longer a download host | #384 | every step passed; the counts are in the pull request |
| 2026-12-18 | Get_resource_schema dropped everything a portal said about a column except its name and type, so models had to guess what columns meant. DatastoreField now read | #235 | every step passed; the counts are in the pull request |
| 2026-12-18 | Several texts that steer a model's next call were stale. query_tabular_dataset sent a file on a dead host to the tabular reader; every unsupported-feature error | #255 (stays open) | every step passed; the counts are in the pull request |
| 2026-12-18 | The taxi governorate filter silently dropped resources whose title names no governorate (the Djerba and Ben Guerdane lines of Medenine), the coordinate parser c | #284 | every step passed; the counts are in the pull request |
| 2026-12-18 | Every living document read against the code after the 1.0.0 release | #406 | every step passed; the counts are in the pull request |
| 2026-12-18 | One upstream request has an overall time budget | #149 | every step passed; the counts are in the pull request |
| 2026-12-18 | A cache refresh has a deadline, serves the stale value meanwhile and stops when nobody waits | #151 | every step passed; the counts are in the pull request |
| 2026-12-18 | A file that fails in a way that repeats is remembered for a minute | #167 | every step passed; the counts are in the pull request |
| 2026-12-18 | Row-reading tools and CKAN dataset answers gave a source update date but nothing about the period the data covers or the cadence the record declares. source.ter | #165 (stays open) | every step passed; the counts are in the pull request |
| 2026-12-18 | Nothing in a result said which returned fields this product computed or merged. The result envelope now has an optional field_classes list, absent when empty, g | #184 (stays open) | every step passed; the counts are in the pull request |
| 2026-12-18 | The climate tool wrote the word unknown as a unit and read readings with a bare comma replacement, so 1,234 became 1.234, and INS periods and dinar units were o | #233 (stays open) | every step passed; the counts are in the pull request |
| 2026-12-19 | The README rewritten for a first-time reader; its reference material moved to `docs/` | #405 | every step passed; the counts are in the pull request |
| 2026-12-19 | **Version 1.1.0 is cut**: the workspace version, the changelog section and the README say 1.1.0 | #55 (stays open until the release pages are published) | every step passed; the counts are in the pull request |
| 2026-12-19 | The remote edge re-reads its token file, so a removed token is refused within seconds | #219 | every step passed; the counts are in the pull request |
| 2026-12-19 | The remote edge counts refused requests and logs the peer, with the refusal log sampled | #220 | every step passed; the counts are in the pull request |
| 2026-12-19 | The remote edge's rate limit is kept per token, with a server-wide ceiling behind it | #249 | every step passed; the counts are in the pull request |
| 2026-12-19 | Every drift signal in the operations reference is now emitted, and the interior server reports markup changes | #205 (stays open) | every step passed; the counts are in the pull request |
| 2026-12-19 | A parse that outlives its caller is counted, and a full set of such parses is reported at once | #321 | every step passed; the counts are in the pull request |
| 2026-12-19 | The failure policy is written down in `COMPATIBILITY.md`: what is retried, when a stale answer is served, when a tool answers in part, when a call fails. The documents and the binaries' own notes no longer say that another portal answers when one is down; no code does that | #156 | every step passed; the counts are in the pull request |
| 2026-12-19 | Integrators could not learn what limit counts, how answers are ordered or which fields may be missing without reading scattered text. The tool reference now has | #215 | every step passed; the counts are in the pull request |
| 2026-12-19 | Nothing stated in one place which operations each tool supports, where they run or which cap applies, and the same argument name means different things on diffe | #216 | every step passed; the counts are in the pull request |
| 2026-12-19 | The README Licence section generalised the stated terms and named no per-source values. It now has a table with one row per served source: the licence value fou | #182 (stays open) | every step passed; the counts are in the pull request |
| 2026-12-19 | Section 9 of the cache policy and the cache-refresh runbook promised an operator refresh command and refresh on drift signals, neither of which exists in code.  | #187 | every step passed; the counts are in the pull request |
| 2026-12-19 | The remote edge limits the total time a request body may take to arrive | #297 | every step passed; the counts are in the pull request |
| 2026-12-19 | The remote edge refuses zero limits, trims the transport value and pauses after accept failures | #298 | every step passed; the counts are in the pull request |
| 2026-12-19 | The hosted example ships no token, and the server refuses placeholder tokens | #248 | every step passed; the counts are in the pull request |
| 2026-12-19 | **Version 1.2.0 is cut**: the workspace version, the changelog section and the README say 1.2.0 | #55 (stays open until the release pages are published) | every step passed; the counts are in the pull request |
| 2026-12-19 | The server refuses excess work at once instead of queueing it, and bounds the downloaded files it holds | #161 (stays open) | every step passed; the counts are in the pull request |
| 2026-12-19 | Per-stage spans, per-tool response bytes and in-flight calls, and an ordered cumulative latency histogram | #170 | every step passed; the counts are in the pull request |
| 2026-12-19 | The drift baseline is written safely by several processes, and a reported change stays reported | #240 | every step passed; the counts are in the pull request |
| 2026-12-19 | Protocol-abuse tests send the remote edge invalid JSON, batches, unknown methods, oversize headers and calls before initialize, and check that no answer shows internal detail | #221 | every step passed; the counts are in the pull request |
| 2026-12-19 | A call running when the server is asked to stop is answered instead of aborted | #299 | every step passed; the counts are in the pull request |
| 2026-12-19 | The remote edge writes one structured security event per request and one at start-up | #365 | every step passed; the counts are in the pull request |
| 2026-12-19 | The tool reference says, per tool, which output fields the interface owns and which pass through from the portal | #203 (stays open) | every step passed; the counts are in the pull request |
| 2026-12-19 | A data-semantics reference states how numbers, nulls, dates and units behave for every tool | #234 | every step passed; the counts are in the pull request |
| 2026-12-19 | The tool reference lists what each tool does to the data; the decision on a transformations list is recorded | #185 | every step passed; the counts are in the pull request |
| 2026-12-19 | **Version 1.3.0 is cut**: the workspace version, the changelog section and the README say 1.3.0 | #55 (stays open until the release pages are published) | every step passed; the counts are in the pull request |
| 2026-12-19 | The tool reference's argument tables are checked against the tool schemas | #239 | every step passed; the counts are in the pull request |
| 2026-12-19 | INS documentation matches the code | #253 | every step passed; the counts are in the pull request |
| 2026-12-19 | Quoted statistics are bound to their measurements | #264 (stays open) | every step passed; the counts are in the pull request |
| 2026-12-19 | Client support claims need a dated record | #175 (stays open) | every step passed; the counts are in the pull request |
| 2026-12-19 | Client configurations for every v1 target | #190 (stays open) | every step passed; the counts are in the pull request |
| 2026-12-19 | Which hosted clients accept a static header credential | #367 (stays open) | every step passed; the counts are in the pull request |
| 2026-12-19 | Interior tables with row-spanned cells keep their governorate column | #292 | every step passed; the counts are in the pull request |
| 2026-12-19 | The Interior home-page check no longer misfires, and a refused page is never cached | #293 | every step passed; the counts are in the pull request |
| 2026-12-19 | Interior administrative divisions refuse an extra row instead of adding a 25th governorate | #295 | every step passed; the counts are in the pull request |
| 2026-12-19 | Interior generic search is covered by the cache-date test | #380 | every step passed; the counts are in the pull request |
| 2026-12-19 | The INS disk cache and the remote token file are checked for owner, mode and size before use | #320 | every step passed; the counts are in the pull request |
| 2026-12-19 | Every successful tool result is cleaned of hidden and control characters at dispatch | #335 (stays open) | every step passed; the counts are in the pull request |
| 2026-12-19 | Remote mode refuses plaintext portals by default | #371 | every step passed; the counts are in the pull request |
| 2026-12-19 | INS answers are checked against what was asked, and an invented dimension id is refused | #261 | every step passed; the counts are in the pull request |
| 2026-12-19 | Monthly INS data is pinned by tests, border text is kept, and the year bounds are stated as whole years | #263 (stays open) | every step passed; the counts are in the pull request |
| 2026-12-19 | INS catalogue descriptions keep characters written as XML entity or numeric references | #342 | every step passed; the counts are in the pull request |
| 2026-12-19 | `get_ins_observations` takes at most 20 indicator keys, stated in the schema | #363 (stays open) | every step passed; the counts are in the pull request |
| 2026-12-19 | **Version 1.4.0 is cut**: the workspace version, the changelog section and the README say 1.4.0; two tightened behaviours carry migration notes | #55 (stays open until the release pages are published) | every step passed; the counts are in the pull request |
| 2026-12-19 | The culture tool description separates rows surveyed from places returned | #264 | every step passed; the counts are in the pull request |
| 2026-12-19 | The unmet points of six issues kept open after earlier merges are finished: routing hints checked in the conformance suite, the real spreadsheet read path tested against the download ceiling, and the hostile-portal sweeps run with every optional argument for all four servers | #255, #161, #165, #211, #212, #335 | every step passed; the counts are in the pull request |
| 2026-12-19 | The CKAN server instructions name TSV, and the README says which client steps were not run | #411 | every step passed; the counts are in the pull request |
| 2026-12-19 | The golden contract record pins all eight binaries, their instructions and one recorded answer per tool family | #201 | every step passed; the counts are in the pull request |
| 2026-12-19 | A change to the tool contract needs its changelog entry, and the gate checks it | #202 | every step passed; the counts are in the pull request |
| 2026-12-19 | `search` and `fetch` are held to the facts the typed tools return, and a new tool answers an overlap checklist | #217 | every step passed; the counts are in the pull request |
| 2026-12-19 | A versioned gazetteer gives each governorate its INS and ISO codes | #224 (stays open) | every step passed; the counts are in the pull request |
| 2026-12-19 | Place filters match by code and whole words, and say how they matched | #228 | every step passed; the counts are in the pull request |
| 2026-12-19 | Name comparison handles Unicode variants, no-break spaces and the Tunisian gaf | #229 | every step passed; the counts are in the pull request |
| 2026-12-19 | **Version 1.5.0 is cut**: the workspace version, the changelog section and the README say 1.5.0; the stricter place filter carries a migration note | #55 (stays open until the release pages are published) | every step passed; the counts are in the pull request |
| 2026-12-19 | Accepted security positions are written down and pinned | #372 | every step passed; the counts are in the pull request |
| 2026-12-19 | Threat model added | #225 | every step passed; the counts are in the pull request |
| 2026-12-19 | Data-handling statement | #226 | every step passed; the counts are in the pull request |
| 2026-12-19 | Security incidents in the incident runbook | #227 | every step passed; the counts are in the pull request |
| 2026-12-19 | Failure paths of search, fetch and the schema tool are tested by behaviour, with no test that counts source text | #265 | every step passed; the counts are in the pull request |
| 2026-12-19 | The partial-answer, caveat and row-reading branches of the CKAN tools are tested offline | #306 | every step passed; the counts are in the pull request |
| 2026-12-19 | CKAN and INS client call paths are tested over a local portal; the recorder keeps off the committed fixtures | #276 (stays open) | every step passed; the counts are in the pull request |
| 2026-12-19 | The contract-change check finds the previous release on `main` | #427 | every step passed; the counts are in the pull request |
| 2026-12-19 | The README and the compatibility policy say what is not measured, and a test keeps the quality signals in step | #361 | every step passed; the counts are in the pull request |
| 2026-12-19 | The servers say they show the current view only | #373 | every step passed; the counts are in the pull request |
| 2026-12-19 | A capability register, and a test that fails on an undeclared capability or client request | #374 | every step passed; the counts are in the pull request |
| 2026-12-19 | Tool names are checked against a verb list, and the document identifier grammar is recorded in a golden file | #375 | every step passed; the counts are in the pull request |
| 2026-12-19 | **Version 1.5.1 is cut**: a patch version with fixes, tests and documents only; the workspace version, the changelog section and the README say 1.5.1 | #55 (stays open until the release pages are published) | every step passed; the counts are in the pull request |
| 2026-12-19 | The README rewritten in plain words, shorter, with a guard on its length | #431 | every step passed; the counts are in the pull request |
| 2026-12-19 | A table that lost columns to the column cap asks for a caveat | #268 | every step passed; the counts are in the pull request |
| 2026-12-19 | Eight documents edited into plain words | #432 | every step passed; the counts are in the pull request |
| 2026-12-19 | The deployment guide and the observability reference edited into plain words | #434 | every step passed; the counts are in the pull request |
| 2026-12-19 | Numbers and dates are read by one shared parser in every crate | #314 | every step passed; the counts are in the pull request |
| 2026-12-19 | An INS point with no value says why, and a page records which value states each source shows | #358 (stays open) | every step passed; the counts are in the pull request |
| 2026-12-19 | A glossary and a crosswalk, with a test that every output term is defined | #359 | every step passed; the counts are in the pull request |
| 2026-12-19 | Test: the MCP wire behaviour inherited from the SDK is pinned over raw HTTP | #172 | every step passed; the counts are in the pull request |
| 2026-12-19 | Test: a second MCP client and the single-portal binaries are covered | #173 | every step passed; the counts are in the pull request |
| 2026-12-19 | Documentation: protocol-feature support and client-capability behaviour, checked by tests | #174 | every step passed; the counts are in the pull request |
| 2026-12-19 | The deployment guide states the request rates the code applies | #251 | every step passed; the counts are in the pull request |
| 2026-12-19 | Four places where reference documents contradicted each other or the code | #252 | every step passed; the counts are in the pull request |
| 2026-12-19 | The pull request template asks for the security review of each change class | #376 | every step passed; the counts are in the pull request |
| 2026-12-19 | The survey script dates its own runs, and the licence comment names the one copyleft licence allowed | #250 | every step passed; the counts are in the pull request |
| 2026-12-19 | The certificate file's header names the hosts and the test that exist | #290 | every step passed; the counts are in the pull request |
| 2026-12-19 | An offline performance harness measures each tool's latency, upstream requests, bytes and memory on the recorded fixtures | #147 | every step passed; the counts are in the pull request |
| 2026-12-19 | The heaviest legal call of each tool is measured for CPU time and peak memory and held to a recorded budget | #241 | every step passed; the counts are in the pull request |
| 2026-12-19 | A table of response size per tool and envelope part on the recorded fixtures, with its regenerating command | #364 | every step passed; the counts are in the pull request |
| 2026-12-19 | Comments and one settings row that no longer matched the code | #300 | every step passed; the counts are in the pull request |
| 2026-12-19 | An error message, a policy sentence and a request count that did not match the code | #307 | every step passed; the counts are in the pull request |
| 2026-12-19 | The architecture document lists every place a new CKAN portal touches | #207 | every step passed; the counts are in the pull request |
| 2026-12-19 | Legacy XLS and PDF files are read in a worker process | #369 | every step passed; the counts are in the pull request |
| 2026-12-19 | Measured memory and time of the crafted XLS, PDF and nested XML inputs, and the worker's ceiling | #370 | every step passed; the counts are in the pull request |
| 2026-12-19 | Parser crates brought to one XML parser and the current HTML parser, with the held ones recorded | #304 (stays open) | every step passed; the counts are in the pull request |
| 2026-12-19 | A PDF the worker cannot finish is refused from memory for a minute | #437 | every step passed; the counts are in the pull request |
| 2026-12-19 | The twelve open Dependabot pull requests are settled | #438 | every step passed; the counts are in the pull request |
| 2026-12-19 | Each server can be packed as one MCP Bundle file | #439 | every step passed; the counts are in the pull request |
| 2026-12-19 | **Version 1.6.0 is cut**: a minor version with MCP Bundles, the parser worker, two optional result fields and the rewritten README; the workspace version, the changelog section and the README say 1.6.0 | #55 (stays open until the release pages are published) | every step passed; the counts are in the pull request |
| 2026-12-19 | A table preview for assistants that support MCP Apps | #445 | every step passed; the counts are in the pull request |
| 2026-12-19 | **Version 1.7.0 is cut**: a minor version that adds the table preview; the workspace version, the changelog section and the README say 1.7.0 | #55 (stays open until the release pages are published) | every step passed; the counts are in the pull request |
| 2026-12-19 | An INS document that hides a DOCTYPE behind a long comment is refused | #259 | every step passed; the counts are in the pull request |
| 2026-12-19 | Why the CKAN client offers no SQL query | #218 | every step passed; the counts are in the pull request |
| 2026-12-19 | The guard against `curl -k` now catches `curl -sk` | #246 | every step passed; the counts are in the pull request |
| 2026-12-19 | A tool schema that refers to itself cannot crash a server at start | #334 | every step passed; the counts are in the pull request |
| 2026-12-19 | An INS cube that declares only one year no longer reports a year 0 | #282 | every step passed; the counts are in the pull request |
| 2026-12-19 | Get_ins_observations takes at most 20 indicator keys, stated in the schema | #363 | every step passed; the counts are in the pull request |
| 2026-12-19 | Text a client or a portal sent can no longer forge a log line | #222 | every step passed; the counts are in the pull request |
| 2026-12-19 | Every tool is classed as platform or domain | #356 | every step passed; the counts are in the pull request |
| 2026-12-19 | Two conformance tests no longer leave a gap or a stray directory | #311 | every step passed; the counts are in the pull request |
| 2026-12-19 | The contributor guide lists what a tool change touches | #192 | every step passed; the counts are in the pull request |
| 2026-12-19 | Runbooks no longer fetch a trust certificate over plain HTTP | #254 | every step passed; the counts are in the pull request |
| 2026-12-19 | Nine small leftovers of the older roadmap | #451 (stays open) | every step passed; the counts are in the pull request |
| 2026-12-19 | Region hits of `search_ins_indicators` no longer say `measurable: false` | #262 | every step passed; the counts are in the pull request |
| 2026-12-19 | The climate tools count only what is in the window and say what they did not read | #283 | every step passed; the counts are in the pull request |
| 2026-12-19 | The shared paging and size helpers state only what they know | #308 | every step passed; the counts are in the pull request |
| 2026-12-19 | The disk cache no longer serves entries when the clock reads before 1970 | #286 | every step passed; the counts are in the pull request |
| 2026-12-19 | Persisted cache entries are versioned, and disk writes cannot go out of order | #280 | every step passed; the counts are in the pull request |
| 2026-12-19 | Every cache key site is reviewed, listed and guarded: keys name data, never a caller | #368 | every step passed; the counts are in the pull request |

## What is next

As of 2026-12-19, version 1.7.0 is cut: a minor version that adds a table preview of
`read_tabular_resource` for assistants that support MCP Apps, with one static page served as
a resource by the programs that list the tool. No assistant has shown the page yet. Version
1.6.0, cut and built the same day, is a minor version that holds everything merged after
1.5.1, among them one-file MCP Bundles for the four servers (Linux x86_64, not signed), a
worker process that parses legacy XLS and PDF files under a time and memory limit, two
optional result fields (`value_state`, `unreadable_dates`), the offline performance harness
and the rewritten README. Version 1.5.1, cut and built the same day, is a patch version that holds the fixes, tests and
documents merged after 1.5.0, among them the current-view paragraph in each server's
instructions, the threat model and data-handling statement, and the release check that now
finds the previous release on `main`. Version 1.5.0, cut and built the same day, holds everything merged after 1.4.0, mostly the
governorate gazetteer with INS and ISO codes in results, a pinned contract for all eight
programs with a gate check on contract changes, and seven issues finished that had been
kept open for one unmet point. Its stricter place filter carries a migration note in the
changelog. Version 1.4.0, cut and built the same day, holds Interior and INS reader fixes,
file checks and a dispatch-level clean-up of results, and documentation checked against the
tool schemas; two of its changes tighten behaviour and carry migration notes. Version 1.3.0,
cut and built the same day, holds
admission limits, per-stage timings, remote-edge tests and security events, and the
data-semantics reference. Version 1.2.0, cut and built the same day, holds remote-mode
hardening and the tool-contract reference. Version 1.1.0, cut and built the same
day, holds the rewritten README (#405) and the document corrections (#406). Version 1.0.0 was cut and built on
2026-12-18. Every priority 1 issue that an engineer can close is merged.

- The owner publishes the release pages with the commands in
  [`release-local.md`](../06-runbooks/release-local.md); #55 records the commit and the
  files of each version, and stays open until the Releases page lists them. No version
  is published as of 2026-12-19.
- A new version is cut after each batch of merged issues: a patch version when it holds
  only fixes, a minor version when results gain fields or remote mode gains settings.
- Issues that were merged in part and stay open, with what is left written on each: the
  Linux ARM archive (#395), the cap on simultaneous per-item reads (#160), the ceiling on
  climate paging (#188). The filter for person-level columns (#231) stays unstarted until a
  qualified legal review asks for one, as ADR-0013 says.
- Priority 2 work, then priority 3, in bundles of related issues, each bundle shipped as its
  own increment after the local gate passes on its commit. The open issues of each
  milestone are the list.
