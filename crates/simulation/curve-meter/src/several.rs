use allsmith_simulation_state::{FoundIn, Measured, Outcome, Spread};

use crate::{is_judged, is_within};

/// What the runs of a simulation have measured.
#[derive(Debug, Clone, Copy)]
pub struct Runs<'a> {
    /// For each run a value for each measurement. One that has failed has none at all.
    pub values: &'a [Vec<Option<f64>>],
    /// Whether the first one is the circuit as it is drawn.
    pub begin_as_drawn: bool,
    /// False when somebody has stopped them.
    pub are_all: bool,
}

/// Puts them together. `first` is what one of them has measured.
pub fn spread(first: &[Measured], runs: Runs) -> Vec<Measured> {
    first.iter().enumerate().map(|(place, first)| of_one(first, place, runs)).collect()
}

fn of_one(first: &Measured, place: usize, Runs { values, begin_as_drawn, are_all }: Runs) -> Measured {
    let Measured { at_least, at_most, .. } = *first;
    let found = || values.iter().filter_map(|run| *run.get(place)?);
    let without_value = values.len() - found().count();
    let passed = found().filter(|value| is_within(*value, at_least, at_most)).count();
    let is_judged = is_judged(at_least, at_most);
    let as_drawn = values.first().filter(|_| begin_as_drawn).and_then(|run| *run.get(place)?);
    let passed_in = is_judged.then_some(passed);
    let outcome = lowest_and_highest(values, place).map_or(first.outcome, |[lowest, highest]| {
        Outcome::Spread(Spread { lowest, highest, as_drawn, passed: passed_in, without_value })
    });
    // One that has not passed is enough to know, but only all of them can tell that none has.
    let has_failed = passed < values.len();
    let passed = if is_judged && (has_failed || are_all) { Some(!has_failed) } else { None };
    Measured { outcome, passed, ..first.clone() }
}

/// Of the measurement at this place. The first of several runs with the same value. None when no run has one.
pub fn lowest_and_highest(values: &[Vec<Option<f64>>], place: usize) -> Option<[FoundIn; 2]> {
    let found = values.iter().enumerate().filter_map(|(run, values)| Some((run, (*values.get(place)?)?)));
    let mut found = found.map(|(run, value)| FoundIn { value, run: run + 1 });
    let first = found.next()?;
    Some(found.fold([first, first], |[lowest, highest], next| {
        [if next.value < lowest.value { next } else { lowest }, if next.value > highest.value { next } else { highest }]
    }))
}
