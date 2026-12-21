# Run SwytchDrive on a server (demo VM)

For a Linux server you reach over SSH, like an Ubuntu cloud VM. No desktop needed.

## One-command desktop demo

`swytchdrive-demo` works from any computer that has `ssh` and a browser. It picks the path
from where it runs:

| Where you type it | What happens |
|---|---|
| On the VM, inside an SSH login | Starts the desktop, prints the VNC password and `http://localhost:6080/`. The link opens in a browser on the computer you typed `ssh` on, once that ssh forwards port 6080 (below). |
| On a Linux desktop with TigerVNC installed | Opens SSH to the VM, starts the desktop there and opens TigerVNC through a private per-run socket, with the sign-in browser handoff. |
| On any other computer (no TigerVNC, a Pi, macOS, a terminal with no desktop) | Opens SSH to the VM, forwards the first free local port from 6080 to 6089, starts the desktop and opens the browser view. Press Enter to close the tunnel. |

The client uses your SSH host alias (`SWYTCHDRIVE_VM`, default `swytch-vm`; define it in
`~/.ssh/config`). Closing the viewer or tab leaves the app running on the VM.

**Browser view from a plain SSH login.** A program on the VM cannot open a window on your
computer; only your ssh can carry the picture back. Add one line, once, on each computer you
connect from, under the VM's `Host` entry in `~/.ssh/config`:

```
Host swytch-vm
    LocalForward 6080 127.0.0.1:6080
```

Then `ssh swytch-vm`, `swytchdrive-demo`, open `http://localhost:6080/` and type the VNC
password from the terminal. Without the config line, `ssh -L 6080:127.0.0.1:6080 swytch-vm`
does the same once. If you hop through another machine (CachyOS to the Pi to the VM), the
forward lands on the middle machine. Use `ProxyJump` in the first computer's config instead
(with the VM's key on that computer), so the browser in front of you gets the port. A second ssh with the same line
prints a bind warning and still works; the first one keeps the port.

Copying a sign-in link in the app (**Copy sign-in link**) shows it in a bar at the top of the
browser view with a **Copy** button, so it can be opened in that computer's browser.

**Copy and paste.** Text you copy on your computer pastes into the app with Ctrl+V (Cmd+V on a
Mac), and text you copy in the app comes back. The browser view reads your clipboard only when
you press the paste keys. TigerVNC sends the clipboard whenever its window has focus, so anything
you copied reaches the VM. Start with `SWYTCHDRIVE_CLIPBOARD=off swytchdrive-demo` to keep it on
your computer.

For a separate VNC viewer instead, run
`ssh -NT -L 127.0.0.1:15901:127.0.0.1:5901 <your-ssh-alias>` on the client and
`vncviewer -SendPrimary=0 127.0.0.1::15901` in another terminal.

Install once from a reviewed checkout on both hosts with
`install -Dm755 scripts/swytchdrive-demo ~/.local/bin/swytchdrive-demo`.
On Ubuntu also run `install -Dm755 scripts/vm-setup.sh ~/.local/lib/swytchdrive/vm-setup.sh`.
Start a new login shell if needed. Use the original rootless Podman user, a clean
`~/SwytchDrive` main checkout. If Podman is missing, the launcher offers to refresh apt indexes and install it before pulling. Check mode never installs. With no standard container or existing volume, confirm first launch and enter the new passphrase twice. This path leaves system upgrades, swap and linger unchanged. If a volume already exists without its container, recover the original deployment before proceeding.
For browser handoff install the client helper on the Linux desktop with
`install -Dm644 scripts/demo_browser.py ~/.local/lib/swytchdrive/demo_browser.py`
and the opener on Ubuntu with
`install -Dm755 scripts/demo-xdg-open ~/.local/lib/swytchdrive/demo-xdg-open`.
The client needs system Python 3 with PyGObject and a desktop OpenURI portal.
Reinstall the launcher after script changes, on both hosts. The VM prefers the checkout updater
when it supports demo mode. A desktop container created before the browser view has no port
6080; the next run recreates it, which asks for the existing passphrase once.

- `swytchdrive-demo --check` fast-forwards the VM repo, pulls the exact main SHA
  for amd64 or arm64 and compares image IDs without restarting or revealing credentials.
- A normal run waits for the image before stopping the old desktop. Finish sign-ins,
  back up the volume and let migrations finish first. A changed image requires
  the existing encryption passphrase. Enter it only at the hidden terminal prompt.
  The separate VNC password appears after health checks. A matching image still
  restarts the app and VNC. A busy writer blocks restart.
- If CI has not published the SHA, wait and retry. `--build` explicitly builds the
  same revision on the VM. A one-thread, 2 GiB VM may exhaust memory during Rust
  compilation. Prefer the published image there.
- Start on the client, wait for “Drive browser handoff ready”, then click Connect
  once. The first helper mount requires the existing passphrase even on the same
  image. The desktop portal opens an accepted Swytchcode authorization URL in the
  default browser. The browser decides whether to use a tab or window. Never
  approve a request you did not start. Close the viewer to end the relay.
- The demo offers manual sign-in for device login and for provider links when the
  relay path is absent. If dispatch fails, check the relay and start a fresh attempt.
  Only when the app offers a manual link, use **Copy sign-in link**
  or select the full link and press Ctrl+C. Paste into your client browser, check the
  destination and approve there. The launcher starts the TigerVNC clipboard helper.
  Keep clipboard reception enabled in the viewer. Clear private links from clipboard
  history afterwards. Never paste them into logs or issues.

### Hermes on the VM

The desktop image ships Hermes v0.21.5 (pinned release commit, hash-checked dependencies) at
`/opt/hermes`. In Settings → Assistant pick Hermes, then **Sign in with ChatGPT**: the app shows
`https://auth.openai.com/codex/device` and a short code. Open that page on your phone or laptop,
enter the code, and come back. No browser or port forward is needed on the VM. Then choose
Agentic and **Start Hermes**. Hermes runs inside the container on its loopback port with a
random key from the vault, and its profile stays on the `swytchdrive` volume. A Gemini API key
(**Use Gemini key**) works instead of ChatGPT. Hermes needs about 220 MB of memory; on a 2 GB VM
add swap first.

### Tenant OAuth preflight

After image startup, Setup checks the container CLI, workspace, methods, rule pack, list files and available access. A browser-only demo prompts again on launch. Choose Continue without changes to keep an existing setup, or Save and continue to refresh it. Settings → Connections → Review setup returns here. Paste a workspace key selected in Swytchcode to replace the saved one. No host keyring import. Forget removes the saved key. An environment key still overrides login. The relay path alone cannot prove a viewer is listening.

SwytchDrive uses two end-user tenants even on a personal VM. The
[official multi-tenant guide](https://docs.swytchcode.com/guides/multi-tenant/)
specifies a workspace-linked server API key and a one-time OAuth app choice for
each provider. A browser login alone does not demonstrate these prerequisites.

1. In the container's `/data/swytchdrive/swy-project`, check `swy workspace`.
   If unassigned, enter the existing workspace name in Setup. Save requests `swy workspace use` without `--create`. Check again after any failure because the project binding can persist.
   Confirm the intended workspace before changing anything. A key takes precedence
   over browser login. Verify the effective workspace policies before using it
   (F-12). Keep credentials out of shell history and support reports.
2. Confirm the operator has selected the OAuth app for `google-drive`. The documented
   In a build with F-34, expand Workspace operator in Setup and start authorization only if needed. This uses the current saved access, not an unsaved key.
   setup command is `swy auth connect google-drive` without a tenant. This can start
   an operator authorization. An empty operator account list alone does not prove
   the app choice is missing. Never use operator access in place of A or B.
3. For each explicit Connect click, generate one fresh tenant link and open it once
   within ten minutes. Check `swy auth status --tenant swytchdrive-source` or
   `swy auth status --tenant swytchdrive-dest` in the same workspace and auth mode.
   Verify the email through SwytchDrive before trusting the connection.
4. Use the [error categories](https://docs.swytchcode.com/reference/troubleshooting/).
   `tenant_not_connected` means the tenant still needs authorization. Repeated Drive
   calls cannot complete it. `setup_required` points to operator setup and
   `plan_limit` to plan or provider restrictions. A first-open rejection with
   confirmed prerequisites warrants provider investigation with UTC time, CLI
   version, provider, tenant role and sanitized error only. Never send the URL.

### Used sign-in link

If Swytchcode reports “This link was already used”, close that tab. Check Accounts for the expected email. If still waiting, cancel the pending sign-in, wait for cancellation, then refresh. If disconnected, click Connect once for the same side. Use the automatically opened tab or the new manual link once. Keep the app waiting until it confirms the expected email. If the first open fails again, record the time and browser, omitting the URL and OAuth state.

On an automatic first-open failure, record the number of “sent to desktop” messages and any duplicate warning for one Connect click. A dispatch counts a portal request, not HTTP traffic. Do not paste the same link again. If only one dispatch occurred, try a fresh Connect with a different default browser to isolate browser-specific behavior.

The bundled `swy auth connect --json` returns a URL without opening it. The desktop opener runs on the VM. Neither fact identifies who first requested the URL.

## Contents

- [The short version](#the-short-version)
- [Why a container, and why no desktop app here](#why-a-container-and-why-no-desktop-app-here)
- [Step 1: install Docker on the server (once)](#step-1-install-docker-on-the-server-once)
- [Step 2: get the image](#step-2-get-the-image)
- [Step 3: a short command for every run](#step-3-a-short-command-for-every-run)
- [Step 4: set up and connect the two accounts](#step-4-set-up-and-connect-the-two-accounts)
- [Step 5: scan, plan, move, verify](#step-5-scan-plan-move-verify)
- [Desktop window from the server](#desktop-window-from-the-server)
- [Updating and removing](#updating-and-removing)
- [If something goes wrong](#if-something-goes-wrong)

## The short version

```
your PC ──ssh──▶ server ──▶ docker container (swytchdrive + swy) ──▶ Swytchcode ──▶ Google
   ▲                                   │
   └──── desktop browser handoff ◀─────┘
```

The server does the work. Your PC's browser is only used to sign in to Google, once per account.

## Why a container, and why no desktop app here

| Question | Answer |
|---|---|
| Can I run the desktop app on the server? | Yes, with the desktop image: the window is drawn on the server and you view it over an SSH tunnel. See [Desktop window from the server](#desktop-window-from-the-server). The CLI below needs less memory. |
| Why a container? | One command gives you the exact build CI tested and scanned: our binary, the checked Swytchcode binary, nothing else. No Rust or Node on the server. |
| Why not build it on the server? | Compiling Rust needs more memory than a 2 GB VM has. CI builds the image for x64 and arm64; the server only downloads it. |
| Where is my data? | In one Docker volume called `swytchdrive`: Swytchcode's sign-in tokens, the job file and the scan. All of it encrypted or 0600. Delete the volume and it's gone. |
| What protects the tokens without a keychain? | Your passphrase. Secrets and state are sealed with a key made from it (Argon2id + XChaCha20-Poly1305). Losing it can make encrypted jobs and checkpoints unrecoverable. |

## Step 1: install Docker on the server (once)

SSH in from your PC, then:

```sh
sudo apt update && sudo apt install -y docker.io tmux
sudo usermod -aG docker "$USER"   # lets you run docker without sudo
exit                              # log out and SSH back in so this takes effect
docker run --rm hello-world       # should print "Hello from Docker!"
```

> Being in the `docker` group is the same as having root on that machine. Fine on a demo VM you alone use. On a shared box, skip `usermod` and put `sudo` before every `docker` command instead.

For desktop deployment, upgrades and rollback, follow the [VM acceptance guide](VM-ACCEPTANCE.md).

## Step 2: get the image

**Once it's published** (after the code is on `main`):

```sh
docker pull ghcr.io/ttox-tech/swytchdrive:latest
```

**Before that**, build it on your own PC and copy it over SSH (your PC does the heavy part):

```sh
# on your PC, in the repo folder; use --platform linux/arm64 for an arm64 server
docker build --platform linux/amd64 -t ghcr.io/ttox-tech/swytchdrive:latest .
docker save ghcr.io/ttox-tech/swytchdrive:latest | gzip | ssh you@your-server 'gunzip | docker load'
```

## Step 3: a short command for every run

On the server, add this to `~/.bashrc` so `sd` means "run SwytchDrive in its container":

```sh
cat >> ~/.bashrc <<'SH'
sd() {
  docker run --rm -it --network host \
    -v swytchdrive:/data \
    -e SWYTCHDRIVE_PASSPHRASE \
    ghcr.io/ttox-tech/swytchdrive:latest "$@"
}
SH
source ~/.bashrc
```

Then, each time you SSH in, type your passphrase once. It stays in that shell only and never lands in your history:

```sh
read -rsp "SwytchDrive passphrase: " SWYTCHDRIVE_PASSPHRASE && export SWYTCHDRIVE_PASSPHRASE; echo
sd --help
```

| Flag | Why |
|---|---|
| `--rm` | Throw the container away after each command. The volume keeps the data. |
| `-it` | So you can type answers (token, confirmations) |
| `--network host` | So a sign-in callback to `localhost` reaches the container |
| `-v swytchdrive:/data` | Where tokens, job and scan live between runs |
| `-e SWYTCHDRIVE_PASSPHRASE` | Passes the value from your shell without writing it in the command |

## Step 4: set up and connect the two accounts

```sh
sd login                                   # browser sign-in, saved API keys take precedence
sd setup                                   # creates the private Swytchcode project + rules
sd methods                                 # checks Swytchcode has the Drive methods we call
sd connect source --email old@gmail.com    # requires a working browser opener
sd connect dest   --email new@gmail.com    # requires a working browser opener
sd status                                  # both accounts and their storage
```

The CLI requires a working desktop browser opener for new interactive logins and connections. It never prints a fallback URL. On a headless server use the [desktop image](#desktop-window-from-the-server) for sign-in with the same data volume and passphrase, then stop that instance before using the CLI. Do not assume Docker and rootless Podman share volumes. Confirm the expected addresses with `sd status` before planning.

## Step 5: scan, plan, move, verify

A move can take hours. Run it inside `tmux` so it keeps going if your SSH drops:

```sh
tmux new -s move              # later: tmux attach -t move
sd scan                       # read-only
sd ls                         # top-level folders and their ids
sd plan                       # everything; or: sd plan --select <id> --select <id>
sd move                       # Ctrl-C stops safely after the current file; run again to resume
sd verify
sd report --out /data/report.json   # signed, no file names; check with: sd report --verify /data/report.json
```

Leave tmux running with `Ctrl-b` then `d`. Copy the report to your PC with:

```sh
docker run --rm -v swytchdrive:/data busybox cat /data/report.json > report.json
```

## Real pilot before a big move

Before moving everything, run one small real move end to end. Pick a folder with a few files (`swytchdrive ls` shows its id), then:

```sh
scripts/real-pilot.sh <folder-id>                                              # laptop
SD="podman exec -it swytchdrive-desktop swytchdrive" scripts/real-pilot.sh <folder-id>   # VM
```

It runs methods, status, preflight, agent check, scan, a copy-only plan of that folder (refused over `PILOT_MAX`, default 10 items), the move (you still answer y/N), verify, a signed report, the report check and the audit chain check, with one PASS or FAIL line each. It stops before the move if anything earlier failed. Results go to `./pilot-<time>/`: `result.txt` and `diagnostics.json` hold no emails or file names and are safe to share; `report.json` is the signed move report.

## Desktop window from the server

The app runs on the server, in a rootless Podman container, and its window shows up on your
computer, in a browser tab or a VNC viewer. Close it and the app keeps running; open it again and
you're back where you were.

```
Your computer: browser ──▶ ssh tunnel ──▶ server 127.0.0.1:6080 ──▶ container: websockify ──▶ VNC + SwytchDrive app
Your computer: VNC viewer ──▶ ssh tunnel ──▶ server 127.0.0.1:5901 ──▶ container: VNC + SwytchDrive app
```

| Choice | Why |
|---|---|
| Podman, rootless | The container runs as your user, not root. No daemon, no `docker` group. |
| Ports bound to `127.0.0.1` | Nothing is exposed to the internet. Only an SSH login reaches 5901 or 6080. |
| VNC password too | Other users on the server can't open your window, in a viewer or a browser. Made on first start, kept in the volume. |
| Browser view from websockify + noVNC core | Any computer with a browser can view it, with no viewer to install. websockify comes from PyPI and noVNC's core from npm, both pinned by sha256. Ubuntu's `novnc` package would bring Node.js into the image. The page is our own, two small files in `packaging/container/webvnc/`. |
| TigerVNC, not Xpra | TigerVNC comes from Ubuntu's own archive; Xpra would need a third-party apt repo. |
| `--read-only --cap-drop=all` | The container can't change its own files or gain privileges. Only `/data` and `/tmp` are writable. |

**Fastest way, on a fresh server:** `scripts/vm-setup.sh` does everything below in one go: system update, Podman, a 2 GB swap file, image download, start, and prints the VNC password.

```sh
curl -fsSLO https://raw.githubusercontent.com/TTox-Tech/SwytchDrive/main/scripts/vm-setup.sh
bash vm-setup.sh
```

Or step by step. **On the server (once):**

```sh
sudo apt install -y podman
```

**Get the image.** The server has too little memory to build it. Build on your PC and copy it over:

```sh
# on your PC, in the repo folder
podman build -f packaging/container/desktop.Containerfile -t swytchdrive-desktop .
podman save swytchdrive-desktop | gzip | ssh you@your-server 'gunzip | podman load'
```

Once it's published you can instead pull it on the server. `scripts/vm-setup.sh` and `swytchdrive-demo` do this for you and always run the image by digest. They first check that CI signed the image and stop if the signature does not check out. When the server has no `cosign`, `vm-setup.sh` fetches cosign v3.1.5 into `~/.local/lib/swytchdrive/` (no sudo), the same version and SHA-256 as the step CI signs with, and hashes it again before every use; a download with the wrong hash is deleted. If it can't be fetched (or `SWYTCHDRIVE_COSIGN_INSTALL=0`), they say the signature was not checked (set `SWYTCHDRIVE_REQUIRE_SIGNED=1` to refuse instead). To check by hand, see [RELEASE.md](RELEASE.md#4-container-images).

**Start it** (on the server):

```sh
read -rsp "SwytchDrive passphrase: " SWYTCHDRIVE_PASSPHRASE && export SWYTCHDRIVE_PASSPHRASE; echo
podman run -d --name swytchdrive-desktop -p 127.0.0.1:5901:5901 -p 127.0.0.1:6080:6080 \
  --read-only --cap-drop=all --security-opt no-new-privileges --memory 1g \
  -v swytchdrive:/data -e SWYTCHDRIVE_PASSPHRASE swytchdrive-desktop
podman exec swytchdrive-desktop cat /data/.vnc/password.txt   # the VNC password
```

**On your computer, with a browser (any OS):**

```sh
ssh -N -L 6080:127.0.0.1:6080 you@your-server     # or your ssh alias; leave it open
```

Open `http://localhost:6080/` and type the VNC password.

**Or with a VNC viewer (Debian or Ubuntu based):**

```sh
sudo apt install -y tigervnc-viewer
ssh -N -L 5901:127.0.0.1:5901 you@your-server &    # or your ssh alias
xtigervncviewer localhost:5901                      # type the VNC password
```

If the app offers manual sign-in, use the private link once in your computer's browser.

| Do | Command (on the server) |
|---|---|
| Stop | `podman stop swytchdrive-desktop` |
| Start again | `podman start swytchdrive-desktop` |
| Use the CLI on the same data | `podman exec -it swytchdrive-desktop swytchdrive status` |
| Remove | `podman rm -f swytchdrive-desktop` (the volume stays) |

The VNC connection and the browser view are encrypted by SSH, not by VNC or HTTP, so always go through the tunnel.

## Updating and removing

| Do | Command |
|---|---|
| Update | `docker pull ghcr.io/ttox-tech/swytchdrive:latest` |
| Log out of Google | `sd disconnect` |
| Delete everything SwytchDrive stored | `sd disconnect && docker volume rm swytchdrive` |
| Remove the image | `docker image rm ghcr.io/ttox-tech/swytchdrive:latest` |

## If something goes wrong

| You see | Do |
|---|---|
| `permission denied ... docker.sock` | You skipped the log-out after `usermod`. Exit and SSH in again. |
| `this file needs SWYTCHDRIVE_PASSPHRASE` | You opened a new SSH session. Run the `read -rsp` line again. |
| `cannot decrypt: wrong key` | Wrong passphrase. Use the original passphrase and preserve the volume for recovery. |
| `Blocked by Swytchcode rule ...` | A guardrail stopped a call. That's working as designed; the message names the rule. |
| `no matching manifest for linux/...` | The image wasn't built for that CPU. Build with the matching `--platform` (Step 2). |
| Process killed during `move` | Memory. `move` resumes where it stopped; run it again. |
