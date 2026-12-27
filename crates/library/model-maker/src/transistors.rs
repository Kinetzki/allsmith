//! Bipolar and MOS transistors.

use std::f64::consts::PI;

use allsmith_electronics_model::{Channel, Polarity};

use crate::device::{THERMAL_VOLTAGE, band_gap, device};

/// Between collector and emitter, where data sheets measure the gain.
const COLLECTOR_VOLTAGE: f64 = 5.0;

/// How little the collector current depends on that voltage. This is usual for small transistors.
const EARLY_VOLTAGE: f64 = 100.0;

/// The frequency at which it no longer amplifies. Without one, circuits that switch by themselves take the simulator
/// hundreds of times longer.
const TRANSIT_FREQUENCY: f64 = 150e6;

/// At most this flows at the threshold voltage. Small transistors are measured with less.
const THRESHOLD_CURRENT: f64 = 250e-6;

/// A transistor that is off has so many times the resistance of one that is on, as every real one leaks a little. Without
/// that, the simulator finds no solution when nothing else is connected to a drain, and a wrong one between two that are
/// off.
const OFF_TO_ON: f64 = 1e11;

const MOST_OFF_RESISTANCE: f64 = 1e9;

pub fn bipolar(polarity: Polarity, [gain, current, voltage]: [f64; 3]) -> Vec<String> {
    // Gain and current are those of the data sheet at its collector voltage, not without any.
    let early = 1.0 + (COLLECTOR_VOLTAGE - voltage).max(0.0) / EARLY_VOLTAGE;
    let resistance = 0.002 * voltage / (current + current / gain);
    let inner = 0.998 * voltage;
    // More than 2 V are several junctions, one behind the other.
    let emission = (inner / 2.0).max(1.0);
    let values = [
        ("is", current / early / (inner / (emission * THERMAL_VOLTAGE)).exp_m1()),
        ("bf", gain / early),
        ("nf", emission),
        ("nr", emission),
        ("vaf", EARLY_VOLTAGE),
        ("re", resistance),
        ("tf", 1.0 / (2.0 * PI * TRANSIT_FREQUENCY)),
        ("eg", band_gap(inner / emission)),
    ];
    let kind = match polarity {
        Polarity::Npn => "NPN",
        Polarity::Pnp => "PNP",
    };
    vec!["Q1 C B E Q".to_owned(), device("Q", kind, &values)]
}

pub fn mosfet(
    channel: Channel,
    [threshold, resistance, gate]: [f64; 3],
    input_capacitance: Option<f64>,
) -> Vec<String> {
    let (kind, sign) = match channel {
        Channel::N => ("NMOS", 1.0),
        Channel::P => ("PMOS", -1.0),
    };
    let above = gate - threshold;
    // The rest lies outside the channel, where the diode between source and drain has it as well.
    let inner = 0.99 * resistance;
    // The current grows with the square of the gate voltage, and begins so far below the threshold voltage that there it
    // has reached the current with which that was measured.
    let measured = 2.0 * inner * THRESHOLD_CURRENT.min(0.01 * above / resistance);
    let above_start = ((measured.sqrt() + (measured + 4.0 * above).sqrt()) / 2.0).powi(2);
    let values = [
        ("vto", sign * (gate - above_start)),
        ("kp", 1.0 / (inner * above_start)),
        ("lambda", 0.01),
        ("rd", resistance - inner),
    ];
    let off = (OFF_TO_ON * resistance).min(MOST_OFF_RESISTANCE);
    let mut lines = vec!["M1 D G S S M".to_owned(), format!("R1 D S {off:e}")];
    lines.extend(input_capacitance.map(|capacitance| format!("C1 G S {capacitance:e}")));
    lines.push(device("M", kind, &values));
    lines
}
