# Endpoint Reference

## Purpose
This document is the cross-server endpoint reference for maintainers.

## CKAN pattern
- `package_search`
- `package_show`
- `resource_show`
- `organization_list`
- `organization_show`
- `group_list`
- `group_show`
- `tag_list`
- `datastore_search`
- `datastore_search_sql`

## CKAN path prefixes
- `https://catalog.data.gov.tn/fr/api/3/action/`
- `https://catalog.agridata.tn/fr/api/3/action/`
- `http://data.transport.tn/api/3/action/`
- `http://www.openculture.gov.tn/apiaction/`

## Non-CKAN sources
- INS API landing and XML request family under `http://dataportal.ins.tn/en/API`.
- Environment portal file pages under `https://www.environnement.gov.tn/open-data`.
- Register pages under `https://registre.data.gov.tn/fr/inventaire/jeux-de-donnees`.

## Maintainer note
Always confirm exact prefixes and page shapes in the relevant per-MCP spec before changing code.
