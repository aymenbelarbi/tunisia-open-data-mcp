# Incident Response

## Purpose
What to do when a server misbehaves in production. The dominant incident class in this
family is **upstream portal drift**, not code failure — five of nine documented endpoints
had already drifted or died before any code was written.

## Severity

| Level | Definition | Examples |
|---|---|---|
| **SEV1** | Wrong data returned as if correct | Stale rows served as live; a partial crawl presented as complete; a mis-parsed table returned as tidy |
| **SEV2** | A portal is unavailable | Upstream down, TLS pin expired, endpoint moved |
| **SEV3** | Degraded but correct | Elevated retries, slow refresh, one portal of five unavailable |

**Silent-wrong-answer beats loud-failure in severity.** A server that returns nothing is
obvious; a server that returns confidently wrong statistics is not.

## First response

1. **Identify the portal and tool** from the structured logs — every event carries both.
2. **Reproduce with a smoke test** (`docs/06-runbooks/smoke-tests.md`). This separates
   "our code broke" from "the portal changed".
3. **Check the known-limitations list** (`docs/04-ops-reference/KNOWN-LIMITATIONS.md`)
   before treating anything as novel. registre 502s, interieur TCP resets and INS transient
   DNS failures are documented, expected, and handled by retry.

## Portal drift

The characteristic signals:

- A portal's detected CKAN capabilities changed between startups.
- A mapped `resource_id` in `resources.toml` no longer resolves.
- A resource stopped being `datastore_active`.
- A scraper's selectors match zero elements on a page that previously had many.
- Dataset counts moved sharply.

**Response:** fail closed for the affected surface, then
1. re-run reconnaissance,
2. update `docs/07-reference/RECON-2026-08.md` with fresh evidence,
3. update `ENDPOINT-REFERENCE.md` and the affected per-MCP spec,
4. update the code and add a regression test.

Update the evidence document **first**. The reason the specs were wrong is that endpoint
claims were written without measurements attached.

## TLS pin failure

If `*.data.gov.tn` starts failing verification, the pinned Sectigo intermediate has expired
or the portal changed certificates.

- Re-fetch and inspect the intermediate (see `troubleshooting.md`).
- If the portal **fixed** its chain, remove the pin and record it — that is good news worth
  documenting.
- **Never disable verification as an incident mitigation.** Taking a portal offline is
  preferable to transmitting over an unverified channel. CI blocks the bypass; do not work
  around it under time pressure.

## Upstream outage

Return a clear source-unavailable error. Do not serve stale observation data as current —
this is explicit in the INS spec and is the SEV1 failure mode.

**The weekly drift run counts an outage for you.** The open issue labelled
`portal-unreachable` (#66) holds, for each host that did not answer, the date of its first
failed run and the number of runs in a row it has failed; the table in its body is that
state. From the third weekly run the job fails, the issue is retitled with the host and the
weeks, and it is labelled `priority:P1`. When every host answers, the next run closes it.
What is above the bot's section in the issue body is yours and is kept. To start a count
from an earlier date — an outage that began before the run kept state — write the state
by hand, in the same form:
`<!-- drift-state:begin {"host":{"since":"YYYY-MM-DD","runs":N}} -->` and
`<!-- drift-state:end -->`.

For a *dead* portal, follow the MCP-08 precedent: park the server, document the failure
with evidence, route users to the national catalog if it carries the content, and record a
re-check trigger. Do not leave a server pointed at a host that cannot answer.

## Communication

- SEV1: state plainly what data was wrong, over what window, and which tools were affected.
  Do not soften it.
- SEV2/3: note the affected portal and whether other portals are unaffected — in the
  bundled server, one portal being down is not an outage.

## After the incident

- Add a regression test. Every measured fact in the recon document should be either a
  fixture test or a scheduled live check; anything that broke without a test is a gap.
- Update `KNOWN-LIMITATIONS.md` if a new constraint was discovered.
- Record the change in the changelog.
- Prefer small, reviewable fixes over broad rewrites under pressure.
