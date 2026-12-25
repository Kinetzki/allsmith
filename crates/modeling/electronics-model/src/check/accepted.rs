use std::{collections::BTreeSet, sync::Arc};

use allsmith_doc_checks::{Check, Within, ensure, invalid, name, text};

use super::values::at_most;
use crate::{
    AcceptedProblem,
    limits::{MAX_ACCEPTED, MAX_PROBLEM_ITEMS},
};

pub(crate) fn accepted_problem(problem: &AcceptedProblem) -> Check {
    name("rule", &problem.rule)?;
    name("looks", &problem.looks)?;
    at_most("items at one problem", problem.items.len(), MAX_PROBLEM_ITEMS)?;
    problem.items.iter().try_for_each(|item| text("items", item))?;
    ensure(problem.items.is_sorted(), "items", "must be sorted")?;
    ensure(!problem.note.trim().is_empty(), "note", "must not be empty")?;
    text("note", &problem.note)
}

pub(super) fn accepted_problems(problems: &[Arc<AcceptedProblem>]) -> Check {
    at_most("accepted problems", problems.len(), MAX_ACCEPTED)?;
    let mut known = BTreeSet::new();
    for (index, problem) in problems.iter().enumerate() {
        accepted_problem(problem).within_item("accepted", index)?;
        if !known.insert((&problem.rule, &problem.items)) {
            return Err(invalid(format!("accepted[{index}]"), "is accepted already"));
        }
    }
    Ok(())
}
