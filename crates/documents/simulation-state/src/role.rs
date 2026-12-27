use serde::Serialize;
use ts_rs::TS;

use crate::{PartInBasis, Unit, WhyLeftOut};

/// A component as the simulations of its circuit take it, whatever their test setup.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[ts(export, export_to = "simulation/")]
pub struct SimulatedPart {
    #[serde(flatten)]
    pub part: PartInBasis,
    #[serde(flatten)]
    pub role: Role,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, TS)]
#[serde(tag = "role", rename_all = "snake_case")]
#[ts(export, export_to = "simulation/")]
pub enum Role {
    /// Its value says how it behaves, and this is how it was read.
    Value {
        value: f64,
        unit: Unit,
    },
    /// The component names it.
    Model,
    LeftOut {
        reason: WhyLeftOut,
    },
    /// Such as a connector, or a part that somebody left out on purpose (A305).
    NothingToSimulate,
}
