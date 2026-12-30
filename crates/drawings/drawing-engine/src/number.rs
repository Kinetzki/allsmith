use allsmith_doc_model::DisplayUnits;

/// What the numbers of a dimension are given in.
#[derive(Debug, Clone, Copy)]
pub enum Unit {
    Length(DisplayUnits),
    Degrees,
}

impl Unit {
    /// A size on its own: up to 2 decimals, or 3 in inches.
    pub fn format(self, value: f64) -> String {
        format_number(self.converted(value), self.decimals()) + self.mark()
    }

    /// A size with a tolerance, or a tolerance. They have one decimal more.
    pub fn format_exact(self, value: f64) -> String {
        format_number(self.converted(value), self.decimals() + 1) + self.mark()
    }

    /// Both with a sign and the same number of decimals. Only 0 has neither.
    pub fn format_limits(self, limits: [f64; 2]) -> [String; 2] {
        let numbers = limits.map(|limit| format_number(self.converted(limit.abs()), self.decimals() + 1));
        let parts = numbers.each_ref().map(|number| number.split_once('.').unwrap_or((number, "")));
        let decimals = parts.map(|(_, decimals)| decimals.len()).into_iter().fold(0, usize::max);
        std::array::from_fn(|index| {
            let sign = if limits[index] < 0.0 { '−' } else { '+' };
            let number = match parts[index] {
                ("0", "") => "0".to_owned(),
                (whole, _) if decimals == 0 => format!("{sign}{whole}"),
                (whole, part) => format!("{sign}{whole}.{part:0<decimals$}"),
            };
            number + self.mark()
        })
    }

    fn converted(self, value: f64) -> f64 {
        match self {
            Self::Length(units) => units.from_millimeters(value),
            Self::Degrees => value,
        }
    }

    fn decimals(self) -> usize {
        match self {
            Self::Length(DisplayUnits::Inches) => 3,
            Self::Length(DisplayUnits::Millimeters) | Self::Degrees => 2,
        }
    }

    fn mark(self) -> &'static str {
        match self {
            Self::Length(_) => "",
            Self::Degrees => "°",
        }
    }
}

/// Rounded half up, without trailing zeros. Needs at least one decimal.
pub fn format_number(value: f64, decimals: usize) -> String {
    let steps = 10f64.powi(decimals as i32);
    // The nudge lets a measured 3.17499999999 round like the 3.175 it stands for.
    let rounded = (value * steps + 1e-6).round() / steps;
    let text = format!("{rounded:.decimals$}");
    text.trim_end_matches('0').trim_end_matches('.').to_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    const MM: Unit = Unit::Length(DisplayUnits::Millimeters);
    const INCHES: Unit = Unit::Length(DisplayUnits::Inches);

    #[test]
    fn millimetres_have_up_to_two_decimals_and_no_trailing_zeros() {
        for (value, text) in [
            (12.0, "12"),
            (12.5, "12.5"),
            (12.34, "12.34"),
            (12.345, "12.35"),
            (3.175, "3.18"),
            (3.174_999_999_9, "3.18"),
            (0.125, "0.13"),
            (9.999_999_999, "10"),
            (99.996, "100"),
            (0.0, "0"),
            (0.004, "0"),
            (100.0, "100"),
            (1_000_000.0, "1000000"),
        ] {
            assert_eq!(MM.format(value), text, "{value}");
        }
    }

    #[test]
    fn inches_have_up_to_three_decimals() {
        for (millimeters, text) in [(25.4, "1"), (3.175, "0.125"), (1.5875, "0.063"), (0.01, "0"), (2540.0, "100")] {
            assert_eq!(INCHES.format(millimeters), text, "{millimeters}");
        }
    }

    #[test]
    fn with_a_tolerance_there_is_one_decimal_more() {
        for (unit, value, text) in
            [(MM, 12.3456, "12.346"), (MM, 40.0, "40"), (INCHES, 0.1, "0.0039"), (Unit::Degrees, 0.125, "0.125°")]
        {
            assert_eq!(unit.format_exact(value), text, "{value}");
        }
    }

    #[test]
    fn two_limits_have_signs_and_as_many_decimals_as_each_other() {
        for (unit, limits, texts) in [
            (MM, [0.2, -0.1], ["+0.2", "−0.1"]),
            (MM, [0.2, -0.15], ["+0.20", "−0.15"]),
            (MM, [0.015, 0.0], ["+0.015", "0"]),
            (MM, [0.0, -0.1], ["0", "−0.1"]),
            (MM, [-0.004, -0.012], ["−0.004", "−0.012"]),
            (MM, [2.0, -1.0], ["+2", "−1"]),
            (MM, [2.0, 0.5], ["+2.0", "+0.5"]),
            (INCHES, [0.127, -0.254], ["+0.005", "−0.010"]),
            (Unit::Degrees, [0.5, 0.0], ["+0.5°", "0°"]),
        ] {
            assert_eq!(unit.format_limits(limits), texts, "{limits:?}");
        }
    }
}
