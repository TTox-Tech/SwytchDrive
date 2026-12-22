//! A support bundle someone can send without leaking anything (F-109): versions, platform,
//! readiness, background jobs and the audit chain's state. No emails, file names, ids from
//! Google, tokens or paths under the home folder.

use serde_json::{json, Value};
use std::path::Path;

/// `swy --version`, or None when it is missing or does not answer within 20 s.
pub fn swy_version() -> Option<String> {
    let path = crate::swy::Swy::locate().ok()?;
    let mut cmd = std::process::Command::new(path);
    cmd.arg("--version");
    let out = crate::swy::output_within(cmd, std::time::Duration::from_secs(20), None).ok().filter(|o| o.status.success())?;
    Some(String::from_utf8_lossy(&out.stdout).trim().chars().take(80).collect())
}

pub fn collect(data: &Path, swy_version: Option<&str>) -> Value {
    let r = crate::readiness::check(data);
    let audit = crate::audit::verify(data).map_err(|e| e.to_string());
    json!({
        "format": "swytchdrive-diagnostics/1",
        "generated_at": crate::audit::now(),
        "app_version": env!("CARGO_PKG_VERSION"),
        "platform": { "os": std::env::consts::OS, "arch": std::env::consts::ARCH,
                      "cpus": std::thread::available_parallelism().map_or(0, |n| n.get()) },
        "swytchcode_cli": swy_version,
        "policy_pack_sha256": crate::pack_sha256(crate::POLICIES),
        "settings": { "agent": r.settings.agent, "mode": r.settings.mode },
        "agent": r.agent,
        "plan": r.plan,
        // Counts only: Progress.current is a file name and stays out.
        "progress": crate::job::Job::view(data).ok().flatten().map(|j| {
            let p = j.progress();
            json!({ "total": p.total, "done": p.done, "failed": p.failed, "waiting": p.waiting,
                    "awaiting_b": p.awaiting_b, "no_checksum": p.no_checksum })
        }),
        // Kinds and hash only: the spec names accounts and endpoints.
        "spec": crate::spec::load(data).ok().flatten().map(|s| json!({
            "fingerprint": s.fingerprint(),
            "source": kind(&s.source), "destination": kind(&s.destination),
            "method": s.method, "conflicts": s.conflicts, "verify": s.verify, "schedule": s.schedule,
            "scope_entries": s.scope.include.len() + s.scope.exclude.len(),
        })),
        "waiting": { "move_request": r.move_request, "policy_request": r.policy_request, "question": r.question },
        "busy": r.busy.is_some(),
        "swytchcode_calls_this_month": r.swytchcode_calls,
        "background": r.background.iter().map(|b| json!({"kind": b["kind"], "state": b["state"], "elapsed_s": b["elapsed_s"], "error": b["error"].is_string()})).collect::<Vec<_>>(),
        // Already redacted when written (BE-12), and read back through the same filter.
        "app_log_tail": crate::applog::tail_of(data, 200, false).0,
        "audit_log": match audit {
            Ok(i) => json!({ "lines": i.lines, "intact": i.intact(), "breaks": i.breaks.len(), "cut": i.cut, "before_chain": i.before_chain, "unreadable": i.unreadable }),
            Err(_) => json!({ "readable": false }),
        },
    })
}

fn kind(p: &crate::spec::Place) -> &'static str {
    match p {
        crate::spec::Place::GoogleDrive { .. } => "google_drive",
        crate::spec::Place::Endpoint { .. } => "endpoint",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn diagnostics_carry_no_personal_data() {
        let dir = tempfile::tempdir().unwrap();
        crate::settings::Settings::update(dir.path(), Some("hermes"), None).unwrap();
        let spec = crate::spec::MigrationSpec::parse(include_str!("../../../docs/schema/examples/drive-to-drive.json")).unwrap();
        crate::spec::save(dir.path(), &spec).unwrap();
        let v = collect(dir.path(), Some("swytchcode 2.28.5"));
        assert_eq!(v["spec"]["source"], "google_drive");
        assert_eq!(v["spec"]["fingerprint"], spec.fingerprint());
        assert_eq!(v["settings"]["agent"], "hermes");
        assert_eq!(v["audit_log"]["lines"], 0);
        let text = v.to_string();
        let home = dir.path().display().to_string();
        assert!(!text.contains(&home) && !text.contains('@'), "{text}");
    }
}
