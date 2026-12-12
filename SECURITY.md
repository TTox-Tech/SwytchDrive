# Security

## Reporting
Please report vulnerabilities privately through GitHub's "Report a vulnerability" (Security tab), not in public issues. We aim to reply within 72 hours.

## Threat model (v0.1)

| Threat | Protection |
|---|---|
| A bug or an agent deletes or leaks files | Every Google call goes through Swytchcode. The policy pack denies anything not on the 9-method allowlist, blocks DELETE and trash, blocks public/domain/group sharing, and only allows sharing with the destination account. |
| A hijacked agent (prompt injection through file names) | Agent sees names and sizes only; it can't call Google; its answer is reduced to ids that exist in the scan; it must run on 127.0.0.1. |
| Wrong account signs in | The signed-in email must match the typed one, else it's disconnected. Source and destination must differ. |
| Token theft from disk | Tokens and keys only in the OS keychain. Google logins are held by Swytchcode. Local state files are encrypted (XChaCha20-Poly1305, 256-bit). App folders are owner-only on Unix. |
| A malicious file name attacks the window | File names are only ever set with `textContent`; strict CSP (`script-src 'self'`, no remote content); Tauri capabilities limit the window to SwytchDrive's commands and events. |
| Tampered Swytchcode binary | `scripts/fetch-swy.mjs` pins the version and checks npm's sha512 integrity before bundling. |
| Recorded traffic or reports decrypted later by a quantum computer | Shared reports use hybrid X25519 + ML-KEM-768. Swytchcode's TLS (Go) negotiates X25519MLKEM768 by default. |
| Crash mid-move leaves a mess | Each step is recorded before the next; re-running resumes and never duplicates folders or copies. |
| Telemetry leaking file names | Swytchcode telemetry is turned off for every call SwytchDrive makes (`SWYTCHCODE_NO_TELEMETRY=1`). |

## Limits
- Swytchcode only governs calls that go through it. Don't give an agent shell access to the machine running SwytchDrive.
- Local policy files can be edited by anyone with access to your user account. Link the Swytchcode project to a workspace to get signed, tamper-resistant policies.
