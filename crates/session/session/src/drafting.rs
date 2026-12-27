//! Changes to schematics in the words of people.

use std::cell::RefCell;

use allsmith_circuit_drafter::{CircuitStep, Parts};
use allsmith_doc_model::{CircuitId, Command};
use allsmith_electronics_model::{Footprint, LibraryRef, ModelCopy, SimulationModel, Symbol};
use allsmith_kicad_format::{LeftOut, PartModel};
use allsmith_part_library::{LibraryError, PartSimulation, PartSource};

use crate::{
    ChangeOutcome, DraftRequest, ElectronicParts, Session, SessionError, labels::EDIT_CIRCUIT, model::Model,
    session::logged, writer::outcome,
};

/// The parts for one draft. A simulation model that cannot be used keeps none of them out.
struct Drafting<'a> {
    parts: ElectronicParts<'a>,
    left_out: RefCell<Vec<LeftOut>>,
}

impl Parts for Drafting<'_> {
    type Error = LibraryError;

    fn symbol(&self, name: &LibraryRef) -> Result<Symbol, LibraryError> {
        self.parts.symbol(name)
    }

    fn footprint(&self, name: &LibraryRef) -> Result<Footprint, LibraryError> {
        self.parts.footprint(name)
    }

    fn simulation(&self, symbol: &LibraryRef) -> Option<(SimulationModel, Vec<ModelCopy>)> {
        let PartSimulation { model, left_out } = self.parts.simulation(symbol).unwrap_or_else(|error| {
            tracing::warn!(%error, "the simulation model of a part cannot be read");
            PartSimulation::default()
        });
        self.left_out.borrow_mut().extend(left_out);
        model.map(|PartModel { model, copies }| (model, copies))
    }
}

impl Session {
    /// Library parts that the steps name are copied into the project along the way (A147).
    pub fn draft(&self, request: DraftRequest) -> Result<ChangeOutcome, SessionError> {
        let DraftRequest { actor, base_revision, circuit, steps, label } = request;
        logged(actor, "draft", || {
            let mut writer = self.begin(actor, base_revision)?;
            let Drafted { commands, left_out } = drafted(&*self.library, &writer.model, circuit, &steps)?;
            if commands.is_empty() {
                return Ok(outcome(&writer.model, &writer.model, writer.revision, Vec::new()));
            }
            let label = label.unwrap_or_else(|| EDIT_CIRCUIT.to_owned());
            let outcome = self.change(&mut writer, actor, &commands, Some(label))?;
            Ok(ChangeOutcome { left_out, ..outcome })
        })
    }
}

pub(crate) struct Drafted {
    /// None when everything is so already.
    pub commands: Vec<Command>,
    pub left_out: Vec<LeftOut>,
}

pub(crate) fn drafted(
    library: &dyn PartSource,
    model: &Model,
    circuit: CircuitId,
    steps: &[CircuitStep],
) -> Result<Drafted, SessionError> {
    let netlist = &model.circuit(circuit)?.netlist;
    let parts = Drafting { parts: ElectronicParts::new(&model.project, library), left_out: RefCell::default() };
    let commands = allsmith_circuit_drafter::draft(&model.project, circuit, netlist, steps, &parts)?;
    Ok(Drafted { commands, left_out: parts.left_out.into_inner() })
}
