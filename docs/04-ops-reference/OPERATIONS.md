# Operations Guide

## Purpose
This document tells maintainers how to operate the servers after deployment. Each
topic has one owner: this page says where to look and what the standing practice is.

## Day-to-day operations

| To | Read |
|---|---|
| Install or run a server, set environment variables, run remote mode | [`DEPLOYMENT.md`](DEPLOYMENT.md) |
| Check service health (`/healthz`, `/readyz`, `list_portals`) | [`DEPLOYMENT.md`](DEPLOYMENT.md#endpoints), [`startup.md`](../06-runbooks/startup.md) |
| Monitor error logs and counters; know which signal to alert on | [`OBSERVABILITY.md`](OBSERVABILITY.md) |
| Watch for upstream portal drift | [`OBSERVABILITY.md`](OBSERVABILITY.md#portal-drift), [`smoke-tests.md`](../06-runbooks/smoke-tests.md) |
| Refresh caches | [`cache-refresh.md`](../06-runbooks/cache-refresh.md) |
| Diagnose a symptom | [`troubleshooting.md`](../06-runbooks/troubleshooting.md) |
| Respond to an incident | [`incident-response.md`](../06-runbooks/incident-response.md) |
| Check a change or cut a release | [`local-gate.md`](../06-runbooks/local-gate.md), [`release-local.md`](../06-runbooks/release-local.md) |
| Know what is not supported or not known | [`KNOWN-LIMITATIONS.md`](KNOWN-LIMITATIONS.md) |

Review rate-limit pressure in the logs: a `search` job that only waited for this server's own
request limit is reported as `failed` with that reason, not as a portal failure; the limits are in
[`ENDPOINT-REFERENCE.md`](ENDPOINT-REFERENCE.md).

## Cache operations
Caches have one owner and explicit windows; two processes must not share a cache directory.
The windows, and when a stale answer is acceptable, are in
[`state-and-cache-policy.md`](../05-architecture/state-and-cache-policy.md); how to refresh each
surface is in [`cache-refresh.md`](../06-runbooks/cache-refresh.md).

## Startup checks
What each server does at startup, and what to check when one will not come up, is in
[`startup.md`](../06-runbooks/startup.md). To confirm a server answers, send `tools/list` and one
tool call ([`smoke-tests.md`](../06-runbooks/smoke-tests.md)).

## Failure response
- If a portal is down, the server answers with a retryable `portal_unavailable` error that says
  so, and `list_portals` reports why; it never serves stale observations as current.
- If a portal's schema changes, fail clearly and update the evidence document and the relevant
  spec ([`incident-response.md`](../06-runbooks/incident-response.md#portal-drift)).
- If a resource in a committed map disappears, the tool that uses it names the resource; re-check
  the map against the portal with `scripts/stamp-resource-map.sh`, which dates it only when every
  pinned resource answers.

## Maintenance policy
- Size a fix as [`CONTRIBUTING.md`](../../CONTRIBUTING.md#commit-size-as-measured-rather-than-as-wished)
  says: one coherent unit per commit, bounded by the unit and not by a line count.
- Re-run live checks only when necessary, by hand: they are not part of the local gate.
- Keep maintenance changes documented in the changelog.
