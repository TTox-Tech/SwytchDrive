# SwytchDrive

**by TTox.Tech** · Move your Google Drive from one Google account to another, safely. Desktop app and CLI for Linux and Windows. Every Google action goes through [Swytchcode](https://swytchcode.com), so it's checked against safety rules before it runs.

![Connect both accounts](docs/screenshots/accounts.png)

## What it does

1. **Connect both accounts.** Type the email, click Connect, sign in with Google in your normal browser. SwytchDrive checks that the account that signed in is the one you typed.
2. **Check space.** Shows each account's storage limit, used space and free space.
3. **Pick files.** Tick folders and files. A bar shows whether your selection fits in the destination, with a safety margin.
4. **Review.** See what will be handed over, copied or skipped. Nothing has changed yet.
5. **Move.** Ownership is handed over to the new account (keeps version history, comments and sharing), or copied if you prefer. Google does the copying on its servers, so your files don't pass through your computer. Pause, close, crash: run it again and it continues where it stopped.
6. **Check.** Compares the new account with the plan: owner for handed-over files, checksum for copies.

SwytchDrive **never deletes** anything. Cleaning up the old account is up to you, once you've checked the result.

| Pick | Review | Check |
|---|---|---|
| ![](docs/screenshots/pick.png) | ![](docs/screenshots/review.png) | ![](docs/screenshots/check.png) |

## Safety rules (enforced by Swytchcode, not by trust)

The policy pack in [`policies/policies.json`](policies/policies.json) is installed into SwytchDrive's own Swytchcode project:

| Rule | What it stops |
|---|---|
| Only the 9 Drive methods SwytchDrive needs can run; everything else is denied | The tool, or an agent, doing anything off-script |
| `DELETE` is blocked; moving to trash is blocked | Data loss |
| No "anyone with the link", domain or group sharing | Files made public |
| Files can only be shared with the destination account you connected | Files sent to a stranger |
| Max 300 writes a minute; the same file can't be copied more than twice a day | Runaway loops and duplicate storms |
| Secrets found in responses are redacted | Keys or passwords leaking into logs or an agent |

If a rule blocks a call, SwytchDrive shows the rule's message and moves on; nothing reaches Google.

## Optional AI helper: Hermes or OpenClaw

On the Pick screen (or `swytchdrive plan --agent hermes --ask "everything except videos"`), a local agent can pick files for you. It sees **names and sizes only, never file contents**, it can't move anything, and any id it returns that isn't in your Drive is thrown away. SwytchDrive only talks to an agent on `127.0.0.1`.

- **Hermes:** set `API_SERVER_ENABLED=true` and `API_SERVER_KEY=...` in `~/.hermes/.env`, run `hermes gateway` (listens on `127.0.0.1:8642`). Turn off Hermes' terminal, code execution and computer-use toolsets first: its API server exposes all of its tools.
- **OpenClaw:** enable the Gateway's OpenAI-compatible HTTP API (off by default). Pass `--agent-url` if it isn't on the default port.

## Encryption

- **Secrets** (Swytchcode token, agent keys, the state key) live in the OS keychain: Secret Service on Linux, Credential Manager on Windows. Google logins are held by Swytchcode, never by SwytchDrive.
- **Local state** (scan and move plan, which contain file names) is encrypted with XChaCha20-Poly1305 using a 256-bit key. 256-bit symmetric encryption stays strong against quantum computers.
- **Reports that leave your machine** use hybrid post-quantum encryption: X25519 + ML-KEM-768 (NIST FIPS 203), combined with HKDF-SHA256. An attacker would have to break both. `swytchdrive keygen` makes a key pair; `swytchdrive report --out r.bin --seal-to <public key>` seals; `swytchdrive unseal r.bin` opens.
- **Headless servers** without a keychain: set `SWYTCHDRIVE_PASSPHRASE`; the key is derived with Argon2id.
- **In transit**, Google calls are made by the Swytchcode CLI (built with Go 1.27; Go has done this since 1.24), whose TLS uses the hybrid post-quantum key exchange X25519MLKEM768 by default when the server supports it.

## Install

| System | x64 | arm64 |
|---|---|---|
| Ubuntu, Debian, Mint | `.deb` | `.deb` |
| Fedora, openSUSE | `.rpm` | `.rpm` |
| Arch, CachyOS, Manjaro | `packaging/arch/PKGBUILD` (`makepkg -si`) | same |
| Any Linux | `.AppImage` | `.AppImage` |
| Windows 10/11 | `.msi` or `-setup.exe` | `-setup.exe` |

32-bit x86 is not supported, because Swytchcode ships no 32-bit CLI. The Swytchcode CLI is bundled with the desktop app.

On Arch-based systems the app needs `webkit2gtk-4.1` (pulled in by the PKGBUILD). For the AppImage: `chmod +x SwytchDrive_*.AppImage && ./SwytchDrive_*.AppImage`.

CLI only: download the `swytchdrive` binary and install the Swytchcode CLI (`npm i -g swytchcode`), or put `swy` next to `swytchdrive`.

## CLI

```sh
swytchdrive setup                                  # private Swytchcode project + policy pack
swytchdrive token                                  # optional: save a Swytchcode token in the keychain
swytchdrive connect source --email a@gmail.com     # opens your browser
swytchdrive connect dest   --email b@gmail.com
swytchdrive status                                 # plans, used and free space
swytchdrive scan                                   # read-only
swytchdrive ls [--folder <id>]
swytchdrive plan [--select <id> ...] [--mode copy] # checks it fits; changes nothing
swytchdrive move                                   # Ctrl-C pauses safely; run again to resume
swytchdrive verify
swytchdrive disconnect                             # logs out both accounts
```

## How it's built

```
crates/core    shared logic: Swytchcode wrapper, Drive calls, planner, resumable mover, checker, vault
crates/cli     swytchdrive command
app/           Tauri 2 desktop app (Rust + a plain HTML/JS window, no framework)
policies/      Swytchcode policy pack, with tests
tests/         end-to-end test against a fake Google + Swytchcode (tests/fake_swy.py)
```

The window holds no secrets and makes no network calls: it can only call SwytchDrive's own commands (Tauri capabilities), under a strict Content Security Policy. Two Google accounts are two Swytchcode tenants (`swytchdrive-source`, `swytchdrive-dest`), each with its own login.

## Develop

```sh
cargo test --workspace && tests/e2e.sh             # unit + end-to-end tests, no accounts needed
node scripts/fetch-swy.mjs                         # bundled Swytchcode CLI, sha512-checked
npx @tauri-apps/cli@2 build                        # in app/src-tauri
```

We follow [Ponytail](https://github.com/DietrichGebert/ponytail)'s rules: write only what the task needs, reuse before writing, and never cut validation, error handling or security. See [AGENTS.md](AGENTS.md).

## Status and known gaps (v0.1)

- **Tested** end to end against a fake Google + Swytchcode. **Not yet run against real Google accounts.**
- The Swytchcode method ids in `crates/core/src/methods.rs` follow Swytchcode's naming pattern but haven't been checked against the live `google-drive` integration. Run `swytchdrive methods`; override ids in `methods.toml` in the config folder.
- Not yet: Gmail, shared drives, "shared with me" items (only items the source account can see in My Drive), Google Photos (Google's API no longer allows it; use Photos partner sharing), macOS builds, code signing.

## License

Apache-2.0. Swytchcode CLI is MIT-licensed and bundled unmodified.
