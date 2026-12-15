# Embedded in the desktop binary. No arguments from the webview enter shell code.
set -euo pipefail
umask 077
export PATH=/usr/bin:/bin
case "${1:-}" in
  openclaw)
    echo 'OpenClaw • npm registry.npmjs.org • latest release'
    echo 'Installs the published package under ~/.local. No daemon or onboarding.'
    ;;
  hermes)
    echo 'Hermes • https://hermesagent.com/install.sh • stable channel'
    echo 'Runs the upstream installer. It may install dependencies and edit shell startup files.'
    echo 'Skip extra browser, computer use, setup and gateway service.'
    ;;
  *) exit 2 ;;
esac
echo 'This downloads and runs third-party software with your account permissions.'
echo 'Close this window to cancel. Install only one gateway at a time.'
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
    npm install --global --prefix "$HOME/.local" --registry=https://registry.npmjs.org/ --allow-scripts=openclaw openclaw@latest
    ;;
  hermes)
    if [[ -e "$HOME/.hermes" ]]; then echo 'Existing Hermes profile found. Use the official recovery guide.'; exit 1; fi
    file=$(mktemp)
    trap 'rm -f -- "$file"' EXIT
    curl -q --proto '=https' --proto-redir '=https' -fsSL --max-time 90 https://hermesagent.com/install.sh -o "$file"
    bash "$file" --channel stable --skip-browser --skip-computer-use --skip-setup --no-gateway-service
    ;;
esac
echo 'Installer finished. Return to SwytchDrive and recheck the CLI. Configure the gateway separately.'
