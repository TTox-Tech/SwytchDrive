# UX: flows, wireframes and copy rules

> The current design contract is [ux/SPEC.md](ux/SPEC.md) (C1). What the app meets today: [ux/STATUS.md](ux/STATUS.md). This page is the earlier v0.1 wizard and stays for history.

Visual direction: dark only, using the Swytchcode palette (`#161614` ground, `#EFECE7` text, `#F29424` actions). This page covers what each screen does and how they connect.

## Contents

- [1. Principles](#1-principles)
- [2. Main flow](#2-main-flow)
- [3. Screens](#3-screens)
- [4. Error and edge states](#4-error-and-edge-states)
- [5. Copy rules](#5-copy-rules)
- [6. Accessibility](#6-accessibility)
- [7. CLI flow](#7-cli-flow)

## 1. Principles

| Principle | In practice |
|---|---|
| One question per screen | Each screen answers "what moves, from where, to where" for one step |
| Show the fit before the move | The size bar for B is always visible while picking |
| Nothing scary is silent | A blocked call shows a receipt: what was tried, which rule, result |
| Nothing destructive | No Delete button anywhere. Cleanup of A is off by default, Trash only, and asks for each group of up to 100 verified originals |
| Resumable by default | Closing the app is safe; the next launch offers Resume |

## 2. Main flow

```mermaid
flowchart LR
  K[01 Key<br/>Swytchcode token] --> A[02 Accounts<br/>connect A and B]
  A --> P[03 Pick<br/>tree + fit meter + assistant]
  P --> R[04 Review<br/>counts, skips, mode]
  R --> M[05 Move<br/>progress, log, receipts]
  M --> C[06 Check<br/>verified count]
  M -. pause or crash .-> M
  R -. back .-> P
  A -. wrong account .-> A
```

## 3. Screens

### 01 Key

```text
┌──────────────────────────────────────────────────────────────┐
│ swytch/drive          01 key  02  03  04  05  06              │
├──────────────────────────────────────────────────────────────┤
│ Add your Swytchcode key                                      │
│ It's stored in your system keyring, never in a file.         │
│ [ sk_••••••••••••••••••••••••• ]  [Save]                      │
│ No key? Get one at app.swytchcode.com                         │
└──────────────────────────────────────────────────────────────┘
```

### 02 Accounts

```text
┌──────────────────────┐      ┌──────────────────────┐
│ FROM · ACCOUNT A  ● │  ──▶  │ TO · ACCOUNT B  ◌    │
│ Email [a@gmail.com ] │      │ Email [b@gmail.com ] │
│ 196.4 GB of 200 GB   │      │ waiting for browser  │
│ ████████████████░    │      │ use the new tab once │
│ Drive · Gmail · Photos│     │ expires in 9:41      │
│ [Disconnect]         │      │ [Cancel]             │
└──────────────────────┘      └──────────────────────┘
                                     [Next: pick files]
```

### 03 Pick

```text
┌────────────────────────────────────────┬───────────────────┐
│ Pick what moves                        │ FITS IN B         │
│ [x] ▸ College          1,204   38.6 GB │ 142.8 GB          │
│ [x] ▸ Photos backup    9,812   71.2 GB │ ███░░░░░░░░░░     │
│ [ ] ▸ Movies             112   52.9 GB │ 1.65 TB left after│
│ [x]   Resume_final.pdf          0.4 MB │ ASSISTANT ● local │
│ [ ]   Shortcut…      skipped: shortcut │ [everything but…] │
│                                        │ [Apply] [Ignore]  │
│                                        │ [Review 5 items]  │
└────────────────────────────────────────┴───────────────────┘
```

### 04 Review

```text
Review the move
  2 folders · 3 to transfer · 0 to copy · 1 skipped (shortcut)
  Needs 142.8 GB · B has 1.79 TB free · keeps 100 GB spare
  Mode: (•) Transfer ownership   ( ) Copy, keep originals in A
  [Back]                                        [Start move]
```

### 05 Move

```text
Moving to Account B                              [Pause] [Stop]
31.2 / 142.8 GB                          2,914 of 13,441 items
███████░░░░░░░░░░░░░░░░░░░░░░░
LOG                                  saved after every step
18:42:07 OK    College/Sem 4/DBMS notes.pdf          moved
18:42:10 BLOCK College/Sem 5/group-sheet   share to outsider
                          ┌ RECEIPT ─────────────────────┐
                          │ tried: share with a 3rd acct │
                          │ rule: share only with B      │
                          │ result: nothing changed      │
                          └──────────────────────────────┘
```

### 06 Check

```text
Everything arrived
  13,440 of 13,441 verified in B · 1 blocked (see receipt)
  Nothing was deleted from A. Clear A yourself when you're happy.
  [Save report] [Seal report…] [Disconnect both]
```

## 4. Error and edge states

| Situation | What the user sees | Way out |
|---|---|---|
| Browser launch failed | Launch error | Check the default browser or restart in manual mode and request a new link |
| Manual sign-in | Private link with a Copy button | Open once in your own browser. Cancel and reconnect if refused |
| Signed in as the wrong account | "You typed a@… but signed in as c@…" | Connect again |
| A and B are the same account | Next is disabled, with the reason | Connect a different B |
| Selection doesn't fit in B | Fit bar turns orange; Review disabled; "Needs N more" | Pick less or upgrade B |
| Swytchcode not reachable | "Can't reach Swytchcode. Nothing has changed." | Retry |
| Needs approval (Business plan) | Item shows "waiting for approval" | Approve in Telegram or Slack; Resume |
| App closed mid-move | Next launch: "A move is half done. Resume?" | Resume or Discard plan |
| Assistant not running | "No assistant at 127.0.0.1:8642" | Start it, or pick by hand |

## 5. Copy rules

| Do | Don't |
|---|---|
| "3 files skipped: shortcuts." | "Oops! Some files couldn't be moved 😅" |
| "Blocked by rule: share only with B." | "Security alert!" |
| Numbers with units, in mono: `142.8 GB` | "Lots of space left" |
| Verbs on buttons: Connect, Review, Start move | "Let's go!", "Magic ✨" |
| Say what's safe: "Nothing has changed." | Leave the user guessing |

## 6. Accessibility

- Real `<button>`, `<input>` and `<label>` elements; every control is reachable with Tab.
- Text contrast is at least 4.5:1 on `#161614`; orange is never the only signal (labels say OK, BLOCK, COPY).
- Progress updates use `aria-live="polite"`; receipts are announced once.
- Touch targets are at least 44 px.

## 7. CLI flow

```text
swytchdrive setup
swytchdrive connect source --email a@gmail.com
swytchdrive connect dest   --email b@gmail.com
swytchdrive status
swytchdrive scan && swytchdrive ls
swytchdrive plan --select <id> --select <id>
swytchdrive move          # Ctrl-C pauses; run again to resume
swytchdrive move --first 20 # copy and check 20 files of different types first
swytchdrive move --wait   # at the 750 GB a day limit, wait and go on
swytchdrive verify
```

### Power Play

App activity shows the last 200 desktop command starts, returns, failures and Drive/Gmail progress events. Pause view freezes rendering only. Reload clears the buffer. Results describe IPC completion, not Google approval. Use Audit log for persisted calls and item outcomes. No raw arguments, error bodies, names or sign-in links enter the activity buffer.

The console accepts five exact in-app phrases. Select a gallery action or type it, then Run. Select a past command to recall it. The latest 30 results stay in memory. The console shares the migration busy flag and writer lease. Activity remains visible when busy.

- `swy whoami` checks browser session separately from key presence. `swy policy validate` checks local rules.
- `swytchdrive status source` and `swytchdrive status dest` summarize governed storage reads. `swytchdrive scan` counts source items without replacing the GUI inventory or CLI scan. These are app shortcuts, not shell passthrough.
- No new dependencies or provider methods. CLI 2.28.3 and existing Drive read methods cover these operations. The [tenant guide](https://docs.swytchcode.com/guides/multi-tenant/) lists 10 end users on Free. Provider app requirements and request quotas still apply. Live account eligibility is unverified.

### Workspace navigation

The menu has five places: Console, Accounts, Policies, Activity and Settings. A place with several screens lists them under its title: Connect, Scan, Plan, Move and Verify on Console, tabs elsewhere. Windows up to 760 px show the menu as a strip on top.

In Agentic the chat fills Console. A reply keeps running while another screen is open. The selected provider stays off until configured. Changing providers resets the conversation. A proposal is tied to the scan that produced it.
