# Docker Compose on one Linux machine

Run the server on one Linux machine, rented or at home, behind a proxy that gets its own HTTPS
certificate. This is the simplest lasting deployment, and the one the other guides compare with.
It takes about half an hour, most of it waiting for the programs to compile.

## Contents

1. [What this is](#what-this-is)
2. [Who it is for](#who-it-is-for)
3. [How it fits together](#how-it-fits-together)
4. [What is free and what is not](#what-is-free-and-what-is-not)
5. [Before you start](#before-you-start)
6. [Create the account](#create-the-account)
7. [Choose a region](#choose-a-region)
8. [Install the tools](#install-the-tools)
9. [Get the image](#get-the-image)
10. [Write the configuration](#write-the-configuration)
11. [Make the tokens](#make-the-tokens)
12. [Deploy](#deploy)
13. [HTTPS and the public name](#https-and-the-public-name)
14. [Check the deployment](#check-the-deployment)
15. [Ask a real question](#ask-a-real-question)
16. [Read the logs](#read-the-logs)
17. [When something goes wrong](#when-something-goes-wrong)
18. [Update](#update)
19. [Roll back](#roll-back)
20. [Data and backups](#data-and-backups)
21. [Security](#security)
22. [Size](#size)
23. [Scaling](#scaling)
24. [Control the cost](#control-the-cost)
25. [Remove everything](#remove-everything)
26. [Sources and review date](#sources-and-review-date)

## What this is

Docker runs a program in a container: its own files, its own user, and only the network you give
it. Compose reads one file that describes several containers and starts them together. Here they
are the server, and Caddy, a web server that ends HTTPS. Everything is in
[`examples/deploy/docker/`](../../../examples/deploy/docker/).

**What was checked, on 2027-01-02.** The files: checked. The image: run here on amd64, behind Caddy and behind nginx, with HTTPS. Load: not tested. [The table of what was tested](README.md#what-was-tested) compares the guides.

## Who it is for

You have, or can rent, a Linux machine that stays on, and you can work in a terminal. If nobody
can reach the machine from outside, as in most homes, read [self-hosting](SELF-HOSTING.md) first
and use [the tunnel](CLOUDFLARE-TUNNEL.md) in place of Caddy.

## How it fits together

![On one Linux machine three containers share a private network. Caddy alone has open ports, 80 and 443, and ends HTTPS. It passes requests to the server on port 8080, which no one outside can reach. The server reads its tokens from a file and the portals over the internet. The statistics server is optional and keeps its catalogue on a volume.](../../assets/diagrams/hosting-compose.svg)

Caddy is the only container with open ports. The server has none, so nobody can go round the
proxy.

## What is free and what is not

Docker Engine, Compose, Caddy and this server are free software. You pay for the machine, its
power and its connection. Docker Desktop, for Windows and macOS, has its own licence and is not
used here.

## Before you start

- A machine with a 64-bit Linux, x86 or ARM. 2 processors, 4 GB of memory and 32 GB of disk are
  a comfortable start. The server takes 2 GB of it at most.
- A public address, and ports 80 and 443 reachable from the internet.
- A domain name you can change. This guide writes `mcp.example.org`: put your own name wherever
  it stands.
- A second computer with Python 3, to check the result from outside.

## Create the account

None, except with the company you rent the machine from, if you rent one, and with the registrar
of your domain.

At the registrar, point the name at the machine: an `A` record with its IPv4 address, and an
`AAAA` record only if it also has an IPv6 address that works. Check it:

```sh
getent hosts mcp.example.org     # must print the machine's address
```

## Choose a region

Any. The server is small, and most of the wait in an answer is the portals'. Some catalogues
answer only computers in Tunisia, whatever the region
([the ways round it](../DEPLOYMENT.md#from-outside-tunisia)).

## Install the tools

Docker Engine with the Compose plugin, from Docker's own packages. On Ubuntu:

```sh
sudo apt update
sudo apt install ca-certificates curl git
sudo install -m 0755 -d /etc/apt/keyrings
sudo curl -fsSL https://download.docker.com/linux/ubuntu/gpg -o /etc/apt/keyrings/docker.asc
sudo chmod a+r /etc/apt/keyrings/docker.asc
sudo tee /etc/apt/sources.list.d/docker.sources <<EOF
Types: deb
URIs: https://download.docker.com/linux/ubuntu
Suites: $(. /etc/os-release && echo "${UBUNTU_CODENAME:-$VERSION_CODENAME}")
Components: stable
Architectures: $(dpkg --print-architecture)
Signed-By: /etc/apt/keyrings/docker.asc
EOF
sudo apt update
sudo apt install docker-ce docker-ce-cli containerd.io docker-buildx-plugin docker-compose-plugin
sudo docker run --rm hello-world
```

On Debian, write `debian` for `ubuntu` in both addresses and `$VERSION_CODENAME` in `Suites`.
For other systems, see [Docker's own page](https://docs.docker.com/engine/install/).

The commands below start with `sudo`, because whoever may talk to Docker is as powerful as root.
Adding yourself to the group `docker` saves the word and gives that power to your account.

## Get the image

No image of this project has been published, so build it on the machine. That also proves what is
in it. Rust compiles the programs, and the script packs them:

```sh
git clone https://github.com/aymenbelarbi/tunisia-open-data-mcp.git
cd tunisia-open-data-mcp
sudo apt install build-essential musl-tools
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh
. "$HOME/.cargo/env"
DOCKER="sudo docker" ./scripts/build-image.sh --build
```

The last line names the image, such as `tunisia-open-data-mcp:01b3e33`. Compiling needs about
4 GB of memory and 10 GB of disk. On a small machine, build on a larger one and carry the image
over ([how](CONTAINER-IMAGE.md#carry-an-image-to-another-machine)).

## Write the configuration

```sh
cd examples/deploy/docker
cp .env.example .env
nano .env
```

Two lines need you: `MCP_IMAGE`, the name from the step before, and `MCP_HOST`, your public
name without `https://`. Then let Compose read it all back:

```sh
sudo docker compose config --quiet && echo fine
```

| Setting in `.env` | Meaning |
|---|---|
| `MCP_IMAGE` | the image to run |
| `MCP_HOST` | the public name. Caddy gets a certificate for it, and the server answers to it alone |
| `COMPOSE_PROFILES` | what starts beside the server: `caddy`, or `tunnel`, and `ins` if you want the second server |
| `MCP_MEMORY` | the most memory each server may use |
| `INS_HOST`, `INS_REFUSE_PLAINTEXT` | for the statistics server only, [below](#scaling) |

The server's own settings are in `compose.yaml`, and
[DEPLOYMENT.md](../DEPLOYMENT.md#settings) explains each.

## Make the tokens

One token for each person or program, so that you can withdraw one without touching the others:

```sh
sudo ./token.sh add laptop
```

It prints the token once. Keep it in a password manager. The file `secrets/mcp_tokens` holds it
for the server: it belongs to user 65532, the user in the container, and Git ignores the folder.

```sh
sudo ./token.sh list             # the labels, never a token
sudo ./token.sh remove laptop    # refused within seconds, without a restart
```

Compose mounts the file as it is, and ignores an owner or a mode written in `compose.yaml`. That
is why the script sets both on the file itself.

## Deploy

```sh
sudo docker compose up -d
sudo docker compose ps
```

Both containers must say `Up`. If one says `Restarting`, go to [the logs](#read-the-logs).

## HTTPS and the public name

Caddy does it on its own. At the first start it asks Let's Encrypt for a certificate, which checks
that the name leads to this machine on port 80 or 443. It renews it well before it ends.

If the machine or its provider has a firewall, allow TCP 80 and 443, and UDP 443 for HTTP/3.
Ports that Docker publishes go round `ufw`, so a rule there neither opens nor closes them.

**nginx instead.** If nginx already runs on the machine, set `COMPOSE_PROFILES=` to nothing and
use [`nginx.conf.example`](../../../examples/deploy/docker/nginx.conf.example), which says what
to change. Three of its lines matter for any other proxy too:

| Line | Without it |
|---|---|
| `proxy_set_header Host $host;` | the server sees the name of the upstream, and answers 403 |
| `proxy_buffering off;` | events arrive in lumps, or when the stream ends |
| `keepalive_timeout 5s;` in the upstream | now and then a 502, because the server closes an idle connection after 10 seconds |

Apache needs `ProxyPreserveHost On`. Traefik passes the name on by itself.

## Check the deployment

From your own computer, in a clone of this repository:

```sh
python3 scripts/check-deployment.py https://mcp.example.org --token-file my-token.txt
```

Every line starts with `ok`, and the last one says so:

```text
ok    GET /healthz without a token: 200 in 0.01 s
ok    no token is refused: 401
ok    another name in Host gets no answer: 403
ok    tools/list: 20 tools
…
Everything asked for works.
```

`my-token.txt` holds the token that `token.sh` printed. Add `--hold 130` to keep a stream open
for over two minutes, which finds a proxy that cuts silent connections.

## Ask a real question

Give the address and the token to an assistant. In Claude Code:

```sh
claude mcp add --transport http --scope user tn-opendata https://mcp.example.org/mcp \
  --header "Authorization: Bearer $TOKEN"
```

Other assistants take the same two values in their own settings
([examples](../../../examples/README.md)). Then ask: *Which datasets on rainfall does Tunisia
publish? Read one and show me its first rows.* The answer names the catalogue and the file it
read. To read an Excel and a PDF file without an assistant, add `--document` to the command of
the step before: that is the part that needs memory.

## Read the logs

```sh
sudo docker compose logs -f server     # follow it. Ctrl+C stops looking, not the server
sudo docker compose logs --since 1h caddy
```

Each line of the server is JSON. `remote mode listening` at the start says where it listens, and
`request` events carry the label of the token, never the token. Caddy writes `REDACTED` in its
place. Docker keeps the last 100 MB of each container.
[What the servers log](../OBSERVABILITY.md) has the rest.

## When something goes wrong

| What you see | Cause | What to do |
|---|---|---|
| `set MCP_IMAGE in .env` | the line is empty | put the name that the build printed |
| `server` restarts, and the log speaks of the token file | no token yet, or you wrote the file by hand | `sudo ./token.sh add laptop` |
| Caddy logs `challenge failed` | the name leads elsewhere, or port 80 is closed | `getent hosts` on the name, then the firewall |
| `port is already allocated` | another web server has 80 or 443 | stop it, or use it as the proxy, as above |
| a changed token is not seen | the file was replaced instead of changed, and the container still has the old one | `sudo docker compose up -d --force-recreate server`. `token.sh` changes it in place |

[The table in the overview](README.md#when-something-goes-wrong) covers what all deployments share.

## Update

```sh
cd ~/tunisia-open-data-mcp
git pull
DOCKER="sudo docker" ./scripts/build-image.sh --build
nano examples/deploy/docker/.env                # the new name in MCP_IMAGE, and keep the old one
cd examples/deploy/docker && sudo docker compose up -d
```

Calls that are running get 20 seconds to finish. For a second or two nobody answers, and Caddy
says 503. Read [the changelog](../../../CHANGELOG.md) first. To update Caddy, change its version
in `compose.yaml` and run the last line.

## Roll back

Put the old image name back into `.env` and run `sudo docker compose up -d`. The server keeps
nothing that an older version could not read. Keep the last image until the new one has run for
some days; `sudo docker image ls` shows them, and `sudo docker image rm NAME` frees the space.

## Data and backups

| What | Where | If you lose it |
|---|---|---|
| The tokens | `secrets/mcp_tokens` | every client needs a new one. Back it up like a password |
| The settings | `.env` | write it again |
| Certificates | volume `caddy-data` | Caddy asks for new ones. Let's Encrypt allows only a few a week for one name |
| The statistics catalogue | volume `ins-cache` | the server reads it again from the portal |

```sh
sudo sh -c 'umask 077; tar -czf /root/tn-mcp-backup.tar.gz .env secrets'
```

Copy it off the machine: a backup on the same disk goes with it. To restore, unpack it in the
same folder with `sudo tar -xzf`, which keeps the owner of the token
file, and start. Updates never touch a volume. Only `docker compose down -v` deletes them.

## Security

- The container runs as user 65532, without root's rights, with a disk it cannot write to. It has
  no shell.
- `docker compose down` and a new start must never need `privileged`, the host's network or root.
  If a guide elsewhere tells you to add one, something else is wrong.
- Only Caddy's ports are published. Do not add `ports:` to the server: whoever reached it there
  would send tokens without HTTPS.
- Keep the system updated: `sudo apt install unattended-upgrades`.
- Allow SSH with keys only.
- Want to limit each address, before the token is checked? Caddy has no such limit built in, and
  the nginx example has one. The server limits each token.

## Size

At rest the server takes about 10 MB. What needs memory is documents: each one that is read has a
process of its own, which may grow to 512 MiB, and two can run at once. The 2 GB in `.env` leave
room for both. Real files measured so far stayed
[under 270 MiB](../../05-architecture/parser-worker.md). With less than 1 GB, expect large files
to fail or the container to be stopped.

One processor is enough for a few people. The limit you meet first is the portals' own: 5
requests a second to most, 2 to the statistics portal.

## Scaling

Do not run two copies of the same server behind one name. Each has its own limits towards the
portals, so two would ask twice as often, and a client of an earlier protocol loses its session
when its requests change copy.

**A second program** is a different thing. To add the statistics server, give it its own name,
point that name at the machine, and in `.env`:

```sh
COMPOSE_PROFILES=caddy,ins
INS_HOST=ins.example.org
INS_REFUSE_PLAINTEXT=0
```

The last line is your consent that questions travel to the statistics portal without encryption,
since it has no HTTPS. Remove the `#` from the second block of `conf/Caddyfile`, put the name in,
and run `sudo docker compose up -d --force-recreate caddy`. Its catalogue is kept on the volume
`ins-cache`, which one server alone may use.

## Control the cost

Nothing here is billed by use. If you rent the machine, look at two things: whether its price
includes traffic, and whether it is billed while switched off.

## Remove everything

```sh
cd ~/tunisia-open-data-mcp/examples/deploy/docker
sudo docker compose down -v        # the containers, the network and the volumes
sudo docker image ls               # then: sudo docker image rm NAME
sudo rm -r ~/tunisia-open-data-mcp # the files, the tokens among them
```

Delete the DNS record. A name that still points at an address you gave back belongs to whoever
gets the address next.

## Sources and review date

- [Install Docker Engine on Ubuntu](https://docs.docker.com/engine/install/ubuntu/)
- [Compose in production](https://docs.docker.com/compose/how-tos/production/)
- [Secrets in Compose](https://docs.docker.com/compose/how-tos/use-secrets/)
- [Caddy: reverse proxy](https://caddyserver.com/docs/caddyfile/directives/reverse_proxy)
- [nginx: proxy module](https://nginx.org/en/docs/http/ngx_http_proxy_module.html)

Last reviewed on 2027-01-02. Run on that day with Docker Engine 29.10.1, Compose 5.8.1, Caddy
2.11.9 and nginx 1.24, on amd64. [What was tested](README.md#what-was-tested).
