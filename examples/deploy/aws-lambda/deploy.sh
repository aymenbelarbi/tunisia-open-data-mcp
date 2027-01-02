#!/usr/bin/env bash
#
# Put one server on AWS Lambda.
#
#   ./deploy.sh path/to/tn-opendata-mcp
#
# The program is the static Linux one, for arm64 unless ARCHITECTURE=x86_64 is set. The AWS SAM CLI
# must be installed and signed in. Settings, all from the environment:
#
#   STACK          the name of the stack (tunisia-open-data-mcp)
#   AWS_REGION     where it goes (the region of your AWS profile)
#   ARCHITECTURE   arm64 or x86_64 (arm64)
#   TN_MCP_TOKEN   the token clients send. Without it the script uses the one in the file token,
#                  and makes that file the first time
#   PARAMETERS     more parameters of template.yaml, such as "MemorySize=3008 Concurrency=2"
set -euo pipefail

program="$(realpath "${1:?usage: ./deploy.sh path/to/tn-opendata-mcp}")"
cd "$(dirname "$0")"
stack="${STACK:-tunisia-open-data-mcp}"
architecture="${ARCHITECTURE:-arm64}"

die() { echo "deploy.sh: $*" >&2; exit 1; }
command -v sam >/dev/null || die "the AWS SAM CLI is not installed"
case "$architecture" in
  arm64) machine=b700 ;;
  x86_64) machine=3e00 ;;
  *) die "ARCHITECTURE is arm64 or x86_64" ;;
esac
[ "$(od -An -tx1 -j18 -N2 "$program" | tr -d ' \n')" = "$machine" ] ||
  die "$program is not a Linux program for $architecture"

if [ -z "${TN_MCP_TOKEN:-}" ]; then
  if [ ! -s token ]; then
    (umask 077 && openssl rand -hex 32 >token)
    echo "==> made a token in $PWD/token. Give it to your clients and keep the file."
  fi
  TN_MCP_TOKEN="$(cat token)"
fi

rm -rf package
mkdir package
install -m 0755 "$program" package/bootstrap

# The parameters go through a file only you can read: a command line can be seen by others.
parameters="$(mktemp --suffix=.yaml)"
trap 'rm -f "$parameters"' EXIT
deploy() {
  {
    printf 'Token: "%s"\nArchitecture: "%s"\n' "$TN_MCP_TOKEN" "$architecture"
    [ -z "${1:-}" ] || printf 'AllowedHosts: "%s"\n' "$1"
    for pair in ${PARAMETERS:-}; do printf '%s: "%s"\n' "${pair%%=*}" "${pair#*=}"; done
  } >"$parameters"
  sam deploy --template-file template.yaml --stack-name "$stack" --resolve-s3 \
    --capabilities CAPABILITY_IAM --no-confirm-changeset --no-fail-on-empty-changeset \
    --parameter-overrides "file://$parameters" ${AWS_REGION:+--region "$AWS_REGION"}
}
address() {
  sam list stack-outputs --stack-name "$stack" --output json ${AWS_REGION:+--region "$AWS_REGION"} |
    python3 -c 'import json, sys; print(next(o["OutputValue"] for o in json.load(sys.stdin) if o["OutputKey"] == "Url"))'
}

url="$(address 2>/dev/null || true)"
if [ -z "$url" ]; then
  echo "==> first pass: Lambda gives the function its address"
  deploy
  url="$(address)"
fi
host="${url#https://}"
host="${host%%/*}"
echo "==> the server answers to $host"
deploy "$host"
echo
echo "The address for clients: https://$host/mcp"
