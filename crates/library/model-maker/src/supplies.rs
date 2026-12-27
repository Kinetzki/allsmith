//! Parts that hold a voltage.

/// Of the output voltage, which it loses up to the highest current.
const REGULATION: f64 = 0.002;

/// Times the highest current, from which on it lets the voltage go.
const LIMIT: f64 = 1.02;

/// From the output back into it, so that it takes next to nothing from a voltage that is higher than its own.
const REVERSE_RESISTANCE: f64 = 1e6;

/// Its output is a voltage that depends on the current. The current comes from the input.
pub fn linear_regulator([voltage, dropout, most, own_current]: [f64; 4]) -> Vec<String> {
    let wanted = format!("min({voltage:e},V(IN,GND)-I(Vout)*{:e})", dropout / most);
    let limit = format!("max(I(Vout)-{:e},0)*{:e}", LIMIT * most, 100.0 * voltage / most);
    vec![
        format!("Bout driven GND V={{{wanted}-{limit}-min(I(Vout),0)*{REVERSE_RESISTANCE:e}}}"),
        "Vout driven behind 0".to_owned(),
        format!("Rout behind OUT {:e}", REGULATION * voltage / most),
        "Fin IN GND Vout 1".to_owned(),
        format!("Bown IN GND I={{{own_current:e}*min(max(V(IN,GND),0),1)}}"),
    ]
}

pub fn battery([voltage, resistance]: [f64; 2]) -> Vec<String> {
    if resistance > 0.0 {
        vec![format!("V1 + inner {voltage:e}"), format!("R1 inner - {resistance:e}")]
    } else {
        vec![format!("V1 + - {voltage:e}")]
    }
}
