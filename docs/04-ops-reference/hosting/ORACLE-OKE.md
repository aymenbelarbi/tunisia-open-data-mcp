# Oracle Kubernetes Engine

Run the server in a Kubernetes cluster at Oracle, with a free control plane and one free Arm
worker. Of the managed Kubernetes services compared here, it is the only one where both halves can
be free. It is for learning or for people who want Kubernetes:
[the same machine with Compose](ORACLE-DOCKER.md) serves as well, with less to go wrong.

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

Kubernetes keeps programs running on a group of machines, as described in files. Oracle runs the
part that manages, in a *Basic* cluster, for nothing. Your one *worker* is an A1 machine from the
Always Free allowance. Traefik, the *ingress*, takes requests from a load balancer and ends HTTPS.
The files are in [`examples/deploy/kubernetes/`](../../../examples/deploy/kubernetes/).

**What was checked, on 2027-01-02.** The files: accepted by a Kubernetes API server. The image: not run with this overlay. A deployment at Oracle: **not made**. Load: not tested. [The table of what was tested](README.md#what-was-tested) compares the guides.

## Who it is for

You know what a pod is, or want to find out, and you accept that Oracle can take the worker back.
One worker is not high availability: when it is away, so is the server.

## How it fits together

![Oracle runs the control plane of the Basic cluster at no charge. A load balancer of 10 megabits per second, the free size, passes ports 80 and 443 to Traefik on one A1 worker machine, which is also in the free allowance. Traefik ends HTTPS and passes requests to the one pod of the server. If Oracle takes the idle worker back, nothing is left to serve.](../../assets/diagrams/hosting-oke.svg)

## What is free and what is not

Read on 2027-01-02:

| Part | Price | The trap |
|---|---|---|
| Control plane, Basic | free, without a guarantee in money | the console proposes *Enhanced*, at 0.10 USD an hour, about 74 USD a month. It cannot be changed back |
| Worker, A1 | free up to 2 processors and 12 GB | [the idle rule](ORACLE-DOCKER.md#what-is-free-and-what-is-not) |
| Load balancer | one of 10 Mbps is free | the size made by default is 100 Mbps, about 7 USD a month. Our settings ask for 10 |
| Disk | 200 GB in all | every volume takes at least 50 |
| Data sent out | 10 TB a month | |

**Whether an account that never paid and whose trial is over may make a cluster is not stated** in
Oracle's pages. Try it during the trial, and see whether it lives on.

## Before you start

What [the machine guide](ORACLE-DOCKER.md#before-you-start) asks for, and a registry with the Arm
image that Oracle can read ([how](CONTAINER-IMAGE.md#put-it-into-a-registry)).

## Create the account

As in [the machine guide](ORACLE-DOCKER.md#create-the-account). If a free A1 machine already runs in
the account, the worker shares its allowance.

## Choose a region

The home region, as in [the machine guide](ORACLE-DOCKER.md#choose-a-region). The worker is free only
there.

## Install the tools

On your own computer:

- [`kubectl`](https://kubernetes.io/docs/tasks/tools/), at most one minor version away from the
  cluster's;
- [Helm](https://helm.sh/docs/intro/install/), to install Traefik;
- [Oracle's `oci`](https://docs.oracle.com/en-us/iaas/Content/API/SDKDocs/cliinstall.htm), which
  `kubectl` uses to sign in. Set it up with `oci setup config`.

## Get the image

Build for Arm, push, and make the package public:

```sh
./scripts/build-image.sh --build --arch arm64 --only tn-opendata-mcp \
  --image ghcr.io/YOUR-GITHUB-NAME/tunisia-open-data-mcp --version 2027-01-02 --push
```

Write image names in full, with `ghcr.io/` in front. Oracle's workers refuse short ones.

## Write the configuration

**The cluster.** In the console, open **Kubernetes Clusters (OKE)**, choose **Create cluster** and
**Quick create**:

| Field | Value |
|---|---|
| Kubernetes version | 1.36.6, or the newest that does not end in `.0` |
| Kubernetes API endpoint | Public endpoint |
| Node type | Managed |
| Kubernetes worker nodes | Private workers |
| Node shape | `VM.Standard.A1.Flex`, 2 OCPUs, 12 GB |
| Image | an OKE image for `aarch64`, of the same Kubernetes version |
| Node count | 1 |
| Boot volume | 50 GB |

On the last page, **choose Create a Basic cluster** before you confirm. After 10 to 15 minutes:

```sh
oci ce cluster create-kubeconfig --cluster-id THE-CLUSTER-ID --file ~/.kube/config \
  --region THE-REGION --token-version 2.0.0 --kube-endpoint PUBLIC_ENDPOINT
kubectl get nodes -L kubernetes.io/arch        # one node, Ready, arm64
```

**Traefik and cert-manager:**

```sh
helm repo add traefik https://traefik.github.io/charts && helm repo update
helm upgrade --install traefik traefik/traefik --version 43.4.0 --namespace traefik \
  --create-namespace --values examples/deploy/kubernetes/overlays/oke/traefik-values.yaml
kubectl apply -f https://github.com/cert-manager/cert-manager/releases/download/v1.21.3/cert-manager.yaml
kubectl -n cert-manager rollout status deployment/cert-manager-webhook
kubectl -n traefik get service traefik         # wait for EXTERNAL-IP
```

Point your domain name at the address in `EXTERNAL-IP`.

**The server.** Open `examples/deploy/kubernetes/overlays/oke/kustomization.yaml` and change the three lines marked
`EDIT ME`:

```yaml
      - TN_MCP_ALLOWED_HOSTS=mcp.example.org # your public name
    newName: ghcr.io/YOUR-GITHUB-NAME/tunisia-open-data-mcp
    newTag: the-tag
```

The name goes from there into every part that needs it. Then look at the whole result, without
sending it anywhere:

```sh
kubectl kustomize examples/deploy/kubernetes/overlays/oke | less
```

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
kubectl apply -k examples/deploy/kubernetes/overlays/oke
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
| The cluster is called Enhanced | the last page of the form | delete it now and start again. It is billed by the hour |
| The node pool fails with `Out of host capacity` | no free A1 machine | 1 processor and 6 GB, or another day |
| `EXTERNAL-IP` stays `<pending>` | the one free load balancer is in use, or a network rule | `kubectl -n traefik describe service traefik` |
| `ImagePullBackOff` | the cluster cannot find the image | `kubectl -n tunisia-opendata describe pod` names it. Check the two image lines |
| `ErrImageNeverPull` or `exec format error` | an image for the other architecture | `kubectl get nodes -L kubernetes.io/arch`, and build for that |
| `CreateContainerConfigError` | the Secret is missing | the step [Make the tokens](#make-the-tokens) |
| `CrashLoopBackOff` | the server refuses its settings | the log's last line says which |
| `failed calling webhook "webhook.cert-manager.io"` | cert-manager is still starting | the same command again, a minute later |
| `OOMKilled` | a document needed more than the limit | raise `limits.memory` |
| The certificate stays `False` | the name does not lead here, or port 80 is closed | `kubectl -n tunisia-opendata describe challenge` |

[The table in the overview](README.md#when-something-goes-wrong) covers what all deployments share.

## Update

Push the new image. Change `newTag` in the overlay, and:

```sh
kubectl apply -k examples/deploy/kubernetes/overlays/oke
kubectl -n tunisia-opendata rollout status deployment/tn-opendata-mcp
```

The new pod is ready before the old one stops, so nobody notices.

**Kubernetes itself:** first the cluster, one minor version at a time, then the worker. Basic
clusters do not replace workers on their own. Change the version and the image of the node pool,
delete the old node in the console, and wait for its successor. The server is away meanwhile.

## Roll back

```sh
kubectl -n tunisia-opendata rollout undo deployment/tn-opendata-mcp
```

Then put the old tag back into the overlay, so that the file and the cluster agree.

A cluster's own version cannot go back.

## Data and backups

The server stores nothing. Keep the overlay and the tokens outside the cluster, and a lost worker
costs you only time. The statistics server's volume takes 50 GB of the 200.

## Security

- The namespace enforces the `restricted` rules of Kubernetes: no root, no privileges, no access to
  the machine. The pod needs no exception.
- The pod has no key to the cluster.
- Secrets in a cluster are encoded, not encrypted, unless you turn encryption on. Whoever has
  your kubeconfig can read the tokens, so guard it like one.
- Nothing but the ingress has a port outside.
- The cluster's own address is public, and protected by your Oracle sign-in. You can narrow it to
  your address in the network's rules.
- Turn on two-step sign-in for the account.

## Size

One worker with 2 processors and 12 GB leaves about 1.8 processors and 10 GB for pods, which is
enough for this server, the statistics server and Traefik.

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

Two workers of 1 processor and 6 GB each also fit the allowance. The second one helps only when
Oracle has a free machine to replace a lost one.

## Control the cost

- Look at the cluster's page: the type must be *Basic*.
- The load balancer must show 10 Mbps. Never change it in the console: the next change in
  Kubernetes would undo that.
- While the account is Always Free, nothing can be billed. After an upgrade, set the quotas of
  [the machine guide](ORACLE-DOCKER.md#control-the-cost).

## Remove everything

The order matters. What Kubernetes made at Oracle is removed only while the cluster still exists:

```sh
kubectl delete -k examples/deploy/kubernetes/overlays/oke
helm uninstall traefik --namespace traefik     # this removes the load balancer
kubectl get pvc,service --all-namespaces       # no volume, no LoadBalancer may be left
```

Then in the console: the node pool, the cluster, and last the network that *Quick create* made.
Look under **Load Balancers** and **Block Volumes** for anything left.

**A tunnel instead of a load balancer.** With
[Cloudflare Tunnel](CLOUDFLARE-TUNNEL.md#run-it-in-kubernetes) you need no Traefik, no
cert-manager and no load balancer: use the overlay `tunnel` in every command of this page.

## Sources and review date

- [Basic and Enhanced clusters](https://docs.oracle.com/en-us/iaas/Content/ContEng/Tasks/contengcomparingenhancedwithbasicclusters_topic.htm)
- [Quick create](https://docs.oracle.com/en-us/iaas/Content/ContEng/Tasks/contengcreatingclusterusingoke_topic-Using_the_Console_to_create_a_Quick_Cluster_with_Default_Settings.htm)
- [Arm workers](https://docs.oracle.com/en-us/iaas/Content/ContEng/Tasks/contengrunningarmnodes.htm)
- [Load balancers](https://docs.oracle.com/en-us/iaas/Content/ContEng/Tasks/contengcreatingloadbalancers-subtopic.htm)
- [Price list](https://www.oracle.com/cloud/price-list/)
- [End of ingress-nginx](https://kubernetes.io/blog/2026/01/29/ingress-nginx-statement/), the reason
  Traefik is used here

Last reviewed on 2027-01-02. On that day the files were accepted by the API server of a K3s
cluster of Kubernetes 1.37. No cluster was made at Oracle, and Traefik's chart was not installed
there.
