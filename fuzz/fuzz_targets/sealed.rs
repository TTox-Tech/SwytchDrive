#![no_main]
//! State files and sealed blobs: any bytes are refused or opened, never a crash.
use libfuzzer_sys::fuzz_target;
use swytchdrive_core::vault;

const SECRET: &str = include_str!("../../crates/core/src/testdata/vault-v1-secret.b64");

fuzz_target!(|data: &[u8]| {
    let _ = vault::open(SECRET, data);
    // Without the magic nearly every input stops at the first check.
    let _ = vault::open(SECRET, &[b"SDV1".as_slice(), data].concat());
});
