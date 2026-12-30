//! Turns names of parts and pins into edits of a schematic. Nothing here performs I/O.

mod copies;
mod draft;
mod error;
mod extent;
mod field;
mod log;
mod moving;
mod nets;
mod numbering;
mod pins;
mod placing;
mod sheet;
mod steps;
mod touch;

pub use error::DraftError;
pub use numbering::{NewReference, NumberOrder, renumbered};
pub use steps::{
    CircuitStep, ComponentChange, ItemName, MAX_STEPS, NewComponent, NewLabel, NewSupply, NewText, PinName,
    WithoutModel,
};

use allsmith_doc_model::{CircuitId, Command, DocError, Project};
use allsmith_electronics_model::{Footprint, LibraryRef, ModelCopy, SimulationModel, Symbol};
use allsmith_electronics_state::Netlist;

use crate::draft::Draft;

/// Where parts come from that the project does not have yet.
pub trait Parts {
    type Error;
    fn symbol(&self, name: &LibraryRef) -> Result<Symbol, Self::Error>;
    fn footprint(&self, name: &LibraryRef) -> Result<Footprint, Self::Error>;
    /// How a symbol behaves in a simulation, and which of its pins are those of the model. None when nobody knows, which
    /// keeps no part out.
    fn simulation(&self, symbol: &LibraryRef) -> Option<(SimulationModel, Vec<ModelCopy>)>;
}

/// The commands that carry out the steps in order. `nets` are those of the circuit as it is in the project.
///
/// There are none if everything is so already. Parts from the library become copies in the project (A147). Components
/// without a place get one where they touch nothing, if need be on a new page (D40, A123).
pub fn draft<P: Parts>(
    project: &Project,
    circuit: CircuitId,
    nets: &Netlist,
    steps: &[CircuitStep],
    parts: &P,
) -> Result<Vec<Command>, DraftError<P::Error>> {
    let missing = || DocError::NotFound { what: "circuit", id: circuit.to_string() };
    let mut draft = Draft::new(project, project.circuit(circuit).ok_or_else(missing)?, nets, parts);
    draft.carry_out(steps)?;
    Ok(draft.commands()?)
}
