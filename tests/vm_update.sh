#!/usr/bin/env bash
# Exercise the updater without Podman, a real volume or a host package install.
set -euo pipefail
cd "$(dirname "$0")/.."
T=$(mktemp -d)
trap 'rm -rf "$T"' EXIT
export XDG_RUNTIME_DIR="$T"
export TRACE="$T/events"
cat > "$T/podman" <<'STUB'
#!/usr/bin/env bash
echo "$*" >> "$TRACE"
case $1 in
  container) [[ $3 == swytchdrive-desktop ]] ;;
  inspect)
    case $3 in
      *Running*) echo true ;;
      *Mounts*) echo swytchdrive ;;
      *) echo current ;;
    esac ;;
  image) echo "$TARGET" ;;
  volume) echo /fake ;;
  exec) if [[ $2 == -i ]]; then read -r input; [[ $input == test ]]; fi ;;
  unshare) [[ $TARGET != busy ]] || exit 1; echo locked; read -r release ;;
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
