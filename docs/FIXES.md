# Fix log

Every fix, newest first: what broke, why, what changed, and what we learned. Add an entry in the same PR as the fix. Lessons that apply everywhere are collected at the end.

| # | Date | Area | Found by |
|---|---|---|---|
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
3. **Show the upstream error verbatim.**
4. **Every write can succeed silently.** Tag, look up, then retry.
5. **API key vs signed-in session matter in Swytchcode.** With a key, workspace rules win and local rules are read-only.
6. **After a merge, the VM needs the new image** (`podman pull`, recreate). The image is built about 10 minutes after main changes.
7. **Signing:** one registered key, ff-only merges, run from inside the repo.
