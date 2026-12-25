//! What components are called (A117).

use std::collections::{BTreeMap, BTreeSet};

use super::placed::{Instance, PlacedSymbol, REFERENCE};

/// What KiCad writes in place of a number that was not given yet.
const OPEN: char = '?';

/// The reference of a symbol on the sheet with this path, and which unit it is there.
///
/// As in KiCad, an entry for just this sheet counts whatever project it was made for. Without one, the first of this
/// project counts, then the first of all. The id of a top-level sheet can be another one in the settings of the project
/// than in the file, so a path that differs only there is taken before those.
pub(super) fn instance<'a>(placed: &'a PlacedSymbol, path: &str, project: &str) -> (&'a str, u32) {
    let all = &placed.instances;
    let is_like = |instance: &&Instance| instance.project == project && below_top(&instance.path) == below_top(path);
    let found = all
        .iter()
        .rfind(|instance| instance.path == path)
        .or_else(|| all.iter().find(is_like))
        .or_else(|| all.iter().find(|instance| instance.project == project))
        .or_else(|| all.first());
    let written = placed.text(REFERENCE);
    match found {
        Some(instance) if instance.reference.is_empty() => (written, instance.unit),
        Some(instance) => (&instance.reference, instance.unit),
        None => (written, placed.unit),
    }
}

fn below_top(path: &str) -> &str {
    path.trim_start_matches('/').split_once('/').map_or("", |(_, below)| below)
}

pub(super) fn is_open(reference: &str) -> bool {
    reference.is_empty() || reference.ends_with(OPEN)
}

/// The letters in front of the number.
pub(super) fn prefix(reference: &str) -> &str {
    reference.trim_end_matches(|letter: char| letter == OPEN || letter.is_ascii_digit())
}

/// Finds the first free number for components that need one.
pub(super) struct References {
    /// In small letters, because `r1` and `R1` are the same.
    taken: BTreeSet<String>,
    last_numbers: BTreeMap<String, u32>,
}

impl References {
    pub fn new<'r>(taken: impl Iterator<Item = &'r str>) -> Self {
        let taken = taken.filter(|reference| !is_open(reference)).map(str::to_lowercase).collect();
        Self { taken, last_numbers: BTreeMap::new() }
    }

    pub fn take_free(&mut self, prefix: &str) -> String {
        let number = self.last_numbers.entry(prefix.to_lowercase()).or_default();
        loop {
            *number += 1;
            let reference = format!("{prefix}{number}");
            if self.taken.insert(reference.to_lowercase()) {
                return reference;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn free_numbers_leave_out_all_that_are_taken() {
        let mut references = References::new(["R1", "r3", "R?", "C1", ""].into_iter());
        let taken: Vec<_> = ["R", "R", "R", "C", "D"].map(|prefix| references.take_free(prefix)).into();
        assert_eq!(taken, ["R2", "R4", "R5", "C2", "D1"]);
    }

    #[test]
    fn the_prefix_ends_where_the_number_begins() {
        for (reference, letters) in [("R12", "R"), ("U?", "U"), ("#PWR01", "#PWR"), ("12", ""), ("J1A", "J1A")] {
            assert_eq!(prefix(reference), letters, "{reference}");
        }
    }
}
