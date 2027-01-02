//! One catalogue of the errors people meet, each with a code and the fix (B6b). The CLI, the
//! app and the agent tools all add the same code and fix to the message, so a person can look a
//! code up in docs/ERRORS.md or `swytchdrive errors`, and a bug report can name it.
//!
//! The window shows the title and the fix; the original text waits behind Details. There a raw
//! error nobody has catalogued gets E-900, so a person always has a number to report.
//!
//! Matching is on the error text, because the errors come from many places (swy, Google, the
//! plan checks). Entries are tried in order, so the more specific ones come first.

pub struct Entry {
    pub code: &'static str,
    /// Words that identify the error (lowercase); any one of them matches.
    pub matches: &'static [&'static str],
    pub title: &'static str,
    pub fix: &'static str,
}

pub const CATALOGUE: &[Entry] = &[
    // 7xx: Daytona. First, because its messages also hold words of the entries below.
    Entry { code: "E-701", matches: &["no daytona key is saved", "daytona http 401"], title: "Daytona key missing or refused",
        fix: "Save a key of the organization's default project: `swytchdrive daytona key`." },
    Entry { code: "E-702", matches: &["daytona http 403"], title: "Daytona refused access",
        fix: "The key needs read:sandboxes and write:sandboxes, and must be of the default project." },
    Entry { code: "E-703", matches: &["daytona http 402", "daytona http 429: limit_exceeded"], title: "Daytona limit or credit reached",
        fix: "Look at the plan and wallet on the Daytona dashboard, then run the same import again." },
    Entry { code: "E-704", matches: &["daytona http 429", "daytona http 5", "daytona did not answer", "daytona's answer broke off"], title: "Daytona is busy or out of reach",
        fix: "Wait a little, then run the same import again. It goes on where it stopped." },
    Entry { code: "E-705", matches: &["daytona http 409", "daytona http 404", "daytona http 400"], title: "Daytona could not use this sandbox",
        fix: "It changed or is gone. Plan again to see its state now." },
    Entry { code: "E-706", matches: &["daytona's answer does not have the expected form", "daytona gave the same page twice"], title: "Unexpected answer from Daytona",
        fix: "Update SwytchDrive. If it comes back, report this code." },
    Entry { code: "E-707", matches: &["no saved plan for daytona", "no saved plan has this hash"], title: "No Daytona plan yet",
        fix: "Make one with `swytchdrive daytona plan`." },
    // 1xx: Swytchcode and Google
    Entry { code: "E-101", matches: &["swytchcode cli not found", "cannot start swy"], title: "Swytchcode CLI missing",
        fix: "Reinstall SwytchDrive (it bundles swy), or set SWYTCHDRIVE_SWY to the swy binary." },
    Entry { code: "E-102", matches: &["setup_required"], title: "Swytchcode connection not set up",
        fix: "Set up the Google sign-in app in Settings, under Swytchcode, then add the account again." },
    Entry { code: "E-103", matches: &["plan_limit"], title: "Swytchcode plan limit reached",
        fix: "Wait for the limit to reset or upgrade the Swytchcode plan, then try again." },
    Entry { code: "E-104", matches: &["not signed in", "http 401", "unauthorized", "timed out waiting for the swytchcode sign-in"], title: "Not signed in",
        fix: "Sign in again in Settings, under Swytchcode, or run `swytchdrive login`." },
    Entry { code: "E-105", matches: &["blocked by swytchcode policy"], title: "Blocked by a policy",
        fix: "A rule in the policy pack refused this call. Check Policies; nothing was changed." },
    Entry { code: "E-106", matches: &["waiting for approval"], title: "Held for approval",
        fix: "Decide it on Move, under Needs you (or in Telegram, if on). It runs only after an Approve." },
    Entry { code: "E-107", matches: &["http 403"], title: "Google refused access",
        fix: "The connected account can't read or write this item. Check sharing, or reconnect the account." },
    Entry { code: "E-108", matches: &["http 429", "ratelimitexceeded", "userratelimitexceeded", "quota"], title: "Google rate limit",
        fix: "Google is slowing requests. The move retries by itself; for big moves, run fewer in parallel." },
    Entry { code: "E-109", matches: &["http 404"], title: "Item not found in Google",
        fix: "It was moved or deleted since the scan. Scan again, then plan again." },
    Entry { code: "E-110", matches: &["cut the response at its size limit"], title: "Response cut short",
        fix: "Nothing was acted on. Try again; the scan asks for smaller pages." },
    Entry { code: "E-112", matches: &["refused the saved api key"], title: "Saved API key refused",
        fix: "Forget the key in Settings, under Swytchcode, to use your browser sign-in, or replace it with a working key." },
    Entry { code: "E-113", matches: &["no swytchcode workspace is linked", "no swytchcode workspace is chosen"], title: "No workspace chosen",
        fix: "Choose your workspace in Settings, under Swytchcode, or run `swytchdrive setup`. Then add the account again." },
    Entry { code: "E-114", matches: &["swytchcode can't be reached"], title: "Swytchcode out of reach",
        fix: "Check the internet connection of this computer, then try again." },
    Entry { code: "E-115", matches: &["swytchcode did not start the connection"], title: "Connection not started",
        fix: "Swytchcode's own answer is in the app log: Settings, This computer, Diagnostics, or `swytchdrive logs`." },
    Entry { code: "E-116", matches: &["browser launch failed"], title: "Browser didn't open",
        fix: "Set a default browser on this computer, then try again." },
    Entry { code: "E-117", matches: &["you typed"], title: "Signed in with another Google account",
        fix: "Try again and pick the address you typed on Google's page." },
    Entry { code: "E-118", matches: &["no usable https", "did not return a usable device link"], title: "No sign-in page",
        fix: "Swytchcode returned no sign-in link. Update SwytchDrive, then try again." },
    Entry { code: "E-119", matches: &["workspace selection failed", "has no workspace named", "did not switch the project to workspace"], title: "Workspace not set",
        fix: "Check the workspace name in Settings, under Swytchcode, then try again." },
    Entry { code: "E-120", matches: &["project setup failed", "swytchcode did not enable", "couldn't fetch the"], title: "Setup didn't finish",
        fix: "Check the network and your access to the workspace, then run Setup again." },
    Entry { code: "E-121", matches: &["may still be connected", "may still have it connected"], title: "Disconnect not confirmed",
        fix: "Go online, sign in to Swytchcode and disconnect the account again." },
    // 2xx: plans and moves
    Entry { code: "E-201", matches: &["no scan yet", "scan first", "scan the source first"], title: "No scan yet",
        fix: "Scan the source account first: New move in the app, or `swytchdrive scan`." },
    Entry { code: "E-202", matches: &["source account changed", "not in the saved scan"], title: "Scan is out of date",
        fix: "Scan again so the plan uses the account that is connected now." },
    Entry { code: "E-203", matches: &["same account"], title: "Source and destination are the same",
        fix: "Choose a different destination account." },
    Entry { code: "E-204", matches: &["not enough space"], title: "Not enough space in the destination",
        fix: "Free some space there, upgrade its storage or move less, then plan again." },
    Entry { code: "E-205", matches: &["no eligible files"], title: "Nothing to move",
        fix: "Everything in this scope is held, excluded or blocked by a local rule. Widen the scope or review rules." },
    Entry { code: "E-206", matches: &["a move is half done"], title: "A move is half done",
        fix: "Resume or finish it on Move before planning another one." },
    Entry { code: "E-207", matches: &["a move is running", "this run is locked"], title: "A move is running",
        fix: "Let it finish or pause it on Move, then try again." },
    Entry { code: "E-208", matches: &["swytchdrive is busy", "setup is busy"], title: "Busy with another task",
        fix: "Another change is running in the app or the CLI. Wait for it, or stop it where it runs." },
    Entry { code: "E-209", matches: &["policy pack differs", "policy validation failed"], title: "Policy pack changed",
        fix: "Open Policies, then Swytchcode policy, and use this version's (the old one is backed up), or run `swytchdrive setup --replace-pack`." },
    Entry { code: "E-210", matches: &["audit log unavailable"], title: "Audit log can't be written",
        fix: "Writes are paused to keep the record whole. Check free disk space and the data folder's permissions." },
    Entry { code: "E-212", matches: &["750 gb a day copy limit"], title: "Google's daily copy limit",
        fix: "Google lets one account take in 750 GB of copies a day. Resume after the time shown, or run `swytchdrive move --wait`; the app starts again by itself while it is open. Nothing is lost." },
    Entry { code: "E-211", matches: &["over the spec's max_items"], title: "Scope over the item limit",
        fix: "Narrow the spec's scope or raise its item limit, then build the plan again." },
    Entry { code: "E-213", matches: &["saved plan changed", "no longer the saved plan", "plan file was changed", "does not match this plan", "does not belong to this plan", "options changed since"], title: "Plan is out of date",
        fix: "Build the plan again and check it. Nothing was copied with the old one." },
    Entry { code: "E-214", matches: &["no saved plan"], title: "No plan yet",
        fix: "Build a plan first: Plan in the app, or `swytchdrive plan`." },
    Entry { code: "E-215", matches: &["connect the right account"], title: "Another account is connected",
        fix: "The spec names a different account. Connect that one, or change the spec." },
    Entry { code: "E-216", matches: &["group changed since you reviewed", "requests changed since you reviewed", "inventory changed"], title: "Changed since you looked",
        fix: "Open the list again, check it, then confirm." },
    // 3xx: migration spec
    Entry { code: "E-301", matches: &["spec changed since you reviewed it", "stale spec"], title: "Spec changed",
        fix: "The spec was changed elsewhere (agent or CLI). Review it again, then build the plan." },
    Entry { code: "E-302", matches: &["no migration spec saved yet"], title: "No spec yet",
        fix: "Write one in Console (Manual), ask the agent, or `swytchdrive spec --set FILE`." },
    Entry { code: "E-303", matches: &["not a valid migration spec", "spec version"], title: "Spec not valid",
        fix: "Check it against docs/schema/migration-spec.v1.json: field names, kinds and values." },
    Entry { code: "E-304", matches: &["not built yet"], title: "Not available yet",
        fix: "This part of the spec is planned (see docs/STATE.md). Use the supported option named in the message." },
    // 4xx: the agent
    Entry { code: "E-401", matches: &["agent's api key", "sign in with chatgpt or save a gemini"], title: "Agent not set up",
        fix: "In Settings, under Agent, open Setup: sign in or add its key, then Start." },
    Entry { code: "E-402", matches: &["assistant timed out", "usage limit"], title: "Agent didn't answer",
        fix: "The model was slow or hit its usage limit. Try again later, or add a Gemini key in Settings, under Agent." },
    Entry { code: "E-403", matches: &["assistant key refused"], title: "Agent refused its key",
        fix: "In Settings, under Agent, save the key again, then restart the agent." },
    Entry { code: "E-404", matches: &["assistant offline", "swytchdrive's tools are not running"], title: "Agent isn't running",
        fix: "Start it in Settings, under Agent." },
    // 5xx: object storage
    Entry { code: "E-501", matches: &["permissiondenied", "accessdenied", "invalidaccesskeyid", "signaturedoesnotmatch"], title: "Storage refused access",
        fix: "Check the saved key and what it may read and write, then test the connection under Accounts." },
    Entry { code: "E-502", matches: &["nosuchbucket", "containernotfound"], title: "Bucket not found",
        fix: "Check the bucket's name, region and account under Accounts." },
    Entry { code: "E-503", matches: &["for endpoint \""], title: "Storage key missing",
        fix: "Save the key of this storage account under Accounts." },
    Entry { code: "E-504", matches: &["changed during the copy", "ended early at", "bytes, plan says", "bytes now, plan says"], title: "Source changed after planning",
        fix: "Plan again so the plan has the file as it is now." },
    Entry { code: "E-505", matches: &["already holds a different object", "nothing was overwritten"], title: "Another file is already there",
        fix: "It was left as it is. Choose an empty destination folder, or move that file yourself." },
    Entry { code: "E-506", matches: &["after the copy", "bytes, expected"], title: "Copy doesn't match",
        fix: "This copy does not count as done. Retry it." },
    Entry { code: "E-507", matches: &["source and destination overlap", "source and destination are the same place"], title: "Source and destination overlap",
        fix: "Choose a destination folder outside the source folder." },
    // 6xx: this computer
    Entry { code: "E-601", matches: &["no os keychain", "keychain:", "unlock credential storage", "needs swytchdrive_passphrase"], title: "Keychain not available",
        fix: "Unlock this computer's keychain, then try again. Without one, set SWYTCHDRIVE_PASSPHRASE." },
    Entry { code: "E-602", matches: &["cannot decrypt", "not a sealed swytchdrive file", "needs a data key"], title: "Saved file can't be opened",
        fix: "It was changed, or belongs to another key or computer. Restore it from a backup or start that step again." },
    Entry { code: "E-603", matches: &["no space left on device", "database or disk is full"], title: "This computer's disk is full",
        fix: "Free some space, then try again. A move picks up where it stopped." },
    Entry { code: "E-604", matches: &["os error 13"], title: "No access to a file on this computer",
        fix: "Check the permissions of the data folder (Settings, under Data and privacy), then try again." },
    // Last: the generic one, after the timeouts that have their own entry.
    Entry { code: "E-111", matches: &["timed out"], title: "Took too long",
        fix: "Check the network, then try again. A move picks up where it stopped." },
];

/// For a raw error no entry above matches. It is not in CATALOGUE because it has no words to match.
pub const UNKNOWN: Entry = Entry { code: "E-900", matches: &[], title: "Unexpected error",
    fix: "Try again. If it comes back, report this code with the details and `swytchdrive diagnostics`." };

/// Every entry a person can look up, the unknown one last.
pub fn all() -> impl Iterator<Item = &'static Entry> {
    CATALOGUE.iter().chain(std::iter::once(&UNKNOWN))
}

/// The catalogue entry for an error text, if any.
pub fn lookup(message: &str) -> Option<&'static Entry> {
    let m = message.to_lowercase();
    CATALOGUE.iter().find(|e| e.matches.iter().any(|w| m.contains(w)))
}

/// A short message of SwytchDrive's own, such as "Rule name already used: Tax." or "region is
/// required for this provider". It already says what is wrong, so E-900 would only hide it.
/// A chain of causes ("reading job.db: invalid type") or a technical mark makes it a raw error.
fn plain(message: &str) -> bool {
    let m = message.to_lowercase();
    let sentence = message.starts_with(|c: char| c.is_uppercase()) && message.ends_with(['.', '?']);
    message.len() <= 240
        && message.split_whitespace().count() > 1
        && (sentence || !message.contains(": "))
        && !["\n", "{", "::", "://", "=>", "os error", "error:", "http ", "panicked"].iter().any(|w| m.contains(w))
}

/// Whether a message already ends with its `E-xxx: fix` line. The fix has words of its own that
/// could match another entry, so such a message is never looked up again.
fn has_code(message: &str) -> bool {
    all().any(|e| message.ends_with(&format!("\n{}: {}", e.code, e.fix)))
}

fn with(message: &str, e: &Entry) -> String {
    format!("{message}\n{}: {}", e.code, e.fix)
}

/// The message with its code and fix added once. Unknown errors are returned as they are: the
/// CLI and the agent always see the original text.
pub fn explain(message: &str) -> String {
    match lookup(message) {
        Some(e) if !has_code(message) => with(message, e),
        _ => message.to_string(),
    }
}

/// The same for the window, which keeps raw text behind Details: there a raw error nobody
/// catalogued gets E-900, and a plain message of our own stays as it is.
pub fn explain_in_window(message: &str) -> String {
    let known = explain(message);
    if has_code(&known) || plain(message) { known } else { with(message, &UNKNOWN) }
}

/// Just the code, for logs and diagnostics that must not carry the message itself.
pub fn code(message: &str) -> Option<&'static str> {
    lookup(message).map(|e| e.code)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn codes_are_unique_and_documented() {
        let doc = include_str!("../../../docs/ERRORS.md");
        let mut seen = std::collections::HashSet::new();
        for e in all() {
            assert!(seen.insert(e.code), "{} twice", e.code);
            assert!(doc.contains(&format!("| {} |", e.code)), "{} missing from docs/ERRORS.md", e.code);
            assert!(doc.contains(&format!("| {} | {} | {} |", e.code, e.title, e.fix)), "{} differs in docs/ERRORS.md", e.code);
            assert!(e.matches.iter().all(|w| *w == w.to_lowercase()), "{} matches must be lowercase", e.code);
        }
    }

    #[test]
    fn real_messages_get_their_code_once() {
        for (msg, want) in [
            ("Not enough space in b@example.org. Free up space or upgrade its Google storage plan, then plan again.", "E-204"),
            ("A move is half done. Review and resume the existing job first.", "E-206"),
            ("blocked by Swytchcode policy: sd-no-delete", "E-105"),
            ("Google returned HTTP 429: rateLimitExceeded", "E-108"),
            ("The spec changed since you reviewed it. Review it again.", "E-301"),
            ("SwytchDrive is busy: scan (app, 2 min). Try again when it finishes, or stop it there.", "E-208"),
            ("setup_required", "E-102"),
            ("No Swytchcode workspace is chosen for this account.", "E-113"),
            ("Swytchcode did not start the connection.", "E-115"),
            ("assistant timed out: no reply in time", "E-402"),
            ("swy exec drive.files.list: timed out", "E-111"),
            ("Browser launch failed.", "E-116"),
            ("Workspace selection failed. Swytchcode refused the saved API key.", "E-112"),
            ("The saved plan changed. Check status and try again.", "E-213"),
            ("assistant offline: nothing answers on its local port", "E-404"),
            ("PermissionDenied (permanent) at write => S3Error { code: \"AccessDenied\" }", "E-501"),
            ("save the secret for endpoint \"photos\" (or set PHOTOS_SECRET)", "E-503"),
            ("a.bin changed during the copy; plan again", "E-504"),
            ("keychain: locked", "E-601"),
            ("writing job.db: No space left on device (os error 28)", "E-603"),
        ] {
            assert_eq!(code(msg), Some(want), "{msg}");
            let once = explain(msg);
            assert!(once.ends_with(lookup(msg).unwrap().fix) && once.starts_with(msg));
            assert_eq!(explain(&once), once, "added only once");
        }
    }

    #[test]
    fn only_raw_errors_get_the_unknown_code() {
        for raw in ["reading job.db: invalid type: map", "Error { kind: Other }.", "Failed:\nstack.", "HTTP 502 from upstream", "stale"] {
            let shown = explain_in_window(raw);
            assert_eq!(shown, format!("{raw}\nE-900: {}", UNKNOWN.fix));
            assert_eq!(explain_in_window(&shown), shown, "added only once");
            assert_eq!(explain(raw), raw, "the CLI and the agent see the text itself");
        }
        for ours in ["Enter up to 2,000 characters.", "Rule name already used: Tax.", "The file is larger than 1 MB. Is it the right one?", "region is required for this provider"] {
            assert_eq!(explain_in_window(ours), ours);
        }
        assert!(explain_in_window("setup_required").contains("\nE-102: "));
    }

    // A fix has words that match other entries ("usage limit", "same account").
    #[test]
    fn explaining_twice_never_adds_a_second_code() {
        for e in all() {
            let once = with(e.matches.first().unwrap_or(&"x"), e);
            assert_eq!(explain(&once), once);
            assert_eq!(explain_in_window(&once), once);
        }
    }
}
