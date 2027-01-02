# ADR-0039: A Tunisian site that does not answer abroad is asked through a relay in Tunisia, then a dated copy is used

| Field | Value |
|---|---|
| Status | ACCEPTED |
| Date | 2027-01-02 |
| Decided | 2027-01-02. The owner decided two points on 2027-01-01: no notice goes to the publishers before the relay is used, and who runs the machine in Tunisia is settled later. The AI agent working on this repository decided the rest under the owner's instruction to implement the plan; the owner can reverse it |
| Decision owner | Product Owner |
| Questions | Q023 of the audit of 2026-12-12, for sites that answer only inside Tunisia |
| Decision issue | [#696](https://github.com/aymenbelarbi/tunisia-open-data-mcp/issues/696) |

![Network picture with two sides. Abroad: an assistant on your computer uses a program of this project beside it, and an assistant in the cloud has none beside it. In Tunisia: the machine of an operator runs tn-relay and, if wanted, the same programs served over HTTPS, and the public sites stand beside it. The program first asks the site directly. If the site does not answer, it asks the relay over HTTPS with a token, and the relay asks the site. If neither answers, it uses a dated copy that it carries, where there is one. The assistant in the cloud talks to the served programs in Tunisia over HTTPS with a token, and they ask the sites directly.](../../assets/diagrams/adr-0039-two-ways-in.svg)

## Context and problem

On 2027-01-01, 98 Tunisian public sites gave no answer to the network this project is developed on. 90 of them answered a
probe in Tunis. Eight of the main ones, the statistics institute and the national catalogue among them, were then asked from
France, Germany and the United States, from home lines and from data centres. None answered. So the barrier stands between
countries, and a person abroad at home meets it like a server in a cloud.

It is not there every hour. The statistics institute had answered this project in the morning of the same day. The
measurements are in [`GEO-RECON-2027-01.md`](../../07-reference/GEO-RECON-2027-01.md).

The owner asked for a way that works for both kinds of user: someone who installs a program, and someone whose assistant
runs in a cloud and installs nothing.

## Decision drivers

- A user inside Tunisia, and every user on a day without the barrier, should need nothing and notice nothing.
- A server that fetches addresses for others is an open door if it accepts any address or any caller.
- The publishers should see who asks, and be able to stop it.
- An answer has to say how its data came.

## Options considered

| Option | Taken |
|---|---|
| A. Serve the programs from a machine in Tunisia, and nothing else. Every user depends on that machine, for every source | for assistants in a cloud |
| B. A relay in Tunisia for the programs that people install. They use it only when a site is silent | for installed programs |
| C. An ordinary proxy, set through `HTTPS_PROXY`. It carries every request all the time, and the check of addresses moves from the program to the proxy | possible today, as [a setting by hand](../../04-ops-reference/DEPLOYMENT.md#from-outside-tunisia) |
| D. A full copy of the portals abroad | no: [ADR-0010](ADR-0010-caching-persistence-and-history.md) |
| E. Leave it, and say that the site answers only in Tunisia | what happens without A and B |

## Decision

**The order**

1. **The site is asked first.** It is waited for 4 seconds for a connection when a relay stands behind it, 10 otherwise.
2. **The relay is asked when the site sent nothing:** no connection, a reset, or silence. An answer from the site ends the
   matter whatever its status, and so does a certificate that is refused. The site is then asked through the relay first for
   ten minutes, and directly again after that.
3. **A dated copy is used when neither answers,** for the few files that have one.
4. **The answer says which way was used,** in `source.route`: `direct`, `relay` or `copy`. It never names the relay.
   A program without a relay writes only `copy`, so its other answers are what they were. The output schema of every tool
   names the field, and `source.transport` beside it, whatever the settings: a published schema cannot depend on a variable
   of the machine that runs the program.

**What the relay does, and never does**

5. **`tn-relay` fetches one page of a recorded site** for a program that holds a token. It is a small server with one
   request of its own, not a general proxy: the address asked for is in the body of that request, so that whatever stands
   in front of the relay cannot write it to a log.
6. **It asks no site outside the recorded lists.** They are the Tunisian sites that the programs already read, without those
   whose robots file could not be read.
7. **It sends GET, and nothing else but the four queries** that the statistics portal takes only by POST, all of which read.
   The plan said GET and HEAD alone. Without those four no figure of the institute could be read from abroad.
8. **It never asks a restricted source,** and it keeps to the robots file of each site as it was read from inside Tunisia,
   with the exception that [ADR-0037](ADR-0037-what-may-be-read-and-what-reachable-means.md) makes for the catalogues. The
   rules are applied to the address that was asked for. A redirect is followed only to another recorded site.
9. **It stores nothing** and logs neither the address of a page nor a coordinate: a line holds the site, the status, the
   size, the time and the name of the token.
10. **It says who it is.** Every request carries the name of this project, the words "via relay" and an address to write to,
   and a site gets at most two requests a second from it. The owner decided that no notice goes out first. A publisher who
   objects has the address, and can block the name.

**Who may be a dated copy**

11. **Five layers of places and the list of cubes of the statistics institute.** A copy needs three things: terms that a
    person has read and that allow it, a file under 1 MB in its recorded form, and content that changes by the year, not by
    the day. An answer built on one says "a copy of" and the day. After 366 days the live check reports the copy, and it
    is still served with its date until a maintainer records it again.

**How to switch each way off**

| Way | Off |
|---|---|
| Relay | Leave `TN_RELAY_URL` unset, as it is by default: no program then asks anyone but the publisher |
| Served programs | Do not give their address to the assistant |
| Dated copies | There is no switch. `source.route` and the sentence tell them apart |

**Who runs the machine**

12. **Left open by the owner on 2027-01-01,** and registered in [`OWNER-ACTIONS.md`](../../01-program/OWNER-ACTIONS.md).
    Until then nothing is offered to users: an operator can run the relay from
    [`relay.md`](../../06-runbooks/relay.md), and the default of every program stays as it is.

| | A rented server in Tunisia | A machine on the owner's own line |
|---|---|---|
| Cost | from about 30 dinars a month (a price list of 2027-01-02, to be checked on the day) | none |
| Reached from abroad | by its own address, if the barrier does not cover it, or by an outbound tunnel | by an outbound tunnel |
| Who holds the tokens | the operator, and the hosting company can read its disk | the operator |
| When it is down | another supplier to call | until someone at home restarts it |
| Recommended | **yes**, with the outbound tunnel | for a trial |

When the machine is down the programs behave as they do today without one: the site is asked, then the copy, then the
answer says that the site did not answer and that it may be working inside Tunisia.

## Consequences and trade-offs

- A person who installs a program abroad and has no relay still gets nothing from these sites. That is most people, until
  the machine exists.
- The machine in Tunisia is one more thing to keep up to date, and every site sees one address for all users.
- A program trusts its relay for the content of a page: the relay checks the site's certificate, and the program checks the
  relay's. So a user should take a relay only from someone they would let choose their data.
- Not asking the publishers first may bring an objection after people depend on the relay. The switch and the dated copies
  are what is left then.
- It was not run on a machine in Tunisia yet. On 2027-01-02 a program, a proxy and the relay ran on one computer abroad and read a
  site that answers everywhere ([what was tried](../../06-runbooks/relay.md#what-was-tried-and-what-was-not)).

## Review this decision when

- the machine has run for a month: its log says how often each site needed it;
- a publisher objects, or the barrier ends;
- the owner names the operator.

## Related work

- It amends decision 8 of [ADR-0010](ADR-0010-caching-persistence-and-history.md) for the dated copies, which
  [ADR-0017](ADR-0017-recorded-ins-catalogue.md) had begun with the list of cubes.
- [`relay.md`](../../06-runbooks/relay.md) installs and runs the relay.
  [`DEPLOYMENT.md`](../../04-ops-reference/DEPLOYMENT.md#from-outside-tunisia) has the settings of the programs.
- [`THREAT-MODEL.md`](../../01-program/THREAT-MODEL.md) has the threats of a relay and what stops each.
