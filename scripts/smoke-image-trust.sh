#!/usr/bin/env bash
# Prove that a built release image carries the trust anchors the platform verifier
# reads, before the image is pushed (#244). Contacts nothing.
#
# The image is `FROM scratch`: no shell and no TLS client to run inside it, so the check
# reads the image's filesystem. It requires the bundle at the path the client probes, a
# real number of PEM certificates in it, and SSL_CERT_FILE pointing at it. A handshake
# inside the image needs a client binary in it and is not attempted here.
#
# usage: scripts/smoke-image-trust.sh IMAGE
set -euo pipefail

image="${1:?usage: smoke-image-trust.sh IMAGE}"
path=/etc/ssl/certs/ca-certificates.crt
min_certs=100

work="$(mktemp -d)"
cid=""
cleanup() { [ -z "$cid" ] || docker rm -f "$cid" >/dev/null 2>&1 || true; rm -rf "$work"; }
trap cleanup EXIT

cid="$(docker create "$image")"
docker cp "${cid}:${path}" "${work}/bundle.crt" ||
  { echo "error: ${image} has no ${path}" >&2; exit 1; }

count="$(grep -c 'BEGIN CERTIFICATE' "${work}/bundle.crt" || true)"
if [ "$count" -lt "$min_certs" ]; then
  echo "error: ${path} in ${image} holds ${count} certificates, expected at least ${min_certs}" >&2
  exit 1
fi

env_file="$(docker image inspect --format '{{range .Config.Env}}{{println .}}{{end}}' "$image" |
  sed -n 's/^SSL_CERT_FILE=//p')"
if [ "$env_file" != "$path" ]; then
  echo "error: SSL_CERT_FILE in ${image} is '${env_file}', expected ${path}" >&2
  exit 1
fi

echo "==> ${image}: ${count} trust anchors at ${path}"
