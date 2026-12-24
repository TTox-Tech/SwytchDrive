//! The objects policy pack against the real `swy` binary. Skipped unless
//! SWYTCHDRIVE_TEST_REAL_SWY points at it. Uses `swy exec --explain`, which
//! evaluates policies without making a call.

use serde_json::{json, Value};
use std::path::PathBuf;
use std::process::Command;
use swytchdrive_core::objects_gate::{self, TOOL};
use swytchdrive_core::swy::Swy;

fn swy_bin() -> Option<PathBuf> {
    std::env::var_os("SWYTCHDRIVE_TEST_REAL_SWY").map(PathBuf::from)
}

fn intent(dest: &str, objects: u64, bytes: u64) -> Value {
    json!({
        "job_id": "job-1", "batch": 1,
        "source": "local-src", "source_kind": "local", "source_bucket": "",
        "dest": dest, "dest_kind": "r2", "dest_bucket": "archive", "dest_prefix": "",
        "objects": objects, "bytes": bytes,
    })
}

/// Exit code and combined output of an explain run.
fn explain(swy: &Swy, body: &Value) -> (i32, String) {
    let out = Command::new(&swy.bin)
        .current_dir(&swy.project)
        .env("SWYTCHCODE_NO_TELEMETRY", "1")
        .args(["exec", TOOL, "--explain", "--body", &body.to_string()])
        .output()
        .expect("run swy");
    let text = format!("{}{}", String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr));
    (out.status.code().unwrap_or(-1), text)
}

#[test]
fn objects_pack_blocks_unapproved_destinations_and_oversized_batches() {
    let Some(bin) = swy_bin() else {
        assert!(std::env::var_os("GITHUB_ACTIONS").is_none(), "CI must run this test: set SWYTCHDRIVE_TEST_REAL_SWY");
        eprintln!("skipped: SWYTCHDRIVE_TEST_REAL_SWY not set");
        return;
    };
    let tmp = tempfile::tempdir().unwrap();
    let swy = Swy { bin, project: objects_gate::project_dir(tmp.path()), token: None, audit_dir: None, env: vec![] };
    objects_gate::setup(&swy).expect("setup");
    objects_gate::setup(&swy).expect("setup is repeatable");

    // What the agent is told when it asks for a move there, in swy's own words (F-237, F-238).
    let disk = |root: &str| -> swytchdrive_objects::Endpoint { serde_json::from_value(json!({"name": "r2-archive", "kind": "local", "root": root})).unwrap() };
    let src = serde_json::from_value(json!({"name": "src", "kind": "local", "root": "/src"})).unwrap();
    let refused = objects_gate::check(&swy, &src, &disk("/archive")).expect_err("not allowed yet").to_string();
    assert_eq!(refused, "blocked by Swytchcode policy: \"so-approved-destinations\": This destination is not on the approved list");

    let (code, text) = explain(&swy, &intent("r2-archive", 3, 10));
    assert_eq!(code, 6, "empty list must block: {text}");
    assert!(text.contains("so-approved-destinations"), "{text}");

    objects_gate::approve(&swy, &disk("/archive")).unwrap();
    let approved = disk("/archive").approval();
    let (code, text) = explain(&swy, &intent(&approved, 3, 10));
    assert_eq!(code, 0, "approved destination: {text}");
    objects_gate::check(&swy, &src, &disk("/archive")).expect("allowed now");
    objects_gate::check(&swy, &src, &disk("/elsewhere")).expect_err("the same name with other settings");
    for other in ["r2-archive".to_string(), disk("/elsewhere").approval()] {
        let (code, text) = explain(&swy, &intent(&other, 3, 10));
        assert_eq!(code, 6, "the same name with other settings: {text}");
    }

    let (code, text) = explain(&swy, &intent("other-bucket", 3, 10));
    assert_eq!(code, 6, "unlisted destination: {text}");

    let (code, text) = explain(&swy, &intent(&approved, 101, 10));
    assert_eq!(code, 6, "too many objects: {text}");
    assert!(text.contains("so-batch-shape"), "{text}");

    let (code, text) = explain(&swy, &intent(&approved, 2, 2 << 30));
    assert_eq!(code, 6, "too many bytes: {text}");

    let (code, text) = explain(&swy, &intent(&approved, 1, 5 << 30));
    assert_eq!(code, 0, "one big object goes alone: {text}");

    std::fs::write(swy.policy_file("policies.json"), "{}").unwrap();
    assert!(objects_gate::setup(&swy).is_err(), "a foreign policies.json must not be overwritten");
}
