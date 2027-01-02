# The image exists for remote mode. Local stdio installs should use the native
# binary — a container between a desktop client and its MCP server adds a
# process boundary for nothing.
#
# It consumes binaries the `image` job of `.github/workflows/release.yml` built
# and attested, rather than compiling here. Building twice would mean the image
# and the archive could differ, and only one of them would carry provenance.
#
# That workflow is not the route of record: owner decision of 2026-12-13 (#345)
# made `scripts/release-local.sh` the route, and it publishes no image and no
# attestation. Every version up to 1.9.0 was built that way, so no image of any exists.
# This file describes the image the workflow builds if it is ever dispatched.

# Trust anchors. The HTTP client verifies portal certificates with the platform
# verifier (`crates/tn-http/src/tls.rs`), which on Linux reads the system
# certificate locations; a bare `scratch` image has none, so every handshake
# would fail while the container started normally. This stage only exists to
# supply that one file: the bundle of Mozilla's roots that the Alpine image itself
# carries (package `ca-certificates-bundle`), so the build downloads no package.
# Verification is never relaxed — the fix is to supply anchors. The bundle ages with
# the image: it is refreshed by releasing a new image, and by bumping the tag here to
# pick up a newer base. `docker-bake.hcl` asks for the newest image under the tag.
#
# The stage also makes the one folder the programs may write to. A new volume mounted there takes this
# folder's owner and mode, and `tn-ins-mcp` keeps its copy of the statistics institute's tables
# only in a folder that is its own and closed to others.
#
# The stage runs on the machine that builds: its two products are the same for every
# architecture, so an arm64 image can be built on an amd64 machine without an emulator.
FROM --platform=$BUILDPLATFORM alpine:3.22 AS base
RUN mkdir -p /out/var/cache/tn-mcp \
 && chown 65532:65532 /out/var/cache/tn-mcp \
 && chmod 0700 /out/var/cache/tn-mcp

FROM scratch

ARG TARGETARCH

# Beside the programs, the licence and the notices, the image holds this file and an empty folder
# for the cache. The path is the first
# location rustls-native-certs / openssl-probe look at on Linux.
COPY --from=base /etc/ssl/certs/ca-certificates.crt /etc/ssl/certs/ca-certificates.crt
COPY --from=base /out/ /

# Statically linked musl binaries: no libc, no shell, nothing to attach to.
# `scratch` is possible precisely because the build target is musl.
#
# One `COPY` of the whole directory rather than one line per binary. The
# per-binary form was a third hand-maintained list of servers — after
# `scripts/package-release.sh` and the README table — and like both of those it
# said seven while the tree had eight. `tn-interieur-mcp` would have been
# missing from every published image, and nothing here would have failed: the
# build stage unpacks whatever the archives hold, and a `COPY` that is simply
# absent cannot error.
#
# The directory contains exactly the release binaries, unpacked by the `image`
# job of that workflow from the musl archives it built, so copying all of it is
# narrower than it looks — it is the same set, without the transcription.
COPY oci/${TARGETARCH}/ /

# The licence of the code, and the notices for the third-party script and the publishers' data
# inside the programs.
COPY LICENSE DATA-NOTICES.txt crates/tn-ckan-server/widget/THIRD-PARTY-NOTICES.txt /

# No root. The image has no package manager, no user database and nothing to
# escalate to, but a numeric UID still means a container escape lands as nobody.
USER 65532:65532

# Stdio use. The image defaults to HTTP below. A client that must start the server through
# a container can override the transport and keep stdin open:
#   docker run -i --rm -e TN_MCP_TRANSPORT=stdio <image>
# The program then reads and writes MCP messages on stdin and stdout, and logs go to
# stderr. This route has not been run against a client here, and no image is published
# (see above); a native program is the route to prefer for a desktop client.

# HTTP, because a container serving stdio has nothing to talk to. The token is
# still required — the entrypoint will refuse to start without TN_MCP_TOKEN, and
# there is no flag to disable that.
ENV SSL_CERT_FILE=/etc/ssl/certs/ca-certificates.crt \
    TN_MCP_TRANSPORT=http \
    TN_MCP_BIND=0.0.0.0:8080 \
    TN_LOG_FORMAT=json

EXPOSE 8080

# No HEALTHCHECK: there is no shell or curl in the image to run one. Orchestrate
# the probes instead — GET /healthz for liveness, GET /readyz for readiness,
# both unauthenticated. See docs/04-ops-reference/DEPLOYMENT.md.

ENTRYPOINT ["/tn-opendata-mcp"]
