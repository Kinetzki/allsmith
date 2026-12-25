use allsmith_electronics_model::{LibraryRef, NetName};
use schemars::JsonSchema;
use serde::Serialize;
use ts_rs::TS;

/// Where the board of a project does not fit its schematic (A155).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, JsonSchema, TS)]
#[serde(tag = "type", rename_all = "snake_case")]
#[ts(export)]
pub enum Difference {
    /// The schematic counts, but for a footprint the board.
    Property { reference: String, property: Property, circuit: String, board: String },
    /// The pad is connected as in the schematic now.
    Net { reference: String, pad: String, circuit: Option<NetName>, board: Option<NetName> },
    /// The component lies beside the board now.
    OnlyInCircuit { reference: String },
    /// The footprint belongs to the board alone now.
    OnlyOnBoard { reference: String },
    /// The schematic names a footprint that is neither on the board nor in the library.
    NoFootprint { reference: String, footprint: LibraryRef },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, JsonSchema, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum Property {
    Reference,
    Value,
    Footprint,
    Fitted,
}
