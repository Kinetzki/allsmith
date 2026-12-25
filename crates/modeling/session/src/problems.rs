//! What the checks of circuits and boards found, and what the user decided about it.

use allsmith_doc_model::{BoardId, CircuitId, Command, PageId};
use allsmith_electronics_builder::{accepted_in_circuit, accepted_on_board};
use allsmith_electronics_model::{BoardEdit, CircuitEdit, Layer, Point};
use allsmith_electronics_state::{BoardProblem, BoardState, CircuitProblem, CircuitState, Severity, Sizes};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use ts_rs::TS;

use crate::{
    Actor, ChangeOutcome, ChangeRequest, ErrorCode, Session, SessionError, electronics::GetBoard, model::Model,
    session::logged,
};

/// So many problems a refusal names. All of them can be read in the list of the circuit or board.
const MAX_NAMED: usize = 20;

/// What has rules of its own and a check for them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, JsonSchema, TS)]
#[serde(tag = "type", content = "id", rename_all = "snake_case")]
#[ts(export)]
pub enum CheckedItem {
    Circuit(CircuitId),
    Board(BoardId),
}

#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[ts(export)]
pub struct Problem {
    /// Such as `clearance`. KiCad's name if it knows the rule.
    pub rule: String,
    /// The rule in plain words.
    pub title: String,
    pub severity: Severity,
    /// The names that scenes give their items. The one that breaks the rule comes first.
    pub items: Vec<String>,
    /// What is wrong, with references, pins and nets.
    pub text: String,
    /// In a circuit, unless it is about something that stands on no page.
    pub page: Option<PageId>,
    pub at: Point,
    /// On a board, unless it concerns several layers.
    pub layer: Option<Layer>,
    pub sizes: Option<Sizes>,
    /// The user's note, once they accepted the problem.
    pub note: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[ts(export)]
pub struct Problems {
    /// False while the check still runs. Until then the problems are those of an earlier version (A134).
    pub is_settled: bool,
    /// Errors come first.
    pub problems: Vec<Problem>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[ts(export)]
pub struct ProblemCounts {
    pub item: CheckedItem,
    pub is_settled: bool,
    /// Without those that were accepted, as with the warnings.
    #[ts(type = "number")]
    pub errors: usize,
    #[ts(type = "number")]
    pub warnings: usize,
    #[ts(type = "number")]
    pub accepted: usize,
}

impl Problem {
    /// Nobody accepted it. An error that counts keeps the factory files back (A131).
    pub fn counts_as(&self, severity: Severity) -> bool {
        self.severity == severity && self.note.is_none()
    }
}

impl From<&CircuitProblem> for Problem {
    fn from(problem: &CircuitProblem) -> Self {
        let CircuitProblem { rule, severity, items, page, at, text, note } = problem;
        Self {
            rule: rule.key().to_owned(),
            title: rule.title().to_owned(),
            severity: *severity,
            items: items.iter().map(ToString::to_string).collect(),
            text: text.clone(),
            page: *page,
            at: *at,
            layer: None,
            sizes: None,
            note: note.clone(),
        }
    }
}

impl From<&BoardProblem> for Problem {
    fn from(problem: &BoardProblem) -> Self {
        let BoardProblem { rule, severity, items, at, layer, sizes, text, note } = problem;
        Self {
            rule: rule.key().to_owned(),
            title: rule.title().to_owned(),
            severity: *severity,
            items: items.iter().map(ToString::to_string).collect(),
            text: text.clone(),
            page: None,
            at: *at,
            layer: *layer,
            sizes: *sizes,
            note: note.clone(),
        }
    }
}

impl From<&CircuitState> for Problems {
    fn from(state: &CircuitState) -> Self {
        Self { is_settled: true, problems: state.problems.iter().map(Problem::from).collect() }
    }
}

impl From<&BoardState> for Problems {
    fn from(state: &BoardState) -> Self {
        Self { is_settled: state.is_settled, problems: state.problems.iter().map(Problem::from).collect() }
    }
}

impl Session {
    /// As far as they are known by now.
    pub fn problems(&self, item: CheckedItem) -> Result<Problems, SessionError> {
        self.current.read().model.problems(item, Model::board)
    }

    /// Waits until they belong to the current version.
    pub fn settled_problems(&self, item: CheckedItem) -> Result<Problems, SessionError> {
        self.current.read().model.problems(item, Model::settled_board)
    }

    /// Of every circuit and board, as far as they are known by now.
    pub fn problem_counts(&self) -> Vec<ProblemCounts> {
        self.current.read().model.problem_counts()
    }

    /// Lives with a problem from now on, which only the user can decide (D53).
    pub fn accept_problem(
        &self,
        item: CheckedItem,
        rule: &str,
        items: &[String],
        note: String,
    ) -> Result<ChangeOutcome, SessionError> {
        logged(Actor::User, "accept problem", || {
            let mut writer = self.begin(Actor::User, None)?;
            let command = writer.model.acceptance(item, rule, items, note)?;
            self.change(&mut writer, Actor::User, &[command], Some("Accept problem".to_owned()))
        })
    }

    /// The problem counts again.
    pub fn take_back_accepted(
        &self,
        item: CheckedItem,
        rule: String,
        mut items: Vec<String>,
    ) -> Result<ChangeOutcome, SessionError> {
        items.sort_unstable();
        let command = match item {
            CheckedItem::Circuit(circuit) => {
                Command::EditCircuit { circuit, edits: vec![CircuitEdit::TakeBackAccepted { rule, items }] }
            }
            CheckedItem::Board(board) => {
                Command::EditBoard { board, edits: vec![BoardEdit::TakeBackAccepted { rule, items }] }
            }
        };
        let (commands, label) = (vec![command], Some("Take back accepted problem".to_owned()));
        self.apply(ChangeRequest { actor: Actor::User, base_revision: None, commands, label })
    }
}

impl Model {
    pub fn problems(&self, item: CheckedItem, board: GetBoard) -> Result<Problems, SessionError> {
        Ok(match item {
            CheckedItem::Circuit(id) => Problems::from(&**self.circuit(id)?),
            CheckedItem::Board(id) => Problems::from(&**board(self, id)?),
        })
    }

    fn problem_counts(&self) -> Vec<ProblemCounts> {
        let electronics = &self.built.electronics;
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

    /// The command that stores the user's decision.
    fn acceptance(
        &self,
        item: CheckedItem,
        rule: &str,
        items: &[String],
        note: String,
    ) -> Result<Command, SessionError> {
        let is_meant = |known: &str, at: Vec<String>| known == rule && is_same_set(&at, items);
        let gone = || SessionError::new(ErrorCode::NotFound, "this problem no longer exists");
        Ok(match item {
            CheckedItem::Circuit(circuit) => {
                let state = self.circuit(circuit)?;
                let mut problems = state.problems.iter();
                let problem = problems.find(|problem| is_meant(problem.rule.key(), names(&problem.items)));
                let problem = accepted_in_circuit(state, problem.ok_or_else(gone)?, note);
                Command::EditCircuit { circuit, edits: vec![CircuitEdit::AcceptProblem { problem }] }
            }
            CheckedItem::Board(board) => {
                let state = self.settled_board(board)?;
                let mut problems = state.problems.iter();
                let problem = problems.find(|problem| is_meant(problem.rule.key(), names(&problem.items)));
                let problem = accepted_on_board(state, problem.ok_or_else(gone)?, note);
                Command::EditBoard { board, edits: vec![BoardEdit::AcceptProblem { problem }] }
            }
        })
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

fn names(items: &[impl ToString]) -> Vec<String> {
    items.iter().map(ToString::to_string).collect()
}

fn is_same_set(some: &[String], others: &[String]) -> bool {
    some.len() == others.len() && some.iter().all(|item| others.contains(item))
}

/// Living with a problem is the user's decision, and so is taking that back (D53).
pub(crate) fn check_may_decide(actor: Actor, commands: &[Command]) -> Result<(), SessionError> {
    let decides = |command: &Command| match command {
        Command::AddCircuit { circuit } => !circuit.accepted.is_empty(),
        Command::AddBoard { board } => !board.accepted.is_empty(),
        Command::EditCircuit { edits, .. } => edits
            .iter()
            .any(|edit| matches!(edit, CircuitEdit::AcceptProblem { .. } | CircuitEdit::TakeBackAccepted { .. })),
        Command::EditBoard { edits, .. } => edits
            .iter()
            .any(|edit| matches!(edit, BoardEdit::AcceptProblem { .. } | BoardEdit::TakeBackAccepted { .. })),
        _ => false,
    };
    if actor == Actor::Agent && commands.iter().any(decides) {
        return Err(SessionError::new(ErrorCode::NotAllowed, "only the user decides which problems are acceptable"));
    }
    Ok(())
}

/// Fails while the board or its schematic has an error that nobody accepted (D49).
pub(crate) fn check_can_be_made(board: &BoardState, circuit: Option<&CircuitState>) -> Result<(), SessionError> {
    let mut errors = Problems::from(board).problems;
    errors.extend(circuit.into_iter().flat_map(|circuit| Problems::from(circuit).problems));
    errors.retain(|problem| problem.counts_as(Severity::Error));
    if errors.is_empty() {
        return Ok(());
    }
    let errors_found = if errors.len() == 1 { "1 error".to_owned() } else { format!("{} errors", errors.len()) };
    let message = format!("the board and its schematic have {errors_found}");
    Err(SessionError::new(ErrorCode::BoardHasProblems, message).with_details(first_of(&errors)))
}

/// For the details of a refusal.
pub(crate) fn first_of(problems: &[Problem]) -> Value {
    let first = &problems[..problems.len().min(MAX_NAMED)];
    json!({ "total": problems.len(), "problems": first })
}
