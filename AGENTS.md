# Working on SwytchDrive (for humans and coding agents)

We follow [Ponytail](https://github.com/DietrichGebert/ponytail): be lazy about the solution, never about reading.

Before a new feature, check feasibility against official Swytchcode docs and the pinned CLI. Check free-tier quotas, paid dependencies, open-source licensing, security and the end-to-end workflow. Record sources, tested versions, fallback options and unknowns in the change record.

Before writing code, stop at the first rung that holds:
1. Does this need to exist?
2. Is it already in this codebase?
3. Does the standard library do it?
4. Is it a native platform feature (the browser, the OS keychain, Google's server-side copy)?
5. Does an installed dependency do it?
6. Can it be one line?
7. Only then, the minimum that works, plus one small test if it has logic.

Never on the chopping block: validation at trust boundaries, data-loss handling, security, accessibility.

House rules:
- Every Google call goes through `swy::Swy::exec`. No direct HTTP to Google, ever.
- No delete code path. If you think you need one, open an issue first.
- New Swytchcode method = add it to `methods.rs` and to the allowlist in `policies/policies.json`, with a test in its `tests` block.
- Logic with a branch, a loop, a parser or security gets a test. Run `cargo test --workspace && tests/e2e.sh`.
- File names and agent output are untrusted data. Show them with `textContent`, never as HTML.
- Every fix gets an entry in `docs/FIXES.md` in the same PR. Update `docs/STATE.md` when something starts or stops working.

## Public attribution

Ponytail and the house rules apply to every change. For project-maintained commits use `TTox.Tech <contact@ttox.tech>` as author and committer, sign with a trusted maintainer key and verify the signature. Preserve external contributors’ authorship.

Keep PR titles, descriptions, source branch names, commit messages and trailers free of assistant names, generated-by credits, chat links and session IDs. Check the complete outgoing range before opening a PR. Use the project contact only where an email is needed.

## Record every change

Follow the [change record](CONTRIBUTING.md#change-record) for every commit and PR, including docs, tests, CI/CD and ops. Sign each small independent change separately. Keep security changes separate. A PR may contain many commits. Record the reason, outcome and evidence as you work. Update existing docs in place, preserve useful failure details and label unverified claims. Recheck the full diff against the PR and docs before merge.
