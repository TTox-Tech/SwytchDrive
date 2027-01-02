# Error codes

Every error a person is likely to meet carries a short title, a code and the fix, in the CLI, the app and the agent's tools. `swytchdrive errors` prints this list; `swytchdrive errors E-204` prints one. The list lives in `crates/core/src/errors.rs`; a test fails if this table differs from it.

| Code | What happened | What to do |
|---|---|---|
| E-101 | Swytchcode CLI missing | Reinstall SwytchDrive (it bundles swy), or set SWYTCHDRIVE_SWY to the swy binary. |
| E-102 | Swytchcode connection not set up | Set up the Google sign-in app in Settings, under Swytchcode, then add the account again. |
| E-103 | Swytchcode plan limit reached | Wait for the limit to reset or upgrade the Swytchcode plan, then try again. |
| E-104 | Not signed in | Sign in again in Settings, under Swytchcode, or run `swytchdrive login`. |
| E-105 | Blocked by a policy | A rule in the policy pack refused this call. Check Policies; nothing was changed. |
| E-106 | Held for approval | Decide it on Move, under Needs you (or in Telegram, if on). It runs only after an Approve. |
| E-107 | Google refused access | The connected account can't read or write this item. Check sharing, or reconnect the account. |
| E-108 | Google rate limit | Google is slowing requests. The move retries by itself; for big moves, run fewer in parallel. |
| E-109 | Item not found in Google | It was moved or deleted since the scan. Scan again, then plan again. |
| E-110 | Response cut short | Nothing was acted on. Try again; the scan asks for smaller pages. |
| E-111 | Took too long | Check the network, then try again. A move picks up where it stopped. |
| E-112 | Saved API key refused | Forget the key in Settings, under Swytchcode, to use your browser sign-in, or replace it with a working key. |
| E-113 | No workspace chosen | Choose your workspace in Settings, under Swytchcode, or run `swytchdrive setup`. Then add the account again. |
| E-114 | Swytchcode out of reach | Check the internet connection of this computer, then try again. |
| E-115 | Connection not started | Swytchcode's own answer is in the app log: Settings, This computer, Diagnostics, or `swytchdrive logs`. |
| E-116 | Browser didn't open | Set a default browser on this computer, then try again. |
| E-117 | Signed in with another Google account | Try again and pick the address you typed on Google's page. |
| E-118 | No sign-in page | Swytchcode returned no sign-in link. Update SwytchDrive, then try again. |
| E-119 | Workspace not set | Check the workspace name in Settings, under Swytchcode, then try again. |
| E-120 | Setup didn't finish | Check the network and your access to the workspace, then run Setup again. |
| E-121 | Disconnect not confirmed | Go online, sign in to Swytchcode and disconnect the account again. |
| E-201 | No scan yet | Scan the source account first: New move in the app, or `swytchdrive scan`. |
| E-202 | Scan is out of date | Scan again so the plan uses the account that is connected now. |
| E-203 | Source and destination are the same | Choose a different destination account. |
| E-204 | Not enough space in the destination | Free some space there, upgrade its storage or move less, then plan again. |
| E-205 | Nothing to move | Everything in this scope is held, excluded or blocked by a local rule. Widen the scope or review rules. |
| E-206 | A move is half done | Resume or finish it on Move before planning another one. |
| E-207 | A move is running | Let it finish or pause it on Move, then try again. |
| E-208 | Busy with another task | Another change is running in the app or the CLI. Wait for it, or stop it where it runs. |
| E-209 | Policy pack changed | Open Policies, then Swytchcode policy, and use this version's (the old one is backed up), or run `swytchdrive setup --replace-pack`. |
| E-210 | Audit log can't be written | Writes are paused to keep the record whole. Check free disk space and the data folder's permissions. |
| E-211 | Scope over the item limit | Narrow the spec's scope or raise its item limit, then build the plan again. |
| E-212 | Google's daily copy limit | Google lets one account take in 750 GB of copies a day. Resume after the time shown, or run `swytchdrive move --wait`; the app starts again by itself while it is open. Nothing is lost. |
| E-213 | Plan is out of date | Build the plan again and check it. Nothing was copied with the old one. |
| E-214 | No plan yet | Build a plan first: Plan in the app, or `swytchdrive plan`. |
| E-215 | Another account is connected | The spec names a different account. Connect that one, or change the spec. |
| E-216 | Changed since you looked | Open the list again, check it, then confirm. |
| E-301 | Spec changed | The spec was changed elsewhere (agent or CLI). Review it again, then build the plan. |
| E-302 | No spec yet | Write one in Console (Manual), ask the agent, or `swytchdrive spec --set FILE`. |
| E-303 | Spec not valid | Check it against docs/schema/migration-spec.v1.json: field names, kinds and values. |
| E-304 | Not available yet | This part of the spec is planned (see docs/STATE.md). Use the supported option named in the message. |
| E-401 | Agent not set up | In Settings, under Agent, open Setup: sign in or add its key, then Start. |
| E-402 | Agent didn't answer | The model was slow or hit its usage limit. Try again later, or add a Gemini key in Settings, under Agent. |
| E-403 | Agent refused its key | In Settings, under Agent, save the key again, then restart the agent. |
| E-404 | Agent isn't running | Start it in Settings, under Agent. |
| E-501 | Storage refused access | Check the saved key and what it may read and write, then test the connection under Accounts. |
| E-502 | Bucket not found | Check the bucket's name, region and account under Accounts. |
| E-503 | Storage key missing | Save the key of this storage account under Accounts. |
| E-504 | Source changed after planning | Plan again so the plan has the file as it is now. |
| E-505 | Another file is already there | It was left as it is. Choose an empty destination folder, or move that file yourself. |
| E-506 | Copy doesn't match | This copy does not count as done. Retry it. |
| E-507 | Source and destination overlap | Choose a destination folder outside the source folder. |
| E-601 | Keychain not available | Unlock this computer's keychain, then try again. Without one, set SWYTCHDRIVE_PASSPHRASE. |
| E-602 | Saved file can't be opened | It was changed, or belongs to another key or computer. Restore it from a backup or start that step again. |
| E-603 | This computer's disk is full | Free some space, then try again. A move picks up where it stopped. |
| E-604 | No access to a file on this computer | Check the permissions of the data folder (Settings, under Data and privacy), then try again. |
| E-701 | Daytona key missing or refused | Save a key of the organization's default project: `swytchdrive daytona key`. |
| E-702 | Daytona refused access | The key needs read:sandboxes and write:sandboxes, and must be of the default project. |
| E-703 | Daytona limit or credit reached | Look at the plan and wallet on the Daytona dashboard, then run the same import again. |
| E-704 | Daytona is busy or out of reach | Wait a little, then run the same import again. It goes on where it stopped. |
| E-705 | Daytona could not use this sandbox | It changed or is gone. Plan again to see its state now. |
| E-706 | Unexpected answer from Daytona | Update SwytchDrive. If it comes back, report this code. |
| E-707 | No Daytona plan yet | Make one with `swytchdrive daytona plan`. |
| E-900 | Unexpected error | Try again. If it comes back, report this code with the details and `swytchdrive diagnostics`. |

Codes 1xx come from Swytchcode or Google, 2xx from plans and moves, 3xx from the migration spec, 4xx from the agent, 5xx from object storage, 6xx from this computer and 7xx from Daytona. E-900 is any raw error in the app that nobody has catalogued yet: report it with its details and `swytchdrive diagnostics`.

## How an error is shown

- **App:** the short title, the fix and the code. The original text is behind **Details**, with a Copy button. Every code is listed in Settings, This computer, Error codes.
- **CLI:** the original text first, then a line with the code and the fix.
- **Agent:** the same two lines as the CLI, so it can tell a person what to do.

A message that is already a plain sentence, such as "Enter up to 2,000 characters.", has no code.

## Add a code

1. Add an entry to `CATALOGUE` in `crates/core/src/errors.rs`: the next free number of its group, lowercase words from the real error, a title of a few words and one or two sentences on what to do. More specific entries come first.
2. Add the same row here and a real message to the tests in that file. The tests compare this table with the list.
3. Never reuse or renumber a code. People search for them.
