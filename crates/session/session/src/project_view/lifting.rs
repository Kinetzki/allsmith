//! What the window shows while things on a board are moved.

use std::collections::HashSet;

use allsmith_doc_model::{BoardId, DocError};
use allsmith_electronics_model::{Bounds, Point, Shape};
use allsmith_electronics_state::{BoardItem, BoardState};
use serde::Serialize;
use ts_rs::TS;

use super::ProjectView;
use crate::{
    Actor, ErrorCode, SessionError,
    moving::{captioned, gone, movable},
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

impl ProjectView<'_> {
    /// The things are named as scenes name them, and at least one of them has to be. If one of them is locked, none of
    /// them can be moved.
    pub fn lift(&self, board: BoardId, items: &[String]) -> Result<Lifted, SessionError> {
        let items = movable(items, Actor::User)?;
        let version = self.model().board_version(board)?;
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
        BoardItem::Caption { caption, owner } => Some(captioned(state, owner)?.caption(caption).place.at),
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
