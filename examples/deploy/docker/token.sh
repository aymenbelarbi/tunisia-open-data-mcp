#!/bin/sh
#
# The tokens of the Compose example: who may use the server.
#
#   sudo ./token.sh add laptop      make a token, save it under this label, print it once
#   sudo ./token.sh list            show the labels, never a token
#   sudo ./token.sh remove laptop   withdraw a token. It is refused within seconds
#
# It writes secrets/mcp_tokens. The file belongs to user 65532, the user in the container, and
# only that user can read it. It is changed in place and never replaced, because the running
# container sees only the file it was started with. The server looks at it every five seconds.
set -eu

cd "$(dirname "$0")"
file=secrets/mcp_tokens
owner=65532

usage() { sed -n '3,8p' "$0" | sed 's/^# \{0,1\}//' >&2; exit 2; }
die() { echo "token.sh: $*" >&2; exit 1; }

[ $# -ge 1 ] || usage
command="$1"
label="${2:-}"
case "$command" in add | remove) [ -n "$label" ] || usage ;; list) ;; *) usage ;; esac
case "$label" in *[!A-Za-z0-9_.-]*) die "a label holds letters, digits, - _ and . only" ;; esac
[ "${#label}" -le 32 ] || die "a label has at most 32 characters"
[ "$(id -u)" = 0 ] || die "run it with sudo: the file belongs to the user of the container"

if [ "$command" != add ] && [ ! -f "$file" ]; then die "there is no $file yet: add a token first"; fi
# A label holds a dot at most, so only the dot needs care in the patterns below.
pattern="^$(printf '%s' "$label" | sed 's/\./\\./g')="

case "$command" in
  add)
    command -v openssl >/dev/null || die "openssl is not installed"
    umask 077
    mkdir -p secrets
    chmod 0711 secrets
    [ -f "$file" ] || : >"$file"
    chown "$owner:$owner" "$file"
    chmod 0400 "$file"
    ! grep -q "$pattern" "$file" || die "$label has a token already: remove it first"
    token="$(openssl rand -hex 32)"
    printf '%s=%s\n' "$label" "$token" >>"$file"
    echo "The token of $label. It is not shown again:"
    echo "$token"
    ;;
  list)
    sed -n 's/^\([A-Za-z0-9_.-]*\)=.*/\1/p' "$file"
    ;;
  remove)
    grep -q "$pattern" "$file" || die "no token has the label $label"
    rest="$(grep -v "$pattern" "$file" || true)"
    [ -n "$rest" ] || die "$label is the last token, and the server does not run without one: add another first"
    printf '%s\n' "$rest" >"$file"
    echo "$label is withdrawn."
    ;;
esac
