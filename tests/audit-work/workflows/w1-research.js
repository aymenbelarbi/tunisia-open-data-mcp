export const meta = {
  name: 'audit-w1-research',
  description: 'External evidence for the audit: MCP specification, Tunisian legal framework, per-source licences, Tunisian reference data (resumable)',
  phases: [ { title: 'Research', detail: 'one researcher per topic, saved incrementally' } ],
}

const A = '/tmp/claude-0/s/915362962993/scratchpad/audit'
const OPT = (args && args.model) ? { model: args.model } : {}
const VOPT = (args && args.verifyModel) ? { model: args.verifyModel } : {}
const NOVERIFY = !!(args && args.noVerify)
const DONE = {
  type: 'object',
  properties: {
    summary: { type: 'string', description: 'At most 60 words: what you produced and the two most important things in it' },
    complete: { type: 'boolean' },
  },
  required: ['summary', 'complete'],
}

const RESEARCH_RULES = `Rules for external evidence (they come from the audit brief, section "Stage 3"):
- Prefer primary or authoritative sources (the standards body, the government publisher, the official legal gazette/portal, the regulator). For each external claim record: title, publisher/authority, URL, retrieval date (2026-12-11), and the relevant section/article.
- Distinguish what the source explicitly states from your interpretation. Quote sparingly and exactly.
- Do not give legal advice or legal conclusions. Anything involving Tunisian law, personal data, commercial redistribution or licence compatibility must be flagged "requires qualified legal review".
- If a source cannot be reached from here, say so plainly (which URL, what happened) and mark the claim UNVERIFIED rather than filling in from memory. Knowledge from memory may be included only when clearly labelled "from model knowledge, not verified against a source on 2026-12-11".
- Tools: load WebSearch (and WebFetch if offered) with ToolSearch ("select:WebSearch"); you can also use curl from Bash. From this container, modelcontextprotocol.io and legislation-securite.tn respond; catalog.data.gov.tn, dataportal.ins.tn and www.inpdp.tn did not respond to curl (try the search/fetch tools as they may use a different route; try web.archive.org copies where a primary site is unreachable and say that you did).
- Also record what the REPOSITORY itself says or contains on the topic (with repo-relative path:line citations), clearly separated from the external evidence.`


const RESEARCH = [
  { id: 'R1', name: 'MCP protocol and ecosystem facts',
    brief: `Establish the protocol facts the audit needs (categories 8, 9, 11, 12):
1. From the repository: which MCP protocol revision(s) the servers negotiate/advertise, which rmcp version is used, which capabilities are declared (tools, resources, prompts, logging, completions, tasks, etc.), which transports exist, which authorization model is implemented. Cite code (crates/tn-mcp-common/src/identity.rs, crates/tn-mcp-remote, tests/conformance/tests/protocol.rs, remote_lifecycle.rs, handshake_examples.rs) and docs/01-program/{COMPATIBILITY,TRANSPORTS}.md, docs/07-reference/RECON-2026-08.md.
2. From the specification site (modelcontextprotocol.io/specification — find the list of revisions and the latest): the published protocol revisions and dates, what the latest revision requires for lifecycle/initialisation and version negotiation, transports (stdio, Streamable HTTP; status of HTTP+SSE), the authorization framework (OAuth 2.1 resource-server role, protected resource metadata, resource indicators/audience binding, token passthrough prohibition), tool annotations and structured output/outputSchema, resources, prompts, pagination, cancellation, progress, tasks/long-running operations if present, sampling/elicitation/roots, and the security best-practices page (confused deputy, session hijacking, SSRF, prompt injection guidance).
3. A table: protocol feature -> spec status in the latest revision -> what this repository does (cite) -> gap or note.
Write ${A}/research/R1-mcp-protocol.md.` },
  { id: 'R2', name: 'Tunisian legal and regulatory framework for open data, personal data and reuse',
    brief: `Identify the Tunisian legal and regulatory instruments that may govern collecting, processing, combining, redistributing and commercialising open government data, and personal data inside public datasets (audit questions Q057-Q059, Q147-Q153, Q247-Q250, Q248). Candidates to verify against authoritative sources (do not assume they are current or complete): the organic law on personal data protection (Loi organique n° 2004-63 du 27 juillet 2004) and its regulator (INPDP), including any reform bill and Tunisia's accession to Council of Europe Convention 108/108+; the organic law on the right of access to information (Loi organique n° 2016-22 du 24 mars 2016) and the access authority (INAI); the earlier Décret-loi n° 2011-41; the government decree on open public data (Décret gouvernemental n° 2021-3 du 6 janvier 2021 relatif aux données publiques ouvertes); statistical law governing INS data (Loi n° 99-32 du 13 avril 1999 relative au système national de la statistique) and statistical confidentiality; copyright law (Loi n° 94-36) as it bears on databases; any national open-data licence text. For each: official title, number/date, issuing authority, where the authoritative text is published, what it explicitly covers that matters to this product (purpose limitation, lawful basis, retention, data-subject rights, cross-border transfer, prior declaration/authorisation regimes, reuse conditions, commercial reuse, attribution duties), and the open questions for counsel.
Also record what the repository says about privacy, personal data and legal compliance (grep README.md, SECURITY.md, docs/ for "personal", "privacy", "INPDP", "GDPR", "licence", "license", "legal") with citations, and whether any dataset the servers expose could contain personal data according to the repo's own fixtures and docs (for example Interior ministry datasets, cooperative lists with named persons, taxi licence holders) — cite the fixture or doc.
Write ${A}/research/R2-tunisian-law.md, ending with a list "Questions requiring qualified legal review".` },
  { id: 'R3', name: 'Per-source licence, attribution and terms-of-use inventory',
    brief: `Build a source-by-source inventory of licence, attribution and reuse conditions for every data source the servers reach: catalog.data.gov.tn (national CKAN), catalog.agridata.tn, catalogue-data.transport.tn, www.openculture.gov.tn, dataportal.ins.tn (INS), opendata.interieur.gov.tn, environnement.gov.tn workbooks, and the parked ones (data.industrie.gov.tn, registre.data.gov.tn, openbaladiati.tn), plus harvested/third-party resource hosts named in the code.
For each source record separately:
(a) Repository evidence: what licence metadata the captured fixtures actually contain (grep fixtures/ and crates/*/fixtures for license_id, license_title, license_url, "licence", "Licence", "رخصة", "conditions", "CC-BY", "ODbL", "LNDPO"); count the distinct values per portal with a small script; what the code does with licence fields (grep crates/ for license/licence — are they parsed, returned to the model, surfaced in tool output, dropped?); what the docs claim (docs/02-server-specs, docs/04-ops-reference/PORTAL-MATRIX.md, docs/07-reference/RECON-2026-08.md, README.md).
(b) External evidence: the portal's published licence / terms-of-use page and the national open data licence text, if reachable (see rules), with URL and retrieval date; what it explicitly says about attribution, redistribution, commercial reuse, derivative works, and liability.
(c) Gaps: sources with no machine-readable licence, per-dataset licences that differ from the portal default, licences the code never shows the caller, and anything that needs legal review before paid/commercial redistribution.
Write ${A}/research/R3-source-licences.md with one table row per source and a section of raw evidence (commands and counts).` },
  { id: 'R4', name: 'Tunisian reference data, administrative geography and language conventions',
    brief: `Establish the Tunisia-specific reference facts the audit needs (questions Q239-Q246, Q251, Q252), separating external authority from what the repository contains:
1. Administrative geography: the levels (gouvernorat/ولاية, délégation/معتمدية, secteur or imada/عمادة, commune/municipalité/بلدية), current counts and the authority that publishes them, known boundary or count changes over time (for example the 2016-2017 generalisation of municipalities, newly created delegations), official code systems (INS geographic codes, postal codes, ISO 3166-2:TN) and where authoritative reference files are published. Mark every figure with its source and date, or UNVERIFIED.
2. What the repository hardcodes or derives: read crates/tn-mcp-common/src/governorates.rs, crates/tn-html-crawl/src/divisions.rs, crates/tn-ckan-server/src/places.rs, crates/tn-mcp-common/src/text.rs and their tests; list every hardcoded place list, spelling/alias table, Arabic-French mapping, and the stated source and date of each; say what is date-valid/versioned and what is a fixed assumption.
3. Authoritative registries and identifiers relevant to public-sector data: the national business register (RNE) and its identifier, the tax identifier (matricule fiscal), public procurement (TUNEPS/ONMP), budget nomenclature, the list of ministries/public institutions, the official gazette (JORT). For each: authority, what it identifies, whether an open reference dataset exists. Note which of these appear anywhere in the repository (grep) and which do not.
4. Language and locale conventions in the actual captured data: scan fixtures/ and crates/*/fixtures for Arabic-script vs Latin-script content, French accents, mixed-script fields, transliteration variants of the same place (e.g. Sfax/Safaqis/صفاقس, Kef/Le Kef/الكاف, Manouba/Mannouba), date formats (DD/MM/YYYY, YYYY, Arabic month names), decimal and thousands separators, currency mentions (TND, DT, د.ت, millimes), units. Give counts and concrete examples with file paths (write small scripts under ${A}/scratch/R4/).
5. Standards relevant to normalisation: Unicode NFC/NFKC, Arabic letter variants (alef forms, ya/alef maqsura, ta marbuta, hamza), tatweel, diacritics; common romanisation practices for Tunisian place names. State what the repository implements (cite) and what it does not.
Write ${A}/research/R4-tunisia-reference-data.md.` },
]


const wanted = (args && args.only) ? RESEARCH.filter(r => args.only.includes(r.id)) : RESEARCH

const researchPrompt = r => `First read ${A}/CONTEXT.md completely and obey it, including the "Interruption safety" section.

You are a RESEARCHER gathering external evidence for the architecture audit: "${r.name}". Your output file is named in the task below; it may exist in part from an interrupted run — check first and continue. Create it early and save after each sub-topic.

${RESEARCH_RULES}

Task:
${r.brief}

The note must be self-contained, structured with headings and tables, and every claim labelled as one of: REPO-VERIFIED (with path:line), SOURCE-VERIFIED (with URL + retrieval date + section), UNVERIFIED (say why), or INTERPRETATION. Finish with "Limitations of this research" (what could not be reached or established), then the line <!-- RESEARCH-COMPLETE -->. Return the structured result (complete = true only when that marker is written).`

const results = await parallel(wanted.map(r => () => agent(researchPrompt(r), { label: `research:${r.id}`, phase: 'Research', schema: DONE, ...OPT })))
return results.map((r, i) => ({ id: wanted[i].id, result: r }))
