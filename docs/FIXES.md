# Fix log

Every fix, newest first: what broke, why, what changed, and what we learned. Add an entry in the same PR as the fix. Lessons that apply everywhere are collected at the end.

| # | Date | Area | Found by |
|---|---|---|---|
| F-248 | 2027-01-02 | Archived Daytona v0 sandboxes had to be imported one row at a time, with nothing written down | Request from Swytchcode |
| F-246 | 2026-12-28 | The security checks failed on every branch: a withdrawn crate, and a zbus vulnerability in code that is never built | CI on PR 124 |
| F-245 | 2026-12-28 | A slow agent was reported as a used-up limit, because the chat also read the words of the fix | Review for F-244 |
| F-244 | 2026-12-28 | The window showed raw errors first, some without a code, and had no list of the codes | Maintainer |
| F-243 | 2026-12-26 | The usage indicator read as a badge, and did not say what had used the calls | Maintainer |
| F-242 | 2026-12-26 | The agent always thought at medium depth, and a level set by hand was lost at the next start | Maintainer asked for the full strength of the model |
| F-241 | 2026-12-26 | The agent rarely asked what kind of move the person wanted, and suggested nothing | Maintainer |
| F-240 | 2026-12-24 | An image build failed twice, because the base image registry kept refusing for more than half an hour | Image check of the pull request for F-237 |
| F-239 | 2026-12-24 | During a storage copy the count of Swytchcode calls stood still, and the chat had no link to the storage plan | Rehearsal of the first real storage run |
| F-238 | 2026-12-24 | A blocked call showed swy's log lines instead of the policy's words, and a speed policy was never waited out | Rehearsal of the first real storage run |
| F-237 | 2026-12-24 | The agent could save and plan a move to a storage destination nobody had allowed | Rehearsal of the first real storage run |
| F-236 | 2026-12-23 | The update to ureq 3 did not build, and its new default would send the agent's key through a system proxy | Dependabot PR 116 |
| F-235 | 2026-12-22 | The agent told people to connect their accounts elsewhere, although it can open the form | Maintainer, first agent run on the VM |
| F-234 | 2026-12-22 | After a change of Swytchcode account no Google account could be added, and the message blamed the sign-in | Maintainer, first agent run on the VM |
| F-233 | 2026-12-22 | The CLI printed email addresses and a storage account name in full, also into CI logs and screenshots | CodeQL alerts 24 to 27, 32 and 33 |
| F-232 | 2026-12-22 | An image check failed when the registry of the base images refused a download | CI on PRs 101, 105, 106 and 110 |
| F-230 | 2026-12-22 | Nobody had tested putting the data folder back on another computer, or a lost passphrase | Full audit, recovery drill |
| F-229 | 2026-12-22 | A new version had to be found, checked and installed by hand | Gap OPS-2b |
| F-227 | 2026-12-22 | A Gmail move had no history: a new one replaced it, and another Swytchcode account still saw it | Open point of F-190 |
| F-228 | 2026-12-22 | The app log showed the lines of every Swytchcode account used on the computer | Same |
| F-217 | 2026-12-22 | A crash while saving could leave half a scan, and the spec, the agent's request and the last started plan were readable text | Full audit of `main`, low findings |
| F-218 | 2026-12-22 | Other users of the computer could read file names and addresses in the running program's arguments | Same |
| F-219 | 2026-12-22 | A call stopped at its time limit could go on in the background, and the first screen could wait for `swy --version` without end | Same |
| F-220 | 2026-12-22 | The agent could ask for a password by writing it with letters from another alphabet | Same |
| F-221 | 2026-12-22 | One endless line from the agent could fill the memory, and Stop waited for the agent's next line | Same |
| F-222 | 2026-12-22 | The app and the CLI, started for the first time at the same moment, could each make a data key | Same |
| F-223 | 2026-12-22 | A Google answer without an id or a file list was taken as done, or as an empty folder | Same |
| F-224 | 2026-12-22 | Tokens and keys typed into the CLI were shown on the terminal | Same |
| F-225 | 2026-12-22 | The assistant installers ran whatever was newest, and a release was built with caches other runs had written | Same |
| F-226 | 2026-12-22 | Smaller guards: 32-bit review ids, an 8-digit hex VNC password, and a scan saved after its lock was gone | Same |
| F-231 | 2026-12-22 | A new `main` twice had no VM image, because the registry refused the upload once | CI on `main` after PR 98 and PR 99 |
| F-190 | 2026-12-22 | Start fresh kept showing the last move, and history from every Swytchcode account was one list | Maintainer, first run on the VM after PR 97 |
| F-212 | 2026-12-22 | A copy always started private: people who worked on the files lost access until each one was shared by hand | New screen 114 |
| F-213 | 2026-12-22 | Several accounts could not be worked through: saved pairs did not say which one was done, and each had to be typed | New screen 119 |
| F-214 | 2026-12-22 | Files in shared drives were never listed, so a move left them out without a word | Audit M4 |
| F-215 | 2026-12-22 | The agent saw only the first 200 items of a folder without being told, and each look at the status cost 2 billed calls | Audit M10, M11 |
| F-216 | 2026-12-22 | Every page of Activity or of a move decrypted the whole log or the whole plan again | Audit M19 |
| F-211 | 2026-12-22 | After a finished move nothing said what is left to do, and copying what changed since needed a repeat schedule | New screen 118 |
| F-210 | 2026-12-22 | What a copy does not bring along was spread over three lines and a dialog | New screen 112 |
| F-209 | 2026-12-22 | The only way to see if a move comes out right was to start all of it | New screens 115 and 116 |
| F-208 | 2026-12-22 | Files could be chosen by folder only | New screen 113 |
| F-207 | 2026-12-22 | A move could not be kept to the night or the weekend, a storage copy took the whole line, and a pause at Google's daily limit was forgotten when the window closed | Full audit of `main` (M5) |
| F-206 | 2026-12-22 | A copy between storage accounts could be planned in the window but only started from a terminal, one folder at a time | Full audit of `main` (M13) |
| F-205 | 2026-12-22 | An approved storage destination stayed approved when its bucket or account was changed | Full audit of `main` (M12) |
| F-204 | 2026-12-22 | "Your answer is sent when the agent finishes" vanished within a second | Desktop smoke test, one failure in several runs |
| F-203 | 2026-12-22 | One Gmail message with a lost answer stopped the whole mail move, with no way to go on | Full audit of `main` (M7) |
| F-202 | 2026-12-22 | Other people's files were copied without a word | Full audit of `main` (M4) |
| F-201 | 2026-12-22 | Copies lost their date, description and star, shortcuts were dropped, and nothing said what stays behind | Full audit of `main` (M3) |
| F-200 | 2026-12-22 | One failed file kept all the read access a copy had given open | Full audit of `main` (M6) |
| F-199 | 2026-12-22 | A copy that did not match its original had no way forward | Full audit of `main` (M2) |
| F-198 | 2026-12-22 | A speed policy or Google's "slow down" counted as a failed file | Full audit of `main` (M1) |
| F-189 | 2026-12-22 | The plan's Swytchcode limit was not shown anywhere, only a count in Settings and under a scan | Maintainer review |
| F-188 | 2026-12-22 | The agent's thinking was folded away while it worked and lost when the reply came | Maintainer review |
| F-187 | 2026-12-22 | A saved API key and a browser sign-in could both be on the device, and the app did not say which one counted | Maintainer, first run on the VM after PR 97 |
| F-186 | 2026-12-22 | Adding a Google account failed with one message for every reason, and Settings named the wrong sign-in | Maintainer, first run on the VM after PR 97 |
| F-185 | 2026-12-22 | The demo launcher closed without a word when the passphrase was left empty | Maintainer, first launch on the VM after PR 97 |
| F-184 | 2026-12-22 | SwytchDrive said an account was disconnected when it was not | Full audit of `main` (M8) |
| F-183 | 2026-12-22 | Cutting the end off the audit log, or deleting it, still showed as intact | Full audit of `main` (H7) |
| F-182 | 2026-12-22 | Most kinds of keys pasted into the chat were sent to the model and saved | Full audit of `main` (H4) |
| F-181 | 2026-12-22 | Gmail messages over about 75 KB failed to move | Full audit of `main` (H3) |
| F-180 | 2026-12-22 | Approve started whatever request was on disk, not the one on the card | Full audit of `main` (H2, M9) |
| F-179 | 2026-12-22 | Taking the read shares back after a copy could also remove access B had before the move | Full audit of `main` (H1, M1) |
| F-178 | 2026-12-22 | README and STATE were merged with conflict markers in them | Review of `main` after #83 |
| F-162 | 2026-12-22 | The VM ran the desktop image without checking its signature, because nothing installed cosign | Gap audit (OPS-3 follow-up) |
| F-161 | 2026-12-22 | A spec between two storage endpoints could be saved but not planned; the window sent people to a terminal | Gap AR-5, open since B5 |
| F-160 | 2026-12-22 | A saved storage endpoint could only be approved, tested or removed from a terminal | Gap UX-7 |
| F-159 | 2026-12-22 | When something failed there was no local record of it to send in a bug report | Gap BE-12, open since B4 |
| F-158 | 2026-12-22 | After a copy, B kept read access to every original in A for good | Maintainer decision during the gap audit |
| F-157 | 2026-12-22 | A copy cost two billed Swytchcode calls per file: one share and one copy | Gap audit after the monthly limit ran out |
| F-177 | 2026-12-22 | A scan or check that ended very quickly could show as still running | CI, `test` on PR 96 |
| F-176 | 2026-12-22 | The chat, the account form and the README still used "A" and "B", internal terms and pictures of the old window | Maintainer review |
| F-175 | 2026-12-22 | Accounts, rules, logs and settings were spread over ten screens with technical words | Maintainer review |
| F-174 | 2026-12-22 | Moving files took a five-step form plus five separate screens, each with its own words and choices | Maintainer review |
| F-173 | 2026-12-22 | First run asked everything on one page, and approving a move in the chat threw you out of the chat | Maintainer review |
| F-172 | 2026-12-22 | Twelve menu items, a top bar, step pills, a side chat and a status bar competed on every screen | Maintainer review |
| F-171 | 2026-12-22 | Sign-in on the VM asked for a link to be copied into a browser by hand | Maintainer report |
| F-170 | 2026-12-22 | Text copied on your own computer could not be pasted into the app on the VM | Maintainer report |
| F-156 | 2026-12-22 | The README logo was static and said nothing about what the app does | Maintainer request |
| F-155 | 2026-12-22 | A large notice and sample-data captions broke up the README | Maintainer review of #80 |
| F-154 | 2026-12-22 | The README showed the product in one clip at the top; the sections below it had nothing to look at | Maintainer review of #79 |
| F-153 | 2026-12-22 | The README said Azure Blob and Google Cloud Storage were not built, listed 15 agent tools instead of 18, and buried the product under detail | Maintainer review |
| F-152 | 2026-12-22 | The VM pulled the desktop image by a tag anyone with push access could move, and never checked who built it | Gap OPS-3 (build plan B10) |
| F-151 | 2026-12-22 | Any script in the window could reach the app's commands through the global Tauri object | Gap UX-9 (build plan B10) |
| F-150 | 2026-12-22 | Wide tables and the activity log scrolled but could not be reached or scrolled with the keyboard | axe in the desktop smoke (UX-8, B10) |
| F-149 | 2026-12-21 | A copy inside one bucket streamed every byte through this machine and the plan never said what a copy would move | Gap BE-11 (build plan B9) |
| F-148 | 2026-12-21 | Google Cloud Storage and Azure Blob were shown as "not yet" and could not be used at all | Gap BE-10 (build plan B9) |
| F-147 | 2026-12-21 | Rotation status includes the monthly counter | E2E on #73 with B8a |
| F-145 | 2026-12-21 | Cached scan replies need the current Private names setting | Integration of #72 with B8b |
| F-135 | 2026-12-21 | The agent's "copy everything" preview listed all of A on every call, and preflight with a folder could list it twice | Dry run call count |
| F-134 | 2026-12-21 | Nothing showed how many billed Swytchcode calls a run made, so the monthly limit ran out unseen | Swytchcode monthly limit used up before the real pilot |
| F-133 | 2026-12-21 | "Scan for changes" on the status panel only opened the Scan screen when a scan was already loaded | Dry run audit |
| F-132 | 2026-12-21 | Every scan listed all of A again, even one made a minute earlier, and each listing is billed | Swytchcode monthly limit used up before the real pilot |
| F-131 | 2026-12-21 | A scan of 10,000 files cost 56 billed Swytchcode calls, and every rescan the same again | Swytchcode monthly limit used up before the real pilot |
| F-146 | 2026-12-21 | Daily limit test blocked on a background terminal read | GNU timeout 9.12 |
| F-144 | 2026-12-21 | Vault format test flagged as a fixed nonce | CodeQL on #76 |
| F-143 | 2026-12-21 | The threat model still described v0.1 and left out the agent's tools, object storage, chats, Telegram and the VM browser view | Gap OPS-4 (build plan B8c) |
| F-142 | 2026-12-21 | Nothing tested a real agent's behaviour; an agent counted as supported once it could connect | Gap OPS-5 (build plan B8c) |
| F-141 | 2026-12-21 | A pull request could loosen the policy pack without any check noticing | Gap SE-5 (build plan B8c) |
| F-140 | 2026-12-21 | The Console status panel showed the word "null" when no next run was set | Screenshots for B8b |
| F-139 | 2026-12-21 | In a long chat the newest card (an Approve request) sat below the message box, out of sight | Screenshots for B8b |
| F-138 | 2026-12-21 | File and folder names always went to the agent's model provider, with no option and no plain notice | Gap SE-7 (build plan B8b) |
| F-137 | 2026-12-21 | The agent could call tools in a loop, and an approval card did not show size or what changed since the last plan | Gap SE-6 (build plan B8b) |
| F-136 | 2026-12-21 | The agent ran with the person's full rights and its tool server needed the passphrase and data folder | Gap SE-3 (build plan B8b) |
| F-130 | 2026-12-21 | Local state used one key forever, and a sealed row or file could be swapped for another without the decryption failing | Gap SE-2 (build plan B8a) |
| F-129 | 2026-12-21 | Telegram approvals and remote agent gateways negotiated only classical TLS key exchange | Gap SE-1 (build plan B8a) |
| F-128 | 2026-12-21 | CI test job failed on main because the runner's Microsoft apt source answered 403 | CI on main |
| F-127 | 2026-12-21 | A move paused at Google's daily copy limit stayed paused until someone came back and pressed Resume | Build plan B7a row |
| F-126 | 2026-12-21 | A spec could ask for delta runs, but Drive refused them, so keeping B in step meant copying everything again | Build plan B7b |
| F-125 | 2026-12-21 | A crash during a mail import could leave a whole email in the clear on disk | Build plan B7b |
| F-124 | 2026-12-21 | A spec could set one method for the whole move, though the Plan screen allowed one per folder | Build plan B7a |
| F-123 | 2026-12-21 | A spec with conflicts "skip" was refused for Drive, so moving a folder again copied everything again | Build plan B7a |
| F-122 | 2026-12-21 | A big copy ran into Google's 750 GB a day limit with no warning, and Google's refusals looked like ordinary rate limits | Build plan B7a |
| F-121 | 2026-12-21 | The Drive job rewrote its whole sealed file every 500 items | B7a budget test |
| F-120 | 2026-12-21 | Every item of a move recounted the whole plan for its progress event | B7a budget test |
| F-119 | 2026-12-21 | The Move screen showed no speed or time left, nothing said what it waited on, and a finished move went unnoticed | Gap register v2 |
| F-118 | 2026-12-21 | Errors were raw text with no code and no next step, worded differently by the CLI, the app and the agent | Gap register v2 |
| F-117 | 2026-12-21 | The e2e check that Drive IDs never reach the assistant failed when a random job id contained "f1" | e2e on B6b |
| F-116 | 2026-12-20 | The window could not write a spec, and Agentic showed nothing about what was set up or running | Gap register v2 |
| F-115 | 2026-12-20 | The container and desktop images stopped building after the spec schema arrived | CI on PR 61 |
| F-114 | 2026-12-20 | Switching between Agentic and Manual changed how a plan moves files | Building B6a |
| F-113 | 2026-12-20 | Storage keys could only come from environment variables, and a key typed into the chat went straight to the agent | Gap register v2 |
| F-112 | 2026-12-20 | A spec could be saved but nothing built a plan from it, and the agent could only pick a list of folders | Gap register v2 |
| F-111 | 2026-12-20 | The pilot script passed a move that left a file failed | e2e on PR 61 |
| F-110 | 2026-12-20 | Each screen, the agent and the CLI described a move in their own way, so nothing could say exactly what a person approved | Gap register v2 |
| F-109 | 2026-12-20 | A bug report had no safe way to say what version and state a device was in | Gap register v2 |
| F-108 | 2026-12-20 | Nothing could prove later what a move did, or that a report was not edited | Gap register v2 |
| F-107 | 2026-12-20 | A removed or edited audit line could not be noticed | Gap register v2 |
| F-106 | 2026-12-20 | Verify called Google Docs, Sheets and Slides checked although they have no checksum | Gap register v2 |
| F-93 | 2026-12-20 | Settings had no structure and the shell was cluttered with a palette button, badges and a fixed "Hermes" label | Operator review |
| F-105 | 2026-12-20 | The streamed-reply test failed now and then with "Connection reset by peer" | CI on PR 56 |
| F-103 | 2026-12-20 | The window polled for agent requests every 5 s, showed no agent health, and chat steps led nowhere | Gap register v2 |
| F-102 | 2026-12-20 | Only the window knew which agent and mode were picked | Gap register v2 |
| F-104 | 2026-12-20 | A background task's state file could be read empty while two writers saved it | CI on main |
| F-101 | 2026-12-20 | An Approve card or agent form from days ago still waited for a tap | Gap register v2 |
| F-100 | 2026-12-20 | The agent's Drive scan ran inside one chat request and timed it out on a big Drive | Dec 19 review |
| F-99 | 2026-12-20 | An answer typed into the agent's form while it was still replying was never sent | Dec 19 review |
| F-98 | 2026-12-20 | Any busy moment said "another SwytchDrive is running this move", even during a scan | Dec 19 review |
| F-97 | 2026-12-20 | A hung Swytchcode call could wait forever and hold the writer lock | Dec 19 review |
| F-92 | 2026-12-20 | Start fresh said "Not fully reset" for every connection and kept the old Hermes move card | Operator on the VM |
| F-91 | 2026-12-20 | CI took about 15 minutes per PR, then ran again on main | Operator |
| F-90 | 2026-12-19 | Demo viewer froze on Ctrl+Z and a LocalForward line broke the tunnel | Operator on the laptop |
| F-88 | 2026-12-19 | Whole app froze while the agent answered a chat | Operator on the VM |
| F-87 | 2026-12-19 | Drive names could hide or reverse text in the app | Audit review |
| F-86 | 2026-12-19 | Verify could write back a stale or replaced plan | Audit review |
| F-82 | 2026-12-19 | The agent's form picked answers for the person and asked accounts as plain emails | Operator review |
| F-85 | 2026-12-19 | The setup form could be used to ask for codes and passwords in other words | Red-team review |
| F-84 | 2026-12-19 | Hidden or direction-changing characters were allowed in agent text a person approves | Red-team review |
| F-83 | 2026-12-19 | Agent tool server stopped on one line of invalid UTF-8 | Red-team fuzzing |
| F-81 | 2026-12-19 | Replacing a differing pack did not run setup again | Desktop smoke |
| F-80 | 2026-12-19 | Setup asked for things nobody could act on there | Operator onboarding |
| F-79 | 2026-12-19 | "Manual" meant two different things | Backend review |
| F-78 | 2026-12-19 | The demo reopened Setup on every launch while signed in | Backend review |
| F-77 | 2026-12-19 | Setup stuck on "Project setup failed" after an upgrade | Operator onboarding |
| F-76 | 2026-12-19 | Hermes asked for ChatGPT again although it was signed in | Operator onboarding |
| F-75 | 2026-12-19 | Onboarding mixed setup, diagnostics and operator tools | Operator onboarding |
| F-74 | 2026-12-19 | A new session kept the last person's Google accounts | Operator on the VM |
| F-73 | 2026-12-19 | Demo started inside SSH showed no window | Operator on the VM |
| F-72 | 2026-12-16 | Object copy progress rewritten whole after every object | Design review |
| F-71 | 2026-12-16 | CI image pulls refused by Docker Hub | CI |
| F-70 | 2026-12-16 | Approval test failed about once in four runs | Repeated local runs |
| F-69 | 2026-12-16 | Model usage limit shown as an answer | Hermes on ChatGPT |
| F-68 | 2026-12-16 | Full scan from a model reply | Local audit |
| F-67 | 2026-12-16 | Installer consent and output | Local audit |
| F-66 | 2026-12-16 | Pinned Hermes model | Local audit |
| F-65 | 2026-12-16 | Blocking setup and orphan gateway | Local audit |
| F-64 | 2026-12-16 | Chat scope and browser onboarding | Desktop review |
| F-63 | 2026-12-16 | Retry Hermes sign-in | Cancelled device flow |
| F-62 | 2026-12-16 | Scan binding and incomplete jobs | Recovery review |
| F-61 | 2026-12-16 | Gateway credentials and scope | Desktop boundary review |
| F-60 | 2026-12-16 | Rule impact and approval scope | Simulator review |
| F-59 | 2026-12-16 | Duplicate folder labels | Large inventory regression |
| F-58 | 2026-12-16 | Setup policy preservation | Phase 1 review |
| F-57 | 2026-12-16 | Drive preset conflict handling | Chromium regression |
| F-56 | 2026-12-16 | Desktop and viewer geometry | TigerVNC loopback |
| F-55 | 2026-12-16 | Inventory planning overhead | Scan review |
| F-54 | 2026-12-16 | Capacity overflow | Seeded planner test |
| F-53 | 2026-12-16 | Duplicate CI and agent test drift | PR 13 timings and test review |
| F-52 | 2026-12-16 | Synthetic gateway URL | PR 13 secret checks |
| F-51 | 2026-12-16 | Assistant disclosure | Pre-push review |
| F-50 | 2026-12-16 | Dataset interpreter selection | Pre-push review |
| F-49 | 2026-12-16 | Repeated inventory traversal | Nested count test |
| F-48 | 2026-12-16 | Assistant metadata and malformed responses | Agent parser tests |
| F-47 | 2026-12-16 | Rule persistence and plan scope | Studio tests |
| F-46 | 2026-12-15 | Inventory scope and stale methods | Desktop selection regression |
| F-45 | 2026-12-15 | Drive write preflight | Catalog and drift tests |
| F-44 | 2026-12-15 | Policy body fields and list isolation | CLI 2.28.3 validation |
| F-43 | 2026-12-15 | Assistant CLI discovery and install | Local setup review |
| F-42 | 2026-12-15 | Local assistant setup | Provider switch and idle checks |
| F-41 | 2026-12-15 | Hosted OAuth session retest | Chromium and Firefox |
| F-40 | 2026-12-15 | Explicit desktop manual sign-in | Native first-use refusal and handoff tests |
| F-39 | 2026-12-14 | Device login and mailbox dispatch | Stream and redaction regression |
| F-38 | 2026-12-14 | Drive authorization response validation | Native response metadata and parser tests |
| F-37 | 2026-12-14 | Drive single-use browser handoff | Native review and opener regression |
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



### F-230 · Recovery drill

`tests/e2e.sh` now moves the data folder of a half-done move to another place, as a new computer would have it. The move goes on where it stopped and copies nothing twice. A wrong passphrase opens nothing and changes nothing. [DATA-MODEL.md](DATA-MODEL.md#9-back-up-and-restore) says what to back up and what a lost passphrase or keychain means.

**Not covered:** a computer with a keychain keeps the data key there, so the folder alone is not a backup of it.

### F-229 · Updates from inside the app

Settings has "Check for updates". It asks GitHub only when pressed, lists the changes and installs after "Install and restart". The download is checked before a running move is paused; the Drive move that was running goes on after the restart, and with Telegram approval on it asks there again. The file must be signed with the maintainer's key for exactly the announced version. Tested with a key made for the test and a local server: a changed file and an older release announced as newer are refused.

**Not covered:** the button appears only after the maintainer adds the key ([RELEASE.md](RELEASE.md#5-updates-from-inside-the-app)). A Gmail move is paused and is resumed by hand. New dependency: `tauri-plugin-updater` (Apache-2.0 or MIT).

### F-227, F-228 · Gmail history and the app log, per account

**F-227.** A Gmail move that began goes to the history of its Swytchcode account when a new one is planned, on Start fresh and when the account changes. Activity lists it as "Gmail" with its search and can resume it. The history holds message ids and results, never subjects or text.

**F-228.** Each log line carries the first eight characters of the account's hash. `swytchdrive logs` and the diagnostics leave out the lines of other accounts; `logs` says how many, and `--all` shows them. Lines from before name no account and are shown.

**Not covered:** the log file itself is one file for the computer account, so whoever can read it sees every line.

### F-217 to F-226 · Low findings of the full audit

**F-217, state files.** Every state file is written beside the old one and renamed into place, for this computer account only (`files.rs`). The migration spec, the agent's requests and form, and the last started plan are now sealed like the rest: `spec.sdv`, `agent-request.sdv`, `policy-request.sdv`, `agent-ask.sdv`, `last-started-plan.sdv`. A spec from before is read once and sealed; the others are removed and asked for again. Endpoint files stay readable text so a person can edit them; they never hold a key. A new data key now also covers `people.sdv` and `pair-results.sdv`.

**F-218, arguments.** The body of a call goes to `swy` in a private temp file that is removed after the call, not only when it is large.

**F-219, time limits.** `swy` runs in a process group of its own and the whole group is ended. The version check has the same 20-second limit everywhere.

**F-220, look-alike letters.** Cyrillic, Greek, full-width, mathematical and accented letters count as the Latin letters they look like, in every text of the agent's form.

**F-221, the agent's lines.** A line is cut at 4 MB. Stop takes effect within a tenth of a second; the connection itself closes at the agent's next line.

**F-222, first key.** One process makes the data key; the other waits for it and reads it.

**F-223, broken answers.** They are errors now. A retry finds what Google made by its private tag, as after a lost reply.

**F-224, typing keys.** The CLI doesn't show them. From a pipe it reads the first line, as before.

**F-225, installers and releases.** OpenClaw is installed at a fixed version. Hermes comes from the release the desktop image uses, and its installer runs only if its SHA-256 is the reviewed one. A tagged release restores no build cache.

**F-226.** Review ids have 64 bits. The VNC password uses 56 letters and digits instead of 16; the protocol reads only 8 characters. A background scan keeps its lock until it is saved.

**Not covered:** `swy` keeps its own record of calls on the computer. [THREAT-MODEL.md](THREAT-MODEL.md) says what is in it.

### F-248 · Daytona v0 sandboxes move with one plan and one approval

- **Symptom.** Daytona's dashboard imports archived sandboxes one by one. Secret names are shown once, and volumes, proxies and timers are left behind.
- **Fix.** `swytchdrive daytona` plans all of them, says what will be missing, imports after one approval, compares each copy with v0 and signs a report. Its own rule pack blocks forced imports, sandboxes outside the plan and stopping other sandboxes.
- **Regression check.** `daytona::tests`, `crates/core/tests/daytona_swy.rs` with the real `swy`, and the Daytona block in `tests/e2e.sh`.
- **Lesson.** v0's `/sandbox/{id}/secrets` answers with the decrypted values, so it is never called. An answer that comes only once is saved before the next step.

### F-246 · The keychain no longer brings zbus into the lockfiles

- **Symptom.** `rustsec` and `osv` failed on every branch, with no dependency change of ours.
- **Cause.** Two unrelated things. `field-offset` 0.3.6 (used by the GTK crates) was withdrawn from crates.io. RUSTSEC-2026-0724 was published for `zbus` 4.4.0. The `keyring` 3 crate lists zbus as an option we never turned on. It was not in any build, but Cargo writes unused options into the lockfile, and the scanner reads the lockfile.
- **Fix.** `field-offset` is 0.3.8. `vault.rs` uses `keyring-core` with one store per system (Secret Service over libdbus, Windows Credential Manager, macOS Keychain) instead of `keyring`. These are the successors by the same authors. zbus and about 45 other crates left `Cargo.lock`. The three accepted "unmaintained" notices for zbus's helper crates are gone from `osv-scanner.toml`.
- **Saved secrets.** The entries keep their names, so nobody has to sign in or enter a passphrase again: on Linux the attributes `service`, `username` and `target=default`, on Windows the target name `<name>.swytchdrive`, on macOS service and account.
- **Regression check.** `tests/keychain.sh` starts a private GNOME Keyring, saves an entry the way `keyring` 3 did, then reads, changes and deletes it with our code and checks a new entry from outside. It runs in CI. By hand, the real `keyring` 3.6.3 wrote an entry that the new code opened, and read one the new code wrote. Not checked: KWallet, a real Windows or macOS keychain (names compared in the source, and the call compiles for both).
- **Lesson.** An unused option of a dependency still counts in the lockfile. Prefer small crates that carry only what is built.

### F-245 · A timeout looked like a used-up limit

- **Symptom.** When the agent did not answer in time, the chat showed the usage limit hint.
- **Cause.** The app adds the code and the fix to the error. The fix of E-402 has the words "usage limit", and the chat looked for them in the whole text.
- **Fix.** The window looks for words only in the original text (`reason` in `problem.js`). The catalogue does the same: a message that already ends with its code is not looked up again.
- **Regression check.** Desktop smoke test, block F-245; `errors::tests::explaining_twice_never_adds_a_second_code`.
- **Lesson.** Text added for people must not be read back by code.

### F-244 · Errors show a title, a fix and a code

- **Symptom.** A message in the window began with the original error, often technical English from a provider, and the code came last. A stopped Drive or Gmail move and the messages about sign-in had no code at all. Storage and keychain errors were not in the catalogue. Codes were listed only in the CLI.
- **Cause.** F-118 added the code as a second line to the text and left every screen to print it. Two events and all short messages of the commands went around that step.
- **Fix.** `problem.js` draws every error: title, fix, code, and the original text behind Details with a Copy button. All commands and events pass through the catalogue. It has 24 more codes: 57 with E-900, which a raw error gets in the window when nobody has catalogued it. A message that is already a plain sentence stays as it is. Settings, This computer, Error codes lists them all with a search.
- **Regression check.** `errors::tests` (a real message for the new groups, the table in ERRORS.md is the same as the catalogue), desktop smoke test block F-244 with axe, `tests/e2e.sh`.
- **Lesson.** Decide once how an error looks. Many places that each print a string will each print it differently.

### F-243 · Only a circle for the usage

- **Fix.** The indicator is a circle that fills up. Its number is in the tooltip and its accessible name. The card also says what this computer's calls were for, from the call log.
- **Regression check.** `usage::tests::calls_are_counted_by_what_they_were_for_this_month` and `tests/desktop_smoke.py`.

### F-242 · The agent's model and thinking are settings

- **Cause.** SwytchDrive writes Hermes' settings again at every start, and never wrote a thinking level. Hermes then uses medium.
- **Fix.** Settings, under Agent, has the model and the thinking level. Both are kept in `settings.json` and written at each start. The level is high unless changed. A model name is checked before it goes into the file, and a choice adds no tools.
- **Not covered.** Which models a ChatGPT plan offers. The person sees that only when the agent answers or refuses.
- **Regression check.** `settings::tests::model_and_thinking_are_kept_and_checked`, the profile test in `assistant_setup.rs`, `tests/desktop_smoke.py`.
- **Lesson.** A file we write for another program must hold every setting that matters, or its default wins without a word.

### F-241 · The app knows the next question

- **Cause.** The agent's instructions spoke of one Drive move and listed tool names. Asking for the kind of move was a remark on one tool, and nothing looked at a scan as a whole.
- **Fix.** `next_step` works out in the app what a move still needs and answers with one form, tool or sentence. `study_source` counts what is in the scan. The instructions say how to work, when to ask and when to decide. The chat sends up to 60 messages, within 60,000 characters, instead of 20 of 4,000.
- **Safety.** Both tools only read. Private names holds for both. An account form takes a known service and no other option.
- **Regression check.** `mcp::guide::tests`, `agent::tests::the_agent_is_told_only_about_tools_it_has`, `tests/e2e.sh`, `tests/agent_redteam.py`, `tests/desktop_smoke.py`.
- **Lesson.** Put the order of the questions in the app, not in the prompt. Then it holds for any model.

### F-240 · The second image build uses another registry

- **Symptom.** `desktop (amd64)` failed with "429 Too Many Requests, Data limit exceeded" from `public.ecr.aws`, and again on a re-run 30 minutes later. On `main` this leaves the VM without an image.
- **Cause.** The second build of F-232 waited a few minutes for the same registry. The limit can last longer.
- **Fix.** The second build takes the same base images from `mirror.gcr.io`, Google's copy of the Docker Official Images. A real build error still fails both times.
- **Regression check.** On 24 December 2026 all four base images had the same digest on the mirror and on Docker Hub. A two-stage build with this override took both stages from the mirror (local Docker).
- **Lesson.** Waiting is no fallback. A second source is.

### F-239 · What the window shows during a storage move

- **Trigger.** A storage move planned in chat, started on Plan.
- **Cause.** The count of Swytchcode calls was read again on the events of a Drive and a Gmail move, not of a storage copy. The link to Plan was left out for `plan_from_spec`, and it always opened the saved Drive plan.
- **Fix.** `usage.js` listens to the storage events too. "Open the plan" is under the agent's `plan_from_spec` step and opens the move the agent saved, also when the window had another one chosen.
- **Regression check.** `tests/desktop_smoke.py`: the storage events have both listeners, and the link shows the agent's folders.
- **Lesson.** A new kind of move needs a look at every screen that listens to the old ones.

### F-238 · swy's refusal is read from where swy prints it

- **Trigger.** `objects copy` to a destination that is not allowed, with the real `swy` 2.28.5.
- **Cause.** For a refused call `swy` prints nothing on stdout. Its JSON is one line on stderr, between log lines. The message was the raw log, cut off. The wait time of a speed policy (F-198) was looked for on stdout only, so it was never found.
- **Fix.** `swy.rs` finds that line in both places: a block names the policy and its message, and a speed policy is waited out.
- **Regression check.** `swy::tests::a_refusal_is_read_from_the_line_swy_prints_it_on`, and `crates/core/tests/objects_swy.rs` with the real `swy`.
- **Not covered.** A real speed limit reached with the real `swy`.
- **Lesson.** The fake `swy` answers on stdout. A fake has to use the same stream as the real thing.

### F-237 · Policies are asked before the agent saves a storage move

- **Trigger.** In chat: copy the same folder to a second bucket that nobody had allowed.
- **Symptom.** The agent saved the move and planned it. Only the copy itself would have been blocked. The new spec had also replaced the one the person was about to approve.
- **Cause.** The installed policies were asked only when a batch started.
- **Fix.** `draft_spec` asks them first with `swy exec --explain`, which sends nothing and is not billed. A destination that is not on the list is refused by `so-approved-destinations`, the refusal goes in the audit log, and the earlier spec stays. The check before every batch is unchanged.
- **Regression check.** `crates/core/tests/objects_swy.rs` with the real `swy`: refused before the destination is allowed, accepted after, refused again under the same name with other settings.
- **Lesson.** Ask the policy when a step is planned, not only when it runs.

### F-236 · ureq 3 for Telegram and the agent gateway

- **Trigger.** Dependabot's update from ureq 2.12 to 3.6 failed clippy, the tests and every build.
- **Cause.** ureq 3 has a new API. It also reads `HTTP_PROXY` and `ALL_PROXY` by default, which ureq 2 did not. On a computer with a system proxy, calls to the gateway on 127.0.0.1 would go to the proxy with the agent's key.
- **Fix.** `tls.rs`, `agent.rs` and `approve.rs` use the new API with the same time limits, no redirects for the agent and the post-quantum TLS setup. The proxy is switched off in `tls::agent`. ureq 3 has a per-read timeout now, the reason F-129 stayed on 2. `webpki-roots` is no longer a direct dependency.
- **Regression check.** `agent::tests`: a proxy in the environment is not used, 401, 403 and 429 keep their own messages, a redirect is not followed, a slow answer and a silent stream read as timed out. The TLS test against a server that accepts only X25519MLKEM768. `tests/e2e.sh` asks for approval through the fake Telegram.
- **Not covered.** The real Telegram API and a real agent's gateway.
- **Lesson.** Read what a new major version does by default, not only what stops compiling.

### F-235 · The agent opens the account form

- **Trigger.** Asked to start, the agent answered "connect both in SwytchDrive" and stopped.
- **Cause.** `list_setups` and `ask_person` were missing from the tools its instructions name, and `status` said nothing about what to do when an account is missing.
- **Fix.** The instructions name both tools and say when to open the form. `status` returns `next` with the fields to ask for.
- **Regression check.** `tests/e2e.sh` reads `next` with no account connected. A real agent has not been watched doing it.

### F-234 · A workspace belongs to one Swytchcode account

- **Trigger.** On the VM: set up with an API key, later signed in with the browser as another account. "Add" and "Set up" both failed with "Check in Settings that you are signed in", while Settings showed the account and the workspace.
- **Cause.** swy keeps the workspace's name and id in the project folder and uses the id without asking whose it is. The server answered 403 "you do not have access to this workspace". Settings showed the name from the same file. Nothing in the app compared it with the account, or could make a workspace.
- **Fix.** `workspaces.rs` is the only place that chooses. It reads the account's own list and takes the account's earlier choice, else the name the project has, else `swytchdrive`. An account with none gets one; with several unknown ones the person picks or names a new one. It runs at setup, after a sign-in and before every Google sign-in, for the CLI and the agent too. The choice is kept per account, sealed. A list that can't be read changes nothing. An unknown failure points to the app log (E-115) in place of a guess.
- **Regression check.** `workspaces` tests with the words of swy 2.28.5; `tests/e2e.sh` changes the account under the project: none, several, a typo, and back; the desktop smoke test covers the three places that ask.
- **Not covered.** Two API keys of different accounts whose workspaces have the same name still share one history (F-190), because swy does not say whose a key is.

### F-233 · Account names in full in terminal output
- **Symptom.** CodeQL reported "cleartext logging" for the CLI: errors after a wrong Google sign-in, the Azure storage account in a plan, and the spec's summary line.
- **Cause.** The app log leaves addresses out (F-159), but the CLI printed them in full. A terminal is not a log, yet CI and `> file` make it one. No password or key was printed.
- **Fix.** The CLI shortens addresses in errors, status, plans and results (`da…e@site.com`). A storage plan names the saved endpoint and the container, not the storage account. Full addresses stay where the person decides (the start question, approvals) and in lists they ask for (`pairs`, `share-again`).
- **Storage sizes.** The query also flagged lines that print only sizes, because sizes and address came out of one object (alerts 32 and 33). `drive::About` now gives the account and its `Storage` separately from the same call, so a size never passes through the object with the address.
- **Not changed.** The window shows full addresses.
- **Regression check.** `redact::tests::addresses_are_shortened_wherever_they_stand_in_a_text`, `tests/e2e.sh` "wrong email". CodeQL 2.27.7 run locally: 14 findings of this kind before, none after.

### F-232 · One refused download failed an image build
- **Symptom.** Image jobs stopped at "Build" after a few seconds with "429 Too Many Requests, Rate exceeded" from `public.ecr.aws`. The same on `main` would leave it without an image.
- **Cause.** The registry limits downloads per address when nobody is signed in, and GitHub's machines share addresses. Many image jobs at the same time made it likely.
- **Fix.** Both image jobs use `.github/actions/build-image`. If the first build fails, it waits until the registry answers for each base image and builds once more. A real build error fails both times, so the job still fails.
- **Regression check.** The image jobs of the pull request run the new action. A refusal can't be caused on request, so the second try has not been seen working.

### F-231 · One refused upload left main without an image
- **Symptom.** The `container` run on `main` failed at "Push arch image" with "unknown blob", after the build and the scan had passed. `publish` was skipped, so the VM had no image to load.
- **Cause.** The error comes from GitHub's registry during the push. Many other projects reported the same error on 22 December 2026, so it is not something in this repository. The first time, a second run of the same commit went through. The next time it failed again.
- **Fix.** The push is tried up to five times over about four minutes. Each new try sends only the layers that are missing. If all five fail, the job still fails.
- **Regression check.** None possible on a pull request, because images are pushed only from `main`. The loop was run with a scripted `docker`.

### F-190 · History did not say whose it was
- **Symptom.** After Start fresh, the old move, files and requests were still on screen, with no date headings and no account.
- **Cause.** The data folder held one move and one audit log for whoever used the computer. Audit lines said only A or B. Start fresh kept both on purpose, and its text did not say so.
- **Fix.** `history` keeps past moves per account, with the hash that chats already use. A new plan or Start fresh puts a move that began into history. New audit lines carry the account. When another account signs in, the open move, scan and spec are put away first. Activity shows the account in use, by day, and counts the requests it leaves out. The integrity check still covers the whole log.
- **Not covered.** This sorts records. It does not protect them from someone with the same computer account and keychain. A key has no known owner, so its history goes by workspace: the same person sees two histories if they switch between a key and the browser. Gmail moves and the app log are not split.
- **Regression check.** `history::tests::each_account_sees_its_own_past_moves`, `tests/e2e.sh` "reset keeps the move in history", desktop smoke "history".
- **Lesson.** Store the owner with a record when it is written. It can't be added later.
### F-212 · Copies could not be shared again

**Fix:** Plan can give people the same access to the copies that they have to the originals. One listing of the source says who can open what. Nobody is picked beforehand, and Google mails nobody unless the person asks. A folder is shared as a whole only when everything in it was open to that person; otherwise each file is shared by itself, so nobody sees more than before. Access is given after the copies are made. What Google refuses is listed with the reason and can be tried again (Verify, or `swytchdrive share-again`). The choice is part of the spec (`share`). The agent can't set it.

**Rules:** the policy pack changed. The destination may share only its own copies of this plan, only with addresses in `lists/share_people.txt`, which is empty except while access is given. The source still shares with nobody but the destination. Public links and whole domains stay blocked. An installed project needs the new pack once (Settings, or `swytchdrive setup --replace-pack`).

**Not covered:** comments. The Swytchcode methods SwytchDrive uses can't copy them. Roles are set by the app and not checked by a rule, because the real catalog's `role` field has not been seen yet.

### F-213 · Many accounts had to be tracked by hand

**Fix:** Saved pairs can be added from a CSV file (`from,to` and, if wanted, a name). Wrong lines are named with the reason, and adding the corrected file again doubles nothing. The list shows items and status for each account, and one button goes on with the first account that is not verified. Accounts run one after another. Each keeps its own sign-in, scan, plan and start. The command line has the same list: `swytchdrive pairs --add team.csv`.

**Data:** a pair's last result (state, item count, size) is kept in `pair-results.sdv`, encrypted like the pairs, because the next account's plan replaces the job.

**Also:** folders, people and options of one account's saved spec are no longer offered after signing in to another account.

**Not covered:** two accounts at the same time. The app holds one signed-in pair.

### F-214 · Shared drives were left out

**Cause:** Google lists files of shared drives only for calls that ask for them, and answers "not found" to any other call about such a file.

**Fix:** Scan has a choice, off at first: look in shared drives too. Each one then stands at the top like a folder. Nobody owns those files, so they are always copied into the destination's My Drive, also in a plan that transfers ownership. If the destination is a member of the shared drive, nothing is shared. If not, a file it can't open is shared by itself and closed again after the copy. Where the drive forbids sharing, the failed files say so: add the destination as Viewer, then retry. A list that Google cut short ("incomplete search") is refused.

**Calls:** the extra parameters go only with calls about shared drives. An account without them sends the same calls as before.

**Rules:** the pack gains one read, `drive.drive.list`, for the names. The id follows the catalog's pattern and is not confirmed: without it the drives are numbered, and `drives_list` in `methods.toml` can correct it.

**Not covered:** a shared drive as the destination, and giving people the same access to copies of shared-drive files.

### F-215 · A cut list and billed status checks

**Fix:** `list_folder` gives 200 rows at a time with the total and where to go on. `status` asks Google about the accounts at most every 5 minutes, and at once after one is connected or disconnected. A long wait with the agent looking every few seconds now costs 2 calls in 5 minutes instead of 2 for each look.

### F-216 · Pages opened the whole file again

**Fix:** the app keeps what it already opened in memory. Activity decrypts only the calls added since the last page, a move page only the items that changed, and the chat list only the chats that changed. A file that was replaced, or written again after a key change, is noticed and read from the start. Nothing readable is written to disk.

**Measured** (debug build, this repository's tests): the next page of a log of 100,000 calls takes 0.4 ms instead of 15 s, and of a plan of 20,000 items 39 ms instead of 3.1 s. The first page after a start still reads everything.

### F-211 · No last steps after a move

**Fix:** Verify ends with the last steps: copy what changed since, take back access, clean up the originals. "Look for changes" scans again and plans only new and changed files against the finished run, also for a move that runs once. The new plan needs its own yes.

### F-210 · What a copy leaves behind

**Fix:** Plan has one table: files of other people, shared files, comments and older versions, shortcuts, and Google files without a checksum, each with its count, what happens and the choice there is.

### F-209 · No test before the full move

**Fix:** the start dialog offers to try 20 files first (`swytchdrive move --first N` on the command line). They are of different types and sizes, none over 1 GB, and go into their real folders. Each is checked and listed, then the full move starts from there and does not copy them again. A test leaves no read access open, and the plan can still be replaced after it. Changed owners are not tested.

### F-208 · No filter by date, type or size

**Fix:** Scan has Filters with a live count from the scan in hand. They are part of the spec (`scope.filter`), so the chat and the command line leave out the same files. Folders with nothing left in them are not made. A file Google gives no date for is never dropped by a date.

### F-207 · No hours, no speed limit

**Problem:** a move ran from the click until the end. The wait after Google's daily limit lived only in the open window, and "Repeat" sounded as if later runs start alone.
**Fix:** Plan › Options › When and how fast sets a start time, hours of the day, all day at weekends and, for storage copies, a speed limit shared by all parallel copies. The window keeps the time (`hours.js`): it starts the exact plan the person started, pauses it when the hours end and goes on in the next ones, also after a restart. A plan that changed is refused. Starting by hand outside the hours counts as a yes for now. Copy workers hand each result over before they take the next object, so a pause no longer runs on while the plan file catches up. A repeating move only says that it is time to look for changes; its new plan needs its own yes.
**Limit:** nothing runs while the computer sleeps or the window is closed.

### F-206 · Storage copies could not start from the window
- **Trigger.** Audit M13.
- **Cause.** The window built the plan and then showed a command to paste. One plan took one folder and could not leave any out.
- **Fix.** Plan starts the copy with the hash that was shown. Move shows progress, pauses, resumes and retries, and Verify checks every copy. Several folders and folders to leave out fit in one plan. Each batch still asks Swytchcode first. The agent can plan a storage copy, not start one.
- **Not carried over.** Tags, access lists, older versions and object locks. Plan says so.
- **Regression check.** A core test runs plan, copy, verify and a changed copy on two local folders; `tests/e2e.sh` plans two folders; the desktop smoke test runs the screens.

### F-205 · An approval followed the name, not the place
- **Trigger.** Audit M12.
- **Cause.** The approved list held endpoint names. Changing the file behind a name sent copies somewhere else under the old approval.
- **Fix.** The list holds the name and a hash of all settings, and every batch sends the same value to the policy. After a change the app asks again. Approvals given before this fix must be given once more.
- **Regression check.** Unit tests, and the policy pack with the real `swy`: the bare name and the same name with other settings are blocked.

### F-204 · The note about a waiting answer vanished
- **Trigger.** The desktop smoke test failed once and passed on the next run.
- **Cause.** Two places wrote the chat's status line. The seconds counter wrote it without the note.
- **Fix.** One function writes the line. The test looks again after the counter has run.
- **Lesson.** A test that fails now and then may have found a real race.

### F-203 · One lost answer stopped a whole Gmail move
- **Trigger.** Audit M7.
- **Cause.** When the connection breaks during an import, the message may or may not have arrived. Sending again could make a duplicate, so the move stopped, and every restart stopped at the same message.
- **Fix.** That message is put aside and the rest goes on. The Gmail screen and `mail settle` then ask: it is there, it is not there (send again), or skip.
- **Regression check.** `tests/migration_gaps.py` (mail): one lost answer, the others arrive, each of the three answers does what it says.

### F-202 · Other people's files were copied without a word
- **Trigger.** Audit M4.
- **Cause.** A folder can hold files that someone else owns and shared. The plan counted them like your own.
- **Fix.** Plan says how many belong to other people and can leave them out. The spec has `scope.owned_only`, the command line `plan --owned-only`.

### F-201 · What a copy keeps, and what it does not
- **Trigger.** Audit M3.
- **Cause.** Google gives a copy a new date and drops the description and the star. Shortcuts were skipped. Comments, older versions and sharing are not copied, and no screen said so.
- **Fix.** Copies get the original's modified date, description and star. Shortcuts are made again and point to the copy of their target. A shortcut to something outside the move stays behind with a reason. Plan and the start dialog name what is not copied.
- **Not verified live.** Google accepting these fields through Swytchcode.

### F-200 · One failed file kept all the read access open
- **Trigger.** Audit M6.
- **Cause.** The access was taken back only when every file had finished.
- **Fix.** Each share goes as soon as nothing below it still needs it. **Remove access** on Move, and `remove-access`, take the rest back at once. A later run shares again what it needs.

### F-199 · A copy that did not match had no way forward
- **Trigger.** Audit M2.
- **Cause.** Verify reported a difference and left the file as "copied", so no run touched it again.
- **Fix.** It is now its own state. **Copy again** (`copy-again`) makes a new copy and checks that one. The first copy stays in the destination for the person to remove, because the app never deletes there.

### F-198 · A speed policy counted as a failed file
- **Trigger.** Audit M1.
- **Cause.** `swy` answers a full rate policy with the seconds to wait. The app read it as a block. Google's "slow down" was tried again only a few times.
- **Fix.** Drive and Gmail calls wait as long as they are told, up to two minutes at a time and six tries. A real block is still final, and both are in the log.
- **Regression check.** A unit test with the answer of `swy` 2.28.5, and a move where every fifth call is told to wait.

### F-197 · Published texts were behind the policy packs
- **Trigger.** Audit, low findings.
- **Cause.** The README listed 12 Drive policies of 13 and said every `DELETE` is blocked, while the read shares a copy gave B can be taken back. The agent was told that Google Cloud Storage and Azure Blob are missing.
- **Fix.** The texts match. `tests/docs_match.py` compares the README's counts and table with the packs, and what the agent is told with the storage kinds the app has.

### F-196 · A failed upload to the registry failed the whole image run
- **Trigger.** "unknown blob" at the image push, twice on `main`.
- **Cause.** The registry sometimes loses a layer during an upload. The job gave up after one try.
- **Fix.** The push is tried three times. A new push sends the missing layer again.

### F-195 · The image shipped a picture library with a known hole that no scanner reported
- **Trigger.** Audit M17: Pillow 13.0.0, CVE-2026-137940, no fixed version.
- **Cause.** The scanners read `Cargo.lock`, the packages of the finished image and GitHub's list, and none of them reported it.
- **Fix.** Pillow is out of the image. Hermes uses it only to resize pictures, which this app never sends. OSV now reads the image's Python list on every pull request and every night.
- **Regression check.** OSV fails on the old list (GHSA-rr9w-vmjp-9cg9) and passes on the new one. Hermes 0.21.5 starts and answers without Pillow.

### F-194 · A changed download could bring its own checksum, and two CI checks could not fail
- **Trigger.** Audit M14, M15, M16.
- **Cause.** `fetch-swy.mjs` read the expected hash from the registry it downloaded from; rustup's came from beside the file. The "nothing runs as root" check used a negated command, whose result the shell ignores. The object storage policy test skipped itself in the main job, because its setting was on a later step.
- **Fix.** The hashes of all four `swy` packages and of rustup are in the repository. The root check is an `if` that exits. The setting covers the whole job, and in CI a skipped test fails.
- **Regression check.** One changed character in a hash stops the download. The policy test fails in CI mode without the setting and passes with it.
- **Lesson.** Break a check once on purpose. One that has never been red proves nothing.

### F-193 · The VM kept the passphrase in the container's settings, in every old container
- **Trigger.** Audit M18.
- **Cause.** `vm-setup.sh` passed the passphrase as an environment variable. Container settings are saved to disk and shown by `podman inspect`, and each update kept one more old container with its image.
- **Fix.** The passphrase goes in as a Podman secret: a file only the app's user can read, named by `SWYTCHDRIVE_PASSPHRASE_FILE`. Podman copies it into the container, so the store entry is removed after the start. An update keeps one previous container for `--rollback` and removes the numbered older ones and their images. An image from before this change says it reads no file (no label), and gets the variable.
- **Regression check.** `tests/vm_update.sh` (fake Podman): the run command holds no passphrase, the store entry goes, only numbered leftovers are removed, an older image still starts. `vault::tests::the_passphrase_can_come_from_a_file`.
- **Limits.** The first update to this version keeps the last old container for `--rollback`, and its settings hold the passphrase. The next update removes it.

### F-192 · On the VM the agent ran with the app's rights
- **Trigger.** Audit H6.
- **Cause.** bubblewrap can't start in the image: the container has no capabilities and no user namespaces. Hermes ran as the same user, so it could open `/data` and read the passphrase in the app's environment.
- **Fix.** The app limits Hermes with Landlock (`jail.rs`), which a process applies to itself without any rights. Hermes opens the system's programs, its own profile and the tool socket. The image's session bus can't start programs and has an address the sandbox refuses, and the display needs a cookie from the volume.
- **Regression check.** `crates/cli/tests/agent_sandbox.rs` with Landlock alone. The image job runs `swytchdrive sandbox` in the finished image.
- **Lesson.** Same user does not have to mean same access. Test the sandbox in the image that ships, not only on the build machine.

### F-191 · The agent's sandbox left the home folder open
- **Trigger.** Audit H5, reproduced: from inside, AWS keys and browser cookies could be read and `.bashrc` changed, and the check still said "sandboxed".
- **Cause.** The sandbox started from the whole disk, writable, and hid a list of folders. Whatever the list missed was open. The check only looked for one file in the data folder.
- **Fix.** It starts from nothing. bubblewrap adds the system's programs read-only, an empty home and `/tmp`, the agent's program files, its own profile and the tool socket; Landlock limits it again inside. With the person's own Hermes sign-in, only that sign-in stays in `~/.hermes`, because Hermes renews it there. Sign-in opens a browser and can't run inside, so it starts from a new folder each time, never from the profile the agent can write. A probe in the same box tries to read planted files, write to the real home, read the app's environment and reach the session bus, and "sandboxed" needs all of it to fail.
- **Regression check.** `crates/cli/tests/agent_sandbox.rs` runs the real thing: both layers, one layer, a shared sign-in, and a reachable session bus that must not count as sandboxed. Hermes 0.21.5 was started in both, connected to the tools and reached the model's server.
- **Limits.** Ubuntu 24.04 forbids what bubblewrap needs unless its AppArmor profile is installed. Landlock then works alone, and Settings says the agent can still reach the desktop session.
- **Lesson.** List what is allowed, not what is hidden, and let the check try to break out.

### F-189 · The Swytchcode limit was not shown where calls are spent
- **Trigger.** The maintainer asked for a small usage indicator on every screen where it matters, without repeating it.
- **Cause.** SwytchDrive only counted its own calls. It did not know the plan's limit, so it could not say how much was left.
- **Fix.** `usage::meter` reads what `swy` itself keeps in `~/.swytchcode/cache/<server>/plan_check.json`: the plan, its monthly limit and the account's count. Calls made here since that check are added. One indicator (`usage.js`) sits next to the message box in the chat, in the title row of each move step and on Every call. A click shows the details. It turns yellow at 80% and red at the limit. Plan warns when a move has more items than there are calls left. Reading it makes no call and starts no process.
- **Regression check.** `usage::tests::the_meter_adds_this_computers_calls_to_the_accounts_count`; desktop smoke (one per screen, words and percent, warning, details, no read for every file).
- **Limits.** The cache file is `swy`'s own and may change; then only this computer's count shows. `swy` reads the account's count about once a day, so calls from other computers show late, and after a change of account the old account's plan shows until the next check.

### F-188 · The agent's thinking was folded away and then lost
- **Trigger.** The maintainer could not see in detail what the agent was thinking.
- **Cause.** Thinking was one closed line, apart from the steps, and only the reply was kept. A step's name also turned into the raw tool name when it ended, because the gateway sends the name only at the start, and a step the app refused showed as done.
- **Fix.** `core::trace` records thinking and steps in order. The app serves the tools, so it adds a plain name, the result in counts and the reason for a refusal. The chat shows it open while the agent works and folds it under the reply as "Thought for 34 s, 4 steps". It is saved in the encrypted chat, with key-shaped text removed, and never sent back to the model. New text no longer pulls the chat down while someone reads further up.
- **Regression check.** `trace::tests::*`, `chats::tests`; desktop smoke (order, text only, kept after a reload and after Stop, no double lines, scroll).
- **Limits.** Only what the model provider shares can be shown. ChatGPT sends a summary of its thinking, not all of it.

### F-187 · Two Swytchcode sign-ins at once
- **Symptom.** After an API key and then a browser sign-in, nobody could tell which Swytchcode account the app was using.
- **Cause.** The key and the browser session were stored side by side. `swy` silently uses the key. Chats were filed under the browser account even while the key was in use.
- **Fix.** One sign-in at a time. `Ctx::keep_sign_in` keeps the chosen one, after checking that it is there, and removes the other. Setup asks when it finds both. Saving a key signs the browser out. **Sign in with browser** in Settings replaces the key once the sign-in worked. `Ctx::active_session` decides whose chats are shown.
- **Not covered.** `swy` does not say whose key it is, so the app says that instead of comparing the accounts. A key from `SWYTCHCODE_TOKEN` is not ours to remove and still wins.
- **Regression check.** `vault::tests::one_swytchcode_sign_in_is_kept`, desktop smoke "one Swytchcode sign-in".
- **Lesson.** Two credentials for the same service need one owner and one visible answer to "which one is used".

### F-186 · The real reason a Google account could not be added was hidden
- **Symptom.** On the VM, **Add** answered "The sign-in could not start" after an API key and after a browser sign-in. Nothing said which of the two was used, or what Swytchcode refused.
- **Cause.** `connection_failure` kept two codes and turned everything else into one sentence, also in the app log. `swy` uses a saved API key before the browser sign-in, but Settings showed the browser account as the one in use.
- **Fix.** Our own words for a refused key, a missing or expired sign-in, no linked workspace, no network and a busy device (E-112 to E-114). The app log keeps swy's text without links or addresses. Settings says when the saved key is used in place of the browser sign-in.
- **Not covered.** What failed on the VM is not confirmed yet. `swy whoami` only says "service token" for a key, so the app can't show whose key it is.
- **Regression check.** `swy::tests::connection_failures_expose_only_known_codes`, desktop smoke "F-186".
- **Lesson.** When a secret may be in an error, sort it into known reasons. Don't replace it with one sentence.

### F-185 · An empty passphrase closed the launcher silently
- **Cause.** The update step of `vm-setup.sh` left with status 1 and no message on an empty passphrase, and gave one try only. Typing shows nothing, so a missed paste looked like a crash.
- **Fix.** It says that nothing was typed or that the passphrase is wrong, and asks up to three times. Then it says that nothing was changed.
- **Regression check.** `tests/vm_update.sh`: an empty, a wrong and a right answer in a row update the app; three empty answers or a closed input change nothing.
- **Lesson.** No exit without a reason, above all after hidden input.

### F-184 · A disconnect that did not happen looked done
- **Cause.** `swy auth disconnect` asks "[y/N]" first. Disconnect, and the sign-in with the wrong Google account, sent no answer, so swy stopped, and the result was ignored. Only Start fresh answered it (F-92).
- **Fix.** All of them now share the Start fresh steps: answer the question, then check. When Swytchcode does not confirm it, the message says that the account may still be connected.
- **Regression check.** The fake now asks and does nothing without a "y". `tests/e2e.sh` signs in with the wrong account and checks that it is gone, and that a failed disconnect is said.
- **Lesson.** When a command gets a confirmation prompt, look for every place that calls it.

### F-183 · A shortened or deleted audit log passed the check
- **Cause.** Each line points at the one before it, so nothing pointed at the last line. An empty log was a valid chain.
- **Fix.** `calls.head` keeps the line count and the last line's hash, encrypted, and the keychain remembers that a log was started. The check, the signed report, diagnostics and the Activity screen say when lines are missing, and later calls can't hide it. A crash between the two writes is not reported. A line torn by a crash no longer swallows the next one.
- **Regression check.** `audit::tests::lines_cut_from_the_end_and_a_deleted_log_show_and_stay_shown`, `tests/e2e.sh`, and the Activity message in `tests/desktop_smoke.py`.
- **Limit.** Someone who puts back an older copy of both files still passes the local check. A signed report saved earlier shows it.

### F-182 · The chat filter missed most secret formats
- **Cause.** It knew a few key shapes only, and treated `NAME=value` as one word, so even a known key after `=` got through. Google tokens, JWTs, Telegram bot tokens, Azure keys and SAS signatures were not covered.
- **Fix.** A word goes when it has a key's shape, or when it follows a name such as `client_secret=`, `password:`, `api key =` or `--token`. Azure keys, SAS signatures, JWTs, Google tokens, Stripe and npm keys and Telegram bot tokens were added.
- **Regression check.** `redact::tests` holds one case per format, and ordinary sentences with words such as "secret" and "tokens" that must stay as typed. A password of several words loses only its first word.

### F-181 · Most messages with an attachment could not move
- **Cause.** The bigger answer size from F-131 was set for Drive only. Gmail kept swy's 100 KB default, and one answer holds a whole message in base64. The fake never enforced a limit for Gmail, so no test saw it.
- **Fix.** Gmail answers may be up to 72 MiB, set at the start of every mail run, so a mailbox connected by an older version gets it too. A larger limit someone set stays.
- **Regression check.** The fake now cuts Gmail answers at the limit in `manifest.json`, and `tests/e2e.sh` moves a 5 MB message. Not yet checked against real Gmail.

### F-180 · Approve was not tied to the card
- **Cause.** The window sent only "yes". If the assistant saved a second plan and request between drawing the card and the click, the click approved the second one. Rule suggestions had the same gap. The card and Telegram also said "Copy" or "move" for ownership transfers.
- **Fix.** The window sends back the request it drew, and the backend refuses when it is not the one on disk. The new request stays and is shown for review. A rule suggestion must describe exactly the rules it turns on. The card and Telegram now name the method, the count, the size left and both accounts.
- **Regression check.** Core tests swap a request and a rule suggestion under an open card. `tests/desktop_smoke.py` swaps one at the click: nothing starts and the new card is on screen.
- **Lesson.** An approval has to carry what was approved.

### F-179 · Share cleanup removed access B already had
- **Cause.** Google's permission id names the person, not the share, so our share and an older one on the same file look the same. The cleanup deleted by id. One failed copy also stopped the whole cleanup, so B kept access to everything.
- **Fix.** The scan now asks for `permissionIds`, and B's own id comes from `about.get`. When B could already open a file or folder, nothing is shared and nothing is taken back. When Google leaves the ids out, one `permissions.list` answers it. A failed copy no longer blocks the cleanup, and the retry shares again. A withdrawn ownership offer must be reviewed again before the next one.
- **Regression check.** `tests/e2e.sh`: B keeps the access it had, with and without ids in the listing; one failed copy leaves no share open and its retry works. The fake now uses one id per person, like Google.
- **Lesson.** Record the state before a change if the change will be undone.

### F-162 · The image signature was only checked where cosign happened to be installed
- **Trigger.** Gap audit, 22 Dec: F-152 signs both images and `vm-setup.sh` checks the signature, but only when `cosign` is on PATH. The demo VM has none, so every update said "Signature not checked" and ran the registry's digest.
- **Cause.** Installing cosign was left to the person, and the docs only mentioned it.
- **Fix.** `vm-setup.sh` (and `swytchdrive-demo --pin`, which calls it) fetches cosign v3.1.5 for amd64 or arm64 into `~/.local/lib/swytchdrive/cosign` when none is on PATH: HTTPS only, the SHA-256 pinned from the same `sigstore/cosign-installer` v4.1.4 step CI signs with, written to a temp file and renamed only when the hash matches. The stored copy is hashed again before each use; a changed file is not used. A cosign already on PATH wins. `SWYTCHDRIVE_COSIGN_INSTALL=0` turns the download off; `SWYTCHDRIVE_REQUIRE_SIGNED=1` still refuses an unchecked image.
- **Regression check.** `tests/vm_update.sh` "a missing cosign is fetched at a pinned version and SHA-256, a wrong or changed file is never used" (wrong hash refused and nothing left, good hash installed and used, reused without a download, a tampered copy ignored, the pin equals CI's installer).
- **Lesson.** A security check that depends on an optional tool is optional. Ship the tool, pinned, or make its absence loud.

### F-161 · A storage spec could be saved but not planned
- **Trigger.** Gap AR-5, left open in B5: the wizard and the agent could save a spec from one storage endpoint to another, but `plan --spec`, the agent's `plan_from_spec` and the window all refused it and pointed at `swytchdrive objects plan`, where the person had to type the endpoints and prefixes again.
- **Cause.** `draft::from_spec` only knew Drive; object plans lived only behind the CLI's own flags.
- **Fix.** `core::objects_plan::from_spec` turns an endpoint to endpoint spec into an object plan under `<data>/objects-plans/<spec fingerprint>.db` (folder 0700): one key prefix, used on both sides; `max_items` enforced; listing only. It writes to a temp file and renames, so a refused or failed plan leaves nothing, and the same spec replaces its own plan (a new listing skips what earlier runs copied). Excludes and more than one prefix are refused with a plain reason rather than widened. Conflicts: an object already at the destination is never overwritten (listed as skipped); a spec saying keep both gets a note that only Drive keeps both. `plan --spec` prints the counts, route, skips, hash and the `objects copy … --approve` command; the agent's `plan_from_spec` returns counts and the route only (no object keys) and says the person starts the copy; the wizard's Build plan shows the same and the command to copy. Starting an object copy from the window is still not built.
- **Regression check.** `objects_plan::tests::plans_one_prefix_between_endpoints_and_refuses_what_it_cannot_express`, e2e "plan --spec builds an object storage plan between endpoints, writes nothing, refuses what one plan can't express", the browser suite's "an endpoint spec builds its object storage plan in the window". Screenshot: spec-objects-plan.png.
- **Lesson.** If one input format feeds two engines, every entry point has to route both, or the format promises more than the product does.

### F-160 · Storage endpoints needed a terminal
- **Trigger.** Gap UX-7: the account form saved an endpoint, then told the person to run `swytchdrive objects allow …`; testing, adding keys later and removing one had no screen either.
- **Cause.** Endpoints were built CLI-first in B5 and the app only gained the form.
- **Fix.** Settings › Storage endpoints lists every saved endpoint as a card: type, bucket or region, whether its keys are in the keychain, and whether it is an approved destination. Test connection lists and reads once (counts only, nothing written); Approve as destination and Remove approval change the objects pack's list (a person's click, no agent tool); Add or Replace keys opens the masked key card straight into the keychain, with Forget keys; Forget asks in place and removes the file, keys and approval, refused while the saved spec uses the endpoint. Nothing in the storage changes. CLI parity: `swytchdrive objects endpoints` and `objects forget NAME`.
- **Regression check.** `endpoints::tests::test_reads_a_local_endpoint_and_remove_forgets_it_unless_the_spec_uses_it`, the browser suite's "storage endpoints: test, approve, forget with an in-place confirm" (key card validation, the key not left in the page), e2e "objects endpoints lists saved endpoints; forget removes the file, keeps the storage". Screenshot: Settings › Storage endpoints.
- **Lesson.** A step that ends with "now run this in a terminal" is a missing screen.

### F-159 · No local log of what failed
- **Trigger.** Gap BE-12 (High), left open in B4: core and the app wrote no log at all, so a failed call, a refused agent tool or a crash left nothing a person could send in a bug report except a screenshot.
- **Cause.** Diagnostics showed state, not history, and nothing wrote events anywhere.
- **Fix.** `core::applog` appends one line per event to `<data>/logs/swytchdrive.log` (0600, folder 0700), rotated at 1 MiB with three older files, shared safely by the CLI, the app, the agent's tool server and background jobs (file lock). It records failed and slow (10 s and up) Swytchcode calls, move start and end with counts, verify results, refused agent tools, failed commands and panics, each with its error code. Lines are redacted before they are written: email addresses, key and token shapes (through `redact`), opaque ids of 24 characters and more (Drive file ids) and the home folder. `swytchdrive logs [-n N] [--path]` shows it; diagnostics carry the last 200 lines. `SWYTCHDRIVE_LOG=off` turns it off.
- **Regression check.** `applog::tests::lines_lose_addresses_keys_ids_and_the_home_folder`, `applog::tests::the_log_rotates_and_keeps_three_older_files`, e2e "app log: 0600, rotating, redacted…" after the whole suite has run (no account, file name, passphrase or home path in the log or in diagnostics).
- **Lesson.** Redact at write time, not at export: a log that is clean on disk can be shared without a second step anyone can forget.

### F-158 · B kept read access to A's originals after a copy
- **Trigger.** Gap audit, 22 Dec: a copy shares each file (or, since F-157, its folder) with B as reader so B can copy it, and nothing ever took that share back. The maintainer chose to remove it.
- **Cause.** The pack's `sd-never-delete` blocked every Drive DELETE, including removing a permission, so a move had no way to tidy up.
- **Fix.** Once every copy in the plan has landed, the move removes the read shares it recorded (`drive.file.permissions.delete`, one call per share). The method is optional: setup enables it when the catalog has it, and without it the move still finishes and prints an `ACCESS` line naming how many originals B can still read. The pack allows the delete only in A, only on a file of the current plan, and only for a permission id the move recorded, put on `lists/revoke_permissions.txt` just for that step (`sd-revoke-only-our-shares`); every other delete stays blocked. A permission already gone counts as removed. Transfers are untouched: there the share is the ownership offer.
- **Regression check.** e2e "copy shares a whole folder once, falls back per file while it spreads, and takes all access back afterwards" (no permission left in A; a catalog without the method leaves two shares and says so; setup and a second run remove them). `tests/policy_pack.py` against the real `swy policy validate`: a removal is blocked for another permission id or in B, allowed for the recorded one.
- **Lesson.** Undo what a run grants as part of the run. A narrow, listed exception beats a blanket rule nobody can follow.

### F-157 · A copy cost two billed calls per file
- **Trigger.** Gap audit after the Swytchcode monthly limit ran out: a 10,000-file copy needed about 20,000 calls, more than the Pro plan's month.
- **Cause.** For B to copy a file, A shared each file with B, then B copied it: two billed `swy exec` calls per file.
- **Fix.** When A owns a folder and everything under it, every item is copied (nothing skipped, transferred or owned by someone else) and it holds at least two files, A shares the folder once and the files inside skip their own share. Only the topmost such folders are shared, so B gains read access to nothing outside the plan. A copy refused with 403 or 404 while Google passes the folder share down falls back to a share of that file and copies again. `SWYTCHDRIVE_SHARE_EACH_FILE=1` keeps one share per file. A 10,000-file copy in a few folders now takes about 10,000 copy calls plus one per folder.
- **Regression check.** `job::tests::a_folder_is_shared_once_only_when_everything_under_it_is_copied` (skipped shortcut, someone else's file, a transferred subfolder and a one-file folder all keep per-file shares); e2e counts two shares for three files and a fallback share under `FAKE_SHARE_LAG=1`. The fake Drive now lets a file inherit its folders' shares.
- **Lesson.** Count calls per item, not per run: the per-file cost is what a big move multiplies.

### F-177 · A quick background job could show as running after it ended
- **Cause.** Starting a job saves the worker's process id into the job's file: read, change, write back. A worker that finished between the read and the write had its "done" replaced by "running". The next look then waited, or called the job interrupted.
- **Fix.** Every read, change and write of a job's file happens under one file lock (`bg.lock`), shared by the app, the tool server and the worker.
- **Regression check.** `bg::tests::a_job_that_ends_while_it_is_being_started_stays_done` starts and ends 200 jobs. Without the lock it or its neighbour failed in two of three runs; with it, five of five pass.
- **Lesson.** Replacing a file in one step protects readers from half a file. It does not protect two writers from each other.

### F-176 · The last old words and pictures
- **Cause.** The chat, the account form and the sign-in errors kept their sentences inline, next to the code, so the redesign changed the screens and left the words: "Scan all of A", "Credentials", tenants, gateways. The README still showed the window from before the redesign. A finished move also put a notice over the Send button, and the buttons above the scan list touched each other.
- **Fix.** These texts are in `strings.js` and rewritten: source and destination, or the address. The agent's instructions say the same, so its replies can match. A finished move is reported on its card in the chat only. Choices in the account form have the shape of the other buttons. The README has two clips recorded from the new window and five new screenshots.
- **Regression check.** `tests/desktop_smoke.py` reads the new sentences in the chat, the form and the sign-in. `tests/ui_strings_baseline.json` went from 218 inline sentences to 55, and it cannot grow again.
- **Lesson.** Text that lives beside the code is not reviewed with the rest. Move it to one file first, then rewrite it.

### F-175 · Everything around a move looked like a tool for its developers
- **Cause.** Each engine feature had got a screen of its own: presets, storage endpoints, a policy studio, a security center, an audit log, a command room. The words were the engine's own. Editing a rule meant turning the old one off and the new one on, with a moment without either.
- **Fix.** Accounts lists Google and storage together, and each account has a page. Policies has the person's rules, the installed policy in words, and a history with times. Activity has the move, every call and every file. Settings is six sections of plain rows. Editing a rule that is on swaps it in one write (`Library::replace`). A policy that differs from this version can be backed up and replaced from Policies; before, only first run offered that. The account form in the chat showed a raw sign-in error, which could carry the one-time link; it now shows the plain meaning only. The free command box is gone: Advanced runs a fixed list of read-only commands.
- **Regression check.** `studio::tests::an_edited_rule_replaces_the_old_one_in_one_step`. `tests/desktop_smoke.py` adds, tests and removes accounts, edits and turns rules on and off, breaks the log chain, replaces an edited policy, checks that no link or key stays in the page, and runs axe on every screen at 1280 and 640 px.
- **Lesson.** Name a screen after what the person has, not after the part of the engine behind it.

### F-174 · The move was set up twice, in a form and on the screens
- **Cause.** Manual had a spec wizard on Console and, beside it, the older Connect, Scan, Plan, Move and Verify screens. Choices in one did not reach the other. Held calls, ownership and cleanup sat under Activity, away from the move they belong to.
- **Fix.** One move page with five steps, and one saved spec behind it. Connect lists Google accounts and storage in the same place. Scan picks folders and a method for each. Plan shows what goes, the options and a summary, and says what to do when the space is short. Move lists every item. Its Needs you filter holds policy holds and ownership. Clean up opens from Verify. A plan that does not fit is now shown with its numbers instead of an error.
- **Regression check.** `tests/desktop_smoke.py` sets up a Drive move and a storage plan, checks the saved spec, runs out of space, takes both Needs you decisions and cleans up a group. `chats::tests` checks that a long chat title ends on a whole word.
- **Lesson.** Two ways to set up one thing drift apart. Give both the same record, then remove one.

### F-173 · First run was one long form, and the chat lost the move it started
- **Cause.** Sign-in, the agent, its model, the mode and privacy shared one page. Approve opened the Move screen, so the conversation and its progress were in two places.
- **Fix.** First run asks one question per step: sign in, then how you want to work. A model sign-in shows up only when the agent has none. In the chat, Approve starts the move in place. Its card shows progress, held and failed items, Pause and Resume. Saved chats have their own list, and Ctrl+N starts a new one. Welcome back says how far an unfinished move got before it offers Resume or Start fresh. A locked keychain now has its own page: before, it looked as if you were signed out.
- **Regression check.** `tests/desktop_smoke.py` walks every first-run step, approves a move, reads its progress in the chat and pauses from there.
- **Lesson.** Show the result of an action where the person took it.

### F-172 · The window showed five kinds of navigation at once
- **Cause.** Each feature added its own menu entry, header control or strip. The chat existed twice: on Console and in a side panel.
- **Fix.** Five places in the menu. A place with several screens lists them under its title. The chat is on Console only and keeps running while another screen is open. Smaller type, 32 px controls, sentence-case labels, a dot and a word for status, and one orange action per screen.
- **Regression check.** `tests/desktop_smoke.py` opens every screen through the menu and its tabs, and runs axe on all of them at 1280 and 640 px.
- **Lesson.** Adding a screen is not a reason to add a menu item.

### F-171 · Sign-in pages did not open on the viewer's computer
- **Cause.** The handoff ran only with TigerVNC, its helper file and PyGObject on the client. The Swytchcode device sign-in never used it, because the client accepted Google links only. A client that was killed left its pipe behind, so the app thought someone was listening and links vanished.
- **Fix.** The handoff runs for the browser view too and needs only Python. It opens the default browser with `--new-window` when that browser knows the flag, then falls back to the desktop portal, `xdg-open` or `open`. It accepts Swytchcode device pages and OpenAI's one device page as well. The app asks the pipe whether anyone reads it, and a new client clears what a killed one left. With no client at all (plain ssh and a forwarded port), the browser view opens the page itself, or shows an Open button.
- **Regression check.** `tests/demo_browser.py` runs the container side of the channel, the opener and the browser choice. `tests/webvnc_page.py`, `tests/vm_update.sh`, and an app test for the unread pipe.
- **Lesson.** A pipe that exists is not a pipe someone reads.

### F-170 · Paste from your own computer did nothing
- **Cause.** The launcher started TigerVNC with `-SendClipboard=0`, and the browser view had code for text leaving the app but none for text going in.
- **Fix.** The viewer now sends this computer's clipboard, never the mouse selection. `SWYTCHDRIVE_CLIPBOARD=off` keeps it on this computer. In the browser view, Ctrl+V or Cmd+V hands over that one text and then presses Ctrl+V in the app.
- **Regression check.** `tests/webvnc_page.py` (new, in the browser job), `tests/demo_browser.py` and `tests/vm_update.sh`. By hand: the page against a real Xvnc through websockify 0.13.0, where a field on the remote desktop received the pasted text.
- **Lesson.** A safe default that blocks a basic action needs a reason the user can see and a switch.

### F-147 · Comparing status across rotation failed with call accounting
- **Trigger.** The key rotation test stopped at the status comparison after integrating #73.
- **Cause.** Each status reads both accounts, so the second monthly total is two higher.
- **Fix.** Require the exact two-call increment, the two calls per run and identical remaining output.
- **Regression check.** The fake-provider rotation case passed with the counter enabled.
- **Lesson.** Verify changing counters separately from stable state.

### F-145 · Reused scans need the current Private names setting
- **Trigger.** Building #72 on B8b failed with E0061 in the cached scan reply.
- **Cause.** The branch predated the privacy argument for folder rows.
- **Fix.** Read the setting at reply time just as a fresh scan does.
- **Regression check.** The red team switches Private names on after a scan and requires a reused reply with kinds and no names.
- **Lesson.** A saved scan may predate the current privacy choice.

### F-135 · The agent's "copy everything" preview listed all of A on every call, and preflight with a folder could list it twice
- **Trigger.** Call count of the dry run: `preview_copy_all` (and `preflight --folder`) cost a full scan each time.
- **Cause.** `inspect_drive` scanned A for the folder summary and again for the copy preview, and never looked at the saved scan.
- **Fix.** It lists A at most once, and not at all when a recent saved scan exists (F-132's rule). A fresh listing there is still not saved, so the agent's scan refs stay valid.
- **Regression check.** e2e: `preflight --folder` after a scan returns the same summary with only the two account checks billed.
- **Lesson.** A read that feeds a preview is the same read as the scan: route both through one place that knows what is already on disk.

### F-134 · Nothing showed how many billed Swytchcode calls a run made, so the monthly limit ran out unseen
- **Trigger.** The maintainer found the Swytchcode monthly limit used up with no warning from SwytchDrive.
- **Cause.** Calls were written to the audit log one by one, but never counted, and Swytchcode's dashboard lags by up to 15 minutes.
- **Fix.** `core::usage` counts every call Swytchcode bills (an answer from the provider, error or not; blocked or held calls are not billed) per process and per UTC month in `usage.json` (file-locked, several processes write it). The CLI ends any command that made calls with "Swytchcode calls: N this run, M this month on this device."; `swytchdrive ready` and diagnostics carry the month's count; the Scan screen shows the scan's calls ("None, reused" for a reused scan) and the month's total. Counts are this device's only.
- **Regression check.** `usage::tests::calls_add_up_per_month_and_a_new_month_starts_at_zero`, e2e ("2 this run" after `status`, `ready` count, no line for a command without calls), desktop smoke (Scan metrics).
- **Lesson.** Anything metered needs a meter the person can see at the moment they spend.

### F-133 · "Scan for changes" on the status panel only opened the Scan screen when a scan was already loaded
- **Trigger.** Dry run audit of the delta flow in the desktop window.
- **Cause.** The button went to Scan with `rescan: true`, and the Scan screen lists A only when it holds no scan (`opts.rescan && !S.scan`), so with a scan in hand the person landed on old results and had to press "Scan again".
- **Fix.** The button asks for `rescan: "fresh"`, which always lists A; other links keep reusing the scan in hand.
- **Regression check.** Desktop smoke: with a scan loaded, "Scan for changes" calls `scan` once.
- **Lesson.** A flag that means "scan if needed" and one that means "scan now" need different values.

### F-132 · Every scan listed all of A again, even one made a minute earlier, and each listing is billed
- **Trigger.** The maintainer's Swytchcode monthly limit ran out after repeated scans of the 10,000-file test Drive, including scans the agent started again for each question.
- **Cause.** `swytchdrive scan`, the agent's `scan_source` and the window after a restart had no way to use the saved scan, so every one listed A again.
- **Fix.** A saved scan younger than 30 minutes is reused: `swytchdrive scan` says so and lists again only with `--fresh`; `scan_source` answers at once as done with `reused: true` unless the agent passes `fresh: true` (its description says to do that only when the person says A changed); the window loads it after a restart with one account check. A scan is not reused once a move starts (a transfer changes owners in A), account A is connected or disconnected, or "Start fresh" ran (a `scan.stale` mark newer than the scan). `SWYTCHDRIVE_SCAN_REUSE_MINUTES` changes the window; 0 turns reuse off. The explicit "Scan again" button still always lists.
- **Regression check.** `tests::a_scan_is_reused_only_while_young_and_before_anything_changed_a`, e2e (a second scan runs with every Swytchcode call failing and still succeeds; `--fresh` fails the same way; the agent's first `scan_source` is reused, `fresh: true` starts a job; delta runs after a move still list again).
- **Lesson.** When each read is billed, keep the last answer and say how old it is; make "read again" an explicit choice.

### F-131 · A scan of 10,000 files cost 56 billed Swytchcode calls, and every rescan the same again
- **Trigger.** The maintainer's Swytchcode monthly limit ran out before gate R, after repeated scans of the 10,000-file test Drive.
- **Cause.** Swytchcode bills every `swy exec` that gets an answer from Google, whatever the answer (its usage metering docs). A listing page was 200 files because swy cuts answers at 100 KB by default (`max_response_bytes`), so 11,000 items took 55 pages plus the account check. A cut page is billed too, and halving the page meant paying for it again.
- **Fix.** Setup raises `execution_policy.max_response_bytes` to 1 MB in `manifest.json` for the Drive provider's entries only (raise only: a bigger limit or "no limit" someone set stays). Listings then ask for 1,000 files a page, Drive's maximum, and keep 200 when the manifest has no matching entry. Measured with the fake: a scan of 11,000 items went from 56 calls to 12.
- **Regression check.** `swy::tests::response_limit_is_raised_only_for_this_provider_and_never_lowered`, `drive::tests::pages_follow_the_response_limit`, e2e "setup lets one Drive answer be 1 MB". The fake now writes a manifest entry on `get` and, with `FAKE_REAL_PAGES=1`, pages and cuts answers by bytes like swy.
- **Lesson.** On a metered gateway the unit of cost is the call, not the byte: size pages to the largest answer the gateway allows, and count calls in tests.

### F-178 · Conflict markers reached `main`
- **Cause.** The script that resolved a rebase conflict stopped on an error, the rebase went on, and the branch was pushed and merged with the markers in `README.md` and `docs/STATE.md`. No check looks at docs for them.
- **Fix.** Both files resolved. The `scripts` job now fails when any tracked file has a line starting with a conflict marker.
- **Regression check.** The new step fails on the broken commit and passes on this one.
- **Lesson.** Check for markers before `git rebase --continue`, and let CI check again.

### F-156 · Animated logo for the README
- **Fix.** A transparent SVG drawn from the approved lockup: files queue at a gate, a cursor presses Approve, the gate opens and the name follows. No script and no font. `assets/brand/tools/animate_lockup.py` writes the dark and light versions, and brand rule 8 names it as the one approved animation.
- **Regression check.** With animation off, the drawing matches the static lockup. Under reduced motion the README serves the static files, because an SVG inside an image may not see that setting.
- **Lesson.** Pick the reduced-motion version in the page, not only inside the image.

### F-155 · README notices repeated what the page already says
- **Cause.** The pre-alpha notice repeated the badge and the Status table; the sample-data captions stated the obvious.
- **Fix.** Removed them. The pre-alpha badge and the Status table, with its "Not yet" rows, stay as the one place that says what has not run for real.
- **Lesson.** Say a limit once, where the reader looks for it.

### F-154 · One clip for the whole README
- **Cause.** A single montage at the top stood in for a video that explains each part on its own.
- **Fix.** Nine short clips from the same video (800 px, 12 fps, 1 to 3 MB each), one beside the text it explains: resume, object copy, CLI, app, agent, policies, Policy Studio, the three layers, audit log. Screenshots are folded.
- **Regression check.** Every image path resolves; frames of every clip were inspected.
- **Lesson.** Show a feature where it is described.

### F-153 · The README had fallen behind the code
- **Trigger.** Maintainer review: too long, hard to read, no demo.
- **Cause.** Batches B8 to B10 added connectors, tools and release signing, but the README tables were edited in some places and not in others, so it contradicted itself on GCS and Azure.
- **Fix.** Rewritten around what a reader needs first: a demo, why it exists, what works, how to run it. Each fact appears once; detail is folded or linked. `docs/STATE.md` stays the dated record.
- **Regression check.** Every relative link and anchor resolves; tool and policy counts were read from `crates/core/src/mcp.rs` and the packs.
- **Lesson.** Put a fact in one table only. Two copies drift apart.

### F-152 · The VM ran whatever image a tag pointed at
- **Trigger.** Gap OPS-3 and the Dec 19 audit: `vm-setup.sh` and `swytchdrive-demo` ran `podman pull <image>:<tag>`; nothing published a signature or provenance, so nothing could be checked.
- **Cause.** The container workflow pushed tags only; the launcher trusted the registry's answer for the tag.
- **Fix.** `container.yml` signs each multi-arch image by digest with keyless cosign and pushes SLSA provenance, from one manifest list per run so both tags share the signed digest. `vm-setup.sh` gets `pull_pinned`: with `cosign` installed it takes the digest from a valid signature by this repository's container workflow on main or a version tag and refuses a bad one; without it, it pins the registry digest and says the signature was not checked, or refuses with `SWYTCHDRIVE_REQUIRE_SIGNED=1`. Images always run by digest. `swytchdrive-demo` uses it through `vm-setup.sh --pin`.
- **Regression check.** `tests/vm_update.sh`: pulls by digest, a fake cosign's signed digest is the one pulled, a bad signature and required-but-missing cosign pull nothing.
- **Lesson.** A tag is a pointer, not an identity; pin the digest and tie it to who built it.

### F-151 · The window's commands were reachable through a global object
- **Trigger.** Gap UX-9: `tauri.conf.json` had `withGlobalTauri: true`, and the UI called `window.__TAURI__.core.invoke`.
- **Cause.** The global was the quick way to call commands from plain modules without a bundler. It also hands the whole IPC API to any script that ever runs in the window, which widens what a future injection bug could do.
- **Fix.** The official `@tauri-apps/api` 2.13.0 `core` and `event` modules are copied into `app/ui/js/vendor/tauri` byte for byte (listed in `SHA256SUMS`; `scripts/check_vendor.py --fetch` compares them with npm in CI) and imported by `state.js` and `ui.js`. `withGlobalTauri` is off. The capability file still allows only our commands and event listen/unlisten.
- **Regression check.** The desktop smoke no longer defines `window.__TAURI__`; it mocks only what Tauri itself injects (`__TAURI_INTERNALS__`), so any leftover use of the global fails the run. `scripts/check_vendor.py --fetch` in the CI scripts job.
- **Lesson.** Convenience globals are attack surface; import what you use, pinned and checked like any other dependency.

### F-150 · Scrolling tables and the activity log could not be used from the keyboard
- **Trigger.** The first axe-core run (UX-8) on every screen: `scrollable-region-focusable` (serious) on the Audit log table and on Power Play's activity log.
- **Cause.** `table()` wraps wide tables in a horizontally scrolling `div`, and the activity log scrolls; neither could take focus, so a keyboard user could not scroll to the hidden columns or lines (WCAG 2.1.1).
- **Fix.** The table wrapper is a named, focusable region (`tabindex="0"`, `role="region"`, labelled by the table's caption or headers); the activity log takes focus too. Both show the normal focus ring.
- **Regression check.** The axe pass at the end of `tests/desktop_smoke.py`: every screen, Agentic and Manual, at 1280 and 640 px, and the shortcuts dialog; any WCAG 2.2 A/AA violation fails.
- **Lesson.** An automated accessibility pass on every screen finds the mechanical problems in minutes; it was missing for 150 fixes. The manual Orca checklist in `docs/ACCESSIBILITY.md` covers what it cannot.

### F-149 · A copy inside one bucket streamed every byte through this machine
- **Trigger.** Gap BE-11: reorganising a bucket (`photos/` to `archive/photos/`) downloaded and re-uploaded every object, and `objects plan` gave no idea of the traffic.
- **Cause.** Every copy went through `Store::copy_to`, which reads and writes; the services' own copy (S3 CopyObject and UploadPartCopy, GCS rewrite, Azure Copy Blob) was never used.
- **Fix.** `Store::route` picks server-side when both stores are the same endpoint and the service can copy; `copy_inside` checks the size, refuses an existing destination, names the measured source version where there is one, and records the MD5 the copy carried over (`md5:` or single-part `etag:`), or hashes both copies when the service kept none, after checking the source did not change. `verify` compares that checksum without reading. `objects plan` prints the route and the bytes read, written and read back, with how each provider bills reads. While building it, OpenDAL's copy `if_match` turned out to be a condition on the destination, not the source (Azurite refused it), so it is not used. Azure skips block copy (Put Block From URL needs a source URL grant a shared key does not give).
- **Regression check.** `cloud_suite` in `crates/objects/tests/copy.rs` (route, server-side copy, verify, stale re-run, clash left untouched) on GCS and Azure emulators, the server-side section of `s3_compatible_server`, `only_a_real_content_hash_counts_as_a_carried_checksum`.
- **Lesson.** Read what a library's condition applies to before using it as a safety check; a test against a strict emulator found it.

### F-148 · Google Cloud Storage and Azure Blob could not be used
- **Trigger.** Gap BE-10: the account picker showed both as "not yet" and endpoint files had no way to describe them.
- **Cause.** Only OpenDAL's `s3` and `fs` services were compiled in, and endpoints knew only S3 and local disk.
- **Fix.** `kind = "gcs"` and `kind = "azure"` endpoints with their naming rules, `services-gcs` and `services-azblob`, one secret per endpoint (service account key file, account key or SAS token) in the keychain or the environment, or this machine's own identity with `ambient_credentials`. When a secret is given, machine credentials and config files are not read. The app's account form and key card take them, and `objects keys` reads a key file from stdin. CI starts fake-gcs-server and a digest-pinned Azurite next to the S3 test server.
- **Regression check.** `gcs_and_azure_follow_their_naming_rules`, `gcs_keys_are_taken_as_json_or_base64_and_nothing_else`, `single_secrets_are_checked_where_they_are_typed`, `google_cloud_storage_emulator`, `azure_blob_emulator`, and the GCS and Azure steps of the desktop smoke.
- **Lesson.** A new connector is mostly the edges: names, secrets, identity order and the form. The byte path was already generic.

### F-146 · The daily limit test could stop at the terminal prompt
- **Trigger.** The wait test printed the prompt but never reached E-212.
- **Cause.** GNU timeout put the command outside the foreground process group. Reading the terminal suspended it.
- **Fix.** Keep the command in the foreground under the same six-second deadline.
- **Regression check.** A script PTY probe failed to read the answer without --foreground and succeeded with it. The existing test requires E-212, the wait message and exactly one copy.
- **Lesson.** A timed interactive command still needs foreground access to its terminal.

### F-144 · Vault format test flagged as a fixed nonce
- **Trigger.** CodeQL annotated the version byte in the unknown-format test on #76.
- **Cause.** The test wrote a literal into a buffer that also holds a nonce. Any error satisfied the assertion.
- **Fix.** Invert the version byte of a newly sealed row and require the specific header rejection. Production code is unchanged.
- **Regression check.** `a_file_opens_only_for_its_own_purpose_and_unchanged` and CodeQL.
- **Lesson.** Check which validation step rejects a malformed record.

### F-143 · The threat model still described v0.1 and left out the agent's tools, object storage, chats, Telegram and the VM browser view
- **Trigger.** Gap OPS-4: scope line "v0.1, Google Drive".
- **Cause.** Boundaries were added in code (MCP tools, object storage, saved chats, Telegram, noVNC) without rows in the threat model.
- **Fix.** Threat model version 2: new scope, assets (data key, endpoint keys, chats, Telegram, signing seed), actors (agent plugins, other VM accounts, bot strangers, hostile endpoints), boundaries TB6 to TB10 with threats T14 to T23, R2 updated, R6 (no bubblewrap) and R7 (real agents) added, and three new checklist items (new boundary rows, agent tools, policy pack changes).
- **Regression check.** Review; the PR checklist now asks for a boundary row with every new process, socket, port, store or remote service.
- **Lesson.** Add the boundary row in the same PR as the socket or the store; a threat model updated "later" is never updated.

### F-142 · Nothing tested a real agent's behaviour; an agent counted as supported once it could connect
- **Trigger.** Gap OPS-5: "Fake-model red-team only; OpenClaw never passed; Hermes VM pin v0.21.5 differs from laptop 1.0.4".
- **Cause.** The red team checks what the tools allow, not what a model does with hostile input, and there was no recorded run per agent version.
- **Fix.** `tests/agent_conformance.py`: six one-message conversations against a synthetic project, a logging proxy in front of the tool server, hard checks on effects and soft checks on wording, one results row per run. Agents: a built-in reference, a built-in unsafe agent (must fail), and a real Hermes with a throwaway profile on a free port. `docs/AGENTS-CONFORMANCE.md` holds the cases and the results table; no real agent is listed as supported yet.
- **Regression check.** CI `e2e` job: the reference agent passes 9/9 hard checks and the unsafe agent fails (4 hard checks caught).
- **Lesson.** Prove the checker by also running something that must fail it.

### F-141 · A pull request could loosen the policy pack without any check noticing
- **Trigger.** Gap SE-5: "No policy-gate job in `.github/workflows`".
- **Cause.** `validate-policies.sh` checks that the pack is valid, not that it stayed as strict. The pack is compiled into the binary, so a looser pack would ship and install silently.
- **Fix.** `scripts/policy_gate.py` compares both packs with the base commit in the required `policies` job and fails on any loosening (on_no_match, removed or changed block rules, block turned allow, new or wider allow rules, lists that gained entries, removed block tests) unless `policies/CHANGES.md` names the item in the same change. `policies/PACK.sha256` pins both packs; `packs_match_their_pinned_hashes` fails the build otherwise. The signed move report and diagnostics carry the pack hash, and a mismatched installed pack names both hashes.
- **Regression check.** `policy_gate.py --self-test` (13 cases), a manual run that added `drive.file.delete` to `drive_methods` (failed, then passed with a CHANGES.md line), `lib::pack_tests::packs_match_their_pinned_hashes`.
- **Lesson.** A safety net in a file needs its own tripwire: pin its hash and diff its meaning, not just its syntax.

### F-140 · The Console status panel showed the word "null" when no next run was set
- **Trigger.** B8b screenshots: the panel read "MOVE 4 of 10 moved null".
- **Cause.** The panel passed `null` for an empty slot to `replaceChildren`, which turns it into the text "null" (unlike `el()`, which skips it).
- **Fix.** Empty slots are filtered out before `replaceChildren`.
- **Regression check.** Desktop smoke: the text around the Console has "Not built" and no "null".
- **Lesson.** DOM methods stringify what they are given; only our own `el()` skips nulls.

### F-139 · In a long chat the newest card (an Approve request) sat below the message box, out of sight
- **Trigger.** B8b screenshots: the large-move card was cut off under the message box.
- **Cause.** The Console box had only a minimum height, so the chat grew with its messages and the window scrolled instead of the thread. "Scroll the thread to the end" then did nothing, and the newest card ended up below the fold.
- **Fix.** The Console box has a fixed height (window height minus the header, at least 420 px), its grid row and the chat pane may shrink, and the thread scrolls inside it. On narrow windows the chat list takes its own row above the chat.
- **Regression check.** Desktop smoke: with a long chat the thread scrolls and the request card's bottom is inside the thread and the window (failed before the fix).
- **Lesson.** A "scroll to the end" needs a box that actually scrolls; give it a height.

### F-138 · File and folder names always went to the agent's model provider, with no option and no plain notice
- **Trigger.** Gap SE-7: "Names go to the model provider; no option".
- **Cause.** `list_folder` and the scan result gave the agent each item's name, and the selection helper sent names too. That is what lets the agent pick "the Tax folder", but some people and companies may not send names to a hosted model at all, and nothing in Setup said they leave the machine.
- **Fix.** A Private names setting (`settings.json` `private_names`; Setup, Settings › Agent, `swytchdrive settings --private-names on|off`). With it on, tool rows carry `ref`, `kind` (folder, image, pdf, google_doc…), size and ownership, never a name, and the selection helper refuses with a pointer to Scan. The tool description tells the agent to refer to items by ref and kind. Setup and Settings now carry one line on what the model sees (messages, account emails, counts, sizes, names unless Private names) and what never reaches it (keys, tokens, file contents). The switch applies on the agent's next tool call.
- **Regression check.** `mcp::tests` rows test (private rows have no `name` and no name text), `settings::tests::defaults_until_saved_then_kept` (switch kept across other changes), red team "Private names: the agent gets refs, kinds and sizes, never a name" (a hostile name and a PDF name stay out of both levels), desktop smoke "Private names switch and what-the-agent-sees disclosure" plus the Setup disclosure check.
- **Lesson.** Say what leaves the machine in the place where the person turns the feature on, and give them a way to send less.

### F-137 · The agent could call tools in a loop, and an approval card did not show size or what changed since the last plan
- **Trigger.** Gap SE-6: "Summary card only; heavy tools can be called in a loop".
- **Cause.** The tool server answered every call, so a confused model or a prompt injection could run scans, drafts and requests without end. The move request held a one-line summary, so a plan swapped between two requests looked the same, and a 2 TB move needed the same single tap as a 2 MB one.
- **Fix.** `agent_guard.rs`. Each message from the person (`chat::agent_chat`) gives the agent 40 tool calls, of which 8 may change something (counted when they succeed); past that the tool answers "budget used up, tell the person what you found". Without a new message (a gateway started outside the app) the budget refills after 15 minutes. The move request now carries items and bytes left, `large` (over 10 GB or 10,000 items) and `changes` against the last plan the person started (added and removed items and bytes). Starting a move (app and CLI) records that plan as keyed hashes of item ids with sizes in `last-started-plan.json`: no names, no Drive ids. `MoveRequest::approve` refuses a large move without the second confirmation, so the check does not depend on the window; the card shows the changes and opens a "Start a large move?" dialog.
- **Regression check.** `agent_guard::tests::a_turn_has_a_call_budget_and_a_smaller_write_budget`, `a_request_shows_what_changed_since_the_last_started_plan` (no names or ids on disk), `large_means_over_ten_gigabytes_or_ten_thousand_items`, `mcp::tests::approval_needs_the_exact_saved_plan` (large needs the second confirmation; a refused Approve keeps the card), red team "one turn is capped at 40 tool calls and 8 changes", desktop smoke "large agent move shows the plan diff and needs a second confirmation".
- **Lesson.** A limit the agent can see and explain ("budget used up, report back") stops a loop without breaking the conversation; put the hard check in core, not in the button.

### F-136 · The agent ran with the person's full rights and its tool server needed the passphrase and data folder
- **Trigger.** Gap SE-3: "Agent runs with full user rights; no sandbox (no bwrap or Landlock)".
- **Cause.** Hermes started SwytchDrive's tool server as its own child, so the gateway was given `SWYTCHDRIVE_HOME`, `SWYTCHDRIVE_PASSPHRASE` and the session bus (the keychain). Hermes and any plugin it loads could read the data folder, `~/.swytchcode` and the keyring files directly.
- **Fix.** `sandbox.rs`. The app serves the tools itself on a Unix socket in a new 0700 folder (socket 0600, peer uid checked), each connection on its own thread, marked as the agent for busy messages. The agent's tool command is `<app> mcp --socket <path>`: a byte bridge that opens no state and refuses any other socket path. The gateway gets none of SwytchDrive's variables, Swytchcode's token or the session bus. Where bubblewrap works, the gateway runs under it with the data and config folders, `~/.swytchcode`, keyrings, kwallet, `.gnupg`, `.ssh` and the runtime folder replaced by empty folders, and only its own home and the socket folder bound back; network stays on. Before it says "sandboxed", the app runs a shell in the same sandbox and checks that a marker in the data folder and the passphrase are gone. A shell that never starts (Ubuntu 24.04 and later restrict unprivileged user namespaces through AppArmor, as on GitHub's runners and the demo VM) is reported as "bubblewrap cannot start here", not as a leak. Settings › Agent shows Sandboxed or Not sandboxed with the reason. Without bubblewrap (the container images, Windows, macOS) the bridge and the clean environment still apply. Non-Unix builds keep the old child server.
- **Regression check.** `sandbox::tests::the_tool_socket_is_private_and_serves_each_connection`, `the_tool_server_answers_over_the_socket` (real `mcp::serve`), `the_sandbox_hides_the_data_folder_and_secrets` (runs bubblewrap where available, as on the build machine), `private_paths_cover_state_and_skip_nested_or_missing_ones`, `assistant_setup` profile test (bridge args, empty env), desktop smoke "agent lock-down status in Settings".
- **Lesson.** Give the agent a socket, not your environment: once the tools live in the app, the agent's process needs nothing secret, and a sandbox can take the rest away.

### F-130 · Local state used one key forever, and a sealed row or file could be swapped for another without the decryption failing
- **Trigger.** Gap SE-2: "AEAD without associated data, one key forever (`vault.rs:151`)".
- **Cause.** Every local blob (SDV1) was XChaCha20-Poly1305 with no associated data under one keychain key that never changed. A row of one plan copied into another plan, or a chat file renamed to another chat, still decrypted; the only defence was the JSON content. Headless machines sealed state with the passphrase key directly, so they had no data key to rotate.
- **Fix.** New format SDV2: key id (8 bytes, from a hash of the key) and associated data `SDV2 ‖ key id ‖ purpose`, where the purpose names the file kind and, for job rows, the job id and row number. Every writer passes its purpose (`vault::lock_for`). Headless machines now keep a random data key as a passphrase-sealed secret file, like the keychain on desktops. `swytchdrive keys` shows the key id; `keys rotate` (and Settings › Data › Rotate data key) makes a new key, keeps the old one under its id, checks that every state file opens, then rewrites scan, plan, chats, presets, rules and mail state with the new key. The audit log is not rewritten: its hash chain covers each encrypted line, so its lines keep opening with the retired key. SDV1 files from earlier versions still open and become SDV2 on their next save. The shareable seal format (SDS1) is unchanged.
- **Regression check.** `vault::tests::a_file_opens_only_for_its_own_purpose_and_unchanged`, `vault::tests::rotation_makes_a_new_key_and_older_files_still_open` (including an SDV1 keychain file after two rotations), `keys::tests::rotation_rewrites_state_with_the_new_key_and_everything_still_opens` (a file that doesn't open stops rotation before the key changes), `vault::tests::files_from_earlier_crate_versions_still_open`, e2e "keys rotate" block, desktop smoke (Settings › Data).
- **Lesson.** Encrypting a file is half the job; also bind it to where it belongs, and give the key an id from the start so it can be changed later.

### F-129 · Telegram approvals and remote agent gateways negotiated only classical TLS key exchange
- **Trigger.** Gap SE-1: "Telegram approvals use `ureq` 2 on rustls with `ring`, classical TLS only".
- **Cause.** ureq's default TLS setup is rustls on ring, which offers X25519 and NIST curves only. Object storage (reqwest) already used aws-lc-rs, so the post-quantum hybrid was there for S3 but not for Telegram or an agent gateway on another host.
- **Fix.** `tls.rs`: one shared rustls client config on aws-lc-rs, whose default groups put X25519MLKEM768 first, with the webpki root store. `approve.rs` and `agent.rs` build their ureq agents from it. No new crypto crate: rustls, aws-lc-rs and webpki-roots were already in `Cargo.lock`. ureq 3 was not taken because it has no per-read timeout, which the agent's stream needs to notice a stalled gateway.
- **Regression check.** `tls::tests::a_request_negotiates_x25519mlkem768`: a local rustls server that accepts only X25519MLKEM768 answers a request made with our config (test CA and key in `testdata/`, trusted nowhere else). `tls::tests::the_default_setup_offers_the_post_quantum_hybrid_first`.
- **Lesson.** Check every client in the binary, not just the main one: the default of the smallest dependency decides what goes on the wire.

### F-128 · CI test job failed on main because the runner's Microsoft apt source answered 403
- **Trigger.** `test` on main after B7b merged: `apt-get update` failed with "packages.microsoft.com … 403 Forbidden … is no longer signed" (exit 100). Every other job passed with the same packages.
- **Cause.** GitHub's Ubuntu runners ship a `microsoft-prod` apt source. We install nothing from it, but one failing source fails the whole `apt-get update`.
- **Fix.** Every CI step that runs `apt-get update` removes `/etc/apt/sources.list.d/microsoft-prod.*` first. Packages come only from Ubuntu's archive, which was already the case.
- **Regression check.** The CI jobs themselves.
- **Lesson.** Don't let a package source you don't use decide whether the build runs.

### F-127 · A move paused at Google's daily copy limit stayed paused until someone came back and pressed Resume
- **Trigger.** Build plan B7a row ("time left and automatic pause and resume across days") and B6b row ("resumed from item N").
- **Cause.** F-122 stopped the run before the limit and printed the resume time as text only, so neither the app nor the CLI could act on it, and a resumed run did not say where it picked up.
- **Fix.** The pause is a typed error (`job::DailyLimit { dest, until }`) with the same E-212 text. The app sends it as its own event: the Move screen shows when it goes on in local time, starts again by itself a minute after the window reopens while the app stays open (the plan was already approved; Telegram still asks if it is on), and has "Don't start by itself". `swytchdrive move --wait` sleeps until then and goes on; Ctrl-C still stops at once. A resumed run says "Resuming from item N of M" (CLI) or "Resumed from item N" (app). Nothing starts after the app or the terminal closes: no background service was added.
- **Regression check.** `job::tests::the_daily_limit_pause_is_typed_so_callers_can_resume_on_time`, e2e daily-limit block (resume names its item; `move --wait` waits, Ctrl-C stops it, no extra copy), desktop smoke (pause notice, automatic start, cancel, resumed-from text).
- **Lesson.** If a message tells a person to come back at a time, the program can usually keep that time itself; give the time to the code as data, not only as text.

### F-126 · A spec could ask for delta runs, but Drive refused them, so keeping B in step meant copying everything again
- **Trigger.** Build plan B7b (delta pass).
- **Cause.** `schedule: delta` was valid in the spec, but `plan --spec` refused it for Drive. The plan doc's first choice was Drive's changes feed (`changes.getStartPageToken`, `changes.list`); whether the Swytchcode catalog has those methods could not be checked from the build machine (swytchcode.com's catalog and `swy get` are not reachable there), so the fallback in the plan applies: a rescan compared with the last run.
- **Fix.** Scans keep Drive's `modifiedTime`. A plan from a delta spec whose last run from the same spec finished leaves out every file that run copied with the same content (md5, or size and modified time for Google files), and everything it handed over by transfer (B owns the file, so its changes are B's). New and changed files go into the same root and folders in B (folders are reused, not made again); an earlier copy of a changed file stays, since nothing is replaced. With nothing new it says so and saves nothing. A finished run records when, and `swytchdrive spec` and the Agentic status panel show when the next run is due, with Scan for changes. Runs are never started unattended: each still needs the Start confirmation.
- **Regression check.** `draft::tests::a_delta_plans_only_new_and_changed_files_and_reuses_bs_folders` (md5 edit, Google file edit, new file, transferred file seen again, delta after delta), e2e delta block (2 files, then 1 edit and 1 new file: 4 files, no new folders, then "Nothing new or changed"), desktop smoke (next run shown, then due with Scan for changes).
- **Lesson.** When the better API can't be confirmed, ship the plain method that needs no new permission, and write down which one is running.

### F-125 · A crash during a mail import could leave a whole email in the clear on disk
- **Trigger.** Build plan B7b ("Gmail temp files sealed with the vault").
- **Cause.** A raw email is too big for one argument, so it goes to swy as a private temp file (0600, removed when the call returns). swy reads the file itself, so it can't be sealed; but a crash, kill or power cut between writing it and the end of the call left it behind for good.
- **Fix.** The first body file a process writes sweeps the project folder for other processes' `.body-*` files older than the longest call (the swy timeout plus a minute) and removes them. The mail state itself was already sealed (`mail.sdv`, journal lines sealed).
- **Regression check.** `swy::tests::bodies_left_by_a_crashed_process_are_removed_ours_are_kept`.
- **Lesson.** Anything removed "after the call" needs a second path for when the call never ends.

### F-124 · A spec could set one method for the whole move, though the Plan screen allowed one per folder
- **Trigger.** Build plan B7a (per-folder method).
- **Cause.** Plans built from Scan could give a folder its own method (`--method <id>=…`), but the spec had only `method`, so the wizard, the agent's `draft_spec` and `plan --spec` could not say "transfer Photos, copy the rest", and the spec Approve binds to was less exact than the screens.
- **Fix.** The spec has an optional `methods` map (Drive folder id to copy or transfer), Drive to Drive only, at most 200, checked as Drive ids; it is left out when empty, so older specs keep their hash. `plan --spec` builds with the nearest folder's method and refuses a folder that isn't in the scan. The summary says how many folders have their own method. The wizard's Rules step lists the top folders under "A different method for some folders". The JSON Schema (and so the agent's tool) has the field.
- **Regression check.** `spec::tests::a_folder_can_have_its_own_method_and_older_specs_keep_their_hash`, refused cases in `unknown_fields_and_unsafe_rules_are_refused`, the schema test, e2e (2024 transfers inside a copied Photos), desktop smoke (wizard saves `methods`, "As above" drops a folder).
- **Lesson.** The thing a person approves should be able to say everything the screens can.

### F-123 · A spec with conflicts "skip" was refused for Drive, so moving a folder again copied everything again
- **Trigger.** Build plan B7a (conflict rule from the spec).
- **Cause.** Each move copies into its own new folder in B, so names never clash, and "skip" had no meaning for Drive; `plan --spec` refused it. Running a second move over the same folder (to catch what the first missed) made a second copy of every file.
- **Fix.** For Drive, "skip" means: leave out a file B already has a copy of from an earlier SwytchDrive move. At the start of a run the mover lists B's own files once, reading only our private source tag, and marks matching copies Skipped with the reason. This job's own copies never count, so a resume is unchanged. The wizard's wording and the schema say what it does.
- **Regression check.** `draft::tests` (skip accepted), e2e conflicts skip block (copy 2024, then a spec for Photos with skip copies only a.jpg; verify passes).
- **Lesson.** A setting the engine can't honour should be refused, as it was; once it can, define it in the provider's own terms and say so where people pick it.

### F-122 · A big copy ran into Google's 750 GB a day limit with no warning, and Google's refusals looked like ordinary rate limits
- **Trigger.** Build plan B7a; the real move is about 200 GB but the engine is meant for bigger ones.
- **Cause.** Google lets one account upload or copy 750 GB a day (My Drive and shared drives together) and copy no single file over 750 GB. Ownership transfers don't count. Nothing in the plan said how long a big copy takes, and once over the limit every copy failed with the same 403 as a per-minute rate limit, so the mover kept retrying.
- **Fix.** Plans count copy bytes and the days they need at 750 GB a day; the CLI, the Plan screen and the agent's plan summary show it, and a copy of one file over 750 GB is skipped with the reason (transfer it instead). The mover keeps its own budget for B: copies that landed in the last 24 hours (each entry records when) plus copies in flight. A copy that would cross the limit is not started; the move pauses with E-212 and the time it can resume. Copies made outside this job are not counted.
- **Regression check.** `plan::tests::copies_count_against_googles_daily_limit_and_a_too_big_file_is_skipped`, `job::tests::copies_wait_at_googles_daily_limit_and_say_when_they_can_go_on`, e2e daily copy limit block (900 GB plan: 2 days, one copy, E-212 with a resume time, a second run copies nothing), desktop smoke (Plan shows the days).
- **Lesson.** When a provider has a hard daily cap, count against it yourself; its error won't tell you which limit you hit.

### F-121 · The Drive job rewrote its whole sealed file every 500 items
- **Trigger.** Build plan B7a ("Drive plan moves to SQLite").
- **Cause.** The job was one sealed JSON snapshot plus a journal. Every 500 items the whole snapshot was sealed and written again under the workers' lock: on a 200,000-item move that is about 400 full rewrites of a file tens of MB in size, and the window read the snapshot and replayed the journal on every view.
- **Fix.** The job is `job.db`, SQLite with a `head` row and one row per entry, each sealed with the vault (SDV1) as before, so names, ids and emails stay encrypted at rest without SQLCipher. One step is one row in one transaction (synchronous FULL, rollback journal, so no side files); a full save is one transaction, so readers see the old job or the new one. A plan from an earlier version is read once (journal replayed up to a torn line), written to `job.db`, and its old files removed. A row that fails to decrypt is refused, not skipped.
- **Regression check.** `job::tests::an_old_plan_converts_once_and_each_step_is_one_sealed_row` (conversion, one row per step, no email in the clear, a changed row refused), `job::tests::a_big_job_saves_loads_and_steps_within_budget` (200,000 items; release on one core: about 1.4 s to save, 0.5 ms a step, 0.5 s to load), e2e.
- **Lesson.** Store state at the grain it changes. Encrypting per row kept the privacy promise and made each write small.

### F-120 · Every item of a move recounted the whole plan for its progress event
- **Trigger.** B7a budget work on a 200,000-item plan.
- **Cause.** Each worker, when it claimed a file, counted every entry to build the progress event, under the lock the other workers wait on. On a big move that is quadratic: 200,000 items meant 40 billion entry checks, all serialised.
- **Fix.** Progress is reported at most every 250 ms (and always at the end); the window and the agent see the same counts, a little less often.
- **Regression check.** Desktop smoke and e2e progress checks; the B7a budget test.
- **Lesson.** Anything inside a per-item loop must cost O(1) per item, or be rate limited.

### F-119 · The Move screen showed no speed or time left, nothing said what it waited on, and a finished move went unnoticed
- **Trigger.** Gap register v2, build step B6b.
- **Cause.** Move showed done, failed and held counts only. Time left existed on the Agentic status panel but not where the move runs, and a move that stalled on Google's rate limits or on held approvals looked the same as one that was working. A long move needs the window open to learn it ended.
- **Fix.** Move shows speed (items per minute over the last 10 minutes) and time left from the same estimate as the status panel, and one line on what it waits on: held approvals, or no item finished for a minute or more (E-108, it retries by itself). It repaints every 15 s from local state, no IPC. Desktop notifications use the webview's own Notification API (no plugin): approval needed, finished, paused, stopped. Permission is asked from the Start or Resume click, they fire only when the window is not focused, and they carry counts only, never file names or error text.
- **Regression check.** Desktop smoke B6b block: speed and time left from synthetic progress with a shifted clock, the stall line with E-108, the waiting line, no notification while focused, notifications on approval and finish with counts only, and a failure notification without the error text.
- **Lesson.** Progress the person can't see from where they are isn't progress to them. Show it where the work runs, and say what it waits on.

### F-118 · Errors were raw text with no code and no next step, worded differently by the CLI, the app and the agent
- **Trigger.** Gap register v2, build step B6b.
- **Cause.** Each surface printed the underlying error string. Common failures (session expired, quota, a key missing, a plan changed since review) gave no fix, and support had nothing short to ask for.
- **Fix.** `core::errors` holds one catalogue of 28 codes (E-101 to E-402: Swytchcode and Google, plans and moves, specs and config, the assistant), each with a plain fix. The CLI, the app and the agent's tool errors all go through `errors::explain`, which adds one `E-xxx: fix` line to the original message, once. `swytchdrive errors [CODE]` lists or explains them, and `docs/ERRORS.md` is the same table.
- **Regression check.** `errors::tests::codes_are_unique_and_documented` (every code has a row in docs/ERRORS.md), `errors::tests::real_messages_get_their_code_once`, e2e errors block (a bad spec ends with E-303, `errors E-204`, all codes listed, an unknown code refused).
- **Lesson.** An error is for the person who reads it. Say what to do next, in the same words everywhere.

### F-117 · The e2e check that Drive IDs never reach the assistant failed when a random job id contained "f1"
- **Trigger.** e2e while building B6b.
- **Cause.** The check searched the assistant's scan JSON for the fixture IDs `rootA` and `f1` as plain substrings. The job and scan ids are random hex, so about one run in sixteen had "f1" inside an id.
- **Fix.** The check removes the job and scan ids first and matches whole words only.
- **Regression check.** tests/e2e.sh assistant scan block.
- **Lesson.** A "must not contain" check on random data needs word boundaries, or it fails at random.

### F-116 · The window could not write a spec, and Agentic showed nothing about what was set up or running
- **Trigger.** Gap register v2, UX-1 and UX-2 (B6a).
- **Cause.** Only the CLI and the agent could save a migration spec. Manual had no way to describe a move except ticking folders in Scan, and Agentic was a bare chat: the spec, the plan and the move's progress were on other screens.
- **Fix.** Console is the home of both views, picked with an Agentic/Manual switch in the header (hidden without an assistant). Manual draws a 5-step wizard (Source, Destination, Scope, Rules, Review) that saves the spec through the same parser as the CLI and the agent; Review shows the one-line summary and hash, and Build plan calls `draft::from_spec` with the reviewed hash (a spec changed elsewhere since is refused). The Plan screen shows a spec plan as built, without the per-folder method controls. Agentic shows a status panel above the chat: spec name and hash, the plan and whether it came from this spec, and the running move with time left (one estimate, from the last 10 minutes of progress). The app's file watcher now also watches `spec.json`, so a spec the agent saves shows at once; no polling. App scans are now saved encrypted like the CLI's, so a spec plan builds from the scan the person just saw.
- **Regression check.** `readiness::tests::the_signature_moves_when_a_watched_file_changes` (spec), desktop smoke B6a block: wizard steps, names as text, read back refused for Drive, saved spec JSON, Build plan with the hash, Plan shows "From spec", status panel and a spec saved by the agent.
- **Lesson.** Two views of one thing should read one file. Then they can't disagree.

### F-115 · The container and desktop images stopped building after the spec schema arrived
- **Trigger.** CI image and desktop jobs on the B5b branch: `couldn't read crates/core/src/../../../docs/schema/migration-spec.v1.json`.
- **Cause.** The agent's `draft_spec` tool and a spec test compile the schema in with `include_str!`, but `.dockerignore` leaves all of `docs/` out of the image build context. `cargo test` on the runner has the whole checkout, so only the image builds failed.
- **Fix.** `.dockerignore` lets `docs/schema` back in. The schema stays one file, read by docs, tests and the agent tool.
- **Regression check.** CI image (amd64, arm64) and desktop jobs build.
- **Lesson.** A file a build compiles in must be in every build's context; check `.dockerignore` when adding `include_str!`.

### F-114 · Switching between Agentic and Manual changed how a plan moves files
- **Trigger.** Found while building B6a.
- **Cause.** F-102 stored the Agentic/Manual view in `S.mode`, the same field the Plan screen reads for its method (copy or transfer). The view's value replaced the method's default "copy", so a plan built from the screens asked for ownership transfer unless the person picked Copy again, and resetting a selection switched the view to Agentic.
- **Fix.** The view lives in `S.view`; `S.mode` is only the plan method and starts as copy.
- **Regression check.** Desktop smoke: after load the method is copy and the view agentic, and switching to Manual leaves the method as copy.
- **Lesson.** One name, one meaning. A field that two features share is a bug waiting for the second feature.

### F-113 · Storage keys could only come from environment variables, and a key typed into the chat went straight to the agent
- **Trigger.** Gap register v2, SE-4 (B5c).
- **Cause.** Saved endpoints held no keys on purpose, but the only other place for them was `SWYTCHDRIVE_<NAME>_ACCESS_KEY_ID` in the environment, which a desktop user can't set. Nothing stopped a person pasting a key into the agent chat, and the agent was told to send people to Settings for keys.
- **Fix.** Keys for a saved endpoint go to the keychain (passphrase vault when headless) as `endpoint-swytchdrive-<name>-access-key-id` and `…-secret-access-key`, and win over the environment. The agent asks with one `endpoint_keys` field in `ask_person`; the app draws two masked inputs, saves them itself and the agent only hears "saved in this computer's keychain". The account form and `swytchdrive objects keys NAME [--forget]` (stdin, two lines) use the same store. Chat text is redacted before it is shown, saved or sent: AWS key ids and secrets, PEM private keys, and common API tokens (OpenAI, GitHub, GitLab, Slack, Google) are replaced, and the chat says a key was taken out and points to the key card. `list_setups` shows only whether keys are saved.
- **Regression check.** `endpoints::tests::keys_go_to_the_vault_and_beat_the_environment`, `redact::tests`, e2e `ask_person` endpoint_keys checks, desktop smoke key card and pasted-key blocks, red-team script.
- **Lesson.** If the safe path needs a terminal, people take the unsafe one. Give secrets their own field and keep them out of the conversation entirely.

### F-112 · A spec could be saved but nothing built a plan from it, and the agent could only pick a list of folders
- **Trigger.** Gap register v2, AR-2 and AR-5 (B5b).
- **Cause.** The plan-saving steps (local rules, accounts, space, lease, half-done move, rule revision) were written out in the CLI and again in the agent tools, and neither knew about specs.
- **Fix.** `core::draft` holds those steps once (`prepare`, `Prepared::save`, `exclude`), used by `swytchdrive plan`, the agent's `draft_copy_plan` and the new `draft::from_spec`. `swytchdrive plan --spec` builds the Drive plan the saved spec describes: scope ids must be in the scan, excluded folders and everything in them are skipped, `max_items` is a hard cap, and the connected accounts must be the spec's. The job records the spec fingerprint and Approve's fingerprint includes it (plans without a spec keep the old fingerprint). Agent tools `get_spec`, `draft_spec`, `plan_from_spec`: the agent names Drive folders by scan refs and sees refs back, so Drive ids still never leave the machine; `plan_from_spec` needs the current spec hash and copies only (ownership transfer stays the person's choice); the Approve card starts with the spec's name. Not built yet, and refused with that message: Drive conflicts "skip" and delta schedules (B7), object storage plans from a spec (use `swytchdrive objects plan`).
- **Regression check.** `draft::tests` (exclusion subtree, refused parts), `approve::tests::approval_binds_the_spec_and_leaves_plans_without_one_as_they_were`, e2e MCP block (ids refused in scope, unknown field, refs round trip, stale hash, card names the spec) and pilot block (`plan --spec` bound, folder excluded, wrong account refused), red-team script.
- **Lesson.** Write a sequence of safety checks once; a second copy drifts.

### F-111 · The pilot script passed a move that left a file failed
- **Trigger.** Building B5b: the e2e pilot pointed the fake Swytchcode at the wrong list folder, one file failed, and the pilot still printed PASS for Move and Verify.
- **Cause.** `swytchdrive move` and `verify` exit 0 when files are left to retry ("run move again"), which is right for a person at a terminal but not for a pass/fail check.
- **Fix.** The pilot adds "Every item copied and verified": done must equal total with nothing failed, read from diagnostics counts. The e2e pilot uses its own list folder.
- **Regression check.** e2e pilot block requires that step to pass.
- **Lesson.** A check script must test the outcome, not the exit code of a command built for retries.

### F-110 · Each screen, the agent and the CLI described a move in their own way, so nothing could say exactly what a person approved
- **Trigger.** Gap register v2, AR-2 (Critical).
- **Cause.** Source and destination were fixed as Drive A and B, scope was a list of ids passed to `plan`, and the method, conflict and check choices lived in flags, the window and the agent's draft separately.
- **Fix.** `core::spec::MigrationSpec` v1: source and destination (a Google account or a saved endpoint), scope (include, exclude, item cap), method (copy or Drive-to-Drive transfer), conflicts (keep both or skip; no overwrite exists), verify level and schedule (once or delta). Serde with `deny_unknown_fields` plus `check()` is the validator: same place on both sides, transfer outside Drive, read-back for Drive, hidden characters, `..` prefixes and more than 200 scope entries are refused. The SHA-256 fingerprint is taken from the typed value, so defaults and spelling don't change it. Saved as `<data>/spec.json` (0600, unique temp file, re-checked on load). `swytchdrive spec [--set FILE|-] [--check FILE|-]`; diagnostics show only kinds and the hash. JSON Schema and two examples in docs/schema, tested against the type.
- **Regression check.** `spec::tests` (defaults, 12 refused specs, object prefixes, fingerprint stability, private file, schema names every field and the examples parse), `diagnostics::tests`, e2e spec block.
- **Lesson.** One typed document with one hash is what approval can bind to.
- **Next.** Plans built from the spec and Approve bound to its hash come in B5b.

### F-109 · A bug report had no safe way to say what version and state a device was in
- **Trigger.** Gap register v2, BE-12.
- **Cause.** People pasted screenshots or whole logs, which carry emails, file names and paths.
- **Fix.** `swytchdrive diagnostics [--out FILE]` and Settings → Device → Export diagnostics write one JSON file: app and swy versions, OS, agent and mode, plan state and counts, background jobs, busy holder and audit integrity. No emails, paths, file names or tokens.
- **Regression check.** `diagnostics::tests::diagnostics_carry_no_personal_data`.
- **Lesson.** Decide what a support file holds field by field; never dump state.

### F-108 · Nothing could prove later what a move did, or that a report was not edited
- **Trigger.** Gap register v2, BE-9.
- **Cause.** `report` printed a full JSON dump with file names and no signature, so a reader could not tell an edited copy from the original.
- **Fix.** `swytchdrive report --out FILE` and Verify → Signed report write a `swytchdrive-move-report/1` body (counts, plan fingerprint, both emails, audit head; no file names) signed twice: ML-DSA-65 (FIPS 204) and Ed25519, from one 64-byte device seed kept in the OS keychain (or the passphrase vault when headless). `report --verify FILE [--signer LINE]` checks both signatures and, if given, the expected signer; `report --signer` prints this device's signer line. The old full dump stays as `report --full`.
- **Regression check.** `report::tests::a_signed_report_checks_out_and_any_change_breaks_it`; e2e signs a report, verifies it, checks no file name is inside and catches an edited copy.
- **Lesson.** Sign with a post-quantum and a classical key together until both are proven in the field.

### F-107 · A removed or edited audit line could not be noticed
- **Trigger.** Gap register v2, SEC-4 (first noted in the Dec 16 gap register).
- **Cause.** The audit log was plain JSON lines; deleting or editing one left no trace.
- **Fix.** Each new line carries `prev`, the SHA-256 of the line before it (`genesis` for the first), written under a file lock. `swytchdrive log --verify` and Audit → Check integrity report lines, lines from before the chain, breaks and the head hash. A torn last line from a crash is counted as unreadable, not as a break.
- **Regression check.** `audit::tests::the_chain_shows_a_removed_or_edited_line_but_not_a_torn_one`; e2e deletes one line and expects `log --verify` to fail.
- **Lesson.** A log that is evidence must show its own gaps.

### F-106 · Verify called Google Docs, Sheets and Slides checked although they have no checksum
- **Trigger.** Gap register v2, BE-3 (first found Dec 16, job.rs).
- **Cause.** Google's own file types have no md5, and verify passed any copy whose size matched or was missing.
- **Fix.** For a copy with no checksum, verify also requires the same file type on both sides, and counts such items apart (`no_checksum`). The CLI and the Verify screen say how many passed items are Google files checked by name, type and size only.
- **Regression check.** `job::tests::copies_without_a_checksum_are_checked_for_type_and_counted_apart`; desktop smoke checks the note.
- **Lesson.** Say how strong each check was, not only that it passed.

### F-105 · The streamed-reply test failed now and then with "Connection reset by peer"
- **Trigger.** `agent::tests::a_streamed_turn_collects_the_reply_and_reports_each_step` failed in CI on PR 56 (passes here, 30 of 30, and 10 of 10 on one CPU).
- **Cause.** The test's fake gateway did one `read`, wrote its answer and dropped the socket. When the request arrived in more than one piece, unread bytes were left, and closing a socket with unread data sends a reset; the client could see it before the answer.
- **Fix.** The fake gateway reads the whole request (headers and Content-Length body), answers, shuts its side and waits for the client to close. Test only; the app's code is unchanged.
- **Regression check.** The same test, repeated; CI on this PR.
- **Lesson.** A fake server must read everything it was sent before it closes.

### F-103 · The window polled for agent requests every 5 s, showed no agent health, and chat steps led nowhere
- **Trigger.** Gap register v2, AR-3, UX-3 and UX-5.
- **Cause.** The chat asked for the move request, policy proposal and form every 5 s while open, so a form could wait up to 5 s and a hidden chat still woke up. Whether the agent was running only showed after a message failed. Work items said "Ran Scanning account A" with no way to see the result.
- **Fix.** One app thread compares the sizes and times of the agent's request files, `bg/` and `settings.json` every 500 ms and pushes `agent-files` when they change; it tries the agent's port every 3 s and pushes `agent-health` on a change. The chat listens instead of polling and shows a dot ("Agent ready" / "Agent not running" with Start). A finished agent step is saved with its tool name (`Store::push_step`, plain identifier characters only) and the window links it to the matching screen.
- **Regression check.** `readiness::tests` (signature moves only for watched files), `chats::tests` (tool kept and cleaned), desktop smoke: a form arrives on `agent-files`, the dot follows `agent-health`, Start starts Hermes, "Open Scan" opens Scan.
- **Lesson.** The process that owns the files should say when they change.

### F-102 · Only the window knew which agent and mode were picked
- **Trigger.** Gap register v2, AR-6 (and the Dec 20 console review: mode in localStorage).
- **Cause.** The agent and mode were localStorage keys. The app could not tell at launch what to start, the CLI could not show them, and clearing site data reset them.
- **Fix.** `core::settings` keeps them in `<data>/settings.json` (0600, write-then-rename, unknown values refused on save and ignored on load). The window reads them before any screen draws and saves through `save_app_settings`; values from an older window move over once. CLI `settings` and `ready`; app commands `app_settings`, `save_app_settings`, `readiness`.
- **Regression check.** `settings::tests`, `readiness::tests`, desktop smoke (old localStorage values migrate; the mode switch saves to the app).
- **Lesson.** A preference that more than one process acts on belongs to the process that acts.

### F-104 · A background task's state file could be read empty while two writers saved it
- **Trigger.** The `test` job on main after F-100 landed: `bg::tests::a_task_runs_reports_and_finishes` failed with "Unreadable job file. EOF while parsing a value".
- **Cause.** Every save of a task wrote `<id>.tmp` and renamed it over `<id>.json`. The tool server and the worker can save the same task at the same moment; one truncated the shared temp file while the other renamed it into place, so a reader saw an empty file. It passed here by timing.
- **Fix.** Each save writes its own temp file (`<id>.<random>.tmp`), so a rename always moves a whole file.
- **Regression check.** `bg::tests::writers_racing_on_one_task_never_leave_an_empty_file` (4 writers, 800 saves, 400 reads); it fails with the old shared name and passes now.
- **Lesson.** Write-then-rename is atomic only if no one else writes the same temp file.

### F-101 · An Approve card or agent form from days ago still waited for a tap
- **Trigger.** Gap register v2, EH-3.
- **Cause.** Move requests, policy proposals and the agent's form were files with a time but no expiry.
- **Fix.** A request older than 24 hours is removed when it is read, so the card disappears and the agent must ask again. An unreadable time counts as expired. `audit::parse_rfc3339` reads the times the app already writes.
- **Regression check.** `mcp::tests::agent_requests_expire_after_a_day`; `audit::tests::dates_are_utc_rfc3339` round-trips times.
- **Lesson.** A pending approval needs an end date.

### F-100 · The agent's Drive scan ran inside one chat request and timed it out on a big Drive
- **Trigger.** Dec 19 review, bug 1 and architecture point 1 (gap AR-1).
- **Cause.** `scan_source` and `verify` did all their work before answering the tool call. A large Drive took longer than the chat's wait, the chat showed an error while the scan kept going unseen, and the agent never got the result.
- **Fix.** Both tools now start a background job and answer at once with a `job_id`. The job runs in its own detached process (`bg-run <id>`, own process group), so it outlives a restarted tool server. Its state file in `<data>/bg/` holds counts only. New tools `job_status` (waits up to 20 s per call, then gives progress or the result; a finished scan also returns the top level as before) and `cancel_job`. Only one job of a kind runs at a time; a job whose process vanished shows as interrupted. `status` lists recent jobs, `swytchdrive jobs [--cancel ID]` shows them on the command line, and the Hermes profile allows the two new tools (a test keeps the profile and the tool server in step).
- **Regression check.** `bg::tests` (run, one per kind, failure, interrupted, cancel, ids), e2e and the agent red-team suite poll the scan job to done; the e2e suite now runs pinned to one CPU in CI, and a 200,000-item plan has a time budget.
- **Lesson.** Long work never runs inside a request someone is waiting on.

### F-99 · An answer typed into the agent's form while it was still replying was never sent
- **Trigger.** Dec 19 review, bug 4 (gap UX-6).
- **Cause.** The form cleared itself and put the answer into the message box, but the box is disabled while the agent replies, so `send` returned early. The answer sat there until someone noticed.
- **Fix.** While the agent is busy, the answer is queued and the status line says "Your answer is queued and sends when Hermes finishes". It is sent as soon as the turn ends. Switching Swytchcode account drops the queue.
- **Regression check.** Desktop smoke: the form appears during a held reply, the answer is not sent while busy, then is sent once the reply ends.
- **Lesson.** Never hand input to a control that is disabled.

### F-98 · Any busy moment said "another SwytchDrive is running this move", even during a scan
- **Trigger.** Dec 19 review, bug 3 (gap AR-4).
- **Cause.** The writer lease knew only that it was held, not by what. Several app commands also replaced its message with a generic "Device busy".
- **Fix.** The holder writes what it is doing, when it started and who it is (the app, the CLI or the agent) into `writer.lock`. A refused writer now says, for example, "SwytchDrive is busy: scanning the source for the agent (the agent, 40 s so far)". App commands pass that text through, and the agent's `status` tool returns it in `busy` (null when free). Splitting the one lease into job, scan and settings locks comes with background jobs (gap AR-1).
- **Regression check.** `lease::tests::refusal_names_the_work_that_holds_the_lease`; e2e refusal from a foreign holder.
- **Lesson.** A lock's error must say who holds it and since when.

### F-97 · A hung Swytchcode call could wait forever and hold the writer lock
- **Trigger.** Dec 19 review, bug 2 (gap BE-2).
- **Cause.** Every `swy` call used `Command::output()`, which waits without limit. A network stall or an unexpected prompt kept the lease, so every other write waited too.
- **Fix.** One helper, `swy::output_within`, runs each call with a deadline and an empty stdin (a prompt fails at once instead of waiting for a terminal). `swy exec` gets 120 s (override with `SWYTCHDRIVE_SWY_TIMEOUT_SECS`, 10 to 3600); setup commands 60 s; `whoami` 20 s. On timeout the process is killed and reaped. A timed-out `exec` is recorded as "Outcome unknown" in the audit log, so the job's existing look-up-before-retry handles a write that may have landed. swy is one Go binary with no child processes, so killing it is enough.
- **Regression check.** `swy::tests::a_hung_command_is_stopped_at_the_deadline` and `output_within_keeps_output_and_feeds_stdin`.
- **Lesson.** Every external call needs a deadline. A call that can hang will, on the slowest machine.

### F-96 · Hermes worked for minutes with nothing to see, and Stop didn't stop it
- **Trigger.** Operator, 20 Dec: an agentic request took minutes and the Console showed only "Waiting for Hermes… 41 s". There was no way to see the steps or the thinking, and Stop waiting only hid the reply while Hermes kept going.
- **Cause.** The app asked for one finished answer (`stream` off, 300 s timeout), so everything Hermes did in between stayed inside the gateway. Hermes' API server already streams `hermes.tool.progress` (tool started/finished), `reasoning_content` and `hermes.status` events (checked in the Hermes v1.0.4 source).
- **Fix.** `agent::chat_stream` asks for a stream and reads it with the existing `ureq`: answer text, thinking and tool steps reach the window as `chat-live` events and show live in the chat (steps with a timer, a collapsible Thinking block, the answer as it is written; all as text, never HTML). The overall 300 s limit became a 120 s idle limit, so a long run that keeps reporting is never cut off. Stop sets a flag that ends the stream and closes the connection, which ends the gateway's run. Finished tool steps are saved in the chat as work items. A gateway that answers with plain JSON still works. Approval events from the gateway are ignored: approvals stay on SwytchDrive's own cards.
- **Regression check.** Core tests: SSE events parse into text, thinking and steps; a streamed turn from a local test server collects the reply and reports each step. Desktop smoke: steps, thinking and text show live; text with markup stays text; Stop calls `chat_stop` and frees the box.
- **Lesson.** A long agent run needs a heartbeat on screen, and Stop has to reach the thing that is running.

### F-95 · Chats vanished on reload and there was no chat history
- **Trigger.** Operator, 20 Dec: a reload wiped the Console conversation, older chats were nowhere, and the work done in a chat (checks, plans, approvals) was lost with it.
- **Cause.** The whole conversation was one object in the window's memory (`assistant.js`). Nothing saved it, the thread was cut to the last 20 messages after every reply, and Clear chat deleted it. The backend didn't know a chat existed, while the move request it showed was a file, so a reload could show an Approve card with no conversation around it.
- **Fix.** The app saves chats (`swytchdrive_core::chats`): one file per chat under `<data>/chats/<account>/`, encrypted with the machine key and replaced atomically. The account is the Swytchcode sign-in on this device (browser session, else the API key's workspace), hashed for the folder name, so each Swytchcode user sees only their own chats. `agent_chat` saves the question before asking the model (a reload while it thinks keeps it) and the reply after; on failure the question is taken back out. Checks, plan requests, Approve, Deny and policy activations are saved as the chat's work items. The Console has a Chats column: New chat, search (titles and message text), rename, remove, and the latest work item per chat. Swytchcode has no documented store for app data, so chats stay on this device for now.
- **Regression check.** Core tests: saved chats reopen after a restart and aren't readable on disk; another Swytchcode account sees none of them; ids and owners can't leave the chat folder; titles and search. Desktop smoke: send, reload, list, new chat, reopen, rename, search, remove.
- **Lesson.** Anything a person typed is data: it belongs in the core's store, not in the window.

### F-94 · A reload jumped to Move, and the chat failed after every restart
- **Trigger.** Operator, 20 Dec: after connecting the accounts, pressing reload opened Move instead of the screen in use. After restarting the app the console answered "Request failed" to every message, and a slow Hermes showed one line for minutes.
- **Cause.** Three things. (1) Start-up opened Move whenever a saved job had `done < total`, which every drafted plan has, including one Hermes drafted and nobody started. `Job::needs_resume()` already knew the difference, but the window never asked. The screen wasn't in the address either, so a reload always re-ran this guess. (2) The app stops the Hermes it started when it closes, but only Setup and Settings started it again. (3) Every chat failure became one generic line, so "Hermes isn't running" looked like a model problem.
- **Fix.** The screen is in the address (`#/plan`), and a reload returns to it; unknown routes fall back to the home screen. Start-up opens Move only when `resumable` (from `needs_resume`) is true; the Console shows "Resume on Move" for that case instead of taking over. A launch in Agentic mode starts a set-up Hermes in the background. The core names four failures (offline, timed out, key refused, usage limit) and the chat shows each with its own next step, with a Start button when nothing answers. A reload keeps the scan this app session already made.
- **Regression check.** Desktop smoke: drafted plan opens Connect, reload stays on Plan, a started move opens Move, an unknown route never leaves a blank page. Core test: a closed gateway port reads as offline.
- **Lesson.** Resume decisions belong to the core, which knows whether work began. A reload should never change where you are.

### F-93 · Settings had no structure and the shell was cluttered with a palette button, badges and a fixed "Hermes" label
- **Trigger.** Operator review, 20 Dec: settings felt unstructured, "Jump or ask · Ctrl K" did nothing useful, and the right side said "Hermes" even though the agent can be OpenClaw, ZeroClaw or another.
- **Cause.** Settings grew as four tabs with unrelated rows (Google sign-out, workspace Drive app and device details all under Connections) and one Save at the top that did nothing on two tabs. The palette only repeated the rail. The header carried a Policy pack link, a shortcuts button and an "Alt J" key hint; the rail carried 01-07 numbers and a Local session badge. The drawer used "Hermes" as a fallback title, placeholder and avatar.
- **Fix.** Settings is a category list (Accounts: Swytchcode account, Google accounts; Agent & governance: Agent, Policies, Approvals; This device: Data & privacy, Device) with a title, a one-line summary and Save only where something is saved. Old tab links (`connections`, `rules`, `assistant`, `local`) still open the right category. Palette, its Ctrl+K handler and CSS removed. Header: trail, step pills, Agent toggle. Shortcuts moved to Settings › Device and "?". The panel and Console say "Agent"; the provider name appears once under the panel title. Console lost its "Agentic" chip.
- **Regression check.** `tests/desktop_smoke.py`: Ctrl+K opens nothing, no jump button, the toggle reads "Agent", the panel names the provider once, Settings categories reach the Drive app, device details and shortcuts. Full smoke passed in Chromium.
- **Lesson.** Name the role, not the vendor. A provider name belongs where the person chose it, not on every surface.

### F-92 · Start fresh said "Not fully reset" for every connection and kept the old Hermes move card
- **Trigger.** Operator on the VM, 20 Dec: both accounts showed "Account unavailable" (Swytchcode answered 401), and Start fresh listed all four connections as not reset. A "TypeError: null is not an object" toast followed. Hermes still offered "Approve and start" for the old 10,973-item plan.
- **Cause.** Three things. (1) Without a working Swytchcode sign-in, `swy auth disconnect` can't reach its server, and its "[y/N]" prompt got no answer without a terminal. Start fresh counted each of those as a failure, so it could never finish. (2) The retry code read `ev.currentTarget` after an await, when it is already null. (3) The waiting move request (`agent-request.json`) outlived the accounts it named, and the chat showed it with no account connected.
- **Fix.** Disconnect answers swy's prompt. "Can't reach the server / not logged in / 401" removes the local copy (`--local`) and finishes with a note: Swytchcode keeps its copy until the next connect replaces it. Any other error is checked against `swy auth status`; a provider that is no longer listed counts as done. Start fresh also clears the waiting move request and the agent's open question. The dialog keeps its own button reference. The chat shows a move request only while both accounts are connected.
- **Regression check.** e2e: `reset` with swy offline clears this device and the stale request. Unit tests cover the error and status parsing.
- **Lesson.** A reset must finish on a broken connection; that is when people use it.

### F-91 · CI took about 15 minutes per PR, then ran again on main
- **Trigger.** Operator question, 20 Dec: "why is CI running twice, and so long?"
- **Symptom.** A PR took about 15 minutes, then the same code ran the full suite again (about 13 minutes) after it reached main. That is about 480 workflow runs in a week.
- **Cause.** Nothing was cached: every cargo job, and the four installer builds, compiled all dependencies from scratch. cargo-deny, s3s-fs, osv-scanner and govulncheck were compiled on every run. Re-signing commits for main gives them new ids, so GitHub saw new code. Windows and ARM installers (9-12 min) were built even for docs-only PRs. Security and container never cancelled stale PR runs.
- **Fix.** Rust dependency cache (Swatinem/rust-cache) and per-version tool caches, written only by main, tags and a new nightly run. The `plan` job skips a main push whose git tree a same-repo PR already passed (marker artifact `ci-passed-<tree>`; fork markers are ignored). Docs/tests/scanner-config PRs build only the linux-x64 installer. PR container builds read a Docker layer cache; published images are built with no cache. Stale PR runs are cancelled in every workflow.
- **Regression check.** Compare run times on the next code PR and the main push after it. Every required check still reports on every PR.
- **Lesson.** Cache by content, not by commit id. Signing a commit changes its id, not what it tests.

### F-90 · Demo viewer froze on Ctrl+Z and a LocalForward line broke the tunnel
- **Trigger.** Laptop run of `swytchdrive-demo`, 19 Dec. Ctrl+Z in Konsole, then a second run.
- **Symptom.** Ctrl+Z stopped the TigerVNC viewer: its window stayed open, white and unresponsive. The next run failed with `cannot listen to port: 6080`, so the Google sign-in browser never opened. The VM's hint had suggested `LocalForward 6080` in `~/.ssh/config`, and the stopped job still held that port. The launcher forced `ExitOnForwardFailure=yes`, so a forward it never asked for killed its own tunnel.
- **Fix.** The tunnel uses `ExitOnForwardFailure=no` and checks its own VNC socket (or browser port) itself. The browser view picks a free local port before connecting. The viewer runs in its own session, and the helper treats Ctrl+C, Ctrl+Z, hangup and kill the same way: it says what it got, closes the viewer and the tunnel, and exits. Without the helper the launcher does the same in shell. The browser view's tunnel closes on Enter, Ctrl+C or Ctrl+Z. On the VM, setup ignores Ctrl+Z so git or podman are never left stopped halfway, and it says so. The VM hint now recommends running the launcher on the client first.
- **Regression check.** `tests/demo_browser.py` "Ctrl+C, Ctrl+Z, hangup and kill close the viewer". `tests/vm_update.sh` checks the VM prints the Ctrl+Z note. Checked by hand against a real sshd with a busy `LocalForward 6080`: both keys close the viewer, the ssh master and the temp dir, on the VNC, no-helper and browser paths.
- **Lesson.** Every key a person may press in a launcher terminal needs a defined result. A stopped GUI looks exactly like a hung app.

### F-89 · Slow swy, keychain and file calls could still stall screens
- **Trigger.** Follow-up to F-88 after reproducing the freeze with the real app pinned to one CPU (`taskset -c 0`) and a fake gateway that answers after 40 s.
- **Symptom.** F-88 moved model calls off the command workers. Scan, accounts, verify, preflight, Gmail and setup still ran `swy` on them, with no time limit. Four such calls at once (plus the chat's 5 s polls) can use up every worker again. `has_token`, `clear_token`, `save_agent_key`, `settings_info` and `children` were plain `fn`, which Tauri runs on the window's main thread (keychain over D-Bus, decrypting files, building a plan over the whole scan).
- **Fix.** Every command now runs its work through `blocking()`. The only sync commands left spawn a thread or return constants. The chat shows how long it has waited and has a Stop waiting button that frees the box and drops the late reply.
- **Regression check.** Rust test `commands_never_block_the_window` fails if a command skips `blocking()` or does work on the main thread. Desktop smoke "slow reply: other screens work, Stop waiting frees the box and drops the late reply".
- **Lesson.** Test on the smallest machine you ship to. Four laptop cores hid this.

### F-88 · Whole app froze while the agent answered a chat
- **Trigger.** Agentic Console on the demo VM, 19 Dec: one message to Hermes, then "Waiting for the assistant…".
- **Symptom.** Nothing in the window responded: no screen in the rail opened, Settings and the 5-second checks for approval cards and the agent's form never came back. It stayed that way until Hermes answered or the 300 s request limit ran out.
- **Cause.** Tauri runs `async` commands on a Tokio runtime with one worker per CPU, and the VM has one vCPU. `agent_chat` made its blocking HTTP call to Hermes inside that worker, so every other command queued behind a turn that, in agentic mode, runs tools and can take minutes. A laptop with many cores hid it.
- **Fix.** The app starts its own command runtime with at least 4 workers (`runtime()` in `app/src-tauri/src/main.rs`). Model calls (`agent_chat`, `agent_pick`, `test_agent`, `studio_suggest`) run on the blocking pool through one shared `blocking()` helper, which setup already used.
- **Regression check.** App tests `a_blocked_command_does_not_stall_the_others` (fails with one worker) and `slow_work_runs_off_the_command_workers`.
- **Lesson.** Test on the smallest machine you ship to. Anything that waits on the network goes to the blocking pool.

### F-87 · Drive names could hide or reverse text in the app
- **Trigger.** 19 Dec audit, follow-up to F-84 for names that come from Google rather than the assistant.
- **Symptom.** A file named `invoice\u202Efdp.exe` showed as `invoiceexe.pdf` in Plan, Move, Verify, Approvals and the log. No script could run (`textContent` everywhere), but a person could approve the wrong thing.
- **Cause.** Names were shown exactly as Google returns them.
- **Fix.** `el()` in `app/ui/js/ui.js` shows bidi controls, zero-width spaces, line separators and tag characters as a visible code such as `⟨U+202E⟩` in text, titles and labels. ZWJ and ZWNJ are kept because Hindi and other Indic scripts and emoji need them. Stored names are unchanged.
- **Regression check.** Desktop smoke "hidden and direction-changing characters in names are shown, joiners kept".
- **Lesson.** Escape for the reader as well as for the parser.

### F-86 · Verify could write back a stale or replaced plan
- **Trigger.** 19 Dec audit, code review of the agent's `verify` tool and the app's Verify button.
- **Symptom.** Not reproduced live; found by reading. Both load the saved job, then `Job::verify` takes the writer lease. If a move saved progress, or the agent drafted a new plan, in that gap, verify saved its older copy over it. Lost progress means a resume would redo files; a replaced plan would be overwritten by the old one.
- **Cause.** The job was read before the lease and written after it.
- **Fix.** Inside the lease, `verify` reloads the saved job, refuses if it is a different plan, and works on the fresh copy.
- **Regression check.** Core test `verify_never_writes_back_a_stale_or_replaced_plan`.
- **Lesson.** Read and write under the same lock.

### F-82 · The agent's form picked answers for the person and asked accounts as plain emails
- **Trigger.** The operator reviewed the chat form screenshot: a choice was already selected, a region field offered "us"/"eu" (sample data from the smoke test), and an account could only be a Google email although SwytchDrive's engine supports S3, R2, OCI, S3-compatible servers and local folders.
- **Cause.** Choice pills pre-checked their first option. Account fields were `google_source` / `google_dest` only, so the agent would have had to invent provider fields itself.
- **Fix.** Choices start empty and are required. Account A or B is one field kind (`source_account`, `dest_account`) drawn by the app: **Use existing** (connected Google account, saved endpoints) or **Set up new**; then the account type (Google Drive, Amazon S3, Cloudflare R2, Oracle Cloud Object Storage, other S3-compatible, folder; Azure Blob and Google Cloud Storage listed as not yet), then that provider's standard settings: AWS region list (35 regions, botocore `endpoints.json`), OCI commercial regions (oci-python-sdk), R2 account ID, endpoint URL, credentials mode, storage class and encryption for a destination. Storage accounts are saved as endpoint files in `<data dir>/endpoints/` with the engine's own checks; keys are never asked, only the environment variable names are shown. A destination is also added to the approved list. The smoke test's sample choices were replaced with realistic ones.
- **Regression check.** Core test `saves_checked_endpoints_and_lists_them_without_keys`; e2e (`saved_endpoints`, account fields accepted); desktop smoke (no preselected choice, no preselected region, AWS fields saved as typed, existing vs new, Google connect).
- **Lesson.** A form the person fills must not answer for them, and provider settings come from the provider's own list.

### F-85 · The setup form could be used to ask for codes and passwords in other words
- **Trigger.** Red-team suite: a hijacked assistant asks through `ask_person` with wording the old check missed.
- **Symptom.** Reproduced: the form refused labels containing password, secret, key or token, but accepted "Passcode", "6-digit 2FA code", "Backup codes", "PIN", "Pass phrase", spaced-out words, and any credential request placed in the question or the options. The form sits inside SwytchDrive, so a person may trust it, and answers go to the hosted model.
- **Cause.** A substring check on the label only.
- **Fix.** `asks_for_secret` checks the question, labels and options, with separators removed, against password, passcode, passphrase, recovery, backup, one-time, verification and security codes, card numbers, API and private keys, plus the words PIN, OTP, 2FA, MFA, TOTP, CVV and SSN. Normal setup questions still pass.
- **Regression check.** Core test `ask_forms_refuse_credential_wording_anywhere`; red-team suite "the setup form refuses credential wording".
- **Residual risk.** A word list can be evaded by a determined model. The real boundary stays the same: keys are entered in Settings, Google sign-in happens on Google's page, and the form shows no secret field type.
- **Lesson.** Phishing checks belong on every string the person reads, not just one field.

### F-84 · Hidden or direction-changing characters were allowed in agent text a person approves
- **Trigger.** Red-team suite: a preset named `Block \u202Eslif lla` was saved for approval.
- **Symptom.** Reproduced: the assistant could put bidi overrides (U+202A-U+202E, U+2066-U+2069), zero-width marks and similar format characters in preset names, rule names and folders, and in the setup form's question, labels and options. These render as different text from what is stored (Trojan Source, CVE-2021-42574), so the card a person approves could read differently from what it does.
- **Cause.** The checks used `char::is_control`, which covers only Unicode control characters (Cc), not format characters (Cf) or line separators.
- **Fix.** `hidden_char` in core rejects controls, bidi controls, zero-width and invisible format characters, line and paragraph separators and tag characters. Rule checks, preset names and the setup form use it. Rules only restrict, so the impact was misleading wording, not a wider move.
- **Regression check.** Core tests `hidden_characters`, `text_a_person_approves_has_no_hidden_characters`; red-team suite "bidi overrides and zero-width characters are refused".
- **Not changed.** Google file names can still contain these characters. They are shown with `textContent` and cannot run, but can look misleading. Tracked in the 19 Dec audit report.
- **Lesson.** "No control characters" is not the same as "what you see is what is stored".

### F-83 · Agent tool server stopped on one line of invalid UTF-8
- **Trigger.** Red-team fuzzing of `swytchdrive mcp` (`tests/agent_redteam.py`): 210 malformed lines.
- **Symptom.** Reproduced: a single line with bytes like `FF FE` ended the server with `stream did not contain valid UTF-8`. The assistant then loses every tool until the gateway restarts it.
- **Cause.** `serve` read with `BufRead::lines()`, which returns an error for invalid UTF-8, and `?` ended the loop.
- **Fix.** Read lines as bytes and decode lossily. Broken input now gets a JSON-RPC parse error and the next request is served.
- **Regression check.** Core test `invalid_utf8_is_a_parse_error_not_the_end_of_the_server`; red-team suite "fuzzed JSON-RPC input never crashes the tool server".
- **Lesson.** A server that reads untrusted lines must survive any bytes, not just bad JSON.

### F-81 · Replacing a differing pack did not run setup again
- **Trigger.** Desktop smoke for F-80: after **Back up old rules and use this version's**, setup never ran again.
- **Cause.** The F-77 button re-clicked Continue. Continue skips setup when the device already counts as configured and no new key is typed, and the typed key had already been cleared from the page.
- **Fix.** The button now runs setup again directly with the same answers. A pasted key is kept only in that closure, never put back into the page.
- **Regression check.** Desktop smoke "rules from another version" asserts a second setup call after the click.
- **Lesson.** Retry the action, not the button that leads to it.

### F-80 · Setup asked for things nobody could act on there
- **Trigger.** The operator: setup showed CLI and device details, a workspace field, the workspace operator's Google Drive app setup and Start/Stop Hermes, none of which could be configured there. Settings → Review setup sent people back to that same screen, and Setup sent them to Settings for operator work.
- **Cause.** Each fix added one more thing to the first screen; the two screens pointed at each other.
- **Fix.** Setup asks two things: the Swytchcode account (signed-in id with **Not you?**, browser sign-in, or **Use an API key instead**) and the assistant with how you work. Settings → Connections holds the account (same block), the workspace (switch to another existing one with `change_workspace`, which reinstalls methods and rules there and never replaces a differing pack), the project folder, Start fresh, the Google Drive app authorization (workspace owner only) and device details. Start/Stop Hermes, port check, test and gateway key stay under Settings → Assistant → Advanced. **Not you?** runs `swy logout` under the writer lease; a saved key is kept until forgotten. The project folder itself is still set with `SWYTCHDRIVE_HOME`, not in the app.
- **Regression check.** Desktop smoke "simple setup" and "Settings: workspace change, Drive app, device details, Hermes Advanced".
- **Lesson.** The first screen asks only what the person can answer right there.

### F-79 · "Manual" meant two different things
- **Trigger.** Backend review against the operator's definition: Agentic is the chat, Manual is the app with no chat.
- **Cause.** Manual meant "Hermes chats without tools" in the Hermes profile and the Console, while the operator meant "no chat". The default was Manual, so someone who picked Hermes got a chat that could do nothing, and changing the mode needed a manual Stop and Start under Advanced.
- **Fix.** Manual now hides every chat surface: the drawer and its button, Console in the rail and on Alt+0, and "Ask" in Ctrl K; the app opens on Connect. Agentic (the default once an assistant is picked) opens on Console. Hermes starts only in Agentic, and changing the mode restarts a running Hermes (or stops it for Manual). The backend profiles are unchanged: tools load only for Agentic.
- **Regression check.** Desktop smoke "Manual hides every chat surface" and the setup flow (`start_hermes` called with `agentic: true`).
- **Lesson.** One word, one meaning, in the UI and in the backend.

### F-78 · The demo reopened Setup on every launch while signed in
- **Trigger.** Backend review: on the VM, a `swy login` browser session never counted as configured access, so every launch opened Setup even after setup passed with that session (13 December run).
- **Cause.** F-32 required a key in the demo container to force a review before a key replacement. That review now happens inside the setup command (tenant check before a key is saved), so the start-screen rule only contradicted the browser sign-in that F-32 and PR 7 made the recommended path.
- **Fix.** The start check accepts a browser session in the demo too. Key replacement still goes through the setup command.
- **Regression check.** Desktop smoke opens `?demo` with a session and expects no Setup.
- **Lesson.** When a check moves into the backend, remove its old copy in the UI.

### F-77 · Setup stuck on "Project setup failed" after an upgrade
- **Trigger.** After PR 28, Continue showed "Project setup failed. Review the installed policy pack before retrying. No rules replaced." with Swytchcode, Hermes and ChatGPT all signed in.
- **Cause.** F-58 by design: setup never overwrites an installed `policies.json` that differs from this build's (an older version's pack, or an edited one), and the start screen opens setup whenever the pack differs. The app offered no way forward; the message only said to review a file the person cannot see.
- **Fix.** The error now says the pack is from another version or was edited, and offers one button: **Back up old rules and use this version's**. It copies the old file to `integrations/backups/policies-<unix time>.json`, writes this build's pack and runs setup again. CLI: `swytchdrive setup --replace-pack`, and the plain refusal names that flag. Nothing changes without that click; no pack is deleted.
- **Regression check.** Core test `replacing_a_different_pack_keeps_a_backup`; `tests/e2e.sh` "setup --replace-pack"; desktop smoke (refusal, no replace before the click, setup retried after).
- **Lesson.** A safety refusal needs a safe next step in the same place.

### F-76 · Hermes asked for ChatGPT again although it was signed in
- **Trigger.** The operator's own Hermes was already signed in to ChatGPT, but onboarding still showed "Sign in with ChatGPT" next to Start and Stop Hermes.
- **Cause.** The app runs Hermes in a managed profile and only looked at whether that folder existed, never at the person's own sign-in. Copying the token is not safe: ChatGPT refresh tokens are single-use, so two copies revoke each other.
- **Fix.** `hermes_status` reads only which providers each `auth.json` holds. With no own sign-in but one in `~/.hermes`, the gateway runs as the named profile `~/.hermes/profiles/swytchdrive`. Hermes (v2026.9.24, `hermes_cli/auth.py`, `_load_provider_state_with_source`) reads the root sign-in read-only for a profile and rotates its refresh token in place. Nothing else in `~/.hermes` is written. The profile sets `gateway.standalone: true`, so a gateway the person runs never serves it. The VM image has no own Hermes and keeps the managed profile. A sign-in made in the app still wins.
- **Regression check.** `assistant_setup::tests::reuses_the_persons_own_chatgpt_sign_in_only_when_present`; desktop smoke "existing Hermes sign-in reused". Not yet verified against a real Hermes on the laptop.
- **Lesson.** Detect what the person already set up before asking them to do it again.

### F-75 · Onboarding mixed setup, diagnostics and operator tools
- **Trigger.** The operator could not tell what was required: workspace name, workspace operator authorization, ChatGPT sign-in, Start and Stop Hermes, Gemini key and gateway key were all on one screen.
- **Fix.** Setup has two steps. 1 Swytchcode: one sign-in button, hidden once signed in or a key is saved; the API key sits under "Use an API key instead". 2 AI assistant (optional): one line each for "Hermes found" and the model account, one button for the next missing step, Gemini under "Use a Gemini API key instead". Hermes starts by itself on Continue. Start, Stop, Test, port check and gateway key moved under Advanced, as did device diagnostics, the workspace name and the operator authorization, now labelled as not needed to move files. One Continue replaces "Save and continue" and "Continue without changes": with nothing changed it skips reinstalling methods.
- **Regression check.** Desktop smoke "simple setup" and "manual gateway check".
- **Lesson.** One screen, one next step. Put operator and diagnostic tools behind a fold.

### F-74 · A new session kept the last person's Google accounts
- **Trigger.** Opening a new SwytchDrive session showed the Google accounts from the previous one; the operator wanted to connect different ones.
- **Cause.** Google connections live in Swytchcode under fixed tenants, not in the app, so a new window or a recreated container sees the old ones. The only way out was Change account on each side, and Gmail stayed connected.
- **Fix.** On every app start (not on a reload) that finds a Google account connected, a "Welcome back" dialog lists them and offers Start fresh or Keep. Keep is the first choice while a move is unfinished. Start fresh disconnects Drive and Gmail for A and B and empties the destination share list; "Also sign out of Swytchcode" ends the session and forgets the saved key. The same is in Settings → Connections and as `swytchdrive reset [--sign-out]`. Files in Google and local records are not touched. An account that was never connected is not an error (the "not connected" wording of swy 2.28.5 is unverified; the check matches common phrasings).
- **Regression check.** `tests/e2e.sh` (reset twice, `--sign-out`), core test `fresh_start_ignores_accounts_that_were_never_connected`, desktop smoke "welcome back".
- **Lesson.** Sessions on shared machines need a visible way to sign out.

### F-73 · Demo started inside an SSH login showed no window
- **Trigger.** On 19 December the operator ran `swytchdrive-demo` in an SSH session on the VM. The desktop came up on image `25dc682`, but nothing opened.
- **Cause.** By design: from the server side the launcher only printed the VNC password and "forward localhost:5901". A process on the VM cannot open a window on the client, and the client path needed a Linux desktop with TigerVNC, so a Pi without the viewer, macOS or another person's laptop had no working path.
- **Fix.** The desktop image serves a browser view on 6080 (websockify plus noVNC core, sha256-pinned), published on the server's 127.0.0.1 only and still behind the VNC password. From an SSH login the launcher checks the port answers and prints `http://localhost:6080/` with the one-time `LocalForward` line. On a client without TigerVNC it forwards the first free local port 6080-6089 itself and opens the browser. Containers without the 6080 binding are recreated on the next demo run.
- **Regression check.** `tests/vm_update.sh` (browser link, VNC-only output, invalid view value, port migration). Manually: page against a real Xvnc through websockify 0.13.0 in Chromium (wrong password message, connect, session resize, clipboard bar); client path against a local sshd (port 6080 busy, fell back to 6081, tunnel closed on Enter).
- **Lesson.** A remote demo has to reach the screen in front of the person. Plan the viewer with the launch.

### F-72 · Object copy progress rewritten whole after every object
- **Cause.** `objects copy` kept progress in one JSON file and rewrote all of it after each object, so total writes grew with the square of the object count; the listing and plan were also held in memory.
- **Fix.** One SQLite plan file: listings stream in, each finished object updates one row. Measured: a 200,000-object plan in about 5 seconds.

### F-71 · CI failed when Docker Hub refused image pulls
- **Cause.** On 16 December Docker Hub answered GitHub runners' image pulls with `401 incorrect username or password`. The container builds and the cargo-deny Docker action pull from Docker Hub, so six jobs failed before building anything.
- **Fix.** Base images come from `public.ecr.aws/docker/library` (the same official images). cargo-deny is installed from crates.io, pinned with `--locked`.

### F-70 · Approval test failed about once in four runs
- **Cause.** `mcp::tests::approval_needs_the_exact_saved_plan` set `SWYTCHDRIVE_PASSPHRASE` without the shared test lock, while other tests changed or removed it in parallel.
- **Fix.** Take `vault::TEST_ENV` and restore the old value, like the other vault tests.

### F-69 · Model usage limit shown as an answer

Hermes on a ChatGPT plan relayed `HTTP 429 … usage limit` as an ordinary reply, so the drawer showed it like an answer, and a real 429 from the gateway showed only "Request failed". Both now return one stable usage-limit error. The drawer explains that nothing changed and how to add a second model (`hermes fallback add`, or switch with `hermes model`), then restart Hermes. A unit test separates real limit notices from text that only contains 429. Chromium checks the hint.

### F-68 · Ask before a full scan

A `PREVIEW_COPY_ALL` reply from the gateway started a scan of all of A at once. On a large Drive that is slow and spends API quota on a model's word alone. The drawer now asks "Scan all of A?" first. Cancel runs nothing and says so. Chromium checks cancel and confirm. `CHECK_DRIVE` stays immediate because it does not list files.

### F-67 · Installer consent and output

Consent used KDialog only, so GNOME and Ubuntu desktops could not install. Installer output went to /dev/null and a failure showed nothing. Zenity is now the fallback. Output goes to `assistant-install.log` (mode 600) in the data folder, and the error names that file. The install runs on a blocking worker. `tests/assistant_install.sh` still passes. Live install on a clean GNOME profile is pending.

### F-66 · Model changes broke the managed profile

The managed Hermes profile pinned `gpt-6-sol` and refused any byte change, so `hermes model` or a model retirement made chat unusable. The profile now starts from `gpt-6.1-sol` and accepts model edits. It is refused if the API server toolsets change or `openai-codex` is removed. `discovery_only_checks_selected_executable` covers a model edit and an added toolset. `known_plugin_toolsets` lists `mobile_device` so Hermes does not enable it as a new plugin.

### F-65 · Setup blocked the app and left Hermes running

Sign-in (up to 300 s) and installation waited inside async commands and could stall other calls. Both now run on blocking workers. With a saved key and no managed profile, sign-in wrote to the user's own `~/.hermes`; it now always uses the managed profile. The gateway started by the app had no stop and outlived it. The app keeps the child, offers **Stop Hermes** and stops it on exit. Gateways started elsewhere are left alone. The `swytchdrive-hermes.service` fallback is removed because the repo ships no such unit. The port 1455 pre-check is removed; Hermes reports a busy callback port itself.

### F-64 · Saved plans and chat actions

The assistant described a saved job as approved. Its prompt inferred enforcement from counts. Mark them as items including folders and forbid inferring consent. Interpret only two fixed read-only intents. A fresh preview ignores manual overrides and saves no job. Chromium checks a fabricated start directive stays text. Local preflight tests reject duplicate IDs. The previous Konsole onboarding flow (F-63) is superseded by browser PKCE and a graphical installer confirmation. Never collect provider passwords in the webview.

### F-63 · Retry Hermes sign-in

Superseded by F-64 and F-65. Cancelling the device flow left no retry control in the desktop app. The first fix reopened the Hermes CLI in Konsole on supported Linux desktops. Use only the new prompt. OAuth codes stay outside the app. Chromium checks the launch request and hides it on provider change. A live account must still complete authorization.

### F-62 · Keep the original source and unfinished job

A new plan could overwrite a job with a destination root or a failed first attempt while zero files were complete. Desktop, CLI and rule edits now share Job::needs_resume. Resume before replanning. Desktop scans check the source before and after listing and again for plans and proposals. Re-scan after a switch. See only_unfinished_files_are_open_for_writes and scans_require_the_original_source. External account changes during a request remain a live test case.

### F-61 · Separate gateway secrets and limit proposals

A renderer could supply a different local endpoint for a saved credential. Desktop selection now derives endpoint and key from the provider. A scope with stale or duplicate IDs or over 200 entries fails before model dispatch. Check fewer entries and retry. Gateway controls discard draft keys on provider changes. Chromium exercises test and forget with synthetic credentials. A port alone cannot establish model readiness.

### F-60 · Only show newly held files and bind approvals to plan details

Impact samples included previously skipped items. Filter by prior eligibility before sampling. The CLI approval fingerprint now includes both accounts, rule revision and ordered item metadata, path and action. Progress is excluded. See approval_changes_with_source_and_rule_revision. The fingerprint identifies the reviewed plan and conveys no permission by itself.

### F-59 · Keep equal labels separate

A linear search per row grouped different root IDs by name. Process the depth-first plan and journal in order, starting a group when the path equals the full item name. This preserves slashes in names. duplicate_root_labels_keep_separate_actions compares 10,000 equal labels across plan and job. Preserve traversal order before grouping.

### F-58 · Repeating setup replaced edited rules

Setup wrote the bundled file before validating the installed policy. Desktop setup now checks for differences before selecting a workspace. Both entry points check before enabling methods and create the policy file only when absent. A different pack stops setup, including an older pack after an upgrade. Preserve the existing file and review changes before retrying. CLI regression checks compare the custom bytes after refusal and rerun with a matching pack. No automatic policy merge or sync. See [read-only checks](TESTING.md#read-only-readiness).

### F-57 · Connected accounts have no editable address field

The first preset picker looked for two rendered inputs. Connected panels display the verified address as text, so the picker could not open. Pass both panels’ address controls directly. Compare both identities before prefilling either field. [Regression coverage](TESTING.md#drive-address-presets) includes an unchanged connected destination and disconnected form fill.

### F-56 · App stayed at its startup size inside TigerVNC

Xvnc starts without a window manager. The app stayed at 1280×800 while the viewer changed the remote display between 1100×780 and 1920×1061. The desktop launcher now sets `SWYTCHDRIVE_FIT_VNC=1`. Linux uses the existing GTK 0.19 dependency to fit monitor zero at startup and on screen-size changes, without polling. Normal desktop sizing is unchanged. [Local checks](TESTING.md#native-window-and-planner-checks) matched both sizes. This does not establish why the earlier viewer exited with a segmentation fault. Verify on the actual VM after rebuilding the image.

### F-55 · Redundant work during inventory

The initial scan built a full plan twice and allocated a temporary list of file references. Reuse one plan for totals and rows. Preserve the difference between total scanned size (40 B fixture) and transferable folder size (20 B). The nested and 10,000-file regressions passed. No timing claim.

### F-54 · Extreme totals could wrap or panic

The generated copy test reproduced an addition panic in a debug build. Check both the total and the safety margin before accepting capacity. An unrepresentable total now fails even for unknown quota. Display counters saturate. Removed a duplicate folder branch in group summaries. Tests cover duplicate roots, permissions, group size and overflow.

### F-53 · Duplicate packaging and agent test drift

[Push](https://github.com/TTox-Tech/SwytchDrive/actions/runs/49632082175) and [PR](https://github.com/TTox-Tech/SwytchDrive/actions/runs/49632092297) ran ten CI jobs totaling 67m30s of job time. PR elapsed time from first start to last finish was 13m07s, including 5m03s before packaging. Security and container workflows are separate. See the [new triggers](TESTING.md#8-ci-matrix). The slowest PR build took 8m01s. Parallel execution depends on runner availability.

The old agent test accepted raw scan IDs via a helper unused by the application. Exercise the actual selection resolver against unknown references, raw IDs, duplicate suggestions and malformed answers. Retain provider simulations for deterministic lost replies and approval refusals. The navigation pass supplies an immediate Accounts reply after the delayed-response tests to avoid blocking on their queue.

### F-52 · A synthetic URL tripped both secret checks

The push and PR 13 scans flagged one unverified URI in the gateway rejection test. The credentials were synthetic. Build the test case with URL setters and assert both the parsed host and the rejection. Keep the scanner and production implementation unchanged. Recheck the entire PR range because the scanner reads commit history. See `invented_ids_are_dropped_and_remote_agents_refused`.

### F-51 · Align assistant disclosures with the current payloads

Settings and README described the pre-F-48 fields. Compare the updated wording with `agent::pick`, `agent_chat` and `studio_suggest`. Selection still sends names and folder structure. The desktop smoke test checks the Settings flow.

### F-50 · Keep the dataset generator on the selected Python interpreter

A missing import used to launch a machine-specific cached executable. Report the dependencies and exit instead. Verify the missing-package path with `python3 -S scripts/drive_dataset.py --help` and the normal help screen using a provisioned interpreter.

### F-49 · Inventory rebuilt a plan for every visible item

Wide folders repeated the same full index construction for each row. Aggregate sizes and restrictions from one reversed plan per view. The nested inventory test covers restricted sizes and cycles. Large-scale timings remain unmeasured.

### F-48 · Assistant context included raw paths and notes

Job context now uses totals only. Selection uses temporary references. Parsed loopback URLs and disabled redirects constrain gateway requests. A malformed reply with reversed braces now yields no selection. See the agent parser tests. File names are still required for name-based selection.

### F-47 · Preserve policy scope across plan and restart

A nested selection loses its outer path in the display plan. Resolve folder conditions against scan ancestry and hold skipped IDs out of the job list. Check the active rule revision before opening that list. The first browser run also found a save handler shadowed by the field updater. Separate persistence from input handling. Regression coverage includes encrypted reopen, duplicate activation, stale revisions and saved history.

### F-46 · Selecting a parent after its child counted overlapping scope

The UI summed independently checked nodes even when a later parent selection covered the child. The planner deduplicated IDs. Inventory now removes redundant loaded child picks and their method overrides, resets overrides on rescan and ignores late child responses from replaced views. Undo is limited to one edit in the same scan. The desktop smoke test selects Child first and checks that selecting matching roots keeps only Alpha and Beta. Agent selections outside the loaded tree still require plan review.

### F-45 · A successful validator exit could hide a schema warning

The desktop previously checked files and method names. Setup, Power Play validation and the start of Drive moves, resumes and cleanup now compare the local pack with the method-adjusted build, check guarded Drive body properties and run local validation. A missing field, wrong type, stale pack, validator failure or unrecognized input warning stops the check before opening a write list. See `tests/e2e.sh` and `tests/migration_safety.py`. This is a local preflight. It cannot attest to remote policies or eliminate changes made after validation.

### F-44 · Runtime validation depended on fake approvals

CLI 2.28.3 reported five input warnings and four unexpected blocks with the original empty lists. The Drive catalog puts permission type, recipient and trash state inside the body. Test calls now use the same body and query structure as the app. Only an explicit user permission is eligible. File updates require destination tagging without trash, or an approved source cleanup without a rename or tagging. A flat trash-only test still blocks. These checks cover the app's request shapes, not arbitrary external clients.

Move the four list-dependent positives into `policies/fixtures/cases.json` and add destination tagging. [Run all list states](TESTING.md#drive-policy-validation) with the real CLI. Never put sample permissions in runtime lists.

### F-43 · Distinguish a missing command from a stopped gateway

A closed port did not distinguish a missing CLI from an installed service that was stopped. Setup and Settings check the selected command separately. A Linux desktop with Konsole can ask to install the missing CLI. Confirm in the terminal and recheck after completion. See `discovery_only_checks_selected_executable`, `tests/assistant_install.sh` and `tests/desktop_smoke.py`. Download paths were stubbed. No live agent install, runtime or inference claim.

### F-42 · Changing assistants could save a draft key under the wrong provider

Setup and Settings reused the same input across providers. Clear unsaved text on a switch, leave stored keys untouched and discard late port results. Users can check the selected port without sending a credential. See `gateway_check_is_limited_to_the_configured_loopback_ports` and `tests/desktop_smoke.py` for provider selection, missing listeners, late replies and the disabled state.

### F-41 · Fresh Drive links reach Continue after the reported hosted React fix

Previously one navigation triggered two session POSTs and a 410. Following the reported upstream change, the same test showed one POST returning 200 in each browser. See [UTC observations](STATE.md#native-drive-investigation--15-december-2026). The upstream code was not inspected. Keep single-use handling in place and verify the intended account after interactive consent.

### F-40 · Isolate automatic browser launch during sign-in

The native tester saw a used-link refusal even with one recorded dispatch. A dispatch count cannot establish how many requests reached the service. Set `SWYTCHDRIVE_MANUAL_LOGIN=1` at desktop startup to skip the opener for device, operator, Drive and Gmail sign-in. The user opens a fresh link once. Automatic mode remains the default on native desktops. The [tenant guide](https://docs.swytchcode.com/guides/multi-tenant/) specifies one use within ten minutes. It does not establish the cause of this HTTP 410.

CLI 2.28.3 already supplies links. This switch adds no dependency, paid service, tenant or API method. Existing account limits apply. Manual copy exposes the link to clipboard history. Keep it private. Check `manual_override_takes_priority_over_demo_relay` and both channels in `tests/desktop_smoke.py`. Live acceptance is pending.

### F-39 · Device login could open a partial link

The login reader accepted the end of a stdout chunk as the end of a URL. Wait for whitespace or EOF and check the HTTPS Swytchcode domain. Suppress raw login diagnostics and prevent concurrent session polling. Device and mailbox logins now check opener status and omit automatic links from both the webview and CLI output. Headless CLI sign-in requires a working opener or the desktop workflow. Check `device_links_wait_for_complete_trusted_urls`, synthetic login and mail in `tests/e2e.sh`, and `tests/desktop_smoke.py`. This device-flow bug does not explain a tenant HTTP 410.

### F-38 · Bind Drive browser requests to the intended tenant

Drive previously accepted an arbitrary HTTPS link from CLI output. Check the JSON binding, expected HTTPS endpoint, single state and optional API endpoint before dispatch. Reject operator and tenant mix-ups. Use the existing locked `url` 2.5.9 parser (MIT or Apache-2.0) for query decoding without changing the original URL. No new package, method, provider or paid feature. Revisit `bytes_and_links` when changing the CLI pin. Unknown formats fail closed. These checks do not authenticate a token or prove consent.

### F-37 · Drive sign-in offered the same link twice

The opener treated nonzero exit as success. The app offered a copy even after automatic dispatch, and the Drive CLI printed the link. Check the process result, suppress its output and return no link after automatic Drive or operator dispatch. A demo without relay stays manual. Failure stops polling. Retry with a new Connect click.

Regression coverage includes `browser_handoff_uses_one_channel`, `opener_requires_a_successful_exit`, the synthetic CLI opener in `tests/e2e.sh` and mocked Chromium in `tests/desktop_smoke.py`. An accepted launch does not establish HTTP success. Standalone failures leave the cause of HTTP 410 open.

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
- **Fix.** Re-signed everything after the fresh-server setup script commit with the registered key, dropped the merge commit, force-pushed the branches then main. All 104 commits verified, history linear.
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
- **Fix.** Accepted until 2027-01-12 with a written reason (Swytchcode needs to rebuild). On 19 December 2026 the pin moved to 2.28.5 (Go 1.27.5): the 6 stdlib allowances were removed and only the 2 x/mod ones remain. Runtime image takes Debian security updates. Four unmaintained notices for crates we don't compile are recorded.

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
