#!/usr/bin/env bash
# Set up a fresh Ubuntu server to run the SwytchDrive desktop app, viewed over an SSH tunnel
# with a VNC viewer (port 5901) or a browser (port 6080).
# Run it on the server as your normal user (it uses sudo where needed):
#   curl -fsSLO https://raw.githubusercontent.com/swytchcodehq/swytchdrive/main/scripts/vm-setup.sh
#   bash vm-setup.sh
# Safe to run again: each step checks whether it is already done.
set -euo pipefail

# conmon outlives the launcher. Never let it inherit either setup lock.
podman() { command podman "$@" 8>&- 9>&-; }

IMAGE=${SWYTCHDRIVE_IMAGE:-ghcr.io/swytchcodehq/swytchdrive-desktop:latest}
NAME=swytchdrive-desktop
SWAP_GB=${SWAP_GB:-2}

step() { printf '\n== %s\n' "$*"; }

# OPS-3: run only an image pulled by digest. With cosign available, the digest is the one a
# valid keyless signature names, made by this repository's container workflow on main or a
# version tag. Without cosign the registry's digest is pinned and the missing check is said;
# SWYTCHDRIVE_REQUIRE_SIGNED=1 refuses that. Prints repo@sha256:...
SIGNER='^https://github\.com/swytchcodehq/[Ss]wytch[Dd]rive/\.github/workflows/container\.yml@refs/(heads/main|tags/v[0-9][0-9.]*)$'

# F-162: so the check above always runs, fetch a pinned cosign when the server has none. Same
# version and SHA-256 as the cosign-installer step CI signs with (sigstore/cosign-installer
# v4.1.4, bootstrap v3.1.5). It lives in ~/.local/lib/swytchdrive, needs no sudo, and is
# hashed again before every use. SWYTCHDRIVE_COSIGN_INSTALL=0 skips the download.
COSIGN_VERSION=v3.1.5
declare -A COSIGN_SHA=(
  [amd64]=912502def4baf810eaf36b210a4f51e1da214f9f6d664e2a9a2154cfc67ee0d6
  [arm64]=516893301e9ec0f2594edfcf8f943ec3b3ba96f3aad2b507eff2b71e644e5fca
)
COSIGN_LOCAL=$HOME/.local/lib/swytchdrive/cosign
cosign_bin() {
  local arch want url tmp
  if type -P cosign >/dev/null; then type -P cosign; return; fi
  case $(uname -m) in x86_64) arch=amd64 ;; aarch64|arm64) arch=arm64 ;; *) return 1 ;; esac
  want=${COSIGN_SHA[$arch]}
  url=https://github.com/sigstore/cosign/releases/download/$COSIGN_VERSION/cosign-linux-$arch
  # Tests and offline mirrors only: "URL SHA256" replaces both together.
  if [[ -n ${SWYTCHDRIVE_COSIGN_PIN:-} ]]; then read -r url want <<<"$SWYTCHDRIVE_COSIGN_PIN"; fi
  if [[ -x $COSIGN_LOCAL ]] && [[ $(sha256sum "$COSIGN_LOCAL" | cut -d' ' -f1) == "$want" ]]; then echo "$COSIGN_LOCAL"; return; fi
  [[ ${SWYTCHDRIVE_COSIGN_INSTALL:-1} != 0 ]] || return 1
  mkdir -p "${COSIGN_LOCAL%/*}"
  tmp=$(mktemp "$COSIGN_LOCAL.XXXXXX")
  if curl -fsSL --retry 3 --proto =https -o "$tmp" "$url" && [[ $(sha256sum "$tmp" | cut -d' ' -f1) == "$want" ]]; then
    chmod 0755 "$tmp" && mv -f "$tmp" "$COSIGN_LOCAL"
    echo "Installed cosign $COSIGN_VERSION (SHA-256 checked) in ${COSIGN_LOCAL%/*}." >&2
    echo "$COSIGN_LOCAL"
  else
    rm -f "$tmp"
    echo "Could not fetch cosign $COSIGN_VERSION with the expected SHA-256." >&2
    return 1
  fi
}

pull_pinned() {
  local ref=$1 repo=${1%:*} digest out arch=() cosign
  [[ -z ${2:-} ]] || arch=(--arch "$2")
  if cosign=$(cosign_bin); then
    out=$("$cosign" verify --certificate-identity-regexp "$SIGNER" \
      --certificate-oidc-issuer https://token.actions.githubusercontent.com "$ref" 2>/dev/null) ||
      { echo "The signature on $ref does not check out. Not using it." >&2; return 1; }
    digest=$(python3 -c 'import json, sys
found = {s["critical"]["image"]["docker-manifest-digest"] for s in json.load(sys.stdin)}
assert len(found) == 1
print(found.pop())' <<<"$out") || { echo "The signatures on $ref name more than one image." >&2; return 1; }
  else
    [[ ${SWYTCHDRIVE_REQUIRE_SIGNED:-0} != 1 ]] || { echo "SWYTCHDRIVE_REQUIRE_SIGNED=1 needs cosign, which is not installed." >&2; return 1; }
    echo "Signature not checked: cosign is not available (docs/DEPLOY-VM.md). Pinning the registry's digest." >&2
    podman pull -q "${arch[@]}" "$ref" >/dev/null
    digest=$(podman image inspect --format '{{.Digest}}' "$ref")
  fi
  [[ $digest =~ ^sha256:[0-9a-f]{64}$ ]] || { echo "No image digest for $ref." >&2; return 1; }
  podman pull -q "${arch[@]}" "$repo@$digest" >/dev/null
  echo "$repo@$digest"
}

# Only upgrade the standard deployment, in place, as its original rootless user.
mode=${1:---update}
case "$mode" in
  --status|--check|--update|--demo|--rollback) ;;
  # For the demo launcher: verify and pull one image, print its pinned reference, change nothing else.
  --pin) [[ -n ${2:-} ]] || exit 2; pull_pinned "$2" "${3:-}"; exit ;;
  *) echo "Usage: bash vm-setup.sh [--status|--check|--update|--demo|--rollback]" >&2; exit 2 ;;
esac

# The opener passes sign-in links to the client. Keep the mounted copy at this checkout's version.
opener=$HOME/.local/lib/swytchdrive/demo-xdg-open
refresh_opener() {
  local fresh
  fresh=$(dirname -- "$0")/demo-xdg-open
  [[ ! -r $fresh ]] || cmp -s -- "$fresh" "$opener" || install -Dm755 -- "$fresh" "$opener"
}

# The passphrase goes in as a file only the app's user can read, never as a container setting:
# those show in "podman inspect" and stay on disk with every old container. Podman copies the
# secret into the new container, so its own copy is removed right after.
SECRET=swytchdrive-passphrase
drop_secret() { podman secret rm "$SECRET" >/dev/null 2>&1 || true; }

browser_mount=()
launch() {
  local pass=(-e SWYTCHDRIVE_PASSPHRASE) status=0
  if [[ $(podman image inspect --format '{{index .Labels "tech.ttox.swytchdrive.passphrase-file"}}' "$1" 2>/dev/null) == 1 ]]; then
    drop_secret
    printf %s "$SWYTCHDRIVE_PASSPHRASE" | podman secret create "$SECRET" - >/dev/null || return 1
    pass=(--secret "$SECRET,uid=10001,gid=10001,mode=0400" -e "SWYTCHDRIVE_PASSPHRASE_FILE=/run/secrets/$SECRET")
  else
    echo "This older image keeps the passphrase in the container's settings." >&2
  fi
  podman run -d --name "$NAME" -p 127.0.0.1:5901:5901 -p 127.0.0.1:6080:6080 \
    --read-only --cap-drop=all --security-opt no-new-privileges --memory 1g \
    -e SWYTCHDRIVE_GEOMETRY=1280x800 "${pass[@]}" \
    "${browser_mount[@]}" -v swytchdrive:/data "$1" >/dev/null || status=1
  drop_secret
  return "$status"
}

# One previous container stays for --rollback. Older ones held the passphrase and an image each.
# The data is in the volume, which this never touches.
clean_old() {
  local old image
  { podman ps -a --format '{{.Names}}' | grep -E "^$NAME-(history|failed)-[0-9]+\$" || true; } | while read -r old; do
    image=$(podman inspect --format '{{.Image}}' "$old")
    podman rm "$old" >/dev/null || continue
    podman rmi "$image" >/dev/null 2>&1 || true   # still used by another container: kept
    echo "Removed the old container $old."
  done
}

healthy() {
  local attempt
  for attempt in {1..30}; do
    if podman top "$NAME" comm | grep -q '^swytchdrive-app' &&
       [[ $(timeout 2 bash -c 'exec 3<>/dev/tcp/127.0.0.1/5901; head -c 3 <&3' 2>/dev/null || true) == RFB ]]; then
      return 0
    fi
    sleep 1
  done
  return 1
}

# Serialize replacements even after the writer lock is released for the new app.
exec 9>"${XDG_RUNTIME_DIR:-$HOME}/.swytchdrive-vm.lock"
flock -n 9 || { echo "Another setup or update is running."; exit 1; }

if type -P podman >/dev/null && podman container exists "$NAME"; then
  current=$(podman inspect --format '{{.Image}}' "$NAME")
  echo "Current image $current"
  [[ $mode != --status ]] || exit 0
  if [[ $mode == --rollback ]]; then
    IMAGE=$(podman inspect --format '{{.Image}}' "$NAME-previous")
  else
    if [[ ${SWYTCHDRIVE_LOCAL_IMAGE:-0} != 1 ]]; then IMAGE=$(pull_pinned "$IMAGE"); fi
  fi
  target=$(podman image inspect --format '{{.Id}}' "$IMAGE")
  echo "Target image $target"
  [[ $mode != --check ]] || exit 0
  if [[ $mode != --demo && ${target#sha256:} == "${current#sha256:}" ]]; then
    echo "Same image. No replacement required."
    if [[ $(podman inspect --format '{{.State.Running}}' "$NAME") != true ]]; then podman start "$NAME"; fi
    exit 0
  fi
  volume=$(podman inspect --format '{{range .Mounts}}{{if eq .Destination "/data"}}{{.Name}}{{end}}{{end}}' "$NAME")
  [[ $volume == swytchdrive ]] || { echo "Nonstandard /data volume. Update manually."; exit 1; }
  replace=0
  if [[ ${target#sha256:} != "${current#sha256:}" ]]; then replace=1; fi
  if [[ $mode == --demo ]]; then
    refresh_opener
    if [[ -x $opener ]]; then
      browser_mount=(-v "$opener:/usr/local/bin/xdg-open:ro")
      mounted=$(podman inspect --format '{{range .Mounts}}{{if eq .Destination "/usr/local/bin/xdg-open"}}{{.Source}}{{end}}{{end}}' "$NAME")
      if [[ $mounted != "$opener" ]]; then replace=1; fi
    fi
    if [[ $(podman inspect --format '{{.State.Running}}' "$NAME") != true ]]; then podman start "$NAME"; fi
    [[ $(podman port "$NAME" 5901/tcp) == 127.0.0.1:5901 ]] || { echo "Unexpected VNC binding."; exit 1; }
    # Containers from before the browser view have no 6080 binding. Ports are fixed at creation.
    if [[ $(podman port "$NAME" 6080/tcp 2>/dev/null) != 127.0.0.1:6080 ]]; then replace=1; fi
  fi
  # The initial read-only browser mount also requires container replacement.
  if (( replace )); then
    echo "Close sign-in windows and back up the volume first. Rollback restores the image only."
    if [[ $(podman inspect --format '{{.State.Running}}' "$NAME") != true ]]; then
      echo "Start the current container to verify the passphrase before replacement."; exit 1
    fi
    verified=0
    for _ in 1 2 3; do
      read -rsp "Existing SwytchDrive passphrase (nothing shows while you type): " SWYTCHDRIVE_PASSPHRASE || { echo; break; }
      echo
      if [[ -z $SWYTCHDRIVE_PASSPHRASE ]]; then echo "Nothing was typed."; continue; fi
      if printf '%s\n' "$SWYTCHDRIVE_PASSPHRASE" | podman exec -i "$NAME" sh -c 'IFS= read -r supplied && [ "$supplied" = "${SWYTCHDRIVE_PASSPHRASE:-$(cat "$SWYTCHDRIVE_PASSPHRASE_FILE" 2>/dev/null)}" ]'; then verified=1; break; fi
      echo "That is not the passphrase of the running app."
    done
    (( verified )) || { echo "Could not verify passphrase. No changes made."; exit 1; }
    export SWYTCHDRIVE_PASSPHRASE
  fi
  # First use must create this file as the app UID, not the host namespace root.
  podman exec "$NAME" sh -c 'umask 077; test -d "$SWYTCHDRIVE_HOME" && : >>"$SWYTCHDRIVE_HOME/writer.lock"'
  mount=$(podman volume inspect --format '{{.Mountpoint}}' "$volume")
  # Hold the same Linux flock as Rust Lease until the old process is gone.
  coproc GUARD { podman unshare flock -n "$mount/swytchdrive/writer.lock" sh -c 'echo locked; read -r release'; }
  if ! read -rt 10 -u "${GUARD[0]}" result || [[ $result != locked ]]; then
    echo "Writer busy or lock unavailable. Leaving the current app running."; exit 1
  fi
  guard_in=${GUARD[1]}
  backup="$NAME-backup-$(date +%s)"
  podman stop "$NAME"
  if (( ! replace )); then
    echo release >&"$guard_in"
    podman start "$NAME"
    healthy || { echo "Restarted desktop failed its health check."; exit 1; }
    exit 0
  fi
  if ! podman rename "$NAME" "$backup"; then podman start "$NAME"; exit 1; fi
  echo release >&"$guard_in"
  if launch "$target" && healthy; then
    if podman container exists "$NAME-previous"; then
      podman rename "$NAME-previous" "$NAME-history-$(date +%s)"
    fi
    podman rename "$backup" "$NAME-previous"
    clean_old
    echo "Updated. Previous container retained. VNC on localhost:5901, browser view on localhost:6080."
    exit 0
  fi
  echo "Replacement failed its startup check. Restoring previous container." >&2
  if podman container exists "$NAME"; then
    podman stop "$NAME"
    podman rename "$NAME" "$NAME-failed-$(date +%s)"
  fi
  podman rename "$backup" "$NAME"
  podman start "$NAME"
  healthy || echo "Check the restored container manually." >&2
  exit 1
fi
# A first demo must never initialize over an orphaned or inaccessible data volume.
if [[ $mode == --demo ]]; then
  type -P podman >/dev/null || { echo "Podman is required."; exit 1; }
  if podman volume exists swytchdrive; then
    echo "Existing data without the standard container. Restore the original deployment first."
    exit 1
  else
    [[ $? == 1 ]] || { echo "Cannot check the data volume."; exit 1; }
  fi
  read -rp "Create a new local swytchdrive volume and loopback-only desktop? [y/N] " answer
  [[ $answer == y || $answer == Y ]] || exit 1
  read -rsp "Choose a SwytchDrive passphrase (keep it safe): " SWYTCHDRIVE_PASSPHRASE; echo
  [[ -n $SWYTCHDRIVE_PASSPHRASE ]] || exit 1
  read -rsp "Confirm passphrase: " confirmation; echo
  [[ $confirmation == "$SWYTCHDRIVE_PASSPHRASE" ]] || { echo "Passphrases differ."; exit 1; }
  unset confirmation
  export SWYTCHDRIVE_PASSPHRASE
  refresh_opener
  if [[ -x $opener ]]; then browser_mount=(-v "$opener:/usr/local/bin/xdg-open:ro"); fi
  podman volume create swytchdrive >/dev/null
  launch "$IMAGE"
  healthy || { echo "Desktop or VNC startup failed. Inspect the retained container and volume."; exit 1; }
  exit 0
fi
[[ $# == 0 ]] || { echo "No standard desktop container found."; exit 1; }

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
if [[ ${SWYTCHDRIVE_LOCAL_IMAGE:-0} != 1 ]]; then IMAGE=$(pull_pinned "$IMAGE"); fi

step "5/5 Start the app"
read -rsp "Choose a SwytchDrive passphrase (keep it safe): " SWYTCHDRIVE_PASSPHRASE; echo
[[ -n $SWYTCHDRIVE_PASSPHRASE ]] || exit 1
export SWYTCHDRIVE_PASSPHRASE
launch "$IMAGE"
healthy || { echo "Desktop or VNC startup failed."; exit 1; }
# Keep the container running after you log out.
loginctl enable-linger "$USER" 2>/dev/null || true

cat <<EOF

Done. The app is running on this server, reachable only on 127.0.0.1:5901 (VNC)
and 127.0.0.1:6080 (browser view).
VNC password: $(podman exec "$NAME" cat /data/.vnc/password.txt 2>/dev/null || echo "not ready yet; run: podman exec $NAME cat /data/.vnc/password.txt")

On your computer (any OS with ssh and a browser):
  ssh -N -L 6080:127.0.0.1:6080 <this server>     # leave it open
  then open http://localhost:6080/ and type the password above.
Or with a VNC viewer: ssh -N -L 5901:127.0.0.1:5901 <this server>, then localhost:5901.

Every day:  podman start $NAME  /  podman stop $NAME
Update:     bash vm-setup.sh --update   (data stays in the volume)
EOF
