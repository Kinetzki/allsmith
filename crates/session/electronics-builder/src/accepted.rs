//! Problems that the user decided to live with (D53).

use std::{
    collections::{HashMap, HashSet},
    fmt::Display,
    hash::Hash,
    sync::Arc,
};

use allsmith_electronics_model::AcceptedProblem;
use allsmith_electronics_state::{BoardItem, BoardProblem, BoardState, CircuitProblem, CircuitState, PageItem};

use crate::looks;

/// What the board has to store so that this problem of it counts as accepted.
pub fn accepted_on_board(state: &BoardState, problem: &BoardProblem, note: String) -> AcceptedProblem {
    accepted(problem, &looks::on_board(state, &problem.items.iter().copied().collect()), note)
}

/// What the circuit has to store so that this problem of it counts as accepted.
pub fn accepted_in_circuit(state: &CircuitState, problem: &CircuitProblem, note: String) -> AcceptedProblem {
    accepted(problem, &looks::on_pages(state, &problem.items.iter().cloned().collect()), note)
}

/// Gives each problem of the board the user's note, if it was accepted and still looks the same.
pub fn annotate_board(state: &mut BoardState) {
    let mut problems = std::mem::take(&mut state.problems);
    annotate(&mut problems, &state.board.accepted, |items| looks::on_board(state, items));
    state.problems = problems;
}

/// The same for a circuit.
pub fn annotate_circuit(state: &mut CircuitState) {
    let mut problems = std::mem::take(&mut state.problems);
    annotate(&mut problems, &state.circuit.accepted, |items| looks::on_pages(state, items));
    state.problems = problems;
}

trait Problem {
    type Item: Clone + Display + Eq + Hash;

    fn rule(&self) -> &'static str;
    fn items(&self) -> &[Self::Item];
    fn note(&mut self) -> &mut Option<String>;
}

impl Problem for BoardProblem {
    type Item = BoardItem;

    fn rule(&self) -> &'static str {
        self.rule.key()
    }

    fn items(&self) -> &[BoardItem] {
        &self.items
    }

    fn note(&mut self) -> &mut Option<String> {
        &mut self.note
    }
}

impl Problem for CircuitProblem {
    type Item = PageItem;

    fn rule(&self) -> &'static str {
        self.rule.key()
    }

    fn items(&self) -> &[PageItem] {
        &self.items
    }

    fn note(&mut self) -> &mut Option<String> {
        &mut self.note
    }
}

fn annotate<P: Problem>(
    problems: &mut [P],
    known: &[Arc<AcceptedProblem>],
    looks_of: impl FnOnce(&HashSet<P::Item>) -> HashMap<P::Item, String>,
) {
    let known: HashMap<_, _> = known.iter().map(|known| ((&*known.rule, &*known.items), known)).collect();
    let same = |problem: &P| known.get(&(problem.rule(), &*names(problem.items()))).copied();
    let wanted = problems.iter().filter(|problem| same(problem).is_some()).flat_map(|problem| problem.items().to_vec());
    let looks = looks_of(&wanted.collect());
    for problem in problems {
        let same = same(problem).filter(|known| accepted(problem, &looks, String::new()).looks == known.looks);
        *problem.note() = same.map(|known| known.note.clone());
    }
}

fn accepted<P: Problem>(problem: &P, looks: &HashMap<P::Item, String>, note: String) -> AcceptedProblem {
    let mut items = problem.items().to_vec();
    items.sort_by_cached_key(P::Item::to_string);
    let looks: Vec<_> = items.iter().map(|item| looks.get(item).map_or("", String::as_str)).collect();
    AcceptedProblem { rule: problem.rule().to_owned(), items: names(&items), looks: checksum(&looks.join("\n")), note }
}

/// Sorted, as they are stored.
fn names(items: &[impl Display]) -> Vec<String> {
    let mut names: Vec<_> = items.iter().map(|item| item.to_string()).collect();
    names.sort_unstable();
    names
}

/// FNV-1a. It only has to tell one look from another, nobody gains from a forged one.
fn checksum(text: &str) -> String {
    let start: u64 = 0xcbf2_9ce4_8422_2325;
    let sum = text.bytes().fold(start, |sum, byte| (sum ^ u64::from(byte)).wrapping_mul(0x0100_0000_01b3));
    format!("{sum:016x}")
}
