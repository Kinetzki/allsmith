//! Finds what is wrong with a circuit, with the rules, the table of pins and the severities of KiCad 10 (A122), and
//! compares two plugs. Nothing here performs I/O.

mod cable;
mod drawing;
mod findings;
mod lines;
mod names;
mod pins;
mod places;
mod rules;
mod survey;
mod words;

use allsmith_electronics_state::{CircuitProblem, CircuitState};

pub use cable::{CableFit, CableWire, Plug, PlugPin, compare_plugs, is_plug};

use crate::{findings::Findings, survey::Survey};

/// Every rule that the circuit breaks, without the links that lead nowhere. Errors come first. The same circuit
/// always gives the same list in the same order.
pub fn check(state: &CircuitState) -> Vec<CircuitProblem> {
    let mut findings = Findings::default();
    rules::check(&Survey::new(state), &mut findings);
    findings.into_problems()
}
