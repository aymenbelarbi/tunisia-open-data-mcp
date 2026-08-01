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

- Server and version:
- Portal(s) involved:
- Transport: stdio / Streamable HTTP
- OS and Rust version:

## Logs

<!-- Relevant lines. Please redact anything sensitive. -->

```
```

## Severity

- [ ] **Wrong data returned as if correct** — partial results shown as complete, stale data
      served as live, mis-parsed table presented as tidy. Treat as highest severity.
- [ ] Tool errors or server will not start
- [ ] Degraded but correct
