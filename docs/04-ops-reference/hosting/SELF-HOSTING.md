# Self-hosting

Run the server on a computer of your own: what hardware is enough, how to be reachable from
outside a home network, and which of the guides to follow. Read it before you buy anything.

![The machine at home opens no port. The program cloudflared calls Cloudflare on port 7844 and keeps that connection open. An assistant sends its request over HTTPS to Cloudflare, which sends it back through the same connection to cloudflared, and cloudflared hands it to the server. The server still checks the bearer token.](../../assets/diagrams/hosting-tunnel.svg)

## Contents

- [Choose a way to run it](#choose-a-way-to-run-it)
- [The computer](#the-computer)
- [Can anyone reach you?](#can-anyone-reach-you)
- [A name and HTTPS](#a-name-and-https)
- [Living with it](#living-with-it)
- [Without containers](#without-containers)
- [Sources and review date](#sources-and-review-date)

## Choose a way to run it

| You | Take |
|---|---|
| want it to work | [Docker Compose](DOCKER-COMPOSE.md) |
| already use Kubernetes at work, or want to learn it | [K3s](K3S.md) |
| run Ubuntu and like snaps | [MicroK8s](MICROK8S.md) |
| want machines you never log in to | [Talos Linux](TALOS.md) |

Kubernetes adds nothing that a single server of this kind needs. It costs memory and attention.

## The computer

| | To try it | Comfortable |
|---|---|---|
| Processor | 2 cores | 4 cores |
| Memory | 4 GB | 8 to 16 GB |
| Disk | 32 GB SSD | 64 to 128 GB SSD |
| Kind | 64-bit x86 or ARM | the same |

These are planning figures of this project, not minimums that were measured. What was measured:
the server takes about 10 MB at rest, and a document it reads may take up to 512 MiB, two at a
time. The rest is for the system, and for Kubernetes if you use it.

- **An old laptop or a small office PC** is enough. So is a Raspberry Pi 4 or 5 with 4 GB and a
  64-bit system.
- **Use an SSD.** SD cards wear out under a cluster's constant small writes. For Compose a card
  will do, until it fails.
- **In the BIOS or UEFI,** let the machine start again after a power cut. The setting is often
  called *Restore on AC power loss*.
- **Talos** needs an x86 processor of level x86-64-v2, which nearly every one since 2010 has.

An answer is small, rarely over 100 KB, so an upload speed of 5 Mbps serves several people.

## Can anyone reach you?

Compare two addresses. The first is the one your router shows on its status page, often called
WAN. The second is the one the world sees:

```sh
curl https://www.cloudflare.com/cdn-cgi/trace | grep ip=
```

| What you find | What it means | What to do |
|---|---|---|
| The same address | You have a public address | Forward TCP 80 and 443, and UDP 443, in the router to the machine. Then Caddy or Traefik gets the certificate |
| Two different ones, or the router's starts with `100.64.` to `100.127.` or `10.` | Your provider shares one address among many customers (CGNAT) | No forwarding can work. Use [the tunnel](CLOUDFLARE-TUNNEL.md), or ask the provider for a public address |
| The same today, another next week | The address changes | A dynamic DNS client in the router or on the machine, or the tunnel |
| You may not open ports | A rented flat, an office, a student residence | The tunnel |

Many providers also block port 80 or 443 from outside on home lines. If the certificate never
comes although all is set, test the port from a phone without Wi-Fi.

Give the machine a fixed address in your network, in the router's DHCP settings, before you
forward anything to it.

## A name and HTTPS

Every guide needs a name, because the certificate is made for a name and the server answers to
one name only. Buy a domain, or use one you have and add a name to it such as
`mcp.example.org`.

Over a plain `http://` address anyone on the way can read your token, and an assistant does not
trust a certificate you made yourself. So one of these is part of every deployment and not an
extra: Caddy, Traefik with cert-manager, or the tunnel.

If only you use the server, on the machine where your assistant runs, you need none of this.
[Local stdio](../DEPLOYMENT.md#local-stdio) is simpler and safer.

## Living with it

- **Updates.** Turn on automatic security updates of the system. Update the server when its
  [changelog](../../../CHANGELOG.md) names a reason.
- **Backups.** The tokens and your settings are all that matters. They fit in one small archive,
  kept on another machine and encrypted.
- **Power and connection.** When either fails, the server is away, and clients say so. That is
  the price of a machine at home.
- **Keep it apart.** If your router can, put the machine in a guest network, so that a fault in
  it cannot reach your own computers.
- **Know that it works.** Have a service outside ask `https://mcp.example.org/healthz` every few
  minutes. It needs no token.

## Without containers

A static program and systemd are enough. The repository has a unit,
[`tn-mcp@.service`](../../../examples/hosted/tn-mcp@.service), and
[`examples/hosted/`](../../../examples/hosted/README.md) explains it. Put Caddy or nginx from
your distribution in front, with the settings of the
[Compose guide](DOCKER-COMPOSE.md#https-and-the-public-name).

## Sources and review date

- [K3s: requirements](https://docs.k3s.io/installation/requirements)
- [MicroK8s: getting started](https://canonical.com/microk8s/docs/getting-started)
- [Talos: system requirements](https://docs.siderolabs.com/talos/v1.15/getting-started/system-requirements)
- [Shared address space, RFC 6598](https://www.rfc-editor.org/rfc/rfc6598)

Last reviewed on 2027-01-02.
