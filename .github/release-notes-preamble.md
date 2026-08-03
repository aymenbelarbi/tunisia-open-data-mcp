## Verifying

```sh
sha256sum -c SHA256SUMS
gh attestation verify <archive> --repo aymenbelarbi/tn-gov-data-mcp
```

Provenance proves which workflow and which commit produced the artifact; the
checksum proves it arrived intact. They answer different questions, so both are
published.

## Installing

Unpack and put the binaries on `PATH`. No runtime dependencies and no API keys —
every upstream portal is public and keyless. Client configuration for Claude
Desktop and Cursor is in `examples/`, and the compatibility policy is in
`docs/04-ops-reference/COMPATIBILITY.md`.

Start with `tn-opendata-mcp`: it serves all four CKAN portals from one process,
so it can answer from a sibling portal when one is down.
