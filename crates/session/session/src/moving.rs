//! Moving things on a board.

use std::collections::{BTreeMap, HashSet};

use allsmith_doc_model::Command;
use allsmith_electronics_model::{
    Board, BoardEdit, Caption, ComponentId, LooseFootprint, Motion, Placement, TextPlace,
};
use allsmith_electronics_state::{BoardItem, BoardState, FootprintOwner, PlacedFootprint, UnknownItem};

use crate::{
    Actor, ChangeOutcome, ErrorCode, MoveRequest, Session, SessionError, labels::MOVE_ON_BOARD, session::logged,
    writer::outcome,
};

impl Session {
    /// Everything that is named moves as one. A component that still lies beside the board gets a place this way.
    pub fn move_on_board(&self, request: MoveRequest) -> Result<ChangeOutcome, SessionError> {
        let MoveRequest { actor, base_revision, board, items, motion, label } = request;
        logged(actor, "move", || {
            let items = movable(&items, actor)?;
            let mut writer = self.begin(actor, base_revision)?;
            if items.is_empty() || motion.changes_nothing() {
                return Ok(outcome(&writer.model, &writer.model, writer.revision, Vec::new()));
            }
            let state = writer.model.board(board)?;
            let edits = moved(state, &state.board, &items, &motion)?;
            let label = label.unwrap_or_else(|| MOVE_ON_BOARD.to_owned());
            self.change(&mut writer, actor, &[Command::EditBoard { board, edits }], Some(label))
        })
    }
}

fn refused(reason: impl Into<String>) -> SessionError {
    SessionError::new(ErrorCode::InvalidArgs, reason)
}

/// Each of them once, in the same order. The texts of a footprint that is named as well go along with it. Tracks and
/// vias are only moved by agents (A183, A272).
pub fn movable(names: &[String], actor: Actor) -> Result<Vec<BoardItem>, SessionError> {
    let mut known = HashSet::new();
    let mut items = Vec::new();
    for name in names {
        let item: BoardItem = name.parse().map_err(|unknown: UnknownItem| refused(unknown.to_string()))?;
        match item {
            BoardItem::Pad { .. } => return Err(refused("a pad moves only together with its footprint")),
            BoardItem::Track(_) | BoardItem::Via(_) if actor == Actor::User => {
                return Err(refused("laid tracks and vias are not moved, but deleted and laid again"));
            }
            BoardItem::Footprint(_)
            | BoardItem::Caption { .. }
            | BoardItem::Track(_)
            | BoardItem::Via(_)
            | BoardItem::Area(_)
            | BoardItem::Text(_)
            | BoardItem::Drawing(_) => {}
        }
        if known.insert(item) {
            items.push(item);
        }
    }
    let goes_along = |item: &BoardItem| match item {
        BoardItem::Caption { owner, .. } => known.contains(&BoardItem::Footprint(*owner)),
        _ => false,
    };
    items.retain(|item| !goes_along(item));
    Ok(items)
}

/// The footprint of a text that is to be moved without it.
pub(crate) fn captioned(state: &BoardState, owner: FootprintOwner) -> Result<&PlacedFootprint, SessionError> {
    let footprint = state.footprint(owner).ok_or_else(|| gone(BoardItem::Footprint(owner)))?;
    if footprint.is_placed {
        return Ok(footprint);
    }
    let reference = &footprint.reference;
    Err(refused(format!("the texts of {reference} move only with it as long as it has no place on the board")))
}

pub(crate) fn gone(item: BoardItem) -> SessionError {
    SessionError::new(ErrorCode::NotFound, format!("`{item}` is not on this board"))
}

/// The edits that move all of them as if they were one. `board` is that of `state`, or what earlier edits of the same
/// change have made of it.
pub fn moved(
    state: &BoardState,
    board: &Board,
    items: &[BoardItem],
    motion: &Motion,
) -> Result<Vec<BoardEdit>, SessionError> {
    let layers = board.copper_layers;
    let (mut tracks, mut vias) = (Vec::new(), Vec::new());
    let (mut areas, mut texts, mut drawings, mut loose) = (Vec::new(), Vec::new(), Vec::new(), Vec::new());
    let mut captions: BTreeMap<FootprintOwner, Vec<Caption>> = BTreeMap::new();
    let mut edits = Vec::new();
    for item in items {
        let missing = || gone(*item);
        match *item {
            BoardItem::Footprint(FootprintOwner::Component(id)) => {
                let placement = motion.placement(&placement_of(state, board, id).ok_or_else(missing)?);
                edits.push(BoardEdit::Place { placement });
            }
            BoardItem::Footprint(FootprintOwner::Loose(id)) => {
                let before = board.loose.iter().find(|loose| loose.id == id).ok_or_else(missing)?;
                loose.push(motion.loose(before));
            }
            BoardItem::Caption { .. } if motion.flipped => {
                return Err(refused("the reference or value of a component changes its side only together with it"));
            }
            BoardItem::Caption { caption, owner } => captions.entry(owner).or_default().push(caption),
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
            BoardItem::Track(id) => {
                let before = board.tracks.iter().find(|track| track.id == id).ok_or_else(missing)?;
                tracks.push(motion.track(before, layers));
            }
            BoardItem::Via(id) => {
                let before = board.vias.iter().find(|via| via.id == id).ok_or_else(missing)?;
                vias.push(motion.via(before, layers));
            }
            BoardItem::Pad { .. } => return Err(missing()),
        }
    }
    for (owner, captions) in captions {
        let missing = || gone(BoardItem::Footprint(owner));
        let [reference_text, value_text] = with_moved(captioned(state, owner)?, &captions, motion);
        match owner {
            FootprintOwner::Component(id) => {
                let before = board.placement(id).ok_or_else(missing)?;
                edits.push(BoardEdit::Place { placement: Placement { reference_text, value_text, ..**before } });
            }
            FootprintOwner::Loose(id) => {
                let before = board.loose.iter().find(|loose| loose.id == id).ok_or_else(missing)?;
                loose.push(LooseFootprint { reference_text, value_text, ..LooseFootprint::clone(before) });
            }
        }
    }
    if !(areas.is_empty() && texts.is_empty() && drawings.is_empty() && loose.is_empty()) {
        edits.push(BoardEdit::Draw { areas, texts, drawings, loose });
    }
    if !(tracks.is_empty() && vias.is_empty()) {
        edits.push(BoardEdit::Lay { tracks, vias });
    }
    Ok(edits)
}

/// The places of its reference and its value, as seen from the footprint, after some of them have moved alone.
fn with_moved(footprint: &PlacedFootprint, captions: &[Caption], motion: &Motion) -> [Option<TextPlace>; 2] {
    let (mut reference, mut value) = (footprint.reference_place, footprint.value_place);
    for caption in captions {
        let own = footprint.caption_place(*caption);
        let moved = motion.caption(own, &footprint.frame(), footprint.angle);
        *caption.of(&mut reference, &mut value) = Some(moved);
    }
    [reference, value]
}

/// One that waits beside the board starts from where it is shown there (A129).
fn placement_of(state: &BoardState, board: &Board, component: ComponentId) -> Option<Placement> {
    if let Some(placement) = board.placement(component) {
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
