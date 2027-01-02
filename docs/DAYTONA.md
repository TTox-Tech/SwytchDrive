# Daytona v0 to the new Daytona

Preview, CLI only. `swytchdrive daytona` brings archived sandboxes from Daytona v0 to the new Daytona: one plan, one approval for all of them, a check of every copy and a signed report. Tested against a stand-in for both Daytona APIs. **Not yet run on a real Daytona organization.**

## Contents

- [Steps](#steps)
- [What is carried over](#what-is-carried-over)
- [What the check compares](#what-the-check-compares)
- [Governance](#governance)
- [When something stops](#when-something-stops)
- [Limits and unknowns](#limits-and-unknowns)

## Steps

Daytona makes each copy itself, from the last backup of the archived sandbox. SwytchDrive decides which ones, asks Swytchcode before each import and each stop, and writes down what Daytona answers.

```sh
swytchdrive login                               # Swytchcode browser sign-in
swytchdrive daytona setup                       # installs the rule pack, once
swytchdrive daytona key                         # reads the API key from stdin into the OS keychain
swytchdrive daytona plan                        # lists what moves, what stays and what is lost
swytchdrive daytona import --approve <hash>     # import, check, stop, one sandbox at a time
swytchdrive daytona report --out daytona.json   # what is left to do by hand, signed
```

The key needs `read:sandboxes` and `write:sandboxes` in the organization's default project. Do not give it `delete:sandboxes`: nothing here deletes.

| Command | Changes anything? |
|---|---|
| `scan` | No. Lists every v0 sandbox and whether it can be imported |
| `plan [--select <id>]…` | No. Reads the settings too, and saves the plan encrypted on this computer |
| `import --approve <hash> [--keep-running]` | **Yes, on Daytona.** Makes new sandboxes, and stops each one after its check |
| `verify [--plan <hash>]` | Checks the imported ones again, and stops one whose first check was cut short |
| `report [--plan <hash>] [--out <file>]` | No. `swytchdrive report --verify <file>` checks the signatures |
| `explain <v0 id> [--plan <hash>] [--force]` | No. Asks the installed policies and sends nothing |

## What is carried over

| Setting | After the import |
|---|---|
| Files | As in the last backup. The plan shows its time |
| Name, labels, CPU, memory, disk, user | Carried over by Daytona, which may adjust them. The check says where they differ |
| Environment variables | Carried over, except those filled from a secret. The report names them |
| Auto-stop, network rules | Carried over as the idle timeout and the network policy |
| Sandbox id, preview addresses | New |
| Volumes, outbound proxy, auto-delete | Not carried over. The plan names each one |
| Running programs, memory | Not carried over |

Only archived container sandboxes can be imported. The plan gives the reason for every one it leaves out. The v0 sandbox stays; Daytona adds the label `daytona.io/migrated-to` to it.

## What the check compares

It waits until the new sandbox has started, then compares its origin, CPU, memory, disk, labels, user, idle time and network rules with v0. Differences go in the report. A copy does **not** count as good when it names another origin, when it cannot start, or when it can reach more of the network than the old one. It is stopped in that last case too.

Files are not compared. Daytona makes the copy and gives no checksum of it.

## Governance

Each step is one Swytchcode call to SwytchDrive's own provider, `swytchdrive.daytona`, with its own [rule pack](../policies/daytona/policies.json). If the rules allow it, a listener inside the running import answers with a one-time grant, and only then does SwytchDrive call Daytona. The Daytona key and the sandbox's settings never go to Swytchcode.

| Policy | What it does |
|---|---|
| `sdt-allow-daytona-intents` | Allows scan, import and stop, and denies any other call |
| `sdt-never-force` | Blocks a forced import, which would make a duplicate |
| `sdt-only-approved-sandboxes` | Blocks a sandbox that is not in the approved plan. The list holds `<v0 id>@<plan hash>`, one at a time, and is empty between runs |
| `sdt-stop-only-our-imports` | Blocks stopping a sandbox this import did not make |

A plan of 20 sandboxes uses about 42 Swytchcode calls: one for the plan, one at the start of the import, and two for each sandbox.

## When something stops

- **Ctrl-C** finishes the sandbox in hand. Run the same `import` again to go on.
- **The program or the network dies in the middle of an import.** Run it again. `force` is never sent, so Daytona answers with the sandbox it already made.
- **The names of secret variables** come only in the first answer. They are saved before anything else happens. If that answer was lost, the report says that the names are unknown, and the sandbox is left as it is because this run cannot prove it made it.
- **A sandbox changed after the plan.** It is not imported. Plan again and approve the new hash.
- **Daytona says to wait** (429, 503). SwytchDrive waits as long as it asks, up to 5 minutes at a time, and tries 6 times. A reached limit or missing credit stops the import at once.

## Limits and unknowns

- The agent has no Daytona tools and the window has no screen for it yet.
- v0 limits the network of a whole organization on its lower tiers. That is not a setting of the sandbox, so the plan cannot see it. The new sandbox may be open where the old one was not.
- v0 counts CPUs and the new platform counts cores. The report shows both numbers when the new one is smaller, without saying which is faster.
- Imports run one after the other.
