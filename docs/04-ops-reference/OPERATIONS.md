# Operations Guide

This page tells the maintainer of a running server where each operating topic lives and what
the standing practice is. Each topic has one owner document, and this page points to it.

## Where to look for each task

| To | Read |
|---|---|
| Install or run a server, set environment variables, run remote mode | [`DEPLOYMENT.md`](DEPLOYMENT.md) |
| Put a server online, update it, roll it back or take it down, place by place | [`hosting/README.md`](hosting/README.md) |
| Check a deployed server from outside | `scripts/check-deployment.py`, with its address and its token file |
| Check service health (`/healthz`, `/readyz`, `list_portals`) | [`DEPLOYMENT.md`](DEPLOYMENT.md#endpoints), [`startup.md`](../06-runbooks/startup.md) |
| Monitor error logs and counters; know which signal to alert on | [`OBSERVABILITY.md`](OBSERVABILITY.md) |
| Watch for upstream portal drift | [`OBSERVABILITY.md`](OBSERVABILITY.md#portal-drift), [`smoke-tests.md`](../06-runbooks/smoke-tests.md) |
| Refresh caches | [`cache-refresh.md`](../06-runbooks/cache-refresh.md) |
| Diagnose a symptom | [`troubleshooting.md`](../06-runbooks/troubleshooting.md) |
| Respond to an incident | [`incident-response.md`](../06-runbooks/incident-response.md) |
| Check a change or cut a release | [`local-gate.md`](../06-runbooks/local-gate.md), [`release-local.md`](../06-runbooks/release-local.md) |
| Know what is not supported or not known | [`KNOWN-LIMITATIONS.md`](KNOWN-LIMITATIONS.md) |

Review rate-limit pressure in the logs. A `search` job that only waited for this server's own
request limit is reported as `failed` with that reason, not as a portal failure. The limits are
in [`ENDPOINT-REFERENCE.md`](ENDPOINT-REFERENCE.md).

## Who owns a cache

Each cache has one owner and explicit windows, and two processes must not share a cache
directory. The windows, and when a stale answer is acceptable, are in
[`state-and-cache-policy.md`](../05-architecture/state-and-cache-policy.md). How to refresh each
surface is in [`cache-refresh.md`](../06-runbooks/cache-refresh.md).

## What to check when a server starts

![A server that serves CKAN portals reads its configuration from environment variables, checks the pinned certificate, then answers initialize and tools/list at once. In the background it checks each portal with one call, status_show or for the culture catalogue a page of its list, records the capabilities and compares them with the baseline, and marks the portal available, or unavailable with a reason and checks it again later. A server that does not serve CKAN portals makes no request at startup and discovers on first use.](../assets/diagrams/startup-sequence.svg)

[`startup.md`](../06-runbooks/startup.md) says what each server does at startup and what to
check when one will not come up. To confirm that a server answers, send `tools/list` and one
tool call ([`smoke-tests.md`](../06-runbooks/smoke-tests.md)).

## What a server does when something fails

- A portal is down: the server answers with a retryable `portal_unavailable` error that says
  so, and `list_portals` reports why. It never serves stale observations as current.
  `tn-ins-mcp` still lists and describes the INS cubes then, from the catalogue recorded on
  2026-08-02, and marks the answer as recorded
  ([ADR-0017](../05-architecture/decisions/ADR-0017-recorded-ins-catalogue.md)).
- A portal's schema changes: fail clearly, and update the evidence document and the relevant
  spec ([`incident-response.md`](../06-runbooks/incident-response.md#portal-drift)).
- A resource in a committed map disappears: the tool that uses it names the resource. You
  re-check the map against the portal with `scripts/stamp-resource-map.sh`, which dates the map
  only when every pinned resource answers.

## Maintenance practice

- Size a fix as [`CONTRIBUTING.md`](../../CONTRIBUTING.md#commit-size-as-measured-rather-than-as-wished)
  says: one coherent unit per commit, bounded by the unit and not by a line count.
- Re-run live checks only when necessary, by hand. They are not part of the local gate.
- After a live check of the maps and grids, write its day into `features.toml` and `grids.toml`: callers read there
  when a layer was last compared with its publisher, and whether a later check got no answer
  ([`smoke-tests.md`](../06-runbooks/smoke-tests.md#maps-and-grids)).
- Record maintenance changes in the changelog.
