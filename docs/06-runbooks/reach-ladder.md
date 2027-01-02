# Does a site answer, and from where?

Use this before writing that a site is unreachable, and when a live test reports a portal as silent. Many Tunisian
sites answer a network in Tunisia and refuse some networks abroad, so one failed request proves nothing.

![The ladder asks one question after the other. Does the name exist? Does the host answer this machine or France? Does it answer Tunisia? Does it answer Tunisia without encryption? The first answers give the outcome, and a robots file that closes the whole site ends the climb.](../assets/diagrams/reach-ladder.svg)

## Run it

```sh
python3 scripts/probe-from-tunisia.py --ladder www.ins.tn catalogue-data.transport.tn
```

Each step asks for `/robots.txt` and nothing else, so no content is read. The steps from France and Tunisia go through
[Globalping](https://globalping.io), a public measurement network that needs no account. Its free limit is enough for
about 80 hosts an hour. Anyone can see what is asked there, so ask about public hosts only.

A silent host takes up to 90 seconds, and 16 hosts are asked at once. Keep the output with the date: it is the evidence.

## Every week

Without a host, the script asks every site that the programs read, and the six that have answered nobody so far:

```sh
python3 scripts/probe-from-tunisia.py --ladder
```

The job `reach` of `.github/workflows/portal-drift.yml` does this every Monday at 06:00 UTC. Its table stands on the page of the
run and is kept as the file `reach` for 90 days. It takes about a minute. When a site moves from one outcome to another and stays
there for two weeks, correct [`PORTAL-MATRIX.md`](../04-ops-reference/PORTAL-MATRIX.md).

A new Tunisian source goes into the list `READ_BY_THE_PROGRAMS` of the script. A test fails until it is there.

## Read the outcome

| Outcome | It means | Example of 2027-01-02 | What to do |
|---|---|---|---|
| `answers everywhere` | Tunisia answered, and this machine or France did | `www.agridata.tn` | Read it. A certificate that does not verify is named in the cell |
| `inside Tunisia only` | Tunisia answered, and no network abroad did | `www.ins.tn` | Say so in the answer, in the words of [ADR-0037](../05-architecture/decisions/ADR-0037-what-may-be-read-and-what-reachable-means.md). Do not write "down" |
| `plain HTTP only` | Nothing answers over HTTPS, and Tunisia gets an answer without encryption | none that day | Read it only under the four conditions of ADR-0037 |
| `abroad only` | An answer abroad and none in Tunisia | none that day | Ask again later. The one probe in Tunis may have had a fault |
| `nowhere today` | The name exists and no network got an answer | `catalogue-data.transport.tn` | Ask again on another working day. Only then call it unreachable, with both dates |
| `no such name` | Public DNS does not know the name | `www.gouvernorat-sousse.gov.tn` | Look for the right name on a page of the body itself. It says nothing about the body |
| `closed by its robots file` | The file closes every path to every program | none that day | Stop. The site is restricted and enters no document |
| `not asked` | A step could not be asked, for instance because the hourly limit was reached | none that day | Run it again. It is no result |

A 404 or 403 for `/robots.txt` is an answer: the host is there.

## When the result contradicts a document

1. Ask again the same day, to rule out a passing fault.
2. Write the two runs in the newest `REVERIFY` document of `docs/07-reference/`, with date and time.
3. Correct [`PORTAL-MATRIX.md`](../04-ops-reference/PORTAL-MATRIX.md) and the specification that states the old result.

## Test the script

`python3 -I scripts/probe-from-tunisia.py --check` climbs the ladder on recorded answers and sends nothing. It also
proves that the climb stops at a robots file that closes the site. `tests/conformance/tests/reach_ladder.rs` runs it with
the suite.
