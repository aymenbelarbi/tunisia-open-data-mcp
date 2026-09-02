# Contributing

## Before you write code

1. Read the program-level docs in [`docs/01-program/`](docs/01-program/).
2. Read the spec for the portal you are touching in
   [`docs/02-server-specs/`](docs/02-server-specs/).
3. **Read [`docs/07-reference/RECON-2026-08.md`](docs/07-reference/RECON-2026-08.md).**
   It records what each portal actually does, with evidence.

## The evidence rule

This project exists downstream of a lesson: the first generation of specs labelled five
base URLs "Confirmed" or "Verified" that live probing proved false. Building from them
would have produced servers pointed at dead hosts.

So: **an endpoint may be described as verified only if a live probe backs it up in the
reconnaissance document.** If you cannot verify something, mark it UNKNOWN and say why.
An honest gap is useful; a confident guess is a liability.

When a portal drifts, update in this order:

1. `docs/07-reference/RECON-2026-08.md` — the evidence, with the command you ran
2. `docs/04-ops-reference/ENDPOINT-REFERENCE.md` — the derived summary
3. the affected per-MCP spec
4. the code, plus a regression test

## Hard rules

- **No write operations.** Not to any portal, ever. Not disabled by config — absent.
- **Never disable TLS verification.** No `danger_accept_invalid_certs`, no `-k`. CI greps
  for these and fails the build. `*.data.gov.tn` has a genuinely broken chain and the fix
  is a pinned intermediate; the bypass is not an acceptable shortcut under deadline.
- **Never invent endpoints, resource IDs or schema fields.** If it is not in a spec backed
  by evidence, it does not go in the code.
- **Treat every portal response as untrusted input**, including metadata and downloaded
  files.
- **Prefer a shared crate over copied code.** If a rule applies to more than one portal and
  is stable, it belongs in `crates/`.
- **Portal quirks do not go in shared crates** unless the spec proves they are permanent.
- **A number in prose is a claim the suite checks.** Tool and program counts must match
  the tree, a superseded figure goes into `SUPERSEDED_NUMBERS` as a number rather than as
  one spelling of it, and the README's fenced sections are read by the release packaging.
  The rules and their reasons are in `tests/conformance/tests/documented_counts.rs` and
  `tests/conformance/tests/archive_readme.rs`.

## Failure modes we care about most

A server that returns nothing is obvious. A server that returns confidently wrong data is
not — and that is the failure this domain invites. Concretely:

- A partial crawl must never be presented as complete.
- Zero scraper results must never be reported as success; they mean the markup changed.
- Stale observation data must never be served as current.
- Low-confidence header detection must be reported, not smoothed over. One upstream table
  really did consume its header row as a column name.

## Workflow

```sh
cargo fmt --all
cargo clippy --workspace --all-targets --all-features -- -D warnings
cargo test --workspace
```

Live portal tests are feature-gated. Run them deliberately, not by default — several
portals are flaky enough to produce false failures.

Keep diffs small and reviewable. A change passes review when it is correct, tested and
documented — not when it compiles.

## Commits and PRs

- Explain *why*, not just what. The reasoning behind a workaround is the part that decays.
- Reference the issue number.
- Update `CHANGELOG.md` for anything user-visible.
- Tool name and schema changes are **API changes**: they need a migration note.

## Reporting portal drift

Open an issue with the portal-drift template. Include the exact command, the response you
got, and what you expected. Drift is routine here, not exceptional — five of nine endpoints
had already moved before the first line of code was written.
