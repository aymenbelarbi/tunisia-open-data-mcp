# Architecture decision records

An architecture decision record (ADR) states one significant choice: the problem, the options with what each gains and costs, the proposed choice and its consequences, the accountable owner, and the observable conditions under which the choice should be reviewed. The records in this directory were written by the architecture audit of 2026-12-12. Each covers a choice that shapes interfaces, data contracts, security boundaries, query semantics, data governance or long-term maintainability, and that the audit's question records found undecided, conflicting, or decided only implicitly by code. They are grouped by decision, not by question: one record settles several questions.

**Every record here has status PROPOSED.** No accountable owner has approved any of them. Where the code already behaves as one option describes, the record says so as fact, and the decision still stays proposed: code that happens to work one way is not an approved decision. Where a choice is commercial, legal or about accepting risk (records [[ADR-0004]], [[ADR-0008]] and [[ADR-0013]], and the risk-acceptance parts of [[ADR-0007]] and [[ADR-0009]]), the record sets out the options and the information the owner needs, and does not choose. A record becomes ACCEPTED only when its named owner approves it, with the date, in the record's decision issue.

Owner roles used: Product Owner, Technical Lead, Data Steward, Security Owner, Commercial Owner, Legal Counsel.

## How the repository already records decisions

These records do not replace the repository's existing conventions; they sit beside them, and an accepted record should be reflected back into the document that owns the subject.

- **Decisions stated in the programme documents.** `docs/01-program/COMPATIBILITY.md` is the main decision log in practice. It holds the versioning policy, tables headed "Asked for | Decision" (for example the refusal to make portal hostnames configurable, `docs/01-program/COMPATIBILITY.md:328-332`), and a ledger of tools built and not built, each with the measurement behind it. Other documents state closed decisions in prose: Streamable HTTP is the only remote transport and HTTP with server-sent events "is a closed decision, not a gap" (`docs/01-program/TRANSPORTS.md:33-37`), and load is not tested "and that is a decision rather than an omission" (`docs/01-program/TESTING-STRATEGY.md:17-21`).
- **The architecture folder.** `docs/05-architecture/` is described as the home of "repo-wide technical decisions too large for ARCHITECTURE.md" (`docs/00-index/DOCS-INDEX.md:84-92`): crate inventory, boundaries, dependency rules and cache policy. There was no ADR directory and no ADR format before this audit.
- **Decisions guarded by tests.** Measurements that closed a build-or-refuse decision are re-run by `tests/conformance/tests/decisions_live.rs` (an ignored live suite), so a decision fails visibly when the number behind it changes; the golden files under `tests/conformance/golden/` pin the tool surface that the compatibility policy governs.
- **Rationale in module documentation.** Some decisions are argued where the code lives, for example why the remote edge has no OAuth (`crates/tn-mcp-remote/src/auth.rs:14-25`) and why per-client limits and multi-tenancy are absent (`crates/tn-mcp-remote/src/lib.rs:56-65`).
- **Owner decisions on GitHub.** Issue [[#68]] lists thirty items only the repository owner can do or decide, ticked with a dated note when settled; the roadmap is [[#67]]; [[#57]] is kept open as a standing record of an option not taken (OAuth 2.1).
- **The repository contract.** `Claude.md` sets file placement, evidence and conflict rules for the documentation itself.

Each record below names the items of [[#68]] and the existing issues it overlaps, so that a decision is taken once and recorded in both places.

## Records

| Record | Title | Status | Owner | Questions | Decision issue |
|---|---|---|---|---|---|
| [[ADR-0001]] | Product boundary and supported operating modes | PROPOSED | Product Owner | [[Q001]], [[Q002]], [[Q003]], [[Q004]], [[Q005]], [[Q006]], [[Q007]], [[Q021]], [[Q090]], [[Q095]], [[Q100]], [[Q101]], [[Q102]] | [[ISSUES-FOR:ADR-0001]] |
| [[ADR-0002]] | Canonical data model and semantic layer | PROPOSED | Product Owner | [[Q033]], [[Q034]], [[Q035]], [[Q036]], [[Q037]], [[Q039]], [[Q041]], [[Q042]], [[Q047]], [[Q063]], [[Q066]], [[Q068]], [[Q073]], [[Q098]] | [[ISSUES-FOR:ADR-0002]] |
| [[ADR-0003]] | Multilingual text and Tunisian reference data | PROPOSED | Data Steward | [[Q040]], [[Q043]], [[Q239]], [[Q240]], [[Q241]], [[Q242]], [[Q243]], [[Q244]], [[Q245]], [[Q246]], [[Q251]] | [[ISSUES-FOR:ADR-0003]] |
| [[ADR-0004]] | Provenance, quality, freshness and usage-rights metadata in the response envelope | PROPOSED | Product Owner | [[Q044]], [[Q046]], [[Q049]], [[Q050]], [[Q052]], [[Q053]], [[Q056]], [[Q057]], [[Q058]], [[Q059]], [[Q082]], [[Q247]], [[Q249]], [[Q250]] | [[ISSUES-FOR:ADR-0004]] |
| [[ADR-0005]] | Query and analytical execution model | PROPOSED | Product Owner | [[Q051]], [[Q060]], [[Q061]], [[Q064]], [[Q065]], [[Q067]], [[Q069]], [[Q070]], [[Q071]], [[Q072]], [[Q074]], [[Q075]], [[Q077]], [[Q188]], [[Q189]], [[Q199]], [[Q200]], [[Q201]], [[Q204]], [[Q205]], [[Q217]], [[Q230]] | [[ISSUES-FOR:ADR-0005]] |
| [[ADR-0006]] | Result paging, continuation, completeness and failure semantics | PROPOSED | Technical Lead | [[Q019]], [[Q020]], [[Q076]], [[Q078]], [[Q079]], [[Q080]], [[Q081]], [[Q083]], [[Q084]], [[Q085]], [[Q086]], [[Q225]], [[Q226]], [[Q228]], [[Q229]] | [[ISSUES-FOR:ADR-0006]] |
| [[ADR-0007]] | Identity and authorisation for the remote edge | PROPOSED | Security Owner | [[Q117]], [[Q118]], [[Q119]], [[Q121]], [[Q123]], [[Q124]], [[Q125]], [[Q126]], [[Q127]], [[Q128]], [[Q163]], [[Q164]], [[Q166]], [[Q168]], [[Q169]], [[Q170]], [[Q171]] | [[ISSUES-FOR:ADR-0007]] |
| [[ADR-0008]] | Tenancy, entitlements and metering | PROPOSED | Commercial Owner | [[Q008]], [[Q103]], [[Q104]], [[Q105]], [[Q106]], [[Q107]], [[Q108]], [[Q109]], [[Q110]], [[Q111]], [[Q129]], [[Q130]], [[Q131]], [[Q132]], [[Q133]], [[Q167]] | [[ISSUES-FOR:ADR-0008]] |
| [[ADR-0009]] | Handling of untrusted portal content | PROPOSED | Security Owner | [[Q146]], [[Q154]], [[Q155]], [[Q156]], [[Q158]], [[Q159]], [[Q161]], [[Q162]], [[Q165]] | [[ISSUES-FOR:ADR-0009]] |
| [[ADR-0010]] | Caching, persistence and history | PROPOSED | Technical Lead | [[Q023]], [[Q024]], [[Q026]], [[Q029]], [[Q054]], [[Q055]], [[Q142]], [[Q198]], [[Q207]], [[Q211]], [[Q213]], [[Q215]] | [[ISSUES-FOR:ADR-0010]] |
| [[ADR-0011]] | Contract versioning, capability surface and MCP feature adoption | PROPOSED | Technical Lead | [[Q009]], [[Q010]], [[Q011]], [[Q012]], [[Q013]], [[Q014]], [[Q015]], [[Q087]], [[Q089]], [[Q096]], [[Q097]], [[Q099]], [[Q136]], [[Q137]], [[Q138]], [[Q174]], [[Q184]] | [[ISSUES-FOR:ADR-0011]] |
| [[ADR-0012]] | Performance objectives and benchmarking | PROPOSED | Product Owner | [[Q175]], [[Q176]], [[Q177]], [[Q178]], [[Q179]], [[Q180]], [[Q187]], [[Q206]], [[Q209]], [[Q210]], [[Q219]], [[Q220]], [[Q222]], [[Q234]], [[Q236]], [[Q237]], [[Q238]], [[Q252]] | [[ISSUES-FOR:ADR-0012]] |
| [[ADR-0013]] | Personal data in relayed portal rows | PROPOSED | Legal Counsel | [[Q147]], [[Q148]], [[Q149]], [[Q150]], [[Q151]], [[Q152]], [[Q153]], [[Q248]] | [[ISSUES-FOR:ADR-0013]] |

## Dependencies between records

Some decisions should be taken before others:

- [[ADR-0001]] (what the product is) frames [[ADR-0002]], [[ADR-0005]] and [[ADR-0011]].
- [[ADR-0003]] (authority for reference data) comes before the geography part of [[ADR-0002]].
- Legal Counsel's review in [[ADR-0004]] and the posture in [[ADR-0013]] come before any commercial model in [[ADR-0008]] and any snapshot store in [[ADR-0010]].
- [[ADR-0007]] (caller identity) comes before entitlements or metering in [[ADR-0008]].
- The deadline in [[ADR-0012]] is an input to the failure semantics in [[ADR-0006]].

## Questions and gaps not covered by a record

Questions whose position the audit's records found decided and adequately implemented (for example the read-only rule, [[Q016]]) have no record here. Undecided items that are engineering, documentation or validation work rather than a choice between options are tracked as gaps on their questions, not as records.
