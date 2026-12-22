# Embedded in the desktop binary. No arguments from the webview enter shell code.
set -euo pipefail
umask 077
export PATH=/usr/bin:/bin
case "${1:-}" in
  openclaw)
    echo 'OpenClaw 2026.12.18 • npm registry.npmjs.org'
    echo 'Installs the published package under ~/.local. No daemon or onboarding.'
    ;;
  hermes)
    echo 'Hermes v0.21.5 • github.com/NousResearch/hermes-agent'
    echo 'Runs the installer from that release after checking its SHA-256. It may install dependencies and edit shell startup files.'
    echo 'Skip extra browser, computer use, setup and gateway service.'
    ;;
  *) exit 2 ;;
esac
echo 'This downloads and runs third-party software with your account permissions.'
echo 'Install only one gateway at a time.'
read -r -p "Type $1 to install: " answer
if [[ "$answer" != "$1" ]]; then echo 'Cancelled.'; exit 1; fi
if (( EUID == 0 )); then echo 'Use a non-root desktop session.'; exit 1; fi
cd "$HOME"
exec 9>"${XDG_RUNTIME_DIR:?}/swytchdrive-agent-install.lock"
flock -n 9 || { echo 'Another installation is running.'; exit 1; }
if [[ -e "$HOME/.local/bin/$1" || -L "$HOME/.local/bin/$1" ]] || command -v "$1" >/dev/null; then
  echo 'An existing command was found. Check its installation first.'
  exit 1
fi
case "$1" in
  openclaw)
    npm install --global --prefix "$HOME/.local" --registry=https://registry.npmjs.org/ --allow-scripts=openclaw openclaw@2026.12.18
    ;;
  hermes)
    if [[ -e "$HOME/.hermes" ]]; then echo 'Existing Hermes profile found. Use the official recovery guide.'; exit 1; fi
    file=$(mktemp)
    trap 'rm -f -- "$file"' EXIT
    # The release the desktop image uses too (packaging/container/desktop.Containerfile).
    tag=v2026.9.24 commit=f97608f178d1ffeca59860195ab7da295f7c8e5f
    want=2017ddf0cc7bc6cfb70d40dc9fba1d916f47dbcccf5fe73bdee2cf93a11262af
    curl -q --proto '=https' --proto-redir '=https' -fsSL --max-time 90 "https://raw.githubusercontent.com/NousResearch/hermes-agent/$commit/scripts/install.sh" -o "$file"
    if ! echo "$want  $file" | sha256sum --check --status; then echo 'The installer is not the one that was reviewed. Nothing was run.'; exit 1; fi
    bash "$file" --branch "$tag" --commit "$commit" --skip-browser --skip-computer-use --skip-setup
    ;;
esac
echo 'Installer finished. Return to SwytchDrive and recheck the CLI. Configure the gateway separately.'
