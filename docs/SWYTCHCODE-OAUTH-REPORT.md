# Google Drive sign-in says “already used” the first time a user opens a fresh link

**To** Swytchcode Support and Authentication Engineering

**Reported by** TTox.Tech · SwytchDrive · contact@ttox.tech

**15 December 2026** · Google Drive · Tenant OAuth · Blocks account connection

## What the user sees

SwytchDrive helps people move files between two Google Drive accounts. Before a migration can start, the user connects the source account (A) and the destination account (B). We use a separate Swytchcode tenant for each account.

The user clicks **Connect A** once. Swytchcode issues a fresh sign-in link. The user opens it once, expecting to choose a Google account and approve access. The Swytchcode page displays this message before the user reaches Google.

> This link was already used - go back and click Connect again.

The desktop app keeps waiting for sign-in. Following the message and starting again with a fresh link produced the same error. The user never reached Google consent, so they could not connect the source account or start a migration.

**Can you confirm why one page load sends two session requests, and advise how users can connect safely while you investigate?**

## What we found

We removed the desktop app from the test. We asked the Swytchcode CLI for a new link and opened it once in a clean browser. **All four runs produced two session requests, 2–4 milliseconds apart.** In every run, the browser received HTTP 410 first and HTTP 200 next. The page still showed “already used.”

The [Swytchcode multi-tenant guide](https://docs.swytchcode.com/guides/multi-tenant/) says each link works once and expires after ten minutes. In our tests, the browser sent both requests within seven seconds of the CLI returning the link.

### One attempt, step by step

```mermaid
flowchart TD
    A["User clicks Connect A once"] --> B["CLI returns a fresh link"]
    B --> C["Browser opens the hosted sign-in page once"]
    C --> D["Session POST 1 · 0 ms"]
    C --> E["Session POST 2 · 2 ms"]
    D --> F["HTTP 200 · 592 ms"]
    E --> G["HTTP 410 · 394 ms"]
    F --> H["Page still shows ‘already used’"]
    G --> H
    H --> I["Google consent never appears"]
```

The diagram combines the user’s entry point with the request timings from run B, which used the CLI directly.

In Chromium run B, the browser opened one link. The hosted sign-in page then sent the same request twice. Times below are relative to the first request.

| Elapsed | What happened |
|---:|---|
| 0 ms | The page sent session request 1. |
| 2 ms | The page sent request 2 to the same URL with the same nonempty body. Request 1 was still pending. |
| 394 ms | Request 2 returned HTTP 410 (Gone). |
| 592 ms | Request 1 returned HTTP 200 (OK). |
| After both responses | The page still showed the error. Google consent never appeared. |

**Working hypothesis.** The two requests may be competing to use the same single-use link. The page may retain the error even when the other request returns 200. Only Swytchcode can confirm which request, if either, consumed the link. A 200 response at this step does not establish Google authorization.

## How to reproduce without SwytchDrive

1. Use a test project linked to a Swytchcode workspace and a tenant with no connected Google Drive account. Verify the selected workspace with `swy workspace` and the tenant with `swy auth status --tenant <test-tenant>`.
2. Run `swy auth connect google-drive --tenant <test-tenant> --json` from a test harness. Capture the authorization URL in memory and keep it out of logs.
3. Open a clean browser context. Start observing session POST requests before navigating. Record the request order, timestamps and HTTP statuses. Exclude OPTIONS preflight requests.
4. Navigate to the returned URL exactly once. Do not preview, forward, paste or reload it. Check whether the browser reaches Google consent or displays the used-link message. Stop before granting access.
5. Repeat with a fresh link and clean context for each row below. Please also repeat with normal network access to check whether the restrictions in our test affected the result.

## Evidence for log correlation

All times are **14 December 2026, UTC** (15 December in India). These are browser and CLI observations. Server processing order may differ.

| Event | A · Chromium | B · Chromium | C · Firefox |
|---|---|---|---|
| Credentials available | Workspace key only, isolated home | Key + CLI session | Key + CLI session |
| CLI returned fresh link | 19:13:45.290 | 19:14:12.087 | 19:18:43.770 |
| Session POST 1 sent | 19:13:49.566 | 19:14:15.140 | 19:18:50.425 |
| Session POST 2 sent | 19:13:49.570 | 19:14:15.142 | 19:18:50.427 |
| Gap | 4 ms | 2 ms | 2 ms |
| HTTP 410 received | 19:13:49.953 | 19:14:15.534 · POST 2 | 19:18:51.077 · POST 2 |
| HTTP 200 received | 19:13:50.216 | 19:14:15.732 · POST 1 | 19:18:51.643 · POST 1 |
| Page result | Already used | Already used | Already used |

- **Run A** recorded response arrival order only. We cannot assign each response to a specific request in that run.
- **Runs B and C** matched each response to its request. Both POSTs came from the hosted authentication page frame. We compared URLs and nonempty request bodies in memory and confirmed they were byte-identical within each run.

### Environment and remaining uncertainties

- **System** — CachyOS Linux x86_64, Swytchcode CLI 2.28.3, Playwright headless Chromium 160.0.8195.19 and Firefox 162.0. Playwright used its Ubuntu 24.04 x64 fallback build for Firefox.
- **Network** — Service workers were blocked. We allowed HTTPS only to `auth.swytchcode.com` and `api-v2.swytchcode.com` to stop before Google consent. An external resource was blocked in each run. The duplicate POSTs and the error rendered on the hosted page.
- **Workspace** — Session alone, key alone and both selected the same current project workspace. The operator and both tenant connection lists were empty. All three attempts returned links without `setup_required`. We could not verify the operator’s OAuth app selection or which credential the backend used when both were available.
- **Scope** — We tested one workspace and Google Drive. We do not know whether other providers or customers are affected.

## Run D and local audit evidence

We repeated B in Chromium with the same restrictions. At 19:56:26.282 and 19:56:26.284 UTC on 14 December 2026, the hosted frame sent session POSTs with identical URLs and nonempty byte-identical bodies. POST 1 returned 410 at .676, the browser console reported a resource error containing 410 at .677, and POST 2 returned 200 at .888. The request ordinals reversed relative to B and C. The 410 still arrived first. The page showed the used-link error and the tenant remained empty. Neither session response exposed an X-Request-ID header to the recorder.

Local CLI audit entries for `auth connect google-drive` recorded success at 19:14:10 (B, 1345 ms), 19:18:42 (C, 1357 ms) and 19:56:21 (D, 1201 ms). These confirm CLI execution only. A used an isolated home directory. Earlier SwytchDrive source checks at 19:10:15, :19, :22 and :26 UTC recorded `drive.about.list` as UNAVAILABLE with outcome unknown and no HTTP code. These earlier checks cannot identify the browser failure.

## What we need from Swytchcode

1. **Check the server logs.** Can you correlate the times above with link issuance, expiry and first use? What caused the 410, and what did the 200 represent?
2. **Check the hosted page.** What triggered the second POST before the first returned? How does the page decide which response to display when they arrive out of order?
3. **Advise on a workaround.** Is there a supported way to connect a Google Drive tenant while this is investigated? How can an operator verify the selected OAuth app without changing it?

**Suggested regression check.** Open a fresh link once and confirm the user reaches consent. Test both response orders if duplicate requests occur. Confirm that reopening a consumed link still fails.

We can coordinate another run through a private support channel if you need a non-secret request ID. We have excluded authorization URLs, request bodies, state values, account identifiers, credentials, cookies and HAR files.
