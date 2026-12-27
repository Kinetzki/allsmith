//! Changes the user makes. All of them run as `Actor::User`, on the current revision unless the window names another.

use std::{collections::BTreeSet, sync::Arc};

use allsmith_doc_model::{BoardId, CircuitId, Command, ComponentId, PartId};
use allsmith_electronics_model::Motion;
use allsmith_session::{
    Actor, ArrangeRequest, Arranged, ChangeOutcome, ChangeRequest, CheckedItem, CircuitStep, DraftRequest, MoveRequest,
    PartState, SessionError,
};
use tauri::State;

use crate::{background, state::Desktop};

/// With the revision that the commands were made from, they are refused when the project has changed since. That matters
/// for what they replace as a whole.
#[tauri::command]
pub async fn change_apply(
    desktop: State<'_, Arc<Desktop>>,
    commands: Vec<Command>,
    label: Option<String>,
    base_revision: Option<u64>,
) -> Result<ChangeOutcome, SessionError> {
    let session = desktop.projects.session()?;
    background::run(move || session.apply(ChangeRequest { actor: Actor::User, base_revision, commands, label })).await
}

/// A change to a schematic in the words of people.
#[tauri::command]
pub async fn change_draft(
    desktop: State<'_, Arc<Desktop>>,
    circuit: CircuitId,
    steps: Vec<CircuitStep>,
    label: Option<String>,
) -> Result<ChangeOutcome, SessionError> {
    let session = desktop.projects.session()?;
    let request = DraftRequest { actor: Actor::User, base_revision: None, circuit, steps, label };
    background::run(move || session.draft(request)).await
}

/// Moves things on a board together, by the names that its scene gives them.
#[tauri::command]
pub async fn change_move(
    desktop: State<'_, Arc<Desktop>>,
    board: BoardId,
    items: Vec<String>,
    motion: Motion,
    label: Option<String>,
) -> Result<ChangeOutcome, SessionError> {
    let session = desktop.projects.session()?;
    let request = MoveRequest { actor: Actor::User, base_revision: None, board, items, motion, label };
    background::run(move || session.move_on_board(request)).await
}

/// Gives components places near those that they are connected with. Takes all without a place when none are chosen.
#[tauri::command]
pub async fn change_arrange(
    desktop: State<'_, Arc<Desktop>>,
    board: BoardId,
    components: Option<BTreeSet<ComponentId>>,
) -> Result<Arranged, SessionError> {
    let session = desktop.projects.session()?;
    let request = ArrangeRequest { actor: Actor::User, base_revision: None, board, components };
    background::run(move || session.arrange(request)).await
}

/// What the commands would do to the part's sketches. Changes nothing.
#[tauri::command]
pub async fn change_preview(
    desktop: State<'_, Arc<Desktop>>,
    part: PartId,
    commands: Vec<Command>,
) -> Result<PartState, SessionError> {
    let session = desktop.projects.session()?;
    background::run(move || session.view().preview_sketches(part, &commands)).await
}

#[tauri::command]
pub async fn change_undo(desktop: State<'_, Arc<Desktop>>) -> Result<ChangeOutcome, SessionError> {
    let session = desktop.projects.session()?;
    background::run(move || session.undo(Actor::User, None)).await
}

#[tauri::command]
pub async fn change_redo(desktop: State<'_, Arc<Desktop>>) -> Result<ChangeOutcome, SessionError> {
    let session = desktop.projects.session()?;
    background::run(move || session.redo(Actor::User, None)).await
}

/// Lives with a problem from now on. `items` are those that the problem names.
#[tauri::command]
pub async fn change_accept_problem(
    desktop: State<'_, Arc<Desktop>>,
    item: CheckedItem,
    rule: String,
    items: Vec<String>,
    note: String,
) -> Result<ChangeOutcome, SessionError> {
    let session = desktop.projects.session()?;
    background::run(move || session.accept_problem(item, &rule, &items, note)).await
}

/// Makes an accepted problem count again.
#[tauri::command]
pub async fn change_take_back_accepted(
    desktop: State<'_, Arc<Desktop>>,
    item: CheckedItem,
    rule: String,
    items: Vec<String>,
) -> Result<ChangeOutcome, SessionError> {
    let session = desktop.projects.session()?;
    background::run(move || session.take_back_accepted(item, rule, items)).await
}

/// Stops the agent script that is holding up other edits. Its changes are rolled back.
#[tauri::command]
pub fn change_cancel_transaction(desktop: State<'_, Arc<Desktop>>) -> Result<(), SessionError> {
    desktop.projects.session()?.cancel_transaction();
    Ok(())
}
