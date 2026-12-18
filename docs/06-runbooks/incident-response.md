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
| **SEV3** | Degraded but correct | Elevated retries, slow refresh, one of the four CKAN portals unavailable |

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

The characteristic signals (the table in [`OBSERVABILITY.md`](../04-ops-reference/OBSERVABILITY.md#portal-drift)
says which a server emits as a `drift_kind` event and which only the live suites or a tool's answer reveal):

- A portal's detected CKAN capabilities changed between startups (a drift signal in the log and in the metrics, [`OBSERVABILITY.md`](../04-ops-reference/OBSERVABILITY.md)).
- A mapped `resource_id` in a resource map (`crates/tn-ckan-server/resources/*.toml`) no longer resolves; the `find_*` tool that uses it names the resource in its answer.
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
  preferable to transmitting over an unverified channel. The `Safety guards` step of `ci.yml` blocks the bypass, and `./scripts/ci-local.sh` runs it; do not work
  around it under time pressure.

## Upstream outage

Return a clear source-unavailable error. Do not serve stale observation data as current —
this is explicit in the INS spec and is the SEV1 failure mode.

**An outage is counted by the weekly drift run, which needs a runner.** The open issue
labelled `portal-unreachable` (#66) holds, for each host that did not answer, the date of its
first failed run and the number of runs in a row it has failed; the table in its body is that
state. `portal-drift.yml` updates it when it runs, retitles it from the third weekly run, and
closes it when every host answers. GitHub Actions does not run on this account, so the count
moves only when someone runs the live suites by hand ([`smoke-tests.md`](smoke-tests.md)) and
edits the issue. What is above the bot's section in the issue body is yours and is kept. Write
the state in the same form:
`<!-- drift-state:begin {"host":{"since":"YYYY-MM-DD","runs":N}} -->` and
`<!-- drift-state:end -->`. To list the hosts a drift log shows unreachable:
`scripts/drift-unreachable.sh drift.log`.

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
