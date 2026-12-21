## Verifying

```sh
sha256sum -c --ignore-missing SHA256SUMS      # Linux
shasum -a 256 -c --ignore-missing SHA256SUMS  # macOS
gh attestation verify <archive> --repo aymenbelarbi/tunisia-open-data-mcp
```

Provenance proves which workflow and which commit produced the artifact; the
checksum proves it arrived intact. They answer different questions, so both are
published.

## Installing

Unpack and put the binaries on `PATH`. No runtime dependencies and no API keys:
every upstream portal is public and keyless. Client configuration for Claude
Desktop and Cursor is in `examples/`, and the compatibility policy is in
`docs/01-program/COMPATIBILITY.md`.

Start with `tn-opendata-mcp`: it serves all four CKAN portals from one process,
so when one portal is down its error can name the national catalog as a place to try.
The server does not re-run the call there; the caller does.
