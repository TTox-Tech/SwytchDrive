#!/bin/sh
# Start a VNC display with only the SwytchDrive window on it.
# VNC listens on port 5901 inside the container, and a browser view of it on 6080. Publish both
# on the host's 127.0.0.1 only and reach them through an SSH tunnel. The VNC password is
# required on both (made on first start).
set -eu
umask 077
mkdir -p "$HOME/.vnc"
if [ ! -s "$HOME/.vnc/passwd" ]; then
  # VNC reads only 8 characters, so each one is a letter or digit that can't be mistaken for another.
  pass=$(head -c 512 /dev/urandom | LC_ALL=C tr -dc 'A-HJ-NP-Za-km-z2-9' | cut -c1-8)
  printf '%s\n' "$pass" | vncpasswd -f > "$HOME/.vnc/passwd"
  printf '%s\n' "$pass" > "$HOME/.vnc/password.txt"
  echo "New VNC password saved in the volume. Show it with:"
  echo "  podman exec swytchdrive-desktop cat /data/.vnc/password.txt"
fi
# The display accepts only programs that hold this cookie. The agent runs as the same user but
# can't read the volume, so it can't watch the window or type into it.
export XAUTHORITY="$HOME/.vnc/Xauthority"
cookie=$(head -c 16 /dev/urandom | od -An -v -to1 | tr -d '\n' | sed 's/  */\\/g')
# One entry in the Xauthority format: any host, display "", name (18 bytes), key (16 bytes).
printf "\\377\\377\\000\\000\\000\\000\\000\\022MIT-MAGIC-COOKIE-1\\000\\020$cookie" > "$XAUTHORITY"
Xvnc :1 -auth "$XAUTHORITY" -geometry "${SWYTCHDRIVE_GEOMETRY:-1100x780}" -depth 24 -rfbport 5901 \
  -SecurityTypes VncAuth -PasswordFile "$HOME/.vnc/passwd" -AlwaysShared=0 -NeverShared=1 \
  -AcceptSetDesktopSize=1 -nolisten tcp &
vnc=$!
# Browser view: static noVNC page plus a WebSocket bridge that can only reach this VNC display.
web=
if [ -x /opt/webvnc/venv/bin/websockify ]; then
  /opt/webvnc/venv/bin/websockify --web /opt/webvnc/www 6080 127.0.0.1:5901 >/dev/null 2>&1 &
  web=$!
fi
trap 'kill "$vnc" $web 2>/dev/null' EXIT INT TERM
i=0; while [ ! -e /tmp/.X11-unix/X1 ] && [ $i -lt 50 ]; do sleep 0.1; i=$((i+1)); done
# Keep the window up: if it is closed, open it again. A move in progress continues from its
# journal either way.
while kill -0 "$vnc" 2>/dev/null; do
  SWYTCHDRIVE_FIT_VNC=1 dbus-run-session --config-file=/etc/swytchdrive/session-bus.conf -- swytchdrive-app || true
  sleep 1
done
