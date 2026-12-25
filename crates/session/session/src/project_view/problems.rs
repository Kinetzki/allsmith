//! What the checks of circuits and boards have found.

use allsmith_electronics_state::Severity;

use super::ProjectView;
use crate::{CheckedItem, ProblemCounts, Problems, SessionError};

impl ProjectView<'_> {
    /// As far as they are known by now.
    pub fn problems(&self, item: CheckedItem) -> Result<Problems, SessionError> {
        Ok(match item {
            CheckedItem::Circuit(id) => Problems::from(&**self.model().circuit(id)?),
            CheckedItem::Board(id) => Problems::from(&**self.model().board(id)?),
        })
    }

    /// Waits until they belong to this version.
    pub fn settled_problems(&self, item: CheckedItem) -> Result<Problems, SessionError> {
        if let CheckedItem::Board(board) = item {
            self.settle(board)?;
        }
        self.problems(item)
    }

    /// Of every circuit and board, as far as they are known by now.
    pub fn problem_counts(&self) -> Vec<ProblemCounts> {
        let electronics = &self.model().built.electronics;
        let circuits = electronics.circuits.iter().map(|(id, state)| {
            let problems = state.problems.iter().map(|problem| (problem.severity, problem.note.as_deref()));
            counted(CheckedItem::Circuit(*id), true, problems)
        });
        let boards = electronics.boards.iter().map(|(id, version)| {
            let state = version.state();
            let problems = state.problems.iter().map(|problem| (problem.severity, problem.note.as_deref()));
            counted(CheckedItem::Board(*id), state.is_settled, problems)
        });
        circuits.chain(boards).collect()
    }
}

fn counted<'a>(
    item: CheckedItem,
    is_settled: bool,
    problems: impl Iterator<Item = (Severity, Option<&'a str>)>,
) -> ProblemCounts {
    let mut counts = ProblemCounts { item, is_settled, errors: 0, warnings: 0, accepted: 0 };
    for problem in problems {
        match problem {
            (_, Some(_)) => counts.accepted += 1,
            (Severity::Error, None) => counts.errors += 1,
            (Severity::Warning, None) => counts.warnings += 1,
        }
    }
    counts
}
