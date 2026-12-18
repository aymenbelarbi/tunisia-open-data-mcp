# Reuse-conditions register

The register records **what each publisher states** about reuse of its data. It does not
say what is permitted. No legal conclusion is drawn here or anywhere in the code; every
entry is `unreviewed`, and anything that depends on reading a licence, a copyright notice or
a placeholder licence value needs a qualified legal reviewer (ADR-0004, issue #118).

## Where it is

- File: [`crates/tn-mcp-common/data/reuse-conditions.json`](../../crates/tn-mcp-common/data/reuse-conditions.json),
  compiled into `tn-mcp-common` and read through `tn_mcp_common::terms::register()`.
- Owner: the Product Owner (ADR-0004). Reviewer-owned fields stay free text.
- Test: `tests/conformance/tests/terms_register.rs`.

## What an entry holds

| Field | Meaning |
|---|---|
| `id` | Stable id. A source uses its portal id: `data-gov-tn`, `agridata`, `transport`, `openculture`, `ins`, `interieur`, `environnement`. A host entry is `host:<name>`. Ids are not renamed, because results refer to them. |
| `kind` | `source`, `resource_host` (contacted only to download a resource) or `other_allowlisted_host`. |
| `name`, `publisher` | A human name, and the publisher as the source names it (`null` where not established). |
| `hosts` | The hosts the entry covers. |
| `source` | For a host entry, the source whose data it carries, where known. |
| `licence_id`, `licence_title`, `licence_url` | As the source publishes them, or `null`. |
| `licence_scope` | `source` when the licence fields describe everything the source serves (results then carry them), `per_record` when each record states its own (the fields are one sampled record and results read the licence from the record), `none` otherwise. |
| `terms_page_url`, `stated_terms`, `stated_restrictions` | The publisher's text, verbatim where short; `not established` where no statement was read. The project's own attribution wording is not written here. |
| `observed_in`, `observed_on` | Where the statement was read (a recorded fixture or a document; for a host entry that has no statement, the allowlist that names it) and the date, where known. No entry was read from a live portal. |
| `notes` | Free text. Never a legal conclusion. |
| `review_status` | `unreviewed`, `cleared` or `blocked`. Only `unreviewed` is used. |
| `reviewer_role`, `reviewed_on` | Required when the status is `cleared` or `blocked`. |
| `updated_on` | When the entry was last written. |

## What the test checks

`terms_register.rs` fails when a served source (the four CKAN portals plus INS, Interior and
Environment) or a host in either allowlist (`tn_http::api_hosts`, `tn_http::resource_hosts`)
has no entry, when an entry names a source that is not served (as its id or in `source`),
when an id appears twice or a `kind` is not one of the three, when an entry covers no host,
has no ISO date in `updated_on`, or has empty `stated_terms` or `observed_in`, and when an
entry is `cleared` or `blocked` without a reviewer role and date. A second test fails while
any entry is not `unreviewed`, so the first review has to change it on purpose.

## Keeping it current

Portals change their terms without notice. When a portal's terms page or a record's licence
changes, edit the entry, set `updated_on`, and say in `observed_in` where it was read. When a
host is added to an allowlist, add its entry in the same change; the test fails otherwise.
When a legal review concludes, record the status, role and date in the entry and the
conclusion in the legal decision record, not in code comments.

## Known gaps

The register is built from one sample record per portal and from page footers recorded in
fixtures, so the spread of licences across datasets is not established. The INS terms page
was not read. Transport is unreachable since 2026-10-12, so its entry rests on a recorded
sample. No allowlisted host entry (the transport download hosts, the municipal and
procurement hosts, `registre.data.gov.tn`) has terms read.

## How results use it

`tn_mcp_common::terms::SourceTerms::for_portal` reads the entry whose id is the portal id and
puts its id and review status into `source.terms` of every result, and into the `terms` of
each `search` hit and of `fetch` metadata. A result that merges sources lists every
contributing entry in `terms_refs` (`with_contributing`) and sets `derived` when this
product joined, reshaped or calculated it. For a `source`-scope entry
(Interior, Environment) it also supplies the producer and the licence as the register
holds them; for INS, whose terms page was not read (`none` scope), it supplies the producer
and a `null` licence, because "no licence stated" would claim something nobody established;
for a `per_record` portal the tools read producer, licence and update date from the record. See [COMPATIBILITY.md](../01-program/COMPATIBILITY.md).
