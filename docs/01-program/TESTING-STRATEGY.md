# Testing Strategy

## Testing pyramid
1. Unit tests for domain logic and parsers.
2. Integration tests for live portal behavior.
3. Contract tests using recorded fixtures.
4. Conformance tests for MCP protocol shapes.
5. Load and failure-path tests.
6. Security-oriented negative tests.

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
