# Security Model

## Security posture
All portals, files, and tool inputs are untrusted until validated.

## Core principles
- Least privilege.
- Explicit allowlists.
- Input validation at every trust boundary.
- Output validation before returning structured data.
- Narrow tool scope.

## Threats to model
- Prompt injection.
- Tool poisoning.
- Resource poisoning.
- Hidden state abuse.
- Path traversal and file-parser abuse.
- Repeated-call DoS.
- Supply-chain compromise.

## Required controls
- Host allowlists.
- Rate limiting.
- Payload and timeout caps.
- Schema validation.
- Signed releases.
- SBOM generation.
- Dependency scanning.

## Transport confidentiality

Two portals serve no HTTPS at all — `www.openculture.gov.tn` and `dataportal.ins.tn`
reset connections on port 443 — so their content is readable and modifiable in transit.
Certificate verification is **never** disabled to compensate; `catalog.data.gov.tn`
serves an incomplete chain and is handled by pinning the correct Sectigo intermediate,
and CI fails any change that reintroduces a bypass.

**The rule: plaintext is disclosed, never silent.** Every result that crossed the network
in the clear carries a `plaintext_transport` caveat naming the host, plus the sentence
form in `warnings`.

**The rule is about the host actually reached, not the portal that named it.** This is
the distinction that was got wrong. `read_tabular_resource` keyed the caveat off the
*portal profile*, which is correct for API calls and wrong for downloads: the national
catalog is HTTPS and harvests the sector portals, so a resource on `data-gov-tn`
routinely downloads from `http://www.openculture.gov.tn/…`. Those calls returned an empty
`caveats` array while the bytes crossed the network unauthenticated. Found on 2026-08-03
by calling the live tool and reading `source_url` next to the empty caveat list — no test
covered it, because no fixture had that shape.

Now enforced structurally: `rows::finish` takes the fetched URL as a **required**
argument, so every path that moves bytes has to answer the question, and
`transport_caveat_live` exercises the whole path against the live catalog.

The same reasoning applies to the host allowlist: downloads go through
`PortalClient::for_host` built for the *URL's own* host, because a harvested resource
legitimately lives elsewhere in the family. Two controls, one lesson — the portal a
resource is listed on tells you nothing about where its bytes come from.

## Portal file parsing guidance
Where portals expose XLSX, HTML, or similar files, parse them in small, isolated modules and reject malformed or oversized input early.

## Authentication guidance
Most Tunisian open-data portals are read-only public sources, but remote MCP deployments must still add authentication at the MCP edge.

## Approval guidance
Avoid broad approval fatigue by keeping sensitive actions out of the default tool set.
