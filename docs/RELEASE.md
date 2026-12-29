# Releases

How a SwytchDrive release is built, signed and checked. Gap OPS-2 and OPS-3 in the [plan](PLAN.md#gap-register).

## Contents

- [1. Cut a release](#1-cut-a-release)
- [2. What a release contains](#2-what-a-release-contains)
- [3. Check a download](#3-check-a-download)
- [4. Container images](#4-container-images)
- [5. Updates from inside the app](#5-updates-from-inside-the-app)
- [6. The public repository](#6-the-public-repository)
- [7. Not done yet](#7-not-done-yet)

## 1. Cut a release

1. On `main`, set the version in `app/src-tauri/tauri.conf.json` (and the crates' `Cargo.toml` if they move together) in a normal PR, with STATE.md and FIXES.md up to date.
2. Run the release checklist in [ACCESSIBILITY.md](ACCESSIBILITY.md#2-release-checklist-keyboard-orca-zoom) on the Linux build.
3. Tag the signed `main` commit and push the tag:
   ```sh
   git tag -s v0.2.0 -m "SwytchDrive v0.2.0" -m "- Faster scans of large accounts
   - Paste works on remote screens" && git push origin v0.2.0
   ```
   The lines that start with `- ` are the changes people see in the release and in the app.
4. CI runs every check on the tag. If all pass, the `release` job in `ci.yml` creates a **draft** GitHub release. A tag that does not match the app version fails the job.
5. Run `updpkgsums` in `packaging/arch` and commit the checksum it writes, so the Arch package builds only from that tag's exact content.
6. Read the draft, check one download as in section 3, then publish it by hand.

The container workflow publishes `ghcr.io/ttox-tech/swytchdrive:v0.2.0` and `ghcr.io/ttox-tech/swytchdrive-desktop:v0.2.0` from the same tag, signed (section 4).

## 2. What a release contains

| File | What it is |
|---|---|
| `*.deb`, `*.rpm`, `*.AppImage` | Linux installers, x64 and arm64 |
| `*.msi`, `*-setup.exe` | Windows installers, x64 (MSI and NSIS) and arm64 (NSIS) |
| `swytchdrive-<tag>-<platform>[.exe]` | The CLI on its own |
| `latest.json` | What installed apps read when they look for an update, once the update key exists (section 5) |
| `SHA256SUMS` | SHA-256 of every file above |
| `SHA256SUMS.sigstore.json` | Keyless cosign signature of `SHA256SUMS`, made by the tag's `ci.yml` run |
| `swytchdrive-<tag>.cdx.json` | CycloneDX SBOM of the source tree, lock files, vendored JavaScript and the bundled `swy` |

Every file also has a SLSA build provenance attestation and an SBOM attestation in GitHub (Sigstore-backed), so `gh attestation verify` can show which workflow run and commit built it.

## 3. Check a download

```sh
sha256sum --check --ignore-missing SHA256SUMS
cosign verify-blob --bundle SHA256SUMS.sigstore.json \
  --certificate-identity "https://github.com/TTox-Tech/SwytchDrive/.github/workflows/ci.yml@refs/tags/v0.2.0" \
  --certificate-oidc-issuer https://token.actions.githubusercontent.com SHA256SUMS
gh attestation verify swytchdrive_0.2.0_amd64.deb -R TTox-Tech/SwytchDrive
```

The first line proves the file matches the list, the second that the list came from this repository's CI on that tag, the third which commit and workflow built the file.

## 4. Container images

The `publish` and `desktop-publish` jobs in `container.yml` sign each multi-arch image by digest with keyless cosign and push a SLSA provenance attestation next to it, on every push to `main` and every version tag. Check one by hand:

```sh
cosign verify ghcr.io/ttox-tech/swytchdrive-desktop:latest \
  --certificate-identity-regexp '^https://github\.com/TTox-Tech/SwytchDrive/\.github/workflows/container\.yml@refs/(heads/main|tags/v[0-9][0-9.]*)$' \
  --certificate-oidc-issuer https://token.actions.githubusercontent.com
gh attestation verify oci://ghcr.io/ttox-tech/swytchdrive-desktop:latest -R TTox-Tech/SwytchDrive
```

`scripts/vm-setup.sh` and `swytchdrive-demo` always run an image by digest. When `cosign` is installed on the server they take the digest from a valid signature and refuse an image whose signature does not check out. Without `cosign` they pin the registry's digest and say that the signature was not checked; set `SWYTCHDRIVE_REQUIRE_SIGNED=1` to refuse instead. See [DEPLOY-VM.md](DEPLOY-VM.md).

Images built before 22 December 2026 have no signature.

## 5. Updates from inside the app

Settings, This computer, "Check for updates" asks GitHub for the newest published release and installs it when the person says so (F-229). The app never looks by itself. The row is shown only by an installed package that has a public key; the VM image is updated by its launcher.

One-time setup, by the maintainer:

1. Make the key pair on your own computer, with a password, and keep a copy offline. Without the private key no installed app can ever be updated again.
   ```sh
   npx @tauri-apps/cli@2.13.0 signer generate -w ~/.tauri/swytchdrive.key
   ```
2. Save the private key and its password as the repository secrets `TAURI_SIGNING_PRIVATE_KEY` and `TAURI_SIGNING_PRIVATE_KEY_PASSWORD`. Only the build of a version tag reads them.
3. Put the content of `~/.tauri/swytchdrive.key.pub` into `plugins.updater.pubkey` in `app/src-tauri/tauri.conf.json`, in a normal PR.

From then on a tag's release also holds `latest.json`, with a signature for every installer. The release fails if an installer has no signature, or one from another key or for another version. An app installs a file only if it is signed for exactly the version that was announced, so an old release can't be passed off as a new one.

## 6. The public repository

Work lands on `main` of `TTox-Tech/SwytchDrive`. The workflow `sync-public` then merges it into `main` of `swytchcodehq/swytchdrive` with one signed commit (F-247). The public history is never rewritten, and the links and image names of each repository stay its own. It does not wait for the other checks, so land only what passed them.

The job reads two secrets of the environment `public-sync`, which only a job on `main` can use:

| Secret | What it is | What it can do |
|---|---|---|
| `SYNC_DEPLOY_KEY` | Private SSH key; the public half is a deploy key with write access on the public repository | Write to that one repository |
| `SYNC_SIGNING_KEY` | Private SSH key without a passphrase; the public half is a signing key of the maintainer's account | Sign commits as the maintainer. It cannot sign in |

To replace or withdraw a key, delete its public half on GitHub, under the public repository's deploy keys or the account's SSH keys, and save a new one. Deleting a signing key makes the commits it signed unverified.

If both repositories changed the same lines, the job fails and pushes nothing. Merge once by hand, then it works again. After fixing the cause of any failure, start it again under Actions, `sync-public`, Run workflow.

## 7. Not done yet

- **macOS** builds and notarisation.
- **Windows code signing** (Authenticode). Windows shows an unknown-publisher warning until a certificate is bought.
