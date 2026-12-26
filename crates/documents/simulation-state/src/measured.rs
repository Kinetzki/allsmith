use serde::Serialize;

/// What came out for a measurement of the test setup.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Measured {
    pub name: String,
    #[serde(flatten)]
    pub outcome: Outcome,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Outcome {
    Volts(f64),
    NoValue(NoValue),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum NoValue {
    /// The voltage of the net means nothing (A306).
    NetIsHeld,
    NoSuchNet,
    /// The simulation has no point before or after it.
    OutsideTheSimulation,
    /// It belongs to another kind of calculation.
    OtherCalculation,
}
