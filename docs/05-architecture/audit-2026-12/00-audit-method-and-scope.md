# Audit method and scope

> The README was reorganised on 2026-12-19 (#405). The section numbers (`§ N`) and line numbers it is cited by below are those of the text of the audit date, and are kept as written. Install and connect steps are now in README sections 1 to 4, the tool and portal overview in `## The tools you will use most` and `## The portals`, configuration and remote mode under `## Configuration`, and per-tool detail in [`TOOL-REFERENCE.md`](../../04-ops-reference/TOOL-REFERENCE.md).

> **After the audit (2026-12-13).** The repository owner delegated the open decisions to the AI agent working on this repository. All thirteen decision records are now decided; their statuses and what each leaves open are in [`../decisions/README.md`](../decisions/README.md). The documents in this folder describe the audit as it was run at commit `ce34489` and are not rewritten: where they say a record is proposed or a decision is open, read the decision record for the current answer. Progress on the backlog is in [`../../01-program/ROADMAP-TO-1.0.md`](../../01-program/ROADMAP-TO-1.0.md).


<!-- refuted-endpoint-documented: this record cites the transport portal API host, which the unanchored pattern in check-docs.sh also matches, and quotes refuted endpoints only as evidence. -->

This document records how the December 2026 architecture audit was carried out, what it covered, what it left out, and how far its conclusions can be trusted. Read it before relying on any other document in this folder.

## What was audited

- Repository `tn-gov-data-mcp`, branch `main`, commit `ce34489844a60e6f81ae974727da98f8d1a5994b`, workspace version 0.6.0.
- Audit dates: 11 to 13 December 2026 (UTC), in several sessions separated by interruptions.
- The assignment was a written brief that fixed 252 canonical questions, `Q001` to `Q252`, in 12 categories, and required an evidence-backed answer to each, a current-state and a target architecture, a risk register, decision records, and a GitHub backlog. The question wording is reproduced with each answer and in `question-register.csv`.
- The audit's own tracking issue is [#94](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/94). The documents were proposed in pull request [#95](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/95).

No source code, test, configuration or existing document was changed by the audit. The only additions are the documents in this folder, the decision records in `docs/05-architecture/decisions/`, their entries in the documentation index, and one entry in the changelog's unreleased section.

## Scope and exclusions

In scope: the product boundary, the MCP tool surface, source integration, data model and semantics, data quality and provenance, licensing and usage rights as recorded facts, query and analytical execution, workflows and failure semantics, protocol and client interoperability, versioning, commercial access and usage accounting, security architecture, and performance architecture at the application and query level, including the Tunisia-specific questions on language, administrative geography, reference data, law and benchmarks.

Out of scope, by the brief: hosting, deployment topology, networks, containers and infrastructure-as-code, infrastructure sizing, and platform operations. Where an answer depends on one of these, the documents state the application-level requirement and the assumption, and stop there.

Not done, and why:

- **No live portal test was run and no portal's data was queried.** The repository's rules make live portal tests opt-in, and the audit environment could not reach most of the Tunisian government portal hosts. During the external-evidence step, public licence and terms pages on some government websites, and the licence list of two CKAN catalogues, were read through a web-fetch tool; the research notes record each such retrieval. Every statement about how the portals' data interfaces behave rests on the repository's recorded fixtures, its dated evidence documents, and its code. Where current portal behaviour matters, the answer says the claim is documented or fixture-based, not observed live.
- **No legal conclusion is drawn.** Questions about Tunisian law, licences and personal data record what the cited instruments and licence texts say, flag every point that needs interpretation, and assign it to the Legal Counsel role for qualified legal review.
- **No performance number was measured or estimated.** The repository has no benchmark or load test, so performance questions are answered from the code paths and say plainly that measurements do not exist.
- **No decision was taken on anyone's behalf.** Product, commercial, legal, data-stewardship and risk-acceptance choices are set out as options for the accountable role. Every decision record is a proposal.

## Method

The work was done in stages. Each stage wrote structured records. Except for the baseline logs and the external research notes, the records of each stage were checked by a second, independent reader whose instruction was to refute them.

1. **Baseline.** The repository's own checks were run on the audit commit before anything else, so that later statements about what is tested rest on a known result. Commands and results are in the table below.
2. **Subsystem reading.** The workspace was divided into thirteen subsystems, and each analyst was instructed to read every file in its subsystem in full: the CKAN server core and tool registry; CKAN data access; the CKAN domain tools; the CKAN client and the cache; the HTTP client; tabular and PDF parsing; the HTML crawlers and administrative divisions; the INS client and server; the shared MCP layer; security, observability and the remote edge; the conformance suite; continuous integration and release tooling; and the documentation set with its stated decisions. For each, one analyst wrote a description of what the code does and a code review. Each review finding and technical-debt item was then re-examined by a second reader, who reproduced it where possible and recorded a verdict: confirmed, plausible, or refuted. Refuted items were dropped. Where a finding was reproduced, the reproduction used a small program, script or generated input file written for the audit. Those are not part of the repository; the finding records how it was checked and what was observed, not the program itself.
3. **Cross-cutting sweeps.** Five further reviews looked across subsystems: security, concurrency and performance, data correctness, architecture debt, and dependency debt. Their findings were verified the same way.
4. **External evidence.** Four research notes were compiled from primary sources where they could be reached, and otherwise from copies or secondary listings, which the notes name. Each claim is labelled as checked against the repository, checked against a source (with its address and retrieval date), or unverified. The notes were not given an independent second reading. They cover the Model Context Protocol specification and SDK; the Tunisian legal instruments on access to information, open data and personal data; the licence each data source publishes; and Tunisian reference data such as administrative divisions and identifiers. The sources actually relied on are listed with each answer and collected at the end of this document.
5. **Current-state description.** The subsystem descriptions were combined into `current-state-architecture.md`, including a table of things verified to be absent, and its citations were re-checked against the code.
6. **Answers.** The 252 questions were answered in 23 batches. Each answer is one record with four independent statuses, the current state as observed fact, the evidence, an assessment, a proposed target, an owner role, a validation method, and the gaps it raises. A script checked that every cited path, line range and test name exists. A second reader then re-opened the evidence of every record, challenged its statuses, and corrected the record where it did not hold.
7. **Synthesis.** The category narratives, the risk register, the quality assessment, the decision records and the target architecture were written from the verified records, and each was verified again.
8. **Backlog.** Gaps, review findings, debt items, risks and decision records were grouped into issues and milestones, the grouping was verified, the issue text was written and verified, and the issues, milestones, sub-issue links and dependencies were created through the GitHub API, with issue numbers taken from the API's responses. A final pass then re-read every issue and milestone from GitHub and compared its milestone, labels, sections, parent and blockers with the plan; its result is stated under "Verification results" and in the final checks below. One issue was added during final validation, for the API documentation build failure listed in the table of commands; its text had the same single second reading as the others.
9. **Rendering.** The category documents, the register, the traceability matrix, the risk register, the quality assessment, the code review, the technical-debt register and the roadmap are generated by a script from the same records, so their counts agree by construction.

The audit was carried out by an AI coding agent directing a set of sub-agents. First-pass reading of the subsystems, the research notes and the first draft of each answer ran on a smaller model tier; work on some subsystems and two research notes had been started on the larger tier before an interruption and was finished on the smaller tier. The second reading of review findings ran on the smaller tier for the nine subsystems for which the records name a tier; the records do not name the tier for the other four subsystems or the five sweeps. The second reading of every answer, of the current-state description, of the category narratives, the risk register, the quality assessment and the decision records, and of the backlog grouping ran on a larger tier, as did the writing of the decision records and the target architecture. The text of the planned issues was written on the smaller tier; its second reading ran on the larger tier for decision issues, parent issues and P1 work, and on the smaller tier for the remaining P2 and P3 issues. A second reading by an independent agent reduces, and does not remove, the chance of error. Treat any statement that matters to a decision as a lead to confirm against the cited evidence.

## Verification results

Counts are taken from the working records at the time the documents were generated.

- **Code review.** 155 findings confirmed, 25 plausible, 3 refuted and dropped, 0 left unverified; 3 merged as duplicates; 177 reported in `code-review.md`. Technical debt: 84 confirmed, 42 plausible, 0 refuted, 0 unverified; 123 reported in `tech-debt-register.md`.
- **Answers.** 252 of 252 questions have a record; second readers upheld 78, corrected 174 and marked 0 as needing a person's judgement. A corrected record is published in its corrected form.
- **Synthesis documents.** Second readers upheld 3, corrected 31 and marked 0 as needing a person's judgement.
- **Backlog.** Issue text: 69 upheld, 180 corrected, 0 needing a person's judgement. The grouping check changed 103 planned issues. The final pass re-read 252 issues and 7 milestones from GitHub on 2026-12-13 and found 0 problems.

## Status definitions

Each question carries four statuses. They are independent: a behaviour can be implemented without ever having been decided, or decided and documented without being implemented.

| Status | Values | Meaning |
|---|---|---|
| Decision | `DECIDED`, `UNDECIDED`, `CONFLICTING`, `NOT_APPLICABLE` | `DECIDED` only where a repository document or an issue records an explicit decision by the owner. Code that behaves one way is not a decision. `CONFLICTING` where authoritative sources disagree. |
| Implementation | `IMPLEMENTED`, `PARTIAL`, `NOT_IMPLEMENTED`, `NOT_APPLICABLE` | Whether the behaviour or mechanism exists in the code at the audit commit. |
| Evidence | `TEST_VERIFIED`, `CODE_VERIFIED`, `DOCUMENTED_ONLY`, `INSUFFICIENT`, `CONFLICTING`, `NOT_APPLICABLE` | `TEST_VERIFIED`: a named automated test that passed in the baseline run, or a command run during the audit, demonstrates the behaviour. It shows the tested behaviour, not that the design is right. `CODE_VERIFIED`: the implementation path was read and traced, or an absence was established by a recorded search. `DOCUMENTED_ONLY`: only documents or configuration claim it, and the implementation status is then never `IMPLEMENTED`. `INSUFFICIENT`: the evidence cannot establish the state. |
| Investigation class | `CODE_VERIFIABLE`, `EXTERNALLY_VERIFIABLE`, `HUMAN_DECISION_REQUIRED`, `NOT_APPLICABLE` | What it would take to resolve the question: the code, an authoritative external source, or an accountable person. |

Quality ratings use the scale `STRONG`, `ADEQUATE`, `NEEDS_IMPROVEMENT`, `CRITICAL_GAP`, `NOT_ASSESSED`, with no numeric scores. Risk ratings use Critical, High, Medium, Low and Unknown; Unknown is not Low.

## Evidence standards

- Every claim about the code cites a repository path, normally with a line range, or a test by file and test name. Citations are to the audit commit.
- An absence ("no such concept exists") is cited as the search that was run and its result.
- An external fact cites the source address and says what the source explicitly states.
- A GitHub issue is cited by number for what it records.
- Fact, inference, recommendation and decision are kept apart. Current state holds only what was observed. Recommendations are labelled proposed.
- Roles are named, never people: Product Owner, Technical Lead, Data Steward, Security Owner, Commercial Owner, Legal Counsel.

## Category boundaries

Each question has exactly one primary category, and its authoritative answer appears once, in that category's document. Other categories refer to it by question number instead of answering it again. Where a subject touches several categories, the category that owns the underlying decision owns the answer: for example, the cost of a query belongs to performance, its meaning to the query model, and its safety to security.

| Category | Questions |
|---|---|
| 1. Product boundary and value proposition | Q001 to Q008 |
| 2. Capability architecture and MCP surface design | Q009 to Q020 |
| 3. Source integration and data acquisition | Q021 to Q032 |
| 4. Canonical data model and semantic interoperability | Q033 to Q043, Q239 to Q246, Q251 |
| 5. Data quality, provenance, temporal meaning, and usage rights | Q044 to Q059, Q247, Q249, Q250 |
| 6. Data representation, query model, and analytical execution | Q060 to Q073 |
| 7. Workflow orchestration, results, and failure semantics | Q074 to Q086 |
| 8. MCP protocol, client interoperability, and developer experience | Q087 to Q095 |
| 9. Evolution, versioning, and extensibility | Q096 to Q102 |
| 10. Commercial access, entitlements, and usage accounting | Q103 to Q111 |
| 11. Security architecture | Q112 to Q174, Q248 |
| 12. Performance architecture | Q175 to Q238, Q252 |

Questions Q239 to Q252 are the Tunisia-specific supplement; each is assigned to the category shown above. `coverage-traceability.md` lists every question with its category, related questions, issues and milestone.

## Commands and results

Run on the audit commit on 11 December 2026, in a checkout of that commit, except the two rows marked as final validation, which were run on 13 December on the same source files.

| Check | Command | Result |
|---|---|---|
| Tests | `cargo test --workspace --all-targets --no-fail-fast --locked` | 1,289 passed, 0 failed |
| Documentation tests | `cargo test --workspace --doc --no-fail-fast --locked` | 23 passed, 2 ignored |
| Formatting | `cargo fmt --all --check` | clean |
| Lints | `cargo clippy --workspace --all-targets --all-features --locked -- -D warnings` | clean |
| Documentation guard | `./scripts/check-docs.sh` | passes |
| API documentation build (final validation) | `RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps --all-features --locked` | fails: the public doc comment of `reads_as_text` in `crates/tn-tabular/src/pdf.rs` links to a private constant, which the flag turns into an error. The first-day baseline did not include this command |
| Local CI script (final validation) | `./scripts/ci-local.sh` | every step passes except the API documentation build above |
| Advisories | `cargo audit` | no known vulnerability; three warnings for yanked releases |
| Dependency policy | `cargo deny check` | fails: `serde`, `serde_core` and `serde_derive` 1.0.229 are yanked, and `deny.toml` denies yanked releases |
| Pending updates | `cargo update --dry-run` | 21 packages behind |
| Continuous integration | GitHub Actions on the audit commit and on the pull request | no job started: GitHub reports that the account's payments have failed or its spending limit needs raising |

Because continuous integration did not run, every result above is a local run. The dependency-policy failure, the API documentation build failure and the continuous-integration block are tracked in the backlog; see `github-roadmap.md`. The API documentation failure was found after the code review was closed, so it appears in the backlog and in this table and not in `code-review.md`.

### Completion checks

The sixteen completion checks of the assignment were run after the documents were generated and the issues created. "Script" means a check script written for the audit; it is not part of the repository. The commands a maintainer can repeat are in the table above and in check 14.

| # | Check | How it was checked | Result |
|---|---|---|---|
| 1 | Each of Q001 to Q252 has exactly one authoritative answer record | script over the answer records | Pass: 252 records, 0 missing, 0 duplicated |
| 2 | The question register has 252 unique rows, one per question | parsed `question-register.csv` with a CSV reader | Pass: 252 rows, 252 distinct ids, in question order: yes |
| 3 | Every question has all four statuses, a current-state answer, evidence, an assessment, a target or a reason for none, an owner, a validation method and a GitHub disposition | record validator over the answer records; blank-field scan of the register | Pass: record validator passed; 0 rows with a blank required field; 245 questions link to issues and 7 state why no issue is needed |
| 4 | Every question has exactly one primary category | script over the question bank and the register | Pass: 252 questions, each in one of 12 categories; 0 with more than one |
| 5 | Category boundaries hold: each question is answered once, in the document of its own category; other documents only cross-reference it | counted the answer headings in the 12 category documents | Pass: 252 answer headings in 12 documents; 0 questions answered twice, nowhere or in the wrong document |
| 6 | Every material conclusion links to evidence, and nothing that is only documented is labelled implemented or test-verified | script over the answer records; cited paths, line ranges and test names were checked to exist by the record validator | Pass: 0 records without evidence; 1 record(s) with documentation as the only evidence, 0 of them labelled implemented |
| 7 | Tunisia-specific questions are answered or explicitly left open, and legal questions are not presented as legal advice | all questions are answered (check 1); search of every published document for wording that states a legal conclusion, each hit read in context | Pass: 6 questions are owned by Legal Counsel and 22 records call for qualified legal review; 0 sentence(s) state a legal conclusion |
| 8 | Every actionable gap, unresolved decision and validation need has a new or reused GitHub issue | plan validator (every gap, review finding and debt item in exactly one issue; every risk and decision record covered); issue numbers as returned by the GitHub API | Pass: 348 gaps, 177 review findings and 123 debt items map to 249 new and 3 reused issues; 0 plan error(s); 0 planned issue(s) without a GitHub number |
| 9 | Issue descriptions carry tasks and testable acceptance criteria, and substantial work is decomposed into parent and child issues | content validator over every issue text; the eleven required sections were looked for in each issue body as read back from GitHub | Pass: 249 of 249 issue texts valid; 0 body problem(s) on GitHub; 20 parent issues with 232 child links |
| 10 | Dependencies and blocking relationships are represented in GitHub | sub-issue and blocked-by relationships read back through the GitHub API | Pass: 232 sub-issue links and 117 blocked-by links planned; 0 missing on GitHub |
| 11 | Every actionable issue is assigned to a milestone | milestone of each issue read back through the GitHub API | Pass: 7 milestones; 0 planned issue(s) without one; 0 mismatch(es) on GitHub |
| 12 | Every remote issue, milestone, label and relationship link resolves | each issue and milestone fetched by number through the GitHub API; every GitHub address in the published documents compared with the numbers GitHub returned | Pass: 252 issues and 7 milestones resolved; 0 problem(s); 0 address(es) in the documents that match no known number |
| 13 | The index counts reconcile with the category documents and the register rows | recounted from the register and from the category documents and compared with the index tables | Pass: per-category question counts agree across index, documents and register (8, 12, 12, 20, 19, 14, 13, 9, 7, 9, 64, 65); decision-status totals agree (CONFLICTING 1, DECIDED 51, NOT_APPLICABLE 1, UNDECIDED 199) |
| 14 | Markdown lint, link check, CSV parse, Mermaid validation and the repository documentation checks pass | `markdownlint-cli2` with default rules (line length, inline HTML, first-line heading and table style off); Mermaid 11 parser over every diagram; `./scripts/check-docs.sh` for the index, relative links and refuted endpoints | Pass: pass: question register parses as CSV with 252 unique rows and no blank status; pass: Mermaid blocks parse; pass: Markdown lint (default rules; line length, inline HTML, first-line heading and table style off); pass: repository docs check (index, links, refuted endpoints); pass: no hand-written working labels or scratch paths in published docs; pass: every decision record is PROPOSED |
| 15 | The full diff holds no unrelated source change, no secret and no overwritten work | `git diff --name-status` against the audit commit; credential-pattern scan of every added line | Pass: 39 paths changed, all under the audit and decision-record folders except `CHANGELOG.md`, `docs/00-index/DOCS-INDEX.md`; 0 path(s) outside the expected set; 0 credential-like string(s) (the repository's own placeholder value from its example configuration, quoted by one finding, is not counted) |
| 16 | No decision record is marked accepted without owner approval, and no GitHub action is claimed without confirmation | status row of every decision record; every issue and milestone number in the documents was returned by the GitHub API and re-read afterwards (check 12) | Pass: 13 decision records, all `PROPOSED`; 0 with another status |

## External sources

External sources are cited with the answers that rely on them. The complete list, collected from the answer records:

- Budgets par ministère — Ministère des Finances (Tunisie) — <https://www.finances.gov.tn/fr/budgets_ministeres> — retrieved 2026-12-12 (cited by Q245)
- Classification Nationale des Unites Administratives, Code geographique tunisien (2012) — Institut National de la Statistique — <https://www.ins.tn/publication/classification-nationale-des-unites-administratives> — retrieved 2026-12-11 (cited by Q252)
- Classification Nationale des Unités Administratives and Nomenclatures — Institut National de la Statistique — <https://www.ins.tn/nomenclatures> — retrieved 2026-12-11 (cited by Q244)
- Classification Nationale des Unités Administratives, Code géographique tunisien (Dec 2012) — Institut National de la Statistique — <https://www.ins.tn/publication/classification-nationale-des-unites-administratives> — retrieved 2026-12-11 (cited by Q243)
- Environment ministry open-data page — Ministere de l'Environnement — <https://www.environnement.gov.tn/open-data> — retrieved 2026-12-11 (cited by Q057, Q059, Q247)
- Government Decree no. 2021-3 of 6 January 2021 on open public data (Arabic text) — DCAF legislation database — <https://legislation-securite.tn> — retrieved 2026-12-11 (cited by Q053, Q054, Q247, Q250)
- IANA Time Zone Database (tzdata 2026e, zone Africa/Tunis) — IANA — <https://data.iana.org/time-zones/tzdb/> — retrieved 2026-12-12 (cited by Q246)
- INS Classification nationale des unites administratives (Code geographique tunisien 2012) — Institut National de la Statistique — <https://www.ins.tn/publication/classification-nationale-des-unites-administratives> — retrieved 2026-12-11 (cited by Q034, Q037, Q039, Q040, Q041, Q043)
- INS Conditions d'utilisation — Institut National de la Statistique — <https://www.ins.tn/conditions-utilisation> — retrieved 2026-12-11 (cited by Q057, Q058, Q247)
- ISO 3166-2:TN subdivision codes (secondary listing) — Wikipedia / GeoNames — <https://en.wikipedia.org/wiki/ISO_3166-2:TN> — retrieved 2026-12-11 (ISO Online Browsing Platform returned HTTP 403, so not verified against ISO) (cited by Q243)
- Licence page — opendata.interieur.gov.tn — <https://opendata.interieur.gov.tn/article/licence> — retrieved 2026-12-11 (cited by Q057, Q247, Q250)
- Loi n° 2018-52 du 29 octobre 2018 relative au Registre national des entreprises (copy) — ICNL — <https://www.icnl.org/wp-content/uploads/Loi-n°-2018-52-du-29-octobre-2018-2-1.docx> — retrieved 2026-12-12 (cited by Q244)
- Loi organique n° 2004-63 du 27 juillet 2004 (protection des données à caractère personnel) — Journal Officiel (JORT); copy read via DCAF legislation database — <https://legislation-securite.tn/wp-content/uploads/sites/5/2023/11/Loi-n°-2004-63-du-27-Juillet-2004-Fr.pdf> — retrieved 2026-12-11 (cited by Q248)
- MCP clients and SDKs overview — Model Context Protocol project — <https://modelcontextprotocol.io/docs/2026-07-28/sdk> — retrieved 2026-12-11 (cited by Q090)
- MCP Registry — Model Context Protocol project — <https://modelcontextprotocol.io/registry> — retrieved 2026-12-11 (existence of registry only; not read in detail) (cited by Q094)
- MCP Security Best Practices (2026-07-28) — modelcontextprotocol.io — <https://modelcontextprotocol.io/docs/2026-07-28/tutorials/security/security_best_practices> — retrieved 2026-12-11 (cited by Q119, Q122)
- MCP specification 2026-07-28 (versioning, lifecycle, transports) — Model Context Protocol project — <https://modelcontextprotocol.io/specification/2026-07-28> — retrieved 2026-12-11 (cited by Q089)
- MCP specification 2026-07-28, Deprecated features — Model Context Protocol project — <https://modelcontextprotocol.io/specification/2026-07-28/deprecated> — retrieved 2026-12-11 (cited by Q089)
- MCP specification 2026-07-28, Progress and Cancellation patterns — Model Context Protocol project — <https://modelcontextprotocol.io/specification/2026-07-28/basic/patterns/progress> — retrieved 2026-12-11 (cited by Q091)
- MCP specification 2026-07-28, Tools (annotations are untrusted hints) — Model Context Protocol project — <https://modelcontextprotocol.io/specification/2026-07-28/server/tools> — retrieved 2026-12-11 (cited by Q092)
- MCP specification 2026-07-28, Tools (names, annotations, input and output schemas) — Model Context Protocol project — <https://modelcontextprotocol.io/specification/2026-07-28/server/tools> — retrieved 2026-12-11 (cited by Q095)
- MCP specification 2026-07-28, Tools and server discovery — Model Context Protocol project — <https://modelcontextprotocol.io/specification/2026-07-28> — retrieved 2026-12-11 (cited by Q093)
- MCP specification 2026-07-28, Transports (stdio, Streamable HTTP) — Model Context Protocol project — <https://modelcontextprotocol.io/specification/2026-07-28/basic/transports> — retrieved 2026-12-11 (cited by Q087, Q088)
- MCP specification 2026-07-28, Versioning — Model Context Protocol project — <https://modelcontextprotocol.io/specification/2026-07-28/basic/versioning> — retrieved 2026-12-11 (cited by Q087, Q088)
- Model Context Protocol specification, Authorization (2026-07-28) — modelcontextprotocol.io — <https://modelcontextprotocol.io/specification/2026-07-28/basic/authorization> — retrieved 2026-12-11 (cited by Q118, Q119)
- Model Context Protocol specification, resources and prompts — modelcontextprotocol.io — <https://modelcontextprotocol.io/specification/2025-11-25/server/resources> — retrieved 2026-12-11 (cited by Q014)
- Model Context Protocol specification, server concepts — modelcontextprotocol.io — <https://modelcontextprotocol.io/specification/2025-11-25/server/tools> — retrieved 2026-12-11 (cited by Q015)
- National open public data licence — data.gov.tn (e-Government Unit) — <https://data.gov.tn/documents/9/Licence_nationale_de_donn%C3%A9es_publiques_ouvertes.pdf> — retrieved 2026-12-11 (cited by Q057, Q058, Q059, Q247, Q249, Q250)
- Organic Law no. 2016-22 of 24 March 2016 on the right of access to information — DCAF database — <https://legislation-securite.tn/wp-content/uploads/sites/5/2023/11/Loi-organique-n°-2016-22-du-24-mars-2016-Fr.pdf> — retrieved 2026-12-11 (cited by Q247)
- Tunisia toponymic factfile — UK PCGN, Crown Copyright 2025 — <https://assets.publishing.service.gov.uk/media/68b996eb11b4ded2da19fe35/Tunisia_toponymic_factfile.pdf> — retrieved 2026-12-12 (cited by Q040)
- Tunisia toponymic factfile — UK Permanent Committee on Geographical Names — <https://assets.publishing.service.gov.uk/media/68b996eb11b4ded2da19fe35/Tunisia_toponymic_factfile.pdf> — retrieved 2026-12-12 (cited by Q240, Q241)
- Unicode Normalization Forms (UAX #15) — Unicode Consortium — <https://www.unicode.org/reports/tr15/> — retrieved 2026-12-12 (cited by Q240)

## Assumptions

- The repository at the audit commit is the product. Behaviour of deployed instances, if any exist, was not observed.
- The repository's dated evidence documents and recorded fixtures are honest records of what the portals returned on their dates.
- Where the brief asks about customers, tenants, plans, entitlements or metering and the repository holds no such concept, the audit records the absence and treats the commercial model as undecided. It does not assume a hosted or paid offering is intended.

## Limitations

- Portal behaviour was not observed live; see above. Every answer rests on reading the code, tests, fixtures and documents at the audit commit.
- Continuous integration did not run during the audit.
- Legal and licence questions are open until qualified legal review.
- Performance is unmeasured.
- The reproduction programs and generated input files behind the code-review findings are not published. Each finding records how it was checked and what was observed; the records show no input taken from a live portal. Findings rated plausible were not confirmed by the second reader.
- The analysis was done by AI agents. Most records had one independent second reading, which reduces but does not remove error; neither reader is infallible, and a reader can miss what it was not looking for. The external research notes had no second reading, and some of their claims are marked unverified. Each issue's text had exactly one second reading, on the smaller tier for most P2 and P3 issues.
- The audit ran in several sessions. Usage limits ended all running agents four times; interrupted work was resumed from saved partial records.
- The audit describes one commit. Later changes are not reflected.

## How to reproduce or extend

Check out the audit commit, run the commands in the table, and open the evidence cited by any answer. To extend the audit to a later commit, re-check the answers whose evidence paths changed: `question-register.csv` has an `evidence_paths` column for that purpose.
