//! Moving things on a board: what is shown on the way, and the change at the end.

use std::collections::HashSet;

use allsmith_doc_model::{BoardId, Command, DocError};
use allsmith_electronics_model::{BoardEdit, Bounds, ComponentId, Motion, Placement, Point, Shape};
use allsmith_electronics_state::{BoardItem, BoardState, FootprintOwner, UnknownItem};
use serde::Serialize;
use ts_rs::TS;

use crate::{
    ChangeOutcome, ErrorCode, MoveRequest, Session, SessionError, labels::MOVE_ON_BOARD, session::logged,
    writer::outcome,
};

/// What the window needs to know of things that the user begins to move.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[ts(export)]
pub struct Lifted {
    /// Where the first of them stands. While they move, this point keeps to the grid.
    pub at: Point,
    pub middle: Point,
    /// The open connections as they are while these things are off the board.
    pub lines: Vec<LooseLine>,
}

/// Where copper of one net is still missing.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[ts(export)]
pub struct LooseLine {
    pub from: Point,
    pub to: Point,
    /// Which of the two ends goes along with what is lifted.
    pub moves: [bool; 2],
}

impl Session {
    /// Changes nothing. The things are named as scenes name them, and at least one of them has to be. If one of them
    /// is locked, none of them can be moved.
    pub fn lift(&self, board: BoardId, items: &[String]) -> Result<Lifted, SessionError> {
        let items = movable(items)?;
        let current = self.current.read();
        let version = current.model.board_version(board)?;
        let places = items.iter().map(|item| place_of(version.state(), *item)).collect::<Result<Vec<_>, _>>()?;
        let (Some(at), Some(bounds)) = (places.first().copied(), Bounds::of(places)) else {
            return Err(SessionError::new(ErrorCode::InvalidArgs, "nothing is named that could be moved"));
        };
        let items: HashSet<_> = items.into_iter().collect();
        let is_lifted = |item: BoardItem| match item {
            BoardItem::Pad { owner, .. } => items.contains(&BoardItem::Footprint(owner)),
            _ => items.contains(&item),
        };
        let open = version.copper().open_connections_apart(is_lifted);
        let lines = open.into_iter().map(|open| {
            let moves = open.items.map(is_lifted);
            LooseLine { from: open.from, to: open.to, moves }
        });
        Ok(Lifted { at, middle: bounds.center(), lines: lines.collect() })
    }

    /// Everything that is named moves as one. A component that still lies beside the board gets a place this way.
    pub fn move_on_board(&self, request: MoveRequest) -> Result<ChangeOutcome, SessionError> {
        let MoveRequest { actor, base_revision, board, items, motion, label } = request;
        logged(actor, "move", || {
            let items = movable(&items)?;
            let mut writer = self.begin(actor, base_revision)?;
            if items.is_empty() || motion.changes_nothing() {
                return Ok(outcome(&writer.model, &writer.model, writer.revision, Vec::new()));
            }
            let edits = moved(writer.model.board(board)?, &items, &motion)?;
            let label = label.unwrap_or_else(|| MOVE_ON_BOARD.to_owned());
            self.change(&mut writer, actor, &[Command::EditBoard { board, edits }], Some(label))
        })
    }
}

/// Each of them once, in the same order.
fn movable(names: &[String]) -> Result<Vec<BoardItem>, SessionError> {
    let refused = |reason: String| SessionError::new(ErrorCode::InvalidArgs, reason);
    let mut known = HashSet::new();
    let mut items = Vec::new();
    for name in names {
        let item: BoardItem = name.parse().map_err(|unknown: UnknownItem| refused(unknown.to_string()))?;
        match item {
            BoardItem::Pad { .. } => return Err(refused("a pad moves only together with its footprint".into())),
            BoardItem::Track(_) | BoardItem::Via(_) => {
                return Err(refused("laid tracks and vias are not moved, but deleted and laid again".into()));
            }
            BoardItem::Footprint(_) | BoardItem::Area(_) | BoardItem::Text(_) | BoardItem::Drawing(_) => {}
        }
        if known.insert(item) {
            items.push(item);
        }
    }
    Ok(items)
}

fn gone(item: BoardItem) -> SessionError {
    SessionError::new(ErrorCode::NotFound, format!("`{item}` is not on this board"))
}

/// The point by which it is held.
fn place_of(state: &BoardState, item: BoardItem) -> Result<Point, SessionError> {
    let board = &state.board;
    let place = match item {
        BoardItem::Footprint(owner) => match state.footprint(owner) {
            Some(footprint) if footprint.is_locked => {
                return Err(DocError::Locked { reference: footprint.reference.clone() }.into());
            }
            footprint => footprint.map(|footprint| footprint.at),
        },
        BoardItem::Area(id) => {
            let area = board.areas.iter().find(|area| area.id == id);
            area.and_then(|area| area.outline.first().copied())
        }
        BoardItem::Text(id) => board.texts.iter().find(|text| text.id == id).map(|text| text.text.place.at),
        BoardItem::Drawing(id) => {
            let drawn = board.drawings.iter().find(|drawn| drawn.id == id);
            drawn.and_then(|drawn| match &drawn.drawing.shape {
                Shape::Circle { center, .. } => Some(*center),
                shape => shape.path().first().copied(),
            })
        }
        BoardItem::Pad { .. } | BoardItem::Track(_) | BoardItem::Via(_) => None,
    };
    place.ok_or_else(|| gone(item))
}

fn moved(state: &BoardState, items: &[BoardItem], motion: &Motion) -> Result<Vec<BoardEdit>, SessionError> {
    let (board, layers) = (&state.board, state.board.copper_layers);
    let (mut areas, mut texts, mut drawings, mut loose) = (Vec::new(), Vec::new(), Vec::new(), Vec::new());
    let mut edits = Vec::new();
    for item in items {
        let missing = || gone(*item);
        match *item {
            BoardItem::Footprint(FootprintOwner::Component(id)) => {
                let placement = motion.placement(&placement_of(state, id).ok_or_else(missing)?);
                edits.push(BoardEdit::Place { placement });
            }
            BoardItem::Footprint(FootprintOwner::Loose(id)) => {
                let before = board.loose.iter().find(|loose| loose.id == id).ok_or_else(missing)?;
                loose.push(motion.loose(before));
            }
            BoardItem::Area(id) => {
                let before = board.areas.iter().find(|area| area.id == id).ok_or_else(missing)?;
                areas.push(motion.area(before, layers));
            }
            BoardItem::Text(id) => {
                let before = board.texts.iter().find(|text| text.id == id).ok_or_else(missing)?;
                texts.push(motion.text(before, layers));
            }
            BoardItem::Drawing(id) => {
                let before = board.drawings.iter().find(|drawn| drawn.id == id).ok_or_else(missing)?;
                drawings.push(motion.drawing(before, layers));
            }
            BoardItem::Pad { .. } | BoardItem::Track(_) | BoardItem::Via(_) => return Err(missing()),
        }
    }
    if !(areas.is_empty() && texts.is_empty() && drawings.is_empty() && loose.is_empty()) {
        edits.push(BoardEdit::Draw { areas, texts, drawings, loose });
    }
    Ok(edits)
}

/// One that waits beside the board starts from where it is shown there (A129).
fn placement_of(state: &BoardState, component: ComponentId) -> Option<Placement> {
    if let Some(placement) = state.board.placement(component) {
        return Some(Placement::clone(placement));
    }
    let shown = state.footprint(FootprintOwner::Component(component))?;
    Some(Placement {
        component,
        at: shown.at,
        angle: shown.angle,
        side: shown.side,
        locked: false,
        reference_text: None,
        value_text: None,
    })
}
