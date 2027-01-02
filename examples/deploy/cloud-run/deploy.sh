#!/usr/bin/env bash
#
# Put one server on Google Cloud Run.
#
#   PROJECT=my-project REGION=europe-west9 IMAGE=europe-west9-docker.pkg.dev/…@sha256:… ./deploy.sh
#
# The gcloud CLI must be installed and signed in, and the project must have billing. Settings, all
# from the environment:
#
#   PROJECT       the project's id
#   REGION        where it runs. europe-west9 is Paris
#   IMAGE         the image with its digest, in Artifact Registry or public elsewhere
#   SERVICE       the service's name (tn-mcp)
#   PROGRAM       the program to run (tn-opendata-mcp)
#   EXTRA_HOSTS   more public names for the server, separated by commas
#   TOKENS_FILE   a file of tokens, one per line. Given, it becomes a new version of the secret.
#                 Without it the first run makes a token in ./mcp_tokens, and later runs keep the
#                 version in use
set -euo pipefail

cd "$(dirname "$0")"
: "${PROJECT:?set PROJECT}" "${REGION:?set REGION}" "${IMAGE:?set IMAGE}"
service="${SERVICE:-tn-mcp}"
program="${PROGRAM:-tn-opendata-mcp}"
secret="$service-tokens"
account="$service-run@$PROJECT.iam.gserviceaccount.com"
g() { gcloud --project "$PROJECT" --quiet "$@"; }
die() { echo "deploy.sh: $*" >&2; exit 1; }
command -v gcloud >/dev/null || die "the gcloud CLI is not installed"

echo "==> services of the project"
g services enable run.googleapis.com secretmanager.googleapis.com

# The server gets an identity of its own, which can read its tokens and do nothing else.
g iam service-accounts describe "$account" >/dev/null 2>&1 ||
  g iam service-accounts create "$service-run" --display-name "Runs $service"

if ! g secrets describe "$secret" >/dev/null 2>&1; then
  if [ -z "${TOKENS_FILE:-}" ]; then
    [ -s mcp_tokens ] || (umask 077 && printf 'first=%s\n' "$(openssl rand -hex 32)" >mcp_tokens)
    echo "==> the token is in $PWD/mcp_tokens, after the sign ="
    TOKENS_FILE=mcp_tokens
  fi
  g secrets create "$secret" --replication-policy automatic
fi
[ -z "${TOKENS_FILE:-}" ] || g secrets versions add "$secret" --data-file "$TOKENS_FILE"
g secrets add-iam-policy-binding "$secret" --member "serviceAccount:$account" \
  --role roles/secretmanager.secretAccessor >/dev/null
version="$(g secrets versions list "$secret" --filter state=ENABLED --limit 1 --format 'value(name.basename())')"

# The name is known before the service exists.
number="$(g projects describe "$PROJECT" --format 'value(projectNumber)')"
host="$service-$number.$REGION.run.app"
hosts="$host${EXTRA_HOSTS:+,$EXTRA_HOSTS}"

filled="$(mktemp --suffix=.yaml)"
trap 'rm -f "$filled"' EXIT
sed -e "s|name: SERVICE$|name: $service|" -e "s|: ACCOUNT$|: $account|" \
  -e "s|image: IMAGE$|image: $IMAGE|" -e "s|/PROGRAM|/$program|" -e "s|value: HOSTS$|value: $hosts|" \
  -e "s|secretName: SECRET$|secretName: $secret|" -e "s|\"VERSION\"|\"$version\"|" service.yaml >"$filled"
echo "==> $service on $host, with version $version of the tokens"
g run services replace "$filled" --region "$REGION"
echo
echo "The address for clients: https://$host/mcp"
