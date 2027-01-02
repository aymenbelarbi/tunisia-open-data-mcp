# Deploy

The files the hosting guides use. Start with
[the guides](../../docs/04-ops-reference/hosting/README.md), which say what each place costs, what
was tested and which one fits. Nothing here holds a token.

| Path | What it holds | Guide |
|---|---|---|
| [`docker/`](docker/) | `compose.yaml` with the server, Caddy, a tunnel and the statistics server, `.env.example`, `token.sh` to add and remove tokens, and an nginx file | [Docker Compose](../../docs/04-ops-reference/hosting/DOCKER-COMPOSE.md), [Oracle A1](../../docs/04-ops-reference/hosting/ORACLE-DOCKER.md) |
| [`kubernetes/`](kubernetes/) | The server in `base/`, HTTPS in `https/`, the statistics server in `ins/`, and one folder in `overlays/` for each kind of cluster | [K3s](../../docs/04-ops-reference/hosting/K3S.md), [MicroK8s](../../docs/04-ops-reference/hosting/MICROK8S.md), [Talos](../../docs/04-ops-reference/hosting/TALOS.md), [Oracle](../../docs/04-ops-reference/hosting/ORACLE-OKE.md) |
| [`aws-lambda/`](aws-lambda/) | `template.yaml` for the SAM command, and `deploy.sh` | [AWS Lambda](../../docs/04-ops-reference/hosting/AWS-LAMBDA.md) |
| [`cloud-run/`](cloud-run/) | `service.yaml` and `deploy.sh` | [Google Cloud Run](../../docs/04-ops-reference/hosting/GOOGLE-CLOUD-RUN.md) |
| [`modal/`](modal/) | `deploy.sh`, and `web_function.py` for comparison | [Modal](../../docs/04-ops-reference/hosting/MODAL.md) |
| [`render/`](render/) | `render.yaml` | [Render Free](../../docs/04-ops-reference/hosting/RENDER.md) |
| [`cloudflare-tunnel/`](cloudflare-tunnel/) | `config.example.yml`, for a tunnel without the dashboard | [Cloudflare Tunnel](../../docs/04-ops-reference/hosting/CLOUDFLARE-TUNNEL.md) |

The image they run is built by [`scripts/build-image.sh`](../../scripts/build-image.sh) and checked
by [`scripts/test-image.py`](../../scripts/test-image.py).
[`scripts/check-deployment.py`](../../scripts/check-deployment.py) checks a server that runs,
wherever it is. For a server without containers, see [`hosted/`](../hosted/README.md).
