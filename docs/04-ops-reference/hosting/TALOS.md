# Talos Linux

Give a whole machine to Kubernetes, and never log in to it. Talos is an operating system and not a
program you install on one: it has no shell, no SSH and no packages. Take it if that is what you
want, and not as a first Kubernetes.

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

Talos Linux contains what Kubernetes needs and nothing else. You describe the machine in a file and
send it over the network, with a command called `talosctl`. Its disk is replaced as a whole at
each update. The server comes in through [a tunnel](CLOUDFLARE-TUNNEL.md) here, because Talos has
no ingress of its own.

**What was checked, on 2027-01-02.** The files: accepted by a Kubernetes API server. The image: not run on Talos. Load: not tested. [The table of what was tested](README.md#what-was-tested) compares the guides.

## Who it is for

You know Kubernetes, you have a machine to erase, and you want fewer things on it that can be
attacked or forgotten.

## How it fits together

![You manage the machine from your own computer: talosctl speaks to the machine's own interface on port 50000, and kubectl to the cluster on port 6443. There is no shell and no SSH. In the cluster one pod runs cloudflared, which calls Cloudflare, and one pod runs the server. Requests of assistants come in through Cloudflare, so the machine opens no port to the internet.](../../assets/diagrams/hosting-talos.svg)

## What is free and what is not

Talos is open source. You pay for the machine, its power and its connection. Omni, a paid service
of the makers to manage many machines, is not needed.

## Before you start

- A machine whose disk may be erased. Recommended for one that does everything: 4 cores, 4 GB, and
  100 GB of disk. With this server, 8 GB. x86 processors must be of level x86-64-v2.
- Another computer, to work from, in the same network. Talos supports the Raspberry Pi 4, and not
  the 5.
- A USB stick, or a virtual machine.
- A domain at Cloudflare, for the tunnel.

## Create the account

Only the one at Cloudflare, for [the tunnel](CLOUDFLARE-TUNNEL.md#what-it-needs-and-costs).

## Choose a region

Your machine is where it is.

## Install the tools

On your own computer:

- [`talosctl`](https://docs.siderolabs.com/talos/v1.15/getting-started/talosctl), the same version
  as the system, 1.15.0;
- [`kubectl`](https://kubernetes.io/docs/tasks/tools/).

**The medium.** For a PC, download the image and write it to the stick:

```sh
BASE=https://factory.talos.dev/image/376567988ad370138ad8b2698212367b8edcb69b5fd68c80be1f2ec7d603b4ba
curl -LO "$BASE/v1.15.0/metal-amd64.iso"       # metal-arm64.iso for Arm
lsblk                                          # find the stick, such as /dev/sdb
sudo dd if=metal-amd64.iso of=/dev/THE-STICK bs=4M status=progress conv=fsync
```

`dd` erases what it writes to. Check the name twice. A Raspberry Pi takes
[its own image](https://docs.siderolabs.com/talos/v1.15/platform-specific-installations/single-board-computers/rpi_generic)
on a card.

## Get the image

Talos cannot import an image from a file as K3s does, so use a registry:

```sh
./scripts/build-image.sh --build --only tn-opendata-mcp \
  --image ghcr.io/YOUR-GITHUB-NAME/tunisia-open-data-mcp --version 2027-01-02 --push
```

For an Arm machine add `--arch arm64`. Make the package public.

## Write the configuration

**The machine.** Start it from the stick. It shows its address on the screen and waits. At this
point anyone in your network could configure it, so go on at once:

```sh
export NODE=192.168.1.50                       # the address on the screen
talosctl get disks --insecure --nodes $NODE    # choose the disk to erase

cat > one-node.yaml <<'EOF'
apiVersion: v1alpha1
kind: KubeNodeConfig
taints:
  node-role.kubernetes.io/control-plane:
    $patch: delete
EOF

talosctl gen config home https://$NODE:6443 --install-disk /dev/THE-DISK --config-patch @one-node.yaml
talosctl apply-config --insecure --nodes $NODE --file controlplane.yaml
```

`one-node.yaml` lets ordinary pods run on the only machine there is. The machine installs itself
and starts again, this time from its disk. Take the stick out. Then, **once**:

```sh
export TALOSCONFIG=$PWD/talosconfig
talosctl config endpoints $NODE && talosctl config node $NODE
talosctl bootstrap
talosctl health                                # takes some minutes
talosctl kubeconfig                            # adds the cluster to ~/.kube/config
kubectl get nodes
```

`controlplane.yaml` and `talosconfig` are the keys to the machine. Keep them like passwords, and
out of Git.

**The server.** Open `examples/deploy/kubernetes/overlays/tunnel/kustomization.yaml` and change the three lines marked
`EDIT ME`:

```yaml
      - TN_MCP_ALLOWED_HOSTS=mcp.example.org # your public name
    newName: ghcr.io/YOUR-GITHUB-NAME/tunisia-open-data-mcp
    newTag: the-tag
```

The name goes from there into every part that needs it. Then look at the whole result, without
sending it anywhere:

```sh
kubectl kustomize examples/deploy/kubernetes/overlays/tunnel | less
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

First the Secret of the tunnel, as in
[Cloudflare Tunnel](CLOUDFLARE-TUNNEL.md#run-it-in-kubernetes). Then:

```sh
kubectl apply -k examples/deploy/kubernetes/overlays/tunnel
kubectl -n tunisia-opendata rollout status deployment/tn-opendata-mcp
kubectl -n tunisia-opendata get pods
```

```text
cloudflared-6b9f…       1/1     Running
tn-opendata-mcp-5d8c…   1/1     Running
```

## HTTPS and the public name

Cloudflare ends HTTPS for the name of the tunnel. There is no certificate to look after and no port
to open.

For an ingress on the machine's own ports instead, install Traefik as
[the makers describe](https://docs.siderolabs.com/kubernetes-guides/advanced-guides/deploy-traefik).
That way was not tried with this server.

## Check the deployment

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

The machine has no shell to look into. Its own logs come over the network:

```sh
talosctl dmesg
talosctl logs kubelet
talosctl dashboard
```

## When something goes wrong

| What you see | Cause | What to do |
|---|---|---|
| The pod stays `Pending`, and `describe` speaks of a taint | `one-node.yaml` was not used | `talosctl patch machineconfig --patch @one-node.yaml` |
| `talosctl` says `certificate signed by unknown authority` | the wrong `talosconfig` | `echo $TALOSCONFIG` |
| A volume claim stays `Pending` | Talos has no storage of its own | see [Data and backups](#data-and-backups) |
| `cloudflared` is not ready | no way out on port 7844 | your router's or provider's firewall |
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
kubectl apply -k examples/deploy/kubernetes/overlays/tunnel
kubectl -n tunisia-opendata rollout status deployment/tn-opendata-mcp
```

The new pod is ready before the old one stops, so nobody notices.

**Talos,** and after it **Kubernetes,** which are updated apart:

```sh
talosctl upgrade --talos-version v1.15.1
talosctl upgrade-k8s --to 1.38.1 --dry-run     # then without --dry-run
```

Take no minor version out. The machine restarts for the first, and the server is away for some
minutes.

## Roll back

```sh
kubectl -n tunisia-opendata rollout undo deployment/tn-opendata-mcp
```

Then put the old tag back into the overlay, so that the file and the cluster agree.

For the system: `talosctl rollback` starts the version before.

## Data and backups

```sh
talosctl etcd snapshot cluster.snapshot        # the cluster's state, your tokens included
```

With one machine this is the only copy of the state, so make one after every change. To recover,
see [the makers' page](https://docs.siderolabs.com/talos/v1.15/build-and-extend-talos/cluster-operations-and-maintenance/disaster-recovery).

The server needs no storage. The statistics server does, if you want its catalogue kept: first set
up [local volumes](https://docs.siderolabs.com/kubernetes-guides/csi/local-storage).

## Security

- The namespace enforces the `restricted` rules of Kubernetes: no root, no privileges, no access to
  the machine. The pod needs no exception.
- The pod has no key to the cluster.
- Secrets in a cluster are encoded, not encrypted, unless you turn encryption on. Whoever has
  your kubeconfig can read the tokens, so guard it like one.
- Nothing but the ingress has a port outside.
- There is no SSH, no shell and no password on the machine. Whoever has `talosconfig` controls it.
- Talos accepts a NetworkPolicy and does not enforce it, unless you tell its network part to. Do
  not count on one.

## Size

The pod reserves 256 MiB and may use 2 GiB. Talos and Kubernetes take about 2 GB. 4 GB work, 8 are
comfortable.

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

**More machines:** start them from the same medium and apply `worker.yaml`, which `gen config`
made as well. A control plane that survives a loss needs three.

## Control the cost

Nothing is billed by use.

## Remove everything

```sh
kubectl delete -k examples/deploy/kubernetes/overlays/tunnel     # the server alone
talosctl reset --graceful=false                                  # erases the machine
```

Then remove [the tunnel](CLOUDFLARE-TUNNEL.md#update-change-the-token-remove), and delete
`controlplane.yaml`, `worker.yaml` and `talosconfig`.

## Sources and review date

- [Getting started](https://docs.siderolabs.com/talos/v1.15/getting-started/getting-started)
- [System requirements](https://docs.siderolabs.com/talos/v1.15/getting-started/system-requirements)
- [Supported versions](https://docs.siderolabs.com/talos/v1.15/getting-started/support-matrix)
- [Pod security](https://docs.siderolabs.com/kubernetes-guides/security/pod-security)
- [Network policies](https://docs.siderolabs.com/kubernetes-guides/cni/flannel)

Last reviewed on 2027-01-02. On that day the files were accepted by the API server of a K3s
cluster that enforces the same rules for pods. Talos itself was not run, and no tunnel was
started.
