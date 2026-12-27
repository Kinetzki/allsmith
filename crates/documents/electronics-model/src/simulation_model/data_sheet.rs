//! The few values of a data sheet that say how a part behaves (A318).

use std::ops::RangeInclusive;

use allsmith_doc_checks::{Check, ensure, invalid};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::Quantity;

/// In volts, amperes, ohms, farads, henries, coulombs, hertz and seconds. Voltages and currents of a PNP or P-channel
/// transistor are given without their sign.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
#[ts(export, export_to = "simulation/")]
pub enum DataSheet {
    /// With the pins A and K.
    Diode {
        forward_voltage: Quantity,
        /// With which the forward voltage was measured.
        forward_current: Quantity,
        /// From here on it conducts backwards. When left out, it never does.
        #[serde(default)]
        breakdown_voltage: Option<Quantity>,
        #[serde(default)]
        capacitance: Option<Quantity>,
    },
    /// With the pins A and K.
    ZenerDiode {
        zener_voltage: Quantity,
        /// With which the Zener voltage was measured.
        zener_current: Quantity,
        /// How much the voltage rises with the current, there.
        #[serde(default)]
        zener_resistance: Option<Quantity>,
    },
    /// With the pins A and K.
    Led {
        forward_voltage: Quantity,
        /// With which the forward voltage was measured.
        forward_current: Quantity,
    },
    /// With the pins C, B and E.
    BipolarTransistor {
        polarity: Polarity,
        /// The current of the collector is this many times that of the base.
        gain: Quantity,
        /// Of the collector, with which gain and voltage were measured.
        collector_current: Quantity,
        base_emitter_voltage: Quantity,
    },
    /// With the pins D, G and S. Its diode stores no charge, there is no capacitance between drain and source, and the
    /// resistance inside its gate (Rg) is missing. So how far a fast edge at its drain lifts its gate is a rough
    /// estimate even with `gate_drain_charge`: mostly too much, by up to three times, but too little where Rg is not
    /// small beside the resistor at the gate.
    Mosfet {
        channel: Channel,
        threshold_voltage: Quantity,
        on_resistance: Quantity,
        /// Between gate and source, with which that resistance was measured.
        gate_voltage: Quantity,
        /// Of the gate, called Ciss.
        #[serde(default)]
        input_capacitance: Option<Quantity>,
        /// Between gate and drain, called Qgd. It needs `drain_voltage` and `input_capacitance`.
        #[serde(default)]
        gate_drain_charge: Option<Quantity>,
        /// With which that charge was measured, or the supply of the circuit if that is lower.
        #[serde(default)]
        drain_voltage: Option<Quantity>,
    },
    /// With the pins IN+, IN-, V+, V- and OUT.
    OpAmp {
        /// The frequency at which it no longer amplifies.
        gain_bandwidth: Quantity,
        /// How fast the output can change, in volts per second.
        slew_rate: Quantity,
        /// From V- to V+, with which the next two were measured.
        supply_voltage: Quantity,
        /// The output reaches this at most, seen from V-.
        highest_output: Quantity,
        lowest_output: Quantity,
        /// That the output gives or takes up at most.
        output_current: Quantity,
        /// That it takes itself.
        supply_current: Quantity,
    },
    /// With the pins IN+, IN-, V+, V- and OUT.
    Comparator {
        output: OutputStage,
        /// Until the output follows the inputs.
        delay: Quantity,
        /// The voltage of the output against V- while it is low.
        low_voltage: Quantity,
        /// That the output takes up then.
        low_current: Quantity,
        /// That it takes itself.
        supply_current: Quantity,
    },
    /// With the pins IN, GND and OUT.
    LinearRegulator {
        output_voltage: Quantity,
        /// By how much the input has to be higher than the output.
        dropout_voltage: Quantity,
        /// The highest one, at which the dropout voltage was measured.
        output_current: Quantity,
        /// That it takes itself.
        supply_current: Quantity,
    },
    /// With the pins + and -.
    Battery { voltage: Quantity, inner_resistance: Quantity },
    /// With its losses, and the pins 1 and 2.
    Capacitor {
        capacitance: Quantity,
        series_resistance: Quantity,
        #[serde(default)]
        series_inductance: Option<Quantity>,
    },
    /// With its losses, and the pins 1 and 2.
    Inductor {
        inductance: Quantity,
        /// Of the winding.
        series_resistance: Quantity,
    },
    /// With the pins 1 and 2. It stays as it is during a simulation.
    Switch {
        is_closed: bool,
        /// While it is closed.
        resistance: Quantity,
    },
    /// With the pins 1 and 2. It does not blow.
    Fuse { resistance: Quantity },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export, export_to = "simulation/")]
pub enum Polarity {
    Npn,
    Pnp,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export, export_to = "simulation/")]
pub enum Channel {
    N,
    P,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export, export_to = "simulation/")]
pub enum OutputStage {
    PushPull,
    /// It only pulls down, so it needs a resistor to a supply.
    OpenCollector,
}

impl DataSheet {
    pub fn pins(&self) -> &'static [&'static str] {
        match self {
            Self::Diode { .. } | Self::ZenerDiode { .. } | Self::Led { .. } => &["A", "K"],
            Self::BipolarTransistor { .. } => &["C", "B", "E"],
            Self::Mosfet { .. } => &["D", "G", "S"],
            Self::OpAmp { .. } | Self::Comparator { .. } => &["IN+", "IN-", "V+", "V-", "OUT"],
            Self::LinearRegulator { .. } => &["IN", "GND", "OUT"],
            Self::Battery { .. } => &["+", "-"],
            Self::Capacitor { .. } | Self::Inductor { .. } | Self::Switch { .. } | Self::Fuse { .. } => &["1", "2"],
        }
    }

    /// Whether a part can have these values, one by one and together.
    pub fn check(&self) -> Check {
        for (field, value, least) in self.values() {
            match least {
                Least::AboveZero => ensure(value > Quantity::ZERO, field, "must be above 0"),
                Least::Zero => ensure(value >= Quantity::ZERO, field, "must not be below 0"),
            }?;
            let is_usable = value == Quantity::ZERO || CALCULABLE.contains(&value.get());
            ensure(is_usable, field, "must be from 1e-15 to 1e15")?;
        }
        match *self {
            Self::Diode { forward_voltage, breakdown_voltage: Some(breakdown), .. } => {
                above(("breakdown_voltage", breakdown), ("forward_voltage", forward_voltage))
            }
            Self::ZenerDiode { zener_voltage, zener_current, zener_resistance: Some(resistance) } => {
                let is_possible = resistance.get() * zener_current.get() < zener_voltage.get();
                let voltage = zener_voltage.get();
                let reason = format!("times zener_current must be below zener_voltage, which is {voltage}");
                ensure(is_possible, "zener_resistance", &reason)
            }
            Self::Mosfet {
                threshold_voltage,
                gate_voltage,
                input_capacitance,
                gate_drain_charge,
                drain_voltage,
                ..
            } => {
                above(("gate_voltage", gate_voltage), ("threshold_voltage", threshold_voltage))?;
                check_gate_drain_charge(gate_drain_charge, drain_voltage, input_capacitance)
            }
            Self::OpAmp { supply_voltage, highest_output, lowest_output, .. } => {
                above(("highest_output", highest_output), ("lowest_output", lowest_output))?;
                let reason = format!("must not be above supply_voltage, which is {}", supply_voltage.get());
                ensure(highest_output <= supply_voltage, "highest_output", &reason)
            }
            _ => Ok(()),
        }
    }

    /// What these values leave out, and what that changes in a simulation. It ends a sentence that begins with
    /// "It lacks" (A458).
    pub fn lacks(&self) -> Option<&'static str> {
        match self {
            Self::Mosfet { input_capacitance: None, .. } => Some(
                "every capacitance of its gate, so it switches at once, and a fast edge at its drain does not lift its \
                 gate",
            ),
            Self::Mosfet { gate_drain_charge: None, .. } => Some(
                "the charge between gate and drain, so it switches too fast, and a fast edge at its drain does not \
                 lift its gate",
            ),
            _ => None,
        }
    }

    fn values(&self) -> Vec<(&'static str, Quantity, Least)> {
        use Least::{AboveZero, Zero};
        let given = |field, value: Option<Quantity>| value.map(|value| (field, value, AboveZero));
        match *self {
            Self::Diode { forward_voltage, forward_current, breakdown_voltage, capacitance } => {
                let always =
                    [("forward_voltage", forward_voltage, AboveZero), ("forward_current", forward_current, AboveZero)];
                let if_given = [given("breakdown_voltage", breakdown_voltage), given("capacitance", capacitance)];
                always.into_iter().chain(if_given.into_iter().flatten()).collect()
            }
            Self::ZenerDiode { zener_voltage, zener_current, zener_resistance } => {
                let always = [("zener_voltage", zener_voltage, AboveZero), ("zener_current", zener_current, AboveZero)];
                always.into_iter().chain(given("zener_resistance", zener_resistance)).collect()
            }
            Self::Led { forward_voltage, forward_current } => {
                vec![("forward_voltage", forward_voltage, AboveZero), ("forward_current", forward_current, AboveZero)]
            }
            Self::BipolarTransistor { polarity: _, gain, collector_current, base_emitter_voltage } => vec![
                ("gain", gain, AboveZero),
                ("collector_current", collector_current, AboveZero),
                ("base_emitter_voltage", base_emitter_voltage, AboveZero),
            ],
            Self::Mosfet {
                channel: _,
                threshold_voltage,
                on_resistance,
                gate_voltage,
                input_capacitance,
                gate_drain_charge,
                drain_voltage,
            } => {
                let always = [
                    ("threshold_voltage", threshold_voltage, AboveZero),
                    ("on_resistance", on_resistance, AboveZero),
                    ("gate_voltage", gate_voltage, AboveZero),
                ];
                let if_given = [
                    given("input_capacitance", input_capacitance),
                    given("gate_drain_charge", gate_drain_charge),
                    given("drain_voltage", drain_voltage),
                ];
                always.into_iter().chain(if_given.into_iter().flatten()).collect()
            }
            Self::OpAmp {
                gain_bandwidth,
                slew_rate,
                supply_voltage,
                highest_output,
                lowest_output,
                output_current,
                supply_current,
            } => vec![
                ("gain_bandwidth", gain_bandwidth, AboveZero),
                ("slew_rate", slew_rate, AboveZero),
                ("supply_voltage", supply_voltage, AboveZero),
                ("highest_output", highest_output, AboveZero),
                ("lowest_output", lowest_output, Zero),
                ("output_current", output_current, AboveZero),
                ("supply_current", supply_current, Zero),
            ],
            Self::Comparator { output: _, delay, low_voltage, low_current, supply_current } => vec![
                ("delay", delay, AboveZero),
                ("low_voltage", low_voltage, AboveZero),
                ("low_current", low_current, AboveZero),
                ("supply_current", supply_current, Zero),
            ],
            Self::LinearRegulator { output_voltage, dropout_voltage, output_current, supply_current } => vec![
                ("output_voltage", output_voltage, AboveZero),
                ("dropout_voltage", dropout_voltage, AboveZero),
                ("output_current", output_current, AboveZero),
                ("supply_current", supply_current, Zero),
            ],
            Self::Battery { voltage, inner_resistance } => {
                vec![("voltage", voltage, AboveZero), ("inner_resistance", inner_resistance, Zero)]
            }
            Self::Capacitor { capacitance, series_resistance, series_inductance } => {
                let always = [("capacitance", capacitance, AboveZero), ("series_resistance", series_resistance, Zero)];
                always.into_iter().chain(given("series_inductance", series_inductance)).collect()
            }
            Self::Inductor { inductance, series_resistance } => {
                vec![("inductance", inductance, AboveZero), ("series_resistance", series_resistance, Zero)]
            }
            Self::Switch { is_closed: _, resistance } | Self::Fuse { resistance } => {
                vec![("resistance", resistance, Zero)]
            }
        }
    }
}

/// Far beyond any part. What is calculated from numbers further out can become infinite.
const CALCULABLE: RangeInclusive<f64> = 1e-15..=1e15;

enum Least {
    AboveZero,
    Zero,
}

/// Its capacitance is a part of the whole one of the gate.
fn check_gate_drain_charge(charge: Option<Quantity>, drain: Option<Quantity>, whole: Option<Quantity>) -> Check {
    match (charge, drain, whole) {
        (None, None, _) => Ok(()),
        (None, Some(_), _) => Err(invalid("gate_drain_charge", "must be given with drain_voltage")),
        (Some(_), None, _) => Err(invalid("drain_voltage", "must be given with gate_drain_charge")),
        (Some(_), Some(_), None) => Err(invalid("input_capacitance", "must be given with gate_drain_charge")),
        (Some(charge), Some(drain), Some(whole)) => {
            let whole = whole.get();
            let reason = format!("divided by drain_voltage must be below input_capacitance, which is {whole:e}");
            ensure(charge.get() / drain.get() < whole, "gate_drain_charge", &reason)
        }
    }
}

fn above((field, value): (&str, Quantity), (other, limit): (&str, Quantity)) -> Check {
    ensure(value > limit, field, &format!("must be above {other}, which is {}", limit.get()))
}
