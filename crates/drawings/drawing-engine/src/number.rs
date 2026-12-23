use allsmith_doc_model::DisplayUnits;

/// A length as a drawing in the given units shows it.
pub fn format_length(millimeters: f64, units: DisplayUnits) -> String {
    let decimals = match units {
        DisplayUnits::Millimeters => 2,
        DisplayUnits::Inches => 3,
    };
    format_number(units.from_millimeters(millimeters), decimals)
}

pub fn format_angle(degrees: f64) -> String {
    format_number(degrees, 2)
}

/// Rounded half up, without trailing zeros. Needs at least one decimal.
fn format_number(value: f64, decimals: usize) -> String {
    let steps = 10f64.powi(decimals as i32);
    // The nudge lets a measured 3.17499999999 round like the 3.175 it stands for.
    let rounded = (value * steps + 1e-6).round() / steps;
    let text = format!("{rounded:.decimals$}");
    text.trim_end_matches('0').trim_end_matches('.').to_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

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
            assert_eq!(format_length(value, DisplayUnits::Millimeters), text, "{value}");
        }
    }

    #[test]
    fn inches_have_up_to_three_decimals() {
        for (millimeters, text) in [(25.4, "1"), (3.175, "0.125"), (1.5875, "0.063"), (0.01, "0"), (2540.0, "100")] {
            assert_eq!(format_length(millimeters, DisplayUnits::Inches), text, "{millimeters}");
        }
    }
}
