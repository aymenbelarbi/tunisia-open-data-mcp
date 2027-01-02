# Hosting

Where to run a server that several people or a hosted assistant can use, what each place costs,
and which guide leads you from nothing to a working address. If only you use the server, on your
own computer, you need none of this: see [local stdio](../DEPLOYMENT.md#local-stdio).

![A decision tree of three questions. If you already run Kubernetes, use an overlay: K3s, MicroK8s, Oracle Kubernetes Engine or Talos. If not, and you have a computer that stays on, use Docker Compose on it, often with a tunnel. If you have none and the server must answer at once, day and night, use Docker Compose on Oracle's free A1 machine, which comes with conditions. If it may take a moment to wake up, use Google Cloud Run or AWS Lambda, which are billed by use past an allowance.](../../assets/diagrams/hosting-choose.svg)

## Contents

- [Which guide](#which-guide)
- [What is free, exactly](#what-is-free-exactly)
- [What every deployment needs](#what-every-deployment-needs)
- [What was tested](#what-was-tested)
- [When something goes wrong](#when-something-goes-wrong)
- [Free Kubernetes that is not a free cluster](#free-kubernetes-that-is-not-a-free-cluster)
- [Places that do not fit](#places-that-do-not-fit)

## Which guide

Every guide starts from a machine or an account you do not have yet and ends with a question
answered over HTTPS.

| Guide | For | What limits it |
|---|---|---|
| [Docker Compose](DOCKER-COMPOSE.md) | One Linux machine, rented or your own. Start here if you are not sure | You keep the machine running |
| [Oracle A1 with Docker Compose](ORACLE-DOCKER.md) | A rented machine for no money | Oracle may take an idle machine back, and may have none to give |
| [Google Cloud Run](GOOGLE-CLOUD-RUN.md) | A server that starts on demand | Billed past an allowance. Data sent out is billed from the first byte |
| [AWS Lambda](AWS-LAMBDA.md) | The same, at Amazon | Each copy serves one request at a time. No sessions |
| [Modal](MODAL.md) | A trial, paid from monthly credits | Not proven at Modal yet. The first request after a quiet minute gets 503 |
| [Render Free](RENDER.md) | A trial of a few hours | Sleeps after 15 minutes. 512 MB of memory |
| [Oracle Kubernetes Engine](ORACLE-OKE.md) | Learning Kubernetes in a cloud | The same as Oracle A1, and more parts to look after |
| [K3s](K3S.md) | Kubernetes on one machine of yours | You manage the cluster |
| [MicroK8s](MICROK8S.md) | The same, on Ubuntu | You manage the cluster |
| [Talos Linux](TALOS.md) | A machine that does nothing but Kubernetes | No shell, its own way of working |

Two more pages serve them all: [the container image](CONTAINER-IMAGE.md), and
[Cloudflare Tunnel](CLOUDFLARE-TUNNEL.md) for a machine that nothing can reach from outside. A
tunnel is a way in. It runs nothing. For hardware, routers and home connections, read
[self-hosting](SELF-HOSTING.md) first.

One server is enough for most people: `tn-opendata-mcp` reads the national, agriculture,
transport and culture catalogues and the datasets on Tunisia of the Humanitarian Data Exchange.
[The README](../../../README.md#which-program-to-install) says what the other programs add.

## What is free, exactly

Read on 2027-01-02. Providers change prices and allowances, so check the page each guide links
before you rely on a figure.

| Option | Kind of free | Card needed | Can it bill you? |
|---|---|---|---|
| Docker Compose, K3s, MicroK8s, Talos on your own machine | Free software. You pay for the machine, the power and the connection | no | no |
| Oracle A1, and OKE Basic with A1 workers | Resources that stay free: 2 processors and 12 GB for an Always Free account | yes, for sign-up | Not while the account is Always Free. After an upgrade, yes |
| Google Cloud Run | A monthly allowance: 180,000 vCPU-seconds, 360,000 GiB-seconds, 2 million requests | yes | Yes. A spend cap can stop the service, with a delay |
| AWS Lambda | A monthly allowance: 400,000 GB-seconds, 1 million requests | yes | Yes on a paid plan. A Free-plan account closes after six months |
| Modal Starter | 30 USD of computing credits a month | yes, and no prepaid card | Yes, up to the budget you set |
| Render Free | A free service: 750 hours and 5 GB of traffic a month | no | Not without a payment method: it is suspended instead |
| Cloudflare Tunnel | Included in every plan. The domain must be at Cloudflare | no | no |

None of the providers with an allowance promises a bill of zero. Each guide says which limit to
set, and what it does not stop.

## What every deployment needs

These four settings decide whether anything works. Each guide sets them for you, and
[DEPLOYMENT.md](../DEPLOYMENT.md#remote-mode) has the full list with the reasons.

| Setting | Why |
|---|---|
| `TN_MCP_TRANSPORT=http` | Without it, or with a spelling mistake in it, the program speaks over stdin and opens no port. It then looks like a network fault |
| `TN_MCP_BIND` | `127.0.0.1:8080` unless you change it. A container needs `0.0.0.0:8080` |
| `TN_MCP_ALLOWED_HOSTS` | The name clients use. Any other name gets 403, also from you |
| `TN_MCP_TOKEN_FILE` or `TN_MCP_TOKEN` | Who may ask. One of the two, never both, and there is no open mode. Make a token with `openssl rand -hex 32` |

The image already holds the first two.

The server speaks Streamable HTTP at `/mcp`: `POST` for requests, `GET` for a stream of events,
`DELETE` to end a session. It does not speak the older HTTP+SSE. `/healthz` and `/readyz` answer
without a token and say nothing about the portals.

Two things hold everywhere:

- **HTTPS ends in front of the server.** Keep the last stretch, which carries the tokens, on one
  machine or a private network.
- **The statistics and culture portals have no HTTPS.** A shared server refuses to ask them, so
  that nobody's questions cross the internet in the clear without you knowing. To allow it, set
  `TN_REFUSE_PLAINTEXT=0` yourself ([why](../DEPLOYMENT.md#plaintext-portals)). None of the
  files here does it for you.

Some catalogues answer only computers in Tunisia. A server abroad says so in its answer.
[From outside Tunisia](../DEPLOYMENT.md#from-outside-tunisia) has the ways round it.

## What was tested

No account was opened at any provider for this work, so **no guide for a provider has been
followed to the end on the provider's own machines.** What was done instead, on 2027-01-02 with
the programs of version 1.9.0:

| Guide | Files checked | Run with the real image | Deployed at the provider |
|---|---|---|---|
| The container image | built for both architectures | `scripts/test-image.py` passes on amd64, and on arm64 under emulation | does not apply |
| Docker Compose | `docker compose config`, for every profile | yes, behind Caddy and behind nginx, with HTTPS | does not apply |
| K3s | applied to a K3s 1.37.4 cluster | yes, with HTTPS through Traefik, a new token, an update and a rollback | does not apply |
| MicroK8s | accepted by the K3s cluster's API server | no | does not apply |
| Talos | the tunnel overlay, in the same way | no | does not apply |
| Oracle Kubernetes Engine | the overlay, in the same way | no | no |
| Oracle A1 | the Compose files above | the arm64 image under emulation | no |
| AWS Lambda | `sam validate --lint` | yes, with the adapter in Amazon's own emulator, which does not stream | no |
| Google Cloud Run | read against the reference | yes, with the settings of `service.yaml` | no |
| Modal | options checked against the `modal` 1.7.1 command | yes, with the settings of `deploy.sh` | no |
| Render | read against the reference | yes, with the settings of `render.yaml` in 512 MB | no |
| Cloudflare Tunnel | the Compose and Kubernetes files above | no: it needs an account | no |

Each run asked for the probes, a missing, a wrong and a right token, a wrong name, the tool list,
a tool call, and both the current protocol and that of 2025-11-25. Where sessions are on, a
stream was held open for 130 seconds. The container alone was
[measured under 16 clients](CONTAINER-IMAGE.md#measure-it-under-several-clients), on one machine.
No load test was made at a provider or on a cluster.

Real clients were connected to the container too, without a proxy between them: the official
TypeScript SDK 1.32.3, the official Python SDK 2.4.1 in both protocols, and Claude Code 2.1.358
with the command the guides give. The two SDKs listed the 20 tools and called one. Claude Code was
only asked to connect.

The same check works against your own deployment, and is the last step of every guide:

```sh
python3 scripts/check-deployment.py https://mcp.example.org --token-file my-token.txt
```

## When something goes wrong

Ask `/healthz`, then `/mcp` without a token, then with one. The first wrong answer names the part.

| What you see | Likely cause | What to do |
|---|---|---|
| Connection refused, or the port is closed | The program runs over stdio, or listens on loopback | Look at the log. `remote mode listening` names the address. If the line is missing, check the spelling of `TN_MCP_TRANSPORT` |
| `/healthz` answers and `/mcp` gives 403 | The name in the request is not in `TN_MCP_ALLOWED_HOSTS`, or the proxy changes `Host` | Put the public name there, without `https://`. In nginx, `proxy_set_header Host $host;` |
| 403 also for `/healthz` | The provider refuses, before the server | Look at the provider's own access setting |
| 403 only from a web page | The browser sends `Origin` | [Browser origins](../DEPLOYMENT.md#browser-origins) |
| 401 | No token, a wrong one, or one with its label in front | Send what follows the `=` in the file. Check that nothing in front takes the `Authorization` header for itself |
| 429 | This token asks too often | Wait as long as `Retry-After` says. [Rate limits](../DEPLOYMENT.md#rate-limits) |
| The server stops at once and the log speaks of a token | None was given, or it is shorter than 32 characters, or both token settings are set | Set one of the two |
| `token file not reloaded`, or the file is refused | It can be written by others, or belongs to another user | [The token file is checked](../DEPLOYMENT.md#the-token-file-is-checked) |
| A stream ends after a minute or two | The proxy cuts silent connections, or holds answers back | Allow more than 60 seconds of silence: the server sends a ping every 60. Turn buffering off |
| Now and then 502 | The proxy reuses a connection that the server closed after 10 idle seconds | Let the proxy close idle connections after 5 |
| A PDF or an old Excel file fails with `budget_exceeded` | It needs more than 512 MiB or 28 seconds | Nothing is wrong with the deployment. Ask for fewer pages |
| The container is killed while it reads a document | The container's own limit is too low | Give it 2 GB |
| `continuing in memory` in the log of the statistics server | The cache folder belongs to another user, can be written by others, or is used by a second server | One folder for each server, owned by user 65532 |
| A client loses its session | Requests reach different copies, or the copy was removed | `TN_MCP_LEGACY_SESSIONS=0`, or one copy only |
| Kubernetes restarts the pod again and again | The probe asks the wrong port, or the memory limit is too low | `kubectl describe pod` names the reason |
| The first answer takes a minute, or is 503 | The provider woke the server up | Ask again. On Modal, `ALWAYS_ON=1` |
| 504 after a fixed time | The provider's limit on one request | Raise it. In Cloud Run it is `timeoutSeconds` |
| Everything works, and a catalogue does not answer | The catalogue, or its border | [Known limitations](../KNOWN-LIMITATIONS.md) |

## Free Kubernetes that is not a free cluster

A cluster has a control plane, which manages, and workers, which run your programs. Several
providers give away the first and bill the second, so nothing runs for free. Read on 2027-01-02:

| Service | The control plane | The workers |
|---|---|---|
| Oracle Kubernetes Engine, Basic | free | free, when they are A1 machines within the allowance |
| Amazon EKS | 0.10 USD an hour, about 73 USD a month | billed |
| Google GKE | 0.10 USD an hour. A monthly credit of 74.40 USD covers one zonal or Autopilot cluster | billed |
| Azure AKS, Free tier | free | billed |
| DigitalOcean Kubernetes | free | billed |
| IONOS Managed Kubernetes | free | billed |

## Places that do not fit

- **Cloudflare Workers.** A Worker runs JavaScript or WebAssembly within 128 MB, with 10 ms of
  processor time a request on the free plan. This server is a native Linux program. Cloudflare
  Containers would run it, and need the paid Workers plan, from 5 USD a month.
- **AWS Lambda MicroVMs.** A separate product with its own meter. The free allowance of Lambda
  does not cover it.
