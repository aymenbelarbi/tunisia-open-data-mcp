import json
D="/tmp/claude-0/s/915362962993/scratchpad/audit/gh/issues/"
def w(k,**kw):
    kw["key"]=k
    json.dump(kw,open(D+k+".json","w"),indent=1,ensure_ascii=False)

w("I-001",
outcome="The product definition, the source and client scope, the analytical and orchestration scope, and the question whether any commercial or multi-tenant model exists are each decided by their owner and recorded where the repository records decisions. Once recorded, each decision gives later backlog items an admission criterion: a proposed feature either fits the recorded scope or needs a new decision. The roadmap issue #67 and the owner-decision issue #68 hold unticked scope items that these decisions answer.",
priority_rationale="P2: nothing is broken today and the servers work as built, but several later items (new sources, SQL-like predicates, an aggregated server, a hosted endpoint, paid capabilities) cannot be accepted or refused until the scope is written down. The owner-decision issue #68 shows scope items such as the aggregated server, the hosted endpoint, ChatGPT as a target and structured predicates still unticked.",
current_state="""The repository ships eight MCP server binaries under `servers/` over eleven library crates under `crates/`, covering CKAN portals, the INS statistics portal, an HTML crawl and XLSX files. Every tool is read-only towards the portals.

Observed: the owner-decision issue #68 lists 30 owner decisions; the product-scope section (items 13 to 23) still shows most items unticked, among them the aggregated server (item 18), a public hosted endpoint (item 19), whether ChatGPT is a v1 target (item 20) and whether schema-checked structured predicates are acceptable (item 21). Items 17 (single-portal binaries kept), 22 (CKAN metadata caching removed) and 27 (dates in answers) were settled in code and ticked.

Observed: `docs/05-architecture/` holds `crate-boundaries.md`, `dependency-matrix.md`, `repo-architecture.md` and `state-and-cache-policy.md`, and `docs/01-program/ARCHITECTURE.md` describes the system. The first CI job rejects `datastore_search_sql` use by design (`.github/workflows/ci.yml`, the guard that prints "datastore_search_sql is refused by design").

Inference: because scope decisions were taken one at a time inside milestone work, there is no single written statement of what the product is and is not, nor a rule for when a derived value (a join, a unit conversion, a summary) is still "the source's data".

Assumption: no commercial or multi-tenant model exists, because no billing, entitlement or tenant code was found in the workspace; the owner has not recorded this as a decision.

This epic coordinates the decisions listed as its child issues; it has no implementation work of its own.""",
evidence=["`.github/workflows/ci.yml:125-135` — the CI guard that refuses `datastore_search_sql` by design, an example of a scope rule enforced in code but recorded only in a workflow message.",
"`docs/01-program/ARCHITECTURE.md` — the architecture description; it describes the system as built and does not carry an admission criterion for new features (read as part of the audit).",
"Existing issue #68, section C (product scope), items 13 to 23 — most unticked.",
"Existing issue #67 — the roadmap whose scope items these decisions answer.",
"`ls servers` — eight server binaries; `ls crates` — eleven library crates."],
gap_and_impact="Scope is decided by precedent rather than by a written rule. The impact is on maintainers and on every later contributor: new sources, composite tools or a hosted endpoint will each have to be argued from scratch, and an agent working from the repository cannot tell what is out of scope. This does not currently break any user-visible behaviour.",
tasks=[],
acceptance=["Each child decision issue is closed with the owner's decision recorded in the repository's decision records (the proposed records are updated by their owners).",
"The owner-decision issue #68 and the roadmap issue #67 are updated so that every scope item they list as unticked is either ticked with a link to the recorded decision or removed with a stated reason.",
"A written admission rule exists in the repository documentation that a proposed new source, tool or capability can be checked against, and it links to the recorded decisions."],
dependencies_note="The product-definition decision should be taken first because the client, analytical and orchestration decisions refer to it; the commercial and multi-tenant decisions can follow once the product boundary is recorded. Several security decisions in the remote-edge epic depend on whether hosting is in scope.",
risks_tradeoffs="Deciding early narrows options; leaving scope open keeps flexibility but lets each feature be accepted by precedent. Assumption: the owner is the final decider for all child decisions. Hosting and deployment design are out of scope for this repository's audit; only the application-level requirements that follow from a decision belong here.")

w("I-002",
outcome="The project returns to a working CI verdict on every push, the dependency and licence scan passes and gates releases, and every GitHub Action and dependency-update path follows pinning rules that a test enforces. When this epic is done a maintainer can read a green or red result for any commit instead of relying on the local script alone.",
priority_rationale="P1: at audit time the dependency scan reports failure on three yanked crates, and the open items issue #93 records that GitHub Actions runs no jobs at all, so no automated guard, scan or drift check produces a verdict. The first release (#77) is blocked on a green scan and a running CI.",
current_state="""Observed: the central audit run recorded `cargo audit` exit 0 with three allowed warnings, all for `serde`, `serde_core` and `serde_derive` 1.0.229 reported as yanked. `cargo deny check` (version 0.21.0) printed `advisories FAILED, bans ok, licenses ok, sources ok`, with three `error[yanked]` entries for the same crates. The lock file pins `serde` at 1.0.229.

Observed: counting `uses:` lines in `.github/workflows/` that are not a 40-hex commit gave 68; every checked line names a mutable tag, for example `actions/checkout@v5` in `.github/workflows/ci.yml` and `actions/attest-build-provenance@v2` in `.github/workflows/release.yml`. The release workflow holds the jobs that publish, attest and push the image.

Observed (from issue #93, state of 2026-12-11): GitHub Actions starts no jobs on `main`; each run is refused with a billing message. Until fixed, `./scripts/ci-local.sh --windows` is the only verdict, and the scheduled security scan, the required-checks ruleset and the weekly drift runs cannot be shown to work. The same issue records that actions are pinned to tags and gives the procedure to pin them.

Inference: a failing scheduled scan went unanswered for weeks earlier (issue #68 item 3 reports seven weeks), so a green scan that no one is notified about is not enough; the verdict has to gate the release job.

Not established: whether the billing refusal is resolved at the time of reading; only the owner can see it.""",
evidence=["`/` command run in the audit: `cargo deny check` printed `advisories FAILED, bans ok, licenses ok, sources ok` and three `error[yanked]` entries for `serde`, `serde_core`, `serde_derive` 1.0.229.",
"Command run: `cargo audit` reported three allowed warnings, the same three crates marked yanked.",
"`Cargo.lock` — `serde` is locked at version 1.0.229.",
"`.github/workflows/ci.yml:50` — `actions/checkout@v5`, a tag rather than a commit.",
"`.github/workflows/release.yml:296-306` — `actions/attest-build-provenance@v2` and `actions/attest-sbom@v2` in the publishing job, also tag-pinned.",
"Command run: `grep -rn \"uses:\" .github/workflows` filtered for non-40-hex references returned 68 lines.",
"Existing issue #93, section 'Blocked outside the code' — GitHub Actions runs no jobs; actions pinned to tags.",
"Existing issue #77 — the first release milestone that depends on this."],
gap_and_impact="Without a running CI nothing in the repository's guard set (read-only check, drift check, conformance) yields a verdict on pushes, and a release could ship with failed scans. Unpinned actions in jobs with write permissions for attestations and packages mean a moved tag changes what runs with those permissions. The impact is on the maintainers' ability to trust any release and on downstream users of published binaries.",
tasks=[],
acceptance=["`cargo deny check` and `cargo audit` both finish without an advisory failure on the default branch, and the release workflow runs them before any publish job.",
"A push to the default branch shows a completed GitHub Actions run with started jobs.",
"A workflow-hygiene test fails when any `uses:` reference is not a full 40-hex commit, and passes on the default branch.",
"All child issues of this epic are closed."],
dependencies_note="The Actions verdict (running jobs) should land first because the other children need a real run to prove themselves; pinning needs read access to each action's repository, which a restricted development session may lack. The first release depends on all of it.",
risks_tradeoffs="Pinning to commits trades automatic tag updates for maintenance work, which the Dependabot child addresses. Assumption: restoring runner billing is an account decision by the owner and is outside the code. Not doing this leaves releases unverified.")

w("I-003",
outcome="No tool hides a failed portal, an absent indicator, a truncated list or a missing next page. One vocabulary for completeness, failure and continuation applies to every server family, and paging signals behave the same way across tools. A caller can tell 'nothing found' from 'could not look' from 'more exists'.",
priority_rationale="P1: a wrong or silently partial answer is the worst outcome for a data product, and the audit found several tools where a failure or a truncation is visible only in logs or not at all. Several children are themselves P1 bugs.",
current_state="""Observed: shared result types live in `crates/tn-mcp-common/src/envelope.rs` (source, retrieved_at, caveats). A doc comment at `crates/tn-mcp-common/src/envelope.rs:370-385` describes an earlier defect in which five of seven call sites dropped the cache freshness, so the caveat was missing and the fetch time was stamped with the call time.

Observed: the shared discovery module at `crates/tn-mcp-common/src/discovery.rs:100-132` carries portal, retrieval time and caveats for search hits. Each server family builds its own paging and truncation text, so the rules are held by convention rather than by one helper.

Observed from audit records: the children of this epic list concrete cases: generic search that does not name a failed or timed-out portal, a multi-indicator INS answer that does not name an indicator with no series, inconsistent handling of an offset past the end, validation drops counted only in logs, climate windows older than the latest rows, and an interior generic search that does not match Arabic titles.

Inference: the cases share one cause, which is the absence of a written completeness vocabulary and failure-semantics policy; the decision issues for these are children of this epic.

Assumption: the response contract tolerates added fields under `metadata`, as the discovery module comment states it does; the decision child confirms this.""",
evidence=["`crates/tn-mcp-common/src/envelope.rs:370-385` — doc comment describing five of seven call sites dropping freshness and stamping the call time.",
"`crates/tn-mcp-common/src/discovery.rs:100-132` — search-hit carrier with portal, `retrieved_at` and caveats.",
"`docs/01-program/COMPATIBILITY.md` — the compatibility policy that holds the response contract (the failure-semantics policy child extends it).",
"Child issues of this epic — each cites its own test or code location."],
gap_and_impact="Callers (AI clients and the people behind them) receive answers that look complete when they are not. For a statistics and open-data product that is a correctness failure, not a cosmetic one: an analyst can publish a figure based on a partial answer. The impact grows with the number of server families because each repeats the pattern.",
tasks=[],
acceptance=["The completeness and failure-semantics decision is recorded and documented in the compatibility document, and every child bug is closed with a regression test.",
"A test or documented table shows each server family using the same completeness fields and the same paging signals.",
"All child issues of this epic are closed."],
dependencies_note="The decision child on the completeness vocabulary, failure semantics, continuation model and error kinds should be taken before the engineering children that add fields, so that the fields are named once. The bug children that only correct a false statement can proceed in parallel.",
risks_tradeoffs="New fields change the tool output contract; the compatibility policy governs how. Adding caveats lengthens results and interacts with the response-size budget decision. Not doing this leaves silent partial answers in production use.")

w("I-004",
outcome="Every data-bearing result states where and when its data came from, its true cache age, the quality signals the project commits to and, once Legal Counsel has reviewed them, the reuse terms of the source. A caller can cite the source, judge freshness and see what conditions apply before reusing a figure.",
priority_rationale="P1: results currently relay public-sector data with a producer and retrieval time but without a recorded licence per source, and the reuse terms of several publishers are missing or ambiguous in the audit records. A wrong stamp on a cached answer (the call time instead of the original retrieval time) is a correctness issue, and reuse terms are a legal-review dependency with an owner outside engineering.",
current_state="""Observed: results carry a `source` block with a portal and `retrieved_at` (`crates/tn-mcp-common/src/envelope.rs:274-283`). The doc comment at `crates/tn-mcp-common/src/envelope.rs:370-385` records that some call sites stamped the current time on cached data. Search hits carry portal, retrieval time and caveats (`crates/tn-mcp-common/src/discovery.rs:100-132`).

Observed: the outbound allowlist holds API hosts plus a list of resource-download hosts (`crates/tn-http/src/allowlist.rs:76-90`), including municipal and third-party sites. No file in the audited tree was identified as a register of reuse terms per host; the children include the creation of one.

Observed: the README licence section is cited by a child as naming a single licence label for all sources.

Inference: the date vocabulary conflates the source's declared period, the source's own update time and the retrieval time, because the envelope has one `retrieved_at` and per-tool ad hoc period text.

Assumption: licence terms differ per publisher and per resource host; this has not been verified here, and legal conclusions are not drawn. Legal review is a task for Legal Counsel.

The epic coordinates four decision children (quality signals, date vocabulary, legal review, source combination and paid capability rule) and engineering and documentation children that depend on them.""",
evidence=["`crates/tn-mcp-common/src/envelope.rs:274-283` — the provenance record with `retrieved_at`.",
"`crates/tn-mcp-common/src/envelope.rs:370-385` — comment describing call-time stamping of cached data.",
"`crates/tn-mcp-common/src/discovery.rs:100-132` — search-hit provenance and caveats.",
"`crates/tn-http/src/allowlist.rs:76-90` — resource-download hosts, each of which has publisher-specific terms to be reviewed.",
"`README.md` — licence section referred to by the documentation child."],
gap_and_impact="Users cannot see the licence, the producer's last update or whether a result came from cache without reading documentation, and a downstream user may reuse data without knowing the conditions. The risk is to users and to the project's standing as a faithful relay; any legal consequence is for Legal Counsel to assess.",
tasks=[],
acceptance=["The date vocabulary and quality-signal decisions are recorded, and a documented result envelope names source period, source update time and retrieval time separately.",
"A reuse-conditions register exists that covers every served source and every allowlisted resource host, reviewed by Legal Counsel, and a test fails when an allowlisted host has no register entry.",
"A test shows a cache hit reporting the original retrieval time or a cache-age caveat.",
"All child issues of this epic are closed."],
dependencies_note="The legal review child gates the content of the register and the README licence text; the date vocabulary decision gates the engineering children that add period and update fields. Both decisions precede their engineering children.",
risks_tradeoffs="More metadata lengthens results and uses the caller's context budget; the response-size decision interacts. No legal conclusion is drawn in this issue. Not doing this leaves attribution and freshness to the reader's guess.")

w("I-005",
outcome="Merged cells, hidden sheets, year-label headers, legacy Arabic encodings, decimal commas, cells cut at the size limit and dropped rows are either read correctly or reported to the caller as caveats, and each case has a regression fixture. A table read from a portal file never differs from the file without the result saying so.",
priority_rationale="P1: spreadsheets and CSV files are the main way Tunisian publishers release statistics, and a silently misread number, header or encoding yields a plausible but wrong answer; two children are P1 bugs and a third covers number and date misreads.",
current_state="""Observed: `crates/tn-tabular/` holds format detection, a table type, size limits and readers (`src/parse.rs`, `src/table.rs`, `src/limits.rs`, `src/pdf.rs`, `src/pdf_guard.rs`). Limits have a default and a preview configuration (`crates/tn-tabular/src/limits.rs:55-90`).

Observed: fuzz targets exist for CSV, XLS and XLSX parsing (`fuzz/fuzz_targets/tabular_csv.rs`, `tabular_xls.rs`, `tabular_xlsx.rs`); they test for crashes, not for fidelity.

Observed from audit records and child issues: header detection, merged label cells, hidden or unreadable sheets, year-label headers, Arabic encodings, decimal commas, cell truncation, digit grouping, date serials and integer floats were each identified as cases where the reader alters or drops content without a caveat, and column-name resolution has defects with control characters and count columns.

Inference: fidelity cases cannot be tested with generated input alone; the validation child asks for recorded real-portal fixtures.

Not established: how often each layout occurs across all portal files; the fixtures child measures coverage.

The epic coordinates reader fixes, caveat plumbing and fixtures; the caveat model depends on the completeness decision in the truthful-results epic.""",
evidence=["`crates/tn-tabular/src/limits.rs:55-90` — default and preview limits for tabular reads.",
"`crates/tn-tabular/src/parse.rs` — the reader code the children modify.",
"`fuzz/fuzz_targets/tabular_csv.rs`, `fuzz/fuzz_targets/tabular_xls.rs`, `fuzz/fuzz_targets/tabular_xlsx.rs` — crash-oriented fuzz targets only.",
"Child issues of this epic — each cites the code and the observed misread."],
gap_and_impact="A caller asking for a figure from a workbook can receive a value taken from a merged label, a hidden sheet, a mis-decoded Arabic header or a number whose decimal comma was read as a thousands separator. The error is silent. The impact falls on every analyst and AI client using row tools on portal files.",
tasks=[],
acceptance=["Each child bug is closed with a regression test that fails before the fix and passes after.",
"The recorded-fixtures child lands fixtures for Arabic encodings and the workbook layouts the publishers use, and the test suite reads them offline.",
"All child issues of this epic are closed."],
dependencies_note="The caveat fields used by these readers follow the completeness vocabulary decided in the truthful-results epic; reader fixes that simply correct a value do not need to wait.",
risks_tradeoffs="Reporting more caveats makes results longer; correcting a heuristic may change values callers saw earlier, which the compatibility policy governs. Recorded fixtures may carry publisher data whose reuse terms need to be checked by Legal Counsel before they are committed.")

w("I-006",
outcome="Each source adapter publishes its capabilities and limitations under one written contract, a machine-checked source register records ownership, access method, format, cadence, limits and last verification date, and schema or markup drift is signalled the same way by every adapter. A maintainer can see from one place which sources are healthy, which are parked and when each was last verified.",
priority_rationale="P2: the servers work today, but drift on a portal currently surfaces differently per family and a drift report can be absorbed silently; the work reduces the chance of undetected breakage without being a user-facing defect by itself.",
current_state="""Observed: drift handling is spread across several crates: `crates/tn-cache/src/cache.rs` and `policy.rs`, `crates/tn-ckan-client/src/capabilities.rs`, and the server crates `crates/tn-ckan-server/src/{climate,runtime,resource_map,profile,agri,places,server}.rs` all mention drift. The pinned resource maps carry a validation date and a helper computes days since validation (`crates/tn-ckan-server/src/resource_map.rs:205`).

Observed from the open-items issue #93: the transport portal had not answered since 2026-10-12, so its pinned map is stale and answers carry a stale-map caveat; a drift workflow exists (`.github/workflows/portal-drift.yml`) but cannot produce a verdict while Actions runs no jobs.

Observed from audit records: the interior HTML crawl emits no drift signal, some signal kinds have no emitter, drift baseline writes are not safe across processes and a reported drift can be absorbed into the baseline.

Inference: without one contract, each adapter decides what it reports and which limits it states, so a new adapter copies the nearest sibling.

Not established: the real behaviour of the portals today; several `.tn` government hosts were unreachable from the audit environment, which is a limitation of the audit and not evidence about the portals.""",
evidence=["`crates/tn-ckan-server/src/resource_map.rs:205` — the helper that computes days since a pinned map was validated.",
"`crates/tn-ckan-client/src/capabilities.rs` — detected portal capabilities (drift-related).",
"`.github/workflows/portal-drift.yml` — scheduled drift workflow, currently without a verdict while Actions runs no jobs.",
"Existing issue #93 — transport portal unreachable since 2026-10-12; stale-map caveat.",
"`docs/04-ops-reference/PORTAL-MATRIX.md` — the existing per-portal matrix the register would make machine-checked."],
gap_and_impact="A change in a portal's schema or markup can alter or break results before anyone is told, and the project cannot show which sources it has verified recently. The impact is moderate and falls on maintainers first, then users when a silent parse change alters results.",
tasks=[],
acceptance=["A written source-adapter contract exists with per-family capability descriptors and a per-source lifecycle table.",
"A test fails when a served source has no register entry or a register entry has no verification date.",
"A test shows every drift signal kind has an emitter and that the interior server emits drift signals.",
"All child issues of this epic are closed."],
dependencies_note="The register and the contract should be written before the uniform drift detection so that drift signals refer to register entries. The drift workflow needs a running CI to produce its verdict.",
risks_tradeoffs="A machine-checked register adds maintenance for each source; allowing it to go stale would be worse than not having one, so a freshness check on verification dates is part of the design. Live verification of portals is opt-in only and read-only.")

w("I-008",
outcome="The remote Streamable HTTP edge has a recorded identity and authorization model, credentials that can be reloaded or revoked without restart, decided abuse limits and structured security audit events, with tests that exercise abuse over the wire. A maintainer can state who may call, how a leaked token is removed and how abuse is detected.",
priority_rationale="P2: the data served is public and the tools are read-only, so confidentiality impact is limited, but the identity model is undecided, a leaked token needs a restart to remove and there is no attributable audit trail; the risk is rated Medium. It rises if the owner decides a public deployment is intended.",
current_state="""Observed: the remote edge authenticates with a shared token or, in public mode, with none. A failed check logs the reason without returning it, then a single limiter is charged for every authenticated request (`crates/tn-mcp-remote/src/serve.rs:460-470`). The security model states the limits are global rather than per client, because behind a proxy every request looks the same (`docs/01-program/SECURITY-MODEL.md:31`).

Observed: the body-timeout wrapper bounds gaps between frames, not the total time of a body (`crates/tn-mcp-remote/src/slow.rs:55-64`), so a client that trickles bytes can hold a connection slot.

Observed: the hosted example configuration sets `TN_MCP_TOKEN=replace-me-with-openssl-rand-hex-32` (`examples/hosted/env.example:40-46`); the open-items issue #93 records that low-variety tokens are refused, and a child checks whether this placeholder is accepted.

Observed from #93: a token can come from `TN_MCP_TOKEN_FILE`, but a throttle on failed authentication, sampling of 401 log lines and rotation without restarts are missing.

Inference: without audit events, abuse cannot be attributed.

Assumption: whether the remote mode is exposed to untrusted callers is a deployment decision outside this repository; hosting design is out of scope here.""",
evidence=["`crates/tn-mcp-remote/src/serve.rs:460-470` — failed-auth path logs the reason, then one limiter is charged for all callers.",
"`crates/tn-mcp-remote/src/slow.rs:55-64` — body timeout wrapper that polls frames.",
"`examples/hosted/env.example:40-46` — placeholder token value in the hosted example.",
"`docs/01-program/SECURITY-MODEL.md:31` — documents the global, not per-client, limits and the 512-connection cap.",
"Existing issue #57 (OAuth 2.1) and #93 (remote-edge items not done)."],
gap_and_impact="One anonymous or token-holding caller can use the shared limit and starve others, a leaked token cannot be removed individually without a restart, and no record lets an operator investigate abuse. The impact is on operators and on every user of a shared endpoint.",
tasks=[],
acceptance=["The identity, authorization, abuse-prevention and audit decisions are each recorded by their owners, and the existing issue #57 is updated to match.",
"A test shows a removed or rotated token is refused without restarting the process.",
"The remote-edge protocol-abuse test suite passes and covers wrong tokens, Origin and Host, rate limits, concurrency, drain and trickling bodies.",
"All child issues of this epic are closed."],
dependencies_note="The four decision children come first; the credential reload, throttle, audit and rate-limit engineering follows whichever model is chosen. The tests child can start on behaviours that hold in every model.",
risks_tradeoffs="Per-caller limits behind a proxy depend on trusted forwarding headers, which are a deployment assumption. Adding audit events adds retained personal data (addresses), so the data-handling statement must cover it. Not doing this leaves a shared bearer as the only control.")

w("I-009",
outcome="Hostile spreadsheet, PDF and XML inputs stay within documented memory and time bounds under a decided isolation model, untrusted text is sanitised on every success path, and the download allowlist and redirect handling admit only trusted hosts. A maintainer can show for each parser what happens to an oversized or malicious input.",
priority_rationale="P1: portal content is untrusted input parsed in-process, an allocation abort or a deep tree can end the server process, and the resource-download allowlist includes dead or third-party-controlled hosts; several children are P1 bugs.",
current_state="""Observed: parsing runs on the blocking pool under a semaphore and deadline (`crates/tn-mcp-common/src/blocking.rs:109-135`). The security model states parsing runs two files at a time with a 30 s deadline (`docs/01-program/SECURITY-MODEL.md:31`). A parse that outlives its caller can keep holding a parse slot (child bug).

Observed: the PDF guard lives in `crates/tn-tabular/src/pdf_guard.rs`; fuzz targets cover INS XML, interior HTML, PDF text and the tabular formats (`fuzz/fuzz_targets/`), but not every INS parser (series and borders are named by a child).

Observed: the resource-download allowlist (`crates/tn-http/src/allowlist.rs:81-90`) includes `openbaladiati.tn`, `app.openbaladiati.tn`, two municipal sites, `www.marchespublics.gov.tn` and `www.cmam.tn`; a child states some of these are dead or third-party-controlled. Issue #68 item 13 records that only a child process contains an allocation abort and the parser-isolation decision is open.

Inference: in-process guards cannot stop an allocation abort, so the isolation decision determines the other bound children.

Not established: whether proxy environment variables bypass the public-address DNS guard; the investigation child determines it.""",
evidence=["`crates/tn-mcp-common/src/blocking.rs:109-135` — semaphore slot, deadline and `spawn_blocking` wrapper.",
"`crates/tn-http/src/allowlist.rs:81-90` — resource-download host list.",
"`crates/tn-tabular/src/pdf_guard.rs` — in-process PDF guard whose memory model a child ties to library versions.",
"`fuzz/fuzz_targets/ins_xml.rs`, `fuzz/fuzz_targets/pdf_text.rs`, `fuzz/fuzz_targets/tabular_xlsx.rs` — existing fuzz coverage.",
"`docs/01-program/SECURITY-MODEL.md:31` — documented parse limits.",
"Existing issue #68 item 13 — parser isolation decision unticked."],
gap_and_impact="A hostile or merely broken file can abort the process, hold resources or be fetched from a host the project no longer trusts. As the servers run for AI clients, one crash interrupts every session sharing that process. The data is public and tools are read-only, so the impact is availability and integrity of results rather than confidentiality.",
tasks=[],
acceptance=["The parser-isolation decision is recorded and each bound-related child bug is closed with a test that feeds a hostile input and observes the documented bound.",
"A test fails when the download allowlist contains a host that the project does not list as trusted, and the dead and third-party hosts are removed or justified.",
"A test shows a redirect-hop limit or unfollowed 3xx response is returned as an error and not as a resource body.",
"All child issues of this epic are closed."],
dependencies_note="The parser-isolation decision gates how the memory and time bound children are fixed; allowlist and redirect fixes are independent of it. The proxy-bypass investigation may add a child.",
risks_tradeoffs="Process isolation adds complexity and portability cost, especially on Windows; in-process guards are simpler but cannot contain an allocation abort. Removing hosts from the allowlist may make some resources unreadable, which should be reported as a clear refusal. All checks remain read-only and never disable TLS verification.")

w("I-010",
outcome="Legal Counsel decides the personal-data posture for portal rows relayed to AI clients, a dated register classifies the portal columns that may hold person-level data, and, only if the posture requires it, one central hook omits or masks designated columns in every row-returning tool. The operator data-handling statement is tracked under the security-governance epic.",
priority_rationale="P1: row tools relay portal data verbatim to an AI client, and whether any dataset holds person-level values has not been established; the decision is a legal one and gates the engineering work, so it needs an early owner decision even though no leak has been shown.",
current_state="""Observed: row-returning tools in `crates/tn-ckan-server/src/rows.rs` and `crates/tn-tabular/src/mcp.rs` return rows as published by the portal.

Observed: a search for 'personal', 'PII' and 'NOTICE' in `docs/01-program/SECURITY-MODEL.md` found no match, so the security model does not state a personal-data posture (command: `grep -n "personal\\|PII" docs/01-program/SECURITY-MODEL.md`, no output).

Not established: which portal datasets or columns hold names, identifiers or contact details of natural persons; no dated register exists and the investigation child creates one. Not established: any legal classification; Legal Counsel owns that.

Inference: because rows are relayed to an AI client, any person-level column reaches a third-party model provider chosen by the user.

Assumption: portal data is published by public bodies; whether its publication lawfully allows further relay is a legal question, not answered here.

The epic has three children: the posture decision, the register investigation and a conditional engineering hook.""",
evidence=["`crates/tn-ckan-server/src/rows.rs` — row-returning tool code that relays rows.",
"`crates/tn-tabular/src/mcp.rs` — tabular row tools.",
"Command run: `grep -n \"personal\\|PII\" docs/01-program/SECURITY-MODEL.md` printed nothing.",
"`docs/01-program/SECURITY-MODEL.md:31` — the abuse and containment row; no personal-data row."],
gap_and_impact="Without a posture and a register, the project cannot say whether relaying a row exposes personal data and cannot honour a decision to omit it. The impact is a possible privacy and legal exposure for users and for the project, to be assessed by qualified legal review; this issue does not draw legal conclusions.",
tasks=[],
acceptance=["The personal-data posture is recorded by Legal Counsel in the repository's decision records.",
"The dated register of person-level columns exists with its method and coverage stated.",
"If the posture requires it, a test shows a designated column omitted or masked in every row-returning tool; otherwise the decision records that no hook is needed.",
"All child issues of this epic are closed."],
dependencies_note="The posture decision comes first; the register investigation can run in parallel because its output informs the decision; the hook is conditional on the decision.",
risks_tradeoffs="Masking changes data fidelity and may conflict with the faithful-results goals; not masking may carry legal risk, which Legal Counsel assesses. Register coverage will be partial, since portals hold many datasets, and that limit must be stated.")

w("I-070",
outcome="The repository holds a signed-off threat model per MCP capability, a data-handling statement that says what the servers keep, log and cache, and an incident-response runbook for credential compromise, public-mode abuse and vulnerable releases. A maintainer or operator can find what is protected, from whom and what to do when it fails.",
priority_rationale="P2: security controls exist in code and are described in `docs/01-program/SECURITY-MODEL.md`, but no signed-off threat model, data-handling statement or incident runbook was found; the related risk R-08 is rated Medium.",
current_state="""Observed: `SECURITY.md` and `docs/01-program/SECURITY-MODEL.md` exist; the model states controls as table rows, including the remote edge limits and parse bounds (`docs/01-program/SECURITY-MODEL.md:31`). `docs/04-ops-reference/` holds `OPERATIONS.md`, `OBSERVABILITY.md`, `DEPLOYMENT.md` and `RELEASE.md`.

Observed: no document in the audited tree was identified as a data-handling statement of what the servers keep, log and cache, or as an incident runbook. A grep of the security model for personal-data terms returned nothing.

Observed: the remote edge has the weaknesses listed in the remote-edge epic: a shared token, a single limiter and no audit trail (`crates/tn-mcp-remote/src/serve.rs:460-470`).

Inference: operators of the remote mode cannot tell what is retained (disk cache, logs, token file) without reading code, and a leaked token has no documented response.

Assumption: operators are responsible for infrastructure; this issue states application-level requirements only.

Not established: sign-off by the Security Owner; no sign-off record was found.""",
evidence=["`docs/01-program/SECURITY-MODEL.md:31` — the existing controls table row.",
"`SECURITY.md` — the reporting policy; a child extends it to pinned-certificate profiles and trust anchors.",
"`crates/tn-mcp-remote/src/serve.rs:460-470` — remote auth and limiter path that a threat model and runbook must cover.",
"`docs/04-ops-reference/OPERATIONS.md` — existing operations reference to which a runbook links.",
"Risk R-08 in the audit risk register — remote edge with shared bearer, one bucket, no audit or revocation."],
gap_and_impact="Without these documents, security work is judged against an implicit model, operators cannot assess what the servers retain, and a credential compromise or a vulnerable release has no agreed response. The impact is on operators and on the maintainers' ability to respond consistently.",
tasks=[],
acceptance=["A threat model document exists listing assets, threat actors, trust boundaries and abuse cases for each MCP capability and records the Security Owner's sign-off.",
"A data-handling statement exists naming what the servers keep, log and cache and which controls operators must provide.",
"An incident runbook exists covering credential compromise, public-mode abuse and a vulnerable release.",
"All child issues of this epic are closed."],
dependencies_note="The threat model should follow the remote-edge identity and abuse decisions where they change trust boundaries; the data-handling statement should align with the personal-data posture decided under the personal-data epic.",
risks_tradeoffs="Documents that are not kept true are worse than none, so each needs an owner and a review trigger; a signed-off model may bind the project to controls it later cannot afford. Not doing this keeps security knowledge in code and memory. Hosting and infrastructure design are not covered.")
