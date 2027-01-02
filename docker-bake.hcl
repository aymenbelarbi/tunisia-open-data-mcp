# The container image, for both Linux architectures. scripts/build-image.sh fills oci/ and calls
# this file; docs/04-ops-reference/hosting/CONTAINER-IMAGE.md has the steps and how to publish.
#
#   docker buildx bake --file docker-bake.hcl --print        # show what would be built
#   docker buildx bake --file docker-bake.hcl local          # this machine's architecture
#   docker buildx bake --file docker-bake.hcl release --push # both, to IMAGE:VERSION
#
# Name this file with --file: without it, Bake also reads a compose.yaml beside it.

variable "IMAGE" {
  default = "tunisia-open-data-mcp"
}

variable "VERSION" {
  default = "dev"
}

# The commit the programs were built from, for the image's label.
variable "REVISION" {
  default = ""
}

# The address of the source, for the label that links a package to its repository on GitHub.
variable "SOURCE" {
  default = ""
}

group "default" {
  targets = ["local"]
}

target "_common" {
  context    = "."
  dockerfile = "Dockerfile"
  pull       = true # the newest base under its tag, for its certificates
  tags       = ["${IMAGE}:${VERSION}"]
  labels = {
    "org.opencontainers.image.title"       = "Tunisia Open Data MCP"
    "org.opencontainers.image.description" = "Read-only MCP servers for Tunisian public data"
    "org.opencontainers.image.version"     = VERSION
    "org.opencontainers.image.revision"    = REVISION
    "org.opencontainers.image.source"      = SOURCE
  }
}

target "local" {
  inherits = ["_common"]
  output   = ["type=docker"]
}

target "release" {
  inherits  = ["_common"]
  platforms = ["linux/amd64", "linux/arm64"]
  attest = [
    { type = "provenance", mode = "max" },
    { type = "sbom" },
  ]
}
