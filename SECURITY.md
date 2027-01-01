# Security Policy

## Reporting a vulnerability

![A weakness in the portals themselves goes to the operator of the portal. One of the five accepted positions, restated, is not a vulnerability. Anything else in these servers goes to a private security advisory on GitHub and never to a public issue.](docs/assets/diagrams/report-a-weakness.svg)

Report a vulnerability privately through
[GitHub Security Advisories](../../security/advisories/new). Do not open a public issue for it.

Say what you did, what happened and what you expected. A proof of concept helps but is
not required. Expect an acknowledgement within a few working days.

## Scope

This policy covers the servers in this repository. They are read-only clients of public
government portals and hold no data of their own, so the attack surface is what comes back
from the portals and what the servers do with it.

In scope:

- Parser vulnerabilities. Reading spreadsheets (XLSX, XLS, CSV, TSV), PDF text and XML
  handles untrusted files and is the highest-risk surface in the project.
- Path traversal, zip bombs and resource exhaustion in file handling.
- Server-side request forgery (SSRF): getting past the outbound host allowlist to reach
  an unintended host, port or address. A family host is contacted on its scheme's default
  port only, and a family name that resolves only to non-public addresses is not
  connected to.
- Prompt injection or tool poisoning that reaches a model through portal-supplied content.
- TLS handling, including anything that weakens certificate verification.
- Supply-chain issues in dependencies or release artifacts.

Out of scope:

- Vulnerabilities in the government portals themselves. Report those to the portal's
  operator. The next section lists the ones this project documents.
- Availability of the portals.

## Known upstream weaknesses

The portal defects below are documented by this project. The full detail is in
[`docs/04-ops-reference/KNOWN-LIMITATIONS.md`](docs/04-ops-reference/KNOWN-LIMITATIONS.md).

### `*.data.gov.tn` serves a broken certificate chain

The leaf is issued by `Sectigo Public Server Authentication CA DV R36`, but the server
presents the unrelated legacy `Sectigo RSA Domain Validation Secure Server CA`, so the
chain cannot be built. Browsers succeed only by chasing the AIA extension; rustls does
not.

The servers pin the correct intermediate as an extra trust anchor and keep certificate
verification on. A test fails the build if a verification bypass appears anywhere in the
tree. Report the broken chain upstream to `opendata@tunisia.gov.tn`; once it is repaired,
the pin can be removed.

`opendata.interieur.gov.tn` has the same defect with the same certificate authority, so
`interieur.gov.tn` and its subdomains use the same pin (measured on 2026-08-15). The pinned
file is `crates/tn-http/assets/sectigo-public-server-auth-ca-dv-r36.pem`; its SHA-256
fingerprint and the command that prints it are in
[`docs/06-runbooks/smoke-tests.md`](docs/06-runbooks/smoke-tests.md).

### Some hosts are trusted through one national certificate authority only

`agridata.tn` and `transport.tn` with their subdomains, `marchespublics.gov.tn`,
`www.marchespublics.gov.tn` and `www.finances.gov.tn` send complete chains that end at TunTrust,
Tunisia's national certificate authority. The TLS library these servers use refuses those chains: the TunTrust
certificate carries a name constraint of a kind the library does not evaluate
(`directoryName C=TN`).

For these hosts the servers trust one certificate and nothing else: the vendored
`TunTrust Services CA` (`crates/tn-http/assets/tuntrust-services-ca.pem`). It replaces the
ordinary trust store for these hosts. Every other host keeps the ordinary store.

One of that certificate's own constraints is dropped, and only one: `directoryName C=TN`,
which requires the subject of a certificate it issues to name the country `TN`. The cost is
that a certificate from this authority whose subject names another country would be accepted
for these hosts. What stays enforced:

- the constraint that limits the authority to names under `.tn`;
- the exclusion of IP addresses;
- ordinary host name verification.

`crates/tn-http/src/tls.rs` holds the constraint bytes and the tests that compare them with
the certificate's own extension.

### Two portals serve no HTTPS at all

`www.openculture.gov.tn` and `dataportal.ins.tn` reset connections on port 443. Traffic
to them, query parameters included, is plaintext: anyone on the path can read it and
change it.

Plaintext is declared per host in the compiled portal profiles. It is never negotiated
and never applied silently. Every result that crossed the network in the clear carries a
`plaintext_transport` caveat naming the host, and the first client built for each such host
logs it.

Over stdio, where an assistant starts the server, plaintext is allowed by default. A
deployment that must send nothing in the clear sets `TN_REFUSE_PLAINTEXT=1`: every
plaintext request is then refused before it is sent, so those two portals cannot be
reached at all.

Remote mode (`TN_MCP_TRANSPORT=http`) refuses by default. Unset, or any value but exactly
`0`, refuses every plaintext request, and only an operator who sets
`TN_REFUSE_PLAINTEXT=0` accepts a query leaving the server in the clear. The server logs
a warning at start when the value is `0`, and names a value that is neither `0` nor `1`
(such as `false`), which refuses.

### One host answers every path with HTTP 200 and an HTML body

The status code of `www.agridata.tn` looks the same as that of a working API, so the
host is excluded from the allowlist. Responses are validated by content type and payload
shape.

## Controls

The threat model, with assets, actors, boundaries and abuse cases per tool, is in
[`docs/01-program/THREAT-MODEL.md`](docs/01-program/THREAT-MODEL.md).

- An outbound host allowlist; no arbitrary URL is fetched. The one request outside it is the fetch
  of an authorization server's public keys, from the address the operator set, in OAuth mode.
- In OAuth mode, no listener beyond loopback until the operator states that a proxy ends TLS in
  front of it.
- Size caps and timeouts on every request.
- A format allowlist for file parsing; no macro or formula is evaluated.
- XML parsing that is safe against external entities (XXE).
- A rate limit per portal.
- Log redaction: no secrets and no raw untrusted payloads in logs. The MCP library logs
  whole tool results at `debug`, so it is held at `info` unless an operator sets
  `TN_LOG_UNTRUSTED=1`.
- No write operations anywhere in the codebase.
- Dependency scanning and SBOM generation. Release archives carry SHA-256 checksums.
  Build-provenance attestations exist only for a release built by GitHub Actions, and
  the releases so far were all built locally without them
  ([`docs/04-ops-reference/RELEASE.md`](docs/04-ops-reference/RELEASE.md)).

## Accepted positions

Five limits are decided positions (ADR-0009, 2026-12-13; the owner can reverse them). A
report that only restates one of them is not a vulnerability. A way past a control named
beside it is one. The full statement is in
[`docs/01-program/SECURITY-MODEL.md`](docs/01-program/SECURITY-MODEL.md#accepted-positions-adr-0009).

| Position | What is decided |
|---|---|
| Content integrity | The channel and the destination are verified. The content of a portal file is not, and well-formed false data cannot be detected |
| Disk cache | A private directory is the control; no hash is stored |
| Detection | No malware scan and no value-anomaly detection |
| Review | One maintainer. `CODEOWNERS` lists the sensitive paths, and a commit that edits a golden file along with the tool it pins is not caught |
| Arguments | Argument length limits are enforced (#213); a limit bounds volume and does not stop a short secret. Remote mode refuses plaintext portals unless `TN_REFUSE_PLAINTEXT=0` |

## Supported versions

Each release was cut and built locally. Its release page is published by the repository owner
and may not be published yet; `docs/04-ops-reference/RELEASE.md` says how a release is made
and what is published.

Only the latest release receives security fixes. The latest is 1.9.0 (2027-01-01); it replaces 1.7.0, 1.6.0 and 1.5.0 (all 2026-12-28), 1.4.0 (2026-12-23), 1.3.0, 1.2.1, 1.2.0 and 1.1.0 (all 2026-12-22) and 1.0.0 (2026-12-21), the first release. The versions numbered 0.1.0 to 0.17.0 were never published and receive none.
