## What this changes

## Why

<!-- The reasoning is the part that decays. Explain the why, especially for workarounds. -->

## Evidence

<!-- If this touches an endpoint, schema or portal behaviour: what did you actually probe?
     Paste the command and result, and confirm docs/07-reference/RECON-2026-08.md matches.
     An endpoint may be described as verified only if a live probe backs it up. -->

## Checks

- [ ] `cargo fmt --all --check`
- [ ] `cargo clippy --workspace --all-targets --all-features -- -D warnings`
- [ ] `cargo test --workspace`
- [ ] No write operations added to any portal client
- [ ] No `danger_accept_invalid_certs` or equivalent TLS bypass
- [ ] Docs updated if behaviour, endpoints or limitations changed
- [ ] `CHANGELOG.md` updated if user-visible

## API impact

- [ ] No tool name or schema change
- [ ] Additive only — new optional fields or new tools
- [ ] **Breaking** — tool renamed, input made required, or output schema changed.
      Migration note included.

## Related issues
