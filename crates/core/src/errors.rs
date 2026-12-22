//! One catalogue of the errors people meet, each with a code and the fix (B6b). The CLI, the
//! app and the agent tools all add the same code and fix to the message, so a person can look a
//! code up in docs/ERRORS.md or `swytchdrive errors`, and a bug report can name it.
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
    // Last: the generic one, after the timeouts that have their own entry.
    Entry { code: "E-111", matches: &["timed out"], title: "Took too long",
        fix: "Check the network, then try again. A move picks up where it stopped." },
];

/// The catalogue entry for an error text, if any.
pub fn lookup(message: &str) -> Option<&'static Entry> {
    let m = message.to_lowercase();
    CATALOGUE.iter().find(|e| e.matches.iter().any(|w| m.contains(w)))
}

/// The message with its code and fix added once. Unknown errors are returned as they are.
pub fn explain(message: &str) -> String {
    match lookup(message) {
        Some(e) if !message.contains(e.code) => format!("{message}\n{}: {}", e.code, e.fix),
        _ => message.to_string(),
    }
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
        for e in CATALOGUE {
            assert!(seen.insert(e.code), "{} twice", e.code);
            assert!(doc.contains(&format!("| {} |", e.code)), "{} missing from docs/ERRORS.md", e.code);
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
        ] {
            assert_eq!(code(msg), Some(want), "{msg}");
            let once = explain(msg);
            assert!(once.ends_with(lookup(msg).unwrap().fix) && once.starts_with(msg));
            assert_eq!(explain(&once), once, "added only once");
        }
        assert_eq!(explain("something nobody planned for"), "something nobody planned for");
    }
}
