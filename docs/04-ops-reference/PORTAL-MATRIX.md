# Portal Matrix

## Purpose
This document gives maintainers a quick comparison of all nine MCPs.

| MCP | Source type | Transport | Stateful cache | Main risk | Default stance |
|---|---|---|---|---|---|
| MCP-01 | CKAN | stdio | Low | SQL misuse | Core stable server |
| MCP-02 | CKAN | stdio | Medium | resource-map drift | Reuse CKAN core |
| MCP-03 | XML BI service | stdio | Medium | XML parsing | Separate adapter |
| MCP-04 | CKAN | stdio | Medium | spatial index drift | CKAN + local index |
| MCP-05 | CKAN legacy prefix | stdio | Medium | prefix mismatch | Configurable prefix |
| MCP-06 | Uncertain | limited | Unknown | backend instability | Disable unless verified |
| MCP-07 | File-based | stdio | High | parser/file safety | ETL-backed |
| MCP-08 | Likely CKAN | limited | Unknown | API uncertainty | Verify before enabling |
| MCP-09 | Inventory register | stdio | Medium | HTML drift | Cache and cross-link |

## Interpretation
- Stateless CKAN servers are easiest to support.
- File and inventory servers need stronger refresh discipline.
- Unverified servers should fail closed until confirmed.
