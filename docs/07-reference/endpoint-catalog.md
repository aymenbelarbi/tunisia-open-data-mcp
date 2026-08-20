# Endpoint Catalog

> **This document has moved.** Endpoint facts are maintained in one place to prevent the
> two trees drifting apart — which is how the original specs came to carry five wrong base
> URLs.

- **Canonical endpoint reference:** [`docs/04-ops-reference/ENDPOINT-REFERENCE.md`](../04-ops-reference/ENDPOINT-REFERENCE.md)
- **Measured evidence and re-verification commands:** [`RECON-2026-08.md`](./RECON-2026-08.md)
- **Per-portal detail:** the relevant file in [`docs/02-server-specs/`](../02-server-specs/)

## Quick lookup — verified bases (2026-08-01)

| Portal | Base URL |
|---|---|
| data.gov.tn | `https://catalog.data.gov.tn/api/3/action/` |
| agridata | `https://catalog.agridata.tn/api/3/action/` |
| transport | `https://catalogue-data.transport.tn/api/3/action/` |
| openculture | `http://www.openculture.gov.tn/api/3/action/` (HTTP only) |
| INS | `POST http://dataportal.ins.tn/WebApi/{GetData,GetStructure,GetDataBorders,GetDimensionElements}` |
| environnement | `https://www.environnement.gov.tn/fileadmin/Contenu/inventaire_donnees/` |
| interieur | `https://opendata.interieur.gov.tn/fr/datas/index` |
| registre | `https://registre.data.gov.tn/fr/inventaire/jeux-de-donnees` |
| industrie | *down — HTTP 503 on every path, re-measured 2026-08-17* |

<!-- refuted-endpoint-documented: this file references endpoints that live probing
     proved wrong, and explains why. See docs/07-reference/RECON-2026-08.md. -->
