# Fix log

Every fix, newest first: what broke, why, what changed, and what we learned. Add an entry in the same PR as the fix. Lessons that apply everywhere are collected at the end.

| # | Date | Area | Found by |
|---|---|---|---|
| F-36 | 2026-12-14 | Unassigned workspace | Offline production init with CLI 2.28.3 |
| F-35 | 2026-12-14 | First demo launch | Stubbed Ubuntu and Podman |
| F-34 | 2026-12-14 | Operator prerequisites | CLI and tenant guide review |
| F-33 | 2026-12-14 | Stale assistant proposals | Docked panel review |
| F-32 | 2026-12-14 | Demo access review and key replacement | Setup review and mocked Chromium |
| F-31 | 2026-12-14 | Equivalent OAuth links | Relay review and synthetic test |
| F-30 | 2026-12-14 | Setup locks after launch | Live SSH preflight |
| F-29 | 2026-12-14 | Drive email after reload | VM report and mocked Chromium |
| F-28 | 2026-12-14 | Browser handoff over VNC | User report and VM inspection |
| F-27 | 2026-12-14 | Stale demo session | User report and updater review |
| F-26 | 2026-12-14 | Fix log index | Documentation review |
| F-25 | 2026-12-14 | Drive v3 method IDs | Installed catalog and CLI regression |
| F-24 | 2026-12-14 | Browser session detection | CachyOS sign-in |
| F-23 | 2026-12-14 | Method detection | Local tooling fixture |
| F-22 | 2026-12-14 | Sensitive output | Mocked sign-in and code review |
| F-21 | 2026-12-14 | Verification pagination | Mocked desktop |
| F-20 | 2026-12-14 | Gmail delivery | Synthetic CLI |
| F-19 | 2026-12-14 | Account binding | Synthetic CLI |
| F-18 | 2026-12-14 | VM replacement | Deployment script review and stub |
| F-17 | 2026-12-14 | Migration safety | Synthetic CLI |
| F-16 | 2026-12-14 | Account and verification state | Mocked desktop |
| F-15 | 2026-12-13 | Connect link | Real run on the VM |
| F-14 | 2026-12-13 | UI rendering | Real run on the VM |
| F-13 | 2026-12-13 | Commit signing | GitHub "Unverified" badges |
| F-12 | 2026-12-13 | Setup with an API key | Real run on the VM |
| F-11 | 2026-12-13 | Setup errors | Real run on the VM |
| F-10 | 2026-12-13 | Plan screen | Browser test |
| F-09 | 2026-12-13 | Assistant model name | Hermes test |
| F-08 | 2026-12-13 | Method allowlist in Swytchcode | First real `swy exec` |
| F-07 | 2026-12-12 | Desktop image | CI |
| F-06 | 2026-12-12 | Lost replies, retries | e2e with a flaky fake |
| F-05 | 2026-12-12 | Truncated listings | e2e with a small response limit |
| F-04 | 2026-12-12 | Rule pack install | `swy policy validate` |
| F-03 | 2026-12-12 | Vulnerable dependencies | Security gate |
| F-02 | 2026-12-12 | App icons | Review on a light dock |
| F-01 | 2026-12-12 | Ownership offers | e2e |

---

### F-36 · Fresh project can lack a workspace

An isolated production init with CLI 2.28.3 wrote tooling.json without a workspace. Setup can now run workspace use for an existing name before enabling methods, only when unassigned. Reject flags and verify the written name. A later failure can leave this binding in place. Recheck before retrying. Rust validation and mocked UI cover input. Live workspace binding is pending.

### F-35 · Demo required an existing container

The launcher needed Podman to pull, then the updater required a standard container. Offer installation before pulling when necessary. Ask separately to initialize a clean volume. Stop on existing data or volume inspection errors. Stubbed tests cover refusal, passphrase mismatch and a loopback-only launch. See DEPLOY-VM.md for prerequisites.

### F-34 · Provider errors lost their recovery hint

The connection wrapper discarded setup_required and plan_limit on nonzero exit. Return only recognized codes or a generic failure. Explicit operator authorization now has a separate Setup action. A successful link request does not establish workspace configuration or explain a used-link rejection. Rust tests check redaction and Chromium checks the setup hint.

### F-33 · Assistant selection outlived the scan

A persistent panel lets the user change scans while a proposal is visible. Apply now checks the current scan and move state again. Mocked Chromium replaces the scan before Apply and verifies no stale ID enters the selection.

### F-32 · Review access before replacing a key

Browser login skipped demo review. Setup and Settings persisted new keys before project setup. Both now use one setup command under the writer lease. It installs methods and rules and checks tenant status for key access before writing a replacement. Failure can leave local project updates. CLI success does not establish Google consent or effective remote policy. See tests/desktop_smoke.py and candidate_key tests.

### F-31 · Equivalent URLs could reopen one authorization state

The relay compared raw URLs. Changing query order or percent encoding bypassed that comparison. Hash the validated state in memory for this viewer session and report dispatches and blocked duplicates without URLs. The equivalent-state case in `tests/demo_browser.py` dispatches once for three representations. This closes a local replay gap. It does not establish the cause of the live provider rejection.

### F-30 · Demo already starting long after startup

Podman’s conmon inherited file descriptors 8 and 9. A later preflight failed while the desktop was idle. Close both descriptors on Podman calls and check for leaks in `tests/vm_update.sh`. On the affected VM, verified the lock holders against the container monitor PID before renaming the stale setup locks. Preflight then passed. Never move the migration writer lock.

### F-29 · Reload cleared the typed Drive email after a cancelled sign-in

The Accounts screen rebuilt its inputs from provider data alone. The screenshot showed “Sign-in cancelled.” with the address still present before Reload. The cancellation message comes from the local cancel flag. Keep A and B drafts separately in session storage, clear each when erased or connected, and use provider data for identity. Storage-disabled webviews still allow typing. Never restore OAuth links or resume polling from a draft.

In `tests/desktop_smoke.py`, fail Connect, retry, cancel, check the address before reload, reload, check both drafts and disabled Scan, then return a different verified address and check that the old draft is gone. The earlier used-link error is separate. Its first use remains unknown.

### F-28 · Sign-in opened no browser on the viewer machine

The demo now forwards recognized Connect requests through the viewer SSH master to the client desktop portal. See [browser handoff](THREAT-MODEL.md#demo-browser-handoff) and `tests/demo_browser.py`. Keep manual copy as a fallback.

The opener runs in the container. VM inspection found no Firefox or xdg-open and an installed but idle TigerVNC clipboard helper. Start the helper during demo launch and offer an explicit private link copy on Setup, Drive and Mail. If clipboard access fails, select the link for Ctrl+C. The mocked browser test covers both paths. Verify cross-machine paste and live sign-in separately using the [demo guide](DEPLOY-VM.md#one-command-desktop-demo).

### F-27 · An existing VNC session survived a demo update

Pulling an image alone leaves the old process running. The regular updater also skips replacement for identical image IDs. Demo mode now stops the named desktop under the writer guard, restarts or replaces it, and checks the app, VNC and image before showing a password. The client uses a fresh private socket. See `tests/vm_update.sh` for busy, same-image and changed-image cases. Live replacement remains pending.

### F-26 · Two fixes were missing from the index

F-24 and F-25 were appended below F-01 without index rows. Restore newest-first order and link the regression checks to the entries. Before merge, compare the IDs in the table and headings in order to catch omissions and duplicates.

### F-25 · Drive bundle installed but no methods enabled

- **Symptom.** Setup cannot resolve google-drive.about.get.
- **Cause.** The provider slug differs from the Drive v3 method namespace. The fake accepted arbitrary suffixes.
- **Fix.** Keep google-drive for authentication, align the method ids and rule pack, and restrict the fake to known Drive ids.
- **Regression.** `drive_policy_matches_catalog` checks the rule pack. The final audit check in `tests/e2e.sh` failed on the old `files.update` suffix and passed with `drive.file.update`.
- **Lesson.** Run `tests/drive_catalog.py` against the installed bundle. Verify the verb and path before enabling any write.

### F-24 · Valid browser login displayed as signed out

- **Symptom.** Setup kept waiting after a successful browser login on CachyOS.
- **Cause.** A global search for “not ” matched unrelated provider status lines.
- **Fix.** Parse the user authentication type, session validity and email separately.
- **Regression.** `browser_session_ignores_provider_status` in `crates/core/src/swy.rs` covers the misleading provider status.
- **Lesson.** Test account state both outside the project and before connecting Google.

### F-23 · A method mentioned in metadata looked enabled
A text search matched IDs outside the tools map. Parse the file and require an object under the exact method ID. Test against a decoy ID in notes.

### F-22 · Connection errors could expose sign-in details
Raw provider responses can contain OAuth state. Return a safe diagnostic on failed connect or missing links. Keep raw Gmail messages out of command arguments even for short bodies. Test with synthetic values and check the rendered error.

### F-21 · Verify missed a pending item after 200 rows
The screen inferred totals from the first page of completed items. Filter for unchecked items before pagination and use the full match count. Test with item 201 still pending.

### F-20 · A lost Gmail reply could cause a duplicate
A failed or withheld response can follow a successful import. Stop on ambiguous delivery and review destination evidence before retrying. Include lost replies in regression tests.

### F-19 · A saved job could outlive its mailbox connection
A current tenant can point to a different mailbox after sign-in. Check live identities against the reviewed job at operation boundaries. Keep identities stable during a run.

### F-18 · A pull left the old desktop running
Starting an existing container reused its old image. Compare IDs, acquire the writer lock and replace the standard container only when necessary. Check the VNC banner and app process. See tests/vm_update.sh. Real VM retest pending.

### F-17 · A trashed copy counted as evidence
Ownership and checksum alone can still match a trashed copy. Require an explicit active destination and refresh previous checks. Keep the original if trash status is missing. See tests/migration_safety.py.

### F-16 · Stale responses after navigation
Detached renders could overwrite the new account state. Only apply results to a connected screen. Resolve two requests out of order in the regression test. See tests/desktop_smoke.py.

### F-15 · Connect A fails: "Swytchcode did not return a connect link"
- **Symptom.** Setup passed, but **Connect A in browser** showed the error with a JSON blob.
- **Cause.** `swy auth connect --json` (2.28.3) answers `{"authorization_url": ..., "connected_account_uuid": ..., "provider_slug": ..., "tenant_id": ...}`. We only read `url`, `link`, `connect_url` and `auth_url`, and the plain-text fallback needs spaces around the link.
- **Fix.** Read `authorization_url` first. Only `https://` links are ever opened. Unit test uses the exact real answer. (`fix(core): read the connect link from authorization_url…`)
- **Lesson.** Field names guessed from docs are wrong until a real binary answers. Keep a test with each real answer we see.

### F-14 · A screen shows twice
- **Symptom.** Accounts appeared two times, one under the other.
- **Cause.** Two navigations overlapped. Both renders appended to the same `<main>` after their awaits.
- **Fix.** Each render gets its own box; a render that was superseded draws into a detached box. (`fix(ui): a screen never renders twice…`)
- **Lesson.** Any `await` inside a render can interleave with another render. Render into something you own.

### F-13 · Nine commits on main show "Unverified"
- **Symptom.** Phase 2 commits had an Unverified badge.
- **Cause.** They were signed with an SSH key that is not registered on GitHub (`SHA256:32dP45…`; the registered one is `SHA256:RGAC1WB6…`). The PR was also merged with the GitHub button, which added a merge commit.
- **Fix.** Re-signed everything after `1384365` with the registered key, dropped the merge commit, force-pushed the branches then main. All 104 commits verified, history linear.
- **Lesson.** Check the signing key's fingerprint before signing (`ssh-keygen -lf`). Merge only with `--ff-only` from a terminal, never the GitHub button. Run repo commands from inside the clone.

### F-12 · Setup with an API key can't load SwytchDrive's rules
- **Symptom.** "This key couldn't load rules" with a valid key.
- **Cause.** With an API key (`SWYTCHCODE_TOKEN`), swy 2.28.3 treats policies as read-only and uses the workspace's saved policies, which replace the local `policies.json`. A key also takes priority over a `swy login` session.
- **Fix.** Setup offers **Sign in with browser** (`swy login`, device link). The key is optional. `swytchdrive login` and `swytchdrive token --clear` in the CLI. (`feat(core|cli|app): Swytchcode browser sign-in…`)
- **Lesson.** Prefer the signed-in session for a local app. A saved key silently wins; give a way to forget it.

### F-11 · Setup error says nothing useful
- **Symptom.** "Swytchcode could not enable google-drive.about.get, …" with no reason.
- **Cause.** We dropped swy's stderr and stdout.
- **Fix.** Errors now carry what Swytchcode said, with ANSI codes stripped and capped at 400 characters. (`fix(core): setup shows what Swytchcode said…`)
- **Lesson.** Never replace a tool's error with our own words. Add context, keep theirs.

### F-10 · Plan screen prints the method picker's name instead of the picker
- **Cause.** The table helper treated any object with a `name` property as `{name: text}`; a `<select>` has `name`.
- **Fix.** Check `instanceof Node` first.
- **Lesson.** Duck typing on DOM elements is a trap. Check real types first.

### F-09 · Hermes answers "model not found"
- **Cause.** We sent `model: "default"`. Hermes serves `hermes-agent`, OpenClaw serves `openclaw`.
- **Fix.** Ask the server for its model name and fall back to the known default per assistant.

### F-08 · `swy exec` refuses every Drive call on a real install
- **Cause.** swy only runs methods listed in the project's `tooling.json`. Setup didn't add them.
- **Fix.** Setup runs `swy add method <id>` for every id and fails if one is missing.
- **Lesson.** The fake must enforce what the real tool enforces, or e2e passes for the wrong reason. The fake now refuses unadded methods.

### F-07 · Desktop image
- Xpra isn't in the Ubuntu 26.04 archive, so the image uses TigerVNC, viewed over an SSH tunnel.
- The build no longer depends on a proxy CA from the build machine.

### F-06 · Lost replies make duplicates; Google says slow down
- **Cause.** A copy or folder create can succeed while its reply is lost; a retry made a second one. 429 and rate-limit 403s were treated as failures.
- **Fix.** Every write is tagged with the job and source id and looked up before a retry. Exponential backoff with jitter on slow-down answers. The same pattern is used for Gmail import (looked up by Message-ID) and cleanup (rechecked before each call).
- **Lesson.** Assume every write can succeed without telling you.

### F-05 · A cut-short listing was treated as complete
- **Cause.** swy cuts responses at its size limit and flags it in a header.
- **Fix.** A truncated answer is an error; the scan asks for smaller pages.

### F-04 · Rules not applied
- **Cause.** The pack was written where swy doesn't read it, and the policy tests weren't where swy runs them. `methods.toml` overrides didn't reach the allowlist.
- **Fix.** Install into `.swytchcode/integrations/policies.json` with list files next to it. `scripts/validate-policies.sh` runs every policy test through the real binary in CI and fails if the test count drops.
- **Lesson.** Validate rules with the real enforcer, offline, on every change.

### F-03 · Security gate blocks the bundled swy
- **Cause.** swy 2.28.3 is built with Go 1.27.4 and x/mod 0.36.0: 8 Go advisories.
- **Fix.** Accepted until 2027-01-12 with a written reason (Swytchcode needs to rebuild). Runtime image takes Debian security updates. Four unmaintained notices for crates we don't compile are recorded.

### F-02 · App icon disappears on light docks
- **Fix.** Opaque square tiles and a pixel-fitted 16 px favicon.

### F-01 · Ownership offer gone before B accepts
- **Fix.** Make a fresh offer when the old one is missing, and ask B to review the new list (the review id changes).

---

## What we learned (keep this list short)

1. **Test against the real binary early.** Three of the worst bugs (F-08, F-12, F-15) only showed up on the first real run.
2. **A fake must be at least as strict as the real thing.**
3. **Preserve safe error details.** Exclude secrets, sign-in URLs and file contents from diagnostics.
4. **Every write can succeed silently.** Tag, look up, then retry.
5. **API key vs signed-in session matter in Swytchcode.** With a key, workspace rules win and local rules are read-only.
6. **After a merge, the VM needs the new image** (`podman pull`, recreate). The image is built about 10 minutes after main changes.
7. **Signing:** one registered key, ff-only merges, run from inside the repo.
