//! What the simulator's log says about a missing solution.

use std::fmt::Write;

use allsmith_simulation_state::{Named, Names};

const GAVE_UP: [&str; 3] = ["singular matrix", "imestep too small", "could not be simulated"];
/// The names of nets and parts stand behind one of these, with or without quotation marks.
const NAMING: [&str; 3] = ["check node ", "check nodes ", "trouble with "];

/// None when it says nothing of the kind.
pub fn find(log: &str, names: &Names) -> Option<(Vec<String>, Option<f64>)> {
    let lines = || log.lines().filter(|line| GAVE_UP.iter().any(|words| line.contains(words)));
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

pub fn describe(places: &[String], time: Option<f64>) -> String {
    let mut text = String::new();
    if !places.is_empty() {
        write!(text, " at {}", places.join(", ")).expect("writing to a text cannot fail");
    }
    if let Some(time) = time {
        write!(text, " after {time} s").expect("writing to a text cannot fail");
    }
    text
}
