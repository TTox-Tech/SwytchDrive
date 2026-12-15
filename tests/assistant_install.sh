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
grep -Fq -- '--allow-scripts=openclaw openclaw@latest' "$HOME/npm"
[[ ! -e "$HOME/curl" ]]
bash "$script" hermes <<<hermes
grep -Fq 'https://hermesagent.com/install.sh' "$HOME/curl"
grep -Fxq -- '--channel stable --skip-browser --skip-computer-use --skip-setup --no-gateway-service' "$HOME/flags"
if flock "$tmp/swytchdrive-agent-install.lock" bash "$script" openclaw <<<openclaw; then exit 1; fi
[[ $(wc -l < "$HOME/npm") == 1 ]]
echo 'PASS installer consent, fixed targets and lock'
