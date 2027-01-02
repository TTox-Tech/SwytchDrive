//! The Daytona policy pack against the real `swy` binary, with `swy exec --explain` (no call is
//! made). Skipped unless SWYTCHDRIVE_TEST_REAL_SWY points at it.

use swytchdrive_core::daytona::{explain, project_dir, setup, SwyGate};
use swytchdrive_core::{daytona::Gate, swy::Swy};

#[test]
fn daytona_pack_allows_only_approved_sandboxes_and_never_force() {
    let Some(bin) = std::env::var_os("SWYTCHDRIVE_TEST_REAL_SWY") else {
        assert!(std::env::var_os("GITHUB_ACTIONS").is_none(), "CI must run this test: set SWYTCHDRIVE_TEST_REAL_SWY");
        eprintln!("skipped: SWYTCHDRIVE_TEST_REAL_SWY not set");
        return;
    };
    let tmp = tempfile::tempdir().unwrap();
    let swy = || Swy { bin: bin.clone().into(), project: project_dir(tmp.path()), token: None, audit_dir: None, env: vec![] };
    assert!(SwyGate::new(swy()).is_err(), "not set up yet");
    setup(&swy()).expect("setup");
    setup(&swy()).expect("setup is repeatable");
    let plan = "a".repeat(64);
    let asked = |id: &str, plan: &str, force| explain(&swy(), id, plan, force).map_err(|e| e.to_string());

    assert!(asked("one", &plan, false).unwrap_err().contains("sdt-only-approved-sandboxes"), "nothing is approved yet");
    let mut gate = SwyGate::new(swy()).unwrap();
    gate.open(&[format!("one@{plan}")], &[]).unwrap();
    asked("one", &plan, false).expect("approved");
    assert!(asked("one", &plan, true).unwrap_err().contains("sdt-never-force"));
    assert!(asked("two", &plan, false).is_err(), "another sandbox");
    assert!(asked("one", &"b".repeat(64), false).is_err(), "another plan");

    std::fs::write(swy().policy_file("policies.json"), "{}").unwrap();
    assert!(setup(&swy()).is_err(), "a changed pack is not overwritten");
    assert!(SwyGate::new(swy()).is_err(), "and nothing runs with it");
}
