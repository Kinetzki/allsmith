//! What stands around a circuit while it is simulated, and what is asked of it (D72).

use std::collections::BTreeSet;

use allsmith_doc_checks::{Check, Within, ensure, invalid, name};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::{NetName, Quantity, check::net};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct TestSetup {
    /// The net that counts as 0 V. When left out, it is `GND`, or the only net with a ground symbol.
    #[serde(default)]
    pub zero: Option<NetName>,
    /// What supplies the circuit. The circuit itself has none, not even at a net such as `+5V`.
    pub sources: Vec<Source>,
    pub calculation: Calculation,
    #[serde(default)]
    pub measurements: Vec<Measurement>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Source {
    /// Such as `supply`. Unique in the test setup.
    pub name: String,
    pub plus: Place,
    /// The 0 V net when left out.
    #[serde(default)]
    pub minus: Option<Place>,
    pub gives: Supplied,
}

/// Where a source or a measurement is connected.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Place {
    /// Its name, such as `VIN`.
    Net(NetName),
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
pub enum Supplied {
    ConstantVoltage { volts: Quantity },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
pub enum Calculation {
    /// The voltages once nothing changes any more.
    AtRest,
    OverTime {
        /// How long, in seconds.
        duration: Quantity,
        #[serde(default)]
        start: Start,
        /// In seconds. Chosen to fit when left out.
        #[serde(default)]
        largest_step: Option<Quantity>,
    },
    /// How much of a small signal at one source arrives at each net.
    OverFrequency {
        /// In hertz.
        from: Quantity,
        to: Quantity,
        #[serde(default = "usual_points")]
        points_per_decade: u16,
        /// The name of the source that gives the signal.
        input: String,
    },
}

fn usual_points() -> u16 {
    20
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Start {
    /// With everything as it is after a long time.
    #[default]
    AtRest,
    /// With everything at 0 V, as when it is switched on.
    FromZero,
}

/// The voltage at one place.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Measurement {
    /// Unique in the test setup.
    pub name: String,
    pub plus: Place,
    /// The 0 V net when left out.
    #[serde(default)]
    pub minus: Option<Place>,
    pub value: Reading,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
pub enum Reading {
    /// Of a calculation at rest.
    AtRest,
    /// Of a calculation over time, in seconds from its start.
    AtTime { time: Quantity },
}

impl TestSetup {
    /// What is wrong with it in any circuit.
    pub fn check(&self) -> Check {
        if let Some(zero) = &self.zero {
            net("zero", zero)?;
        }
        self.calculation.check(&self.sources).within("calculation")?;
        unique("sources", self.sources.iter().map(|source| &source.name))?;
        unique("measurements", self.measurements.iter().map(|measurement| &measurement.name))?;
        for (index, source) in self.sources.iter().enumerate() {
            places(&source.plus, source.minus.as_ref()).within_item("sources", index)?;
        }
        for (index, Measurement { plus, minus, value, .. }) in self.measurements.iter().enumerate() {
            places(plus, minus.as_ref()).within_item("measurements", index)?;
            value.check(&self.calculation).within_item("measurements", index)?;
        }
        Ok(())
    }
}

impl Calculation {
    fn check(&self, sources: &[Source]) -> Check {
        match self {
            Self::AtRest => Ok(()),
            Self::OverTime { duration, largest_step, .. } => {
                positive("duration", *duration)?;
                let Some(step) = largest_step else { return Ok(()) };
                positive("largest_step", *step)?;
                ensure(step <= duration, "largest_step", "must not be longer than the whole time")
            }
            Self::OverFrequency { from, to, points_per_decade, input } => {
                positive("from", *from)?;
                ensure(to > from, "to", "must be above the lowest frequency")?;
                ensure((1..=1000).contains(points_per_decade), "points_per_decade", "must be from 1 to 1000")?;
                ensure(sources.iter().any(|source| source.name == *input), "input", "must be the name of a source")
            }
        }
    }
}

impl Reading {
    fn check(&self, calculation: &Calculation) -> Check {
        match (self, calculation) {
            (Self::AtRest, Calculation::AtRest) => Ok(()),
            (Self::AtTime { time }, Calculation::OverTime { duration, .. }) => {
                ensure((Quantity::ZERO..=*duration).contains(time), "value.time", "must lie within the simulated time")
            }
            (Self::AtRest, _) => Err(invalid("value", "belongs to a calculation at rest")),
            (Self::AtTime { .. }, _) => Err(invalid("value", "belongs to a calculation over time")),
        }
    }
}

fn positive(field: &str, value: Quantity) -> Check {
    ensure(value > Quantity::ZERO, field, "must be above 0")
}

fn places(plus: &Place, minus: Option<&Place>) -> Check {
    let Place::Net(high) = plus;
    net("plus", high)?;
    if let Some(Place::Net(low)) = minus {
        net("minus", low)?;
        ensure(low != high, "minus", "must be another net than plus")?;
    }
    Ok(())
}

fn unique<'a>(list: &str, names: impl Iterator<Item = &'a String>) -> Check {
    let mut seen = BTreeSet::new();
    for (index, own) in names.enumerate() {
        name("name", own).within_item(list, index)?;
        ensure(seen.insert(own), "name", "is used twice").within_item(list, index)?;
    }
    Ok(())
}
