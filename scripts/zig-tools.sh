#!/usr/bin/env bash
#
# Find the two tools that build the Linux ARM programs on a machine of another
# architecture: `cargo-zigbuild` and a `zig` compiler. Sourced by package-release.sh and
# release-local.sh; it changes nothing and builds nothing.
#
#   . scripts/zig-tools.sh
#   zig_tools_check && echo "found"      # on failure, ZIG_TOOLS_MISSING says what is absent
#
# `cargo-zigbuild` is found on PATH. A zig is found in CARGO_ZIGBUILD_ZIG_PATH when that
# names an executable file, else as `zig` on PATH. Neither is installed by the release route:
# docs/06-runbooks/release-local.md says how to get them.

ZIG_TOOLS_MISSING=""

zig_tools_check() {
  local missing=()
  command -v cargo-zigbuild >/dev/null 2>&1 || missing+=("cargo-zigbuild")
  if [ -n "${CARGO_ZIGBUILD_ZIG_PATH:-}" ]; then
    [ -x "$CARGO_ZIGBUILD_ZIG_PATH" ] || missing+=("zig (CARGO_ZIGBUILD_ZIG_PATH=$CARGO_ZIGBUILD_ZIG_PATH is not an executable file)")
  else
    command -v zig >/dev/null 2>&1 || missing+=("zig")
  fi
  ZIG_TOOLS_MISSING=""
  local m
  for m in "${missing[@]}"; do ZIG_TOOLS_MISSING="${ZIG_TOOLS_MISSING:+$ZIG_TOOLS_MISSING and }$m"; done
  [ ${#missing[@]} -eq 0 ]
}

# True for the one target that is built with zig when the machine is not an ARM machine.
needs_zig_build() {
  [ "$1" = "aarch64-unknown-linux-musl" ] && [ "$(uname -m)" != "aarch64" ] && [ "$(uname -m)" != "arm64" ]
}
