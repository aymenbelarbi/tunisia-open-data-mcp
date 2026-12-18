# Program-level documentation

Start here before reading any per-portal specification.

## Read in this order

1. **[`ARCHITECTURE.md`](ARCHITECTURE.md)** — what is shared across the family and what
   must vary by portal.
2. **[`TRANSPORTS.md`](TRANSPORTS.md)** — stdio for local, Streamable HTTP for remote. SSE
   is deprecated and not implemented.
3. **[`SECURITY-MODEL.md`](SECURITY-MODEL.md)** — every portal response is untrusted input.
4. **[`COMPATIBILITY.md`](COMPATIBILITY.md)** — MCP spec evolution and portal drift policy.
5. **[`TESTING-STRATEGY.md`](TESTING-STRATEGY.md)** — fixtures by default, live tests
   feature-gated.

Then read **[`../07-reference/RECON-2026-08.md`](../07-reference/RECON-2026-08.md)**, which
records what each portal actually does, with evidence. It is the source of truth for
endpoint facts; the specs derive from it.

## The three constraints that shape everything

**Only 3.7% of the national catalog is row-queryable.** On 2026-08-17, 192 of 5,157 resources
on `catalog.data.gov.tn` were DataStore-active; the catalog is 1,212 XLSX, 1,203 CSV and 492
XLS files. This is why tabular file reading is a core shared crate rather than a Tier-3
concern, and why "this resource is not queryable" is a normal result carrying a download
link rather than an error.

**Three CKAN versions, two of which do not report their version.** 2.9.7, 2.10.4 and 2.11.7
across four portals (openculture ran 2.5.3 until it was upgraded from 2.5.3 to 2.11.7 between 2026-08 and 2026-12-11); `status_show` omits `ckan_version` on two of them. The shared client
detects capabilities at runtime from the `extensions` list. Version assumptions are unsafe.

**The upstream estate is unreliable in specific, documented ways.** One portal ships a
broken TLS chain, two serve no HTTPS at all, one is entirely dead, one answers every path
with HTTP 200 HTML, and three are intermittently flaky. None of this is hidden or worked
around silently — it is documented, surfaced to operators, and covered by tests.

## Where things live

| Directory | Contents |
|---|---|
| [`../00-index/`](../00-index/) | Manifest and documentation index |
| [`../02-server-specs/`](../02-server-specs/) | One specification per portal |
| [`../03-build-playbook/`](../03-build-playbook/) | The crate list, and the resource-map workflow |
| [`../04-ops-reference/`](../04-ops-reference/) | Deployment, operations, endpoints, limitations |
| [`../05-architecture/`](../05-architecture/) | Repository and crate structure |
| [`../06-runbooks/`](../06-runbooks/) | Startup, smoke tests, troubleshooting, incidents |
| [`../07-reference/`](../07-reference/) | Measured evidence and compact lookups |
