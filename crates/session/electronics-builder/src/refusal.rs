use allsmith_doc_model::DocError;
use allsmith_electronics_state::BoardProblem;
use thiserror::Error;

/// Why a change to circuits and boards cannot stand.
#[derive(Debug, Clone, PartialEq, Error)]
pub enum Refusal {
    #[error(transparent)]
    Document(#[from] DocError),
    /// Of each new track and via that breaks a rule the first one (D43). There is at least one.
    #[error("a new track or via breaks a rule: {}", in_words(.0))]
    RuleBroken(Vec<BoardProblem>),
}

fn in_words(problems: &[BoardProblem]) -> String {
    match problems {
        [] => String::new(),
        [only] => only.text.clone(),
        [first, others @ ..] => format!("{} (and {} more)", first.text, others.len()),
    }
}
