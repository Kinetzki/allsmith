//! What KiCad knows about how parts behave in a simulation (A327).

mod built_in;
mod commands;
mod fields;
pub(crate) mod model_file;
mod notation;
mod params;
mod part;
mod pins;
mod setups;
mod shelf;
mod sources;
mod workbook;

use allsmith_electronics_model::{ModelCopy, SimulationModel, Symbol};

pub(crate) use commands::{Command, Commands, lost as lost_command};
pub(crate) use fields::{Fields, PINS};
pub(crate) use notation::written as written_number;
pub(crate) use part::{Found, Part, find, source_as_model};
pub(crate) use pins::{merged as merged_pins, numbers as numbers_of_pins};
pub(crate) use setups::{Bench, DrawnSource};
pub(crate) use shelf::{Shelf, reason};
pub(crate) use sources::{NEVER, Times};
pub(crate) use workbook::{Workbook, read as read_workbook};

/// Where a symbol or a component says that the file with its model lies.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ModelPlace<'a> {
    /// Seen from the folder of the project, or a whole path as it stands.
    Project(&'a str),
    /// Among KiCad's symbols.
    KicadSymbols(&'a str),
}

/// Gives the contents of a file with models, or says why it cannot. That costs a component no more than its model.
pub type ModelFiles<'a> = &'a dyn Fn(ModelPlace<'_>) -> Result<Vec<u8>, String>;

/// How a part of a library behaves, and which of its pins are those of the model.
#[derive(Debug, Clone, PartialEq)]
pub struct PartModel {
    pub model: SimulationModel,
    pub copies: Vec<ModelCopy>,
}

/// What is lost with a model that cannot be used, for the list of such things.
pub(crate) fn loss(reason: &str) -> String {
    format!("simulation models: {reason}")
}

/// What a symbol of a library says about how it behaves.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct SymbolSimulation(pub(crate) Fields);

impl SymbolSimulation {
    /// None when it names no model. The error is what gets lost with one that cannot be used. A source has none,
    /// because sources belong to a test setup (A410). So it does not matter either that a battery has no voltage yet.
    pub fn model(&self, symbol: &Symbol, files: ModelFiles<'_>) -> Result<Option<PartModel>, String> {
        let Self(fields) = self;
        let kind = if fields.device.is_empty() { &symbol.prefix } else { &fields.device };
        if fields.library.is_empty() && matches!(kind.as_str(), "V" | "I") {
            return Ok(None);
        }
        let mut shelf = Shelf::new(files);
        let part = Part { fields, prefix: &symbol.prefix, value: &symbol.value, symbol };
        let found = find(&part, &mut shelf).map_err(|reason| loss(&reason))?;
        let Found::Model { model: id, copies } = found else { return Ok(None) };
        let model = shelf.into_models().into_iter().find(|model| model.id == id);
        Ok(model.map(|model| PartModel { model, copies }))
    }
}
