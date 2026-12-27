use std::sync::Arc;

use allsmith_doc_checks::{DocError, find, identified};
use allsmith_ids::*;

use crate::*;

identified! {
    Circuit, CircuitId, "circuit";
    Page, PageId, "page";
    Component, ComponentId, "component";
    Wire, WireId, "wire";
    Label, LabelId, "net name";
    Supply, SupplyId, "supply symbol";
    PageText, MarkId, "text";
    Symbol, SymbolId, "symbol";
    Board, BoardId, "board";
    Footprint, FootprintId, "footprint";
    SimulationModel, SimulationModelId, "simulation model";
    SavedSetup, TestSetupId, "test setup";
    LooseFootprint, LooseId, "footprint without a component";
    Track, TrackId, "track";
    Via, ViaId, "via";
    Area, AreaId, "area";
    BoardText, MarkId, "text";
    BoardDrawing, MarkId, "drawing";
}

/// What circuits and boards refer to in their project.
#[derive(Debug, Clone, Copy, Default)]
pub struct Catalog<'a> {
    pub symbols: &'a [Arc<Symbol>],
    pub footprints: &'a [Arc<Footprint>],
    pub simulation_models: &'a [Arc<SimulationModel>],
}

impl<'a> Catalog<'a> {
    pub fn symbol(&self, id: SymbolId) -> Result<&'a Arc<Symbol>, DocError> {
        find(self.symbols, id)
    }

    pub fn footprint(&self, id: FootprintId) -> Result<&'a Arc<Footprint>, DocError> {
        find(self.footprints, id)
    }

    pub fn simulation_model(&self, id: SimulationModelId) -> Result<&'a Arc<SimulationModel>, DocError> {
        find(self.simulation_models, id)
    }
}
