# The image exists for remote mode. Local stdio installs should use the native
# binary — a container between a desktop client and its MCP server adds a
# process boundary for nothing.
#
# It consumes binaries the release workflow already built and attested, rather
# than compiling here. Building twice would mean the image and the archive could
# differ, and only one of them would carry provenance.

FROM scratch

ARG TARGETARCH

# Statically linked musl binaries: no libc, no shell, nothing to attach to.
# `scratch` is possible precisely because the build target is musl.
COPY oci/${TARGETARCH}/tn-opendata-mcp /tn-opendata-mcp
COPY oci/${TARGETARCH}/tn-datagovtn-mcp /tn-datagovtn-mcp
COPY oci/${TARGETARCH}/tn-agridata-mcp /tn-agridata-mcp
COPY oci/${TARGETARCH}/tn-openculture-mcp /tn-openculture-mcp
COPY oci/${TARGETARCH}/tn-transport-mcp /tn-transport-mcp
COPY oci/${TARGETARCH}/tn-ins-mcp /tn-ins-mcp
COPY oci/${TARGETARCH}/tn-environnement-mcp /tn-environnement-mcp

COPY LICENSE /LICENSE

# No root. The image has no package manager, no user database and nothing to
# escalate to, but a numeric UID still means a container escape lands as nobody.
USER 65532:65532

# HTTP, because a container serving stdio has nothing to talk to. The token is
# still required — the entrypoint will refuse to start without TN_MCP_TOKEN, and
# there is no flag to disable that.
ENV TN_MCP_TRANSPORT=http \
    TN_MCP_BIND=0.0.0.0:8080 \
    TN_LOG_FORMAT=json

EXPOSE 8080

# No HEALTHCHECK: there is no shell or curl in the image to run one. Orchestrate
# the probes instead — GET /healthz for liveness, GET /readyz for readiness,
# both unauthenticated. See docs/04-ops-reference/DEPLOYMENT.md.

ENTRYPOINT ["/tn-opendata-mcp"]
