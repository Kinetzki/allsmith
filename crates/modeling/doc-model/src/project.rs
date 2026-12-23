use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::{Assembly, AssemblyId, Drawing, DrawingId, Part, PartId};

pub const SCHEMA_VERSION: u32 = 1;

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
    pub parts: Vec<Part>,
    pub assemblies: Vec<Assembly>,
    pub drawings: Vec<Drawing>,
}

impl Project {
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            units: DisplayUnits::default(),
            parts: Vec::new(),
            assemblies: Vec::new(),
            drawings: Vec::new(),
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
}
