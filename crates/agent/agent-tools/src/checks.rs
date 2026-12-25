//! What the checks of circuits and boards say about a change.

use std::collections::{BTreeMap, BTreeSet};

use allsmith_doc_model::Project;
use allsmith_electronics_state::Severity;
use allsmith_session::{ChangeOutcome, ChangedItem, CheckedItem, Problem, ProjectView};
use serde_json::{Value, json};

use crate::{changes::to_json, tool::Outcome};

/// So many new problems the reply to a change shows. get_problems has all of them.
const MAX_SHOWN: usize = 10;

/// The rule, and the items in a fixed order.
type Key = (String, Vec<String>);

/// The problems that counted before a change. Nothing is looked up inside a script, because it would wait for the checks
/// after each of its changes (A134).
#[derive(Default)]
pub struct Earlier(BTreeMap<CheckedItem, BTreeSet<Key>>);

impl Earlier {
    /// Those of a circuit and its board, or of a board and its circuit.
    pub fn around(view: &ProjectView<'_>, item: CheckedItem) -> Outcome<Self> {
        if view.is_uncommitted() {
            return Ok(Self::default());
        }
        let related = related(&view.snapshot().project, item);
        let keys = related.into_iter().map(|item| Ok((item, keys(&view.settled_problems(item)?.problems))));
        keys.collect::<Outcome<_>>().map(Self)
    }

    /// Those of the whole project, as far as they are known by now.
    pub fn of_project(view: &ProjectView<'_>) -> Self {
        let project = &view.snapshot().project;
        let circuits = project.circuits.iter().map(|circuit| CheckedItem::Circuit(circuit.id));
        let all = circuits.chain(project.boards.iter().map(|board| CheckedItem::Board(board.id)));
        Self(all.filter_map(|item| Some((item, keys(&view.problems(item).ok()?.problems)))).collect())
    }

    /// Adds what the checks say now about every circuit and board that the change has touched.
    pub fn compare(&self, view: &ProjectView<'_>, outcome: &ChangeOutcome, reply: &mut Value) -> Outcome<()> {
        if view.is_uncommitted() {
            return Ok(());
        }
        let project = &view.snapshot().project;
        let touched = outcome.changed.iter().filter_map(|changed| checked(project, *changed));
        let checks = touched.map(|item| self.compare_one(view, item)).collect::<Outcome<Vec<_>>>()?;
        if !checks.is_empty() {
            reply["checks"] = json!(checks);
        }
        Ok(())
    }

    fn compare_one(&self, view: &ProjectView<'_>, item: CheckedItem) -> Outcome {
        let problems = view.settled_problems(item)?.problems;
        let earlier = self.0.get(&item);
        let is_new = |problem: &&Problem| {
            problem.note.is_none() && earlier.is_none_or(|earlier| !earlier.contains(&key(problem)))
        };
        let new: Vec<&Problem> = problems.iter().filter(is_new).collect();
        let first = new.iter().take(MAX_SHOWN).map(|problem| shown(problem)).collect::<Outcome<Vec<_>>>()?;
        let mut checks = counts(&problems);
        checks["item"] = json!(item);
        checks["new"] = json!({ "total": new.len(), "first": first });
        Ok(checks)
    }
}

/// Without those that the user has accepted, which are counted apart.
pub fn counts(problems: &[Problem]) -> Value {
    let count = |severity| problems.iter().filter(|problem| problem.counts_as(severity)).count();
    let accepted = problems.iter().filter(|problem| problem.note.is_some()).count();
    json!({ "errors": count(Severity::Error), "warnings": count(Severity::Warning), "accepted": accepted })
}

/// Without the title, which is the same for all problems of a rule, and without what does not apply.
pub fn shown(problem: &Problem) -> Outcome {
    let mut shown = to_json(problem)?;
    if let Value::Object(fields) = &mut shown {
        fields.remove("title");
        fields.retain(|_, value| !value.is_null());
    }
    Ok(shown)
}

fn keys(problems: &[Problem]) -> BTreeSet<Key> {
    problems.iter().filter(|problem| problem.note.is_none()).map(key).collect()
}

fn key(problem: &Problem) -> Key {
    let mut items = problem.items.clone();
    items.sort_unstable();
    (problem.rule.clone(), items)
}

fn related(project: &Project, item: CheckedItem) -> Vec<CheckedItem> {
    let other = match item {
        CheckedItem::Circuit(id) => {
            let board = project.boards.iter().find(|board| board.circuit == Some(id));
            board.map(|board| CheckedItem::Board(board.id))
        }
        CheckedItem::Board(id) => {
            let board = project.boards.iter().find(|board| board.id == id);
            board.and_then(|board| board.circuit).map(CheckedItem::Circuit)
        }
    };
    [Some(item), other].into_iter().flatten().collect()
}

/// None for what has no checks, or was deleted.
fn checked(project: &Project, changed: ChangedItem) -> Option<CheckedItem> {
    match changed {
        ChangedItem::Circuit(id) if project.circuits.iter().any(|circuit| circuit.id == id) => {
            Some(CheckedItem::Circuit(id))
        }
        ChangedItem::Board(id) if project.boards.iter().any(|board| board.id == id) => Some(CheckedItem::Board(id)),
        _ => None,
    }
}
