//! Leads a job of the automatic router from its start to its result.
//!
//! A job works on the board as it was when it began, and nobody else can change that board meanwhile (D45). Only its
//! result gets into the project, as one undo step.

mod job;
mod jobs;
mod report;
#[cfg(any(test, feature = "testing"))]
pub mod testing;
#[cfg(test)]
mod tests;
mod unbroken;
mod work;

pub use jobs::{RouteRequest, RoutingJobs};
pub use report::{JobState, RoutingReport};
