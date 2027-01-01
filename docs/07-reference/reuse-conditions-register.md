# Reuse-conditions register

The register records what each publisher states about reuse of its data, for a reviewer who
checks a statement against where it was read. It does not say what is permitted. No legal
conclusion is drawn here or anywhere in the code. Every entry is `unreviewed`, and anything that
depends on reading a licence, a copyright notice or a placeholder licence value needs a
qualified legal reviewer (ADR-0004; the review is item OA-07 of
[`OWNER-ACTIONS.md`](../01-program/OWNER-ACTIONS.md#oa-07-qualified-review-of-each-sources-reuse-terms-then-the-instruments-table)).

## Where the register lives

- File: [`crates/tn-mcp-common/data/reuse-conditions.json`](../../crates/tn-mcp-common/data/reuse-conditions.json),
  compiled into `tn-mcp-common` and read through `tn_mcp_common::terms::register()`.
- Owner: the Product Owner (ADR-0004). Reviewer-owned fields stay free text.
- Test: `tests/conformance/tests/terms_register.rs`.

## What an entry holds

| Field | Meaning |
|---|---|
| `id` | Stable id. A source uses its portal id: `data-gov-tn`, `agridata`, `transport`, `openculture`, `ins`, `interieur`, `environnement`, `finances`, `energiemines`, `onagri`, `hdx`, `bct`, `marchespublics`, `eurostat`, `comtrade`, `watchwater`. A host entry is `host:<name>`. Ids are not renamed, because results refer to them. |
| `kind` | `source`, `resource_host` (contacted only to download a resource) or `other_allowlisted_host`. |
| `name`, `publisher` | A human name, and the publisher as the source names it (`null` where not established). |
| `publisher_kind` | For a source: `public_body`, `international_body`, `civil_society` or `citizen_reports` ([ADR-0024](../05-architecture/decisions/ADR-0024-which-public-sources-are-admitted.md)). Every result carries it. |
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

`terms_register.rs` fails in these cases:

- A served source (the five CKAN portals, INS, Interior, Environment and the publishers of files) or a host in
  an allowlist (`tn_http::api_hosts`, `tn_http::resource_hosts`, `tn_http::publisher_hosts`) has no
  entry.
- An entry names a source that is not served, as its id or in `source`.
- An id appears twice, or a `kind` is not one of the three.
- An entry covers no host, has no ISO date in `updated_on`, or has empty `stated_terms` or
  `observed_in`.
- An entry is `cleared` or `blocked` without a reviewer role and date.

A second test fails while any entry is not `unreviewed`, so the first review has to change it on
purpose.

## Keeping the register current

Portals change their terms without notice. When a portal's terms page or a record's licence
changes, edit the entry, set `updated_on`, and say in `observed_in` where it was read.

When a host is added to an allowlist, add its entry in the same change. The test fails
otherwise. When a legal review concludes, record the status, role and date in the entry and the
conclusion in the legal decision record, not in code comments.

## What the register does not establish

The register is built from one sample record per portal and from page footers recorded in
fixtures, so the spread of licences across datasets is not established. The INS terms page was
not read. `tn-ins-mcp` ships the INS catalogue recorded on 2026-08-02 (cubes, dimensions and
declared periods, no observation) inside the program
([ADR-0017](../05-architecture/decisions/ADR-0017-recorded-ins-catalogue.md)), and the
register does not establish what INS states about redistributing it. Transport has been unreachable since 2026-10-12, so its entry rests on a recorded
sample. No allowlisted host entry has terms read: the transport download hosts, the municipal
and procurement hosts and `registre.data.gov.tn` all lack them.

## How results use the register

`tn_mcp_common::terms::SourceTerms::for_portal` reads the entry whose id is the portal id. It
puts the entry's id and review status into `source.terms` of every result, and into the `terms`
of each `search` hit and of `fetch` metadata.

A result that merges sources lists every contributing entry in `terms_refs`
(`with_contributing`) and sets `derived` when this product joined, reshaped or calculated it.

What else the result carries depends on the entry's `licence_scope`:

- For a `source`-scope entry (Interior, Environment), the result also carries the producer and
  the licence as the register holds them.
- For INS, whose terms page was not read (`none` scope), the result carries the producer and a
  `null` licence, because "no licence stated" would claim something nobody established.
- For a `per_record` portal, the tools read producer, licence and update date from the record.

See [COMPATIBILITY.md](../01-program/COMPATIBILITY.md).
