"""Read only the active demo's SSH channel. Never print provider URLs."""
import hashlib
import os
import re
import select
import shlex
import signal
import subprocess
import sys
import threading
import time
from urllib.parse import parse_qsl, urlsplit

# Keep the FIFO open while this SSH channel has stdin. No URLs in SSH arguments. The newest
# client takes over, like the VNC server does, and clears what a killed one left behind: a FIFO
# with no reader would swallow links.
REMOTE = """podman exec -i swytchdrive-desktop sh -ec '
umask 077
dir=/tmp/swytchdrive-browser
if [ -d "$dir" ]; then
  for pid in $(cat "$dir/pids" 2>/dev/null); do
    if grep -qs swytchdrive-browser "/proc/$pid/cmdline" || [ "$(readlink "/proc/$pid/fd/0")" = "$dir/requests" ]; then
      kill -9 "$pid" 2>/dev/null || true
    fi
  done
  rm -f "$dir/pids" "$dir/requests"
  rmdir "$dir"
fi
mkdir "$dir"
mkfifo "$dir/requests"
exec 3<>"$dir/requests"
cat <&3 &
reader=$!
echo "$$ $reader" >"$dir/pids"
trap "kill $reader 2>/dev/null || true; rm -f $dir/pids $dir/requests; rmdir $dir" EXIT
trap "exit 0" HUP INT TERM
printf "ready\\n"
read -r done || true
'"""

# The one page Hermes' ChatGPT sign-in uses. The code itself is only shown in the app.
OPENAI_DEVICE = "https://auth.openai.com/codex/device"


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


def device_page(url):
    """Sign-in pages that hold no single-use state: Swytchcode's device login and OpenAI's."""
    return url == OPENAI_DEVICE or bool(
        re.fullmatch(r"https://(?!auth\.)(?:[a-z0-9-]+\.)*swytchcode\.com(?:[/?][!-~]{0,2000})?", url)
        and "#" not in url and "\\" not in url)


def relay(stream, launch):
    seen = {}
    opened = 0
    last = float("-inf")
    while line := stream.readline(4097):
        if len(line) > 4096 or not line.endswith(b"\n"):
            return
        url = line[:-1].decode("ascii", errors="replace")
        state = validated_state(url)
        if not state and not device_page(url):
            print("Browser request rejected. Check the sign-in provider.", flush=True)
            continue
        key = hashlib.sha256((state or url).encode("ascii")).digest()
        now = time.monotonic()
        # A Google link works once. A device page may be asked for again, but not in a loop.
        if key in seen and (state or now - seen[key] < 30):
            print("Duplicate sign-in blocked. Do not reopen the link.", flush=True)
            continue
        if now - last < 3:
            print("Browser request too soon. Wait and reconnect.", flush=True)
            continue
        seen[key] = last = now
        opened += 1
        try:
            launch(url)
            print(f"Sign-in request {opened} opened in your browser. Do not paste or reload it.", flush=True)
        except Exception:
            print("Browser launch uncertain. Check open tabs before retrying.", file=sys.stderr)


NEW_WINDOW = re.compile(r"firefox|librewolf|waterfox|zen|chrom|brave|vivaldi|edge|opera", re.I)


def default_browser():
    """The default browser's command when it is one that knows --new-window, else None."""
    name = subprocess.run(["xdg-settings", "get", "default-web-browser"], capture_output=True,
                          text=True, timeout=5).stdout.strip()
    if not re.fullmatch(r"[\w.@+-]+\.desktop", name) or not NEW_WINDOW.search(name):
        return None
    home = os.environ.get("XDG_DATA_HOME") or os.path.expanduser("~/.local/share")
    shared = os.environ.get("XDG_DATA_DIRS") or "/usr/local/share:/usr/share"
    for folder in [home, *shared.split(":")]:
        try:
            with open(os.path.join(folder, "applications", name), encoding="utf-8") as entry:
                lines = entry.read().splitlines()
        except OSError:
            continue
        # The first Exec is the main entry's. Drop field codes (%u) and flatpak's @@ marks.
        command = next((line[5:] for line in lines if line.startswith("Exec=")), "")
        return [word for word in shlex.split(command) if not re.fullmatch(r"%\w|@@u?", word)] or None
    return None


def open_url(url):
    """Open a checked sign-in page on this computer, in a new window when the browser can."""
    if sys.platform == "darwin":
        subprocess.run(["open", url], check=True, timeout=10, **QUIET)
        return
    try:
        browser = default_browser()
    except (OSError, ValueError, subprocess.TimeoutExpired):
        browser = None
    if browser:
        try:
            subprocess.Popen([*browser, "--new-window", url], start_new_session=True, **QUIET)
            return
        except OSError:
            pass
    try:
        portal(url)
    except Exception:
        subprocess.run(["xdg-open", url], check=True, timeout=10, **QUIET)


# Browsers print the addresses they open. Nothing of theirs reaches this terminal.
QUIET = {"stdin": subprocess.DEVNULL, "stdout": subprocess.DEVNULL, "stderr": subprocess.DEVNULL}


def portal(url):
    from gi.repository import Gio, GLib
    bus = Gio.bus_get_sync(Gio.BusType.SESSION, None)
    bus.call_sync("org.freedesktop.portal.Desktop", "/org/freedesktop/portal/desktop",
                  "org.freedesktop.portal.OpenURI", "OpenURI",
                  GLib.Variant("(ssa{sv})", ("", url, {})), None,
                  Gio.DBusCallFlags.NONE, 5000, None)


def viewer_argv(viewer, directory):
    """The viewer sends this computer's clipboard so paste works in the app. SWYTCHDRIVE_CLIPBOARD=off
    keeps it here. The mouse selection (primary) is never sent."""
    send = 0 if os.environ.get("SWYTCHDRIVE_CLIPBOARD") == "off" else 1
    return [viewer, f"-SendClipboard={send}", "-SendPrimary=0", "-AcceptClipboard=1",
            os.path.join(directory, "vnc")]


def run_viewer(argv):
    """Run the viewer until it closes. Ctrl+C, Ctrl+Z, a closed terminal or kill end it too.

    The viewer gets its own session, so keys typed here reach only this process. A Ctrl+Z that
    reached the viewer would stop it and leave a frozen window open.
    """
    catch_stop_keys()
    viewer = subprocess.Popen(argv, start_new_session=True)
    try:
        return viewer.wait()
    except Interrupted as why:
        print(f"\n{why}: closing the viewer. The app keeps running on the server.", flush=True)
        viewer.terminate()
        try:
            viewer.wait(timeout=3)
        except subprocess.TimeoutExpired:
            viewer.kill()
            viewer.wait()
        return 130


class Interrupted(Exception):
    pass


def wait_for_key():
    """Browser view: nothing to run here, so hold the tunnel until a key or a closed terminal."""
    catch_stop_keys()
    try:
        input("Press Enter, Ctrl+C or Ctrl+Z to close the tunnel. The app keeps running on the server. ")
    except (Interrupted, EOFError):
        print("\nClosing the tunnel. The app keeps running on the server.", flush=True)
    return 0


STOP_NAMES = {signal.SIGINT: "Ctrl+C", signal.SIGTSTP: "Ctrl+Z",
              signal.SIGTERM: "Stop request", signal.SIGHUP: "Terminal closed"}


def catch_stop_keys():
    def stop(signum, _frame):
        raise Interrupted(STOP_NAMES[signum])
    for signum in STOP_NAMES:
        signal.signal(signum, stop)


def main(directory, viewer, host="swytch-vm", *_):
    """viewer "-" means the browser view is open and only the sign-in handoff runs here."""
    catch_stop_keys()
    show = wait_for_key if viewer == "-" else lambda: run_viewer(viewer_argv(viewer, directory))
    if not host[:1].isalnum() or not all(c.isalnum() or c in "._@-" for c in host):
        print("Invalid SSH host alias.", file=sys.stderr)
        return 2
    channel = subprocess.Popen(["ssh", "-S", directory + "/socket", "-o", "ProxyCommand=false",
                                "-T", "--", host, REMOTE], stdin=subprocess.PIPE,
                               stdout=subprocess.PIPE, stderr=subprocess.DEVNULL)
    try:
        if select.select([channel.stdout], [], [], 8)[0] and channel.stdout.readline(16) == b"ready\n":
            print("Sign-in pages will open in this computer's browser. Approve only sign-ins you started.", flush=True)
            threading.Thread(target=relay, args=(channel.stdout, open_url), daemon=True).start()
        else:
            print("Sign-in pages cannot open by themselves. Copy the link the app shows.", file=sys.stderr)
        return show()
    finally:
        channel.stdin.close()
        try:
            channel.wait(timeout=3)
        except subprocess.TimeoutExpired:
            channel.kill()
            channel.wait()


if __name__ == "__main__":
    try:
        sys.exit(main(*sys.argv[1:]))
    except (KeyboardInterrupt, Interrupted):
        sys.exit(130)
