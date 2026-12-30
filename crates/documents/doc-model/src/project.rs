use std::sync::Arc;

use allsmith_electronics_model::{Board, Catalog, Circuit, Footprint, SimulationModel, Symbol};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::{
    Assembly, AssemblyId, BoardId, CircuitId, Drawing, DrawingId, Member, NamedNumber, Part, PartId,
    lookup::member_name,
};

pub const SCHEMA_VERSION: u32 = 3;

/// How lengths are shown and typed. Storage is always millimetres.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum DisplayUnits {
    #[default]
    Millimeters,
    Inches,
}

impl DisplayUnits {
    pub fn millimeters_per_unit(self) -> f64 {
        match self {
            Self::Millimeters => 1.0,
            Self::Inches => 25.4,
        }
    }

    /// Converts a stored length to the shown one.
    pub fn from_millimeters(self, stored: f64) -> f64 {
        stored / self.millimeters_per_unit()
    }
}

#[derive(Debug, Clone, PartialEq, TS, Serialize)]
#[ts(export)]
pub struct Project {
    pub name: String,
    pub units: DisplayUnits,
    /// In the order in which they were added.
    pub numbers: Vec<NamedNumber>,
    pub parts: Vec<Part>,
    pub assemblies: Vec<Assembly>,
    pub drawings: Vec<Drawing>,
    pub circuits: Vec<Arc<Circuit>>,
    pub boards: Vec<Arc<Board>>,
    /// Copies that belong to the project (A147), like the footprints.
    pub symbols: Vec<Arc<Symbol>>,
    pub footprints: Vec<Arc<Footprint>>,
    pub simulation_models: Vec<Arc<SimulationModel>>,
}

impl Project {
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            units: DisplayUnits::default(),
            numbers: Vec::new(),
            parts: Vec::new(),
            assemblies: Vec::new(),
            drawings: Vec::new(),
            circuits: Vec::new(),
            boards: Vec::new(),
            symbols: Vec::new(),
            footprints: Vec::new(),
            simulation_models: Vec::new(),
        }
    }

    pub fn part(&self, id: PartId) -> Option<&Part> {
        self.parts.iter().find(|part| part.id == id)
    }

    pub fn assembly(&self, id: AssemblyId) -> Option<&Assembly> {
        self.assemblies.iter().find(|assembly| assembly.id == id)
    }

    pub fn drawing(&self, id: DrawingId) -> Option<&Drawing> {
        self.drawings.iter().find(|drawing| drawing.id == id)
    }

    pub fn circuit(&self, id: CircuitId) -> Option<&Arc<Circuit>> {
        self.circuits.iter().find(|circuit| circuit.id == id)
    }

    pub fn board(&self, id: BoardId) -> Option<&Arc<Board>> {
        self.boards.iter().find(|board| board.id == id)
    }

    /// `None` when the part or board was deleted.
    pub fn name_of(&self, member: Member) -> Option<&str> {
        member_name(self, member).ok()
    }

    pub fn circuit_of(&self, board: &Board) -> Option<&Arc<Circuit>> {
        board.circuit.and_then(|id| self.circuit(id))
    }

    pub fn board_of(&self, circuit: CircuitId) -> Option<&Arc<Board>> {
        self.boards.iter().find(|board| board.circuit == Some(circuit))
    }

    pub fn catalog(&self) -> Catalog<'_> {
        Catalog { symbols: &self.symbols, footprints: &self.footprints, simulation_models: &self.simulation_models }
    }
}
