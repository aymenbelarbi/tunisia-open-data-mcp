## Verifying

```sh
sha256sum -c SHA256SUMS
```

The checksum proves the archive arrived intact. This release was built and checked on a
maintainer's machine by `scripts/release-local.sh`, not by GitHub Actions, so it carries no
build-provenance attestation. `release-manifest.txt` names the commit, the targets that
were built and smoke-tested, and the targets that were not.

## Installing

Unpack and put the binaries on `PATH`. No runtime dependencies and no API keys —
every upstream portal is public and keyless. Client configuration for Claude
Desktop and Cursor is in `examples/`, and the compatibility policy is in
`docs/01-program/COMPATIBILITY.md`. A platform with no archive in this release builds
from source: see the README.

Start with `tn-opendata-mcp`: it serves all four CKAN portals from one process,
so it can answer from a sibling portal when one is down.
