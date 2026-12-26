//! Leads a simulation from its start to its result.
//!
//! It works on the circuit as it was when it began, whatever happens to it meanwhile, and never changes the project.

mod job;
mod jobs;
mod report;

pub use jobs::{SimulationJobs, SimulationRequest};
pub use report::{JobState, SimulationReport};
