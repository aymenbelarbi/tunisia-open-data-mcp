# MicroK8s

Run the server in Canonical's small Kubernetes on Ubuntu. It installs as a snap, updates its own
patches, and adds parts with one word each.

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

MicroK8s is Kubernetes as a snap package. Parts such as the ingress are *add-ons* that you turn
on. Since version 1.35 its ingress is Traefik, as in K3s. The files are in
[`examples/deploy/kubernetes/`](../../../examples/deploy/kubernetes/).

**What was checked, on 2027-01-02.** The files: accepted by a Kubernetes API server. The image: not run on MicroK8s. Load: not tested. [The table of what was tested](README.md#what-was-tested) compares the guides.

## Who it is for

You run Ubuntu and want Kubernetes on it. For the server alone, take
[Docker Compose](DOCKER-COMPOSE.md).

## How it fits together

![Inside the cluster Traefik receives HTTPS on port 443 with the certificate that cert-manager got for the public name. It passes the request to the Service, which passes it to the one pod of the server. The pod reads its settings from a ConfigMap and its tokens from a Secret mounted as a folder. Only Traefik can be reached from outside.](../../assets/diagrams/hosting-kubernetes.svg)

## What is free and what is not

MicroK8s, Traefik and cert-manager are open source and free to use. You pay for the machine, its
power and its connection.

## Before you start

- Ubuntu 22.04 or later, x86 or Arm, with 4 GB of memory and 20 GB of disk, which is what
  Canonical recommends. With the statistics server, 8 GB.
- Ports 80 and 443 of the machine free, and reachable from the internet. Otherwise use the
  [tunnel](#https-and-the-public-name).
- A domain name you can change.

## Create the account

None.

## Choose a region

Your machine is where it is. At a hosting company, take a place in Europe.

## Install the tools

Ubuntu has `snapd`. On other systems, install it first.

```sh
sudo snap install microk8s --classic --channel=1.37
sudo usermod -a -G microk8s "$USER"
mkdir -p ~/.kube && chmod 0700 ~/.kube
newgrp microk8s
microk8s status --wait-ready
```

Write the channel. Without it you get an older version.

```sh
microk8s enable dns
microk8s enable rbac
microk8s enable hostpath-storage
microk8s enable ingress
microk8s enable cert-manager
```

Without `rbac`, whoever can sign in to the cluster may do everything in it. Then save yourself
typing:

```sh
sudo snap alias microk8s.kubectl kubectl
kubectl get nodes                              # Ready
```

## Get the image

Without a registry. Build the image on any machine with Docker and the same kind of processor:

```sh
./scripts/build-image.sh --build --only tn-opendata-mcp,tn-ins-mcp
docker save tunisia-open-data-mcp:THE-TAG | microk8s ctr image import -
microk8s ctr images list | grep tunisia
```

MicroK8s has a registry add-on. It has no password and no HTTPS, so leave it off.

## Write the configuration

Open `examples/deploy/kubernetes/overlays/microk8s/kustomization.yaml` and change the three lines marked
`EDIT ME`:

```yaml
      - TN_MCP_ALLOWED_HOSTS=mcp.example.org # your public name
    newName: docker.io/library/tunisia-open-data-mcp
    newTag: the-tag
```

The name goes from there into every part that needs it. Then look at the whole result, without
sending it anywhere:

```sh
kubectl kustomize examples/deploy/kubernetes/overlays/microk8s | less
```

This overlay is that of K3s, with the name of MicroK8s's ingress class, `public`.

| Part | What it does |
|---|---|
| Deployment | keeps one pod of the server running, as user 65532, with a disk it cannot write to |
| `terminationGracePeriodSeconds: 45` | 5 seconds for the ingress to stop sending, and 20 for calls that are running |
| The probes | `/readyz` decides when requests may come, `/healthz` when to start again. Neither asks a portal |
| `requests` and `limits` | 256 MiB are set aside, and 2 GiB is the most it may use |
| Service | a name inside the cluster. Nothing outside can use it |

## Make the tokens

```sh
kubectl apply -f examples/deploy/kubernetes/base/namespace.yaml
(umask 077; printf 'laptop=%s\n' "$(openssl rand -hex 32)" > mcp_tokens)
kubectl create secret generic tn-mcp-auth --from-file=mcp_tokens=./mcp_tokens \
  --namespace tunisia-opendata
cat mcp_tokens
```

The client sends what follows the `=`. Put it into your password manager, and delete the file
`mcp_tokens` when you have set up your clients. Never write a token into a file of the overlay.

To add or withdraw a token later, write the whole list into `mcp_tokens` and replace the Secret.
The server sees the change within about two minutes, without a restart:

```sh
kubectl create secret generic tn-mcp-auth --from-file=mcp_tokens=./mcp_tokens \
  --namespace tunisia-opendata --dry-run=client -o yaml | kubectl apply -f -
```

## Deploy

```sh
kubectl apply -k examples/deploy/kubernetes/overlays/microk8s
kubectl -n tunisia-opendata rollout status deployment/tn-opendata-mcp
kubectl -n tunisia-opendata get pods
```

```text
tn-opendata-mcp-5d8c…   1/1     Running
```

## HTTPS and the public name

cert-manager asks Let's Encrypt for the certificate, which checks the name on port 80. It takes a
minute or two:

```sh
kubectl -n tunisia-opendata get certificate      # READY must become True
```

It is renewed on its own. Until it is ready, Traefik answers with a certificate of its own that
no assistant accepts.

**If nobody can reach your ports,** use the overlay `tunnel` in place of `microk8s` in every
command of this page, after the steps in
[Cloudflare Tunnel](CLOUDFLARE-TUNNEL.md#run-it-in-kubernetes). Leave the add-ons `ingress` and
`cert-manager` off.

## Check the deployment

From your own computer, in a clone of this repository:

```sh
python3 scripts/check-deployment.py https://mcp.example.org --token-file my-token.txt --hold 130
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
kubectl -n tunisia-opendata logs deployment/tn-opendata-mcp -f
kubectl -n tunisia-opendata get events --sort-by=.lastTimestamp
```

The first shows the server, in JSON, with the label of each token and never the token. The second
shows what the cluster did: images fetched, probes failed, pods moved.

## When something goes wrong

| What you see | Cause | What to do |
|---|---|---|
| `Insufficient permissions to access MicroK8s` | your session does not know the new group yet | log out and in |
| `microk8s enable` fails | it fetches the part from the internet | check the connection, then the same command again |
| `no matches for kind "Issuer"` | `cert-manager` is off | turn it on |
| `no matches for kind "ServersTransport"` | `ingress` is off, or older than 1.35 | `microk8s version`, then turn it on |
| `ImagePullBackOff` | the cluster cannot find the image | `kubectl -n tunisia-opendata describe pod` names it. Check the two image lines |
| `ErrImageNeverPull` or `exec format error` | an image for the other architecture | `kubectl get nodes -L kubernetes.io/arch`, and build for that |
| `CreateContainerConfigError` | the Secret is missing | the step [Make the tokens](#make-the-tokens) |
| `CrashLoopBackOff` | the server refuses its settings | the log's last line says which |
| `failed calling webhook "webhook.cert-manager.io"` | cert-manager is still starting | the same command again, a minute later |
| `OOMKilled` | a document needed more than the limit | raise `limits.memory` |
| The certificate stays `False` | the name does not lead here, or port 80 is closed | `kubectl -n tunisia-opendata describe challenge` |

[The table in the overview](README.md#when-something-goes-wrong) covers what all deployments share.

## Update

Import the new image. Change `newTag` in the overlay, and:

```sh
kubectl apply -k examples/deploy/kubernetes/overlays/microk8s
kubectl -n tunisia-opendata rollout status deployment/tn-opendata-mcp
```

The new pod is ready before the old one stops, so nobody notices.

**MicroK8s itself:** small updates come by themselves. For the next version:
`sudo snap refresh microk8s --channel=1.38/stable`, one minor version at a time. Add-ons are not
updated with it: turn each off and on again, at a quiet time.

## Roll back

```sh
kubectl -n tunisia-opendata rollout undo deployment/tn-opendata-mcp
```

Then put the old tag back into the overlay, so that the file and the cluster agree.

For MicroK8s itself: `sudo snap revert microk8s`.

## Data and backups

```sh
microk8s dbctl backup -o ~/microk8s-backup     # the cluster's state, your tokens included
```

Volumes are in `/var/snap/microk8s/common/default-storage` and are not part of it. Only the
statistics server has one, and it can read its catalogue again. With your overlay and the tokens,
a new cluster is ready in minutes, so the backup is a convenience.

## Security

- The namespace enforces the `restricted` rules of Kubernetes: no root, no privileges, no access to
  the machine. The pod needs no exception.
- The pod has no key to the cluster.
- Secrets in a cluster are encoded, not encrypted, unless you turn encryption on. Whoever has
  your kubeconfig can read the tokens, so guard it like one.
- Nothing but the ingress has a port outside.
- Do not forward ports 16443, 10250 or 25000 in your router.

## Size

The pod reserves 256 MiB and may use 2 GiB. 4 GB in the machine are enough for this server, 8 with
the statistics server.

## Scaling

Keep `replicas: 1`. Two pods would ask the portals twice as often, and a client of an earlier
protocol would lose its session when its requests change pod. If you must run more, set
`TN_MCP_LEGACY_SESSIONS=0` in the overlay, and remember that each pod counts its limits alone.

**The statistics server** is a second program. Edit the two lines marked `EDIT ME` in
[`ins/kustomization.yaml`](../../../examples/deploy/kubernetes/ins/kustomization.yaml), its public
name and your consent to ask a portal without HTTPS, and add to your overlay:

```yaml
components:
  - ../../ins
```

Its catalogue is kept on a volume that one pod alone may use.

**More machines.** `microk8s add-node` on the first prints the command for the next one. Add
`--worker` to it for a machine that only runs pods. Imported images are on one machine, so use
[a registry](CONTAINER-IMAGE.md#put-it-into-a-registry) then. With three full nodes the control
plane survives the loss of one. This server still has one copy.

## Control the cost

Nothing is billed by use.

## Remove everything

```sh
kubectl delete -k examples/deploy/kubernetes/overlays/microk8s    # the server alone
sudo snap remove microk8s --purge                                 # everything
```

Without `--purge`, snap keeps a copy of the data for 31 days, your tokens included. Delete the DNS
record and close the ports in your router.

## Sources and review date

- [Getting started](https://canonical.com/microk8s/docs/getting-started)
- [Ingress](https://canonical.com/microk8s/docs/addon-ingress)
- [cert-manager](https://canonical.com/microk8s/docs/addon-cert-manager)
- [Clustering](https://canonical.com/microk8s/docs/clustering)
- [Upgrading](https://canonical.com/microk8s/docs/upgrading)
- [Secrets](https://kubernetes.io/docs/concepts/configuration/secret/)
- [Pod security](https://kubernetes.io/docs/concepts/security/pod-security-standards/)

Last reviewed on 2027-01-02. On that day the files were accepted by the API server of a K3s
cluster, where the same server, Service and ingress ran. MicroK8s itself was not run.
