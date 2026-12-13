#!/usr/bin/env bash
# Set up a fresh Ubuntu server to run the SwytchDrive desktop app, viewed over an SSH tunnel.
# Run it on the server as your normal user (it uses sudo where needed):
#   curl -fsSLO https://raw.githubusercontent.com/TTox-Tech/SwytchDrive/main/scripts/vm-setup.sh
#   bash vm-setup.sh
# Safe to run again: each step checks whether it is already done.
set -euo pipefail

IMAGE=${SWYTCHDRIVE_IMAGE:-ghcr.io/ttox-tech/swytchdrive-desktop:latest}
NAME=swytchdrive-desktop
SWAP_GB=${SWAP_GB:-2}

step() { printf '\n== %s\n' "$*"; }

step "1/5 Update the system"
sudo apt-get update
sudo DEBIAN_FRONTEND=noninteractive apt-get -y upgrade

step "2/5 Install Podman and tmux"
sudo DEBIAN_FRONTEND=noninteractive apt-get install -y podman tmux

step "3/5 Swap file (${SWAP_GB} GB), so a 2 GB server doesn't kill the app under load"
if swapon --show=NAME --noheadings | grep -q '^/swapfile$'; then
  echo "swap already on"
else
  [ -f /swapfile ] || sudo fallocate -l "${SWAP_GB}G" /swapfile
  sudo chmod 600 /swapfile
  sudo mkswap /swapfile >/dev/null
  sudo swapon /swapfile
  grep -q '^/swapfile ' /etc/fstab || echo '/swapfile none swap sw 0 0' | sudo tee -a /etc/fstab >/dev/null
fi
# Keep the app in memory; use swap only when RAM is really short.
echo 'vm.swappiness=10' | sudo tee /etc/sysctl.d/99-swytchdrive.conf >/dev/null
sudo sysctl -q --system

step "4/5 Download the app image (built and scanned by CI)"
podman pull "$IMAGE"

step "5/5 Start the app"
if podman container exists "$NAME"; then
  podman start "$NAME" >/dev/null
  echo "started the existing container (your data and passphrase are unchanged)"
else
  read -rsp "Choose a SwytchDrive passphrase (encrypts tokens and job state; keep it safe): " SWYTCHDRIVE_PASSPHRASE; echo
  [ -n "$SWYTCHDRIVE_PASSPHRASE" ] || { echo "empty passphrase"; exit 1; }
  export SWYTCHDRIVE_PASSPHRASE
  podman run -d --name "$NAME" -p 127.0.0.1:5901:5901 \
    --read-only --cap-drop=all --security-opt no-new-privileges --memory 1g \
    -e SWYTCHDRIVE_GEOMETRY=1280x800 -e SWYTCHDRIVE_PASSPHRASE \
    -v swytchdrive:/data "$IMAGE" >/dev/null
fi
sleep 3
# Keep the container running after you log out.
loginctl enable-linger "$USER" 2>/dev/null || true

cat <<EOF

Done. The app is running on this server, reachable only on 127.0.0.1:5901.
VNC password: $(podman exec "$NAME" cat /data/.vnc/password.txt 2>/dev/null || echo "not ready yet; run: podman exec $NAME cat /data/.vnc/password.txt")

On your Pi or PC:
  ssh -N -L 5901:127.0.0.1:5901 <this server>     # leave it open
  then open a VNC viewer at localhost:5901 and type the password above.

Every day:  podman start $NAME  /  podman stop $NAME
Update:     podman pull $IMAGE && podman rm -f $NAME && bash vm-setup.sh   (data stays in the volume)
EOF
