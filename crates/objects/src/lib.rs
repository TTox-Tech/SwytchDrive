//! SwytchDrive object storage connectors.
//!
//! Flow: endpoint files (no secrets) -> list both sides -> plan (never over an existing object)
//! -> a person approves the plan hash -> copy (streamed, SHA-256 while reading, resumable)
//! -> verify (re-read the destination). There is no delete.
//!
//! S3-compatible covers Amazon S3, Cloudflare R2, Oracle OCI (S3 compatibility API) and other
//! S3-compatible servers. Local disk is the second connector. Built on Apache OpenDAL.

pub mod endpoint;
pub mod keys;
pub mod plan;
pub mod run;
pub mod store;

pub use endpoint::{Endpoint, Location, Provider};
pub use plan::Plan;
pub use store::Store;
