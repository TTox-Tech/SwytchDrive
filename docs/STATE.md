# Current state

Update this page when something starts or stops working. Last update: 2026-12-14.

## Pilot preparation · 14 December 2026

Local candidate based on 3d9010d. [Test the exact image](VM-ACCEPTANCE.md) before recording a live pass. The last recorded VM result below predates this candidate. New regression coverage includes stale account responses, trashed destinations, mailbox switches, lost import replies, verification pagination and simulated container upgrades.

Keep Cleanup off. Outstanding checks include provider method IDs and field mappings, effective policies, native desktop startup, VM rollback with a backup, and a real Drive and Gmail round trip. Account checks run at job boundaries. Do not switch credentials during an active job. A unique RFC Message-ID is recovery evidence only and cannot prove content equality.

## Phases

Browser login detection now checks the account fields in CLI 2.28.3 even before a Google account is connected. Drive uses drive.* tool ids. Eight routes were observed in the captured listing. Verify all nine including PATCH /files/{fileId} with tests/drive_catalog.py before setup. Live execution remains unverified.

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
