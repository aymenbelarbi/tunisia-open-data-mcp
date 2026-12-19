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

- Parser vulnerabilities: reading spreadsheets (XLSX, XLS, CSV, TSV), PDF text and XML
  handles untrusted files and is the highest-risk surface in the project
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
plaintext, and is subject to interception and tampering by anyone on the path. Plaintext is
declared per host in the compiled portal profiles, never negotiated, and never applied
silently: every result that crossed the network in the clear carries a
`plaintext_transport` caveat naming the host, and the first client built for each such host
logs it. A deployment that must send nothing in the clear sets `TN_REFUSE_PLAINTEXT=1`:
every plaintext request is then refused before it is sent, so those two portals cannot be
reached at all. Until 2026-12-08 this paragraph said operators had to opt *in* to
plaintext; no such switch existed, and plaintext was the default (DOC-21). Over stdio the default is
unchanged; the switch is the opt-out. **Remote mode (`TN_MCP_TRANSPORT=http`) refuses by
default**: unset, or any value but exactly `0`, refuses every plaintext request, and only an
operator who sets `TN_REFUSE_PLAINTEXT=0` accepts a query leaving the server in the clear.
The server logs a warning at start when it is `0`, and names a value that is neither `0` nor
`1` (such as `false`), which refuses.

**One host answers every path with HTTP 200 and an HTML body.** `www.agridata.tn` cannot be
distinguished from a working API by status code alone, which is why it is excluded from the
allowlist and why responses are validated by content type and payload shape, not status.

## Our controls

The threat model, with assets, actors, boundaries and abuse cases per tool, is in
[`docs/01-program/THREAT-MODEL.md`](docs/01-program/THREAT-MODEL.md).

- Outbound host allowlist; no arbitrary URL fetching
- Payload size caps and timeouts on every request
- Format allowlist for file parsing; no macro or formula evaluation
- XXE-safe XML parsing
- Rate limiting per portal
- Log redaction; no secrets and no raw untrusted payloads in logs (the MCP library, which
  logs whole tool results at `debug`, is held at `info` unless an operator sets
  `TN_LOG_UNTRUSTED=1`)
- No write operations anywhere in the codebase
- Dependency scanning and SBOM generation. Release archives carry SHA-256 checksums;
  build-provenance attestations exist only for a release built by GitHub Actions, and the
  releases so far were all built locally without them
  ([`docs/04-ops-reference/RELEASE.md`](docs/04-ops-reference/RELEASE.md))

## Accepted positions

Some limits are decided, not overlooked (ADR-0009, 2026-12-13; the owner can reverse them).
Reports that only restate one of these are not vulnerabilities, though a way past a control
named beside it is. Full statement in
[`docs/01-program/SECURITY-MODEL.md`](docs/01-program/SECURITY-MODEL.md#accepted-positions-adr-0009).

- **Content integrity.** The channel and destination are verified; the content of a portal
  file is not, and well-formed false data cannot be detected.
- **Disk cache.** A private directory is the control; no hash is stored.
- **Detection.** No malware scan and no value-anomaly detection.
- **Review.** One maintainer; `CODEOWNERS` lists the sensitive paths, and a commit that edits
  a golden file along with the tool it pins is not caught.
- **Arguments.** Argument length limits are decided (#213) but not yet enforced; a limit
  bounds volume and does not stop a short secret. Remote mode refuses plaintext portals
  unless `TN_REFUSE_PLAINTEXT=0`.

## Supported versions

Only the latest release receives security fixes. The first release is 1.0.0 (2026-12-18); the latest is 1.5.1 (2026-12-19).
