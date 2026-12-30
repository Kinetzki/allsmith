//! The named numbers of a case (D156). Formulas name them with a `$` instead of the prefix that they get in the project.

use std::collections::BTreeSet;

use allsmith_doc_model::{Feature, FeatureKind, NumberEdit};
use allsmith_formula::{names, value};

use super::CaseSizes;
use crate::size::Size;

pub struct Numbers<'a> {
    prefix: &'a str,
    numbers: [Number; 10],
}

struct Number {
    name: &'static str,
    value: f64,
    /// Only for one that depends on others.
    formula: Option<String>,
    note: &'static str,
}

impl<'a> Numbers<'a> {
    pub fn new(prefix: &'a str, board: f64, sizes: &CaseSizes) -> Self {
        let CaseSizes { gap, wall, floor, below, above, lip, play, opening, corner } = *sizes;
        let number = |name, value, note| Number { name, value, formula: None, note };
        let numbers = [
            number("gap", gap, "Between the board and the walls"),
            number("wall", wall, "Thickness of the walls"),
            number("floor", floor, "Thickness of the floor and of the lid"),
            number("below", below, "Between the floor and the board"),
            number("board", board, "Thickness of the board"),
            number("above", above, "Between the board and the lid"),
            number("lip", lip, "How far the lid reaches into the walls"),
            number("play", play, "Between the lip of the lid and the walls"),
            number("opening", opening, "Around what looks out of an opening"),
            Number {
                name: "corner",
                value: corner.min(gap + wall),
                formula: Some(format!("min({corner}, $gap + $wall)")),
                note: "Radius of the upright edges. A larger one than gap and wall would make the walls thinner there",
            },
        ];
        Self { prefix, numbers }
    }

    pub fn size(&self, formula: &str) -> Size {
        let formula = self.in_project(formula);
        let find = |name: &str| {
            let own = name.strip_prefix(self.prefix)?.strip_prefix('_')?;
            self.numbers.iter().find(|number| number.name == own).map(|number| number.value)
        };
        let value = value(&formula, &find).expect("the formulas of a case are sound");
        Size { value, formula: Some(formula) }
    }

    fn in_project(&self, formula: &str) -> String {
        formula.replace('$', &format!("{}_", self.prefix))
    }

    /// What adds those of them to the project that the steps use.
    pub fn used_in<'s>(&self, steps: impl IntoIterator<Item = &'s Feature>) -> Vec<NumberEdit> {
        let formulas = steps.into_iter().flat_map(formulas);
        let used: BTreeSet<&str> = formulas.filter_map(|formula| names(formula).ok()).flatten().collect();
        let named = self.numbers.iter().map(|number| (number, self.in_project(&format!("${}", number.name))));
        let edit = |(number, name): (&Number, String)| {
            let formula = number.formula.as_ref().map_or(number.value.to_string(), |formula| self.in_project(formula));
            NumberEdit::Set { name, formula, note: Some(number.note.to_owned()) }
        };
        named.filter(|(_, name)| used.contains(name.as_str())).map(edit).collect()
    }
}

/// Those of a step and of the rules in its sketch.
fn formulas(step: &Feature) -> impl Iterator<Item = &String> {
    let rules = match &step.kind {
        FeatureKind::Sketch { sketch } => &sketch.constraints[..],
        _ => &[],
    };
    step.formulas.values().chain(rules.iter().filter_map(|rule| rule.formula.as_ref()))
}
