#!/usr/bin/env bash
# Linux native first-run smoke. Requires Xvfb, Openbox, xdotool and Python GDK 3.
set -euo pipefail
profile=$(mktemp -d)
trap 'rm -rf -- "$profile"' EXIT
env -i HOME="$profile" XDG_RUNTIME_DIR="$profile" PATH="$PATH" LANG=C.UTF-8 \
  LD_LIBRARY_PATH="${LD_LIBRARY_PATH:-}" XDG_DATA_DIRS="${XDG_DATA_DIRS:-/usr/share}" \
  SWYTCHDRIVE_HOME="$profile/data" SWYTCHDRIVE_SWY=/usr/bin/false \
  SWYTCHDRIVE_PASSPHRASE=smoke-only GDK_BACKEND=x11 \
  xvfb-run -a -s '-screen 0 1920x1080x24 -nolisten tcp' dbus-run-session -- bash -eu -s -- "$@" <<'INNER'
openbox &
wm=$!
if [ "${1:-}" = --vnc ]; then
    umask 077
    mcookie|vncpasswd -f >"$HOME/pass"
    cookie=$(mcookie)
    touch "$HOME/auth"
    printf 'add :77 . %s\n' "$cookie" | xauth -f "$HOME/auth"
    Xvnc -displayfd 3 -auth "$HOME/auth" -geometry 1100x780 -depth 24 -rfbport -1 -rfbunixpath "$HOME/vnc" -SecurityTypes VncAuth -PasswordFile "$HOME/pass" -AcceptSetDesktopSize=1 -nolisten tcp 3>"$HOME/display" &
    vnc=$!
    trap 'kill "$wm" "$vnc" ${app:-} ${view:-} 2>/dev/null || true' EXIT
    for i in {1..50}; do [ -s "$HOME/display" ] && break; sleep .1; done
    screen=:$(cat "$HOME/display")
    printf 'add %s . %s\n' "$screen" "$cookie" | xauth -f "$HOME/auth"
    remote(){ env DISPLAY="$screen" XAUTHORITY="$HOME/auth" "$@"; }
    SWYTCHDRIVE_FIT_VNC=1 remote target/debug/swytchdrive-app &
    app=$!
    sleep 3
    window=$(remote xdotool search --onlyvisible --name SwytchDrive|head -1)
    check_size() {
        local size actual
        size=$(remote xdotool getdisplaygeometry)
        actual=$(remote xdotool getwindowgeometry "$window" | awk '/Geometry:/ {print $2}')
        echo "Desktop $size, app $actual"
        test "$actual" = "${size/ /x}"
        if [ "$1" = add ]; then
            test "$actual" = 1920x${actual#*x}
        else
            test "$actual" = 1100x780
        fi
    }
    check_size remove
    vncviewer -passwd "$HOME/pass" -SendClipboard=0 -SendPrimary=0 -AcceptClipboard=0 "$HOME/vnc" &
    view=$!
    sleep 2
    viewer=$(xdotool search --onlyvisible --pid "$view" --name TigerVNC|head -1)
    test -n "$viewer"
    for state in add remove add remove; do
     xdotool windowstate --$state MAXIMIZED_VERT "$viewer" windowstate --$state MAXIMIZED_HORZ "$viewer"
     sleep 2
     kill -0 "$view"
     check_size "$state"
    done
    exit 0
fi
target/debug/swytchdrive-app &
app=$!
trap 'kill "$app" "$wm" 2>/dev/null || true' EXIT
win=$(timeout 15 xdotool search --sync --onlyvisible --pid "$app" --name SwytchDrive | head -1)
python3 - "$win" <<'PY'
import gi, sys, time, subprocess
gi.require_version("Gdk", "3.0")
gi.require_version("GdkX11", "3.0")
from gi.repository import Gdk, GdkX11
display = Gdk.Display.get_default()
window = GdkX11.X11Window.foreign_new_for_display(display, int(sys.argv[1]))
time.sleep(2)
def geometry():
    return subprocess.check_output(["xdotool","getwindowgeometry","--shell",sys.argv[1]], text=True)
def frame():
    return Gdk.pixbuf_get_from_window(window,0,0,width,height).get_pixels()
print(geometry(), flush=True)
for maximize in [True,False]*5:
    start = time.monotonic()
    (window.maximize if maximize else window.unmaximize)()
    display.flush()
    while ("WIDTH=1920" if maximize else "WIDTH=1280") not in geometry():
        if time.monotonic()-start > 4:
            raise RuntimeError(geometry())
        time.sleep(.05)
    width,height = [int(line.split("=")[1]) for line in geometry().splitlines() if line.startswith(("WIDTH=", "HEIGHT="))]
    time.sleep(.4)
    before = frame()
    subprocess.run(["xdotool","key","Tab" if maximize else "shift+Tab"],check=True)
    while before == frame():
        if time.monotonic()-start > 4:
            raise RuntimeError("No visible keyboard response")
        time.sleep(.05)
    print("maximize" if maximize else "restore", round(time.monotonic()-start,2), flush=True)
PY
INNER
