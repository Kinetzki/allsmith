//! Changes to boards in the words of people, who know references and not ids.

mod copper;
mod delete;
pub mod desk;
mod marks;
mod places;
mod rules;

use std::sync::Arc;

use allsmith_doc_model::{BoardId, Command, DocError, FeatureId, PartId};
use allsmith_electronics_model::{BoardEdit, BoardOutline, FootprintEdit, FootprintId, Shape};
use allsmith_electronics_state::{BoardItem, FootprintOwner};
use allsmith_session::{CheckedItem, ProjectView, SessionError};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::{
    ToolError, changes,
    checks::Earlier,
    errors::in_edit,
    pages,
    tool::Outcome,
    workspace::{self, Workspace},
};
use copper::{AddArea, AddKeepout, AddTrack, AddVia};
use delete::Delete;
use desk::Desk;
use marks::{AddDrawing, AddText};
use places::{AddFootprint, Place, PlaceText, SetHeight, TakeOff};
use rules::{DeleteClass, SetClass, SetLayers, SetMinimums, SetOpenings};

#[derive(Serialize, Deserialize, JsonSchema)]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
enum Edit {
    /// Closed shapes. The one around all others is the edge of the board, those inside are cut out.
    SetOutline {
        shapes: Vec<Shape>,
    },
    /// Takes the outline from a sketch of a part and follows its changes from then on. The sketch has one closed
    /// outline, and closed loops inside it are cut out. Its coordinates are those of the board.
    FollowSketch {
        part: PartId,
        sketch: FeatureId,
    },
    SetLayers(SetLayers),
    SetMinimums(SetMinimums),
    SetClass(SetClass),
    DeleteClass(DeleteClass),
    SetOpenings(SetOpenings),
    Place(Place),
    PlaceText(PlaceText),
    TakeOff(TakeOff),
    AddFootprint(AddFootprint),
    SetHeight(SetHeight),
    AddTrack(AddTrack),
    AddVia(AddVia),
    AddArea(AddArea),
    AddKeepout(AddKeepout),
    AddText(AddText),
    AddDrawing(AddDrawing),
    Delete(Delete),
}

#[derive(Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct EditBoard {
    /// The `revision` of the last result you read.
    base_revision: u64,
    board: BoardId,
    edits: Vec<Edit>,
}

pub fn edit_board(workspace: &mut dyn Workspace, arguments: EditBoard) -> Outcome {
    let EditBoard { base_revision, board, edits } = arguments;
    let before = workspace.view();
    let earlier = Earlier::around(&before, CheckedItem::Board(board))?;
    let (commands, made) = resolve(&before, board, edits)?;
    let outcome = workspace.apply(base_revision, commands).map_err(|refused| made.name_edits(refused.into()))?;
    let after = workspace.view();
    let mut reply = changes::describe(&after.snapshot(), &outcome, Vec::new())?;
    if !made.0.is_empty() {
        reply["created"] = pages::first_of(&made.0.iter().map(|(name, _)| name).collect::<Vec<_>>())?;
    }
    reply["open_connections"] = json!(workspace::board(&after, board)?.open_connections.len());
    earlier.compare(&after, &outcome, &mut reply)?;
    Ok(reply)
}

fn resolve(view: &ProjectView<'_>, board: BoardId, edits: Vec<Edit>) -> Outcome<(Vec<Command>, Made)> {
    let (snapshot, state) = (view.snapshot(), workspace::board(view, board)?);
    let parts = view.electronic_parts();
    let mut desk = Desk::new(&snapshot.project, &state, &parts);
    let (mut resolved, mut footprints, mut made) = (Vec::new(), Vec::new(), Made::default());
    for (index, edit) in edits.into_iter().enumerate() {
        let only_moves = matches!(edit, Edit::Place(_) | Edit::PlaceText(_));
        let edit = match edit.resolve(&mut desk).map_err(|refused| in_edit(index, refused))? {
            Resolved::Board(edit) => edit,
            Resolved::Footprint(footprint, edit) => {
                footprints.push(Command::EditFootprint { footprint, edits: vec![edit] });
                continue;
            }
        };
        desk.carry_out(&edit).map_err(|refused| refused_by_model(index, refused))?;
        if !only_moves {
            made.0.extend(items_of(&edit).iter().map(|item| (item.to_string(), index)));
        }
        resolved.push(edit);
    }
    let copies = desk.new_footprints().iter().map(Arc::clone);
    let copies = copies.map(|footprint| Command::AddFootprint { footprint });
    Ok((copies.chain(footprints).chain([Command::EditBoard { board, edits: resolved }]).collect(), made))
}

/// What an edit means to the model.
enum Resolved {
    Board(BoardEdit),
    /// A correction of the project's copy of a footprint.
    Footprint(FootprintId, FootprintEdit),
}

impl Edit {
    fn resolve(self, desk: &mut Desk) -> Outcome<Resolved> {
        let edit = match self {
            Self::SetHeight(edit) => return edit.resolve(desk),
            Self::SetOutline { shapes } => Ok(BoardEdit::SetOutline { outline: BoardOutline::Own { shapes } }),
            Self::FollowSketch { part, sketch } => {
                Ok(BoardEdit::SetOutline { outline: BoardOutline::Sketch { part, sketch } })
            }
            Self::SetLayers(edit) => Ok(edit.resolve(desk)),
            Self::SetMinimums(edit) => Ok(edit.resolve(desk)),
            Self::SetClass(edit) => edit.resolve(desk),
            Self::DeleteClass(edit) => edit.resolve(desk),
            Self::SetOpenings(edit) => Ok(edit.resolve(desk)),
            Self::Place(edit) => edit.resolve(desk),
            Self::PlaceText(edit) => edit.resolve(desk),
            Self::TakeOff(edit) => edit.resolve(desk),
            Self::AddFootprint(edit) => edit.resolve(desk),
            Self::AddTrack(edit) => edit.resolve(desk),
            Self::AddVia(edit) => edit.resolve(desk),
            Self::AddArea(edit) => edit.resolve(desk),
            Self::AddKeepout(edit) => Ok(edit.resolve()),
            Self::AddText(edit) => Ok(edit.resolve()),
            Self::AddDrawing(edit) => edit.resolve(desk),
            Self::Delete(edit) => edit.resolve(),
        };
        edit.map(Resolved::Board)
    }
}

fn refused_by_model(index: usize, refused: DocError) -> ToolError {
    match refused {
        // The path leads through the edit of the model. Only its last part is a word that the agent has used.
        DocError::InvalidArgs { field, reason } => {
            let field = field.rsplit('.').next().unwrap_or_default();
            SessionError::from(DocError::InvalidArgs { field: format!("edits[{index}].{field}"), reason }).into()
        }
        refused => in_edit(index, SessionError::from(refused).into()),
    }
}

/// The names of new items in the order of the edits that make them, each with the number of its edit.
#[derive(Default)]
struct Made(Vec<(String, usize)>);

impl Made {
    /// The items in a refusal do not exist, so it says which edit is about them.
    fn name_edits(&self, mut refused: ToolError) -> ToolError {
        let problems = refused.details.get_mut("problems").and_then(Value::as_array_mut);
        for problem in problems.into_iter().flatten() {
            let items = problem["items"].as_array().into_iter().flatten();
            let edit =
                items.filter_map(|item| self.0.iter().find(|(name, _)| item == name)).map(|(_, edit)| *edit).next();
            if let Some(edit) = edit {
                problem["edit"] = json!(edit);
            }
        }
        refused
    }
}

/// What an edit lays or draws.
fn items_of(edit: &BoardEdit) -> Vec<BoardItem> {
    match edit {
        BoardEdit::Lay { tracks, vias } => {
            let tracks = tracks.iter().map(|track| BoardItem::Track(track.id));
            tracks.chain(vias.iter().map(|via| BoardItem::Via(via.id))).collect()
        }
        BoardEdit::Draw { areas, texts, drawings, loose } => {
            let areas = areas.iter().map(|area| BoardItem::Area(area.id));
            let texts = texts.iter().map(|text| BoardItem::Text(text.id));
            let drawings = drawings.iter().map(|drawing| BoardItem::Drawing(drawing.id));
            let loose = loose.iter().map(|loose| BoardItem::Footprint(FootprintOwner::Loose(loose.id)));
            areas.chain(texts).chain(drawings).chain(loose).collect()
        }
        _ => Vec::new(),
    }
}
