# Portal Matrix

> **This document has moved.** The matrix is maintained in one place.

- **Canonical portal matrix:** [`docs/04-ops-reference/PORTAL-MATRIX.md`](../04-ops-reference/PORTAL-MATRIX.md)
- **Measured evidence:** [`RECON-2026-08.md`](./RECON-2026-08.md)

## One-line status (2026-08-01, re-probed 2026-12-11)

| MCP | Status |
|---|---|
| 01 data.gov.tn | Live — CKAN 2.9.7, 2,946 datasets (2026-12-11), TLS pin required |
| 02 agridata | Live — CKAN 2.10.4, 1,164 datasets (2026-12-11), 62% DataStore |
| 03 INS | Live — Prognoz POX, 78 cubes (2026-08-01), HTTP only. **On 2026-12-11 it refused every request from the development network** (REVERIFY-2026-12-11 § 2) |
| 04 transport | **Unreachable since 2026-10-12** — TLS reset after the ClientHello (#66). 136 datasets at the corrected host when last counted (2026-08-01) |
| 05 openculture | Live — CKAN 2.11.7 (2.5.3 until 2026), 328 datasets, HTTP only |
| 06 interieur | No API — CakePHP, 210 datasets (2026-08-17). Reachable: the 2026-08-03 failure (RECON § 6.2) was this client's TLS profile, fixed 2026-08-15 |
| 07 environnement | Live — 7 xlsx files at corrected path |
| 08 industrie | **Dead** — HTTP 503 everywhere; cause not observable since 2026-08-17 |
| 09 registre | Near-empty — 6 entries, 3 test, 0 open. **Not reached within the retry budget** since 2026-08-03 — ~17% availability in correlated bursts (re-measured 2026-08-17), not an absent host (RECON § 6.2); 502 again on 2026-12-11 |
| 10 openbaladiati | **Parked** — a WordPress blog with no municipal data (137 REST routes, none for datasets, 2026-12-11); `app.openbaladiati.tn` does not resolve and 12 of 12 sampled harvested resources answered 404. Neither host is allowlisted (#209) |
