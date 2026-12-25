//! What circuits and boards show, worked out from their documents. It is never stored, and each state belongs to
//! exactly one version of its documents.

mod areas;
mod board;
mod circuit;
mod footprint;
mod items;
mod nets;
mod problems;

pub use areas::FilledArea;
pub use board::{BoardState, OpenConnection, Outline};
pub use circuit::CircuitState;
pub use footprint::{PlacedFootprint, PlacedPad};
pub use items::{BoardItem, FootprintOwner, PageItem, UnknownItem};
pub use nets::{Meeting, Net, NetPin, Netlist, SplitPin};
pub use problems::{BoardProblem, BoardRule, CircuitProblem, CircuitRule, Severity, Sizes};
