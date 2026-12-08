# Security Policy

## Reporting a vulnerability

Report privately through [GitHub Security Advisories](../../security/advisories/new).
Please do not open a public issue for a vulnerability.

Include what you did, what happened, and what you expected. A proof of concept helps but is
not required. Expect an acknowledgement within a few working days.

## Scope

These servers are read-only clients of public government portals. The interesting attack
surface is therefore **what comes back from those portals and what we do with it**, rather
than data we hold.

In scope:

- Parser vulnerabilities — XLSX/XLS/CSV ingestion and XML parsing handle untrusted files
  and are the highest-risk surface in the project
- Path traversal, zip-bomb or resource-exhaustion vectors in file handling
- SSRF — bypassing the outbound host allowlist to reach an unintended host, port or
  address (a family host is contacted on its scheme's default port only, and a family
  name that resolves only to non-public addresses is not connected to)
- Prompt injection or tool poisoning reaching a model through portal-supplied content
- TLS handling, including anything that weakens certificate verification
- Supply-chain issues in dependencies or release artifacts

Out of scope:

- Vulnerabilities in the upstream government portals themselves. Report those to the
  operator. We will document them; see below.
- Availability of upstream portals.

## Known upstream weaknesses

We document rather than hide these. Full detail in
[`docs/04-ops-reference/KNOWN-LIMITATIONS.md`](docs/04-ops-reference/KNOWN-LIMITATIONS.md).

**`*.data.gov.tn` serves a broken certificate chain.** The leaf is issued by
`Sectigo Public Server Authentication CA DV R36`, but the server presents the unrelated
legacy `Sectigo RSA Domain Validation Secure Server CA`, so the chain cannot be built.
Browsers succeed only by chasing the AIA extension; rustls does not.

Our response is to pin the correct intermediate as an extra trust anchor. **We do not
disable certificate verification**, and CI fails the build if a bypass appears anywhere in
the tree. This is worth reporting upstream to `opendata@tunisia.gov.tn`; if the chain is
repaired, the pin can be removed.

**Two portals serve no HTTPS at all.** `www.openculture.gov.tn` and `dataportal.ins.tn`
reset connections on port 443. Traffic to them — including query parameters — is
plaintext, and is subject to interception and tampering by anyone on the path. Operators
must opt into this explicitly; it is surfaced in configuration and logs and never applied
silently.

**One host answers every path with HTTP 200 and an HTML body.** `www.agridata.tn` cannot be
distinguished from a working API by status code alone, which is why it is excluded from the
allowlist and why responses are validated by content type and payload shape, not status.

## Our controls

- Outbound host allowlist; no arbitrary URL fetching
- Payload size caps and timeouts on every request
- Format allowlist for file parsing; no macro or formula evaluation
- XXE-safe XML parsing
- Rate limiting per portal
- Log redaction; no secrets and no raw untrusted payloads in logs (the MCP library, which
  logs whole tool results at `debug`, is held at `info` unless an operator sets
  `TN_LOG_UNTRUSTED=1`)
- No write operations anywhere in the codebase
- Dependency scanning, SBOM generation and signed release artifacts

## Supported versions

Pre-1.0: only the latest release receives security fixes.
