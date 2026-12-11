---
name: Portal drift
about: An upstream portal changed — moved endpoint, altered schema, vanished resource
title: "[drift] "
labels: ["portal-drift", "area:ckan", "type:bug", "blocked:upstream"]
---

## Which portal

<!-- e.g. catalog.agridata.tn (MCP-02) -->

## What changed

<!-- Endpoint moved / schema changed / resource disappeared / capability lost / TLS changed -->

## Evidence

Paste the exact command and the response. Status code and the first ~100 bytes of the body
are usually enough.

```sh
curl -sS -o /dev/null -w '%{http_code}\n' "https://..."
```

**Expected:**
**Got:**

## What the docs currently say

<!-- Quote the line from the spec or ENDPOINT-REFERENCE.md that is now wrong -->

## Impact

- [ ] A tool returns wrong data (**highest severity** — worse than an outage)
- [ ] A tool errors
- [ ] A cache or resource map is stale
- [ ] Docs only

---

Drift is routine in this project, not exceptional. Five of nine documented endpoints had
already moved or died before the first line of code was written.

Fix order: update `docs/07-reference/RECON-2026-08.md` first with the evidence, then
`ENDPOINT-REFERENCE.md`, then the per-MCP spec, then the code plus a regression test.
