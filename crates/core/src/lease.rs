//! One writer at a time. The CLI and the desktop app share one job; only the holder of this
//! lease may run or verify it. The OS drops the lock if the process dies, so no stale leases.

use anyhow::{bail, Result};
use std::fs::{File, OpenOptions, TryLockError};
use std::path::Path;

pub const FILE: &str = "writer.lock";

/// Held while it lives. Drop it to let another process write.
pub struct Lease(#[allow(dead_code)] File);

impl Lease {
    pub fn take(dir: &Path) -> Result<Lease> {
        let f = OpenOptions::new().create(true).truncate(false).write(true).open(dir.join(FILE))?;
        match f.try_lock() {
            Ok(()) => Ok(Lease(f)),
            Err(TryLockError::WouldBlock) => {
                bail!("another SwytchDrive (the app or the CLI) is running this move. Stop it there first")
            }
            Err(TryLockError::Error(e)) => Err(e.into()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_one_writer_and_dropping_frees_it() {
        let dir = std::env::temp_dir().join(format!("sd-lease-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let first = Lease::take(&dir).unwrap();
        assert!(Lease::take(&dir).is_err(), "second writer must be refused");
        drop(first);
        assert!(Lease::take(&dir).is_ok());
        std::fs::remove_dir_all(dir).unwrap();
    }
}
