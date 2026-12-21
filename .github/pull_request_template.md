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
      run under `RUSTFLAGS="-D warnings"`, as CI spells them:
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
- [ ] **Security review for the class of this change** (ADR-0011, item 7). Tick every line
      that applies, and write "no class applies" under this list when none does:
  - [ ] New or changed tool, a rename included: every file in
        [Adding or renaming a tool](../CONTRIBUTING.md#adding-or-renaming-a-tool) is updated,
        each golden diff was read, the six questions there are answered, and the sanitisation tests pass
        (`cargo test -p tn-conformance --locked --test sanitisation --test sanitisation_behaviour --test sanitisation_behaviour_others`)
  - [ ] New outbound host: the allowlist change is named above, with the evidence for it
  - [ ] Remote edge change: the edge tests pass (`cargo test -p tn-mcp-remote --locked`)
  - [ ] Parser change: the matching fuzz target is named above and will be run locally
        before the release (`fuzz/README.md`)
- [ ] New or altered guard (a test or a check script): shown failing once, then passing, with
      both outputs under Evidence ([Proving a guard](../CONTRIBUTING.md#proving-a-guard))
- [ ] Docs updated if behaviour, endpoints or limitations changed
- [ ] `CHANGELOG.md` updated if user-visible

## API impact

- [ ] No tool name or schema change
- [ ] Additive only: new optional fields or new tools
- [ ] Breaking: a tool renamed, an input made required, or an output schema changed.
      Migration note included.

A tool change follows [Adding or renaming a tool](../CONTRIBUTING.md#adding-or-renaming-a-tool):
the files it touches, and the rules for names, descriptions and arguments.

## Related issues
