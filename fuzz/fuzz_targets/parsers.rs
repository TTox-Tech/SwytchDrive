#![no_main]
//! Text from a model, a provider or a person. None of it may crash the program, and what a check
//! accepts must hold what the check promises.
use libfuzzer_sys::fuzz_target;
use swytchdrive_core::{agent, applog, audit, mail, redact, spec};
use swytchdrive_objects::keys;

fuzz_target!(|text: &str| {
    // A saved spec reads back as the same spec.
    if let Ok(s) = spec::MigrationSpec::parse(text) {
        let again = spec::MigrationSpec::parse(&serde_json::to_string(&s).unwrap()).unwrap();
        assert_eq!(s.fingerprint(), again.fingerprint());
    }
    let (event, data) = text.split_once('\n').unwrap_or(("", text));
    let _ = agent::parse_event(event, data);
    let _ = agent::is_usage_limit(text);
    let _ = mail::message_id(text);
    let _ = audit::age_secs(text);
    let _ = redact::redact(text);
    let _ = applog::clean(text);
    // A spreadsheet cell never starts a formula.
    let cell = audit::csv_cell(text);
    assert!(!cell[1..].starts_with(['=', '+', '-', '@', '\t', '\r']));
    // An accepted object key stays under its destination prefix.
    if keys::check_key(data).is_ok() && keys::check_prefix(event).is_ok() {
        if let Ok(to) = keys::map_key(data, "", event) {
            assert!(to.starts_with(event) && !to.split('/').any(|p| p == ".."), "{to:?}");
        }
    }
});
