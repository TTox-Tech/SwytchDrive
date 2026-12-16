#!/bin/sh
# Start a VNC display with only the SwytchDrive window on it.
# VNC listens on port 5901 inside the container; publish it on the host's 127.0.0.1 only and
# reach it through an SSH tunnel. A VNC password is required as well (made on first start).
set -eu
umask 077
mkdir -p "$HOME/.vnc"
if [ ! -s "$HOME/.vnc/passwd" ]; then
  pass=$(head -c 12 /dev/urandom | od -An -tx1 | tr -d ' \n' | cut -c1-8) # VNC uses 8 chars
  printf '%s\n' "$pass" | vncpasswd -f > "$HOME/.vnc/passwd"
  printf '%s\n' "$pass" > "$HOME/.vnc/password.txt"
  echo "New VNC password saved in the volume. Show it with:"
  echo "  podman exec swytchdrive-desktop cat /data/.vnc/password.txt"
fi
Xvnc :1 -geometry "${SWYTCHDRIVE_GEOMETRY:-1100x780}" -depth 24 -rfbport 5901 \
  -SecurityTypes VncAuth -PasswordFile "$HOME/.vnc/passwd" -AlwaysShared=0 -NeverShared=1 \
  -AcceptSetDesktopSize=1 -nolisten tcp &
vnc=$!
trap 'kill "$vnc" 2>/dev/null' EXIT INT TERM
i=0; while [ ! -e /tmp/.X11-unix/X1 ] && [ $i -lt 50 ]; do sleep 0.1; i=$((i+1)); done
# Keep the window up: if it is closed, open it again. A move in progress continues from its
# journal either way.
while kill -0 "$vnc" 2>/dev/null; do
  SWYTCHDRIVE_FIT_VNC=1 dbus-run-session -- swytchdrive-app || true
  sleep 1
done
