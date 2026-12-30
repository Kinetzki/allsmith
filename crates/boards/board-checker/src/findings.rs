use std::collections::BTreeMap;

use allsmith_electronics_model::{Layer, Length, Point};
use allsmith_electronics_state::{BoardItem, BoardProblem, BoardRule, Severity, Sizes};

/// Of each kind. KiCad lists even fewer, and nobody reads more.
const MOST_LISTED: usize = 500;
/// Looking for even more mistakes of a kind could take minutes.
pub const MOST_COUNTED: usize = 10_000;

/// A place where a rule is broken.
pub struct Finding {
    pub items: Vec<BoardItem>,
    pub at: Point,
    pub layer: Option<Layer>,
    pub sizes: Option<Sizes>,
    pub text: String,
}

/// What has been found so far, in the order it was found in.
#[derive(Default)]
pub struct Findings(BTreeMap<BoardRule, Kind>);

#[derive(Default)]
struct Kind {
    listed: Vec<Finding>,
    others: usize,
    is_cut_short: bool,
}

impl Finding {
    pub fn into_problem(self, rule: BoardRule) -> BoardProblem {
        let Self { items, at, layer, sizes, text } = self;
        BoardProblem { rule, severity: severity(rule), items, at, layer, sizes, text, note: None }
    }
}

impl Findings {
    /// Only asks for the description of those that are listed.
    pub fn add(&mut self, rule: BoardRule, describe: impl FnOnce() -> Finding) {
        let kind = self.0.entry(rule).or_default();
        if kind.listed.len() < MOST_LISTED { kind.listed.push(describe()) } else { kind.others += 1 }
    }

    /// There may be more of this kind than were found.
    pub fn cut_short(&mut self, rule: BoardRule) {
        self.0.entry(rule).or_default().is_cut_short = true;
    }

    pub fn into_problems(self) -> Vec<BoardProblem> {
        let kinds = self.0.into_iter().flat_map(|(rule, mut kind)| {
            if let Some(last) = kind.listed.last_mut().filter(|_| kind.others > 0) {
                let least = if kind.is_cut_short { "at least " } else { "" };
                last.text += &format!(", and {least}{} more of this kind", with_commas(kind.others));
            }
            kind.listed.into_iter().map(move |finding| finding.into_problem(rule))
        });
        let mut problems: Vec<_> = kinds.collect();
        problems.sort_by_key(|problem| problem.severity);
        problems
    }
}

pub fn severity(rule: BoardRule) -> Severity {
    match rule {
        BoardRule::HoleToHole
        | BoardRule::HolesCoLocated
        | BoardRule::TrackDangling
        | BoardRule::ViaDangling
        | BoardRule::IsolatedCopper
        | BoardRule::AreaNotFilled
        | BoardRule::TrackCurrent
        | BoardRule::ViaCurrent
        | BoardRule::GroundCut => Severity::Warning,
        _ => Severity::Error,
    }
}

/// Distances are measured with fractions of a nanometre, which are rounded here.
pub fn sizes(nanometres: f64, needed: i64) -> Sizes {
    Sizes { measured: Length::from_nm(nanometres.round() as i64), needed: Length::from_nm(needed) }
}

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
