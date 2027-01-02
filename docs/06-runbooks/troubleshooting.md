# Troubleshooting

You installed a server, connected it to your assistant, and something failed. Find what you
see in the first sections: each row names the likely cause and the fix. The later sections,
from [TLS certificate errors](#tls-certificate-errors) on, are for an operator or a developer
looking at a portal; the measurements behind them are in
[`RECON-2026-08.md`](../07-reference/RECON-2026-08.md).

![Where to start when something failed: first run the program from a terminal. If it does not start, the path, its permissions or the macOS quarantine is the cause, and the terminal shows the error. If it starts but the assistant lists no tools, restart the assistant completely and check that its configuration is valid JSON. If the tools are listed but a call fails, read the error: a portal may be unavailable, the server busy, or the file refused. If the call succeeds but the answer is empty or looks wrong, the search words, the kind of file or a defect of the portal is the usual cause.](../assets/diagrams/troubleshooting-first-branch.svg)

## Contents

1. [The assistant does not show the tools](#the-assistant-does-not-show-the-tools)
2. [Where the server writes its log](#where-the-server-writes-its-log)
3. [A call fails, or a portal is unavailable](#a-call-fails-or-a-portal-is-unavailable)
4. [A call is refused at once: "this server is busy"](#a-call-is-refused-at-once-this-server-is-busy)
5. [An XLS or PDF read fails: "its worker process was stopped"](#an-xls-or-pdf-read-fails-its-worker-process-was-stopped)
6. [A search or a read gives less than expected](#a-search-or-a-read-gives-less-than-expected)
7. [A remote server refuses to start or refuses requests](#a-remote-server-refuses-to-start-or-refuses-requests)
8. [INS logs `cannot use the disk cache; continuing in memory`](#ins-logs-cannot-use-the-disk-cache-continuing-in-memory)
9. [TLS certificate errors](#tls-certificate-errors)
10. [Connection and HTTP errors from a portal](#connection-and-http-errors-from-a-portal)
11. [Data from a portal that looks wrong](#data-from-a-portal-that-looks-wrong)

## The assistant does not show the tools

| Symptom | Likely cause | Fix |
|---|---|---|
| No tools icon in Claude Desktop | The app was not fully restarted | Quit completely (⌘Q on macOS, right-click the tray icon on Windows), then reopen |
| "Server disconnected" immediately | Wrong path to the binary, or it is not executable | Run the path from a terminal. On macOS and Linux: `chmod +x /path/to/tn-opendata-mcp` |
| Config edits seem ignored | The JSON is invalid | Paste it into a JSON validator. A trailing comma, or a single backslash in a Windows path, breaks it without a message |
| macOS: "cannot be opened because the developer cannot be verified" | Gatekeeper quarantine on a downloaded binary | `xattr -d com.apple.quarantine /usr/local/bin/tn-opendata-mcp` |

## Where the server writes its log

Every server writes its logs to stderr, never stdout: stdout carries the JSON-RPC stream.
Where stderr lands depends on what started the process.

| How it was started | Where to look |
|---|---|
| Claude Desktop, macOS | `~/Library/Logs/Claude/mcp-server-<name>.log`, where `<name>` is the key used in `mcpServers` |
| Claude Desktop, Windows | `%APPDATA%\Claude\logs\mcp-server-<name>.log` |
| Linux, any client | The client's own MCP log, where it keeps one; otherwise run the server from a terminal and read it there. Under systemd, `journalctl -u <unit>` |
| Cursor | The MCP panel's output pane, per server |
| You, from a terminal | The terminal |
| Remote mode | The container's or the service manager's log stream |

The two Claude Desktop paths and the Cursor pane are those applications' behaviour, as
recorded when this table was written; this repository does not check them.

Lines are JSON unless stderr is a terminal, where they are human-readable.
`TN_LOG_FORMAT=json` or `TN_LOG_FORMAT=human` chooses one. `RUST_LOG=debug` turns on the
servers' own debug lines. It does not turn on the MCP library's dump of whole requests and
results, which carry portal text: that needs `TN_LOG_UNTRUSTED=1` as well, and you should
unset it afterwards.

A client that cannot start a server often reports only that it disconnected. Run the binary
yourself to see the startup failure:

```sh
echo '{"jsonrpc":"2.0","id":1,"method":"server/discover","params":{"_meta":{"io.modelcontextprotocol/protocolVersion":"2026-07-28","io.modelcontextprotocol/clientCapabilities":{}}}}' \
  | /usr/local/bin/tn-opendata-mcp
```

It prints one line of JSON naming the protocol revisions the server supports, with its log
lines on stderr around it.

## A call fails, or a portal is unavailable

| Symptom | Likely cause | Fix |
|---|---|---|
| Tools appear but every call fails | No network, or the network needs a proxy | Ask "which portals can you reach?". `list_portals` reports each portal's live status and, for one that is `unavailable`, the reason. Where the portals are reached only through a proxy, set `HTTPS_PROXY` for the server: its HTTP client honours the standard proxy variables ([`DEPLOYMENT.md`](../04-ops-reference/DEPLOYMENT.md#environment)). A portal reported as `refused` serves no HTTPS and this deployment refuses plaintext: it is never contacted or re-checked. In the first minute after launch a failing portal may still show `connecting`, with no reason yet |
| A call fails with *some Tunisian sites answer only inside Tunisia, so from abroad it may look down and be working* | The site gave no answer at all, and you may be outside Tunisia | Use a relay or programs that run in Tunisia ([both ways](../04-ops-reference/DEPLOYMENT.md#from-outside-tunisia)). In Tunisia, the site is down: try later |
| The program does not start, and its log says `relay configuration` | `TN_RELAY_URL` or the token cannot be used: the address is not https, the token is missing, too short or given twice, or its file cannot be read | The line names the setting. Correct it, or remove all `TN_RELAY_` variables |
| With a relay set, a site still does not answer | The relay is down, the site is silent in Tunisia too, or it is one the relay does not carry, such as the Central Bank's | The message says which. Ask the relay's operator to look at [its log](relay.md#keep-it-running) |
| A call says a portal "has not answered yet", or `list_portals` shows it `connecting` | Portals are checked in the background after launch, and this one has not answered its first check: it is slow, or failing and retrying | Ask again in a minute. A call gives a portal's first check ten seconds before saying so; the reason it failed, once its check gives up, is in `list_portals` and in the log |
| One portal is always unavailable | That portal is down, or you are outside Tunisia and it answers only inside: on 2027-01-01 eight sites did ([`KNOWN-LIMITATIONS.md`](../04-ops-reference/KNOWN-LIMITATIONS.md#eight-sites-answer-only-inside-tunisia-on-some-days)). `catalogue-data.transport.tn` last answered on 2026-10-05 and did not answer Tunis either on 2027-01-01 ([`KNOWN-LIMITATIONS.md`](../04-ops-reference/KNOWN-LIMITATIONS.md#mcp-04-transport--unreachable-since-2026-10-12)) | Use `tn-opendata-mcp`, which can often answer from the national catalog's copy. No restart is needed when the portal comes back: an unavailable portal is checked again every five minutes, and by the first call that needs it after that |
| A portal that was working turns `unavailable` mid-session, and `list_portals` says it "stopped answering" | Three requests to it in a row got no answer: each failed after its retries, or a search gave up waiting for it after its request was sent. A request that only waited in this server's own request limit is not counted. Any answer in between, even "not found", starts the count again | Nothing to do. It is checked again five minutes later, like any unavailable portal, and used again once it answers |
| A call fails as `portal_unavailable`, and the message says the time budget was spent | The portal accepted the request and answered too slowly. One upstream request, its retries and waits included, stops after 270 seconds, so that a tool call ends inside the server's own ten-minute limit | The error is retryable: try again later. `list_portals` shows whether the portal answers its checks |
| `search_ins_indicators` and `get_ins_observations` fail with `IncorrectRequest`, and the cube list is dated 2026-08-02 | On 2026-12-21 INS refused its catalogue request from two networks outside Tunisia, and from one of them every other request tried, well-formed or not. On 2027-01-01 its pages opened in Tunis; its data requests were not tried there. The arguments are not the cause. `list_ins_cubes`, `describe_ins_cube`, `search` and `fetch` answer from the catalogue recorded on 2026-08-02 and say so | From abroad, try again later. In Tunisia, run the command of item OA-45 of the [owner page](../01-program/OWNER-ACTIONS.md#oa-45-run-one-request-to-the-statistics-portal-from-tunisia) and report what it prints |
| `list_portals` shows openculture unavailable, "refused by this deployment", and `tn-ins-mcp` refuses every call that needs its portal | `TN_REFUSE_PLAINTEXT=1` is set, or this is a remote server without `TN_REFUSE_PLAINTEXT=0`, and those two portals serve no HTTPS | Expected under that setting. Over stdio unset it; on a remote server set `TN_REFUSE_PLAINTEXT=0`; they are then reached over plain HTTP, with a `plaintext_transport` caveat on every result |
| A resource is refused as `host_not_allowed`: a non-standard port, an address that is not public, or a redirect into plaintext | The resource's URL, or a redirect it answered with, points somewhere the servers do not go: another port on a portal's host, a portal name that resolved to a private or local address, or an HTTPS download redirected to plain HTTP | Retrying gives the same answer. Try another resource of the same dataset. If a portal's name resolves to a private address for every call, check the machine's DNS |

## A call is refused at once: "this server is busy"

A tool call fails immediately with a retryable `budget_exceeded` error. The message says the
server is busy, that it already has some number of tool calls in flight, or that a file
could not be downloaded because the server already holds that many files.

One of the admission limits was reached (#161). `tool_calls_refused_busy` in the metrics
snapshot counts these refusals; `tool_calls_in_flight` and `download_bytes_held` show the
load. A portal that answers slowly keeps its calls in flight until it answers or the
ten-minute deadline passes, and the share per portal stops one such portal from taking every
place.

Try again in a few seconds. If the refusals come from the usual load and not from one stuck
portal, raise `TN_MCP_MAX_IN_FLIGHT`, `TN_MCP_MAX_IN_FLIGHT_PER_PORTAL` or
`TN_MCP_MAX_FILES_HELD` ([`DEPLOYMENT.md`](../04-ops-reference/DEPLOYMENT.md#admission-limits));
each file held can be up to 32 MiB.

## A call is refused at once: "this server is limiting tool calls"

A tool call over stdio fails immediately with a retryable `budget_exceeded` error. The client
made calls faster than the server's call rate: `TN_MCP_STDIO_CALL_BURST` (100) at once, then
`TN_MCP_STDIO_CALL_RPS` (50) a second. Wait as long as the message says and call again. A
client that runs many calls in a batch needs both settings raised
([`DEPLOYMENT.md`](../04-ops-reference/DEPLOYMENT.md#admission-limits)).

## A one-shot pipeline loses its answer

`echo '…' | tn-opendata-mcp` prints no answer, or half of one, for a call that works from a
client. Standard error says `1 answer dropped` and names `TN_MCP_STDIO_EOF_GRACE_SECS`.

The pipeline ends the program's input at once, and the program then has ten seconds to finish.
The call took longer, or the next program in the pipeline was slow to read. Raise the setting,
to at most 660 seconds:

```sh
echo '…' | TN_MCP_STDIO_EOF_GRACE_SECS=300 tn-opendata-mcp
```

The program still stops as soon as the last answer is written
([`DEPLOYMENT.md`](../04-ops-reference/DEPLOYMENT.md#when-the-input-ends)). If you added
`2>/dev/null`, take it off to see the line.

## A script reads a `ping` where it expected an answer

The program sends one every 60 seconds to a client that used the `initialize` handshake. Set
`TN_MCP_PING_INTERVAL_SECS=0`, or have the script skip lines that carry a `method`
([`DEPLOYMENT.md`](../04-ops-reference/DEPLOYMENT.md#pings)).

## The program stops after a few minutes though its client is still there

The program exits with status 0, about three and a half minutes after the client connected or
last answered a ping. Standard error says that three pings in a row had no answer and names
`TN_MCP_PING_MISSES`.

The client used the `initialize` handshake and does not answer `ping`, which the protocol
requires of it, or answers later than 30 seconds, when the program has cancelled the ping. The
program takes the connection for failed. If the client cannot be corrected, there are two ways out:

- `TN_MCP_PING_INTERVAL_SECS=0` sends no ping. Use it for a script that reads raw lines.
- `TN_MCP_PING_MISSES=0` sends pings and logs the unanswered ones, and never stops for them. A
  higher number, up to 100, waits longer instead.

[`DEPLOYMENT.md`](../04-ops-reference/DEPLOYMENT.md#pings) has the timing.

## An XLS or PDF read fails: "its worker process was stopped"

A `read_tabular_resource` or `read_pdf_resource` call fails with `budget_exceeded`. The
message says the read took longer than a number of seconds, used more memory than allowed,
or ended its worker process without an answer.

Legacy XLS and PDF files are read in a worker process that the server kills at 28 seconds or
past 512 MiB resident ([`parser-worker.md`](../05-architecture/parser-worker.md)). The file
is too costly to read here, and retrying gives the same answer. The failure is remembered
for a minute, for a spreadsheet by file and for a PDF by the pages asked for, so a retry
within that minute returns the same error without starting a worker.

Open the file from its download URL, which the error's suggestion names. If an ordinary
file is refused, note its resource id and size and raise the ceiling in
`crates/tn-tabular/src/isolation.rs`.

A message that the worker "could not be started" means the server's executable was replaced
or removed while it ran: restart the server.

## A search or a read gives less than expected

| Symptom | Likely cause | Fix |
|---|---|---|
| A search returns nothing for an obvious term | Titles are in French and Arabic, and the search matches words, not meanings | Use the French or Arabic term (`sites archéologiques`, not `archaeological sites`). On 2026-12-11, `water` found 0 datasets, `eau` 128 and `مياه` 43 |
| A search fails with "web firewall blocked this request (attack id …)" | The national catalog's web firewall refused the request for what it contained; the portal is up. Several quoted values joined by OR have tripped it | Search with fewer or simpler values, one at a time. The same request is refused again, so the tool does not retry it |
| `query_tabular_dataset` says the resource is not queryable | Normal: 4.1% of the national catalog's resources are in the DataStore (2026-12-21) | Use `read_tabular_resource` on the same `resource_id` |
| A file read fails with "a redirect that leads nowhere" (`upstream_rejected`) | The portal answered the download with a redirect loop, or with a redirect that names no target. Such an answer is an error, never read as the file | Retrying gives the same answer. Try another resource of the same dataset, or read the dataset's metadata for a direct link |
| A PDF resource cannot be read | It is a scan: a photograph of a page, with no text layer. `read_pdf_resource` refuses it | None: reading it needs OCR, which is not implemented. 23 of 35 sampled national-catalog PDFs had a text layer on 2026-12-07, so try another resource |
| A PDF is refused before it is read, as `budget_exceeded` or as encrypted | A property of the file: its streams would expand past 256 MB, its objects would take more than 1 GiB once parsed, something in it would recurse without end, a font's character map writes more than 512 bytes of text for one code, or it is encrypted and has a cross-reference or object stream | Open it from the download URL in the error. Retrying gives the same answer. The same refusal for a spreadsheet or PDF (over the size limit, over its parse budget, unsupported) is remembered for 60 seconds, so a repeat call within the minute is answered at once without downloading the file again; a file the portal has just fixed can stay refused until the minute ends |
| A PDF page comes back empty, and the answer says it could not be read | The parser fails on that page | The other pages are read as normal. The page is in the file at the download URL |
| A PDF page comes back empty, and the answer says it was not read | Reading it would take more than 256 MB: about 600 bytes per drawing operation, counting the forms it draws and its fonts' maps | The other pages are read as normal. The skipped page is in the file at the download URL |
| The assistant gives up on a slow call after about a minute, though the server is still working | The client has a request timeout. Reading a large file can take minutes: a download of up to 32 MiB, possibly retried, then a parse | The server reports progress every five seconds to a client that asks for it, and a client that resets its timeout on progress waits. If yours does not, raise its timeout, or ask again: a spreadsheet goes on downloading into the cache for up to 20 seconds after the client gives up (then the download is stopped), so a second request made soon after is often answered at once. A call is answered after ten minutes in any case |
| The first indicator search on `tn-ins-mcp` after each start is slow | It downloads the 2.3 MB indicator dictionary from a slow portal. The dictionary is then kept in memory for 24 hours | Wait for the first answer; the next ones do not download it again. `TN_INS_CACHE_DIR` keeps the 78-cube catalogue on disk across restarts. It does not keep the dictionary |

## A remote server refuses to start or refuses requests

| Symptom | Likely cause | Fix |
|---|---|---|
| The server refuses to start | No token in `TN_MCP_TOKEN` or `TN_MCP_TOKEN_FILE`, a token that is too short, or an entry in `TN_MCP_ALLOWED_ORIGINS` that is not `null` or a scheme, host and port | `export TN_MCP_TOKEN=$(openssl rand -hex 32)`; write origins as `https://app.example.org:443`, or `:*` for any port |
| The server refuses to start in OAuth mode: `OAuth mode does not listen on … as it stands` | `TN_MCP_BIND` is not a loopback address, as in the container image, and nothing states that TLS is in front. An access token could then cross a network unencrypted | Set `TN_MCP_BIND` to a loopback address with the TLS proxy on the same host. Or put a TLS proxy in front, keep the hop behind it private, and set `TN_MCP_TLS_AT_PROXY=1` ([`DEPLOYMENT.md`](../04-ops-reference/DEPLOYMENT.md#tls-in-front-of-oauth-mode)) |
| The server refuses to start naming `TN_MCP_TLS_AT_PROXY` and a value | The variable takes `1` only | Set it to `1` if a proxy ends TLS in front of the server; otherwise remove it |
| Every request to a hosted server is refused, while `/readyz` answers | `TN_MCP_ALLOWED_HOSTS` is still loopback only | Set it to the hostname clients use ([`DEPLOYMENT.md`](../04-ops-reference/DEPLOYMENT.md)) |
| The server refuses to start naming `TN_MCP_TOKEN_FILE`, or logs `token file not reloaded` with a mode, an owner or a size | The file can be written by its group or others, belongs to another user, or is over 64 KiB | `chmod 600` the file and give it to the server's user (or root) ([`DEPLOYMENT.md`](../04-ops-reference/DEPLOYMENT.md#the-token-file-is-checked)) |
| A client gets `400` "Session ID is required" | It speaks `2025-11-25` or an earlier revision and sent a request without `initialize`, or without the `Mcp-Session-Id` header its answer carried | Do the handshake, use revision `2026-07-28`, or set `TN_MCP_LEGACY_SESSIONS=0` |
| A client gets `404` "Session not found" again and again | Its requests reach different instances behind a load balancer, or its token is not the one that opened the session | Route each client to one instance, or set `TN_MCP_LEGACY_SESSIONS=0` ([`DEPLOYMENT.md`](../04-ops-reference/DEPLOYMENT.md#sessions-for-clients-of-earlier-revisions)) |
| A client loses its session, and the log says `the client left its last pings unanswered` | It holds its session's stream open and does not answer `ping`, which the protocol requires, or answers later than 30 seconds. After three in a row the server takes it for gone | Correct the client, or set `TN_MCP_PING_MISSES=0`, or a number up to 100 ([`DEPLOYMENT.md`](../04-ops-reference/DEPLOYMENT.md#pings-in-a-session)) |
| A client gets `400` with `-32020` | A header does not repeat what the body says, most often `MCP-Protocol-Version`: the two name different revisions. The message names the header | Send in the header what the body says |
| `initialize` is answered `503` | `TN_MCP_SESSION_MAX` sessions are open; `/readyz` shows them under `sessions` | Find the client that opens a session for each call and never ends one; then raise the limit or shorten `TN_MCP_SESSION_IDLE_SECS` |
| A client's connection is closed after ten seconds | The connection made no request in that time, or stopped sending a request or reading a response for that long | An MCP client does not do this. A browser page calling the server also needs a proxy that answers CORS preflights, which the server does not |

## INS logs `cannot use the disk cache; continuing in memory`

The INS server logs this at start when `TN_INS_CACHE_DIR` names a directory that belongs to
another user, that group or other users can write to, or that another process holds. The
catalogue is then kept in memory only and fetched again at each start.

For a directory that is refused, `chmod 700` it and make the server's user its owner
([`DEPLOYMENT.md`](../04-ops-reference/DEPLOYMENT.md#the-cache-directory-is-checked)).

A line `ignoring cache file that is not safe to read` names one entry that was skipped for
its owner, mode, type or size.

## TLS certificate errors

![A decision tree for a certificate error. If the host is under data.gov.tn and the error is unable to get local issuer certificate, the portal sends the wrong intermediate, and the pinned one is the fix. Otherwise run curl. If curl fails too, the cause is the portal or the path to it. If curl succeeds and the error is NameConstraintViolation, a proxy on your network replaces the certificate.](../assets/diagrams/certificate-error-tree.svg)

Two certificate failures look alike. The one on `*.data.gov.tn` is a defect of the portal
and reproduces everywhere. A `NameConstraintViolation` on other portals comes from a proxy on
your own network.

### "unable to get local issuer certificate" on `*.data.gov.tn`

The portal ships the wrong intermediate. The leaf `CN=*.data.gov.tn` is issued by
`Sectigo Public Server Authentication CA DV R36`, but the server presents the unrelated
legacy `Sectigo RSA Domain Validation Secure Server CA`, so the chain cannot build. Browsers
work only because they chase the AIA extension; rustls does not. It affects MCP-01 and
MCP-09, which are both on `*.data.gov.tn`.

To confirm it:

```sh
echo | openssl s_client -connect catalog.data.gov.tn:443 -servername catalog.data.gov.tn 2>&1 \
  | grep -E 'verify error|Verification error'
```

The fix is a pinned intermediate, vendored in the repository. Check that it is present and
unexpired, from the repository root:

```sh
openssl x509 -in crates/tn-http/assets/sectigo-public-server-auth-ca-dv-r36.pem \
  -noout -subject -enddate -fingerprint -sha256
```

It should be `Sectigo Public Server Authentication CA DV R36`, valid to 2036-03-21, with the
SHA-256 fingerprint stated in [smoke-tests.md](smoke-tests.md#prerequisite-the-tls-bundle-for-datagovtn).

If the certificate authority replaces the intermediate, take the new one from the
authority's own HTTPS pages, not over plain HTTP. Check that it chains to a root this
machine already trusts before you vendor it:

```sh
openssl verify -CAfile /etc/ssl/certs/ca-certificates.crt new-intermediate.pem
```

**Never** set `danger_accept_invalid_certs` or pass `-k`. The `Safety guards` step of the
local gate (`./scripts/ci-local.sh`) greps for these and fails. If the pin has expired or
the portal has fixed its chain, update the pin. Do not bypass verification.

### Errors that come from your network, not the portal

Before you treat a certificate failure as a portal defect, check whether something between
you and the portal re-terminates TLS: a corporate middlebox, or the egress proxy some CI
sandboxes use. Those substitute their own chain, so what you are diagnosing is the
middlebox.

The tell is a certificate error that changes when the proxy environment variables change:

```sh
# same command, two results = interception, not a portal problem
cargo test -p tn-http --features live-tests --test live_tls
env -u HTTPS_PROXY -u https_proxy cargo test -p tn-http --features live-tests --test live_tls
```

To confirm what the peer presents:

```sh
echo | openssl s_client -connect catalog.agridata.tn:443 -servername catalog.agridata.tn 2>/dev/null \
  | grep -E '^( [0-9] s:| [0-9] i:|Verification)'
```

If the issuer is not the portal's real CA, the chain you are debugging is not the portal's.

### `NameConstraintViolation`: curl succeeds and the server refuses

An intercepting proxy most often produces this failure here:

```
invalid peer certificate: Other(OtherError(NameConstraintViolation))
```

The middlebox's CA carries name constraints, a permitted-subtree list bounding which domains
it may issue for, and the portal you are reaching is outside it. rustls enforces name
constraints; OpenSSL historically does not apply them to the same extent, so curl succeeds
against the same host that these servers reject. That divergence is the signature: if
`curl` returns 200 and `list_portals` reports the portal unavailable, this is almost
certainly why.

On 2026-08-03, in a sandbox whose egress gateway intercepted all outbound TLS,
`catalog.agridata.tn` and `catalogue-data.transport.tn` failed from the client with
`InvalidCertificate(Other(OtherError(NameConstraintViolation)))` while curl fetched both,
and they succeeded on the same machine with the proxy variables unset. Their own chains
(TunTrust) are fine. `catalog.data.gov.tn` kept working, because its pinned profile takes a
different verification path. This is why `agridata_needs_no_pin` is `#[ignore]`d by default.

`list_portals` reports the full cause chain, so the certificate error is visible without a
debugger:

```sh
echo '{"jsonrpc":"2.0","id":1,"method":"tools/call","params":{"name":"list_portals","arguments":{},"_meta":{"io.modelcontextprotocol/protocolVersion":"2026-07-28","io.modelcontextprotocol/clientCapabilities":{}}}}' \
  | tn-opendata-mcp 2>/dev/null
```

To tell the proxy from the portal in thirty seconds, compare curl with the server. `curl`
uses OpenSSL and the system CA bundle; `tn-http` uses `rustls-platform-verifier`, which reads
the same store but enforces name constraints more strictly.

```sh
curl -sS -o /dev/null -w '%{http_code}\n' https://catalog.agridata.tn/api/3/action/status_show
```

| curl | The server | The cause |
|---|---|---|
| `200` | `NameConstraintViolation` | The proxy's CA, not the portal. Nothing to fix in this repository |
| fails | fails | The portal, or the network path to it. Keep going down this runbook |

Do not relax verification to get past it. The name constraint is doing its job: the CA is
not authorised for that name. Either add the middlebox CA to the system trust store with
constraints that cover the portals, or route these hosts around the proxy. The local gate
fails if a verification bypass appears anywhere in the tree.

Do not switch the client to `tls_certs_only` with `webpki-roots` either. It looks
appealing, because trust would be identical on every platform, but it excludes the system
store entirely, so behind a proxy every host would fail, including the ones that work today.
The verifier choice in `tn_http::tls::build_client` records this decision. Its doc comment
explains how reqwest 0.13 selects a verifier: `tls_certs_only` decides it, and
`tls_backend_rustls` does not.

## Connection and HTTP errors from a portal

### HTTP 200, but the body is HTML and not JSON

The request almost certainly went to `www.agridata.tn`, a marketing CMS that answers every
path with 200 HTML, including paths that do not exist. That is worse than a 404, because
naive error handling treats it as success.

Use `https://catalog.agridata.tn/api/3/action/`, and keep `www.agridata.tn` off the host
allowlist entirely. In any client, validate the `Content-Type` and the CKAN `success` field
as well as the status code.

### HTTP 404 from a CKAN action that should exist

| Check | What is right |
|---|---|
| The host | transport's API is `catalogue-data.transport.tn`, not `data.transport.tn`. Openculture's interface is closed by its robots file, and the programs do not call it ([ADR-0040](../05-architecture/decisions/ADR-0040-a-catalogue-read-by-its-open-pages.md)) |
| An `/en/` locale | data.gov.tn and agridata serve only `fr` and `ar`, so `/en/api/3/action/` returns 404. Use the bare `/api/3/action/` |
| Openculture's CKAN version | it reported 2.11.7 on 2026-12-11 and again on 2026-12-21. The programs no longer ask for it |

### Connection reset on port 443

Expected for `www.openculture.gov.tn` and `dataportal.ins.tn`: neither serves HTTPS at all.
The port is closed; this is not a TLS trust failure.

Plaintext for these two hosts is declared in the compiled portal profiles
(`TlsProfile::for_host`), not in runtime configuration, and the first client built for each
logs it once. If a code change forced HTTPS on them, this is the symptom.

A deployment that must not use plaintext sets `TN_REFUSE_PLAINTEXT=1`, and these portals are
then refused rather than reset. A remote server refuses them unless `TN_REFUSE_PLAINTEXT=0`.

`agridata.tn` (the apex, with no `www.`) fails differently: its certificate covers `www.`
only.

### Intermittent connection failures

| Portal | Behaviour | Handling |
|---|---|---|
| registre.data.gov.tn | 502 branded error page, seen on ~10 consecutive attempts | Retry with backoff; do not declare it down after one failure |
| opendata.interieur.gov.tn | DNS round-robins 3 IPs; intermittent TCP resets | Retry; use GET, never HEAD: HEAD is reset |
| dataportal.ins.tn | Transient `503 DNS resolution failure` | Retry; succeeded immediately on second attempt during recon |

If retries are exhausted, return a clear source-unavailable error. Do not serve stale rows as
if they were live.

### The industrie portal returns HTTP 503 on everything

Expected. On 2026-08-17 it answered 503 on every path, eleven consecutive times, with a
798-byte generic maintenance page, and the weekly check still saw 503 on 2026-12-11
and a direct request answered 503 again on 2026-12-21
([`REVERIFY-2026-12-11.md`](../07-reference/REVERIFY-2026-12-11.md),
[`REVERIFY-2026-12-21.md`](../07-reference/REVERIFY-2026-12-21.md)). The portal is parked.
Its datasets are reachable through MCP-01, where `ministere-industrie` holds 221; see
`docs/02-server-specs/MCP-08-data-industrie-gov-tn-8.md`.

On 2026-08-01 the portal answered HTTP 500 on every path, recorded then as Drupal 7 with a
failed database while Apache stayed healthy. On 2026-08-17 it answered 503, and
`/robots.txt` returned 503 too, so nothing supports a diagnosis of the database alone. The
cause is not observable from outside. A 500 today is a change worth recording.

## Data from a portal that looks wrong

### `datastore_search_sql` is not in any tool

Expected, and deliberate. Arbitrary SQL composed by a model is an injection surface, and no
server exposes one. Use `datastore_search` filters. Code that calls the endpoint is wrong,
and `no_code_in_this_family_calls_datastore_search_sql` in
`tests/conformance/tests/read_only.rs` fails the build for it.

The endpoint answered HTTP 500 on 2026-08-01. Re-tested on 2026-08-17, it answered HTTP 200
with `"success": true`, so a 500 today is a portal problem worth reporting.

### "Resource is not queryable"

This is the majority case. Only 4.1% of national-catalog resources were `datastore_active` on
2026-12-21, against 62% of an agridata sample taken in 2026-08 (284 of 455). The correct behaviour is to return the
download link and point at `read_tabular_resource`.

If the tool returns an error in place of that structured response, the degradation path has
regressed.

### A budget table is refused: "does not have the layout this reader knows"

The finance ministry changed a workbook that `tn-publications-mcp` reads. The message names the
sheet and the cell, and gives the file's address, so you can open the file and read the figure
there. The program returns nothing for that table, because a figure under the wrong year looks like
a right one. The other five tables still answer.

To repair it, record the new file under `fixtures/publications/finances/`, compare it with the
[rules for reading a workbook](../02-server-specs/MCP-11-finances-gov-tn-11.md#3-how-a-workbook-is-read),
and change the rule and its test together. A new year needs no change.

If the message says instead that the page no longer links the file, or links two that fit, the
ministry renamed or moved it. The address of the page is in the message.

### A budget bulletin is refused, not found or slow

| The answer | Why | What to do |
|---|---|---|
| "not found", with the newest month or the months of that year | The ministry's list has no bulletin for that month. Some months of 2018 to 2021 are missing there, and no month of 2026 was published on 2026-12-28 | Ask for a month of the list `list_publication_issues` returns |
| A table is refused, with a page and a reason | The page is a picture, heads two columns with the same year, or has figures that do not add up | Open the address in the message. It opens the PDF on that page |
| A table is refused because its layout is new | The ministry changed the bulletin | Compare the page with the [rules](../02-server-specs/MCP-11-finances-gov-tn-11.md#how-a-bulletin-is-found-and-read), record the new form in `bulletin_layouts.rs` and add its test |
| The list of bulletins is refused | The page of the ministry changed: documents without a link, or a full page without links to the next | Open the page, then correct `issues.rs` and record the page again |
| "names no month", in a caveat | The title of a bulletin in the list is written in a new way, so its month cannot be read. It may be the newest | Open the address in the caveat. Then teach `period_of` in `issues.rs` the new wording and add the title to its test |
| An old month takes half a minute | The program reads the ministry's list page by page, one request a second | Ask again. The pages are kept for 12 hours and the bulletin for 24 |

### A month of food prices is refused or missing

| The answer | Why | What to do |
|---|---|---|
| "has pictures or a PDF file", for a month before July 2021 | The observatory published no table then | Open the page that `list_publication_issues` gives for the month |
| "links no file that can be opened from outside", for August 2024 | The page links an address of the observatory's own network | Ask for August 2025: its file also has the figures of a year before |
| "not found", with the months of that year | No file was published. January to March 2022 and September 2022 to July 2023 are missing | Ask for the same month a year later |
| "does not have the layout this server reads" | The report program of the observatory changed: a heading, a unit or the place of a column | Open the address in the message, compare it with [the rules](../02-server-specs/MCP-13-onagri-nat-tn-13.md#3-what-a-price-file-holds), record the file, add its form to `market_prices.rs` and its test |
| The list is refused, with a number found and one expected | A page of the list shows fewer titles than it counts | Open the page, record it again and correct `onagri.rs` |

### One column containing whole lines

A known upstream defect. Transport's `taxis-collectifs` table consumed its header row as a
column name: the field id is the literal string
`"LIGNE:ARIANA- X20 -CITE ELBASATIN BELM'NIHLA-CENTRE COMMERCIAL"`.

It cannot be fixed from this side. The parser should flag low header confidence rather than
present the dump as tidy data.

### Numbers arriving as strings

Expected on agridata: its climate tables are long-format, with every value typed `text`,
including `valeur`. Parse numerically from the string; do not trust the declared DataStore
type.

### Field name lookups failing on openculture

At least one field id contains a stray space: `Nombre_de _emprunteurs`. Use field ids
verbatim as the schema call returns them; never reconstruct or normalise them.

### INS: garbled text in cube names or descriptions

Expected. Cube names contain literal `&#x9;` tab entities, and descriptions contain mojibake:
a stray Arabic combining mark inside the French word `Cِette`. Normalise whitespace for
display, and never let a decoding failure drop the whole response.

### The theme list is full of UUIDs and `ntheme_test`

The code is reading `national_theme`, which is polluted with raw UUIDs and test data
(`ntheme_test` on 151 datasets). Switch to `group_list`, which returns clean slugs.

## Related documents

- [`KNOWN-LIMITATIONS.md`](../04-ops-reference/KNOWN-LIMITATIONS.md): what does not work, and the measurement behind each limit.
- [`DEPLOYMENT.md`](../04-ops-reference/DEPLOYMENT.md): every environment variable a server reads, and remote mode.
- [`startup.md`](startup.md): a server that will not start in production.
- [`smoke-tests.md`](smoke-tests.md): live checks of each portal.
- [`TOOL-REFERENCE.md`](../04-ops-reference/TOOL-REFERENCE.md#what-every-result-carries): every field and failure kind of a result.
