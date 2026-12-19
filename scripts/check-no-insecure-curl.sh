#!/usr/bin/env bash
# Fail when a shell script or a workflow calls curl with certificate
# verification switched off.
#
# The repository rule is that TLS verification is never disabled. For Rust the
# rule is guarded in ci.yml; this is the same guard for curl. It catches the
# long flag, the short flag alone, and the short flag inside a group of short
# flags (`-sk`, `-fsSk`, `-ksS`), which the first version of the guard let
# through (#246).
#
# Usage: scripts/check-no-insecure-curl.sh [directory]   (default: the repository)
set -euo pipefail

root="${1:-$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)}"

# curl, then anything up to a pipe, then a space and either the long flag or a
# group of short flags that holds a lowercase k. An upper-case K is --config
# and is left alone, and so is a long option that merely contains a k.
pattern='curl[^|]*[[:space:]](--insecure|-[A-Za-z]*k[A-Za-z]*)([[:space:]"'"'"'\\;)]|$)'

if grep -rInE \
     --include='*.sh' --include='*.yml' --include='*.yaml' \
     --exclude-dir='target' --exclude-dir='node_modules' --exclude-dir='.git' \
     -e "$pattern" "$root"; then
  echo "A curl call switches certificate verification off (the long or the short insecure flag)." >&2
  echo "Pin the correct intermediate instead: see crates/tn-http and docs/06-runbooks/troubleshooting.md" >&2
  exit 1
fi
