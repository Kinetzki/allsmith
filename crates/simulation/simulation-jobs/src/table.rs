//! All points of a simulation as a table for a spreadsheet.

use std::{borrow::Cow, ops::Range};

use allsmith_csv_table as csv;
use allsmith_session::{ErrorCode, SessionError};
use allsmith_simulation_state::{Axis, Basis, Curves, Unit};

use crate::{
    Recorded,
    curves::{check_part, not_recorded, outside, readable, units, wanted},
    kept::Kept,
};

/// With the headings, as many as Excel opens (A403).
const MOST_LINES: usize = 1_048_576;
const MOST_CELLS: usize = 10_000_000;

#[derive(Debug, Clone, Default, PartialEq)]
pub struct TableRequest {
    /// All that were recorded, when it is empty. One that is named twice comes once.
    pub of: Vec<Recorded>,
    /// From and to, in seconds or hertz. The whole curves when left out.
    pub part: Option<[f64; 2]>,
}

/// CSV with a column for each curve and a line for each point, one run after the other.
pub fn table(kept: &Kept, basis: &Basis, request: &TableRequest) -> Result<String, SessionError> {
    let Some((first_run, first)) = kept.curves.first_key_value() else {
        return Err(SessionError::new(ErrorCode::NotFound, "none of the runs has kept its curves"));
    };
    check_part(&first.axis, request.part)?;
    let wanted = wanted(&request.of, first);
    let missing = wanted.iter().filter(|of| of.find(first).is_none());
    let missing: Vec<String> = missing.map(|of| not_recorded(of, basis)).collect();
    if !missing.is_empty() {
        return Err(SessionError::new(ErrorCode::NotFound, missing.join("; ")));
    }

    let run = kept.plan.has_variation().then(|| "run".to_owned());
    let swept = kept.plan.swept(*first_run).map(|value| heading(&value.name, value.unit));
    let axis = match first.axis {
        Axis::AtRest => None,
        Axis::Time(_) => Some(heading("time", Unit::Seconds)),
        Axis::Frequency(_) => Some(heading("frequency", Unit::Hertz)),
    };
    let curves = wanted.iter().flat_map(|of| {
        let is_held = matches!(of, Recorded::Net(net) if basis.held.contains(net));
        let warning = if is_held { " (floating)" } else { "" };
        units(of, &first.axis).iter().map(move |unit| heading(&symbol(of), *unit) + warning)
    });
    let headings: Vec<String> = run.into_iter().chain(swept).chain(axis).chain(curves).collect();

    let runs: Vec<_> = kept.curves.iter().map(|run| (run, points(&run.1.axis, request.part))).collect();
    let lines: usize = runs.iter().map(|(_, points)| points.len()).sum();
    if lines == 0 {
        return Err(outside(&first.axis));
    }
    if lines >= MOST_LINES || lines * headings.len() > MOST_CELLS {
        let message = format!(
            "the table would have {lines} lines with {} columns each, but it can have at most {MOST_LINES} lines and \
             {MOST_CELLS} numbers; choose fewer curves, or a part of them",
            headings.len()
        );
        return Err(SessionError::new(ErrorCode::InvalidArgs, message));
    }

    let headings = csv::row(&headings.iter().map(|heading| csv::text(heading)).collect::<Vec<_>>());
    // Without this mark Excel reads other letters out of the file.
    let mark = if headings.is_ascii() { "" } else { "\u{FEFF}" };
    let mut table = format!("{mark}{headings}");
    for ((run, curves), points) in runs {
        let number_of_run = kept.plan.has_variation().then(|| run.to_string());
        let swept = kept.plan.swept(*run).map(|swept| number(swept.value));
        let ahead: Vec<String> = number_of_run.into_iter().chain(swept).collect();
        let columns = columns(curves, &wanted);
        for point in points {
            let numbers = columns.iter().map(|values| number(values[point]));
            table += &csv::row(&ahead.iter().cloned().chain(numbers).collect::<Vec<_>>());
        }
    }
    Ok(table)
}

fn columns<'a>(curves: &'a Curves, wanted: &[Recorded]) -> Vec<Cow<'a, [f64]>> {
    let places = match &curves.axis {
        Axis::AtRest => None,
        Axis::Time(places) | Axis::Frequency(places) => Some(Cow::from(places)),
    };
    let values = wanted.iter().filter_map(|of| of.find(curves)).flat_map(readable);
    places.into_iter().chain(values).collect()
}

/// Those of them that lie in this part.
fn points(axis: &Axis, part: Option<[f64; 2]>) -> Range<usize> {
    match (axis, part) {
        (Axis::Time(places) | Axis::Frequency(places), Some([from, to])) => {
            places.partition_point(|place| *place < from)..places.partition_point(|place| *place <= to)
        }
        _ => 0..axis.points(),
    }
}

/// As in SPICE. So a net like `+5V` does not begin like a formula, and none is taken for the time.
fn symbol(of: &Recorded) -> String {
    match of {
        Recorded::Net(net) => format!("V({net})"),
        Recorded::Current(pin) => format!("I({pin})"),
    }
}

/// Programs that read tables do not agree on letters such as Ω, so the units do without them.
fn heading(of: &str, unit: Unit) -> String {
    let unit = match unit {
        Unit::Volts => "V",
        Unit::Amperes => "A",
        Unit::Watts => "W",
        Unit::Ohms => "Ohm",
        Unit::Farads => "F",
        Unit::Henries => "H",
        Unit::Seconds => "s",
        Unit::Hertz => "Hz",
        Unit::Decibels => "dB",
        Unit::Degrees => "deg",
        Unit::Celsius => "degC",
    };
    format!("{of} [{unit}]")
}

/// With every digit that the simulator gave.
fn number(value: f64) -> String {
    let is_short = value == 0.0 || (1e-3..1e7).contains(&value.abs());
    if is_short { value.to_string() } else { format!("{value:e}") }
}

#[cfg(test)]
mod tests {
    use super::number;

    #[test]
    fn numbers_keep_all_digits_and_stay_short() {
        for (value, text) in [
            (0.0, "0"),
            (-2.5, "-2.5"),
            (1.0 / 3.0, "0.3333333333333333"),
            (0.001, "0.001"),
            (0.000_999, "9.99e-4"),
            (-1e-12, "-1e-12"),
            (9_999_999.5, "9999999.5"),
            (1e7, "1e7"),
        ] {
            assert_eq!(number(value), text);
            assert_eq!(text.parse(), Ok(value));
        }
    }
}
