//! What the simulator's log says about a missing solution.

use std::fmt::Write;

use allsmith_simulation_state::{Named, Names};

const GAVE_UP: [&str; 2] = ["imestep too small", "could not be simulated"];
/// One attempt has failed. When it looks for a state at rest, the simulator can go on after it with numbers that it has
/// made up.
const FAILED_ATTEMPT: &str = "singular matrix";
/// It has not looked for one. Over time it repeats a failed attempt with a shorter step, and gives up when none is short
/// enough (F62).
const BEGAN_FROM_ZERO: &str = "simulation skipped by 'uic'";
/// Of a table whose points fall, which nobody knows before the values of its model are in (A436). The number of the line
/// follows.
const FALLING_TABLE: &str = "the abscissa of points must be ascending at line ";
/// The names of nets and parts stand behind one of these, with or without quotation marks.
const NAMING: [&str; 3] = ["check node ", "check nodes ", "trouble with "];

/// None when it says nothing of the kind.
pub fn find(log: &str, names: &Names, has_result: bool) -> Option<(Vec<String>, Option<f64>)> {
    let was_overcome = has_result && log.contains(BEGAN_FROM_ZERO);
    let is_trouble =
        |line: &str| GAVE_UP.iter().any(|words| line.contains(words)) || !was_overcome && line.contains(FAILED_ATTEMPT);
    let lines = || log.lines().filter(|line| is_trouble(line));
    lines().next()?;
    let mut places = Vec::new();
    for line in lines() {
        let named = NAMING.iter().filter_map(|words| line.split_once(words)).flat_map(|(_, rest)| rest.split(' '));
        for word in named {
            // The current through a coil or a source is called "l1#branch".
            let word = word.trim().trim_matches('"').trim_end_matches("#branch");
            let place = match names.find(word) {
                Some(Named::Net(net)) => net.to_string(),
                Some(Named::Component(reference)) => reference.to_owned(),
                Some(Named::Source(name)) => format!("source {name}"),
                Some(Named::Load(name)) => format!("load {name}"),
                Some(Named::Pin(pin)) => pin.to_owned(),
                None => continue,
            };
            if !places.contains(&place) {
                places.push(place);
            }
        }
    }
    let time = lines().find_map(|line| line.split_once("; time = ")?.1.split_once(',')?.0.parse().ok());
    Some((places, time))
}

/// The line of the circuit's text with a table whose points fall, when that is the reason.
pub fn falling_table(log: &str) -> Option<usize> {
    log.split_once(FALLING_TABLE)?.1.lines().next()?.trim().parse().ok()
}

pub fn describe(places: &[String], time: Option<f64>) -> String {
    let mut text = String::new();
    if !places.is_empty() {
        write!(text, " at {}", places.join(", ")).expect("writing to a text cannot fail");
    }
    if let Some(time) = time {
        write!(text, " after {}", in_words(time)).expect("writing to a text cannot fail");
    }
    text
}

/// Such as `12.5 µs`.
fn in_words(time: f64) -> String {
    let units = [(1.0, "s"), (1e-3, "ms"), (1e-6, "µs")];
    let (size, unit) = units.into_iter().find(|(size, _)| time >= *size).unwrap_or((1e-9, "ns"));
    format!("{} {unit}", (time / size * 1000.0).round() / 1000.0)
}
