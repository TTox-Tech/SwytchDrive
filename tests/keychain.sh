#!/usr/bin/env bash
# The Linux keychain for real: a private D-Bus session and GNOME Keyring in a temporary home, so
# nobody's own keychain is touched. An entry with the attributes the `keyring` 3 crate wrote must
# open, change and delete, and a new entry must have the same attributes (F-246).
set -euo pipefail
cd "$(dirname "$0")/.."
if [ "${1:-}" != inside ]; then
  cargo test --locked -q -p swytchdrive-core --no-run
  home=$(mktemp -d)
  trap 'rm -rf "$home"' EXIT
  # Cargo keeps its own folders; only the keyring gets the temporary home.
  export CARGO_HOME="${CARGO_HOME:-$HOME/.cargo}" RUSTUP_HOME="${RUSTUP_HOME:-$HOME/.rustup}"
  env -u SWYTCHDRIVE_PASSPHRASE -u SWYTCHDRIVE_PASSPHRASE_FILE -u DISPLAY -u WAYLAND_DISPLAY \
    HOME="$home" XDG_DATA_HOME="$home/data" XDG_RUNTIME_DIR="$home" dbus-run-session -- "$0" inside
  exit
fi
printf 'test' | gnome-keyring-daemon --unlock --components=secrets >/dev/null
printf 'from keyring 3' | secret-tool store --label=old service swytchdrive username kept target default application rust-keyring
cargo test --locked -q -p swytchdrive-core -- --ignored --exact vault::tests::the_keychain_opens_entries_from_older_versions
[ "$(secret-tool lookup service swytchdrive username new target default)" = "saved now" ]
echo "keychain: old entries open, new entries have the same attributes"
