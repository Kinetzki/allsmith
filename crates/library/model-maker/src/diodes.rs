//! Diodes, LEDs and Zener diodes.

use crate::device::{THERMAL_VOLTAGE, band_gap, device};

/// Up to this voltage a diode is as steep as one can be. With a higher one it is less steep, so that a hundredth of the
/// current still needs 70 % of the voltage, as with diodes of silicon.
const STEEPEST_DIODE: f64 = 0.4;

/// The same for an LED, where it is 80 %.
const STEEPEST_LED: f64 = 0.6;

/// Backwards it has so many times the resistance that it has forwards, as every real one leaks. The rest of its current
/// is the same at each voltage, so without that the simulator finds no voltages when all diodes of a rectifier block.
const OFF_TO_ON: f64 = 1e8;

/// How often its current multiplies by e between nothing and the current of the data sheet.
const ZENER_STEPS: f64 = 16.0;

/// The voltage of a Zener diode when its Zener current flows forward. Data sheets seldom have it on their first page.
const ZENER_FORWARD: f64 = 0.75;

pub fn diode(forward: [f64; 2], breakdown: Option<f64>, capacitance: Option<f64>) -> Vec<String> {
    let mut values = junction(forward, STEEPEST_DIODE).to_vec();
    if let Some(voltage) = breakdown {
        let [_, current] = forward;
        // Data sheets name a small current with it. How soft it is would otherwise depend on the forward voltage.
        values.extend([("bv", voltage), ("ibv", 0.01 * current), ("nbv", 1.0)]);
    }
    values.extend(capacitance.map(|capacitance| ("cjo", capacitance)));
    leaking(forward, &values)
}

pub fn led(forward: [f64; 2]) -> Vec<String> {
    leaking(forward, &junction(forward, STEEPEST_LED))
}

fn leaking([voltage, current]: [f64; 2], values: &[(&str, f64)]) -> Vec<String> {
    let leakage = format!("R1 A K {:e}", OFF_TO_ON * voltage / current);
    vec!["D1 A K D".to_owned(), leakage, device("D", "D", values)]
}

/// One diode for each direction. Backwards, a source takes the part of the voltage that hardly depends on the current.
pub fn zener_diode([voltage, current]: [f64; 2], resistance: Option<f64>) -> Vec<String> {
    let step = resistance.map_or(THERMAL_VOLTAGE, |resistance| resistance * current);
    let is_steep = voltage > ZENER_STEPS * step;
    let (steps, across) = if is_steep { (ZENER_STEPS, ZENER_STEPS * step) } else { (steps(voltage / step), voltage) };
    let mut lines = vec!["D1 A K FORWARD".to_owned()];
    if is_steep {
        lines.extend(["D2 K inner REVERSE".to_owned(), format!("V1 inner A {:e}", voltage - across)]);
    } else {
        lines.push("D2 K A REVERSE".to_owned());
    }
    let reverse = [
        ("is", current / steps.exp_m1()),
        ("n", across / (steps * THERMAL_VOLTAGE)),
        // With these two the voltage does not depend on the temperature.
        ("eg", across.max(0.1)),
        ("xti", 0.0),
    ];
    lines.extend([
        device("FORWARD", "D", &junction([ZENER_FORWARD, current], STEEPEST_DIODE)),
        device("REVERSE", "D", &reverse),
    ]);
    lines
}

/// Makes a diode have `voltage` with `current`, a hundredth of it across the resistance that every diode has.
fn junction([voltage, current]: [f64; 2], steepest: f64) -> [(&'static str, f64); 4] {
    let resistance = 0.01 * voltage / current;
    let inner = 0.99 * voltage;
    let emission = (inner / steepest).max(1.0);
    let saturation = current / (inner / (emission * THERMAL_VOLTAGE)).exp_m1();
    [("is", saturation), ("n", emission), ("rs", resistance), ("eg", band_gap(voltage))]
}

/// Solves `whole = steps / (1 - exp(-steps))`. Only with few steps does it matter that the current is 0 without voltage.
fn steps(whole: f64) -> f64 {
    (0..50).fold(whole, |steps, _| whole * -(-steps).exp_m1())
}
