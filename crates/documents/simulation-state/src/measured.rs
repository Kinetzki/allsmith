use serde::Serialize;

/// What came out for a measurement of the test setup.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Measured {
    pub name: String,
    #[serde(flatten)]
    pub outcome: Outcome,
    /// None when the measurement has no limits.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub passed: Option<bool>,
    /// References of components that touch what was measured, but are left out. Their part in it is missing (A307).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub without: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(untagged)]
pub enum Outcome {
    Value { value: f64, unit: Unit },
    NoValue { no_value: NoValue },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub enum Unit {
    #[serde(rename = "V")]
    Volts,
    #[serde(rename = "A")]
    Amperes,
    #[serde(rename = "W")]
    Watts,
    #[serde(rename = "s")]
    Seconds,
    #[serde(rename = "Hz")]
    Hertz,
    #[serde(rename = "dB")]
    Decibels,
    #[serde(rename = "°")]
    Degrees,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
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
        Self::NoValue { no_value }
    }
}
