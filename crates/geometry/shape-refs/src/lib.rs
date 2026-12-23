//! Resolves saved face and edge references against current topology.

pub mod names;
mod resolve;

pub use resolve::{RefError, ResolvedShape, resolve, resolve_in};
