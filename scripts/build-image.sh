#!/usr/bin/env bash
#
# Build the container image from the static Linux programs, for one architecture or both.
#
#   ./scripts/build-image.sh --build                         # compile, then build for this machine
#   ./scripts/build-image.sh --archives dist                 # use the archives of a release
#   ./scripts/build-image.sh --build --arch amd64,arm64 \
#       --image ghcr.io/OWNER/NAME --push                    # both, pushed as one image
#
# It fills oci/<arch>/ with the programs, reads each file's header to make sure that an arm64
# image holds ARM programs, and hands over to docker-bake.hcl. Nothing is pushed without --push,
# and --push needs the full name of the image, registry included.
#
# Options
#   --build            compile here. The architecture that is not this machine's needs
#                      cargo-zigbuild and zig (docs/06-runbooks/release-local.md)
#   --archives DIR     take the programs from tunisia-open-data-mcp-*-linux-musl.tar.gz in DIR
#   --target-dir DIR   take the programs from a cargo target folder that holds them already
#   --arch LIST        amd64, arm64 or both separated by a comma. Default: this machine's
#   --only LIST        these programs, separated by commas. Default: every program in servers/
#   --image NAME       the image's name. Default: tunisia-open-data-mcp
#   --version TAG      its tag. Default: the version of the archives, or the commit compiled
#   --push             push to the registry in NAME, with an SBOM and provenance attached
#   --stage-only       fill oci/ and stop
#
# When Docker needs root, leave the compiling to your own account: DOCKER="sudo docker"
set -euo pipefail

cd "$(dirname "$0")/.."
# shellcheck source=scripts/zig-tools.sh
. scripts/zig-tools.sh

die() { echo "error: $*" >&2; exit 1; }
usage() { sed -n '3,27p' "$0" | sed 's/^# \{0,1\}//'; }

source_kind="" source_dir="" archs="" only="" image="tunisia-open-data-mcp" version="" push=0 stage_only=0
while (($#)); do
  case "$1" in
    --build) source_kind="build" ;;
    --archives) source_kind="archives"; source_dir="${2:?--archives needs a folder}"; shift ;;
    --target-dir) source_kind="target"; source_dir="${2:?--target-dir needs a folder}"; shift ;;
    --arch) archs="${2:?--arch needs a value}"; shift ;;
    --only) only="${2:?--only needs a value}"; shift ;;
    --image) image="${2:?--image needs a value}"; shift ;;
    --version) version="${2:?--version needs a value}"; shift ;;
    --push) push=1 ;;
    --stage-only) stage_only=1 ;;
    -h | --help) usage; exit 0 ;;
    *) usage >&2; die "unknown option: $1" ;;
  esac
  shift
done
[ -n "$source_kind" ] || { usage >&2; die "say where the programs come from: --build, --archives or --target-dir"; }

case "$(uname -m)" in
  x86_64 | amd64) here=amd64 ;;
  aarch64 | arm64) here=arm64 ;;
  *) here="" ;;
esac
archs="${archs:-$here}"
[ -n "$archs" ] || die "this machine is $(uname -m): name the architecture with --arch"
IFS=, read -r -a arch_list <<<"$archs"
if [ "$push" = 1 ]; then
  case "$image" in
    */*/* | *.*/* | *:*/*) ;;
    *) die "--push needs the full name of the image, such as ghcr.io/OWNER/NAME" ;;
  esac
fi
if [ -z "$version" ] && [ "$source_kind" = archives ]; then
  for archive in "$source_dir"/tunisia-open-data-mcp-*-linux-musl.tar.gz; do
    version="$(basename "$archive" | sed -n 's/^tunisia-open-data-mcp-\(.*\)-[^-]*-unknown-linux-musl\.tar\.gz$/\1/p')"
  done
fi
if [ -z "$version" ]; then
  version="$(git rev-parse --short HEAD 2>/dev/null || echo local)"
  [ -z "$(git status --porcelain --untracked-files=no 2>/dev/null)" ] || version="$version-changed"
fi

# Every program in servers/, as package-release.sh reads them, or the ones asked for.
programs=()
for manifest in servers/*/Cargo.toml; do
  programs+=("$(sed -n 's/^name[[:space:]]*=[[:space:]]*"\(.*\)"/\1/p' "$manifest" | head -1)")
done
if [ -n "$only" ]; then
  IFS=, read -r -a wanted <<<"$only"
  for program in "${wanted[@]}"; do
    case " ${programs[*]} " in *" $program "*) ;; *) die "no program is called $program" ;; esac
  done
  programs=("${wanted[@]}")
fi

triple_of() { case "$1" in amd64) echo x86_64-unknown-linux-musl ;; arm64) echo aarch64-unknown-linux-musl ;; *) die "unknown architecture: $1 (amd64 or arm64)" ;; esac; }

# The machine a program was built for, from its ELF header: bytes 18 and 19.
machine_of() {
  [ "$(head -c 4 "$1" | od -An -tx1 | tr -d ' \n')" = "7f454c46" ] || { echo "not a Linux program"; return; }
  case "$(od -An -tx1 -j18 -N2 "$1" | tr -d ' \n')" in
    3e00) echo amd64 ;;
    b700) echo arm64 ;;
    *) echo "another architecture" ;;
  esac
}

compile() {
  local triple="$1" cargo_command=(cargo build)
  if needs_zig_build "$triple"; then
    zig_tools_check || die "$triple cannot be compiled here: $ZIG_TOOLS_MISSING not found"
    cargo_command=(cargo zigbuild)
  elif ! command -v musl-gcc >/dev/null; then
    die "musl-gcc is not installed. On Debian and Ubuntu: sudo apt install musl-tools"
  fi
  if command -v rustup >/dev/null; then rustup target add "$triple"; fi
  local packages=() program
  for program in "${programs[@]}"; do packages+=(-p "$program"); done
  "${cargo_command[@]}" --release --locked --target "$triple" "${packages[@]}"
}

work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT

for arch in "${arch_list[@]}"; do
  triple="$(triple_of "$arch")"
  case "$source_kind" in
    build)
      compile "$triple"
      from="${CARGO_TARGET_DIR:-target}/$triple/release"
      ;;
    target) from="$source_dir/$triple/release" ;;
    archives)
      from="$work/$arch"
      mkdir -p "$from"
      archives=("$source_dir"/tunisia-open-data-mcp-*-"$triple".tar.gz)
      [ "${#archives[@]}" = 1 ] && [ -f "${archives[0]}" ] ||
        die "$source_dir must hold exactly one archive for $triple"
      tar -xzf "${archives[0]}" -C "$from" --strip-components=1
      ;;
  esac
  out="oci/$arch"
  rm -rf "$out"
  mkdir -p "$out"
  for program in "${programs[@]}"; do
    [ -f "$from/$program" ] || die "$from/$program does not exist"
    found="$(machine_of "$from/$program")"
    [ "$found" = "$arch" ] || die "$from/$program is for $found, and the image is for $arch"
    install -m 0755 "$from/$program" "$out/$program"
  done
  echo "==> $out: ${#programs[@]} programs for $arch"
done
[ "$stage_only" = 0 ] || exit 0

read -r -a docker <<<"${DOCKER:-docker}"

export IMAGE="$image" VERSION="$version"
REVISION="$(git rev-parse HEAD 2>/dev/null || true)"
SOURCE="$(sed -n 's/^repository = "\(.*\)"/\1/p' Cargo.toml | head -1)"
export REVISION SOURCE
platforms="$(printf 'linux/%s,' "${arch_list[@]}")"
platforms="${platforms%,}"

if [ "$push" = 1 ]; then
  "${docker[@]}" buildx bake --file docker-bake.hcl --set "release.platform=$platforms" release --push
  echo "==> pushed $image:$version for $platforms"
  "${docker[@]}" buildx imagetools inspect "$image:$version"
else
  "${docker[@]}" buildx bake --file docker-bake.hcl --set "local.platform=$platforms" local
  echo "==> $image:$version is in this machine's Docker, for $platforms"
fi
