# Cloudflare Tunnel

Give a server a public HTTPS address without opening a port. It is for a machine behind a home
router, a shared address or a company firewall. The tunnel is only a way in: your machine still
runs the server.

![The machine at home opens no port. The program cloudflared calls Cloudflare on port 7844 and keeps that connection open. An assistant sends its request over HTTPS to Cloudflare, which sends it back through the same connection to cloudflared, and cloudflared hands it to the server. The server still checks the bearer token.](../../assets/diagrams/hosting-tunnel.svg)

## Contents

- [What it needs and costs](#what-it-needs-and-costs)
- [Create the tunnel](#create-the-tunnel)
- [Run it with Docker Compose](#run-it-with-docker-compose)
- [Run it in Kubernetes](#run-it-in-kubernetes)
- [Run it beside a server without containers](#run-it-beside-a-server-without-containers)
- [Check it](#check-it)
- [Limits you can meet](#limits-you-can-meet)
- [Cloudflare Access in front](#cloudflare-access-in-front)
- [Security](#security)
- [Update, change the token, remove](#update-change-the-token-remove)
- [Sources and review date](#sources-and-review-date)

## What it needs and costs

Tunnel is part of every Cloudflare plan, the free one too. What it asks for is a **domain that
uses Cloudflare's name servers**. Moving a domain there is free and takes from minutes to a day.
Until then you cannot publish a name.

The machine must be allowed to call out on port 7844, over TCP or UDP. Nothing has to come in.

Cloudflare ends HTTPS, so it can read what passes, the tokens too. If that is not acceptable, use
a machine with a public address and Caddy.

## Create the tunnel

In Cloudflare's dashboard:

1. Go to **Networking > Tunnels** and choose **Create Tunnel**. Give it a name, such as `home`.
2. Copy the token it shows, the long text that starts with `ey`. Whoever has it can run this
   tunnel, so treat it like a password.
3. Add a route of the type **Published application**:

   | Field | Value |
   |---|---|
   | Hostname | `mcp.example.org` |
   | Service, with Compose | `http://server:8080` |
   | Service, in Kubernetes | `http://tn-opendata-mcp.tunisia-opendata:80` |
   | Service, without containers | `http://127.0.0.1:8080` |

4. In the route's settings for the connection, set **Keep alive timeout** to 5 seconds. It is 90
   by default, and the server closes an idle connection after 10, so a request could meet a
   closed one and fail with 502.

Leave **HTTP Host Header** empty. The name the client asked for then reaches the server as it
is, which is what the server checks.

Cloudflare makes the DNS record with the route.

## Run it with Docker Compose

Follow [the Compose guide](DOCKER-COMPOSE.md), with two differences. In `.env`:

```sh
MCP_HOST=mcp.example.org
COMPOSE_PROFILES=tunnel
```

and before the start, save the tunnel's token where its container can read it:

```sh
cd examples/deploy/docker
sudo install -d -m 0711 secrets
sudo sh -c 'umask 077; cat > secrets/tunnel_token'     # paste, press Enter, then Ctrl+D
sudo chown 65532:65532 secrets/tunnel_token
sudo docker compose up -d
sudo docker compose logs tunnel                        # "Registered tunnel connection", four times
```

Caddy does not start with this profile, and no port of the machine is open.

## Run it in Kubernetes

The overlay [`tunnel`](../../../examples/deploy/kubernetes/overlays/tunnel/) runs `cloudflared` as
a second pod. It suits every cluster, and needs neither an ingress nor cert-manager:

```sh
kubectl apply -f examples/deploy/kubernetes/base/namespace.yaml
(umask 077; cat > tunnel_token)                        # paste, press Enter, then Ctrl+D
kubectl create secret generic cloudflare-tunnel --from-file=token=tunnel_token -n tunisia-opendata
rm tunnel_token
```

The rest is in the guide of your cluster: [K3s](K3S.md), [MicroK8s](MICROK8S.md),
[Talos](TALOS.md) or [Oracle](ORACLE-OKE.md).

## Run it beside a server without containers

```sh
sudo mkdir -p --mode=0755 /usr/share/keyrings
curl -fsSL https://pkg.cloudflare.com/cloudflare-main.gpg | sudo tee /usr/share/keyrings/cloudflare-main.gpg >/dev/null
echo "deb [signed-by=/usr/share/keyrings/cloudflare-main.gpg] https://pkg.cloudflare.com/cloudflared any main" | sudo tee /etc/apt/sources.list.d/cloudflared.list
sudo apt-get update && sudo apt-get install cloudflared
```

To keep the routes in a file of your own in place of the dashboard, create the tunnel with
`cloudflared tunnel login`, `cloudflared tunnel create home` and
`cloudflared tunnel route dns home mcp.example.org`, and start from
[`config.example.yml`](../../../examples/deploy/cloudflare-tunnel/config.example.yml). Do the
login on your own computer: the file `cert.pem` it leaves can manage every tunnel of the
account, and does not belong on the server. The server needs the tunnel's own JSON file only.

## Check it

From your own computer, in a clone of this repository:

```sh
python3 scripts/check-deployment.py https://mcp.example.org --token-file my-token.txt --hold 150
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

`--hold 150` keeps a stream open for longer than Cloudflare's limit on silence, so it also proves
that the server's pings get through.

## Limits you can meet

| Limit | What it means here |
|---|---|
| 125 seconds without a byte from the server, then error 524 | The server pings every 60 seconds. Do not raise `TN_MCP_PING_INTERVAL_SECS` above 100 |
| Answers are held back unless they are a stream of events or have no stated length | The server's streams are, so they pass at once |
| 100 MB for a request on the free plan | The server takes 4 MiB at most |
| A restart of `cloudflared` cuts open streams | Clients open them again |

**Quick tunnels do not work.** `cloudflared tunnel --url …` gives an address without an account,
and its page says that it does not carry streams of events.

## Cloudflare Access in front

Access puts a login page before an application. An assistant cannot fill in a login page: it gets
a redirect, and says that the server is broken. Leave Access off for this name. The server's own
token is the lock, and it stays on either way.

A client that can send two more headers can pass with a service token of Access. Do not let
Access read its token from `Authorization`: the server needs that header.

## Security

- Use the tunnel **in place of** open ports, not beside them. If the machine also answers on 443,
  the tunnel protects nothing.
- The tunnel's token is in a file that only its container can read. It is not in `.env`, in a
  command line or in Git.
- The server still asks every request for a bearer token and checks the name.

## Update, change the token, remove

**Update.** Change the version of `cloudflare/cloudflared` in `compose.yaml` or `cloudflared.yaml`
and start again. Cloudflare supports a version for one year.

**Change the token.** Refresh it on the tunnel's page, save it as above, and restart the
container. If it leaked, choose to disconnect the connections that exist too, because they stay
up with the old one.

**Remove.** Stop `cloudflared` first, since a tunnel with a live connection cannot be deleted. Then
delete the tunnel, and look in the DNS page of your domain whether the record is gone too.

## Sources and review date

- [Cloudflare Tunnel](https://developers.cloudflare.com/tunnel/)
- [Origin parameters](https://developers.cloudflare.com/tunnel/reference/origin-parameters/)
- [Firewall rules](https://developers.cloudflare.com/tunnel/configuration/#firewall-rules)
- [Quick tunnels](https://developers.cloudflare.com/tunnel/get-started/quick-tunnels/)
- [Error 524](https://developers.cloudflare.com/support/troubleshooting/http-status-codes/cloudflare-5xx-errors/error-524/)

Last reviewed on 2027-01-02. The files were checked and the two `cloudflared` containers were not
started, because that needs a Cloudflare account.
