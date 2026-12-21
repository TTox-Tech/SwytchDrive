#!/usr/bin/env python3
"""Create a container in a local Azurite blob emulator, for the objects tests.

Usage: azurite_container.py <endpoint> <container>
  endpoint: http://127.0.0.1:10000/devstoreaccount1 (path-style, as Azurite serves it)

Signs one Create Container request with Azurite's published development key (SharedKey). Only
talks to this machine. An existing container is fine.
"""
import base64
import hashlib
import hmac
import sys
import urllib.error
import urllib.parse
import urllib.request
from email.utils import formatdate

# Azurite's well-known development account and key (public, documented, local only).
ACCOUNT = "devstoreaccount1"
KEY = "Eby8vdM02xNOcqFlqUwJPLlmEtlCDXJ1OUzFT50uSRZ6IFsuFq2UVErCz4I6tq/K1SZFPTOtr/KBHBeksoGMGw=="
VERSION = "2021-08-06"


def main() -> int:
    endpoint, container = sys.argv[1].rstrip("/"), sys.argv[2]
    host = urllib.parse.urlsplit(endpoint).hostname
    if host not in ("127.0.0.1", "localhost", "::1"):
        sys.exit("refusing: Azurite runs on this machine only")
    date = formatdate(usegmt=True)
    # SharedKey string to sign: the verb, 11 standard header values (only Content-Type is set;
    # Content-Length 0 is signed as empty), the x-ms headers, then /<account>/<path> and the query.
    ctype = "application/octet-stream"
    std = ["", "", "", "", ctype, "", "", "", "", "", ""]
    headers = f"x-ms-date:{date}\nx-ms-version:{VERSION}"
    resource = f"/{ACCOUNT}/{ACCOUNT}/{container}\nrestype:container"
    to_sign = "PUT\n" + "\n".join(std) + "\n" + headers + "\n" + resource
    sig = base64.b64encode(hmac.new(base64.b64decode(KEY), to_sign.encode(), hashlib.sha256).digest()).decode()
    req = urllib.request.Request(f"{endpoint}/{container}?restype=container", method="PUT", data=b"")
    req.add_header("x-ms-date", date)
    req.add_header("x-ms-version", VERSION)
    req.add_header("Authorization", f"SharedKey {ACCOUNT}:{sig}")
    req.add_header("Content-Type", ctype)
    try:
        with urllib.request.urlopen(req, timeout=10) as r:
            print(f"created {container} ({r.status})")
    except urllib.error.HTTPError as e:
        if e.code != 409:
            print(e.read().decode(errors="replace"), file=sys.stderr)
            return 1
        print(f"{container} already exists")
    return 0


if __name__ == "__main__":
    sys.exit(main())
