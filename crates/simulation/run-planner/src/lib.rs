//! Decides which runs a test setup needs, and with which values (D79).

mod plan;
mod random;
mod tolerance;

pub use plan::{Measurements, Plan, plan};
