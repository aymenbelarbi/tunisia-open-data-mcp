# Observability Guide

## Purpose
This document defines the logging and telemetry expectations for the Tunisia MCP family.

## Logging baseline
- Structured logs.
- Correlation IDs.
- Portal name and tool name in each event.
- Sanitized request parameters.
- Upstream response status.

## Metrics baseline
- Request count.
- Error count.
- Latency per tool.
- Retry count.
- Cache hit ratio.
- Refresh duration for stateful caches.

## Tracing guidance
Use distributed tracing only where it adds operational value, especially for remote deployments or multi-hop workflows.

## Audit guidance
Sensitive or potentially risky operations should be logged with enough detail to support troubleshooting, but never with secrets or full raw untrusted payloads.
