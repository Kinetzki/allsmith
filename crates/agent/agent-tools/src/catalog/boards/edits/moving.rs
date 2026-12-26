use allsmith_electronics_model::{Angle, BoardEdit, Motion, Point};
use allsmith_electronics_state::{BoardItem, FootprintOwner};
use allsmith_session::{Actor, movable, moved};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use super::desk::Desk;
use crate::{errors, tool::Outcome};

/// Takes several things along as if they were one: turned around a point, then turned over, then moved.
#[derive(Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
#[schemars(inline)]
pub struct Move {
    /// References such as `R1`, and `item` names of get_board. Tracks do not follow a component that is moved without
    /// them.
    items: Vec<String>,
    /// How far to the right and up.
    by: Option<Point>,
    /// Degrees counterclockwise.
    turn: Option<Angle>,
    /// To the other side of the board, mirrored left to right.
    #[serde(default)]
    flip: bool,
    /// The point that stays in its place when they are turned or flipped. It has to be given for both.
    around: Option<Point>,
}

impl Move {
    pub fn resolve(self, desk: &Desk) -> Outcome<Vec<BoardEdit>> {
        let Self { items, by, turn, flip, around } = self;
        if items.is_empty() {
            return Err(errors::invalid("items: name what is to be moved"));
        }
        let turn = turn.unwrap_or_default();
        if around.is_none() && (flip || turn != Angle::ZERO) {
            return Err(errors::invalid("around: name the point that stays in its place when things turn or flip"));
        }
        let motion = Motion { around: around.unwrap_or_default(), turn, flipped: flip, by: by.unwrap_or_default() };
        if motion.changes_nothing() {
            return Err(errors::invalid("say how to move them, with `by`, `turn` or `flip`"));
        }
        let names: Vec<_> = items.iter().map(|name| called(desk, name)).collect::<Outcome<_>>()?;
        Ok(moved(desk.state(), desk.board(), &movable(&names, Actor::Agent)?, &motion)?)
    }
}

/// The name of the item that is meant by it or by a reference.
fn called(desk: &Desk, name: &str) -> Outcome<String> {
    let item = match name.parse() {
        Ok(item) => item,
        Err(_) => BoardItem::Footprint(desk.owner(name)?),
    };
    match item {
        BoardItem::Caption { .. } => {
            Err(errors::invalid(format!("items: {name} belongs to a component. Move it with place_text instead")))
        }
        BoardItem::Footprint(owner @ FootprintOwner::Component(id)) if desk.board().placement(id).is_none() => {
            desk.footprint(owner)?;
            Err(errors::invalid(format!("items: {name} has no place on the board yet. Place it first")))
        }
        item => Ok(item.to_string()),
    }
}
