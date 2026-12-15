# VM acceptance run · Drive and Gmail

Use a disposable workspace and two disposable Google accounts. Keep Cleanup off. No personal data, third-party files or real inboxes. Use a private SSH tunnel for VNC. Never share login links, raw CLI responses or unredacted screens.

### Text-only pilot

For a first test on native desktop or VM, use two distinct disposable Google accounts you control and one isolated project with two tenant connections. No agent is required. Verify the four locally authored UTF-8 files with `(cd tests/fixtures && sha256sum -c SwytchDrive-Pilot.sha256)`. Inspect the folder for unexpected files before upload. The manifest checks integrity only.

Upload only [SwytchDrive-Pilot](../tests/fixtures/SwytchDrive-Pilot) to A as ordinary files without conversion. Keep B empty. A and B inside this folder are subfolders with different notes.txt contents. Keep the manifest outside the upload. Use the identity checks in section 2. Substitute this folder for the mixed-media set on the first pass. Scan and review the four files, including the Hindi filename. Stop at the plan unless a real copy has been explicitly authorized. For an approved copy follow section 3, keep Cleanup off and compare the downloaded folder against the original manifest from its parent directory. Keep the later mixed-media test separate.

## 1. Confirm what is running

The account screen duplication and an error containing a valid authorization_url match F-14 and F-15. A tag alone cannot identify the running image. A registry pull leaves existing containers on their original image. A local source patch is not in a published image.

On the VM, as the original rootless Podman user, from the checkout containing this script:

~~~sh
bash scripts/vm-setup.sh --status
bash scripts/vm-setup.sh --check
podman exec swytchdrive-desktop swy --version
podman exec swytchdrive-desktop swytchdrive methods --help
~~~

The check pulls the selected tag and prints both IDs without restarting. The new CLI help includes --mail. For unpublished changes, build on a machine with enough memory and the same CPU architecture as the VM. From the extracted source directory:

~~~sh
podman build -f packaging/container/desktop.Containerfile -t localhost/swytchdrive-desktop:pilot .
podman save localhost/swytchdrive-desktop:pilot | gzip > pilot.tar.gz
~~~

Transfer the image archive and the updated script over SSH. Verify the archive checksum against the build machine before loading. Finish active runs and sign-ins. Back up the named volume securely while stopped, then restart the original container. From the VM directory containing scripts/vm-setup.sh:

~~~sh
gzip -dc pilot.tar.gz | podman load
export SWYTCHDRIVE_LOCAL_IMAGE=1
export SWYTCHDRIVE_IMAGE=localhost/swytchdrive-desktop:pilot
bash scripts/vm-setup.sh --check
bash scripts/vm-setup.sh --update
bash scripts/vm-setup.sh --status
podman exec swytchdrive-desktop swytchdrive methods --help
~~~

Use the existing encryption passphrase at the prompt. The updater checks the standard volume and takes the writer lock before stopping the old container. Reconnect VNC after replacement. A startup check covers the process and VNC banner only. Failed startup attempts restore the previous container. For a later manual image rollback use bash scripts/vm-setup.sh --rollback with the current standard container running. Both images share /data. Image rollback cannot undo schema changes or Google operations. Retained containers still hold environment secrets. Keep access restricted. Unset both overrides before using registry updates again.

## 2. Connect and scan, read-only checkpoint

1. Confirm the app image ID matches the target. Use browser sign-in in a dedicated sandbox. Check the active workspace. An existing saved API key takes precedence. A linked project may sync policy changes. Confirm effective rules before writes.
2. Navigate to Accounts twice quickly during loading. Expect one A/B pair and one capacity section. Use fresh links privately. Do not copy login responses into issues.
3. Connect A, then B. Check both returned identities. Refresh and reopen the screen. Confirm both identities persist. Never reconnect while running a job.
4. In A, create a test folder containing a Google Doc, a PDF and a short video. Scan A. Match names and count independently. Stop if the bundle, credentials or policy source are unclear.

Run from the VM as needed. The project working directory matters.

~~~sh
podman exec swytchdrive-desktop swytchdrive methods
podman exec -w /data/swytchdrive/swy-project swytchdrive-desktop swy list methods google-drive
podman exec -w /data/swytchdrive/swy-project swytchdrive-desktop swy policy list --json
~~~

## 3. Drive Copy

Choose only that folder, select Copy and review quota and destination. Copy can grant B access to A's files. Record original sharing first. Start once, pause and resume if possible. Verify twice. In B check folder structure, owner, active state and one copy per item. Compare available hashes. Open the native Doc and check content manually. Confirm A still has the originals and review any access changes. Keep cleanup and ownership transfer out of this pilot.

## 4. Gmail import

Connect Gmail separately in the Gmail screen. Check after fetching the Gmail bundle:

~~~sh
podman exec swytchdrive-desktop swytchdrive methods --mail
podman exec -w /data/swytchdrive/swy-project swytchdrive-desktop swy list methods gmail
~~~

If setup fails, inspect the local bundle. The [tenant guide](https://docs.swytchcode.com/guides/multi-tenant/) uses gmail.user.profile.get as an example. The app defaults to gmail.users.getProfile. Confirm the actual IDs, paths, inputs, outputs and policy targets before changing methods.toml. An example alone cannot establish compatibility.

Send one synthetic message to A with a unique subject, test label and tiny attachment. Filter by that exact subject. Require a one-message plan, the correct two mailboxes and explicit approval. Verify in B and independently inspect count, content, attachment, date and label. Confirm A is unchanged. App verification checks destination ID existence only. A missing or ambiguous recovery match must stop automatic resending. Preserve the journal and inspect B privately. Do not recreate the plan to force another import.

## 5. Record evidence

For each checkpoint record build ID, CLI version, auth mode, expected and actual counts, provider-side observation, outcome and next action. Record a blocked step as blocked. Keep test credentials, emails, account IDs, file names, subjects and diagnostic logs out of Git.

## Swytchcode troubleshooting

Use the same private project as the app. Installing the integration and enabling a method are separate operations. Check the project's tooling.json tools map. A missing provider differs from a denied call.

| Observed result | Next check |
|---|---|
| Connect returns a link but the app prints the response | Confirm image ID and parser version. Discard that link, reconnect privately and avoid sharing the screen. |
| tenant_not_connected | Connect that provider under the correct tenant. Drive and Gmail need independent consent. |
| setup_required | Configure the provider in Swytchcode before attempting tenant sign-in. |
| plan_limit | Check workspace entitlements and any requirement to use your own provider application. |
| Exit 4 | Inspect HTTP status and transport. This app sets --fail-on-http-error. |
| Exit 6 | Check policy and audit. A withheld response may follow execution. Reconcile before retrying. |
| Exit 7 | Check the configured approval channel. An application confirmation does not override a workspace hold. |

Primary references: [tenant setup](https://docs.swytchcode.com/guides/multi-tenant/), [method allowlist](https://docs.swytchcode.com/configuration/tooling-json/), [workspace policies](https://docs.swytchcode.com/policies/overview/), [troubleshooting](https://docs.swytchcode.com/reference/troubleshooting/), [retries](https://docs.swytchcode.com/guides/retries/).
