# DevSecOps: how we keep vulnerable code out

Red team says how it breaks. Blue team says what stops it. DevSecOps makes the check run on every push, so nobody has to remember.

## Contents

- [1. The rule](#1-the-rule)
- [2. Red team: how someone would attack us](#2-red-team-how-someone-would-attack-us)
- [3. Blue team: what stops each attack](#3-blue-team-what-stops-each-attack)
- [4. The gate: five vulnerability sources](#4-the-gate-five-vulnerability-sources)
- [5. When the gate runs](#5-when-the-gate-runs)
- [6. When the gate fails](#6-when-the-gate-fails)
- [7. Commits](#7-commits)
- [8. Known gaps](#8-known-gaps)

## 1. The rule

Nothing merges and nothing ships while any of our sources knows a fixed vulnerability in what we build. A known advisory with no fix yet is written down in [section 8](#8-known-gaps) with a date to look again, never silently ignored.

## 2. Red team: how someone would attack us

| # | Attack | What they'd get |
|---|---|---|
| A1 | A crate we depend on ships a bug that is already public (RUSTSEC / CVE) | Code running inside the mover, with the user's Google session |
| A2 | The Swytchcode binary we bundle is built with a vulnerable Go standard library | Same as A1, inside the process that holds the tokens |
| A3 | The container base image has an unpatched OS package (openssl, glibc) | A way into the demo server |
| A4 | A GitHub Action we use gets a new malicious release under the same tag | Our CI token and every release we publish |
| A5 | Someone commits a token or key | Direct access to an account |
| A6 | A typo-squatted or yanked crate, or a crate from an unknown git repo | Code we never reviewed |
| A7 | A pull request quietly loosens a Swytchcode rule | The guardrail stops guarding |
| A8 | A tampered Swytchcode download from npm | A fake `swy` that sees every call |
| A9 | Prompt injection in a file name makes the assistant pick files | Files the user never chose get moved |

## 3. Blue team: what stops each attack

| Attack | Control | Where |
|---|---|---|
| A1 | `cargo-deny` against RustSec, OSV.dev scan of `Cargo.lock`, GitHub dependency review | [security.yml](../.github/workflows/security.yml) |
| A2 | `govulncheck -mode=binary` on all four `swy` builds | security.yml, `sidecar` job |
| A3 | Trivy image scan, fixable HIGH/CRITICAL fail the build; Debian slim base; runs as uid 10001 | [container.yml](../.github/workflows/container.yml) |
| A4 | Every action pinned to a full commit SHA; checkout keeps no credentials; workflows get read-only tokens by default | all workflows |
| A5 | TruffleHog on the whole history (verified and unknown findings fail) | security.yml, `secrets` job |
| A6 | `cargo-deny` bans wildcards, yanked crates and any source other than crates.io; licences on an allow list | [deny.toml](../deny.toml) |
| A7 | Policy pack is compiled into the binary; rule changes need review (roadmap: CI fails if a PR loosens a rule) | `policies/` |
| A8 | `fetch-swy.mjs` checks the binary's package against a sha512 kept in the script; version pinned (F-194) | [scripts/fetch-swy.mjs](../scripts/fetch-swy.mjs) |
| A9 | The assistant only returns ids; ids are checked against the scan; nothing moves without the user's click | [THREAT-MODEL.md](THREAT-MODEL.md) |

## 4. The gate: five vulnerability sources

Each source is maintained by a different team, so one missing an advisory doesn't let it through.

| Source | Maintained by | What it checks | Tool |
|---|---|---|---|
| RustSec Advisory DB | Rust Secure Code WG | Rust crates in `Cargo.lock` | cargo-deny |
| OSV.dev | Google, aggregating GHSA, RustSec, Debian and others | `Cargo.lock` | osv-scanner |
| GitHub Advisory Database | GitHub security lab, reviewed | Dependency changes in each PR | dependency-review-action |
| Go vulnerability DB | Go security team | Go code compiled into `swy` | govulncheck |
| NVD + Debian security tracker | NIST, Debian | OS packages and binaries in the image | Trivy |

All lookups fail closed: if a database can't be reached, the job fails instead of passing.

## 5. When the gate runs

| Event | What runs |
|---|---|
| Every push and pull request | All of section 4, plus tests, clippy, e2e and the four platform builds |
| Every night (02:17 and 02:41 UTC) | The same scans on `main`, because new CVEs appear for code that didn't change |
| Push to `main` or a `v*` tag | The container is published to ghcr.io only after its scan passed |

## 6. When the gate fails

1. Read which source flagged what. Check the advisory, not just the ID.
2. Upgrade the dependency. That's the fix nine times out of ten.
3. If there is no fixed version: replace the dependency, or prove the vulnerable path isn't reachable and add a dated ignore with the reason in `deny.toml` and a line in section 8.
4. If a published release is affected: follow [SECURITY.md](../SECURITY.md), publish a fixed release, say what users should do.

## 7. Commits

One change per commit: `feat`, `fix`, `security`, `test`, `ci`, `build`, `docs`, `ops`. A security fix never rides along with a feature, so it can be reviewed, reverted and backported on its own.

## 8. Known gaps

| Gap | Why | Next step |
|---|---|---|
| No in-app updater; Windows installers are not Authenticode-signed | The updater key must be created and held by the maintainer (repository secret plus public key in `tauri.conf.json`); a code-signing certificate costs money | OPS-2b in [PLAN](PLAN.md); release files are already signed keyless with provenance and an SBOM ([RELEASE.md](RELEASE.md)) |
| Base images pinned by tag, not digest, pulled from the ECR Public mirror of Docker's official images | Tag pinning keeps OS fixes flowing; the nightly Trivy scan catches regressions. The mirror needs no Docker Hub sign-in (F-71) | Revisit with Renovate digest pins |
| Bundled `swy` 2.28.5 still links golang.org/x/mod 0.36.0: 2 advisories (GO-2026-6179/6180, fixed in x/mod 0.40.0). Only `x/mod/semver` is linked, not the vulnerable sumdb/tlog code. The 6 Go stdlib advisories of 2.28.3 are fixed by its Go 1.27.5 build | It's Swytchcode's binary; we can't rebuild it | Reported upstream. Accepted until 2027-01-12 in [`security/govulncheck-exceptions.txt`](../security/govulncheck-exceptions.txt) and [`security/trivyignore`](../security/trivyignore); after that the gate blocks again. Bump the pin in `fetch-swy.mjs` when a build with x/mod 0.40.0 ships |
| GitHub dependency review returns 403 | The repository's dependency graph is off | Turn on Settings → Advanced Security → Dependency graph |
| `main` has no branch protection or ruleset; no check is required before merge | Single maintainer, merges done locally with `--ff-only` | Add a ruleset on `main`: require PRs, signed commits, linear history and the `ci`, `security` and `container` checks; block force pushes and deletion |
| GitHub secret scanning and push protection are off | Repository setting (free on public repos) | Turn on Settings → Advanced Security → Secret scanning and Push protection. TruffleHog in CI stays as the second source |
| The VM checks image signatures only where `cosign` is installed | Rule 14: we don't install software on the maintainer's servers | Images are signed and run by digest (F-152). Install `cosign` on the VM and set `SWYTCHDRIVE_REQUIRE_SIGNED=1` |
| Test-only JavaScript: axe-core 4.14.1 (MPL-2.0) in `tests/vendor` | Not shipped in any build or image | `scripts/check_vendor.py --fetch` compares it with npm in CI; bump by hand |
| Object storage test servers in CI | fake-gcs-server is built from source by `go install` at tag v1.56.1 (Go module checksum database checks it); Azurite runs from `mcr.microsoft.com/azure-storage/azurite` pinned by sha256 digest, because its npm tree carries 7 moderate advisories. Both listen on 127.0.0.1 only and see test data only | Bump by hand with the digest; never ship either in a release image |
| Rule-loosening check (A7) is manual | Needs a policy diff tool | Day 6 of the pilot plan |
