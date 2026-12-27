//! What is tried besides the circuit as it is drawn (D79).

use allsmith_doc_checks::{Check, Within, ensure, invalid, name};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::{Signal, Source};
use crate::Quantity;

const MOST_VALUES: usize = 50;
const MOST_TEMPERATURES: usize = 20;
/// In °C.
const COLDEST: f64 = -55.0;
const HOTTEST: f64 = 175.0;
const MOST_RUNS: u16 = 1000;

/// Each value is a calculation of its own (A315, A316).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
#[ts(export, export_to = "simulation/")]
pub enum Variation {
    /// One value takes others, one after the other. At most 50.
    Sweep { of: Swept, values: Series },
    /// In °C, from -55 to 175. At most 20. Without them it is 27 °C.
    Temperatures { values: Series },
    /// What the tolerances of the parts do to the measurements.
    Tolerances {
        way: Way,
        /// Those of components without a field `Tolerance`.
        #[serde(default)]
        of: Tolerances,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export, export_to = "simulation/")]
pub enum Swept {
    /// The value of a resistor, capacitor or inductor, such as `R1`.
    Component(String),
    /// What a source with a constant value gives, by its name.
    Source(String),
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
#[ts(export, export_to = "simulation/")]
pub enum Series {
    List(Vec<Quantity>),
    /// With the same distance from one to the next.
    Range {
        from: Quantity,
        to: Quantity,
        count: u16,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
#[ts(export, export_to = "simulation/")]
pub enum Way {
    /// Finds out which way each part pushes a measurement, then sets all of them to their worst side.
    Extremes,
    /// Every value is equally likely within its tolerance.
    Random {
        #[serde(default = "usual_runs")]
        runs: u16,
        /// The same number gives the same values again.
        #[serde(default)]
        starting_number: u32,
    },
}

fn usual_runs() -> u16 {
    100
}

/// In percent, up and down. What is left out does not vary.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(default, deny_unknown_fields)]
#[ts(export, export_to = "simulation/")]
pub struct Tolerances {
    pub resistors: Option<Quantity>,
    pub capacitors: Option<Quantity>,
    pub inductors: Option<Quantity>,
    /// Those with a constant value.
    pub sources: Option<Quantity>,
}

impl Variation {
    pub(super) fn check(&self, sources: &[Source]) -> Check {
        match self {
            Self::Sweep { of, values } => {
                of.check(sources).within("of")?;
                values.check(MOST_VALUES)
            }
            Self::Temperatures { values } => {
                values.check(MOST_TEMPERATURES)?;
                let is_bearable = values.values().iter().all(|value| (COLDEST..=HOTTEST).contains(value));
                ensure(is_bearable, "values", "must be from -55 to 175 °C")
            }
            Self::Tolerances { way, of } => {
                if let Way::Random { runs, .. } = way {
                    ensure((1..=MOST_RUNS).contains(runs), "way.runs", "must be from 1 to 1000")?;
                }
                of.check().within("of")
            }
        }
    }
}

impl Swept {
    fn check(&self, sources: &[Source]) -> Check {
        match self {
            Self::Component(reference) => name("component", reference),
            Self::Source(of) => {
                let source = sources.iter().find(|source| source.name == *of);
                let source = source.ok_or_else(|| invalid("source", "must be the name of a source"))?;
                let is_constant = matches!(source.gives.signal(), Signal::Constant { .. });
                ensure(is_constant, "source", "must be a source with a constant value")
            }
        }
    }
}

impl Series {
    pub fn values(&self) -> Vec<f64> {
        match self {
            Self::List(values) => values.iter().map(|value| value.get()).collect(),
            Self::Range { from, to, count } => {
                let (from, to, last) = (from.get(), to.get(), f64::from(count.saturating_sub(1).max(1)));
                // Counted from the nearer end, so that both ends come out exactly.
                let value = |index: f64| {
                    let part = index / last;
                    if part < 0.5 { from + (to - from) * part } else { to - (to - from) * (1.0 - part) }
                };
                (0..*count).map(|index| value(f64::from(index))).collect()
            }
        }
    }

    fn check(&self, most: usize) -> Check {
        let (field, count) = match self {
            Self::List(values) => ("values.list", values.len()),
            Self::Range { from, to, count } => {
                ensure(from != to, "values.range.to", "must be another value than the first")?;
                ensure(*count > 1, "values.range.count", "must be 2 or more")?;
                ("values.range.count", usize::from(*count))
            }
        };
        ensure((1..=most).contains(&count), field, &format!("must be from 1 to {most} values"))
    }
}

impl Tolerances {
    fn check(&self) -> Check {
        let all = [
            ("resistors", self.resistors),
            ("capacitors", self.capacitors),
            ("inductors", self.inductors),
            ("sources", self.sources),
        ];
        for (field, percent) in all {
            let is_fine = percent.is_none_or(|percent| (0.0..100.0).contains(&percent.get()));
            ensure(is_fine, field, "must be from 0 to below 100 percent")?;
        }
        Ok(())
    }
}
