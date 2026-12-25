//! Numbers as KiCad writes them.

/// Millionths, such as nanometres in mm. Exact, while KiCad stops after ten digits, which none of its lengths exceeds.
pub fn decimal(millionths: i64) -> String {
    let sign = if millionths < 0 { "-" } else { "" };
    let (whole, part) = (millionths.unsigned_abs() / 1_000_000, millionths.unsigned_abs() % 1_000_000);
    trimmed(&format!("{sign}{whole}.{part:06}")).to_owned()
}

/// What `fmt::format` makes of a number with `{:.10g}`.
pub fn general(value: f64) -> String {
    const DIGITS: i32 = 10;
    let scientific = format!("{value:.*e}", DIGITS as usize - 1);
    let Some((digits, exponent)) = scientific.split_once('e') else { return scientific };
    match exponent.parse::<i32>() {
        Ok(exponent @ -4..DIGITS) => trimmed(&format!("{value:.*}", (DIGITS - 1 - exponent) as usize)).to_owned(),
        Ok(exponent) => {
            let sign = if exponent < 0 { '-' } else { '+' };
            format!("{}e{sign}{:02}", trimmed(digits), exponent.unsigned_abs())
        }
        Err(_) => scientific,
    }
}

/// `FormatDouble2Str`, which writes small numbers without an exponent.
pub fn fraction(value: f64) -> String {
    if value != 0.0 && value.abs() <= 0.0001 { trimmed(&format!("{value:.16}")).to_owned() } else { general(value) }
}

fn trimmed(number: &str) -> &str {
    if number.contains('.') { number.trim_end_matches('0').trim_end_matches('.') } else { number }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_look_as_kicad_writes_them() {
        let lengths =
            [(0, "0"), (-1, "-0.000001"), (250_000, "0.25"), (1_600_000, "1.6"), (-2_147_483_647, "-2147.483647")];
        for (nm, text) in lengths {
            assert_eq!(decimal(nm), text);
        }
        let numbers = [
            (0.0, "0"),
            (45.0, "45"),
            (33.333333, "33.333333"),
            (0.0001, "0.0001"),
            (0.000099, "9.9e-05"),
            (0.243902439024, "0.243902439"),
            (12_345_678_901.0, "1.23456789e+10"),
            (100.0, "100"),
        ];
        for (value, text) in numbers {
            assert_eq!(general(value), text);
        }
        let fractions = [(0.000012, "0.000012"), (0.0001, "0.0001"), (0.25, "0.25"), (-0.5, "-0.5")];
        for (value, text) in fractions {
            assert_eq!(fraction(value), text);
        }
    }
}
