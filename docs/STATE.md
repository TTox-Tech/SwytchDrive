# Current state

Update this page when something starts or stops working. Last update: 2026-12-14.

## Demo checks · 14 December 2026

Setup can bind a fresh project to an existing workspace (F-36). Live binding remains untested.

Fresh demo provisioning (F-35) tested with stubs only. A real Ubuntu installation remains unverified.

F-34 adds explicit operator authorization and preserves safe provider error codes locally. Live operator consent and the used-link cause remain unverified.

Local desktop shows the assistant by default after Setup. Mocked UI coverage includes compact navigation, panel visibility and stale proposal rejection. Live agent connectivity is unverified.

Local Power Play includes an idle-only read console and shows session activity including background transfer counts. Maximize freeze and parallel-command research are tracked in ROADMAP.md.

Local F-32 adds container access review in Setup and Settings. Browser-only sessions can continue explicitly. The published VM has not tested this change.

Browser relay installed on the client and VM. An isolated, network-disabled Podman probe passed a synthetic link through the mounted opener and multiplexed SSH channel. The client reported Brave as default and exposed the OpenURI portal. The operator confirmed that Connect A automatically opened a Brave tab. On the first open, without manual paste or reload, Swytchcode reported an already-used link. The VM relay was present and source tenant status showed no connected accounts. Google approval remains blocked. With F-31 installed, the 06:41 IST run reported one desktop dispatch and no duplicate warning. The browser still showed the used-link rejection. Swytchcode session status was valid and the source tenant still had no connected accounts. The dispatch count does not measure browser HTTP requests. Isolate the browser profile and relay on the next attempt. Preflight passed after setup lock recovery (F-30).

[Demo launcher](DEPLOY-VM.md#one-command-desktop-demo) installed on CachyOS and Ubuntu. The SSH preflight fast-forwarded the VM checkout to `1bfae94` and pulled image `1a670f0f02f3`. The running image was still `2db2c0933a38`. Its VNC endpoint answered RFB 3.8 through a private socket. Restart and replacement passed with stubs. Clipboard success and denial passed in mocked Chromium. The new copy button is absent from that published revision. A later VM check confirmed image `1a670f0f02f3` running. Clipboard transfer and OAuth approval remain unverified.

**Drive Connect retest (user report).** The client browser did not open automatically. Manually opening the URL reached Swytchcode, which reported “This link was already used”. The first request is unknown. Google approval and account confirmation remain pending. See [sign-in recovery](DEPLOY-VM.md#used-sign-in-link).

**After cancelled sign-in and Reload (F-29).** The app showed “Sign-in cancelled.” before Reload cleared the typed address. On the running VM, `swy whoami` reported a valid user session. `swy auth status --tenant` showed no connected accounts for either Drive tenant. No pre-reload snapshot exists. The local draft recovery passed mocked Chromium testing and awaits deployment. A restored email is not proof of authorization.

**Tenant OAuth investigation (CLI 2.28.3).** The operator reproduced the same rejection using a manual link in a private browser via direct VNC. The VM project had a workspace, a valid browser session and neither an environment key nor a saved SwytchDrive key. Operator status listed no connections. Both Drive roles returned `tenant_not_connected` through `swytchdrive status`. The OAuth app choice is unknown. Compare the [documented server prerequisites](DEPLOY-VM.md#tenant-oauth-preflight) before assigning a cause. No credentials or policies were changed.

## Pilot preparation · 14 December 2026

Local pilot at `1bfae94` (base `3d9010d`). [Test the exact image](VM-ACCEPTANCE.md) before recording a live pass. The last recorded VM result below predates this candidate. New regression coverage includes stale account responses, trashed destinations, mailbox switches, lost import replies, verification pagination and simulated container upgrades.

Keep Cleanup off. Outstanding checks include Gmail method IDs, live provider field mappings, effective policies, native desktop startup, VM rollback with a backup, and a real Drive and Gmail round trip. Account checks run at job boundaries. Do not switch credentials during an active job. A unique RFC Message-ID is recovery evidence only and cannot prove content equality.

## Phases

Browser login detection now checks the account fields in CLI 2.28.3 even before a Google account is connected. The initial Drive listing showed eight routes. On CachyOS, `python3 tests/drive_catalog.py` matched all nine local `drive.*` IDs, verbs and paths including `PATCH /files/{fileId}` (F-25). The check executed no Google methods. Repeat it before setup on a different installation.

The local workspace build, Clippy, 37 Rust tests, CLI E2E suite, four migration safety checks and 23 policy tests across 17 policies passed. The [desktop check](../tests/desktop_smoke.py) mocked Tauri and the [VM check](../tests/vm_update.sh) simulated Podman. Live acceptance remains pending.

| Phase | What | Code | Tested with fakes | Tested for real |
|---|---|---|---|---|
| 1 | Desktop UI to the UX spec | Done | Browser, mocked | VM: setup screen |
| 2 | Engine parity: method per folder, B review, call log, writer lease | Done | e2e | Not yet |
| 3 | Gmail import with labels and dates | Done | e2e | Not yet |
| 4 | Cleanup of A: Trash only, reviewed groups, off by default | Done | e2e, rule tests | Not yet |
| 5 | Real end-to-end run on the VM | In progress | | Setup passes; Connect fixed (F-15) |

## Real run checklist (office VM)

| Step | Status | Notes |
|---|---|---|
| Image pulled and running | Works | `scripts/vm-setup.sh`, VNC over an SSH tunnel |
| Swytchcode sign-in | Works | `swy login` in the container, or **Sign in with browser** |
| Setup (project, methods, rules) | Works | With the sign-in session, no API key |
| Connect A and B | Fix merged, retest | F-15 |
| Scan A | Not run | |
| Plan and move (copy) | Not run | |
| Verify | Not run | |
| Gmail | Not run | Method ids are defaults, unverified |
| Cleanup | Not run | |

## Known facts about swy 2.28.3

- `auth connect --json` returns `authorization_url`.
- With an API key, policies are read-only and workspace rules replace local ones.
- `exec` only runs methods added with `swy add method`.
- Exit codes include 2 for a missing tool, 3 for authentication, 4 for transport failure or HTTP error with `--fail-on-http-error`, 6 for a policy block or withheld response and 7 for approval waiting.

## Open

- Gmail and Drive method ids need checking with `swy list methods`.
- Swytchcode's own approvals for cleanup need its Business plan; the app's review is used instead.
- swy 2.28.3 Go advisories accepted until 2027-01-12.
