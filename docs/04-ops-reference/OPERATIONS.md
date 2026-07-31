# Operations Guide

## Purpose
This document tells maintainers how to operate the servers after deployment.

## Day-to-day operations
- Check service health.
- Monitor error logs.
- Watch for upstream portal drift.
- Refresh caches when required.
- Review rate-limit warnings.

## Cache operations
For stateful servers, keep a clear refresh procedure and document when a stale cache is acceptable.

## Startup checks
- Confirm config parsing.
- Confirm upstream reachability.
- Confirm required directories exist.
- Confirm the server responds to a local smoke query.

## Failure response
- If upstream is down, return a clear source-unavailable error.
- If a portal schema changes, fail clearly and update the relevant spec.
- If a cached resource disappears, surface the failure and instruct maintainers to refresh the map.

## Maintenance policy
- Prefer small, reviewable fixes.
- Re-run live checks only when necessary.
- Keep maintenance changes documented in the changelog.
