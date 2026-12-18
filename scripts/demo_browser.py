"""Read only the active demo's SSH channel. Never print provider URLs."""
import hashlib
import os
import re
import select
import subprocess
import sys
import threading
import time
from urllib.parse import parse_qsl, urlsplit

# Keep the FIFO open while this SSH channel has stdin. No URLs in SSH arguments.
REMOTE = """podman exec -i swytchdrive-desktop sh -ec '
umask 077
dir=/tmp/swytchdrive-browser
mkdir "$dir"
mkfifo "$dir/requests"
exec 3<>"$dir/requests"
cat <&3 &
reader=$!
trap "kill $reader 2>/dev/null || true; unlink $dir/requests; rmdir $dir" EXIT
printf "ready\\n"
read -r done || true
'"""


def validated_state(url):
    if not re.fullmatch(r"https://auth\.swytchcode\.com/\?[!-~]{1,4050}", url):
        return None
    if "#" in url or "\\" in url:
        return None
    try:
        fields = parse_qsl(urlsplit(url).query, strict_parsing=True,
                           keep_blank_values=True, max_num_fields=2)
    except ValueError:
        return None
    params = dict(fields)
    if (len(params) != len(fields) or params.keys() - {"state", "api"}
            or not re.fullmatch(r"[A-Za-z0-9._~-]+", params.get("state", ""))
            or params.get("api", "https://api-v2.swytchcode.com/v3") != "https://api-v2.swytchcode.com/v3"):
        return None
    return params["state"]


def relay(stream, launch):
    seen = set()
    last = float("-inf")
    while line := stream.readline(4097):
        if len(line) > 4096 or not line.endswith(b"\n"):
            return
        url = line[:-1].decode("ascii", errors="replace")
        state = validated_state(url)
        if not state:
            print("Browser request rejected. Check the sign-in provider.", flush=True)
            continue
        key = hashlib.sha256(state.encode("ascii")).digest()
        now = time.monotonic()
        if key in seen:
            print("Duplicate sign-in blocked. Do not reopen the link.", flush=True)
            continue
        if now - last < 3:
            print("Browser request too soon. Wait and reconnect.", flush=True)
            continue
        seen.add(key)
        last = now
        try:
            launch(url)
            print(f"Sign-in request {len(seen)} sent to desktop. Do not paste or reload it.", flush=True)
        except Exception:
            print("Browser launch uncertain. Check open tabs before retrying.", file=sys.stderr)


def open_uri(url):
    from gi.repository import Gio, GLib
    bus = Gio.bus_get_sync(Gio.BusType.SESSION, None)
    bus.call_sync("org.freedesktop.portal.Desktop", "/org/freedesktop/portal/desktop",
                  "org.freedesktop.portal.OpenURI", "OpenURI",
                  GLib.Variant("(ssa{sv})", ("", url, {})), None,
                  Gio.DBusCallFlags.NONE, 5000, None)


def main(directory, viewer, host="swytch-vm"):
    if not host[:1].isalnum() or not all(c.isalnum() or c in "._@-" for c in host):
        print("Invalid SSH host alias.", file=sys.stderr)
        return 2
    channel = subprocess.Popen(["ssh", "-S", directory + "/socket", "-o", "ProxyCommand=false",
                                "-T", "--", host, REMOTE], stdin=subprocess.PIPE,
                               stdout=subprocess.PIPE, stderr=subprocess.DEVNULL)
    try:
        if select.select([channel.stdout], [], [], 8)[0] and channel.stdout.readline(16) == b"ready\n":
            print("Drive browser handoff ready. Approve only sign-ins you started.", flush=True)
            threading.Thread(target=relay, args=(channel.stdout, open_uri), daemon=True).start()
        else:
            print("Browser handoff unavailable. Use manual sign-in.", file=sys.stderr)
        return subprocess.call([viewer, "-SendClipboard=0", "-SendPrimary=0",
                                "-AcceptClipboard=1", os.path.join(directory, "vnc")])
    finally:
        channel.stdin.close()
        try:
            channel.wait(timeout=3)
        except subprocess.TimeoutExpired:
            channel.kill()
            channel.wait()


if __name__ == "__main__":
    sys.exit(main(*sys.argv[1:]))
