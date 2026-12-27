//! What gives and draws voltages and currents (A309).

use allsmith_doc_checks::{Check, Within, ensure, invalid};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::{Place, ends, positive};
use crate::Quantity;

const MOST_POINTS: usize = 10_000;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(deny_unknown_fields)]
#[ts(export, export_to = "simulation/")]
pub struct Source {
    /// Such as `supply`. Unique among the sources and loads.
    pub name: String,
    pub plus: Place,
    /// The 0 V net when left out.
    #[serde(default)]
    pub minus: Option<Place>,
    pub gives: Supplied,
    /// In ohms, for a voltage that drops under load, as that of a battery.
    #[serde(default)]
    pub inner_resistance: Option<Quantity>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export, export_to = "simulation/")]
pub enum Supplied {
    /// In volts.
    Voltage(Signal),
    /// In amperes. It flows out of `plus` into the circuit.
    Current(Signal),
}

/// How a voltage or a current goes on over time. All times are in seconds.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
#[ts(export, export_to = "simulation/")]
pub enum Signal {
    Constant {
        value: Quantity,
    },
    Sine {
        /// The middle between highest and lowest value.
        #[serde(default)]
        offset: Quantity,
        /// From the middle to the highest value.
        amplitude: Quantity,
        /// In hertz.
        frequency: Quantity,
    },
    /// Goes from `low` to `high` and back.
    Pulses {
        #[serde(default)]
        low: Quantity,
        high: Quantity,
        /// Before the first edge.
        #[serde(default)]
        delay: Quantity,
        /// How long an edge takes. When left out, 1/1000 of the pulse or of the pause, whichever is shorter.
        #[serde(default)]
        rise: Option<Quantity>,
        #[serde(default)]
        fall: Option<Quantity>,
        /// Between the edges. It stays `high` when left out.
        #[serde(default)]
        width: Option<Quantity>,
        /// From one pulse to the next. There is only one when left out.
        #[serde(default)]
        period: Option<Quantity>,
    },
    /// Straight lines between points, each a time and a value. The last value stays.
    Points {
        points: Vec<[Quantity; 2]>,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(deny_unknown_fields)]
#[ts(export, export_to = "simulation/")]
pub struct Load {
    /// Such as `lamp`. Unique among the sources and loads.
    pub name: String,
    pub plus: Place,
    /// The 0 V net when left out.
    #[serde(default)]
    pub minus: Option<Place>,
    pub draws: Demand,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export, export_to = "simulation/")]
pub enum Demand {
    /// In amperes, from `plus` to `minus`, whatever the voltage is.
    Current(Quantity),
    /// In ohms.
    Resistance(Quantity),
}

impl Source {
    pub(super) fn check(&self) -> Check {
        ends(&self.plus, self.minus.as_ref())?;
        match &self.gives {
            Supplied::Voltage(signal) => signal.check().within("gives.voltage")?,
            Supplied::Current(signal) => signal.check().within("gives.current")?,
        }
        let Some(resistance) = self.inner_resistance else { return Ok(()) };
        positive("inner_resistance", resistance)?;
        let is_voltage = matches!(self.gives, Supplied::Voltage(_));
        ensure(is_voltage, "inner_resistance", "belongs to a source that gives a voltage")
    }
}

impl Supplied {
    pub fn signal(&self) -> &Signal {
        match self {
            Self::Voltage(signal) | Self::Current(signal) => signal,
        }
    }
}

impl Load {
    pub(super) fn check(&self) -> Check {
        ends(&self.plus, self.minus.as_ref())?;
        match self.draws {
            Demand::Current(current) => positive("draws.current", current),
            Demand::Resistance(resistance) => positive("draws.resistance", resistance),
        }
    }
}

impl Signal {
    fn check(&self) -> Check {
        match self {
            Self::Constant { .. } => Ok(()),
            Self::Sine { frequency, .. } => positive("frequency", *frequency),
            Self::Pulses { delay, rise, fall, width, period, .. } => {
                ensure(*delay >= Quantity::ZERO, "delay", "must not be below 0")?;
                for (field, time) in [("rise", rise), ("fall", fall), ("width", width), ("period", period)] {
                    time.map_or(Ok(()), |time| positive(field, time))?;
                }
                let Some(period) = period else { return Ok(()) };
                let width = width.ok_or_else(|| invalid("width", "is missing, because the pulses are repeated"))?;
                let edges: f64 = [rise, fall].into_iter().flatten().map(|edge| edge.get()).sum();
                let fits = width.get() + edges < period.get();
                ensure(fits, "period", "must be longer than the pulse and both its edges")
            }
            Self::Points { points } => {
                ensure((1..=MOST_POINTS).contains(&points.len()), "points", "must be from 1 to 10000 points")?;
                ensure(points[0][0] >= Quantity::ZERO, "points[0]", "must not lie before the start")?;
                let back = points.windows(2).position(|pair| pair[1][0] <= pair[0][0]);
                back.map_or(Ok(()), |index| {
                    Err(invalid(format!("points[{}]", index + 1), "must lie after the point before it"))
                })
            }
        }
    }
}
