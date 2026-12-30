//! Derives everything circuits and boards show from their documents. Nothing here performs I/O.

mod accepted;
mod adopt;
mod beside;
mod board;
mod circuit;
mod laid;
mod links;
mod looks;
mod names;
mod outline;
mod refusal;
mod version;

use std::{collections::BTreeMap, sync::Arc, time::Instant};

pub use accepted::{accepted_in_circuit, accepted_on_board};
pub use adopt::{OtherNet, PadNets, adopt};
pub use outline::SolveSketch;
pub use refusal::Refusal;
pub use version::BoardVersion;

pub use allsmith_board_checker::not_judged;
use allsmith_board_sync::{follow, follow_with_copper};
use allsmith_doc_model::{BoardId, CircuitId, DocError, Project};
use allsmith_electronics_model::{Board, apply::edited_board};
use allsmith_electronics_state::CircuitState;

use crate::laid::Laid;

type Circuits = BTreeMap<CircuitId, Arc<CircuitState>>;

/// What a project's circuits and boards show.
#[derive(Debug, Clone, Default)]
pub struct ElectronicsState {
    pub circuits: Circuits,
    pub boards: BTreeMap<BoardId, Arc<BoardVersion>>,
}

impl ElectronicsState {
    /// From now on, `later` is the current state. What only the current one needs at hand is dropped from this one.
    pub fn make_way(&self, later: &Self) {
        for (id, board) in &self.boards {
            if later.boards.get(id).is_none_or(|later| !Arc::ptr_eq(later, board)) {
                board.forget_copper();
            }
        }
    }
}

/// The states of a project's circuits and boards. What nothing touched since `previous` is taken over from there.
pub fn update(project: &Project, previous: &ElectronicsState, solve: SolveSketch<'_>) -> ElectronicsState {
    with_boards(project, circuits(project, previous), previous, solve)
}

/// Like `update`, for a change that was made to what `previous` shows. A board follows its circuit in the same step
/// (D42), so this can change the project, too.
///
/// Refused if it would join two named nets (A118), if a track or via that it lays breaks a rule (D43), or if a board is
/// to follow a sketch that gives no outline (D23).
pub fn follow_and_update(
    project: &mut Project,
    previous: &ElectronicsState,
    solve: SolveSketch<'_>,
) -> Result<ElectronicsState, Refusal> {
    // Compared before the boards follow: a track that only gets another net's name is not laid again.
    let laid: Vec<(BoardId, Laid)> = project.boards.iter().filter_map(|board| laid_on(board, previous)).collect();
    let circuits = circuits(project, previous);
    for (id, circuit) in &circuits {
        if let Some(before) = previous.circuits.get(id).filter(|before| !Arc::ptr_eq(before, circuit)) {
            names::stay_apart(&before.netlist, &circuit.netlist)?;
        }
    }
    for index in 0..project.boards.len() {
        if let Some(board) = followed(project, &project.boards[index], previous, &circuits)? {
            project.boards[index] = Arc::new(board);
        }
    }
    let state = with_boards(project, circuits, previous, solve);
    refuse_empty_sketches(project, previous, &state)?;
    for (board, laid) in laid {
        let broken = state.boards.get(&board).map(|board| laid.problems(board.state(), &board.copper()));
        if let Some(problems) = broken.filter(|problems| !problems.is_empty()) {
            return Err(Refusal::RuleBroken(problems));
        }
    }
    Ok(state)
}

/// Only when it is chosen. A sketch that a board follows already may stop to give an outline (A128).
fn refuse_empty_sketches(
    project: &Project,
    previous: &ElectronicsState,
    state: &ElectronicsState,
) -> Result<(), DocError> {
    for board in &project.boards {
        let before = previous.boards.get(&board.id).map(|before| &before.state().board.outline);
        let drawn = state.boards.get(&board.id).and_then(|board| board.drawn());
        if let Some(Err(reason)) = drawn.filter(|_| before != Some(&board.outline)) {
            return Err(DocError::InvalidArgs { field: "outline".to_owned(), reason: reason.clone() });
        }
    }
    Ok(())
}

/// Nothing for a board that is new: it was opened as it is.
fn laid_on(board: &Arc<Board>, previous: &ElectronicsState) -> Option<(BoardId, Laid)> {
    let before = &previous.boards.get(&board.id)?.state().board;
    (!Arc::ptr_eq(before, board)).then(|| (board.id, Laid::between(before, board)))
}

fn circuits(project: &Project, previous: &ElectronicsState) -> Circuits {
    let state = |circuit| circuit::state(project, circuit, previous.circuits.get(&circuit.id));
    project.circuits.iter().map(|circuit| (circuit.id, state(circuit))).collect()
}

/// `None` when the circuit's change means nothing to the board.
fn followed(
    project: &Project,
    board: &Board,
    previous: &ElectronicsState,
    circuits: &Circuits,
) -> Result<Option<Board>, DocError> {
    let states = board.circuit.and_then(|id| previous.circuits.get(&id).zip(circuits.get(&id)));
    let Some((before, after)) = states.filter(|(before, after)| !Arc::ptr_eq(before, after)) else { return Ok(None) };
    let edits = match previous.boards.get(&board.id) {
        Some(earlier) => follow_with_copper(board, &before.netlist, &after.netlist, || {
            // An area that is not filled touches no pad, so nobody could tell which of the nets it belongs to.
            Arc::clone(earlier.settle(&|| true).unwrap_or(earlier.state()))
        }),
        None => follow(board, &before.netlist, &after.netlist),
    };
    if edits.is_empty() {
        return Ok(None);
    }
    edited_board(board, Some(&after.circuit), project.catalog(), &edits).map(Some)
}

fn with_boards(
    project: &Project,
    circuits: Circuits,
    previous: &ElectronicsState,
    solve: SolveSketch<'_>,
) -> ElectronicsState {
    let started = Instant::now();
    let mut boards = BTreeMap::new();
    for board in &project.boards {
        let circuit_in = |circuits: &Circuits| board.circuit.and_then(|id| circuits.get(&id).cloned());
        let circuit = circuit_in(&circuits);
        let before = previous.boards.get(&board.id);
        let drawn = outline::from_sketch(project, &board.outline, solve);
        let current = before.filter(|before| {
            is_same_for_board(&circuit, &circuit_in(&previous.circuits))
                && before.drawn() == drawn.as_ref()
                && board::is_current(before.state(), project, board, circuit.as_deref())
        });
        let current = current.cloned().unwrap_or_else(|| {
            let fresh = board::fresh(project, board, drawn.as_ref(), circuit.as_deref(), before.map(Arc::as_ref));
            let circuit = circuit.as_ref().map(|circuit| &*circuit.circuit);
            Arc::new(BoardVersion::new(fresh, drawn, links::broken_on_board(project, board, circuit)))
        });
        boards.insert(board.id, current);
    }
    tracing::debug!(elapsed = ?started.elapsed(), "boards are up to date");
    ElectronicsState { circuits, boards }
}

fn is_same_for_board(a: &Option<Arc<CircuitState>>, b: &Option<Arc<CircuitState>>) -> bool {
    match (a, b) {
        (Some(a), Some(b)) => {
            let have_same_symbols = || a.symbols.values().map(Arc::as_ptr).eq(b.symbols.values().map(Arc::as_ptr));
            Arc::ptr_eq(a, b) || (have_same_symbols() && a.circuit.is_drawn_like(&b.circuit))
        }
        (a, b) => a.is_none() && b.is_none(),
    }
}
