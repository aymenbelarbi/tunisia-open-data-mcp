# Run a relay in Tunisia

`tn-relay` lets a program abroad read the Tunisian sites that answer only inside Tunisia. It runs on one machine in
Tunisia and fetches, for programs that hold a token, a page of a site on the recorded list. Why it exists and what it never
does is in [ADR-0039](../05-architecture/decisions/ADR-0039-route-to-tunisian-sites-from-abroad.md).

This page is for the person who runs that machine. To use a relay that somebody else runs, you need two settings:
[`DEPLOYMENT.md`](../04-ops-reference/DEPLOYMENT.md#from-outside-tunisia).

![Network picture of a relay. Abroad, a program of this project sends its request over HTTPS, port 443, with a token. In Tunisia, on one machine, a proxy or the end of a tunnel receives it, ends the encryption and passes it to tn-relay, which listens on 127.0.0.1, port 8090, and on nothing else. tn-relay reads the file of tokens and the recorded list of sites with their robots rules. It asks the listed public sites over port 443, and those that serve no encryption over port 80. It writes one line for each request to the system journal. No other port of the machine has to be open.](../assets/diagrams/relay-machine.svg)

## What you need

| | |
|---|---|
| A machine in Tunisia that stays on | Any small Linux server. It holds at most eight pages in memory at once, each up to 32 MiB |
| A way in from abroad | One of the three in [step 4](#4-let-the-programs-in) |
| An address where a publisher can write to you | A page with a contact, or an e-mail address. Every site is sent it with every request |
| Rust, on this or a similar machine | To build the program. No archive of a release holds it |

## Install it

### 1. Check that the machine is in the right place

A server in Tunisia can still stand on the wrong side of the barrier. Ask three sites that do not answer abroad:

```sh
for site in www.ins.tn catalog.data.gov.tn www.finances.gov.tn; do
  curl -s -o /dev/null -m 20 -w "$site %{http_code}\n" "https://$site/robots.txt"
done
```

Any number but `000` is an answer. With three times `000`, another machine is needed.

### 2. Build it

```sh
git clone https://github.com/aymenbelarbi/tunisia-open-data-mcp && cd tunisia-open-data-mcp
cargo build --release --locked -p tn-relay
sudo install -m 755 target/release/tn-relay /usr/local/bin/
```

### 3. Give it its settings and start it

The three files are in [`examples/relay/`](../../examples/relay/).

```sh
sudo useradd --system --no-create-home --shell /usr/sbin/nologin tn-relay
sudo install -d -m 750 -g tn-relay /etc/tn-relay
sudo install -m 640 -g tn-relay examples/relay/relay.env.example /etc/tn-relay/env
echo "laptop=$(openssl rand -hex 32)" | sudo install -m 640 -g tn-relay /dev/stdin /etc/tn-relay/tokens
sudo install -m 644 examples/relay/tn-relay.service /etc/systemd/system/
sudoedit /etc/tn-relay/env          # write your contact after TN_RELAY_CONTACT=
sudo systemctl daemon-reload && sudo systemctl enable --now tn-relay
curl http://127.0.0.1:8090/healthz  # {"status":"ok"}
```

`/healthz` asks no site. All settings are in
[`DEPLOYMENT.md`](../04-ops-reference/DEPLOYMENT.md#the-settings-of-a-relay). Without a contact or a token the relay does not
start, and the log says which is missing.

### 4. Let the programs in

The relay listens on `127.0.0.1` and speaks plain HTTP. Something on the same machine has to bring the callers over an
encrypted way:

| Who uses it | The machine | The way in | The program's `TN_RELAY_URL` |
|---|---|---|---|
| You alone | reached by `ssh` from abroad | on your computer: `ssh -N -L 8090:127.0.0.1:8090 you@the-machine` | `http://127.0.0.1:8090` |
| Several people | has a name and port 443 reached from abroad | a proxy that ends TLS, such as [`nginx.conf`](../../examples/relay/nginx.conf) | `https://relay.example.org` |
| Several people | stands on a home line, or the barrier covers it too | the machine opens the tunnel outwards, to a server abroad that has the name and the proxy: `ssh -N -R 127.0.0.1:8090:127.0.0.1:8090 relay@the-server` | `https://relay.example.org` |

Before you pay for a year, test from abroad that the machine can be reached: some address ranges of Tunisian hosting
companies may stand behind the same barrier as the sites. The third way does not depend on it.

A tunnel service that ends the encryption on its own servers also works. Its operator can then read your tokens and every
page.

Two limits matter for any proxy. It has to wait 90 seconds for an answer, because a site is given 60. And it has to accept
answers of 32 MiB.

### 5. Try it from abroad

With the program's token in a file `auth` that holds the line `header = "Authorization: Bearer <token>"`:

```sh
curl -s -K auth -D - -o page https://relay.example.org/fetch -d '{"url":"https://www.ins.tn/robots.txt"}'
```

| You get | It means |
|---|---|
| `200` and `tn-relay-status: 200`, or another number there | It works: the number is the site's own |
| `401`, `tn-relay-refusal: unauthorised` | The token is not in the relay's file |
| `403`, `not_allowed` | The site is not on the recorded list, or its robots file closes that page |
| `502`, `unanswered` | The site did not answer the relay either. Do step 1 again |
| `502`, `certificate` | The site's certificate does not verify, for instance because it has expired |
| `429`, `too_many_requests` | The token asks faster than its rate, or eight pages are being read |
| A page of HTML, and no `tn-relay` header | The proxy answered, and not the relay |

Then ask a program: with `TN_RELAY_URL` and the token set, the answer of a tool that read a closed site has
`"route": "relay"` under `source`.

## Keep it running

| Task | How |
|---|---|
| Who used it, and what the sites answered | `journalctl -u tn-relay -o cat \| grep asked`. A line has the token's name, the site, the site's status or the reason of a refusal, the bytes and the time. It never has the page's address |
| Add or remove a program | Edit `/etc/tn-relay/tokens`, one `name=token` in a line. It counts within five seconds, without a restart. The rules of the file are those of [`DEPLOYMENT.md`](../04-ops-reference/DEPLOYMENT.md#the-token-file-is-checked) |
| A token leaked | Remove its line. Nothing else depends on it |
| Update | `git pull`, then step 2 again, then `sudo systemctl restart tn-relay`. Pages that are being read are finished first, for a minute at most. Update with every release: the list of sites is part of the program |
| Stop it for good | `sudo systemctl disable --now tn-relay`. Programs that had it ask the site, then their dated copy |
| A publisher writes | Stop asking its site the same day: it is a line in `NEVER_RELAYED` (`crates/tn-http/src/relay.rs`), a new build and a restart. Then answer |

The log goes to the system journal, which limits its own size.

## Read the robots files again

The robots rules of the sites are written down in the program, in `RECORDED` of `crates/tn-relay/src/robots.rs`, with the day
each was read. The relay does not fetch them: what it may read then changes only when somebody has read the change.

Do this every three months, and before a site is added:

1. On the machine in Tunisia, read each file: `curl -s -A tunisia-open-data-mcp https://www.finances.gov.tn/robots.txt`.
   Without such a machine, `python3 scripts/probe-from-tunisia.py --ladder <site>` asks from Tunis and says whether the file
   closes the whole site.
2. Compare the group `User-agent: *` with the entry, and correct the rules and the day.
3. A file that answers 404 means no rules. One that answers 5xx or nothing means that the site is not asked: move it to
   `NEVER_RELAYED`, with the reason.
4. `cargo test -p tn-relay` compares the table with the list of sites the relay reads.

## What was tried, and what was not

On 2027-01-02 a program, the proxy file of this page and the relay ran on one computer abroad. The program had no way out of
its own. It read the list of wholesale prices of `www.onagri.nat.tn` through the relay, and its answer had the route
`relay`. `nginx -t` accepted the proxy file, and `systemd-analyze verify` of systemd 255 the unit, with another program in its
place. No relay has run on a machine in Tunisia yet, so the barrier itself has not been crossed this way. That waits for the
machine ([`OWNER-ACTIONS.md`](../01-program/OWNER-ACTIONS.md)).
