//! What diodes and transistors have in common.

/// Of a junction at 27 °C, for which the simulator takes the values of a `.model`.
pub const THERMAL_VOLTAGE: f64 = 300.15 * 8.617_333_262e-5;

pub fn device(name: &str, kind: &str, values: &[(&str, f64)]) -> String {
    let values: Vec<String> = values.iter().map(|(name, value)| format!("{name}={value:e}")).collect();
    format!(".model {name} {kind}({})", values.join(" "))
}

/// For a junction with this voltage, so that it falls by 2 mV with each kelvin. That is usual for all of them.
pub fn band_gap(voltage: f64) -> f64 {
    voltage + 0.52
}
