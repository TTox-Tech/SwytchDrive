# Error codes

Every error a person is likely to meet carries a code and the fix, in the CLI, the app and the agent's tools. `swytchdrive errors` prints this list; `swytchdrive errors E-204` prints one. The list lives in `crates/core/src/errors.rs`; a test fails if a code is missing here.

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
| E-301 | Spec changed | The spec was changed elsewhere (agent or CLI). Review it again, then build the plan. |
| E-302 | No spec yet | Write one in Console (Manual), ask the agent, or `swytchdrive spec --set FILE`. |
| E-303 | Spec not valid | Check it against docs/schema/migration-spec.v1.json: field names, kinds and values. |
| E-304 | Not available yet | This part of the spec is planned (see docs/STATE.md). Use the supported option named in the message. |
| E-401 | Agent not set up | In Settings, under Agent, open Setup: sign in or add its key, then Start. |
| E-402 | Agent didn't answer | The model was slow or hit its usage limit. Try again later, or add a Gemini key in Settings, under Agent. |

Codes 1xx come from Swytchcode or Google, 2xx from plans and moves, 3xx from the migration spec, 4xx from the agent. An error without a code is one nobody has catalogued yet: include it in a bug report with `swytchdrive diagnostics`.
