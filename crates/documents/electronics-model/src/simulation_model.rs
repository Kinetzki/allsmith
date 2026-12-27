//! How components behave in a simulation (D74).

mod data_sheet;
mod kinds;
mod pins;

use std::collections::BTreeMap;

use allsmith_ids::SimulationModelId;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

pub use data_sheet::{Channel, DataSheet, OutputStage, Polarity};
pub use kinds::{DataSheetField, DataSheetKind, data_sheet_kinds};
pub use pins::{ModelCopy, PinPairs, matching_pins, pin_pairs};

use crate::{Quantity, quantity::is_same_value};

/// Belongs to the project, like a symbol. Several components can use the same (A321).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(deny_unknown_fields)]
#[ts(export, export_to = "simulation/")]
pub struct SimulationModel {
    pub id: SimulationModelId,
    pub name: String,
    pub behavior: Behavior,
}

/// What a part does, and who says so.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(tag = "origin", rename_all = "snake_case")]
#[ts(export, export_to = "simulation/")]
pub enum Behavior {
    /// The manufacturer, or whoever has written the text.
    File(ModelText),
    /// KiCad, for any part of this kind. It has the numbers of no data sheet.
    Generic(ModelText),
    DataSheet(DataSheet),
}

/// Who says how a part behaves.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export, export_to = "simulation/")]
pub enum ModelOrigin {
    File,
    Generic,
    DataSheet,
}

/// In the simulator's language. Only what has gone through the filter for such texts gets in here.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(deny_unknown_fields)]
#[ts(export, export_to = "simulation/")]
pub struct ModelText {
    /// What the file was called. None when the text was typed.
    #[serde(default)]
    pub file: Option<String>,
    /// The part in it that stands for the component.
    pub entry: String,
    /// Those of that part, in its order.
    pub pins: Vec<String>,
    /// Numbers that it needs, or takes instead of its own (A352).
    #[serde(default)]
    pub values: BTreeMap<String, Quantity>,
    pub lines: Vec<String>,
}

/// What a component is to a simulation, if its value alone does not say it (A304).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
#[ts(export, export_to = "simulation/")]
pub enum ComponentSimulation {
    Model {
        model: SimulationModelId,
        /// One in most parts. A part such as a double op-amp has a copy of the model for each half (A334).
        copies: Vec<ModelCopy>,
        /// The value for which the component got the model, once it has another one that the model may not fit (A456).
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        for_value: Option<String>,
    },
    /// On purpose, so nobody has to be told that it is missing (A305).
    LeftOut,
}

impl SimulationModel {
    /// Those that a component's pins have to be found for.
    pub fn pins(&self) -> Vec<&str> {
        match &self.behavior {
            Behavior::File(text) | Behavior::Generic(text) => text.pins.iter().map(String::as_str).collect(),
            Behavior::DataSheet(values) => values.pins().to_vec(),
        }
    }

    /// Whether a component that has this model can get another value without being asked about it (A456).
    pub(crate) fn also_fits(&self, value: &str) -> bool {
        is_same_value(&self.name, value) || self.behavior.origin() == ModelOrigin::Generic
    }
}

impl Behavior {
    pub fn origin(&self) -> ModelOrigin {
        match self {
            Self::File(_) => ModelOrigin::File,
            Self::Generic(_) => ModelOrigin::Generic,
            Self::DataSheet(_) => ModelOrigin::DataSheet,
        }
    }

    pub fn text(&self) -> Option<&ModelText> {
        match self {
            Self::File(text) | Self::Generic(text) => Some(text),
            Self::DataSheet(_) => None,
        }
    }

    /// Only known of data sheet values (A458). A text does not say what is missing in it.
    pub fn lacks(&self) -> Option<&'static str> {
        match self {
            Self::File(_) | Self::Generic(_) => None,
            Self::DataSheet(values) => values.lacks(),
        }
    }
}

impl ComponentSimulation {
    /// For the value that the component has.
    pub fn given(model: SimulationModelId, copies: Vec<ModelCopy>) -> Self {
        Self::Model { model, copies, for_value: None }
    }

    pub fn model(&self) -> Option<SimulationModelId> {
        match self {
            Self::Model { model, .. } => Some(*model),
            Self::LeftOut => None,
        }
    }
}
