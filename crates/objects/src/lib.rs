//! SwytchDrive object storage connectors.

pub mod endpoint;
pub mod keys;
pub mod store;

pub use endpoint::{Endpoint, Location, Provider};
pub use store::Store;
