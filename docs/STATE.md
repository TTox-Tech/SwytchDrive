# Current state

Update this page when something starts or stops working. Last update: 2026-12-13.

## Phases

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
- Exit codes: 2 not configured, 4 HTTP error, 6 blocked by a rule, 7 waiting for approval.

## Open

- Gmail and Drive method ids need checking with `swy list methods`.
- Swytchcode's own approvals for cleanup need its Business plan; the app's review is used instead.
- swy 2.28.3 Go advisories accepted until 2027-01-12.
