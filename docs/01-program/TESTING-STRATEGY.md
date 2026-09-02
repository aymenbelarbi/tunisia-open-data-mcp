# Testing Strategy

## Testing pyramid
1. Unit tests for domain logic and parsers.
2. Integration tests for live portal behavior.
3. Contract tests using recorded fixtures.
4. Conformance tests for MCP protocol shapes.
5. Failure-path tests. **Load testing is deliberately absent — see below.**
6. Security-oriented negative tests.

### Rung 5 is half done, on purpose

Failure paths are covered: retry and backoff in `tn-http`, `PortalRegistry` degrading a
dead portal to `Unavailable` rather than refusing to start, and `crates/tn-mcp-remote/tests/edge.rs`
over the remote edge's rate, body and auth limits.

**Load is not tested at all**, and that is a decision rather than an omission. There is no
deployment to size against, so any throughput figure would be a number with no target
beside it — decoration that reads as assurance. The bounds that matter are enforced instead
of measured: per-portal rate limiting, per-call row and byte budgets, and per-client RPS and
burst caps in remote mode.

This paragraph exists because the pyramid above implied coverage that did not exist. Same
reasoning that deleted the six empty `tests/{contract,integration,load,…}/` directories: a
name that implies coverage is worse than an admission that there is none.

### What a survey is, and what it is not

Several suites here are *surveys* — `pdf_survey`, `agridata_survey`, the portal schema
dumps. They record what a portal contains and write a fixture. **They do not exercise a
tool**, and treating them as coverage has already cost this project a shipped bug: the
climate survey recorded the station schema correctly for weeks while the tool built on it
refused fifteen real measurements, because the defect was in the *values*, not the schema.

A survey answers "what is out there". A live test answers "does the tool handle it". Both
are needed; only the second is a test.

## Required test categories
- JSON-RPC envelope tests.
- Schema validation tests.
- Retry/backoff tests.
- Cache refresh tests.
- Portal-specific smoke tests.
- Regression tests for known prefix or endpoint quirks.

## Guidance by server type
### Stateless CKAN servers
Use fixture tests heavily and live tests sparingly.

### Stateful or crawler servers
Add refresh, stale-read, and failure-recovery tests.

### Parser-heavy servers
Add malformed input, oversized input, and poison-file tests.

## CI policy
Default CI should use fixtures and mocks. Live portal tests should be feature-gated or scheduled.
