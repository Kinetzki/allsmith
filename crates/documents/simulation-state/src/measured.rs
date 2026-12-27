use allsmith_electronics_model::{Passive, Quantity};
use serde::Serialize;
use ts_rs::TS;

use crate::Spread;

/// With as many digits as the simulator is sure of. So nobody sees a value at a limit that has not passed (A314).
pub fn rounded(value: f64) -> f64 {
    format!("{value:.5e}").parse().expect("it was written as a number")
}

/// What came out for a measurement of the test setup.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[ts(export, export_to = "simulation/")]
pub struct Measured {
    pub name: String,
    #[serde(flatten)]
    pub outcome: Outcome,
    /// Of the value and its limits.
    pub unit: Unit,
    /// As it was when the value was judged.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub at_least: Option<Quantity>,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub at_most: Option<Quantity>,
    /// None when the measurement has no limits, or when several runs were stopped before it was certain.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub passed: Option<bool>,
    /// References of components that touch what was measured, but are left out. Their part in it is missing (A307).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    #[ts(optional, as = "Option<Vec<String>>")]
    pub without: Vec<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export, export_to = "simulation/")]
pub enum Outcome {
    Value(f64),
    /// Of several runs.
    Spread(Spread),
    /// The reason.
    NoValue(NoValue),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[ts(export, export_to = "simulation/")]
pub enum Unit {
    #[serde(rename = "V")]
    Volts,
    #[serde(rename = "A")]
    Amperes,
    #[serde(rename = "W")]
    Watts,
    #[serde(rename = "Ω")]
    Ohms,
    #[serde(rename = "F")]
    Farads,
    #[serde(rename = "H")]
    Henries,
    #[serde(rename = "s")]
    Seconds,
    #[serde(rename = "Hz")]
    Hertz,
    #[serde(rename = "dB")]
    Decibels,
    #[serde(rename = "°")]
    Degrees,
    #[serde(rename = "°C")]
    Celsius,
}

impl From<Passive> for Unit {
    fn from(kind: Passive) -> Self {
        match kind {
            Passive::Resistor => Self::Ohms,
            Passive::Capacitor => Self::Farads,
            Passive::Inductor => Self::Henries,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export, export_to = "simulation/")]
pub enum NoValue {
    /// The voltage of the net means nothing (A306).
    NetIsHeld,
    /// The component is left out, or there is nothing to simulate for it.
    NotSimulated,
    /// The simulation has no point before or after it.
    OutsideTheSimulation,
    /// The curve does not get there.
    NeverReached,
    /// The curve does not repeat itself, at least not often enough to tell.
    NoPeriod,
    /// Nothing of the kind was recorded.
    NotRecorded,
}

impl From<NoValue> for Outcome {
    fn from(no_value: NoValue) -> Self {
        Self::NoValue(no_value)
    }
}
