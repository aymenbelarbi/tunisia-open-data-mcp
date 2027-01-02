# K3s

Run the server in a small Kubernetes on one Linux machine. K3s installs with one command and
brings an ingress and storage with it. Of the Kubernetes guides here, this is the one that was
followed on a real cluster.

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

K3s is Kubernetes in one program, made for small machines. It includes Traefik, which takes
requests on ports 80 and 443, and keeps volumes on the machine's own disk. The files are in
[`examples/deploy/kubernetes/`](../../../examples/deploy/kubernetes/).

**What was checked, on 2027-01-02.** The files: checked. The image: run here on a K3s cluster, with HTTPS. Load: not tested. [The table of what was tested](README.md#what-was-tested) compares the guides.

## Who it is for

You have a machine and want Kubernetes on it. If you only want the server, take
[Docker Compose](DOCKER-COMPOSE.md).

## How it fits together

![Inside the cluster Traefik receives HTTPS on port 443 with the certificate that cert-manager got for the public name. It passes the request to the Service, which passes it to the one pod of the server. The pod reads its settings from a ConfigMap and its tokens from a Secret mounted as a folder. Only Traefik can be reached from outside.](../../assets/diagrams/hosting-kubernetes.svg)

## What is free and what is not

K3s, Traefik and cert-manager are free software. You pay for the machine, its power and its
connection.

## Before you start

- A 64-bit Linux machine, x86 or Arm. K3s itself asks for 2 cores and 2 GB. With this server, plan
  for 4 GB. An SSD, not an SD card.
- A name for the machine that no other node has: `hostnamectl set-hostname mcp-1`.
- Ports 80 and 443 reachable from the internet. Otherwise use the
  [tunnel](#https-and-the-public-name).
- A domain name you can change.

[Self-hosting](SELF-HOSTING.md) says how to find out whether you can be reached.

## Create the account

None.

## Choose a region

Your machine is where it is. At a hosting company, take a place in Europe.

## Install the tools

```sh
curl -sfL https://get.k3s.io | INSTALL_K3S_VERSION=v1.37.4+k3s1 sh -
sudo k3s kubectl get nodes                     # Ready, after about half a minute
```

To use `kubectl` as yourself:

```sh
mkdir -p ~/.kube
sudo install -m 600 -o "$USER" /etc/rancher/k3s/k3s.yaml ~/.kube/config
export KUBECONFIG=~/.kube/config               # add this line to ~/.profile
kubectl get nodes
```

**cert-manager,** which gets certificates:

```sh
kubectl apply -f https://github.com/cert-manager/cert-manager/releases/download/v1.21.3/cert-manager.yaml
kubectl -n cert-manager rollout status deployment/cert-manager-webhook
```

On a Raspberry Pi, first add `cgroup_memory=1 cgroup_enable=memory` to the end of the line in
`/boot/firmware/cmdline.txt` and restart. K3s advises turning `ufw` off. If you keep it:

```sh
sudo ufw allow 80,443/tcp
sudo ufw allow from 10.42.0.0/16
sudo ufw allow from 10.43.0.0/16
```

## Get the image

Without a registry. Build the image on any machine with Docker and the same kind of processor, and
give it to K3s:

```sh
./scripts/build-image.sh --build --only tn-opendata-mcp,tn-ins-mcp
docker save tunisia-open-data-mcp:THE-TAG | sudo k3s ctr images import -
sudo k3s ctr images list | grep tunisia
```

From another machine, put `ssh you@mcp-1` in front of `sudo`. With more than one node, use
[a registry](CONTAINER-IMAGE.md#put-it-into-a-registry) instead.

## Write the configuration

Open `examples/deploy/kubernetes/overlays/k3s/kustomization.yaml` and change the three lines marked
`EDIT ME`:

```yaml
      - TN_MCP_ALLOWED_HOSTS=mcp.example.org # your public name
    newName: docker.io/library/tunisia-open-data-mcp
    newTag: the-tag
```

The name goes from there into every part that needs it. Then look at the whole result, without
sending it anywhere:

```sh
kubectl kustomize examples/deploy/kubernetes/overlays/k3s | less
```

`docker.io/library/` is how K3s files an image that came without a registry. It is not fetched
from there.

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
kubectl apply -k examples/deploy/kubernetes/overlays/k3s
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

**If nobody can reach your ports,** use the overlay `tunnel` in place of `k3s` in every command of
this page, after the steps in [Cloudflare Tunnel](CLOUDFLARE-TUNNEL.md#run-it-in-kubernetes). You
then need no cert-manager. To close ports 80 and 443 of the machine too, save this as
`/var/lib/rancher/k3s/server/manifests/traefik-config.yaml`:

```yaml
apiVersion: helm.cattle.io/v1
kind: HelmChartConfig
metadata:
  name: traefik
  namespace: kube-system
spec:
  valuesContent: |-
    service:
      spec:
        type: ClusterIP
```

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

With an unknown name, Traefik itself answers 404 before the server could say 403. The check counts
both as right.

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
| K3s does not start | `sudo journalctl -u k3s -n 50` | often a second node with the same name, or missing memory control on a Raspberry Pi |
| `no matches for kind "Issuer"` | cert-manager is not installed yet | the step [Install the tools](#install-the-tools) |
| 502 now and then | Traefik reuses a connection the server has closed | the overlay sets 5 seconds for it. Look at it with `kubectl -n tunisia-opendata get serverstransport` |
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
kubectl apply -k examples/deploy/kubernetes/overlays/k3s
kubectl -n tunisia-opendata rollout status deployment/tn-opendata-mcp
```

The new pod is ready before the old one stops, so nobody notices.

**K3s itself:** run the installation command again with the new version, one minor version at a
time. Running pods go on meanwhile.

## Roll back

```sh
kubectl -n tunisia-opendata rollout undo deployment/tn-opendata-mcp
```

Then put the old tag back into the overlay, so that the file and the cluster agree.

## Data and backups

K3s keeps its state in a small database. Stop it for a clean copy, which does not stop the pods:

```sh
sudo systemctl stop k3s
sudo sh -c 'umask 077; tar -czf /root/k3s-backup.tar.gz -C /var/lib/rancher/k3s/server db token'
sudo systemctl start k3s
```

The copy contains your tokens. In most cases you need none of it: with your overlay and the tokens
a new cluster is ready in minutes. Volumes are in `/var/lib/rancher/k3s/storage`. Only the
statistics server has one, and it can read its catalogue again.

## Security

- The namespace enforces the `restricted` rules of Kubernetes: no root, no privileges, no access to
  the machine. The pod needs no exception.
- The pod has no key to the cluster.
- Secrets in a cluster are encoded, not encrypted, unless you turn encryption on. Whoever has
  your kubeconfig can read the tokens, so guard it like one.
- Nothing but the ingress has a port outside.
- To encrypt Secrets on the disk, install with `INSTALL_K3S_EXEC=--secrets-encryption`.
- Port 6443 manages the cluster. Do not forward it in your router.

## Size

The pod reserves 256 MiB and may use 2 GiB. K3s and Traefik take about 1 GB. So 4 GB are
comfortable, and 8 if the statistics server runs too.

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

**More machines.** On the first one read `/var/lib/rancher/k3s/server/node-token`, and on the new
one:

```sh
curl -sfL https://get.k3s.io | INSTALL_K3S_VERSION=v1.37.4+k3s1 \
  K3S_URL=https://mcp-1:6443 K3S_TOKEN=THE-NODE-TOKEN sh -
```

Between them, UDP 8472 and TCP 10250 must be open, and UDP 8472 never to the internet.

## Control the cost

Nothing is billed by use.

## Remove everything

```sh
kubectl delete -k examples/deploy/kubernetes/overlays/k3s     # the server alone
/usr/local/bin/k3s-uninstall.sh                               # K3s and everything in it
```

Delete the DNS record and close the ports in your router.

## Sources and review date

- [K3s: requirements](https://docs.k3s.io/installation/requirements)
- [K3s: network services](https://docs.k3s.io/networking/networking-services)
- [K3s: backup](https://docs.k3s.io/datastore/backup-restore)
- [cert-manager: HTTP-01](https://cert-manager.io/docs/configuration/acme/http01/)
- [Secrets](https://kubernetes.io/docs/concepts/configuration/secret/)
- [Pod security](https://kubernetes.io/docs/concepts/security/pod-security-standards/)

Last reviewed on 2027-01-02. On that day this overlay ran on K3s 1.37.4 with Traefik 3.8.1 and the
statistics server added, with a self-signed certificate in place of Let's Encrypt. A stream
stayed open for 135 seconds, a new token worked without a restart, 230 calls during two restarts
all succeeded, and the statistics server found its cache again in each new pod.
