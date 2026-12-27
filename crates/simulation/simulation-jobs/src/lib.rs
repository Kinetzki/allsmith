//! Leads a simulation from its start to its result.
//!
//! It works on the circuit as it was when it began, whatever happens to it meanwhile, and never changes the project.

mod curves;
mod job;
mod jobs;
mod kept;
mod line;
mod report;
mod runs;
mod simulate;
mod table;

pub use allsmith_deck_writer::roles;
pub use allsmith_simulation_state::{Role, SimulatedPart};
pub use curves::{Curve, CurvesRequest, MissingCurve, Recorded, Shown, ShownCurves};
pub use jobs::{Setup, SimulationJobs, SimulationRequest};
pub use report::{FailedRun, JobState, Runs, SimulationReport, SimulationResults, WhyStopped};
pub use table::TableRequest;
