//! What a simulation with a variation finds out (D79). Its runs count from 1.

use allsmith_electronics_model::ComponentId;
use serde::Serialize;
use ts_rs::TS;

use crate::Unit;

/// Of a measurement in several runs.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, TS)]
#[ts(export, export_to = "simulation/")]
pub struct Spread {
    pub lowest: FoundIn,
    pub highest: FoundIn,
    /// A sweep and temperatures need not have it among their values.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub as_drawn: Option<f64>,
    /// How many runs have kept to the limits. None when the measurement has no limits.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub passed: Option<usize>,
    /// Runs that have none. They never count as passed.
    pub without_value: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, TS)]
#[ts(export, export_to = "simulation/")]
pub struct FoundIn {
    pub value: f64,
    pub run: usize,
}

/// What the variation adds to the measurements. Empty until the simulation is over.
#[derive(Debug, Clone, Default, PartialEq, Serialize, TS)]
#[ts(export, export_to = "simulation/")]
pub struct Varied {
    /// Whose `values` they are: the reference of a component, the name of a source, or `temperature`.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub name: Option<String>,
    /// Of `values`.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub unit: Option<Unit>,
    /// Of a sweep or temperatures, in their order.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    #[ts(optional, as = "Option<Vec<AtValue>>")]
    pub values: Vec<AtValue>,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub tolerances: Option<Tolerated>,
}

/// A run in which one value was different.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[ts(export, export_to = "simulation/")]
pub struct AtValue {
    pub run: usize,
    pub value: f64,
    /// In the order of the measurements. `null` for one that has none.
    pub measured: Vec<Option<f64>>,
}

/// Whose values have varied, and whose have not (D81).
#[derive(Debug, Clone, Default, PartialEq, Serialize, TS)]
#[ts(export, export_to = "simulation/")]
pub struct Tolerated {
    /// Components and sources.
    pub with: usize,
    /// Resistors, capacitors and inductors that nobody has given a tolerance.
    pub without: usize,
    /// Those whose field `Tolerance` cannot be read. They have not varied either.
    pub unreadable: Vec<UnreadTolerance>,
    /// For each measurement, what the parts do to it, the largest change first. Only "extremes" finds that out.
    pub influences: Vec<Vec<Influence>>,
}

#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[ts(export, export_to = "simulation/")]
pub struct UnreadTolerance {
    pub component: ComponentId,
    pub reference: String,
    pub text: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[ts(export, export_to = "simulation/")]
pub struct Influence {
    /// A reference such as `R1`, or the name of a source.
    pub part: String,
    /// By how much the measured value rises when the part goes to the upper end of its tolerance.
    pub change: f64,
}

/// What was different in a run.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[ts(export, export_to = "simulation/")]
pub struct ChangedValue {
    /// A reference such as `R1`, the name of a source, or `temperature`.
    pub name: String,
    pub value: f64,
    pub unit: Unit,
}
