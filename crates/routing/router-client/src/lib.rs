//! Runs the automatic router, one round at a time.
//!
//! The router is Freerouting, which runs in a Java runtime as a program of its own without a window. It gets files and
//! leaves files, and nothing of it remains after a round.

mod cores;
mod error_windows;
mod folder;
mod installation;
mod job_object;
mod output;
mod process;
mod program;
mod report;
mod router;
#[cfg(feature = "testing")]
pub mod testing;
#[cfg(test)]
mod tests;

pub use program::RouterProgram;
pub use router::{Limits, Round, Router, RouterError, Stop, Task};
