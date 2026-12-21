---
name: Bug report
about: Something in this codebase behaves incorrectly
title: ""
labels: ["type:bug"]
---

<!-- If an upstream portal changed, use the "Portal drift" template instead. -->

## What happened

## What you expected

## Reproduction

```sh
# command, tool call, or MCP client config
```

## Environment

- Server and version (`<server> --version`):
- Client and its version (Claude Desktop, Claude Code, Cursor, ...):
- Portal(s) involved:
- Transport: stdio / Streamable HTTP
- OS and Rust version:

## Logs

<!-- Relevant lines. Please redact anything sensitive. Where the logs are, on macOS, Windows
     and Linux: docs/06-runbooks/troubleshooting.md#where-the-logs-are -->

```
```

## Severity

- [ ] **Wrong data returned as if correct** (partial results shown as complete, stale data
      served as live, a mis-parsed table presented as tidy). This is the highest severity.
- [ ] Tool errors or server will not start
- [ ] Degraded but correct

## Priority and area

<!-- P0 (wrong data returned as if correct, or a server down) to P3 (polish), and the
     area: ckan, ins, crawl, http, cache, security, docs, ci. A maintainer adds the
     matching labels. -->
