#!/usr/bin/env bash
# Exercise the embedded Konsole script without downloading or running packages.
set -euo pipefail
script="$PWD/app/src-tauri/src/assistant_install.sh"
tmp=$(mktemp -d)
trap 'rm -rf -- "$tmp"' EXIT
export HOME="$tmp" XDG_RUNTIME_DIR="$tmp"
npm() { printf '%s\n' "$*" >> "$HOME/npm"; }
curl() {
    printf '%s\n' "$*" >> "$HOME/curl"
    printf '%s\n' 'echo "$*" > "$HOME/flags"' > "${!#}"
}
export -f npm curl
for provider in unknown hermes openclaw; do
    if bash "$script" "$provider" <<<no; then exit 1; fi
    [[ ! -e "$HOME/npm" && ! -e "$HOME/curl" ]]
done
if (( EUID == 0 )); then
    if bash "$script" hermes <<<hermes; then exit 1; fi
    exit 0
fi
bash "$script" openclaw <<<openclaw
grep -Fq -- '--allow-scripts=openclaw openclaw@2026.12.18' "$HOME/npm"
[[ ! -e "$HOME/curl" ]]
# A changed installer is not run.
if bash "$script" hermes <<<hermes; then exit 1; fi
[[ ! -e "$HOME/flags" ]]
sha256sum() { cat > /dev/null; }
export -f sha256sum
bash "$script" hermes <<<hermes
grep -Fq 'https://raw.githubusercontent.com/NousResearch/hermes-agent/f97608f178d1ffeca59860195ab7da295f7c8e5f/scripts/install.sh' "$HOME/curl"
grep -Fxq -- '--branch v2026.9.24 --commit f97608f178d1ffeca59860195ab7da295f7c8e5f --skip-browser --skip-computer-use --skip-setup' "$HOME/flags"
# The same Hermes as in the desktop image.
image="$PWD/packaging/container/desktop.Containerfile"
[[ $(grep -o 'HERMES_COMMIT=[0-9a-f]*' "$image" | head -1) == "HERMES_COMMIT=$(grep -o 'commit=[0-9a-f]*' "$script" | cut -d= -f2)" ]]
if flock "$tmp/swytchdrive-agent-install.lock" bash "$script" openclaw <<<openclaw; then exit 1; fi
[[ $(wc -l < "$HOME/npm") == 1 ]]
echo 'PASS installer consent, fixed targets and lock'
