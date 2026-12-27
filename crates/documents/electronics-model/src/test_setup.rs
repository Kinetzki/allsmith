//! What stands around a circuit while it is simulated, and what is asked of it (D72).

mod measurements;
mod saved;
mod sources;
mod variation;

use std::{collections::BTreeSet, fmt};

use allsmith_doc_checks::{Check, Within, ensure, name};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

pub use measurements::{Measurand, Measurement, Reading, TimeSpan, Towards};
pub use saved::{SavedSetup, ShownCurve};
pub use sources::{Demand, Load, Signal, Source, Supplied};
pub use variation::{Series, Swept, Tolerances, Variation, Way};

use crate::{NetName, Quantity, check::net};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(deny_unknown_fields)]
#[ts(export, export_to = "simulation/")]
pub struct TestSetup {
    /// The net that counts as 0 V. When left out, it is `GND`, or the only net with a ground symbol.
    #[serde(default)]
    pub zero: Option<NetName>,
    /// What supplies the circuit. The circuit itself has none, not even at a net such as `+5V`.
    pub sources: Vec<Source>,
    /// What else draws a current. They can stand for parts that are left out.
    #[serde(default)]
    pub loads: Vec<Load>,
    pub calculation: Calculation,
    /// Pins such as `R1.1`, to record the current that flows into them. The voltages of all nets are recorded anyway.
    #[serde(default)]
    pub currents: Vec<String>,
    #[serde(default)]
    pub measurements: Vec<Measurement>,
    /// More than one calculation, each with something else in it.
    #[serde(default)]
    pub variation: Option<Variation>,
}

/// Where a source, a load or a measurement is connected.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export, export_to = "simulation/")]
pub enum Place {
    /// Its name, such as `VIN`.
    Net(NetName),
    /// The net of a pin such as `U1.3`, for a net that nobody has named.
    Pin(String),
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
#[ts(export, export_to = "simulation/")]
pub enum Calculation {
    /// The voltages once nothing changes any more.
    AtRest,
    OverTime {
        /// How long, in seconds.
        duration: Quantity,
        #[serde(default)]
        start: Start,
        /// In seconds. Only needed when the usual steps are too long.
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

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export, export_to = "simulation/")]
pub enum Start {
    /// With everything as it is after a long time.
    #[default]
    AtRest,
    /// With everything at 0 V, as when it is switched on. An oscillator may need this to begin.
    FromZero,
}

impl TestSetup {
    /// What is wrong with it in any circuit.
    pub fn check(&self) -> Check {
        if let Some(zero) = &self.zero {
            net("zero", zero)?;
        }
        self.calculation.check(&self.sources).within("calculation")?;
        let mut names = BTreeSet::new();
        for (index, source) in self.sources.iter().enumerate() {
            unique(&mut names, &source.name).and_then(|()| source.check()).within_item("sources", index)?;
        }
        for (index, load) in self.loads.iter().enumerate() {
            unique(&mut names, &load.name).and_then(|()| load.check()).within_item("loads", index)?;
        }
        for (index, current) in self.currents.iter().enumerate() {
            pin(&format!("currents[{index}]"), current)?;
        }
        let mut names = BTreeSet::new();
        for (index, measurement) in self.measurements.iter().enumerate() {
            let checked = unique(&mut names, &measurement.name).and_then(|()| measurement.check(&self.calculation));
            checked.within_item("measurements", index)?;
        }
        self.variation.as_ref().map_or(Ok(()), |variation| variation.check(&self.sources)).within("variation")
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

impl Place {
    fn check(&self, field: &str) -> Check {
        match self {
            Self::Net(name) => net(field, name),
            Self::Pin(name) => pin(field, name),
        }
    }
}

impl fmt::Display for Place {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Net(name) => name.fmt(f),
            Self::Pin(name) => name.fmt(f),
        }
    }
}

/// Whether the pin exists shows only in a circuit.
fn pin(field: &str, text: &str) -> Check {
    name(field, text)?;
    let is_whole = text.split_once('.').is_some_and(|(component, pin)| !component.is_empty() && !pin.is_empty());
    ensure(is_whole, field, "must be a reference and a pin, such as U1.3")
}

fn ends(plus: &Place, minus: Option<&Place>) -> Check {
    plus.check("plus")?;
    let Some(minus) = minus else { return Ok(()) };
    minus.check("minus")?;
    ensure(minus != plus, "minus", "must be another place than plus")
}

fn positive(field: &str, value: Quantity) -> Check {
    ensure(value > Quantity::ZERO, field, "must be above 0")
}

fn unique<'a>(known: &mut BTreeSet<&'a String>, own: &'a String) -> Check {
    name("name", own)?;
    ensure(known.insert(own), "name", "is used twice")
}
