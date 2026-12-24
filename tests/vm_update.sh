#!/usr/bin/env bash
# Exercise the updater without Podman, a real volume or a host package install.
set -euo pipefail
cd "$(dirname "$0")/.."
T=$(mktemp -d)
trap 'rm -rf "$T"' EXIT
export XDG_RUNTIME_DIR="$T" HOME="$T"
export TRACE="$T/events"
# Nothing here downloads cosign unless a test asks for it (F-162).
export SWYTCHDRIVE_COSIGN_INSTALL=0
cat > "$T/podman" <<'STUB'
#!/usr/bin/env bash
for fd in 8 9; do
  case $(readlink "/proc/$$/fd/$fd") in
    *.swytchdrive-*.lock) echo "inherited setup lock" >&2; exit 1 ;;
  esac
done
echo "$*" >> "$TRACE"
case $1 in
  port) if [[ $3 == 6080/tcp ]]; then echo "${WEB_BINDING-127.0.0.1:6080}"; else echo "${BINDING:-127.0.0.1:5901}"; fi ;;
  container) [[ ${EMPTY:-0} == 0 && $3 == swytchdrive-desktop ]] ;;
  inspect)
    case $3 in
      *Running*) echo true ;;
      *xdg-open*) echo "${MOUNTED:-}" ;;
      *Mounts*) echo swytchdrive ;;
      *) echo current ;;
    esac ;;
  image) if [[ $* == *passphrase-file* ]]; then echo "${LABEL-1}"; elif [[ $* == *Digest* ]]; then echo "sha256:$(printf %064d 0)"; else echo "$TARGET"; fi ;;
  volume) if [[ $2 == exists ]]; then exit "${VOLUME_STATUS:-0}"; fi; echo /fake ;;
  exec) if [[ $2 == -i ]]; then read -r input; [[ $input == test ]]; fi ;;
  unshare) [[ $TARGET != busy && ${BUSY:-0} != 1 ]] || exit 1; echo locked; read -r release ;;
  secret) if [[ $2 == create ]]; then [[ $(cat) == test ]]; fi ;;
  ps) printf '%s\n' swytchdrive-desktop swytchdrive-desktop-previous ${OLD:-} ;;
  run) [[ $TARGET != broken ]] ;;
  top) echo swytchdrive-app ;;
  pull|stop|start|rename|rm|rmi) exit 0 ;;
  *) exit 1 ;;
esac
STUB
printf '#!/bin/sh\ncase "$*" in *6080*) echo HTTP/1.1 ;; *) echo RFB ;; esac\n' > "$T/timeout"
chmod +x "$T/podman" "$T/timeout"
export PATH="$T:$PATH"
check() {
  : > "$TRACE"
  TARGET=$1 bash scripts/vm-setup.sh "$2" <<< test
}
check fresh --check
! grep '^stop ' "$TRACE" || exit 1
check current --update
! grep '^stop ' "$TRACE" || exit 1
if check busy --update; then exit 1; fi
! grep '^stop ' "$TRACE" || exit 1
check fresh --update
grep -q '^run .*swytchdrive:/data fresh' "$TRACE"
grep -q '^rename .* swytchdrive-desktop-previous' "$TRACE"
# M18: the passphrase goes in as a secret file and its store entry is gone again afterwards.
grep -q '^run .*--secret swytchdrive-passphrase,uid=10001,gid=10001,mode=0400 ' "$TRACE"
! grep -Eq '^run .*-e SWYTCHDRIVE_PASSPHRASE( |=)' "$TRACE" || exit 1
[[ $(grep -E '^(secret|run) ' "$TRACE" | tail -1) == "secret rm swytchdrive-passphrase" ]]
# Only numbered leftovers of this container go. The previous one and anything else stay.
OLD="swytchdrive-desktop-history-17 swytchdrive-desktop-failed-9 swytchdrive-desktop-mine other" check fresh --update
[[ $(grep '^rm ' "$TRACE") == $'rm swytchdrive-desktop-history-17\nrm swytchdrive-desktop-failed-9' ]]
# An image from before this gets the variable, or it could not start.
LABEL= check fresh --rollback 2>/dev/null
grep -q '^run .*-e SWYTCHDRIVE_PASSPHRASE ' "$TRACE"
if check broken --update; then exit 1; fi
grep -q '^start swytchdrive-desktop$' "$TRACE"
# F-185: an empty or wrong passphrase is said and asked again. Three misses or a closed input change nothing.
: > "$TRACE"
TARGET=fresh bash scripts/vm-setup.sh --update <<< $'\nwrong\ntest' > "$T/again"
grep -q "Nothing was typed" "$T/again"; grep -q "not the passphrase" "$T/again"; grep -q '^run ' "$TRACE"
for input in $'\n\n\ntest' ''; do
  : > "$TRACE"
  if printf '%s' "$input" | TARGET=fresh bash scripts/vm-setup.sh --update > "$T/again"; then exit 1; fi
  grep -q "No changes made" "$T/again"
  ! grep -E '^(stop|run) ' "$TRACE" || exit 1
done
echo "PASS check, unchanged, lock refusal, replacement, failed launch recovery"
# The first demo run installs the opener from this checkout and mounts it, which needs a new container.
opener="$HOME/.local/lib/swytchdrive/demo-xdg-open"
check current --demo
cmp scripts/demo-xdg-open "$opener"
grep -Fq -- "-v $opener:/usr/local/bin/xdg-open:ro" "$TRACE"
export MOUNTED="$opener"
echo old > "$opener"
check current --demo
cmp scripts/demo-xdg-open "$opener"
[[ $(grep -E '^(stop|start) ' "$TRACE") == $'stop swytchdrive-desktop\nstart swytchdrive-desktop' ]]
if BUSY=1 check current --demo; then exit 1; fi
! grep '^stop ' "$TRACE" || exit 1
if BINDING=0.0.0.0:5901 check current --demo; then exit 1; fi
! grep '^stop ' "$TRACE" || exit 1
check fresh --demo
grep -q '^run .*swytchdrive:/data fresh' "$TRACE"
echo "PASS demo restart, busy writer, non-loopback refusal and image replacement"

# Simulate the SSH side with the same Podman stub. No real repository or credentials.
export HOME="$T/home" SSH_CONNECTION=fixture SHELL=/bin/bash TARGET=current
mkdir -p "$HOME/SwytchDrive/scripts" "$HOME/.local/lib/swytchdrive"
export MOUNTED="$HOME/.local/lib/swytchdrive/demo-xdg-open"
cp scripts/demo-xdg-open "$MOUNTED"
cp scripts/vm-setup.sh scripts/demo-xdg-open "$HOME/SwytchDrive/scripts/"
cp scripts/vm-setup.sh "$HOME/.local/lib/swytchdrive/"
sed 's|^source /etc/os-release$|ID=ubuntu; PRETTY_NAME=Ubuntu|' scripts/swytchdrive-demo > "$T/demo"
cat > "$T/git" <<'STUB'
#!/bin/bash
echo "git $*" >> "$TRACE"
case "$1" in
  branch) echo main ;;
  status) echo "${DIRTY:-}" ;;
  fetch|merge) exit 0 ;;
  rev-parse) echo abc123 ;;
  *) exit 1 ;;
esac
STUB
chmod +x "$T/git"
: > "$TRACE"
if DIRTY=changed bash "$T/demo" --check; then exit 1; fi
! grep -Eq '^(git fetch|pull|stop)' "$TRACE" || exit 1
bash "$T/demo" --check
grep -q '^git merge --ff-only FETCH_HEAD' "$TRACE"
grep -q '^pull -q --arch .*swytchdrive-desktop:abc123' "$TRACE"
grep -Eq '^pull -q --arch [a-z0-9]+ ghcr.io/swytchcodehq/swytchdrive-desktop@sha256:0{64}$' "$TRACE"
! grep -Eq '^(stop|exec .*password.txt)' "$TRACE" || exit 1
script -qec "bash $T/demo" /dev/null </dev/null
grep -q '^exec -d swytchdrive-desktop tigervncconfig -nowin' "$TRACE"
grep -q '^exec swytchdrive-desktop cat /data/.vnc/password.txt' "$TRACE"
grep -q '^port swytchdrive-desktop 6080/tcp' "$TRACE"
script -qec "bash $T/demo" "$T/out" </dev/null >/dev/null
grep -q 'LocalForward 6080 127.0.0.1:6080' "$T/out"
grep -q "Ctrl+Z is ignored here" "$T/out"
SWYTCHDRIVE_VIEW=vnc script -qec "bash $T/demo" "$T/out" </dev/null >/dev/null
! grep -q 'localhost:6080' "$T/out" || exit 1
if SWYTCHDRIVE_VIEW='browser:1;x' script -qec "bash $T/demo" /dev/null </dev/null >/dev/null; then exit 1; fi
if SWYTCHDRIVE_CLIPBOARD=maybe bash "$T/demo" --check; then exit 1; fi
echo "PASS dirty checkout, pinned image, preflight, VNC handoff and browser link"

opener="$HOME/.local/lib/swytchdrive/demo-xdg-open"
cp scripts/demo-xdg-open "$opener"
MOUNTED= check current --demo
grep -Fq -- "-v $opener:/usr/local/bin/xdg-open:ro" "$TRACE"
MOUNTED="$opener" check current --demo
grep -q '^start swytchdrive-desktop$' "$TRACE"
! grep '^run ' "$TRACE" || exit 1
python3 tests/demo_browser.py
# A container from before the browser view has no 6080 binding and must be recreated.
MOUNTED="$opener" WEB_BINDING= check current --demo
grep -q '^run .*127.0.0.1:6080:6080 ' "$TRACE"
echo "PASS first browser mount, same-image restart and browser port migration"

# No existing container. Check denial, orphaned data, failed inspection and first launch.
fresh_demo() {
  : > "$TRACE"
  EMPTY=1 VOLUME_STATUS=$1 SWYTCHDRIVE_IMAGE=current bash scripts/vm-setup.sh --demo <<< "$2"
}
for status in 0 125; do
  if fresh_demo "$status" $'y\ntest\ntest'; then exit 1; fi
  ! grep -Eq '^(volume create|run )' "$TRACE" || exit 1
done
for answer in n $'y\ntest\ndifferent'; do
  if fresh_demo 1 "$answer"; then exit 1; fi
  ! grep -Eq '^(volume create|run )' "$TRACE" || exit 1
done
fresh_demo 1 $'y\ntest\ntest'
grep -q '^volume create swytchdrive' "$TRACE"
grep -q '^run .*127.0.0.1:5901:5901 -p 127.0.0.1:6080:6080 .*swytchdrive:/data current' "$TRACE"
echo "PASS fresh demo consent, volume safeguards and passphrase confirmation"

# Force the missing-tool path even when the test host has Podman.
sed 's/^if ! type -P podman >\/dev\/null; then$/if true; then/' "$T/demo" > "$T/no-podman"
printf '#!/bin/bash\necho "sudo $*" >> "$TRACE"\n' > "$T/sudo"
chmod +x "$T/sudo"
: > "$TRACE"
if bash "$T/no-podman" --check; then exit 1; fi
if script -qec "bash $T/no-podman" /dev/null <<< n; then exit 1; fi
! grep -q '^sudo ' "$TRACE" || exit 1
MOUNTED="$opener" script -qec "bash $T/no-podman" /dev/null <<< y
grep -q '^sudo apt-get install podman$' "$TRACE"
echo "PASS missing Podman check, decline and explicit installation"

# OPS-3: with cosign the digest comes from the verified signature; a bad signature or
# SWYTCHDRIVE_REQUIRE_SIGNED=1 without cosign stops before anything is pulled.
signed=$(printf %064d 7)
mkdir -p "$T/cosign"
cat > "$T/cosign/cosign" <<STUB
#!/bin/bash
echo "cosign \$*" >> "\$TRACE"
[[ \${BAD_SIGNATURE:-0} == 0 ]] || exit 1
[[ \$* == *"--certificate-identity-regexp"*"container"*"--certificate-oidc-issuer https://token.actions.githubusercontent.com"* ]] || exit 1
echo '[{"critical":{"image":{"docker-manifest-digest":"sha256:$signed"}}}]'
STUB
chmod +x "$T/cosign/cosign"
: > "$TRACE"
[[ $(PATH="$T/cosign:$PATH" bash scripts/vm-setup.sh --pin ghcr.io/swytchcodehq/swytchdrive-desktop:abc123 amd64) == "ghcr.io/swytchcodehq/swytchdrive-desktop@sha256:$signed" ]]
grep -q "^pull -q --arch amd64 ghcr.io/swytchcodehq/swytchdrive-desktop@sha256:$signed$" "$TRACE"
! grep -q ':abc123$' <(grep '^pull' "$TRACE") || exit 1
: > "$TRACE"
if BAD_SIGNATURE=1 PATH="$T/cosign:$PATH" bash scripts/vm-setup.sh --pin ghcr.io/swytchcodehq/swytchdrive-desktop:abc123 2>/dev/null; then exit 1; fi
! grep -q '^pull' "$TRACE" || exit 1
if command -v cosign >/dev/null; then echo "skip: host cosign hides the no-cosign path" >&2; else
  : > "$TRACE"
  if SWYTCHDRIVE_REQUIRE_SIGNED=1 bash scripts/vm-setup.sh --pin ghcr.io/swytchcodehq/swytchdrive-desktop:abc123 2>/dev/null; then exit 1; fi
  ! grep -q '^pull' "$TRACE" || exit 1
fi
echo "PASS images run by digest: signed digest used, bad signature and required-but-missing cosign refused"

# F-162: without a cosign on PATH, setup fetches the pinned one, checks its SHA-256 and uses it;
# a wrong hash is refused and leaves nothing behind.
if command -v cosign >/dev/null; then echo "skip: host cosign hides the download path" >&2; else
  mkdir -p "$T/dl"
  cat > "$T/dl/curl" <<'STUB'
#!/bin/bash
echo "curl $*" >> "$TRACE"
while [[ $# -gt 0 ]]; do [[ $1 == -o ]] && { out=$2; shift; }; shift; done
cp "$FAKE_DOWNLOAD" "$out"
STUB
  chmod +x "$T/dl/curl"
  good=$(sha256sum "$T/cosign/cosign" | cut -d' ' -f1)
  local_cosign="$HOME/.local/lib/swytchdrive/cosign"
  : > "$TRACE"
  if FAKE_DOWNLOAD="$T/cosign/cosign" SWYTCHDRIVE_COSIGN_INSTALL=1 SWYTCHDRIVE_COSIGN_PIN="https://mirror.example/cosign $(printf %064d 1)" SWYTCHDRIVE_REQUIRE_SIGNED=1 \
    PATH="$T/dl:$PATH" bash scripts/vm-setup.sh --pin ghcr.io/swytchcodehq/swytchdrive-desktop:abc123 2>"$T/cosign-bad.txt"; then exit 1; fi
  grep -q "Could not fetch cosign v3.1.5 with the expected SHA-256" "$T/cosign-bad.txt"
  [[ ! -e $local_cosign ]] && ! compgen -G "$local_cosign.*" >/dev/null && ! grep -q "^pull" "$TRACE" || exit 1
  [[ $(FAKE_DOWNLOAD="$T/cosign/cosign" SWYTCHDRIVE_COSIGN_INSTALL=1 SWYTCHDRIVE_COSIGN_PIN="https://mirror.example/cosign $good" \
    PATH="$T/dl:$PATH" bash scripts/vm-setup.sh --pin ghcr.io/swytchcodehq/swytchdrive-desktop:abc123 amd64 2>"$T/cosign-ok.txt") == "ghcr.io/swytchcodehq/swytchdrive-desktop@sha256:$signed" ]]
  grep -q "Installed cosign v3.1.5 (SHA-256 checked)" "$T/cosign-ok.txt"
  [[ -x $local_cosign ]] && grep -q -- "--proto =https" "$TRACE" && grep -q "^cosign verify" "$TRACE"
  # Already there with the right hash: used without a download.
  : > "$TRACE"
  SWYTCHDRIVE_COSIGN_PIN="https://mirror.example/cosign $good" bash scripts/vm-setup.sh --pin ghcr.io/swytchcodehq/swytchdrive-desktop:abc123 >/dev/null 2>&1
  grep -q "^cosign verify" "$TRACE" && ! grep -q "^curl" "$TRACE"
  # Changed on disk: not trusted, and with downloads off the check is reported as skipped.
  echo tampered >> "$local_cosign"; : > "$TRACE"
  SWYTCHDRIVE_COSIGN_PIN="https://mirror.example/cosign $good" bash scripts/vm-setup.sh --pin ghcr.io/swytchcodehq/swytchdrive-desktop:abc123 2>"$T/cosign-tamper.txt" >/dev/null
  ! grep -q "^cosign verify" "$TRACE" && grep -q "Signature not checked" "$T/cosign-tamper.txt"
  # The real pin matches what CI installs.
  grep -q "^COSIGN_VERSION=v3.1.5$" scripts/vm-setup.sh && grep -q "cosign-installer@881c63bd87e38389154debd8331404ce7ca8a3ab # v4.1.4" .github/workflows/container.yml
fi
echo "PASS a missing cosign is fetched at a pinned version and SHA-256, a wrong or changed file is never used"
