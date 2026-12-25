//! Changes to schematics in the words of people.

use allsmith_circuit_drafter::{CircuitStep, Parts};
use allsmith_doc_model::{CircuitId, Command};
use allsmith_electronics_model::{Footprint, LibraryRef, Symbol};
use allsmith_part_library::{LibraryError, PartSource};

use crate::{
    ChangeOutcome, DraftRequest, ElectronicParts, Session, SessionError, labels::EDIT_CIRCUIT, model::Model,
    session::logged, writer::outcome,
};

impl Parts for ElectronicParts<'_> {
    type Error = LibraryError;

    fn symbol(&self, name: &LibraryRef) -> Result<Symbol, LibraryError> {
        PartSource::symbol(self, name)
    }

    fn footprint(&self, name: &LibraryRef) -> Result<Footprint, LibraryError> {
        PartSource::footprint(self, name)
    }
}

impl Session {
    /// Library parts that the steps name are copied into the project along the way (A147).
    pub fn draft(&self, request: DraftRequest) -> Result<ChangeOutcome, SessionError> {
        let DraftRequest { actor, base_revision, circuit, steps, label } = request;
        logged(actor, "draft", || {
            let mut writer = self.begin(actor, base_revision)?;
            let commands = drafted(&*self.library, &writer.model, circuit, &steps)?;
            if commands.is_empty() {
                return Ok(outcome(&writer.model, &writer.model, writer.revision, Vec::new()));
            }
            let label = label.unwrap_or_else(|| EDIT_CIRCUIT.to_owned());
            self.change(&mut writer, actor, &commands, Some(label))
        })
    }
}

/// Nothing when everything is so already.
pub(crate) fn drafted(
    library: &dyn PartSource,
    model: &Model,
    circuit: CircuitId,
    steps: &[CircuitStep],
) -> Result<Vec<Command>, SessionError> {
    let netlist = &model.circuit(circuit)?.netlist;
    let parts = ElectronicParts::new(&model.project, library);
    Ok(allsmith_circuit_drafter::draft(&model.project, circuit, netlist, steps, &parts)?)
}
