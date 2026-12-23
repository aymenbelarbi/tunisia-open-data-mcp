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
| **SEV3** | Degraded but correct | Elevated retries, slow refresh, one of the four CKAN portals unavailable |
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

The table in [`OBSERVABILITY.md`](../04-ops-reference/OBSERVABILITY.md#portal-drift) says which
signals a server emits as a `drift_kind` event and which only the live suites or a tool's answer
reveal. The characteristic signals are:

- A portal's detected CKAN capabilities changed between startups. This is a drift signal in the
  log and in the metrics ([`OBSERVABILITY.md`](../04-ops-reference/OBSERVABILITY.md)).
- A mapped `resource_id` in a resource map (`crates/tn-ckan-server/resources/*.toml`) no longer
  resolves; the `find_*` tool that uses it names the resource in its answer.
- A resource stopped being `datastore_active`.
- A scraper's selectors match zero elements on a page that previously had many.
- Dataset counts moved sharply.

The response is to fail closed for the affected surface, then:

1. re-run reconnaissance;
2. update `docs/07-reference/RECON-2026-08.md` with fresh evidence;
3. update `ENDPOINT-REFERENCE.md` and the affected per-MCP spec;
4. update the code and add a regression test.

Update the evidence document first. An endpoint claim written without a measurement attached
is the one that goes stale.

## TLS pin failure

If `*.data.gov.tn` starts failing verification, the pinned Sectigo intermediate has expired or
the portal changed certificates.

- Re-fetch and inspect the intermediate (see `troubleshooting.md`).
- If the portal fixed its chain, remove the pin and record it.
- Never disable verification as an incident mitigation. Taking a portal offline is preferable to
  transmitting over an unverified channel. The `Safety guards` step of `ci.yml` blocks the
  bypass, and `./scripts/ci-local.sh` runs it. Do not work around it under time pressure.

## Upstream outage

Return a clear source-unavailable error. Do not serve stale observation data as current: the
INS spec says so, and serving it is the SEV1 failure mode. `tn-ins-mcp` does answer
`list_ins_cubes`, `describe_ins_cube`, `search` and `fetch` from the INS catalogue recorded on
2026-08-02, dated and marked as recorded, with no observation in it
([ADR-0017](../05-architecture/decisions/ADR-0017-recorded-ins-catalogue.md)).

The weekly drift run counts an outage, and it needs a runner. The open issue labelled
`portal-unreachable` holds, for each host that did not answer, the date of its first
failed run and the number of runs in a row it has failed. The table in its body is that state.
`portal-drift.yml` updates it when it runs, opens one when none is open, retitles it from the
third weekly run, and closes it when every host answers.

In a week when GitHub starts no job, the count moves only when someone runs the live suites by
hand ([`smoke-tests.md`](smoke-tests.md)) and edits the issue. #66 was kept that way, and was
closed on 2026-12-20 with the transport portal at 10 failed runs in a row. The run of
2026-12-21 found no open issue and opened #488 with each host at 1; #488 was closed the same
day, after triage. To continue a count, reopen the issue that holds it before the next run.
What is above the bot's section in the issue body is yours and is kept. Write the state in the
same form:
`<!-- drift-state:begin {"host":{"since":"YYYY-MM-DD","runs":N}} -->` and
`<!-- drift-state:end -->`. To list the hosts a drift log shows unreachable, run
`scripts/drift-unreachable.sh drift.log`.

For a dead portal, follow the MCP-08 precedent: park the server, document the failure with
evidence, route users to the national catalog if it carries the content, and record a re-check
trigger. Do not leave a server pointed at a host that cannot answer.

## Security incidents

These are application-level steps for the mechanisms that exist today, and they do not design a
deployment. Where an operator's layer in front (a proxy, a firewall) can do the same thing
faster, use it as well. The remote edge is built as decided in
[ADR-0007](../05-architecture/decisions/ADR-0007-remote-edge-identity-and-authorisation.md):
static bearer tokens, one per client application, each with a label. A server in
[OAuth mode](../04-ops-reference/DEPLOYMENT.md#oauth-mode) has no token of its own to remove; the
last paragraph of the next section covers it.

### Token compromise

A token that leaks lets its holder spend the portals' capacity through this server. It exposes
no private data, because the servers hold none. The cost of a leak is capacity, and the cost of
the cure is that the holder is refused until it has a new token.

1. Identify the label. Every request that passed authentication is an event with
   `event="request"` and `token=<label>` at `info`
   ([`OBSERVABILITY.md`](../04-ops-reference/OBSERVABILITY.md#security-events-of-the-remote-edge)),
   where the operator kept the logs. If the leaked value is known, find its line in the token
   file. If nothing identifies it, treat every label as suspect and rotate all.
2. Contain by removing the line. Delete the token's line from the file named by
   `TN_MCP_TOKEN_FILE` and save it. The server re-reads the file when its modification time or
   size changes, checks it at most every five seconds, and refuses a removed token from the next
   request. The bound is 30 seconds, with no restart and no connection dropped
   ([`DEPLOYMENT.md`](../04-ops-reference/DEPLOYMENT.md#token-rotation-and-compromise);
   `crates/tn-mcp-remote/tests/edge.rs::a_token_removed_from_the_file_is_refused_without_a_restart`).
   A file that fails the checks changes nothing: the old set stays in force and one warning
   `token file not reloaded` says why. Read the log for `token file reloaded` and the labels now
   accepted, or send one request with the old token and expect `401`.
3. If the tokens came from `TN_MCP_TOKEN`, a restart is the only way, because the whole set is
   read once. Every connected client is interrupted and, with one shared token, all are locked
   out until they hold the new one. Move the deployment to a token file at the next change.
4. Issue the holder a new token on a new line with a new label, as in the rotation steps. Never
   reuse the label of a removed token, so that older log lines stay attributable.
5. Look at what the token did in the retained logs: request counts by `token`, `peer` and
   `status`. Refusals are sampled, so the counters (`auth_failures`, `rate_limited`) are the
   total and the lines are examples. If the logs were not kept, say so in the record.
6. Record the label, the time of the report, of containment and of the check, and what was
   found.

Per-label rate buckets limit what one token can spend while this goes on, and they do not stop
it.

In OAuth mode, contain at the authorization server: withdraw the grant or disable the client, so
that no new token is issued. The leaked token stays valid until it expires. To end it sooner,
remove the signing key there and restart this server, which refuses every token signed with that
key. The label in the log is a hash of the token's issuer, subject and client
([how it is made](../04-ops-reference/DEPLOYMENT.md#callers-logs-and-limits)).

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

1. Assess exposure. Ask what the advisory reaches in this tree. Read the lockfile and the
   advisory floors (`tests/conformance/tests/security_floors.rs`), run `cargo audit` and
   `cargo deny` as the gate does ([`local-gate.md`](local-gate.md)), and decide which servers and
   modes are affected. Nothing local runs on a timer, so advisories published after a merge
   appear only when someone runs the scan.
2. Fix on a branch, privately if the report came privately. Raise the dependency floor and its
   entry in `security_floors.rs`, or patch the code, with a regression test.
3. Release the fix through the local route ([`release-local.md`](release-local.md)). Only the
   latest release receives fixes ([`SECURITY.md`](../../SECURITY.md)).
4. Withdraw an affected release when it is dangerous to keep available: mark it a pre-release or
   delete the GitHub release and its assets; the tag stays
   ([`release-local.md`](release-local.md#withdrawing-a-release)). Say why in the advisory.
5. Tell operators what to do: upgrade to the named version, and rotate tokens if the flaw could
   have exposed them.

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
