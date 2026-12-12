# Security policy

## Reporting a vulnerability

Please report privately through GitHub's **Report a vulnerability** button (Security tab). Don't use public issues. We aim to reply within 72 hours and to agree a disclosure date with you.

Include: what you found, how to reproduce it, the version or commit, and the impact you expect.

## Supported versions

| Version | Supported |
|---|---|
| `main` | Yes |
| v0.1 (pre-alpha) | Fixes go to `main` |

## Scope

| In scope | Out of scope |
|---|---|
| SwytchDrive app, CLI, rule pack, packaging | Bugs in Google, Swytchcode or the assistants themselves (report to them) |
| Bypassing a rule through SwytchDrive | Attacks that need full control of the user's account on the machine |

## Threat model

See [docs/THREAT-MODEL.md](docs/THREAT-MODEL.md).
