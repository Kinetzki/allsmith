use std::collections::BTreeMap;

use allsmith_electronics_model::{PageId, Point, limits::MAX_PROBLEM_ITEMS};
use allsmith_electronics_state::{CircuitProblem, CircuitRule, PageItem, Severity};

/// Of one rule and severity. More would tell nobody anything new, and a circuit full of mistakes has to be quick to
/// check as well.
const MAX_OF_A_KIND: usize = 500;

/// Collects problems, errors first and then in the order of the rules.
#[derive(Default)]
pub struct Findings(BTreeMap<(Severity, CircuitRule), Kind>);

#[derive(Default)]
struct Kind {
    listed: Vec<CircuitProblem>,
    more: usize,
}

pub struct Finding {
    pub items: Vec<PageItem>,
    pub place: (Option<PageId>, Point),
    pub text: String,
}

impl Findings {
    pub fn error(&mut self, rule: CircuitRule, describe: impl FnOnce() -> Finding) {
        self.add(Severity::Error, rule, describe);
    }

    pub fn warning(&mut self, rule: CircuitRule, describe: impl FnOnce() -> Finding) {
        self.add(Severity::Warning, rule, describe);
    }

    /// `describe` is left out once the list of this kind is full.
    pub fn add(&mut self, severity: Severity, rule: CircuitRule, describe: impl FnOnce() -> Finding) {
        let kind = self.0.entry((severity, rule)).or_default();
        if kind.listed.len() == MAX_OF_A_KIND {
            kind.more += 1;
            return;
        }
        let Finding { mut items, place: (page, at), text } = describe();
        items.truncate(MAX_PROBLEM_ITEMS);
        kind.listed.push(CircuitProblem { rule, severity, items, page, at, text, note: None });
    }

    pub fn into_problems(self) -> Vec<CircuitProblem> {
        let kinds = self.0.into_values().map(|Kind { mut listed, more }| {
            if let Some(last) = listed.last_mut().filter(|_| more > 0) {
                last.text += &format!(", and {} more of this kind", with_commas(more));
            }
            listed
        });
        kinds.flatten().collect()
    }
}

/// Such as `1,234`.
fn with_commas(number: usize) -> String {
    let digits = number.to_string();
    let mut text = String::new();
    for (index, digit) in digits.chars().enumerate() {
        if index > 0 && (digits.len() - index).is_multiple_of(3) {
            text.push(',');
        }
        text.push(digit);
    }
    text
}
