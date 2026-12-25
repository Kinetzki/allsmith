/// Millimetres with all six decimals, so that nothing is rounded.
pub fn mm(nanometres: i64) -> String {
    let sign = if nanometres < 0 { "-" } else { "" };
    let size = nanometres.unsigned_abs();
    format!("{sign}{}.{:06}", size / 1_000_000, size % 1_000_000)
}

/// Millimetres in steps of a micrometre, the finest that drill files know. A float decides what becomes of the middle
/// between two steps, as in KiCad.
pub fn rounded_mm(nanometres: i64) -> String {
    let written = format!("{:.3}", nanometres as f64 * 1e-6);
    if written == "-0.000" { "0.000".to_owned() } else { written }
}

/// The same without needless zeros at the end.
pub fn short_mm(nanometres: i64) -> String {
    let written = rounded_mm(nanometres);
    let short = written.trim_end_matches('0');
    if short.ends_with('.') { format!("{short}0") } else { short.to_owned() }
}
