//! Moving archived Daytona v0 sandboxes to the new Daytona.

pub mod api;

/// The person pressed Ctrl-C. Not an error: everything done so far is saved.
pub(crate) const STOPPED: &str = "Stopped.";
