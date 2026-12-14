#!/usr/bin/env bash
# Exercise the updater without Podman, a real volume or a host package install.
set -euo pipefail
cd "$(dirname "$0")/.."
T=$(mktemp -d)
trap 'rm -rf "$T"' EXIT
export XDG_RUNTIME_DIR="$T" HOME="$T"
export TRACE="$T/events"
cat > "$T/podman" <<'STUB'
#!/usr/bin/env bash
for fd in 8 9; do
  case $(readlink "/proc/$$/fd/$fd") in
    *.swytchdrive-*.lock) echo "inherited setup lock" >&2; exit 1 ;;
  esac
done
echo "$*" >> "$TRACE"
case $1 in
  port) echo "${BINDING:-127.0.0.1:5901}" ;;
  container) [[ $3 == swytchdrive-desktop ]] ;;
  inspect)
    case $3 in
      *Running*) echo true ;;
      *xdg-open*) echo "${MOUNTED:-}" ;;
      *Mounts*) echo swytchdrive ;;
      *) echo current ;;
    esac ;;
  image) echo "$TARGET" ;;
  volume) echo /fake ;;
  exec) if [[ $2 == -i ]]; then read -r input; [[ $input == test ]]; fi ;;
  unshare) [[ $TARGET != busy && ${BUSY:-0} != 1 ]] || exit 1; echo locked; read -r release ;;
  run) [[ $TARGET != broken ]] ;;
  top) echo swytchdrive-app ;;
  pull|stop|start|rename) exit 0 ;;
  *) exit 1 ;;
esac
STUB
printf '#!/bin/sh\necho RFB\n' > "$T/timeout"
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
if check broken --update; then exit 1; fi
grep -q '^start swytchdrive-desktop$' "$TRACE"
echo "PASS check, unchanged, lock refusal, replacement, failed launch recovery"
check current --demo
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
cp scripts/vm-setup.sh "$HOME/SwytchDrive/scripts/"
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
grep -q '^pull --arch .*swytchdrive-desktop:abc123' "$TRACE"
! grep -Eq '^(stop|exec .*password.txt)' "$TRACE" || exit 1
script -qec "bash $T/demo" /dev/null </dev/null
grep -q '^exec -d swytchdrive-desktop tigervncconfig -nowin' "$TRACE"
grep -q '^exec swytchdrive-desktop cat /data/.vnc/password.txt' "$TRACE"
echo "PASS dirty checkout, pinned image, preflight and interactive VNC handoff"

opener="$HOME/.local/lib/swytchdrive/demo-xdg-open"
cp scripts/demo-xdg-open "$opener"
check current --demo
grep -Fq -- "-v $opener:/usr/local/bin/xdg-open:ro" "$TRACE"
MOUNTED="$opener" check current --demo
grep -q '^start swytchdrive-desktop$' "$TRACE"
! grep '^run ' "$TRACE" || exit 1
python3 tests/demo_browser.py
echo "PASS first browser mount and subsequent same-image restart"
