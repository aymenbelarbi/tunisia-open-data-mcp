# Incident Response

This runbook tells an operator what to do when a server misbehaves in production. The
dominant incident class in this family is upstream portal drift and not a code failure: five of
nine documented endpoints had already drifted or died before any code was written.

![Identify the portal and the tool from the structured logs, then reproduce with a smoke test. If the incident is a security incident, stop and contain it first. Otherwise, if the symptom is in the known-limitations list, it is expected and the server's retry handles it. Otherwise, if the smoke test shows the portal changed, treat it as portal drift: fail closed for the surface, update the evidence, then the code. If the portal did not change, the fault is in the code: fix it and add a regression test.](../assets/diagrams/incident-triage.svg)

## Contents

- [Severity](#severity)
- [First response](#first-response)
- [Portal drift](#portal-drift)
- [TLS pin failure](#tls-pin-failure)
- [Upstream outage](#upstream-outage)
- [Security incidents](#security-incidents)
- [Communication](#communication)
- [After the incident](#after-the-incident)
- [Tabletop record: a leaked token, 2026-12-19](#tabletop-record-a-leaked-token-2026-12-19)

## Severity

| Level | Definition | Examples |
|---|---|---|
| **SEV1** | Wrong data returned as if correct | Stale rows served as live; a partial crawl presented as complete; a mis-parsed table returned as tidy |
| **SEV2** | A portal is unavailable | Upstream down, TLS pin expired, endpoint moved |
| **SEV3** | Degraded but correct | Elevated retries, slow refresh, one of the five CKAN portals unavailable |
| **SEC** | A security incident, handled beside the SEV level of its effect | A leaked or misused bearer token, a vulnerable dependency or release, a report received through the advisory channel |

A silent wrong answer ranks above a loud failure. A server that returns nothing is obvious, and
a server that returns confidently wrong statistics is not.

## First response

1. Identify the portal and the tool from the structured logs. Every event carries both.
2. Reproduce with a smoke test (`docs/06-runbooks/smoke-tests.md`). This separates "our code
   broke" from "the portal changed".
3. If it is a security incident (a token seen where it should not be, an unexplained spike of
   requests under one label, a report through [`SECURITY.md`](../../SECURITY.md)), stop here
   and go to [Security incidents](#security-incidents). Containment comes before diagnosis, and
   nothing is posted publicly before the advisory step.
4. Check the known-limitations list (`docs/04-ops-reference/KNOWN-LIMITATIONS.md`) before
   treating anything as novel. registre 502s, interieur TCP resets and INS transient DNS
   failures are documented and expected, and retry handles them.

## Portal drift

[`OBSERVABILITY.md`](../04-ops-reference/OBSERVABILITY.md#portal-drift) lists which signals a server emits as a `drift_kind`
event, and which only the live suites or a tool's answer reveal.

| What you see | Where |
|---|---|
| A portal's CKAN capabilities changed between two starts | the log and the metrics |
| A mapped `resource_id` (`crates/tn-ckan-server/resources/*.toml`) no longer resolves | the answer of the `find_*` tool that uses it |
| A resource stopped being `datastore_active` | the log |
| A scraper's selectors match nothing on a page that had many | the log |
| Dataset counts moved sharply | the live suites |

Fail closed for the affected surface, then:

| Step | Do |
|---|---|
| 1 | Run the reconnaissance again |
| 2 | Update the evidence, `docs/07-reference/RECON-2026-08.md`, before anything else: a claim with no measurement attached is the one that goes stale |
| 3 | Update `ENDPOINT-REFERENCE.md` and the affected per-MCP spec |
| 4 | Update the code, with a regression test |

## TLS pin failure

![A certificate diagram. The certificate of data.gov.tn is issued by the intermediate Sectigo Public Server Authentication CA DV R36, which is signed by the public root R46. The server sends another, older intermediate instead, which did not issue it, so the chain cannot be built. The programs carry the right intermediate themselves, check it against its root and its revocation list, and the chain holds.](../assets/diagrams/certificate-chain.svg)

If `*.data.gov.tn` starts failing verification, the pinned Sectigo intermediate has expired or
the portal changed certificates.

- Re-fetch and inspect the intermediate (see `troubleshooting.md`).
- If the portal fixed its chain, remove the pin and record it.
- Never disable verification as an incident mitigation. Taking a portal offline is preferable to
  transmitting over an unverified channel. The `Safety guards` step of `ci.yml` blocks the
  bypass, and `./scripts/ci-local.sh` runs it. Do not work around it under time pressure.

## Upstream outage

Return a clear source-unavailable error. Never serve stale observations as current: that is the SEV1 failure. `tn-ins-mcp`
does answer `list_ins_cubes`, `describe_ins_cube`, `search` and `fetch` from the INS catalogue recorded on 2026-08-02, dated,
marked as recorded and with no observation in it
([ADR-0017](../05-architecture/decisions/ADR-0017-recorded-ins-catalogue.md)).

**The count of an outage** lives in the newest issue labelled `portal-unreachable` that holds one, open or closed: for each host, the date of
its first failed run and the number of runs in a row it has failed. A host counts when it cannot be reached or its certificate
has run out. The issue is closed while it only counts. On the run on which a host reaches three weeks, the weekly run fails once
and opens the issue; after that it stays green. Every run names the hosts it did not check on its own page.

| Case | What to do |
|---|---|
| GitHub starts the weekly run | nothing: `portal-drift.yml` keeps the count, opens and retitles the issue on the third run, and closes it when no host is past three weeks |
| The issue is open | look up the host in the table of the job `reach` of the same run. `inside Tunisia only` means that the site works and is closed to GitHub's network: nothing is broken, and only [a relay](relay.md) lets the run check it. Any other outcome: [`reach-ladder.md`](reach-ladder.md) |
| You know the outage and can do nothing about it | close the issue. It opens again only for a host that reaches three weeks anew |
| GitHub starts no job that week | run the live suites by hand ([`smoke-tests.md`](smoke-tests.md)) and edit the issue |
| The count must go on from an older issue | copy its state into the newest issue. The transport portal stood at 10 failed runs in #66, closed on 2026-12-20; #488 restarted each host at 1 |
| You edit the state | keep its form: `<!-- drift-state:begin {"host":{"since":"YYYY-MM-DD","runs":N}} -->` and `<!-- drift-state:end -->`. A host with `"told":true` has failed a run already and fails no other. What stands above it is yours and is kept |
| You have a drift log | `scripts/drift-unreachable.sh drift.log` lists the hosts that nobody could read |

**A dead portal** follows the MCP-08 precedent: park the server, document the failure with evidence, send users to the national
catalog if it carries the content, and record when to check again. Do not leave a server pointed at a host that cannot answer.

## Security incidents

These are application-level steps for the mechanisms that exist today, and they do not design a
deployment. Where an operator's layer in front (a proxy, a firewall) can do the same thing
faster, use it as well. The remote edge is built as decided in
[ADR-0007](../05-architecture/decisions/ADR-0007-remote-edge-identity-and-authorisation.md):
static bearer tokens, one per client application, each with a label. A server in
[OAuth mode](../04-ops-reference/DEPLOYMENT.md#oauth-mode) has no token of its own to remove; the
last paragraph of the next section covers it.

### Token compromise

A leaked token lets its holder spend the portals' capacity through this server. It exposes no private data, because the
servers hold none.

![A sequence diagram of a leaked token. The operator finds the token's label in the log, or treats every label as suspect, and deletes its line from the token file. The server reads the file again within 30 seconds, with no restart. When someone sends the old token, the server answers 401. The operator gives the holder a new token under a new label, and the holder's requests work again. Then the operator reads what the old token did in the logs that were kept, and records it.](../assets/diagrams/token-compromise.svg)

| Step | How |
|---|---|
| 1. Find the label | every authenticated request is an event with `event="request"` and `token=<label>` at `info` ([events](../04-ops-reference/OBSERVABILITY.md#security-events-of-the-remote-edge)), where the logs were kept. If you have the leaked value, find its line in the token file. If nothing identifies it, rotate every label |
| 2. Contain it | delete its line from the file named by `TN_MCP_TOKEN_FILE` and save. The server checks the file at most every five seconds and refuses the token within 30, with no restart and no connection dropped ([rotation](../04-ops-reference/DEPLOYMENT.md#token-rotation-and-compromise); `crates/tn-mcp-remote/tests/edge.rs::a_token_removed_from_the_file_is_refused_without_a_restart`) |
| 3. Check it | the log says `token file reloaded` and lists the labels accepted; the old token gets `401`. `token file not reloaded` means that the file failed a check and the old set is still in force |
| 4. Replace it | give the holder a new token on a new line with a new label. Never reuse the label of a removed token |
| 5. Read what it did | requests by `token`, `peer` and `status`. Refusals are sampled, so the counters (`auth_failures`, `rate_limited`) are the total. If the logs were not kept, say so |
| 6. Record it | the label, the times of the report, the containment and the check, and what was found |

| Another mode | What changes |
|---|---|
| Tokens from `TN_MCP_TOKEN` | only a restart removes one, and every client is interrupted. Move to a token file at the next change |
| OAuth mode | contain at the authorization server: withdraw the grant or disable the client. The leaked token stays valid until it expires; to end it sooner, remove the signing key there and restart this server. The label in the log is a hash ([how it is made](../04-ops-reference/DEPLOYMENT.md#callers-logs-and-limits)) |

Per-label rate buckets limit what one token can spend meanwhile. They do not stop it.

### Abuse of capacity without a leak

A caller that holds a valid token and is too heavy shows as `rate_limited` events under one
label. Remove or replace that label as above. The edge does not read request bodies and detects
no extraction (ADR-0007 item 5), so a caller reading many pages inside its limit is not an
incident the application can see. A request flood that never authenticates is counted in
`auth_failures` and sampled in the log; one sent with an `Origin` that is not allowed is counted
in `origin_refused` instead. The layer in front cuts it by address.

There is no public mode to close. A start that sets `TN_MCP_AUTH=public` or `TN_MCP_PUBLIC_ACK`
is refused.

### A vulnerable dependency or release

| Step | Do |
|---|---|
| 1. Assess | what does the advisory reach in this tree? Read the lockfile and the floors (`tests/conformance/tests/security_floors.rs`), run `cargo audit` and `cargo deny` as the gate does ([`local-gate.md`](local-gate.md)). Nothing local runs on a timer |
| 2. Fix | on a branch, privately if the report came privately: raise the floor and its entry in `security_floors.rs`, or patch the code, with a regression test |
| 3. Release | through the local route ([`release-local.md`](release-local.md)). Only the latest release receives fixes ([`SECURITY.md`](../../SECURITY.md)) |
| 4. Withdraw | an affected release that is dangerous to keep: mark it a pre-release, or delete the GitHub release and its assets. The tag stays ([how](release-local.md#withdrawing-a-release)). Say why in the advisory |
| 5. Tell operators | the version to upgrade to, and to rotate tokens if the flaw could have exposed them |

### Advisory publication

Reports arrive through GitHub Security Advisories ([`SECURITY.md`](../../SECURITY.md)).

1. Acknowledge within the window `SECURITY.md` states.
2. Reproduce on a fixture or a local server, never against a live portal.
3. Fix privately in the advisory's own workspace where possible, release, then publish the
   advisory with the affected and fixed versions, the cause in one paragraph and the credit the
   reporter asked for.
4. Add the entry to `CHANGELOG.md` and, if a dependency was behind it, to the accepted or closed
   advisories in [`SECURITY-MODEL.md`](../01-program/SECURITY-MODEL.md).

A triage timeline for reports (time to first assessment, time to a fix) is for the Security
Owner to set. It is not written here and not in `SECURITY.md` until set.

### Who is told what, and when

| Event | Told | What | When |
|---|---|---|---|
| Token containment done | The holder of the token, privately | That the token was removed, the new one, and why | After containment; the owner sets any deadline |
| A token leak that exposed other operators' tokens | Operators of the affected deployments | Which labels, what to rotate | The owner sets the timeline |
| Vulnerable release withdrawn | Everyone, through the advisory and the release page | Affected and fixed versions, what to do | With the fixed release |
| Report received | The reporter | Acknowledgement, then the outcome | Within the window in `SECURITY.md` |
| Anything that touches a legal duty to notify | Not decided here | See below | n/a |

**Duty to notify.** The servers keep no accounts and no stored user data
([`DATA-HANDLING.md`](../04-ops-reference/DATA-HANDLING.md)), but peer addresses and token labels
are in the logs an operator keeps. Whether any notification duty applies, and to whom, comes from
a qualified legal review and not from this runbook. That question is open and has no recorded
answer; the owner is the Security Owner. Until there is one, do not write a notification
statement in an advisory or a message, and do not state that none is required.

## Communication

- SEV1: state plainly what data was wrong, over what window, and which tools were affected. Do
  not soften it.
- SEV2 and SEV3: name the affected portal and say whether other portals are unaffected. In the
  bundled server, one portal being down is not an outage.

## After the incident

- Add a regression test. Every measured fact in the recon document should be either a fixture
  test or a scheduled live check, and anything that broke without a test is a gap.
- Update `KNOWN-LIMITATIONS.md` if a new constraint was discovered.
- Record the change in the changelog.
- Prefer small, reviewable fixes over broad rewrites under pressure.

## Tabletop record: a leaked token, 2026-12-19

A desk exercise run by an agent on the documents and the code of release 0.11.0, not an exercise
with people. Scenario: the token labelled `ci-bot` is posted in a public issue. The steps are
those of [Token compromise](#token-compromise).

| Step | Result | Time |
|---|---|---|
| Find the label | The `request` events carry `token`, `peer` and `status` at `info`, so a retained log answers it. The deployment guide named a debug-level line instead | n/a |
| Remove the line, save the file | `crates/tn-mcp-remote/tests/edge.rs::a_token_removed_from_the_file_is_refused_without_a_restart` shows the token refused with `401` and another token still served, with no restart; the test allows up to ten seconds | The design bound is 30 seconds; the test does not measure it |
| Confirm | `token file reloaded` lists the labels now accepted; a request with the old token returns `401` | n/a |
| Rotation of a token given in `TN_MCP_TOKEN` | Restart only; every client is interrupted | Operator-dependent |

Gaps found, and what was done about each:

1. The deployment guide's leak procedure said to look for a `debug`-level line that needs
   `RUST_LOG=tn_mcp_remote=debug`; the `info` event already carries the label. Corrected in
   [`DEPLOYMENT.md`](../04-ops-reference/DEPLOYMENT.md#token-rotation-and-compromise).
2. Attribution after the fact needs logs the operator kept; the application keeps none. Written as
   an operator duty in [`DATA-HANDLING.md`](../04-ops-reference/DATA-HANDLING.md).
3. No measured containment time exists. Not measured here; a person running the exercise on a
   real deployment should time it.
4. There is no per-token usage count in the metrics, only the log events; counting by label means
   reading the logs. Not changed.
5. The triage timeline and the notification question are for the Security Owner and a qualified
   legal review. Open.

**Open:** a tabletop with the owner and an operator, which is the part of the acceptance criteria
an agent cannot do.
