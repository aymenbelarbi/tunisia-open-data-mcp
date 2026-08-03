# Compatibility Policy

What this family promises not to break, and what it does when it must.

> **Canonical location.** This document used to exist twice: a stub here and the real
> policy under `04-ops-reference/`. Five structural documents pointed at the stub, so the
> content moved here and [`../04-ops-reference/COMPATIBILITY.md`](../04-ops-reference/COMPATIBILITY.md)
> is now a pointer.

## Protocol version

Every server pins MCP **`2026-07-28`** and advertises no other. A conformance
test asserts this across all three server types, so one binary cannot drift into
a different compatibility story from its siblings.

Worth recording because it is an easy mistake: `rmcp::ProtocolVersion::LATEST`
is `2025-11-25`, *not* `2026-07-28`. The version has to be set explicitly, and
the default is wrong for this project.

Two consequences of that revision shape the code:

- **Stateless core.** No hidden per-connection business state. In remote mode
  `legacy_session_mode` is off, so requests are served without a session — which
  is also what SEP-2567 requires for this version.
- **Deterministic catalogs.** `tools/list` returns the same order every time, so
  client-side and prompt caches stay stable.

## Semantic versioning, with tools as API

The tool surface **is** the public API, and it is versioned as one:

| Change | Bump | Migration note |
|---|---|---|
| Tool renamed or removed | **major** | required |
| New required input field | **major** | required |
| Input field's type narrowed | **major** | required |
| Output field removed or retyped | **major** | required |
| Enum variant removed from a caveat or status | **major** | required |
| New tool | minor | no |
| New optional input field | minor | no |
| New output field | minor | no |
| New enum variant added | minor | see below |
| Description reworded | patch | no |
| Bug fix with unchanged shape | patch | no |

This is stricter than versioning a library, deliberately. A model chooses a tool
by *name* and fills arguments from a *schema*; both are as load-bearing as a
function signature, and neither produces a compile error when it changes. A
renamed tool fails at call time, in the field, in someone else's conversation.

The surface is pinned by
[`tests/conformance/golden/tool-surface.txt`](../../tests/conformance/golden/tool-surface.txt),
and the count of tools in that file is asserted against the numeral written in the
README — so a rename or an addition cannot land while the user-facing documentation still
claims the old number.

### The one genuinely awkward row

**Adding an enum variant is a minor bump**, but a client that exhaustively
matches on `Caveat` will not handle the new one. The alternative — a major bump
every time a new caveat is worth reporting — would either freeze the vocabulary
or churn the major version for what is strictly more information. So new
variants are minor, they are listed in the changelog under **Added**, and
clients should treat unknown caveats as "something is qualified about this
result that I do not understand", which is the safe reading.

## What is deliberately not promised

- **Result *contents*.** Portals change what they publish; that is the weather
  in this project, not a compatibility event. Content changes surface as drift
  signals (see [`OBSERVABILITY.md`](../04-ops-reference/OBSERVABILITY.md)), not as
  version bumps.
- **Log line wording.** The structured *fields* are stable — `drift_kind`,
  `call_id`, `tool`, `outcome` — and alert rules should key on those. The
  human-readable message is not part of the contract.
- **Internal crate APIs.** Everything under `crates/` is an implementation
  detail of the binaries. Only the MCP surface and the environment variables are
  public.

## Environment variables

Treated as API, on the same table above: renaming or removing one is a major
bump, adding one with a safe default is minor. The full list is in
[`DEPLOYMENT.md`](../04-ops-reference/DEPLOYMENT.md).

One rule constrains any future addition: **a variable's absence must be the safe
outcome.** `TN_MCP_TOKEN` missing refuses to start rather than serving
unauthenticated; an unrecognised `TN_MCP_TRANSPORT` falls back to stdio rather
than opening a port. A new variable whose default is the dangerous case would be
a breaking change even if nothing else about it changed.

## Breaking-change procedure

1. Land the new tool or field alongside the old one.
2. Mark the old one deprecated in its description — the model reads that.
3. Ship at least one minor release with both.
4. Remove in the next major, with a migration note in `CHANGELOG.md` giving the
   old name, the new name, and the argument mapping.

Step 3 is the one that costs something and the one worth keeping. A rename that
lands and removes in the same release gives users no version where both work,
which makes an unattended upgrade a breakage.

## Verifying a build

Releases carry SLSA provenance and an SBOM attestation:

```sh
gh attestation verify <archive> --repo aymenbelarbi/tn-gov-data-mcp
sha256sum -c <archive>.sha256
```

Provenance proves *which workflow, from which commit* produced the artifact.
The checksum proves it arrived intact. They answer different questions and are
both published.

## Upstream compatibility

This family talks to portals that change without notice, so a few upstream
behaviours are pinned in code and are compatibility-relevant in their own right:

- **The vendored Sectigo intermediate.** `catalog.data.gov.tn` serves an
  incomplete chain; the fix is a pinned intermediate, never disabled
  verification, and CI fails any change that reintroduces the shortcut. If the
  portal ever repairs its chain a `pinned_certificate_no_longer_needed` drift
  signal says so and the pin can be dropped.
- **Detected CKAN capabilities, not versions.** Two of the four portals omit
  `ckan_version` entirely, so behaviour is chosen from the extension list at
  runtime. A portal upgrading in place therefore needs no release here.
- **`datastore_search_sql` is never called.** It returns HTTP 500 with an HTML
  body on data.gov.tn. A CI guard keeps it out of the code.
- **Pinned resource ids and column names.** The culture tools read nine resources
  named in [`openculture.toml`](../../crates/tn-ckan-server/resources/openculture.toml)
  with the exact spellings the portal uses. Upstream may rename a column without
  notice; `resource_map_live` revalidates the file against the portal and names what
  changed. A drifted map is a bug fix, not a version bump — the tool surface is
  unchanged.

## Portal drift is not a version event

Upstream portals may change ids, fields or availability at any time. That is handled by
declaring reconfirmation points (the `surveyed` date in a resource map, the measured dates
in [`RECON-2026-08.md`](../07-reference/RECON-2026-08.md)) and by the drift signals in
[`OBSERVABILITY.md`](../04-ops-reference/OBSERVABILITY.md) — never by silently returning
less and never by a compatibility bump.
