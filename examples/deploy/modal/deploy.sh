#!/usr/bin/env bash
#
# Put one server on Modal, as a Modal Server: the image runs as it is, without any Python.
#
#   IMAGE=ghcr.io/you/tunisia-open-data-mcp@sha256:… ./deploy.sh
#
# The image must include linux/amd64 and name its registry. The modal command must be installed and
# signed in (pip install modal==1.7.1, then modal setup). Settings, all from the environment:
#
#   IMAGE        the image with its digest
#   APP          the app's name on Modal (tn-mcp)
#   PROGRAM      the program to run (tn-opendata-mcp)
#   REGION       where Modal takes the requests in (eu-west). It is part of the address
#   ALWAYS_ON    1 keeps one container running, which is billed day and night. Without it the
#                first request after a quiet minute gets 503 and has to be sent again
set -euo pipefail

cd "$(dirname "$0")"
: "${IMAGE:?set IMAGE}"
app="${APP:-tn-mcp}"
program="${PROGRAM:-tn-opendata-mcp}"
region="${REGION:-eu-west}"
secret="$app-token"
die() { echo "deploy.sh: $*" >&2; exit 1; }
command -v modal >/dev/null || die "the modal command is not installed"

if [ ! -s token.env ]; then
  (umask 077 && printf 'TN_MCP_TOKEN=%s\n' "$(openssl rand -hex 32)" >token.env)
  echo "==> made a token in $PWD/token.env. Give it to your clients and keep the file."
fi
# From a file, so that the token is in no command line and in no shell history.
modal secret create --force --from-dotenv token.env "$secret"

deploy() {
  # --unauthenticated turns off Modal's own check, which wants a Modal token in the header where an
  # MCP client puts ours. The server asks every request for the bearer token.
  modal server deploy --image "$IMAGE" --port 8080 --unauthenticated --yes \
    --app-name "$app" --entrypoint "/$program" \
    --secret "$secret" \
    --env-var TN_MCP_TRANSPORT=http \
    --env-var TN_MCP_BIND=0.0.0.0:8080 \
    --env-var "TN_MCP_ALLOWED_HOSTS=$1" \
    --env-var TN_MCP_LEGACY_SESSIONS=0 \
    --env-var TN_LOG_FORMAT=json \
    --env-var RUST_LOG=info \
    --cpu 0.125,2 --memory 512,2048 \
    --routing-region "$region" \
    --min-containers "${ALWAYS_ON:-0}"
}
address() {
  modal server info "$app/Server" --json |
    python3 -c 'import json, sys; print(json.load(sys.stdin)["server_url"])'
}

url="$(address 2>/dev/null || true)"
if [ -z "$url" ]; then
  echo "==> first pass: Modal gives the server its address"
  deploy not-yet-known.invalid
  url="$(address)"
fi
host="${url#https://}"
host="${host%%/*}"
echo "==> the server answers to $host"
deploy "$host"
# A token changed in the secret reaches a running container only this way.
modal app rollover "$app"
echo
echo "The address for clients: https://$host/mcp"
