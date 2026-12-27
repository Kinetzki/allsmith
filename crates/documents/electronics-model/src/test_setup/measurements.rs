//! What is taken from the curves of a simulation (A313).

use allsmith_doc_checks::{Check, Within, ensure, invalid, name};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::{Calculation, Place, ends, pin};
use crate::Quantity;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(deny_unknown_fields)]
#[ts(export, export_to = "simulation/")]
pub struct Measurement {
    /// Unique among the measurements.
    pub name: String,
    pub of: Measurand,
    pub value: Reading,
    /// Only this part of the time counts. For values over time that belong to no single moment.
    #[serde(default)]
    pub during: Option<TimeSpan>,
    /// The value has to be this or more, or the measurement has not passed.
    #[serde(default)]
    pub at_least: Option<Quantity>,
    #[serde(default)]
    pub at_most: Option<Quantity>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
#[ts(export, export_to = "simulation/")]
pub enum Measurand {
    /// Between two places.
    Voltage {
        plus: Place,
        /// The 0 V net when left out.
        #[serde(default)]
        minus: Option<Place>,
    },
    /// That flows into a pin such as `R1.1`.
    Current(String),
    /// That a component such as `R1` takes up. Not over frequency.
    Power(String),
}

/// In seconds from the start of the simulation.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(deny_unknown_fields)]
#[ts(export, export_to = "simulation/")]
pub struct TimeSpan {
    #[serde(default)]
    pub from: Quantity,
    /// The end when left out.
    #[serde(default)]
    pub to: Option<Quantity>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
#[ts(export, export_to = "simulation/")]
pub enum Reading {
    /// Of a calculation at rest.
    AtRest,
    /// Over time, like all up to `reached`. In seconds from the start.
    AtTime {
        time: Quantity,
    },
    Lowest,
    Highest,
    Average,
    /// The root mean square.
    Effective,
    /// From the lowest to the highest value.
    Ripple,
    /// How often it repeats itself, in hertz.
    Frequency,
    /// The time when it has this value first.
    Reached {
        level: Quantity,
    },
    /// Over frequency, like all that follow. How large it is compared with the input, in dB.
    Gain {
        frequency: Quantity,
    },
    /// How far it is ahead of the input, in degrees.
    Angle {
        frequency: Quantity,
    },
    HighestGain,
    /// The frequency where the gain has dropped by 3 dB from the highest one.
    Cutoff {
        #[serde(default)]
        towards: Towards,
    },
}

/// Where the gain is looked at, beginning where it is highest.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export, export_to = "simulation/")]
pub enum Towards {
    #[default]
    HigherFrequencies,
    LowerFrequencies,
}

#[derive(PartialEq, Eq)]
enum Kind {
    AtRest,
    OverTime,
    OverFrequency,
}

impl Kind {
    /// Which calculation it is, for the reason in an error.
    fn name(&self) -> &'static str {
        match self {
            Self::AtRest => "at rest",
            Self::OverTime => "over time",
            Self::OverFrequency => "over frequency",
        }
    }
}

impl Calculation {
    fn kind(&self) -> Kind {
        match self {
            Self::AtRest => Kind::AtRest,
            Self::OverTime { .. } => Kind::OverTime,
            Self::OverFrequency { .. } => Kind::OverFrequency,
        }
    }
}

impl Reading {
    fn kind(&self) -> Kind {
        match self {
            Self::AtRest => Kind::AtRest,
            Self::AtTime { .. }
            | Self::Lowest
            | Self::Highest
            | Self::Average
            | Self::Effective
            | Self::Ripple
            | Self::Frequency
            | Self::Reached { .. } => Kind::OverTime,
            Self::Gain { .. } | Self::Angle { .. } | Self::HighestGain | Self::Cutoff { .. } => Kind::OverFrequency,
        }
    }

    fn check(&self, calculation: &Calculation) -> Check {
        if self.kind() != calculation.kind() {
            return Err(invalid("value", format!("belongs to a calculation {}", self.kind().name())));
        }
        match (self, calculation) {
            (Self::AtTime { time }, Calculation::OverTime { duration, .. }) => {
                ensure((Quantity::ZERO..=*duration).contains(time), "value.time", "must lie within the simulated time")
            }
            (Self::Gain { frequency } | Self::Angle { frequency }, Calculation::OverFrequency { from, to, .. }) => {
                let is_simulated = (*from..=*to).contains(frequency);
                ensure(is_simulated, "value.frequency", "must lie within the simulated frequencies")
            }
            _ => Ok(()),
        }
    }
}

impl Measurement {
    pub(super) fn check(&self, calculation: &Calculation) -> Check {
        self.of.check().within("of")?;
        self.value.check(calculation)?;
        if matches!(self.of, Measurand::Power(_)) {
            let has_power = calculation.kind() != Kind::OverFrequency;
            ensure(has_power, "of.power", "belongs to a calculation at rest or over time")?;
        }
        if let Some(part) = &self.during {
            let Calculation::OverTime { duration, .. } = calculation else {
                return Err(invalid("during", "belongs to a calculation over time"));
            };
            let has_part = !matches!(self.value, Reading::AtTime { .. });
            ensure(has_part, "during", "has no meaning for the value at one time")?;
            part.check(*duration).within("during")?;
        }
        let limits = self.at_least.zip(self.at_most);
        ensure(limits.is_none_or(|(least, most)| least <= most), "at_most", "must not be below at_least")
    }
}

impl Measurand {
    fn check(&self) -> Check {
        match self {
            Self::Voltage { plus, minus } => ends(plus, minus.as_ref()).within("voltage"),
            Self::Current(into) => pin("current", into),
            Self::Power(component) => name("power", component),
        }
    }
}

impl TimeSpan {
    fn check(&self, duration: Quantity) -> Check {
        let end = self.to.unwrap_or(duration);
        ensure(end <= duration, "to", "must lie within the simulated time")?;
        ensure((Quantity::ZERO..end).contains(&self.from), "from", "must lie before the end, and not before the start")
    }
}
