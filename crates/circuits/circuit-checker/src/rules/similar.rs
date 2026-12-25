use std::collections::{HashMap, hash_map::Entry};

use allsmith_electronics_state::CircuitRule;

use crate::{
    findings::{Finding, Findings},
    survey::Survey,
    words,
};

/// Names that differ only in case, so that they were probably meant to be one.
pub fn check(survey: &Survey, findings: &mut Findings) {
    let mut first_ones = HashMap::new();
    for name in &survey.names.all {
        let first = match first_ones.entry(name.text.to_lowercase()) {
            Entry::Occupied(first) => *first.get(),
            Entry::Vacant(entry) => {
                entry.insert(name);
                continue;
            }
        };
        let rule = match (name.is_supply, first.is_supply) {
            (true, true) => CircuitRule::SimilarPower,
            (false, false) => CircuitRule::SimilarLabels,
            _ => CircuitRule::SimilarLabelAndPower,
        };
        findings.warning(rule, || Finding {
            items: vec![survey.item(name.end), survey.item(first.end)],
            place: survey.place_of(name.end),
            text: format!(
                "the net names {} and {} differ only in upper and lower case",
                words::short(name.text),
                words::short(first.text)
            ),
        });
    }
}
