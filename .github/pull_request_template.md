## What this changes

## Why

<!-- The reasoning is the part that decays. Explain the why, especially for workarounds. -->

## Evidence

<!-- If this touches an endpoint, schema or portal behaviour: what did you actually probe?
     Paste the command and result, and confirm docs/07-reference/RECON-2026-08.md matches.
     An endpoint may be described as verified only if a live probe backs it up. -->

## Checks

- [ ] **The local gate passed on this exact commit.** Paste the summary of
      `./scripts/ci-local.sh` (and of `--bsd-tools` and `--windows` where the tools are installed):
      every step of `ci.yml`, `docs-check.yml` and `security-scan.yml`, each reported. A merge
      needs every step PASS (`docs/06-runbooks/local-gate.md`). The same commands one by one,
      under `RUSTFLAGS="-D warnings"`, as CI spells them:
  - `cargo fmt --all --check`
  - `cargo clippy --workspace --all-targets --all-features --locked -- -D warnings`
  - `cargo test --workspace --all-targets --no-fail-fast --locked`
  - `cargo test --workspace --doc --no-fail-fast --locked`
  - `RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps --all-features --locked`
  - `cargo +1.89 check --workspace --all-features --locked`
  - `./scripts/check-docs.sh`
- [ ] Each commit message references its issue (`#NN`), or says `[no-issue]` and why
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
