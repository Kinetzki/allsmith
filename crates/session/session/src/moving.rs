//! Moving things on a board.

use std::collections::HashSet;

use allsmith_doc_model::Command;
use allsmith_electronics_model::{BoardEdit, ComponentId, Motion, Placement};
use allsmith_electronics_state::{BoardItem, BoardState, FootprintOwner, UnknownItem};

use crate::{
    ChangeOutcome, ErrorCode, MoveRequest, Session, SessionError, labels::MOVE_ON_BOARD, session::logged,
    writer::outcome,
};

impl Session {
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
pub(crate) fn movable(names: &[String]) -> Result<Vec<BoardItem>, SessionError> {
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

pub(crate) fn gone(item: BoardItem) -> SessionError {
    SessionError::new(ErrorCode::NotFound, format!("`{item}` is not on this board"))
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
