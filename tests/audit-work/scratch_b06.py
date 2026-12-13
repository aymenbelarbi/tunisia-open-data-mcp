import json
D="/tmp/claude-0/s/915362962993/scratchpad/audit/gh/issues/"
def w(d):
    json.dump(d,open(D+d["key"]+".json","w"),indent=1,ensure_ascii=False)

w(dict(key="I-041",
outcome="The Product Owner records, for each information type the servers relay (catalogue metadata, parsed file contents, statistics series, pinned resource maps), the oldest an answer may be before it must be refreshed or caveated. The Technical Lead can then check every cache window and grace period against that table. The decision is recorded in the repository's cache policy document and in the proposed decision record on caching.",
priority_rationale="P2: the current windows work and stale values are labelled, so nothing is failing; but without a stated requirement the caching work in the same milestone (refresh deadlines, skipping uncached metadata calls, paging reuse) has no target to be judged against, and the risk of cached answers being read as fresh is rated Medium.",
current_state="""Cache windows exist and are documented per surface, but none is derived from a stated freshness requirement.

- Parsed tabular files: 24 h fresh plus 24 h stale grace. INS catalogue: 24 h plus 12 h. Crawl indices: 12 h plus 12 h (`crates/tn-cache/src/policy.rs:146-199`).
- INS observations and CKAN metadata and rows are never cached. The INS exclusion follows the specification rule that portal downtime must fail clearly (`docs/02-server-specs/MCP-03-ins-dataportal-3.md:138-143`).
- The policy table gives one-line reasons per surface (`docs/05-architecture/state-and-cache-policy.md:89-117`).
- The strategy is uniform: a fixed time-to-live plus stale-on-failure. A grep for etag, if-none-match and if-modified-since over crates and servers returned nothing, so no conditional revalidation exists.
- No benchmark harness or measured change rate exists in the repository, so the windows are not evidence-derived. Inference: they are reasonable defaults.
- Fact from the prior caching analysis: a cached statistic can be up to 48 h old (24 h plus grace) and the caller sees an age only when the value is stale, not on a fresh hit.
- The owner has settled only that catalogue metadata and INS observations are live.
- Assumption: portal files may change faster than 24 h for some datasets; this is not measured.""",
evidence=["`crates/tn-cache/src/policy.rs:146-199` — presets with the TTL and grace values for parsed files, INS catalogue and crawl indices",
"`docs/05-architecture/state-and-cache-policy.md:89-117` — per-surface TTL table with a one-line reason each",
"`docs/02-server-specs/MCP-03-ins-dataportal-3.md:138-143` — spec rule that INS downtime must fail clearly and not serve stale observations silently",
"`grep -rniE 'etag|if-none-match|if-modified-since' crates servers --include=*.rs` — no output: no conditional revalidation anywhere",
"`grep -rniE 'benchmark|criterion|load test' --include=*.rs --include=Cargo.toml crates servers fuzz` — only unrelated comment matches: no measured cost or change rate exists to derive windows from"],
gap_and_impact="There is no recorded requirement saying how old a statistic, a file parse or a catalogue entry may be before a user should be warned. The windows therefore cannot be tested or tuned, and a long window cannot be justified or shortened on evidence. The impact is on users who cite a retrieved answer as current and on maintainers who must choose windows by guesswork; it is a decision gap, not a defect in the code.",
tasks=["Prepare a table of information types (catalogue metadata, parsed file contents, statistics series, pinned resource maps, crawl indices) with today's TTL and grace taken from the policy presets.",
"For each type, list the options the owner can choose between: a maximum acceptable age, a visible-age caveat only, or revalidation against the portal's last-modified value, with the consequence of each for portal load and staleness.",
"List what evidence the owner needs and who gathers it (portal update cadence per dataset class is measured by the cadence investigation, not assumed here).",
"The Product Owner chooses a maximum acceptable age per information type, or states that none is required and why.",
"Record the decision in the cache policy document as a table of type, maximum age, evidence and resulting window, and update the proposed decision record on caching.",
"State that any later change of a window must cite the table."],
acceptance=["`docs/05-architecture/state-and-cache-policy.md` contains a section listing, for each information type, the maximum acceptable age, the evidence for it and the resulting TTL and grace, signed off by the Product Owner.",
"The proposed decision record on caching is updated by its owner to reflect the chosen option.",
"Each preset in `crates/tn-cache/src/policy.rs` is either shown to match the table or a follow-up issue for the mismatch is linked from the section."],
dependencies_note="This decision feeds the refresh-deadline, uncached-metadata and paging-reuse engineering issues in the same milestone. It does not depend on them. Cadence measurements, if the owner wants evidence-based ages, come from the separate source-cadence investigation.",
risks_tradeoffs="Assumption: shorter windows increase portal load, and the per-host rate limiters already protect portals. A strict age requirement may force conditional requests or live reads, which raises latency; a loose one keeps cost low but relies on the age caveat being visible. Not deciding keeps today's windows but leaves them unjustified."))

w(dict(key="I-043",
outcome="The Data Steward decides whether an operator must be able to stop the servers relaying a specific dataset or resource (for example after a takedown request or a finding of personal data) without shipping a release. If yes, the decision names the control, who may use it and the audit it leaves. The result is recorded in the security model or compatibility document.",
priority_rationale="P3: no incident or finding of unsuitable content exists today and all content is already public on the portals, so the exposure is hypothetical; the decision is cheap to take and unblocks a later control if the Data Steward wants one.",
current_state="""The generic tools reach whatever a configured portal publishes.

- `get_dataset_metadata`, `get_resource_schema`, `query_tabular_dataset`, `read_tabular_resource`, `read_pdf_resource` and `fetch` accept any dataset name or resource identifier on the chosen portal (`crates/tn-ckan-server/src/server.rs`). Filter columns, sort and fields are free strings (`crates/tn-ckan-server/src/rows.rs:215-252`).
- Connectors are constrained: portals are a closed enum (`crates/tn-ckan-server/src/profile.rs:17-79`) and each client carries a host allowlist on default ports (`crates/tn-http/src/allowlist.rs:60-100`). The tool surface is pinned by a golden file.
- Only the climate, agriculture, transport and culture tools read pinned resource identifiers from resource maps (`docs/01-program/COMPATIBILITY.md:391-397`).
- No allowlist or deny list of datasets or columns exists and no document decides whether the family serves everything a portal publishes. Today, excluding an item needs a code change and a release.
- Fact: the repository records no personal-data classification (see the separate personal-data decision issues). Assumption: all relayed content is public upstream, which is why the question was never forced.""",
evidence=["`crates/tn-ckan-server/src/profile.rs:17-79` — the portal set is a compiled-in enum with no run-time registration",
"`crates/tn-http/src/allowlist.rs:60-100` — API and resource host allowlists; connector control exists, dataset control does not",
"`crates/tn-ckan-server/src/rows.rs:215-252` — filter columns, fields and sort are caller-supplied strings",
"`docs/01-program/SECURITY-MODEL.md:11-16` — principles of least privilege and explicit allowlists, silent on dataset-level exclusion",
"`docs/01-program/COMPATIBILITY.md:391-397` — pinned resource maps cover only the dedicated tools"],
gap_and_impact="Nobody has decided whether the family must be able to withdraw an item on request. If a dataset is later found to hold personal or sensitive content, or a publisher asks for removal, the only remedy is a code change and a release, which may be slow. The impact is on operator response time and on the project's ability to honour a legitimate request; it matters only if such a request arises.",
tasks=["Describe the situations in which withdrawal could be needed (publisher request, finding of personal data, wrong or dead host) and who would raise them.",
"Prepare the options with consequences: no dataset-level control because the portal is the system of record; an operator-supplied deny list of dataset or resource identifiers read at startup; or a committed list changed through a normal review. For each, state response time, audit trail and test cost.",
"Note which entry points would need to enforce a list (the tools above plus search results) and that refusal must happen before any upstream request.",
"The Data Steward decides. Legal questions about obligations to withdraw go to qualified legal review with Legal Counsel as owner.",
"Record the decision and its revisit trigger in the security model or compatibility document, and update the proposed decision record on caching and history by its owner."],
acceptance=["`docs/01-program/SECURITY-MODEL.md` or `docs/01-program/COMPATIBILITY.md` states the Data Steward's decision on dataset withdrawal and its revisit trigger.",
"If an exclusion mechanism is chosen, a follow-up engineering issue exists that requires a test showing an excluded identifier is refused before any upstream request.",
"If no mechanism is chosen, the document says why upstream is treated as the system of record."],
dependencies_note="The personal-data posture decision and the survey of person-level columns inform this choice but need not finish first; the tasks hold whichever way those go.",
risks_tradeoffs="Assumption: an operator-editable list adds an input that must itself be validated and could be used to hide data; a code-reviewed list is slower but auditable. Not deciding leaves the release-only remedy. Any mechanism must stay read-only towards portals and must not add hosting or deployment design."))

w(dict(key="I-048",
outcome="The Product Owner approves or replaces the proposal to class tool calls by workload (for example interactive, bulk, background), sets a provisional latency and capacity objective per class labelled unmeasured until a run exists, states acceptable degradation and which classes are protected under overload, and names the representative agent workflows with a call-count budget each. The result is recorded in a repository document linked from the testing strategy.",
priority_rationale="P2: no number exists that any test or benchmark could pass or fail, and several later performance and admission-control issues are blocked on these objectives; the servers work today, so it is not P1.",
current_state="""No document defines workload classes, expected data volumes, latency targets or a latency budget.

- `docs/01-program/TESTING-STRATEGY.md:5-26` records that load is deliberately not tested because no deployment target exists to size against.
- Every tool runs under the same 600 s deadline (`crates/tn-mcp-common/src/instrument.rs:139`) and the same two parse slots; there are no queues or priorities.
- Tools cover lookups, catalogue search, filtered row reads, file reads and proximity lookups; aggregation, joins and statistics are deliberately not offered, a choice not recorded as scope.
- Existing controls under load: rate limits, the deadline, budgets, a connection cap (`crates/tn-mcp-remote/src/serve.rs:305`) and stale serving. Heavy operations are not isolated from light ones.
- No representative agent workflow set exists. Code paths show three or more calls from search to rows and duplicated metadata reads (inference, not measured).
- Open issue #68 item 15 asks the per-call deadline question and #83 asserts latency against budgets that are not yet defined.
- A technical-debt item records that benchmarks and objectives are absent ([[TD:U13-D03]]).""",
evidence=["`docs/01-program/TESTING-STRATEGY.md:5-26` — load testing declared absent by decision, no objectives",
"`crates/tn-mcp-common/src/instrument.rs:139` — a single ten-minute TOOL_DEADLINE for every tool",
"`crates/tn-mcp-remote/src/serve.rs:305` — connection cap, the only capacity control at the edge",
"`crates/tn-mcp-remote/src/serve.rs:222-225` — one non-keyed rate limiter, a single shared bucket",
"`grep -rniE 'benchmark|criterion|load test' --include=*.rs --include=Cargo.toml crates servers fuzz` — only unrelated matches: no measurement base exists",
"Open issues #68 (item 15) and #83 — owner decision and a latency exit criterion that both lack defined budgets"],
gap_and_impact="Without agreed classes and objectives no measurement can pass or fail, overload behaviour is unspecified, and nobody can say how many tool calls a normal task should cost. The impact falls on the benchmark, admission-control and evaluation work that depends on these numbers, and on users who see inconsistent latency between cheap and heavy calls.",
tasks=["Draft the class list from the tool inventory (lookup, catalogue search, row query, file read, INS observation read, fan-out discovery) with input bounds and expected response size, marking each figure as unmeasured.",
"Draft per-class provisional objectives for cold and warm calls, with a named owner, and state the acceptable degradation and the order in which classes are protected under overload. Target numbers are set by the owner; none are invented here.",
"List the representative agent workflows (data discovery to rows, INS indicator comparison, geographic lookup, PDF reading) with the expected tool sequence and a call-count budget for each.",
"The Product Owner approves or replaces the proposal, or decides that a single class is intended and says why.",
"Record the result in a repository document, link it from the testing strategy and from #83, and update the proposed decision record on performance by its owner."],
acceptance=["A repository document states, per workload class, input bounds, expected response size and a latency objective for cold and warm calls with a named owner, each marked unmeasured until a run exists.",
"The same document states acceptable degradation and the protection order under overload, or states that a single class is intended and why.",
"A checked-in list of named workflows gives the expected tool sequence and a call-count budget for each.",
"`docs/01-program/TESTING-STRATEGY.md` and #83 link to the document."],
dependencies_note="Blocked by the product definition decision, because the supported workload classes depend on what the product is and which analytical operations are in scope. The per-call deadline decision is separate and may proceed in parallel.",
risks_tradeoffs="Assumption: published objectives without measurement can read as assurance, hence the unmeasured label. Classes add design and test cost; a single class keeps the surface simple but leaves heavy calls able to starve light ones. Infrastructure sizing remains out of scope; objectives here are application-level only."))

w(dict(key="I-049",
outcome="The Technical Lead chooses the per-call deadline a client can rely on, or one per operation class, and derives from it the overall retry budget, fan-out limits and the point at which a partial or stale result is returned instead of waiting. The numbers are recorded in #68 item 15 and in a repository document.",
priority_rationale="P2: today's independent constants can make a call run for many minutes while a typical client has already given up, which wastes portal capacity; however no incident is recorded and the choice needs owner input on client behaviour.",
current_state="""Deadlines are independent constants that were not derived from one client-visible budget.

- Tool call deadline 600 s (`crates/tn-mcp-common/src/instrument.rs:139`).
- Outbound connect 10 s and request 60 s, 180 s for the INS host (`crates/tn-http/src/client.rs:108-125`, `crates/tn-http/src/rate.rs:241-251`).
- Retry: five attempts, 250 ms to 8 s backoff, retry-after honoured up to 30 s (`crates/tn-http/src/retry.rs:36-52`). The retry loop has an attempt count but no elapsed-time bound (`crates/tn-http/src/client.rs:426-475`).
- Arithmetic from the constants: five attempts of 180 s plus backoff exceed the 600 s deadline for INS (review [[CR:X2-F03]]).
- A stale cached value is served only after the full refresh fails, with no timeout around the refresh (review [[CR:X2-F04]]).
- Partial results exist only in the deep search (20 s per portal, `crates/tn-ckan-server/src/server.rs:1477`) and the administrative-divisions assembly. The deep search names omitted portals only in the log.
- #68 item 15 asks what deadline a client can rely on and is open. Whether real clients time out before ten minutes is not established.""",
evidence=["`crates/tn-mcp-common/src/instrument.rs:139` — TOOL_DEADLINE is 600 s",
"`crates/tn-http/src/client.rs:108-125` — default connect 10 s and request 60 s",
"`crates/tn-http/src/rate.rs:241-251` — INS request timeout 180 s with a recorded reason",
"`crates/tn-http/src/retry.rs:36-52` — default retry policy: five attempts, 250 ms to 8 s",
"`crates/tn-http/src/client.rs:426-475` — retry loop with no overall elapsed bound",
"`crates/tn-ckan-server/src/server.rs:1477` — 20 s deep-search budget per portal",
"`crates/tn-ckan-server/src/server.rs::one_hanging_portal_costs_search_its_budget_not_more` — shows a hanging portal costs the search its budget and no more",
"Open issue #68 item 15 — the deadline question is unanswered"],
gap_and_impact="No document states how long a client may wait, so retry, fan-out and partial-result budgets cannot be derived and are inconsistent. A client with a short timeout sees failure while the server keeps spending portal capacity for minutes. The decision also settles whether a partial answer may be returned earlier, which affects data-correctness expectations of AI clients.",
tasks=["List every deadline and budget in code with its value and what it bounds, as the starting inventory.",
"Gather what is known about client timeouts and the protocol's guidance; record what is not established.",
"Prepare options: one global deadline with progress notifications, or per-class budgets (lookup, listing, file read, INS observation), with the consequence of each, including that shorter budgets fail slow INS calls that succeed today.",
"The Technical Lead chooses the number or numbers; this issue sets none.",
"Derive and write down the overall retry time budget, the fan-out per-source budget and the rule 'return what answered within the budget, labelled partial, and a stale value as soon as the budget is spent'.",
"Record the decision in #68 item 15 and a repository document, then open or update the engineering issues that implement each derived budget."],
acceptance=["#68 item 15 records the chosen deadline value or per-class values and the date of the decision.",
"A repository document states the deadline, the derived retry budget, fan-out budget and partial-result rule.",
"Each follow-up engineering issue (retry budget, refresh deadline, fan-out caps) cites that document and names a test that proves consistency with it."],
dependencies_note="Feeds the retry-budget, cache-refresh-deadline, fan-out and admission-control issues, and the worst-case CPU and memory measurement. It is independent of the workload-class decision but should use the same class names if that decision lands first.",
risks_tradeoffs="Assumption: a shorter deadline lowers wasted upstream work but fails legitimately slow calls; a longer one keeps success rates but risks client-side timeouts. Returning partial results requires a contract change approved by the result-shape owner. Not deciding leaves the constants inconsistent."))

w(dict(key="I-050",
outcome="The Technical Lead decides whether the 'no load testing' rule is amended to allow offline application-level stress and soak tests that run against recorded fixtures or a mock portal and never against live portals. The amended rule is written into the testing strategy.",
priority_rationale="P2: application limits (memory under concurrent parses, cache growth, behaviour at the deadline) are unknown, and the offline measurement work is blocked until the rule is settled; the current rule is a deliberate decision and nothing is failing.",
current_state="""Load testing is absent by recorded decision.

- `docs/01-program/TESTING-STRATEGY.md:5-26` says load is not tested because no deployment exists to size against, and that bounds are enforced instead (rate limits, row and byte budgets, per-client limits in remote mode).
- No benchmark crate, bench target, load tool or workflow step exists: a grep for criterion, divan, bench, stress and soak terms over crates, servers, conformance tests, fuzz and workflows found only incidental matches.
- The only concurrency harness is manual and live-only (`crates/tn-http/tests/portal_characterisation.rs:172-265`), measuring portal tolerance rather than this server; it is not run in CI. A comment records two live runs disagreeing on one portal's latency knee (`crates/tn-http/src/rate.rs:250-260`).
- Known concurrency mechanisms: a two-slot parse semaphore, cache budgets of 64 entries and 256 MiB, a 600 s deadline (`crates/tn-mcp-common/src/instrument.rs:139`) and a connection cap (`crates/tn-mcp-remote/src/serve.rs:305`).
- Inference: the rule conflates infrastructure sizing (out of scope) with discovery of one process's application limits, which can be measured without a deployment target.
- The document says remote mode has per-client limits; the edge builds a single shared limiter (`crates/tn-mcp-remote/src/serve.rs:222-225`), tracked elsewhere.""",
evidence=["`docs/01-program/TESTING-STRATEGY.md:5-26` — load testing declared absent as a decision",
"`crates/tn-http/tests/portal_characterisation.rs:172-265` — manual live-only ladder with percentile output; not this server's limits",
"`crates/tn-http/src/rate.rs:250-260` — comment recording live observations of a portal knee, not reproducible output",
"`crates/tn-mcp-remote/src/serve.rs:222-225` — one non-keyed rate limiter",
"`grep -rniE 'criterion|divan|#\\[bench\\]|k6 |loadtest|stress test|soak|hyperfine' crates servers tests/conformance fuzz .github Cargo.toml` — only incidental matches: no benchmark, stress or soak tooling exists"],
gap_and_impact="Because load tests are forbidden by rule, nobody knows where one process degrades: memory under concurrent large parses, cache growth over time, or behaviour at the deadline. That blocks the offline harness and concurrency test issues. The impact is unknown limits for operators and no regression signal on resource use.",
tasks=["State precisely what the existing rule forbids and why, and what an offline application-level profile would measure (peak memory, queueing, error mix at stepped concurrency, cache growth).",
"Prepare options: keep the rule unchanged, amend it to allow offline stress and soak against fixtures or a mock portal only, or allow a wider scope with explicit conditions; note the consequence of each.",
"Confirm for each option that no run touches a live portal and that live checks stay opt-in.",
"The Technical Lead decides; the tasks do not presume the outcome.",
"Record the decision in the testing strategy, including the permitted scope, the condition that environment and workload be stated with any result, and that no throughput promise is published."],
acceptance=["`docs/01-program/TESTING-STRATEGY.md` states the amended or confirmed policy on stress and soak tests, replacing the paragraph that currently forbids them if amended.",
"The text states that such tests run offline against fixtures or a mock portal and never against live portals.",
"If accepted, the follow-up offline concurrency issue is linked from that section."],
dependencies_note="Unblocks the offline performance harness and the offline concurrency, soak and multi-token test issues. If the decision is to keep the rule, those issues are re-scoped to single-call measurements.",
risks_tradeoffs="Assumption: results from a mock portal reflect application limits, not real portal behaviour, and could be misread as capacity promises; hence the requirement to state workload and environment. Allowing the tests adds maintenance and run time; keeping the rule leaves limits unknown. Infrastructure sizing remains out of scope."))

w(dict(key="I-045",
outcome="The Product Owner decides which optional MCP features (resources, prompts, completions, tasks) the family offers in v1 and for which servers, marking each planned, deferred or declined with a revisit trigger, and records written criteria for choosing a tool, a resource or a prompt. The decision is recorded in the compatibility document and in #82 is re-scoped accordingly.",
priority_rationale="P2: the servers work as tools-only, but client-facing documents and tests cannot state what is supported until a boundary is recorded, and any adopted feature widens the versioned and sanitised surface.",
current_state="""Every server declares only the tools capability.

- `crates/tn-mcp-common/src/identity.rs:83-101` builds the capabilities with tools enabled and nothing else; the test `identity::tests::only_the_tools_capability_is_declared` passes.
- `resources/list`, `resources/templates/list` and `prompts/list` answer method-not-found at every protocol revision on every server (`tests/conformance/tests/client_simulation.rs::an_unadvertised_method_is_not_found`).
- A grep for resource, prompt, completion, logging, task, sampling, elicitation and roots enablement across crates, servers and tests returned nothing server-side.
- The flagship prompt exists only as markdown (`examples/prompts/flagship-path.md`).
- Even static reference information is a tool (`list_portals`, `list_themes`, `list_ins_cubes`); documents are fetched through `fetch` by opaque identifier. No document states when to use a tool, resource or prompt; the engineering handbook gives generic guidance only (`docs/MCP-Server-Engineering-Handbook.md:190-198`).
- Open epic #82 lists resources, prompts and completions and tasks as unticked work with no recorded scope decision.
- Assumption: client support for resources and prompts is uneven; not measured here.""",
evidence=["`crates/tn-mcp-common/src/identity.rs:83-101` — tools-only capability declaration",
"`tests/conformance/tests/client_simulation.rs::an_unadvertised_method_is_not_found` — unadvertised list methods answer method-not-found at every revision on every server",
"`examples/prompts/flagship-path.md` — the only curated prompt, a markdown file",
"`docs/MCP-Server-Engineering-Handbook.md:190-198` — external guidance on resource design, not a repository rule",
"`grep -rnE 'enable_resources|enable_prompts|enable_completions|enable_tasks' crates servers tests --include=*.rs` — no server-side match",
"Open epic #82 — resources, prompts, completions and tasks as unticked items without a scope decision",
"MCP specification, server resources <https://modelcontextprotocol.io/specification/2025-11-25/server/resources> — resources are application-controlled context, prompts user-controlled, tools model-controlled"],
gap_and_impact="Tools-only is a valid baseline, but nothing authoritative says it is the intended v1 boundary, so documentation cannot list unsupported features and epic #82 cannot be scoped. Clients that favour resources or prompts for discovery get nothing to browse (inference). The impact is unclear planning and client expectations; no defect exists.",
tasks=["Write the three candidate primitive-choice criteria (tool for parameterised or fallible upstream work, resource for stable citeable documents, prompt for repeated multi-step workflows) as options, and classify each existing list and get tool against them in a table.",
"For each optional feature (resources and templates, prompts, completions, tasks) prepare the consequences: added surface to keep stable, sanitisation of portal text in resource content, golden-test updates, and client support.",
"Note that any adopted feature needs the pre-release security review rule decided in the related security decision issue.",
"The Product Owner marks each feature planned, deferred or declined with a revisit trigger, per server where it differs, or confirms tools-only.",
"Record the decision and criteria in the compatibility document, add a protocol-feature support table, and re-scope #82 items to match."],
acceptance=["`docs/01-program/COMPATIBILITY.md` lists each optional MCP feature as planned, deferred or declined with a revisit trigger, and the primitive-choice criteria.",
"The classification table of existing list and get tools is checked in.",
"#82 work items are re-scoped to match the recorded decision.",
"If any feature is adopted, a follow-up issue requires a conformance test that lists the declared capability with a non-empty list."],
dependencies_note="Blocked by the product definition decision and by the decision on the security rule for new capabilities. Schema and reference-list work that would expose resources waits for this decision.",
risks_tradeoffs="Assumption: adding capabilities changes server discovery output and the golden tests. Resources carry portal-authored text and must pass the same sanitiser. Staying tools-only is lowest risk but forgoes discoverability; declaring features that clients ignore adds cost without benefit."))

w(dict(key="I-046",
outcome="The Technical Lead records the oldest MCP protocol revision the family supports and the rule for retiring a revision, answering item 23 of #68 with a dated policy sentence. The compatibility document states the same, and a test or document check ties the stated floor to the list of revisions the suite simulates.",
priority_rationale="P3: the behaviour is already documented, implemented and tested; only the owner's confirmation and a guard tying the documented floor to the tests are missing.",
current_state="""The practical policy exists but the owner has not confirmed it.

- Every server pins `2026-07-28` as its preferred revision (`crates/tn-mcp-common/src/identity.rs:90-101`). The pin is a preference, not a floor: clients on `2024-11-05` through `2025-11-25` negotiate at their own revision (`docs/01-program/COMPATIBILITY.md:15-53`).
- `tests/conformance/tests/client_simulation.rs:53-62` lists five revisions. `every_revision_the_sdk_knows_is_simulated` compares them with the SDK's known versions, and `every_server_negotiates_down_to_the_first_revision` checks each server answers at the revision asked for. Both passed in the baseline test run.
- Real HTTP is exercised at two revisions only; the three older ones run over an in-memory pipe.
- Wire-level version errors are delegated to the SDK and no repository test asserts them (a grep for the relevant error codes found nothing).
- #68 item 23 ('choose a protocol floor: keep 2024-11-05 or set 2025-06-18') is unticked. No document states the oldest supported revision as a decision or when a revision is retired.
- Inference: removing a revision from the SDK's known list already fails the suite, which acts as a retirement trigger.""",
evidence=["`crates/tn-mcp-common/src/identity.rs:90-101` — pins 2026-07-28 and declares tools only",
"`docs/01-program/COMPATIBILITY.md:15-53` — 'a preference, not a floor' and the initialize versus discover split",
"`tests/conformance/tests/client_simulation.rs:53-62` — the REVISIONS list of five simulated revisions",
"`tests/conformance/tests/client_simulation.rs::every_revision_the_sdk_knows_is_simulated` — simulated list equals the SDK's known versions; passed",
"`tests/conformance/tests/client_simulation.rs::every_server_negotiates_down_to_the_first_revision` — all servers answer at each revision; passed",
"Open issue #68 item 23 — the floor choice is unticked"],
gap_and_impact="Without the owner's recorded answer, the 'no floor, tested down to 2024-11-05' policy is an accident of defaults rather than a commitment, and nobody knows when an old revision may be dropped. The impact is a compatibility promise that cannot be cited and a risk that an SDK upgrade silently changes what is supported.",
tasks=["State the current behaviour (no floor, five revisions served and simulated) and the cost of keeping older revisions, which is a test list and not code.",
"Prepare options: keep no floor with a stated retirement trigger (for example when the SDK drops a revision), or set a floor such as 2025-06-18, with the consequence of disconnecting older clients and the absence of evidence of benefit.",
"The Technical Lead decides the floor and the retirement rule.",
"Tick #68 item 23 with a dated policy sentence and write the oldest supported revision and the retirement rule into the compatibility document.",
"Add a check that ties the stated floor to REVISIONS in the client simulation test (a test or a documentation check)."],
acceptance=["#68 item 23 is ticked with a dated policy sentence naming the oldest supported revision.",
"`docs/01-program/COMPATIBILITY.md` states the oldest supported revision and the rule for retiring one.",
"A conformance test or documentation check fails when the stated floor and `REVISIONS` in `tests/conformance/tests/client_simulation.rs` disagree."],
dependencies_note="The answer on whether HTTP clients that cannot send a static bearer header are in scope (a separate decision in #68) does not change this policy but affects which clients matter.",
risks_tradeoffs="Assumption: keeping every SDK-known revision is the right default while most deployed clients initialise on older revisions. Raising a floor reduces test cost but may disconnect clients. An SDK upgrade can add or drop revisions; the guard makes that visible rather than silent."))

w(dict(key="I-141",
outcome="A dated register, reviewed by the Data Steward, lists for each reachable portal the datasets, columns and dataset-level contact fields that may hold person-level data, with the method used, the coverage achieved and what was not examined. It is the input to the personal-data posture decision and to any later control.",
priority_rationale="P1 for its milestone because the posture decision and the control that follows cannot be taken without knowing which datasets are affected; the P2 gap rating reflects that exposure is unproven, but the register is the cheapest first step and blocks two other issues.",
current_state="""No survey of person-level content exists and no classification is modelled anywhere.

- A grep for personal-data, privacy, data-protection and classification terms across README, SECURITY.md, docs, crates and servers (excluding the archive) returned nothing, so the repository never names the issue.
- Recorded schema fixtures show column names that could hold personal contact data: Directeur, Telephone and E-mail in a regional-libraries dataset (`fixtures/ckan/openculture_datastore_schemas.json:1881-1934`), and a project owner beside a subsidy amount (`fixtures/ckan/openculture_datastore_schemas.json:2757-2782`). The fixtures hold column names only; whether values are natural persons is not shown.
- CKAN contact fields are kept in the flattened `extra` map of the package model (`crates/tn-ckan-client/src/models.rs:103-188`) but are not emitted by the metadata tool output type (`crates/tn-ckan-server/src/server.rs:1624-1684`).
- A recorded openculture search response carries a person's name in an author email field (`fixtures/ckan/openculture/package_search_rows1.json`); the data.gov.tn fixture replaced such fields with a placeholder (`fixtures/ckan/data-gov-tn/package_show_harvested_2026-12-11.json:1-15`). No written rule explains either choice.
- Row-returning tools pass cell values through verbatim. Surface in scope: four CKAN portals, 210 Interior datasets and the environment workbooks.""",
evidence=["`fixtures/ckan/openculture_datastore_schemas.json:1881-1934` — Directeur, Telephone and E-mail column names in a recorded schema",
"`fixtures/ckan/openculture_datastore_schemas.json:2757-2782` — project owner column beside a subsidy amount",
"`crates/tn-ckan-client/src/models.rs:103-188` — contact fields survive only inside the flattened extra map",
"`crates/tn-ckan-server/src/server.rs:1624-1684` — metadata output type carries no author, maintainer or email field",
"`fixtures/ckan/data-gov-tn/package_show_harvested_2026-12-11.json:1-15` — contact fields replaced by placeholders when recorded",
"`grep -rniE 'personal data|privacy|INPDP|2004-63|\\bPII\\b' README.md SECURITY.md docs crates servers` — no output outside the archive: nothing in the repository mentions the topic",
"`SECURITY.md:11-32` — scope statement that omits confidentiality or privacy of portal data"],
gap_and_impact="The extent of person-level content in what the generic tools can read is unknown. Without a register there is no basis to say which datasets are affected, to choose between omitting, masking or flagging, or to brief Legal Counsel. The impact is an undetermined exposure for the project and its users, not a confirmed one.",
tasks=["Agree the method with the Data Steward: which sources are sampled, how column names and sample values are inspected, and how portal use stays read-only and within rate limits; no live check runs by default and any live inspection is opt-in.",
"Enumerate datasets and columns per source: the four CKAN portals, the Interior catalogue and the environment workbooks, from recorded fixtures first and from portal catalogues second.",
"Classify each finding with a small class set (no personal data, organisational contact, possible natural person, unknown), recording evidence per entry but no personal values.",
"Record coverage achieved and the datasets not examined.",
"Write the register as a dated document in the style of the existing reconnaissance notes, link it from the security model, and have the Data Steward review it.",
"Hand the register to Legal Counsel for the separate posture decision; legal interpretation is not part of this issue."],
acceptance=["A dated document in `docs/07-reference/` lists, per portal, datasets and columns with suspected person-level content.",
"The document states the method, the coverage achieved and the datasets not examined.",
"The document contains no personal values, only dataset and column identifiers.",
"The Data Steward's review is recorded in the document."],
dependencies_note="Blocks the personal-data posture decision and the issue that adds a register-driven omission or masking hook. Can start immediately from existing fixtures.",
risks_tradeoffs="Assumption: a manual survey scales poorly across hundreds of datasets but is auditable; heuristics on column names are cheaper and noisy. The register may find nothing, which is also a useful result. Any live inspection raises portal load and is opt-in. Not doing it leaves the posture decision uninformed."))

w(dict(key="I-147",
outcome="The dependency and licence scans pass on the main branch, and the release workflow runs the advisory scan before any publish job and tests with the lockfile. A conformance test fails if either gate is removed, and the separate fuzz lockfile is either scanned or removed.",
priority_rationale="P1: both scanners fail today on a yanked dependency, the release workflow would publish regardless of advisories, and the fuzz lockfile already diverges from the shipped one; the first release is blocked on a green scan.",
current_state="""The scan control set is sound but currently red and not wired into releases.

- `deny.toml` sets yanked crates to deny (`deny.toml:5`). `serde`, `serde_core` and `serde_derive` 1.0.229 are yanked; `cargo deny check` for the audit ended with advisories failed and `cargo audit --deny warnings` reported three denied warnings. A fixed 1.0.230 is available per a dry-run of the update.
- The scheduled scan workflow runs both scanners (`.github/workflows/security-scan.yml:47-72`).
- The release verify job runs format, clippy and tests without `--locked` and has no audit or deny step (`.github/workflows/release.yml:135-138`); a grep for the scanners in that file returned nothing. The archive build is locked (`scripts/package-release.sh:66`).
- The lockfile test reads only the CI workflow (`tests/conformance/tests/workflow_hygiene.rs`), so the release workflow is unguarded ([[CR:U12-F03]]).
- `fuzz/` has its own workspace and lockfile with the same yanked serde and a different zip version than the root lock; Dependabot, audit and deny read only the root ([[CR:U12-F10]]).
- The yanked serde finding is [[CR:U12-F01]]. The prior audit listed the release gate as SEC-13 and CI-10, part of #77, and it is still present.""",
evidence=["`deny.toml:5` — yanked = deny",
"`.github/workflows/release.yml:135-138` — verify job runs clippy and tests without --locked and has no scanner",
"`.github/workflows/security-scan.yml:47-72` — cargo-audit and cargo-deny steps exist only in the scheduled scan",
"`scripts/package-release.sh:66` — archive build uses --locked",
"`.github/dependabot.yml:18-37` — Dependabot covers the root only",
"`tests/conformance/tests/workflow_hygiene.rs::ci_builds_from_the_lockfile` — reads only the CI workflow",
"`cargo deny check` run for the audit — ends 'advisories FAILED, bans ok, licenses ok, sources ok' with yanked errors for the three serde crates",
"`grep -n 'cargo audit\\|cargo deny' .github/workflows/release.yml` — no output: no advisory gate in release"],
gap_and_impact="A tag would build, attest and publish binaries containing a yanked dependency, because nothing in the release path consults the advisory databases. Every pull request would also show a red scan unrelated to its change once CI runs again. The fuzz lockfile means parsers are fuzzed at versions that differ from those shipped.",
tasks=["Reproduce: run the deny and audit checks on the main branch and record that both fail on the yanked serde crates.",
"Fix: update serde, serde_core and serde_derive to the first non-yanked release in the root lockfile and in `fuzz/Cargo.lock`, and record the scanner versions used.",
"Add the advisory and licence scans to the release workflow so every publish job depends on them, either by calling the scan workflow or by an equivalent job.",
"Run the release verify tests with `--locked`.",
"Decide and implement coverage of `fuzz/Cargo.lock`: scan it and add a Dependabot entry, or generate it from the root lock and fail on drift, or remove it.",
"Add a conformance test that fails when the release workflow lacks the scan gate or the locked flag, extending the existing lockfile test to every workflow that runs cargo.",
"Document the gate in the release and security documents."],
acceptance=["`cargo deny check` and `cargo audit --deny warnings` exit 0 on the main branch.",
"`.github/workflows/release.yml` runs both scans before any publish job, and its verify job passes `--locked` to cargo test.",
"A conformance test in `tests/conformance/tests/` fails when the scan step or `--locked` is removed from the release workflow.",
"`fuzz/Cargo.lock` is covered by a scan or no longer exists, shown by a workflow step or a removed file."],
dependencies_note="Needs the CI runners to start (separate issue) before the workflow side can be seen to pass; the lockfile update and the conformance test can be done and checked locally first. Blocks the first-release rehearsal and the parser-crate currency work.",
risks_tradeoffs="Assumption: updating serde to a patch release is low risk but must be confirmed by the full test run. Gating releases on a live advisory database means an unrelated new advisory can block a release; that is intended, and the accepted-advisory register is the controlled exception. Cost of not doing it: a release can ship known-bad dependencies."))

w(dict(key="I-217",
outcome="After the repository owner clears the account's billing or spending-limit refusal, the continuous integration, scheduled security scan, drift checks and Dependabot validation start on GitHub Actions and each yields a verdict, including the macOS and Windows legs. The run results are recorded in the tracking issue.",
priority_rationale="P1: until jobs start, no guard, scan or drift check produces a verdict, so every change since the outage is verified only by the local script and two of three operating systems are unverified; the fix is small but is an owner action.",
current_state="""No GitHub Actions job starts.

- Every run is refused with a payments or spending-limit annotation, tracked as owner action item 2 in #68 and in #93. The latest runs of CI, the security scan and the docs check all concluded as failure.
- Fact from the debt record: only the local script `scripts/ci-local.sh` gives a verdict, and the macOS and Windows legs are unverified ([[TD:U12-D01]]). Workflows in scope include `.github/workflows/ci.yml` and `.github/workflows/security-scan.yml`.
- Existing guards that depend on runners: the conformance suite of 36 test files, the scheduled security scan, drift checks and Dependabot validation.
- Not independently proven: the cause of the refusal is recorded from the issue annotation; this audit did not see the account settings.
- Assumption: once the owner changes the billing or spending limit (or visibility), runs start without workflow changes. Whether jobs then pass is unknown; the dependency scan is expected to fail on the yanked serde until the separate fix lands.""",
evidence=["`.github/workflows/ci.yml:3-11` — the CI workflow triggers that should start on push and pull request",
"`.github/workflows/security-scan.yml:3-10` — the scheduled and push triggers of the security scan",
"Issue #93 — records that every run is refused with a spending-limit annotation",
"Issue #68 item 2 — owner action to clear the billing or spending limit",
"`scripts/ci-local.sh` — the local script that is currently the only verdict source",
"Technical-debt record [[TD:U12-D01]] — states that no job has started and that the macOS and Windows legs are unverified"],
gap_and_impact="Without a CI verdict, failing scans cannot notify anyone and regressions on macOS and Windows go unseen. Every guard in the repository that relies on runners is dormant. The impact is that changes merge with only a local check and the first release cannot be rehearsed.",
tasks=["The owner clears the billing or spending-limit refusal, or changes repository visibility; record which.",
"Dispatch the CI workflow and the security scan manually and record the run identifiers in the tracking issue.",
"Confirm every leg starts and yields a verdict, including macOS and Windows, and the scheduled scan and drift checks.",
"Confirm Dependabot validation runs on a pull request.",
"List any job that fails for a reason other than the outage and open or link an issue for each (the yanked dependency is handled by its own issue).",
"Record the result in #93 and close the owner action item in #68."],
acceptance=["The CI workflow run on the main branch completes with a conclusion of success or failure on every matrix leg, including macOS and Windows, and its run identifier is recorded in #93.",
"The security scan workflow starts and gives a verdict, recorded in #93.",
"A Dependabot pull request shows its checks starting.",
"Every failing job after the outage has a linked issue."],
dependencies_note="An owner action is required first. A green result also needs the yanked-dependency fix. Later work on timing-independent tests and the first release depends on this.",
risks_tradeoffs="Assumption: making the repository public is an alternative cure but is the owner's decision with its own consequences. Once runners start, a backlog of failures may appear at once, since changes have been unverified; plan to triage rather than expect green. Not doing it keeps the project without an automated verdict."))
