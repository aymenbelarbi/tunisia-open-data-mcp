#!/usr/bin/env python3
"""Bring the loopback interface up inside a fresh network namespace.

`unshare -rn` creates a namespace whose `lo` is down, and the image has no `ip`
command, so this does what `ip link set lo up` does: an SIOCSIFFLAGS ioctl.

Usable as a script (exit 0 on success) and as a module (`bring_up_loopback()`).
It only touches the interface of the namespace the calling process is in, and it
refuses to continue unless that namespace has no interface other than `lo`.
"""

import fcntl
import socket
import struct
import sys

SIOCGIFFLAGS = 0x8913
SIOCSIFFLAGS = 0x8914
IFF_UP = 0x1


def interfaces() -> list[str]:
    """Names of the interfaces of this process's network namespace (/proc/net/dev)."""
    names = []
    with open("/proc/self/net/dev") as f:
        for line in f.readlines()[2:]:
            names.append(line.split(":", 1)[0].strip())
    return names


def routes() -> list[str]:
    """Routing table rows of this namespace (header excluded)."""
    with open("/proc/self/net/route") as f:
        return [ln.rstrip("\n") for ln in f.readlines()[1:] if ln.strip()]


def is_isolated() -> bool:
    """True when the only interface is `lo` and there are no routes."""
    return interfaces() == ["lo"] and not routes()


def bring_up_loopback() -> None:
    """Set IFF_UP on `lo`. Raises if the namespace is not isolated."""
    if not is_isolated():
        raise RuntimeError(f"not an isolated namespace: interfaces={interfaces()} routes={routes()}")
    s = socket.socket(socket.AF_INET, socket.SOCK_DGRAM)
    try:
        ifr = struct.pack("16sH14s", b"lo", 0, b"\0" * 14)
        flags = struct.unpack("16sH14s", fcntl.ioctl(s, SIOCGIFFLAGS, ifr))[1]
        ifr = struct.pack("16sH14s", b"lo", flags | IFF_UP, b"\0" * 14)
        fcntl.ioctl(s, SIOCSIFFLAGS, ifr)
    finally:
        s.close()
    # Prove it: bind a listener on 127.0.0.1 and connect to it.
    srv = socket.socket()
    srv.bind(("127.0.0.1", 0))
    srv.listen(1)
    cli = socket.create_connection(srv.getsockname(), timeout=3)
    cli.close()
    srv.close()


if __name__ == "__main__":
    try:
        bring_up_loopback()
    except Exception as e:  # noqa: BLE001 - top-level reporter
        print(f"loopback_up: {e}", file=sys.stderr)
        sys.exit(97)
    print("loopback_up: lo is up, namespace isolated (only lo, no routes)")
